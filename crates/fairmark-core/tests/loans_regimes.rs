//! SPEC-0009 Amendment B (issue #580): the contractual and analytical regimes of the three loan
//! methods, schedules in advance, interest in advance and negative rates.
//!
//! The golden cases pin the hand derivations of the amendment, from the exact reference
//! `scripts/reference_loans.py`; these tests check the properties on seeded samples: the scale
//! (AC37), the guarantees of R42 in both regimes and both timings (AC38), the financial
//! equivalence (AC48), principal portions of zero (AC50), the bounded explain (AC52), the
//! measured final adjustment of the analytical regime against u × Σ (1 + i)^m (AC9 restated),
//! `FM-W024` (AC36), the output fields `regime` and `scale` and the wording of R43 (AC41).

use std::str::FromStr;

use fairmark_core::run;
use rust_decimal::Decimal;
use serde_json::{json, Value};

// The test profile (issue #368): the sweeps below check a sample under mutation testing.
#[allow(dead_code)]
#[path = "../src/test_profile.rs"]
mod test_profile;

const INSTALMENT: &str = "loans.instalment";
const SCHEDULE: &str = "loans.amortisation_schedule";
const TERM: &str = "loans.number_of_instalments";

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

fn ok(method: &str, input: &Value) -> Value {
    run(method, &input.to_string()).unwrap_or_else(|e| panic!("{input}: {} {e}", e.code()))
}

fn warning_codes(out: &Value) -> Vec<String> {
    out["diagnostics"]["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["code"].as_str().unwrap().to_owned())
        .collect()
}

fn conventions(out: &Value) -> Vec<String> {
    out["explain"]["conventions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_owned())
        .collect()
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

    fn range(&mut self, low: u64, high: u64) -> u64 {
        low + self.next() % (high - low + 1)
    }

    fn pick<'a>(&mut self, values: &[&'a str]) -> &'a str {
        values[self.range(0, values.len() as u64 - 1) as usize]
    }
}

/// Whether `x` is a whole multiple of 10^-places.
fn on_grid(x: Decimal, places: u32) -> bool {
    x.normalize().scale() <= places
}

// ---------------------------------------------------------------- AC37 (R40)

/// The scale of R40, read from the output field `scale` of the analytical regime: X, q, s0 and
/// s by hand (Amendment B, AC37).
#[test]
fn ac37_the_scale_is_derived_from_the_largest_amount() {
    for (principal, rate, n, s) in [
        ("1000", "0.1", 3, 24),
        ("150000", "0.005", 360, 20),
        ("1000", "0.1", 10000, 20),
        ("0.5", "0", 1, 28),
        ("1000", "-0.1", 3, 24),
        ("1000", "-0.6", 3, 24),
        ("1000000000000000000000000000", "0.1", 1, 0),
        ("1000000000000000000000000000", "0.1", 10, 0),
        ("1000.1234567890123456789012345", "0.1", 3, 25),
    ] {
        let input = json!({"principal": principal, "periodic_rate": rate,
                           "number_of_instalments": n, "timing": "ordinary",
                           "regime": "analytical"});
        let out = ok(INSTALMENT, &input);
        assert_eq!(out["value"]["scale"], s, "{input}");
        assert_eq!(out["value"]["regime"], "analytical", "{input}");
    }
    // Form (a): 12% compounded monthly with monthly payments is 1% a period, so 1000 over 3
    // periods has X = 3 × 1000 × 1.01 = 3030 and s = 24; over 360 periods X = 363600, s = 22.
    for (n, s) in [(3, 24), (360, 22)] {
        let input = json!({"principal": "1000", "rate": "0.12", "compounding": "monthly",
                           "payment_frequency": "monthly", "number_of_instalments": n,
                           "timing": "ordinary", "regime": "analytical"});
        assert_eq!(ok(INSTALMENT, &input)["value"]["scale"], s, "{n}");
    }
    // The number of instalments: n = 10000, X = 10000 × 1000 × 1.1 = 11000000, s = 20.
    let input = json!({"principal": "1000", "periodic_rate": "0.1", "instalment": "402.11",
                       "timing": "ordinary", "regime": "analytical"});
    assert_eq!(ok(TERM, &input)["value"]["scale"], 20);
    // Contractual: the scale is d; under constant_amount there is no common scale.
    let input = json!({"principal": "1000", "periodic_rate": "0.1", "number_of_instalments": 3,
                       "timing": "ordinary", "amortisation_type": "french",
                       "regime": "contractual",
                       "rounding": {"decimal_places": 2, "mode": "half_up",
                                    "applies_to": "every_amount"}});
    assert_eq!(ok(SCHEDULE, &input)["value"]["scale"], 2);
    let mut constant = input.clone();
    constant["rounding"]["applies_to"] = json!("constant_amount");
    let out = ok(SCHEDULE, &constant);
    assert!(out["value"]["scale"].is_null(), "{}", out["value"]["scale"]);
    assert!(
        conventions(&out)
            .iter()
            .any(|c| c.contains("the interest portions are not rounded")),
        "{:?}",
        conventions(&out)
    );
}

