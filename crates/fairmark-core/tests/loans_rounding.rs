//! SPEC-0009 Amendment A (issue #498): `loans.amortisation_schedule` version 4, rounding of
//! every amount (`rounding.applies_to`), and the refusal of a rounded schedule that repays no
//! principal before the last period (R32).
//!
//! The golden cases pin values from the exact reference `scripts/reference_loans.py`; these
//! tests check the properties of the amendment on seeded samples (AC19, AC22, AC24, AC27), the
//! compatibility of version 3 inputs (AC23), the explain (AC25) and the scope (R31).

use std::str::FromStr;

use fairmark_core::run;
use rust_decimal::Decimal;
use serde_json::{json, Value};

// The test profile (issue #368): the sweeps below check a sample under mutation testing.
#[allow(dead_code)]
#[path = "../src/test_profile.rs"]
mod test_profile;

#[allow(dead_code)]
mod common;

const METHOD: &str = "loans.amortisation_schedule";

fn d(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

fn num(v: &Value) -> Decimal {
    match v {
        Value::String(s) => d(s),
        Value::Number(n) => d(&n.to_string()),
        other => panic!("not a number: {other}"),
    }
}

fn schedule(input: &Value) -> Result<Value, fairmark_core::FairmarkError> {
    run(METHOD, &input.to_string())
}

/// The error of an input the method must refuse; a schedule returned is reported in one line.
fn refused(method: &str, input: &Value) -> fairmark_core::FairmarkError {
    match run(method, &input.to_string()) {
        Ok(_) => panic!("{input}: a result was returned, an error was expected"),
        Err(e) => e,
    }
}

/// A deterministic generator (xorshift64*), so the samples do not depend on a crate version.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// A whole number from `low` to `high`, both included.
    fn range(&mut self, low: u64, high: u64) -> u64 {
        low + self.next() % (high - low + 1)
    }

    fn pick<'a>(&mut self, values: &[&'a str]) -> &'a str {
        values[self.range(0, values.len() as u64 - 1) as usize]
    }
}

const KINDS: [&str; 3] = ["french", "fixed_amortisation_schedule", "bullet"];
const MODES: [&str; 2] = ["half_up", "half_even"];

/// A random rounded schedule: principal and balloon with at most `places` decimal places, a
/// periodic rate from -1% to 3% (form b) or an annual rate with monthly compounding and
/// payments (form a, the exact quotient of R27).
fn random_input(rng: &mut Rng, kind: &str, applies_to: &str) -> (Value, u32) {
    let places = rng.range(0, 4) as u32;
    // Up to 2 × 10^12, so that the AC19 bound is checked on large balances (numerical audit F1).
    let principal = Decimal::new(rng.range(100, 200_000_000_000_000) as i64, 2).round_dp(places);
    let n = rng.range(1, 360) as u32;
    let mut input = json!({
        "principal": principal.to_string(),
        "number_of_instalments": n,
        "timing": "ordinary",
        "amortisation_type": kind,
        "rounding": {"decimal_places": places, "mode": rng.pick(&MODES),
                     "applies_to": applies_to},
    });
    if rng.range(0, 1) == 0 {
        input["periodic_rate"] = json!(Decimal::new(rng.range(0, 400) as i64 - 100, 4).to_string());
    } else {
        input["rate"] = json!(Decimal::new(rng.range(0, 900) as i64, 4).to_string());
        input["compounding"] = json!("monthly");
        input["payment_frequency"] = json!("monthly");
    }
    if kind != "bullet" {
        if rng.range(0, 2) == 0 {
            input["principal_grace_periods"] = json!(rng.range(0, u64::from(n) - 1));
        }
        if rng.range(0, 2) == 0 {
            let share = Decimal::new(rng.range(1, 60) as i64, 2);
            input["balloon_amount"] = json!((principal * share).round_dp(places).to_string());
        }
    }
    (input, places)
}

fn rows(out: &Value) -> &Vec<Value> {
    out["value"]["rows"].as_array().unwrap()
}

/// One unit of the last representable digit of `x`: 10^-s for the largest s of at most 28 at
/// which its digits fit the 96 bits of a decimal.
fn ulp(x: Decimal) -> Decimal {
    let mantissa = x.normalize().mantissa().unsigned_abs();
    let scale = x.normalize().scale();
    let mut places = scale;
    while places < 28
        && 10_u128
            .checked_pow(places + 1 - scale)
            .and_then(|power| mantissa.checked_mul(power))
            .is_some_and(|m| m < (1_u128 << 96))
    {
        places += 1;
    }
    Decimal::new(1, places)
}

fn unit(places: u32) -> Decimal {
    Decimal::new(1, places)
}

fn is_multiple(x: Decimal, places: u32) -> bool {
    x.round_dp(places) == x
}