// ---------------------------------------------------------------- AC38 (R42, R49)

/// A random schedule of Amendment B: the three types, both timings, grace periods and balloon
/// amounts, analytical or contractual with every_amount, periodic rates from −5% to 300% (and
/// from −90% to −50% in advance with grace periods and `bullet`), up to 10,000 periods.
fn random_schedule(rng: &mut Rng) -> Value {
    let kind = rng.pick(&["french", "fixed_amortisation_schedule", "bullet"]);
    let timing = rng.pick(&["ordinary", "due"]);
    let deep = timing == "due" && rng.range(0, 4) == 0;
    let rate = if deep {
        rng.pick(&["-0.9", "-0.75", "-0.6", "-0.5"])
    } else {
        rng.pick(&[
            "-0.05", "-0.01", "0", "0.000001", "0.004", "0.01", "0.05", "0.1", "0.5", "1", "3",
        ])
    };
    let n = if deep {
        rng.range(1, 12)
    } else {
        [1, 2, 3, 12, 60, 360, 1200, 10000][rng.range(0, 7) as usize]
    };
    let places = rng.range(0, 6) as u32;
    let principal = Decimal::new(rng.range(100, 20_000_000_000) as i64, 2).round_dp(places);
    let mut input = json!({
        "principal": principal.to_string(),
        "periodic_rate": rate,
        "number_of_instalments": n,
        "timing": timing,
        "amortisation_type": kind,
    });
    if rng.range(0, 1) == 0 {
        input["regime"] = json!("analytical");
    } else {
        input["regime"] = json!("contractual");
        input["rounding"] = json!({"decimal_places": places,
                                   "mode": rng.pick(&["half_up", "half_even"]),
                                   "applies_to": "every_amount"});
    }
    if kind != "bullet" && n > 1 {
        if rng.range(0, 2) == 0 || deep {
            input["principal_grace_periods"] = json!(rng.range(0, n - 1));
        }
        if rng.range(0, 2) == 0 {
            let share = Decimal::new(rng.range(1, 60) as i64, 2);
            input["balloon_amount"] = json!((principal * share).round_dp(places).to_string());
        }
    }
    input
}