/// AC24 and AC27: under `every_amount`, every amount is a whole multiple of u, the row
/// identities and the sum of the principal portions hold exactly, the last balance is 0, the
/// balances never rise, and every principal portion after the grace period and before the last
/// period is positive.
#[test]
fn ac24_every_amount_schedules_are_exact_multiples_of_the_unit() {
    let mut rng = Rng(0x0049_8a24);
    let mut returned = 0;
    let total = test_profile::count("ac24", 600, 60);
    for case in 0..total {
        let kind = KINDS[case % 3];
        let (input, places) = random_input(&mut rng, kind, "every_amount");
        let out = match schedule(&input) {
            Ok(out) => out,
            Err(e) => {
                assert_eq!(e.code(), "FM-E023", "{input}: {e}");
                continue;
            }
        };
        returned += 1;
        let principal = d(input["principal"].as_str().unwrap());
        let grace = input["principal_grace_periods"].as_u64().unwrap_or(0) as usize;
        let rows = rows(&out);
        let n = rows.len();
        let mut opening = principal;
        let mut sum = Decimal::ZERO;
        for (k, row) in rows.iter().enumerate() {
            let [instalment, interest, principal_k, closing] = [
                "instalment",
                "interest_portion",
                "principal_portion",
                "outstanding_balance",
            ]
            .map(|f| num(&row[f]));
            for x in [instalment, interest, principal_k, closing] {
                assert!(is_multiple(x, places), "{input}: row {k}: {x}");
            }
            assert_eq!(instalment, interest + principal_k, "{input}: row {k}");
            assert_eq!(closing, opening - principal_k, "{input}: row {k}");
            assert!(closing <= opening, "{input}: row {k}");
            if k >= grace && k + 1 < n && kind != "bullet" {
                assert!(
                    principal_k > Decimal::ZERO,
                    "{input}: row {k}: {principal_k}"
                );
            }
            sum += principal_k;
            opening = closing;
        }
        assert_eq!(opening, Decimal::ZERO, "{input}");
        assert_eq!(sum, principal, "{input}");
        let totals = &out["value"]["totals"];
        assert_eq!(num(&totals["principal"]), principal, "{input}");
        for field in ["instalments", "interest", "principal"] {
            assert!(is_multiple(num(&totals[field]), places), "{input}: {field}");
        }
        assert!(is_multiple(num(&out["value"]["final_adjustment"]), places));
    }
    assert!(returned * 2 > total, "only {returned} of {total} returned");
}

/// AC19: for fixed amortisation and bullet schedules the interest rounding does not move the
/// balances: balances, principal portions and `final_adjustment` are identical under both
/// values of `applies_to`, and the interest portions differ by at most u / 2.
///
/// In form (b) the bound is exact: both interests come from the same decimal rate. In form (a)
/// with monthly compounding and payments, `constant_amount` multiplies the periodic rate as
/// held (r / 12 rounded to 28 places, within 5 × 10^-29) while `every_amount` rounds the exact
/// product (R27), so the two differ by up to u / 2 + D_{k−1} × 5 × 10^-29 plus half a unit of
/// the last digit of the 28-digit product (AC19 as clarified after the numerical audit, F1).
#[test]
fn ac19_interest_rounding_does_not_move_fixed_and_bullet_balances() {
    let mut rng = Rng(0x0049_8a19);
    let total = test_profile::count("ac19", 400, 40);
    let mut compared = 0;
    for case in 0..total {
        let kind = ["fixed_amortisation_schedule", "bullet"][case % 2];
        let (every, places) = random_input(&mut rng, kind, "every_amount");
        let mut constant = every.clone();
        constant["rounding"]["applies_to"] = json!("constant_amount");
        let (Ok(a), Ok(b)) = (schedule(&every), schedule(&constant)) else {
            continue;
        };
        compared += 1;
        let mut opening = num(&every["principal"]);
        for (x, y) in rows(&a).iter().zip(rows(&b)) {
            for field in ["principal_portion", "outstanding_balance"] {
                assert_eq!(num(&x[field]), num(&y[field]), "{every}: {field}");
            }
            let held = num(&y["interest_portion"]);
            let gap = (num(&x["interest_portion"]) - held).abs();
            // Form (a): the held rate is within 5 × 10^-29 of r / m, and the 28-digit product
            // within half a unit of its last digit, at most 5 × 10^-28 of its size.
            let margin = if every.get("periodic_rate").is_some() {
                Decimal::ZERO
            } else {
                // 10^-28 is the smallest decimal: the bound is written in its units, with one
                // unit more for the rounding of the margin itself.
                (opening / Decimal::TWO + held.abs() * d("5") + Decimal::ONE) * d("1e-28")
            };
            assert!(
                gap <= unit(places) / Decimal::TWO + margin,
                "{every}: {gap}"
            );
            opening = num(&y["outstanding_balance"]);
        }
        // The final adjustment is the last instalment shown less the balloon amount less the
        // regular instalment (SPEC-0009 AC19, amendment of 2026-12-28): under `constant_amount`
        // that instalment is an unrounded interest plus the principal, rounded once, so the
        // two agree to one unit of its last digit.
        let last = rows(&b).last().map(|row| num(&row["instalment"])).unwrap();
        let gap =
            (num(&a["value"]["final_adjustment"]) - num(&b["value"]["final_adjustment"])).abs();
        assert!(gap <= ulp(last), "{every}: {gap}");
    }
    assert!(compared * 2 > total, "only {compared} of {total} compared");
}

/// AC22: for French schedules at a periodic rate of zero or above, the final adjustments under
/// the two values of `applies_to` differ by at most (u / 2) Σ_{m=0}^{n−g−1} (1 + i)^m + 10^-20.
#[test]
fn ac22_french_final_adjustments_differ_within_the_propagated_bound() {
    let mut rng = Rng(0x0049_8a22);
    let total = test_profile::count("ac22", 300, 30);
    let mut compared = 0;
    for _ in 0..total {
        let (mut every, places) = random_input(&mut rng, "french", "every_amount");
        // A periodic rate of zero or above, given in form (b).
        for field in ["rate", "compounding", "payment_frequency"] {
            every.as_object_mut().unwrap().remove(field);
        }
        let i = Decimal::new(rng.range(0, 300) as i64, 4);
        every["periodic_rate"] = json!(i.to_string());
        let mut constant = every.clone();
        constant["rounding"]["applies_to"] = json!("constant_amount");
        let (Ok(a), Ok(b)) = (schedule(&every), schedule(&constant)) else {
            continue;
        };
        compared += 1;
        let n = every["number_of_instalments"].as_u64().unwrap() as u32;
        let g = every["principal_grace_periods"].as_u64().unwrap_or(0) as u32;
        let (mut growth, mut sum) = (Decimal::ONE, Decimal::ZERO);
        for _ in 0..(n - g) {
            sum += growth;
            growth *= Decimal::ONE + i;
        }
        let bound = unit(places) / Decimal::TWO * sum + d("1e-20");
        let gap =
            (num(&a["value"]["final_adjustment"]) - num(&b["value"]["final_adjustment"])).abs();
        assert!(gap <= bound, "{every}: {gap} > {bound}");
    }
    assert!(compared * 2 > total, "only {compared} of {total} compared");
}

/// AC23 and R30: every existing golden case of the method gives the same `value` without
/// `applies_to` and with `applies_to: constant_amount`; `meta.defaults_applied` lists
/// `/rounding/applies_to` exactly when `rounding` is given without it. The other defaults of the
/// method (the grace periods and the balloon amount, issue #604) are not counted here.
#[test]
fn ac23_version_3_inputs_give_the_same_value() {
    let mut checked = 0;
    let rounding_defaults = |out: &Value| -> Vec<Value> {
        out["meta"]["defaults_applied"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["pointer"].as_str().unwrap().starts_with("/rounding"))
            .cloned()
            .collect()
    };
    for file in common::golden_files() {
        let case: Value = serde_norway::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        if case["method"] != METHOD {
            continue;
        }
        let input = case["input"].clone();
        let Some(rounding) = input.get("rounding").filter(|r| r.is_object()) else {
            if let Ok(out) = schedule(&input) {
                assert!(rounding_defaults(&out).is_empty(), "{file:?}");
            }
            continue;
        };
        if rounding.get("applies_to").is_some() {
            continue;
        }
        let mut explicit = input.clone();
        explicit["rounding"]["applies_to"] = json!("constant_amount");
        match (schedule(&input), schedule(&explicit)) {
            (Ok(a), Ok(b)) => {
                assert_eq!(a["value"], b["value"], "{file:?}");
                let pointers = |out: &Value| -> Vec<Value> {
                    rounding_defaults(out)
                        .iter()
                        .map(|e| e["pointer"].clone())
                        .collect()
                };
                assert_eq!(pointers(&a), [json!("/rounding/applies_to")], "{file:?}");
                assert!(pointers(&b).is_empty(), "{file:?}");
                let entry = &rounding_defaults(&a)[0];
                assert_eq!(entry["value"], json!("constant_amount"));
                assert!(
                    entry["reason"].as_str().unwrap().contains("version 3"),
                    "{entry}"
                );
                checked += 1;
            }
            (Err(a), Err(b)) => assert_eq!(a.code(), b.code(), "{file:?}"),
            (a, b) => panic!("{file:?}: {:?} against {:?}", a.is_ok(), b.is_ok()),
        }
    }
    assert!(checked >= 6, "only {checked} rounded golden cases compared");
}