/// Every schedule of the grid is returned with the exact guarantees of R42, or refused with
/// `FM-E008` or `FM-E023`; at s = s0 with q < 28 no schedule is `FM-E008` (R42 proof (c)).
#[test]
fn ac38_every_schedule_meets_the_guarantees_exactly() {
    let mut rng = Rng(20_261_229);
    let count = test_profile::pick(240, 24);
    let (mut returned, mut refused) = (0, 0);
    for _ in 0..count {
        let input = random_schedule(&mut rng);
        let out = match run(SCHEDULE, &input.to_string()) {
            Ok(out) => out,
            Err(e) => {
                assert!(
                    ["FM-E008", "FM-E023"].contains(&e.code()),
                    "{input}: {} {e}",
                    e.code()
                );
                assert!(
                    !(e.code() == "FM-E008" && input["regime"] == "analytical"),
                    "{input}: FM-E008 at the derived scale"
                );
                refused += 1;
                continue;
            }
        };
        returned += 1;
        let value = &out["value"];
        let places = value["scale"].as_u64().expect("scale") as u32;
        let rows = value["rows"].as_array().unwrap();
        let mut principal_sum = Decimal::ZERO;
        let mut opening = num(&input["principal"]);
        let kind = input["amortisation_type"].as_str().unwrap();
        let grace = input["principal_grace_periods"].as_u64().unwrap_or(0) as usize;
        let n = input["number_of_instalments"].as_u64().unwrap() as usize;
        let mut regular: Option<Decimal> = None;
        for (k, row) in rows.iter().enumerate() {
            let (pay, interest, principal, closing) = (
                num(&row["instalment"]),
                num(&row["interest_portion"]),
                num(&row["principal_portion"]),
                num(&row["outstanding_balance"]),
            );
            for x in [pay, interest, principal, closing] {
                assert!(on_grid(x, places), "{input}: row {k} {x} off 10^-{places}");
            }
            assert_eq!(pay, interest + principal, "{input}: row {k}");
            assert_eq!(closing, opening - principal, "{input}: row {k}");
            principal_sum += principal;
            opening = closing;
            let amortising = k >= grace && k + 1 < n;
            if kind == "french" && amortising {
                let first = *regular.get_or_insert(pay);
                assert_eq!(pay, first, "{input}: row {k} is not the regular instalment");
            }
        }
        assert_eq!(opening, Decimal::ZERO, "{input}: last balance");
        assert_eq!(principal_sum, num(&input["principal"]), "{input}");
        for total in ["instalments", "interest", "principal"] {
            assert!(
                on_grid(num(&value["totals"][total]), places),
                "{input}: {total}"
            );
        }
        assert!(
            on_grid(num(&value["final_adjustment"]), places),
            "{input}: final adjustment"
        );
        assert!(
            rows.len() == n || rows.len() == n + 1,
            "{input}: {} rows",
            rows.len()
        );
    }
    assert!(
        returned >= count / 2,
        "{returned} returned, {refused} refused"
    );
}

// ---------------------------------------------------------------- AC48 (R48)

/// An exact rational of 128 bits, enough for the small contractual loans below.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Q(i128, i128);

impl Q {
    fn of(x: Decimal) -> Self {
        let x = x.normalize();
        Q(x.mantissa(), 10_i128.pow(x.scale())).reduced()
    }

    fn reduced(self) -> Self {
        fn gcd(a: i128, b: i128) -> i128 {
            if b == 0 {
                a.abs()
            } else {
                gcd(b, a % b)
            }
        }
        let g = gcd(self.0, self.1).max(1);
        let s = if self.1 < 0 { -1 } else { 1 };
        Q(s * self.0 / g, s * self.1 / g)
    }

    fn add(self, o: Self) -> Self {
        Q(
            self.0.checked_mul(o.1).unwrap() + o.0.checked_mul(self.1).unwrap(),
            self.1.checked_mul(o.1).unwrap(),
        )
        .reduced()
    }

    fn mul(self, o: Self) -> Self {
        Q(
            self.0.checked_mul(o.0).unwrap(),
            self.1.checked_mul(o.1).unwrap(),
        )
        .reduced()
    }

    fn neg(self) -> Self {
        Q(-self.0, self.1)
    }

    fn inverse(self) -> Self {
        Q(self.1, self.0).reduced()
    }
}

/// R48: the present value at the contract rate of the payments returned less the principal is
/// the discounted net rounding of interest, Σ v^(t_j) ε_j, exactly. Each ε_j is the interest
/// returned less its exact product on the balance as returned: i × D in an amortising row and
/// in the maturity row of a balloon amount, w × D in an interest-only row in advance, 0 in the
/// first amortising row in advance and in the maturity row of `bullet`.
#[test]
fn ac48_the_plan_returned_is_equivalent_up_to_the_discounted_rounding() {
    let mut checked = 0;
    for (kind, timing, grace, balloon, rate, n) in [
        ("french", "ordinary", 0, "0", "0.1", 3),
        ("french", "due", 0, "0", "0.1", 3),
        ("french", "due", 1, "0", "0.1", 3),
        ("french", "due", 0, "100", "0.1", 2),
        ("french", "due", 0, "0", "-0.1", 3),
        ("french", "ordinary", 2, "150", "0.07", 5),
        ("fixed_amortisation_schedule", "due", 1, "200", "0.03", 5),
        (
            "fixed_amortisation_schedule",
            "ordinary",
            1,
            "200",
            "0.03",
            5,
        ),
        ("bullet", "due", 0, "0", "0.1", 3),
        ("bullet", "due", 0, "0", "-0.6", 4),
        ("bullet", "ordinary", 0, "0", "0.05", 4),
    ] {
        let input = json!({"principal": "1000", "periodic_rate": rate,
                           "number_of_instalments": n, "timing": timing,
                           "amortisation_type": kind, "principal_grace_periods": grace,
                           "balloon_amount": balloon, "regime": "contractual",
                           "rounding": {"decimal_places": 2, "mode": "half_up",
                                        "applies_to": "every_amount"}});
        let input = if kind == "bullet" {
            let mut i = input;
            i.as_object_mut().unwrap().remove("principal_grace_periods");
            i.as_object_mut().unwrap().remove("balloon_amount");
            i
        } else {
            input
        };
        let out = ok(SCHEDULE, &input);
        let i = Q::of(d(rate));
        let gross = Q(1, 1).add(i);
        let v = gross.inverse();
        let w = i.mul(v);
        let mut pv = Q::of(d("1000")).neg();
        let mut rounding = Q(0, 1);
        let mut opening = Q::of(d("1000"));
        let rows = out["value"]["rows"].as_array().unwrap();
        for (k, row) in rows.iter().enumerate() {
            let t = row["time"].as_u64().unwrap() as u32;
            let mut factor = Q(1, 1);
            for _ in 0..t {
                factor = factor.mul(v);
            }
            let interest = Q::of(num(&row["interest_portion"]));
            pv = pv.add(Q::of(num(&row["instalment"])).mul(factor));
            let interest_only = kind == "bullet" && k < n || (k < grace);
            let maturity = k == n;
            let exact = if timing == "due" && interest_only {
                w.mul(opening)
            } else if timing == "due" && (k == grace || (maturity && kind == "bullet")) {
                Q(0, 1)
            } else {
                i.mul(opening)
            };
            rounding = rounding.add(interest.add(exact.neg()).mul(factor));
            opening = Q::of(num(&row["outstanding_balance"]));
        }
        assert_eq!(pv, rounding, "{input}");
        checked += 1;
    }
    assert_eq!(checked, 11);
}

// ---------------------------------------------------------------- AC50 (R41)