/// AC18: with `constant_amount` the bullet case of the tie gives the interest of version 3,
/// 5.005 a period.
#[test]
fn ac18_constant_amount_keeps_the_unrounded_interest() {
    let input = json!({"principal": "1001", "periodic_rate": "0.005", "number_of_instalments": 2,
        "timing": "ordinary", "amortisation_type": "bullet",
        "rounding": {"decimal_places": 2, "mode": "half_up", "applies_to": "constant_amount"}});
    let out = schedule(&input).unwrap();
    assert_eq!(num(&rows(&out)[0]["interest_portion"]), d("5.005"));
    assert_eq!(num(&out["value"]["totals"]["interest"]), d("10.01"));
}

/// AC27: the fix resolves the error: the French loan of AC26 over 300 instalments repays
/// principal in every period before the last; `bullet` with rounding is not refused.
#[test]
fn ac27_fewer_instalments_resolve_the_refusal() {
    for applies_to in ["constant_amount", "every_amount"] {
        let input = json!({"principal": "1000", "periodic_rate": "0.01",
            "number_of_instalments": 300, "timing": "ordinary", "amortisation_type": "french",
            "rounding": {"decimal_places": 2, "mode": "half_up", "applies_to": applies_to}});
        let out = schedule(&input).unwrap();
        let rows = rows(&out);
        for row in &rows[..rows.len() - 1] {
            assert!(num(&row["principal_portion"]) > Decimal::ZERO, "{row}");
        }
        let bullet = json!({"principal": "1000", "periodic_rate": "0.01",
            "number_of_instalments": 1000, "timing": "ordinary", "amortisation_type": "bullet",
            "rounding": {"decimal_places": 0, "mode": "half_even", "applies_to": applies_to}});
        assert!(schedule(&bullet).is_ok(), "{applies_to}");
    }
}

/// R32 and AC26: the message names the first period and its two amounts, the fix names more
/// decimal places and fewer instalments.
#[test]
fn ac26_the_refusal_names_the_period_and_the_fix() {
    let input = json!({"principal": "1000", "periodic_rate": "0.01",
        "number_of_instalments": 1000, "timing": "ordinary", "amortisation_type": "french",
        "rounding": {"decimal_places": 2, "mode": "half_up"}});
    let e = refused(METHOD, &input);
    assert_eq!(e.code(), "FM-E023");
    let message = e.to_string();
    for part in [
        "period 1 of 1000",
        // ADR 0019 C1: decimals in messages are canonical (10, not 10.00).
        "the rounded instalment (10)",
        "the interest of that period (10)",
        "its principal portion is 0",
        "decimal_places",
        "number_of_instalments",
    ] {
        assert!(message.contains(part), "{part}: {message}");
    }
    let report = serde_json::to_value(e.to_report()).unwrap();
    let fix = report["fix"].as_str().unwrap();
    assert!(
        fix.contains("decimal places") && fix.contains("fewer instalments"),
        "{fix}"
    );
    let fixed = json!({"principal": "10", "periodic_rate": "0", "number_of_instalments": 20,
        "timing": "ordinary", "amortisation_type": "fixed_amortisation_schedule",
        "rounding": {"decimal_places": 0, "mode": "half_even"}});
    let message = refused(METHOD, &fixed).to_string();
    assert!(
        message.contains("period 1") && message.contains("principal portion"),
        "{message}"
    );
}

/// R31: `loans.instalment` does not accept `applies_to`.
#[test]
fn r31_the_instalment_refuses_applies_to() {
    let input = json!({"principal": "1000", "periodic_rate": "0.01", "number_of_instalments": 12,
        "timing": "ordinary",
        "rounding": {"decimal_places": 2, "mode": "half_up", "applies_to": "every_amount"}});
    let e = refused("loans.instalment", &input);
    assert_eq!(e.code(), "FM-E001");
}

fn step<'a>(out: &'a Value, label: &str) -> &'a Value {
    out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["label"] == label)
        .unwrap_or_else(|| panic!("no step {label:?} in {}", out["explain"]["steps"]))
}