/// 1000 at 1% over 10,000 periods, analytical (X = 10100000, s = 20): the exact level
/// instalment exceeds 10 by about 6 × 10^-43, so it is 10 at 20 places, every interest portion
/// is 10 and every principal portion before the last is 0; the schedule is returned, the last
/// row repays 1000 and a convention names period 1 and the count 9999.
#[test]
fn ac50_principal_portions_of_zero_are_returned_and_named() {
    let input = json!({"principal": "1000", "periodic_rate": "0.01",
                       "number_of_instalments": 10000, "timing": "ordinary",
                       "amortisation_type": "french", "regime": "analytical"});
    let out = ok(SCHEDULE, &input);
    let value = &out["value"];
    assert_eq!(value["scale"], 20);
    let rows = value["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 10000);
    assert_eq!(num(&rows[0]["instalment"]), d("10"));
    assert_eq!(num(&rows[0]["principal_portion"]), Decimal::ZERO);
    assert_eq!(num(&rows[9998]["principal_portion"]), Decimal::ZERO);
    assert_eq!(num(&rows[9999]["principal_portion"]), d("1000"));
    assert!(
        conventions(&out)
            .iter()
            .any(|c| c.contains("period 1") && c.contains("9999")),
        "{:?}",
        conventions(&out)
    );
}

// ---------------------------------------------------------------- AC52 (R43, R53)

/// The number of explain steps does not depend on n, in both regimes, with one step for the
/// scale; in advance the steps of R53 are present.
#[test]
fn ac52_the_explain_is_bounded_and_names_the_scale() {
    let steps = |out: &Value| out["explain"]["steps"].as_array().unwrap().len();
    let labels = |out: &Value| -> Vec<String> {
        out["explain"]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["label"].as_str().unwrap().to_owned())
            .collect()
    };
    for regime in ["analytical", "contractual"] {
        let rounding = json!({"decimal_places": 2, "mode": "half_up",
                              "applies_to": "every_amount"});
        for (method, short, long) in [
            (
                SCHEDULE,
                json!({"number_of_instalments": 12, "amortisation_type": "french",
                       "timing": "due", "principal_grace_periods": 2}),
                json!({"number_of_instalments": 360, "amortisation_type": "french",
                       "timing": "due", "principal_grace_periods": 2}),
            ),
            (
                INSTALMENT,
                json!({"number_of_instalments": 12, "timing": "ordinary"}),
                json!({"number_of_instalments": 1200, "timing": "ordinary"}),
            ),
            (
                TERM,
                json!({"instalment": "90", "timing": "ordinary"}),
                json!({"instalment": "10.5", "timing": "ordinary"}),
            ),
        ] {
            let build = |extra: &Value| {
                let mut input = json!({"principal": "1000", "periodic_rate": "0.01",
                                       "regime": regime});
                for (k, v) in extra.as_object().unwrap() {
                    input[k] = v.clone();
                }
                if regime == "contractual" {
                    let mut r = rounding.clone();
                    if method != SCHEDULE {
                        r.as_object_mut().unwrap().remove("applies_to");
                    }
                    input["rounding"] = r;
                }
                input
            };
            let (a, b) = (ok(method, &build(&short)), ok(method, &build(&long)));
            assert_eq!(steps(&a), steps(&b), "{method} {regime}");
            let scale_steps = labels(&a).iter().filter(|l| l.starts_with("Scale")).count();
            assert_eq!(scale_steps, 1, "{method} {regime}: {:?}", labels(&a));
        }
    }
    // R53 in advance: the first amortising period after the grace period shows its interest 0,
    // paid in advance in the period before; the first interest-only row shows w = i / (1 + i).
    let input = json!({"principal": "1000", "periodic_rate": "0.1",
                       "number_of_instalments": 3, "timing": "due",
                       "amortisation_type": "french", "principal_grace_periods": 1,
                       "regime": "analytical"});
    let out = ok(SCHEDULE, &input);
    let formulas: Vec<String> = out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["formula"].as_str().unwrap_or("").to_owned())
        .collect();
    assert!(
        formulas
            .iter()
            .any(|f| f.contains("interest of the previous period paid in advance")),
        "{formulas:?}"
    );
    assert!(
        formulas.iter().any(|f| f.contains("w = i / (1 + i)")),
        "{formulas:?}"
    );
    let input = json!({"principal": "1000", "periodic_rate": "0.1",
                       "number_of_instalments": 3, "timing": "due",
                       "amortisation_type": "french", "regime": "analytical"});
    let out = ok(SCHEDULE, &input);
    let formulas = out["explain"]["steps"].to_string();
    assert!(
        formulas.contains("no interest before the first instalment"),
        "{formulas}"
    );
}

// ---------------------------------------------------------------- AC9 restated

/// The final adjustment of the analytical regime is a multiple of u and, for i ≥ 0, at most
/// u × Σ_(m=0)^(n−g−1) (1 + i)^m in magnitude (Migration impact; AC22 with u in place of
/// u / 2, since the instalment is rounded too). Measured on a grid of long loans.
#[test]
fn ac9_restated_the_analytical_final_adjustment_is_bounded() {
    let mut largest = Decimal::ZERO;
    for (rate, n) in [
        ("0.001", 10000),
        ("0.005", 360),
        ("0.01", 1200),
        ("0.05", 400),
        ("0.1", 200),
        ("0", 9999),
    ] {
        let input = json!({"principal": "150000", "periodic_rate": rate,
                           "number_of_instalments": n, "timing": "ordinary",
                           "amortisation_type": "french", "regime": "analytical"});
        let out = ok(SCHEDULE, &input);
        let s = out["value"]["scale"].as_u64().unwrap() as u32;
        let u = Decimal::new(1, s);
        let adjustment = num(&out["value"]["final_adjustment"]).abs();
        // u × Σ (1 + i)^m, bounded above in decimals: (1 + i)^n ≤ e^(n i) is not needed, the
        // sum is accumulated directly at 28 digits and rounded up by one unit of u.
        let gross = Decimal::ONE + d(rate);
        let (mut power, mut sum) = (Decimal::ONE, Decimal::ZERO);
        for _ in 0..n {
            sum += power;
            power = power.checked_mul(gross).unwrap_or(Decimal::MAX);
            if power == Decimal::MAX {
                break;
            }
        }
        let bound = u.checked_mul(sum).unwrap_or(Decimal::MAX) + u;
        assert!(adjustment <= bound, "{input}: {adjustment} > {bound}");
        largest = largest.max(adjustment / u);
    }
    // The measured value, in units of u, for the methodology page and the migration guide.
    println!("AC9 restated: largest |final_adjustment| = {largest} u");
}

// ---------------------------------------------------------------- AC36 (R50, R51)

/// Exactly one `FM-W024` at the rate field in the three methods at −10%, none at 0 or 10%; the
/// message states what changes and never that a guarantee fails.
#[test]
fn ac36_a_negative_rate_is_one_warning_in_the_three_methods() {
    for rate in ["-0.1", "0", "0.1"] {
        for (method, extra) in [
            (
                INSTALMENT,
                json!({"number_of_instalments": 3, "timing": "due"}),
            ),
            (
                SCHEDULE,
                json!({"number_of_instalments": 3, "timing": "ordinary",
                       "amortisation_type": "french"}),
            ),
            (TERM, json!({"instalment": "400", "timing": "ordinary"})),
        ] {
            let mut input = json!({"principal": "1000", "periodic_rate": rate,
                                   "regime": "analytical"});
            for (k, v) in extra.as_object().unwrap() {
                input[k] = v.clone();
            }
            let out = ok(method, &input);
            let count = warning_codes(&out)
                .iter()
                .filter(|c| *c == "FM-W024")
                .count();
            assert_eq!(count, usize::from(rate == "-0.1"), "{method} {rate}");
            if rate == "-0.1" {
                let warning = out["diagnostics"]["warnings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|w| w["code"] == "FM-W024")
                    .unwrap();
                assert_eq!(warning["pointer"], "/periodic_rate", "{method}");
                let message = warning["message"].as_str().unwrap();
                for forbidden in ["fail", "does not close", "not exact"] {
                    assert!(!message.contains(forbidden), "{method}: {message}");
                }
                assert!(
                    message.contains("-0.1") || message.contains("−0.1"),
                    "{message}"
                );
            }
        }
    }
    // Form (a): the pointer is /rate; a warning has one pointer, so the message names
    // `compounding` and `payment_frequency` (R50).
    let input = json!({"principal": "1000", "rate": "-0.12", "compounding": "monthly",
                       "payment_frequency": "monthly", "number_of_instalments": 3,
                       "timing": "ordinary", "regime": "analytical"});
    let out = ok(INSTALMENT, &input);
    let warning = &out["diagnostics"]["warnings"][0];
    assert_eq!(warning["code"], "FM-W024");
    assert_eq!(warning["pointer"], "/rate");
    let message = warning["message"].as_str().unwrap();
    assert!(
        message.contains("`compounding` and `payment_frequency`"),
        "{message}"
    );
}

// ---------------------------------------------------------------- AC41 (R43)

/// No convention, step label, message or schema description of the three methods claims
/// conformity to a law, a standard or the practice of a bank.
#[test]
fn ac41_no_text_claims_conformity() {
    const FORBIDDEN: [&str; 4] = ["complian", "conform", "as required by", "as the bank"];
    let check = |what: &str, text: &str| {
        let lower = text.to_lowercase();
        for word in FORBIDDEN {
            assert!(!lower.contains(word), "{what}: {text}");
        }
    };
    for method in [INSTALMENT, SCHEDULE, TERM] {
        check(
            method,
            &fairmark_core::input_schema(method).unwrap().to_string(),
        );
        check(
            method,
            &fairmark_core::output_schema(method).unwrap().to_string(),
        );
    }
    let inputs = [
        (
            INSTALMENT,
            json!({"principal": "1000", "periodic_rate": "-0.1", "number_of_instalments": 3,
                   "timing": "due", "regime": "analytical"}),
        ),
        (
            SCHEDULE,
            json!({"principal": "1000", "periodic_rate": "0.1", "number_of_instalments": 3,
                   "timing": "due", "amortisation_type": "bullet",
                   "regime": "contractual",
                   "rounding": {"decimal_places": 2, "mode": "half_up",
                                "applies_to": "every_amount"}}),
        ),
        (
            SCHEDULE,
            json!({"principal": "1000", "periodic_rate": "0.1", "number_of_instalments": 3,
                   "timing": "ordinary", "amortisation_type": "french",
                   "regime": "contractual",
                   "rounding": {"decimal_places": 2, "mode": "half_up",
                                "applies_to": "constant_amount"}}),
        ),
        (
            TERM,
            json!({"principal": "1000", "periodic_rate": "0.1", "instalment": "402.11",
                   "timing": "ordinary", "regime": "contractual",
                   "rounding": {"decimal_places": 2, "mode": "half_up"}}),
        ),
    ];
    for (method, input) in inputs {
        let out = ok(method, &input);
        check(method, &out["explain"].to_string());
        check(method, &out["diagnostics"].to_string());
        assert_eq!(out["value"]["regime"], input["regime"], "{method}");
    }
}

// ---------------------------------------------------------------- R40, limits of the scale

/// When the places of the principal raise the analytical scale above s0, the bound of R42 (c)
/// is not guaranteed: an amount beyond the decimal range is `FM-E008`, whose fix names the
/// amount and its places. 900000000000000000.1234567891 at 900% over 3 periods: X = 3 × P × 10
/// = 2.7 × 10^19, q = 20, s0 = 8, raised to 10; the instalment, about 8.1 × 10^18, needs 29
/// digits beyond 7.9 × 10^28 at 10 places (by hand).
#[test]
fn r40_an_amount_beyond_the_range_at_a_raised_scale_names_the_amount() {
    for (method, extra) in [
        (INSTALMENT, json!({})),
        (SCHEDULE, json!({"amortisation_type": "french"})),
    ] {
        let mut input = json!({"principal": "900000000000000000.1234567891",
                               "periodic_rate": "9", "number_of_instalments": 3,
                               "timing": "ordinary", "regime": "analytical"});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        let e = run(method, &input.to_string()).unwrap_err();
        assert_eq!(e.code(), "FM-E008", "{method}");
        let report = serde_json::to_value(e.to_report()).unwrap();
        let fix = report["fix"].as_str().unwrap();
        assert!(
            fix.contains("raised from 8 by `principal` (10 decimal places)"),
            "{method}: {fix}"
        );
    }
}

/// R21 and R41 (review of pull request #603, B1): a last principal portion or instalment of zero
/// or below under `analytical` is refused like every other analytical refusal, at
/// `/number_of_instalments` with `/regime` in `pointers`, since the scale is derived. 1E-28 at
/// −60% over one period in arrears: the scale is 28, the interest −0.6 × 10^-28 rounds half even
/// to −1 × 10^-28 and the last instalment is 0.
#[test]
fn b1_an_analytical_last_instalment_of_zero_points_at_the_number_of_instalments() {
    let input = json!({"principal": "1E-28", "periodic_rate": "-0.6", "number_of_instalments": 1,
                       "timing": "ordinary", "amortisation_type": "french",
                       "regime": "analytical"});
    let e = run(SCHEDULE, &input.to_string()).unwrap_err();
    assert_eq!(e.code(), "FM-E023");
    let report = serde_json::to_value(e.to_report()).unwrap();
    assert_eq!(report["pointer"], "/number_of_instalments");
    assert_eq!(
        report["pointers"],
        json!(["/number_of_instalments", "/regime"])
    );
    let message = report["message"].as_str().unwrap();
    assert!(message.contains("analytical scale"), "{message}");
    assert!(message.contains("would be zero or negative"), "{message}");
}

/// R45 item 1 (review of pull request #603, S7): an instalment with more places than any
/// `rounding` can declare (6) is refused under `contractual`, and the fix suggests `regime`
/// `analytical`; with at most 6 places it asks to declare them.
#[test]
fn s7_an_instalment_beyond_six_places_points_to_the_analytical_regime() {
    let fix = |instalment: &str| {
        let input = json!({"principal": "1000", "periodic_rate": "0.1", "instalment": instalment,
                           "timing": "ordinary", "regime": "contractual",
                           "rounding": {"decimal_places": 2, "mode": "half_up"}});
        let e = run(TERM, &input.to_string()).unwrap_err();
        assert_eq!(e.code(), "FM-E001");
        let report = serde_json::to_value(e.to_report()).unwrap();
        assert_eq!(report["pointer"], "/instalment");
        report["fix"].as_str().unwrap().to_owned()
    };
    let long = fix("402.1148036");
    assert!(long.contains("use `regime` `analytical`"), "{long}");
    assert!(long.contains("7 decimal places"), "{long}");
    let short = fix("402.115");
    assert!(short.contains("declare the places it has"), "{short}");
    assert!(!short.contains("analytical"), "{short}");
}