fn conventions(out: &Value) -> String {
    out["explain"]["conventions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap())
        .collect::<Vec<_>>()
        .join("\n")
}

/// AC25 (unit part): under `every_amount` the explain states the recurrence with the rounding,
/// the first period and the first period after the grace period with the unrounded and the
/// rounded interest, and the net rounding of interest, equal to Σ (I_k − i × D_{k−1}) of the
/// rows; the number of steps does not depend on n.
#[test]
fn ac25_every_amount_explain_steps() {
    let input = |n: u32| {
        json!({"principal": "100000", "periodic_rate": "0.00375", "number_of_instalments": n,
            "timing": "ordinary", "amortisation_type": "french", "principal_grace_periods": 2,
            "rounding": {"decimal_places": 2, "mode": "half_even",
                         "applies_to": "every_amount"}})
    };
    let short = schedule(&input(12)).unwrap();
    let long = schedule(&input(600)).unwrap();
    let count = |out: &Value| out["explain"]["steps"].as_array().unwrap().len();
    assert_eq!(count(&short), count(&long));
    let recurrence = step(
        &long,
        "Recurrence of every period k (value: the periodic rate i; the rows carry the numbers)",
    );
    assert!(
        recurrence["formula"].as_str().unwrap().contains(
            "interest_k = round(0.00375 × opening balance_k, 2 decimal places, half_even)"
        ),
        "{recurrence}"
    );
    for k in [1, 3] {
        let unrounded = step(
            &long,
            &format!("Period {k}: interest portion before rounding"),
        );
        assert_eq!(num(&unrounded["value"]), d("375"), "{unrounded}");
        let rounded = step(&long, &format!("Period {k}: interest portion"));
        assert_eq!(num(&rounded["value"]), d("375"));
        assert!(
            rounded["formula"]
                .as_str()
                .unwrap()
                .starts_with("round(375"),
            "{rounded}"
        );
    }
    // The net rounding, recomputed from the rows: every product is exact at these sizes.
    let i = d("0.00375");
    let mut opening = d("100000");
    let mut net = Decimal::ZERO;
    for row in rows(&long) {
        net += num(&row["interest_portion"]) - i * opening;
        opening = num(&row["outstanding_balance"]);
    }
    let step = step(&long, "Net rounding of interest");
    assert_eq!(num(&step["value"]), net, "{step}");
    assert_ne!(net, Decimal::ZERO);
}

/// AC25 and R29 (conventions): the text under each value of `applies_to`, the default, the
/// evaluation of the periodic rate of R27, and no "rounding does not change a bullet schedule"
/// under `every_amount`.
#[test]
fn ac25_conventions_name_the_rounding_and_the_rate() {
    let base = |rounding: Value, rate: Value, kind: &str| {
        let mut input = json!({"principal": "1200", "number_of_instalments": 12,
            "timing": "ordinary", "amortisation_type": kind, "rounding": rounding});
        for (k, v) in rate.as_object().unwrap() {
            input[k] = v.clone();
        }
        conventions(&schedule(&input).unwrap())
    };
    let form_b = json!({"periodic_rate": "0.004"});
    let every = json!({"decimal_places": 2, "mode": "half_up", "applies_to": "every_amount"});
    let all = base(every.clone(), form_b.clone(), "french");
    assert!(
        all.contains(
            "rounding: 2 decimal places, half_up, applied to every amount: the instalment and \
             the interest portion of each period; the last instalment absorbs the residual"
        ),
        "{all}"
    );
    assert!(all.contains("the periodic rate as given"), "{all}");
    let all = base(every.clone(), form_b.clone(), "fixed_amortisation_schedule");
    assert!(
        all.contains("applied to every amount: the principal portion and the interest portion"),
        "{all}"
    );
    let all = base(every.clone(), form_b.clone(), "bullet");
    assert!(
        !all.contains("rounding does not change a bullet schedule"),
        "{all}"
    );
    assert!(all.contains("applied to every amount"), "{all}");
    let monthly = json!({"rate": "0.05", "compounding": "monthly", "payment_frequency": "monthly"});
    let all = base(every.clone(), monthly, "french");
    assert!(
        all.contains("the exact quotient 0.05 / 12, not the rounded periodic rate"),
        "{all}"
    );
    let converted =
        json!({"rate": "0.05", "compounding": "annual", "payment_frequency": "monthly"});
    let all = base(every, converted, "french");
    assert!(
        all.contains("the periodic rate as the engine holds it"),
        "{all}"
    );
    let given = json!({"decimal_places": 2, "mode": "half_up", "applies_to": "constant_amount"});
    let all = base(given, form_b.clone(), "french");
    assert!(
        all.contains("rounding: 2 decimal places, half_up, applied to the instalment (applies_to: constant_amount, given)"),
        "{all}"
    );
    let default = json!({"decimal_places": 2, "mode": "half_up"});
    let all = base(default.clone(), form_b.clone(), "french");
    assert!(
        all.contains("rounding: 2 decimal places, half_up, applied to the instalment (applies_to: constant_amount, default)"),
        "{all}"
    );
    assert!(
        all.contains("default: `/rounding/applies_to` not given"),
        "{all}"
    );
    let all = base(default, form_b, "bullet");
    assert!(
        all.contains("rounding does not change a bullet schedule"),
        "{all}"
    );
}

/// R32: the case of decision D27 (2) in version 3, 50,000 over 10,000 semi-annual instalments
/// rounded to the cent. The exact instalment is 1,257.8125 (the interest on 50,000 at
/// 0.02515625) plus a vanishing amount; rounded, 1,257.81, below the interest of period 1, so
/// the balance grew until it left the decimal range (`FM-E008` at `/rounding`). Version 4
/// refuses it in period 1.
#[test]
fn r32_a_growing_rounded_balance_is_refused_in_its_first_period() {
    let input = json!({
        "principal": "50000", "rate": "0.05", "compounding": "quarterly",
        "payment_frequency": "semi_annual", "number_of_instalments": 10000,
        "timing": "ordinary", "amortisation_type": "french",
        "rounding": {"decimal_places": 2, "mode": "half_up"}
    });
    let e = refused(METHOD, &input);
    assert_eq!(e.code(), "FM-E023");
    let report = serde_json::to_value(e.to_report()).unwrap();
    assert_eq!(report["pointer"], "/rounding/decimal_places");
    assert_eq!(
        report["pointers"],
        json!(["/rounding/decimal_places", "/number_of_instalments"])
    );
    assert!(e.to_string().contains("period 1 of 10000"), "{e}");
}

/// Code review S1: the sum of the opening balances behind the net rounding of interest is held
/// in wide integers. 5 × 10^28 at rate 0 over 10,000 instalments, rounded to 6 places, sums
/// balances of about 2.5 × 10^32, 2.5 × 10^38 units of 10^-6: beyond an `i128`, and beyond a
/// decimal, so the formula names the sum instead of substituting it. The net rounding is 0.
#[test]
fn s1_the_sum_of_large_balances_is_exact() {
    let input = json!({"principal": "50000000000000000000000000000", "periodic_rate": "0",
        "number_of_instalments": 10000, "timing": "ordinary",
        "amortisation_type": "fixed_amortisation_schedule",
        "rounding": {"decimal_places": 6, "mode": "half_even", "applies_to": "every_amount"}});
    let out = schedule(&input).unwrap();
    let net = step(&out, "Net rounding of interest");
    assert_eq!(num(&net["value"]), Decimal::ZERO);
    assert!(
        net["formula"].as_str().unwrap().contains("held exactly"),
        "{net}"
    );
}

/// Code review S2, AC27 property: for every schedule returned with rounding, under
/// `constant_amount` given or by default, every principal portion after the grace period and
/// before the last period is positive.
#[test]
fn s2_constant_amount_schedules_repay_principal_in_every_period() {
    let mut rng = Rng(0x0049_8a27);
    let total = test_profile::count("ac27", 600, 60);
    let mut returned = 0;
    for case in 0..total {
        let kind = KINDS[case % 2];
        let (mut input, _) = random_input(&mut rng, kind, "constant_amount");
        if case % 4 >= 2 {
            input["rounding"]
                .as_object_mut()
                .unwrap()
                .remove("applies_to");
        }
        let Ok(out) = schedule(&input) else {
            continue;
        };
        returned += 1;
        let grace = input["principal_grace_periods"].as_u64().unwrap_or(0) as usize;
        let rows = rows(&out);
        for (k, row) in rows.iter().enumerate().take(rows.len() - 1).skip(grace) {
            assert!(
                num(&row["principal_portion"]) > Decimal::ZERO,
                "{input}: row {k}"
            );
        }
    }
    assert!(returned * 2 > total, "only {returned} of {total} returned");
}

/// Code review S6: when the first period shown is also the last (one instalment, or one after
/// the grace period), the explain shows its interest before rounding.
#[test]
fn s6_a_first_period_that_is_also_the_last_shows_the_unrounded_interest() {
    for (n, grace, k) in [(1u32, None, 1u32), (3, Some(2u32), 3)] {
        let mut input = json!({"principal": "1001", "periodic_rate": "0.005",
            "number_of_instalments": n, "timing": "ordinary", "amortisation_type": "french",
            "rounding": {"decimal_places": 2, "mode": "half_up", "applies_to": "every_amount"}});
        if let Some(g) = grace {
            input["principal_grace_periods"] = json!(g);
        }
        let out = schedule(&input).unwrap();
        let before = step(
            &out,
            &format!("Period {k}: interest portion before rounding"),
        );
        assert_eq!(num(&before["value"]), d("5.005"), "{before}");
        let rounded = step(&out, &format!("Period {k}: interest portion"));
        assert_eq!(
            rounded["formula"],
            "round(5.005, 2 decimal places, half_up)"
        );
        assert_eq!(num(&rounded["value"]), d("5.01"));
    }
}

/// Numerical audit F1: the case where u / 2 + 10^-20 does not hold. 1,200,000,001.20 at 0.05
/// a year, monthly compounding and payments: the exact interest is 5,000,000.005, rounded half
/// to even to 5,000,000.00 under `every_amount`; under `constant_amount` the held rate gives
/// 5,000,000.005 plus about 4 × 10^-20. The gap exceeds u / 2 + 10^-20 and stays within the
/// bound of AC19.
#[test]
fn f1_the_ac19_bound_grows_with_the_balance() {
    let mut input = json!({"principal": "1200000001.20", "rate": "0.05",
        "compounding": "monthly", "payment_frequency": "monthly", "number_of_instalments": 2,
        "timing": "ordinary", "amortisation_type": "bullet",
        "rounding": {"decimal_places": 2, "mode": "half_even", "applies_to": "every_amount"}});
    let every = num(&rows(&schedule(&input).unwrap())[0]["interest_portion"]);
    input["rounding"]["applies_to"] = json!("constant_amount");
    let held = num(&rows(&schedule(&input).unwrap())[0]["interest_portion"]);
    assert_eq!(every, d("5000000.00"));
    let gap = (every - held).abs();
    let half = d("0.005");
    assert!(gap > half + d("1e-20"), "{gap}");
    let opening = d("1200000001.20");
    let bound = half + (opening / Decimal::TWO + held.abs() * d("5") + Decimal::ONE) * d("1e-28");
    assert!(gap <= bound, "{gap} > {bound}");
}

/// Numerical audit F2a and F2b: under `every_amount` a principal portion can be negative (the
/// instalment computed with the held rate is below the exact interest), and an input whose
/// balance grew beyond the decimal range in version 3 (`FM-E008`); R32 refuses both.
#[test]
fn f2_negative_principal_portions_and_former_range_errors_are_refused() {
    let negative = json!({"principal": "1200.60", "rate": "0.1", "compounding": "monthly",
        "payment_frequency": "monthly", "number_of_instalments": 8000, "timing": "ordinary",
        "amortisation_type": "french",
        "rounding": {"decimal_places": 2, "mode": "half_up", "applies_to": "every_amount"}});
    let message = refused(METHOD, &negative).to_string();
    assert!(
        message.contains("its principal portion is -0.01"),
        "{message}"
    );
    let growing = json!({"principal": "196.39", "rate": "0.14509", "compounding": "annual",
        "payment_frequency": "annual", "number_of_instalments": 514, "timing": "ordinary",
        "amortisation_type": "french", "principal_grace_periods": 8,
        "rounding": {"decimal_places": 0, "mode": "half_even"}});
    assert_eq!(refused(METHOD, &growing).code(), "FM-E023");
}

/// R22 and R29: the interest step of the last period states its formula with the numbers,
/// unrounded under `constant_amount`, rounded under `every_amount` (mutation run of #516).
#[test]
fn the_last_interest_step_states_its_formula() {
    for (applies_to, formula) in [
        ("constant_amount", "0.01 × 500"),
        (
            "every_amount",
            "round(0.01 × 500, 2 decimal places, half_up)",
        ),
    ] {
        let input = json!({"principal": "1000", "periodic_rate": "0.01",
            "number_of_instalments": 2, "timing": "ordinary",
            "amortisation_type": "fixed_amortisation_schedule",
            "rounding": {"decimal_places": 2, "mode": "half_up", "applies_to": applies_to}});
        let out = schedule(&input).unwrap();
        let last = step(&out, "Period 2: interest portion");
        assert_eq!(last["formula"], formula, "{applies_to}");
        assert_eq!(num(&last["value"]), d("5"), "{applies_to}");
    }
}

/// Numerical audit F6: under `every_amount`, an amount that a decimal cannot hold to d places
/// (its units of 10^-d beyond the 96-bit mantissa) is refused with `FM-E008` at `/principal`,
/// never rounded. The amounts are shown beyond a decimal by the exact reference in
/// `python/tests/test_reference_loans.py` (`test_f6_amounts_beyond_a_decimal_are_refused`).
#[test]
fn f6_amounts_a_decimal_cannot_hold_exactly_are_refused() {
    for (principal, rate, n, kind, places) in [
        ("1000000000000000000000000", "0.0001", 3000, "french", 6),
        (
            "5000000000000000000000000000",
            "0",
            9999,
            "fixed_amortisation_schedule",
            6,
        ),
        ("700000000000000000000000000.01", "0.01", 120, "french", 2),
    ] {
        let input = json!({"principal": principal, "periodic_rate": rate,
            "number_of_instalments": n, "timing": "ordinary", "amortisation_type": kind,
            "rounding": {"decimal_places": places, "mode": "half_up",
                         "applies_to": "every_amount"}});
        let e = refused(METHOD, &input);
        assert_eq!(e.code(), "FM-E008", "{principal}");
        let report = serde_json::to_value(e.to_report()).unwrap();
        assert_eq!(report["pointer"], "/principal", "{principal}");
        assert_eq!(
            report["pointers"],
            json!([
                "/principal",
                "/rounding/decimal_places",
                "/number_of_instalments"
            ]),
            "{principal}"
        );
    }
}

/// Numerical audit F7 (maintainer decision of 2026-12-22): a principal with more digits than a
/// decimal holds is read as rounded (warning FM-W001) and checked as read, never a dead end:
/// 1.00000000000000000000000000001 is read as 1, which has no decimal place, so the schedule is
/// returned; the warning names the field, the value given, the value used and the fix, and the
/// conventions state the principal used.
#[test]
fn f7_a_principal_rounded_on_reading_is_checked_as_read() {
    let input = json!({"principal": "1.00000000000000000000000000001", "periodic_rate": "0.01",
        "number_of_instalments": 3, "timing": "ordinary", "amortisation_type": "french",
        "rounding": {"decimal_places": 2, "mode": "half_up", "applies_to": "every_amount"}});
    let out = schedule(&input).unwrap();
    let warnings = out["diagnostics"]["warnings"].as_array().unwrap();
    let w = warnings
        .iter()
        .find(|w| w["code"] == "FM-W001" && w["pointer"] == "/principal")
        .unwrap_or_else(|| panic!("no FM-W001 at /principal: {warnings:?}"));
    let message = w["message"].as_str().unwrap();
    for part in [
        "given \"1.00000000000000000000000000001\"",
        "used 1",
        "give `principal` with at most 2 decimal places",
    ] {
        assert!(message.contains(part), "{part}: {message}");
    }
    assert!(
        conventions(&out).contains("principal used: 1, as read"),
        "{}",
        conventions(&out)
    );
    // Without every_amount the field needs no fix: the warning is the reading's own.
    let mut constant = input.clone();
    constant["rounding"]["applies_to"] = json!("constant_amount");
    let out = schedule(&constant).unwrap();
    let message = out["diagnostics"]["warnings"][0]["message"]
        .as_str()
        .unwrap();
    assert!(
        !message.contains("give `principal` with at most"),
        "{message}"
    );
}

/// Review of #516, G-S1: inside an analysis, a field of `base_input` rounded as it was read gets
/// the fix of the method the analysis evaluates (`Method::reading_fix` of that method, its
/// pointer under `/base_input`), after the clause that names that method's input, since the
/// fix names the field in its terms (SPEC-0008 R28).
#[test]
fn g_s1_an_analysis_gives_the_reading_fix_of_its_method() {
    let input = json!({
        "method": METHOD,
        "base_input": {"principal": "1000.000000000000000000000000049",
            "periodic_rate": "0.01", "number_of_instalments": 12, "timing": "ordinary",
            "amortisation_type": "french",
            "rounding": {"decimal_places": 2, "mode": "half_up",
                         "applies_to": "every_amount"}},
        "variable_pointer": "/periodic_rate",
        "output_pointer": "/totals/interest",
        "target": "60",
        "bracket": ["0.001", "0.05"]
    });
    let out = run("analysis.goal_seek", &input.to_string()).unwrap();
    let warnings = out["diagnostics"]["warnings"].as_array().unwrap();
    let w = warnings
        .iter()
        .find(|w| w["code"] == "FM-W001" && w["pointer"] == "/base_input/principal")
        .unwrap_or_else(|| panic!("no FM-W001 at /base_input/principal: {warnings:?}"));
    let message = w["message"].as_str().unwrap();
    assert!(
        message.contains("give `principal` with at most 2 decimal places"),
        "{message}"
    );
    let clause = format!("as the input is read; {METHOD} on base_input: ");
    assert!(message.contains(&clause), "{message}");
}

/// Mutation run of #516 (`held_exactly`): a regular amount that a decimal cannot hold to the
/// places chosen is, under `every_amount`, the refusal of F6 at `/principal`; under
/// `constant_amount` the report of decision D27 names the rounding first. The principal is the
/// largest decimal, 2^96 − 1, and 11 does not divide it: (2^96 − 1) / 11 to 6 places needs 35
/// significant digits.
#[test]
fn a_regular_amount_a_decimal_cannot_hold_is_reported_by_applies_to() {
    for (applies_to, pointer) in [
        ("every_amount", "/principal"),
        ("constant_amount", "/rounding"),
    ] {
        let input = json!({"principal": "79228162514264337593543950335", "periodic_rate": "0",
            "number_of_instalments": 11, "timing": "ordinary",
            "amortisation_type": "fixed_amortisation_schedule",
            "rounding": {"decimal_places": 6, "mode": "half_even", "applies_to": applies_to}});
        let e = refused(METHOD, &input);
        assert_eq!(e.code(), "FM-E008", "{applies_to}");
        let report = serde_json::to_value(e.to_report()).unwrap();
        assert_eq!(report["pointer"], pointer, "{applies_to}: {report}");
    }
}
