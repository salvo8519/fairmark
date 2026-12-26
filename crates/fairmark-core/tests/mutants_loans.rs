//! Mutants of `loans.rs` missed by the weekly mutation testing run of 2026-11-22 (run
//! 44972766259, shard 4; issue #368).

use std::str::FromStr;

use fairmark_core::run;
use rust_decimal::Decimal;
use serde_json::{json, Value};

/// The step of the explain whose label is `label`.
fn step<'a>(out: &'a Value, label: &str) -> &'a Value {
    out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["label"] == label)
        .unwrap_or_else(|| panic!("no step {label:?}"))
}

/// `number_of_instalments`: when the logarithms give one instalment too few, the balance
/// recurrence adds it, and the final instalment is the amount owed on its payment date.
/// 1 at a periodic rate of 5 (500%) repaid by 5.999999999999999999985: n* is 1 + 7.0 × 10^-21,
/// within 10^-20 of 1, so the candidate is 1; but b_1 = 1 × 6 = 6 exceeds the instalment by
/// 1.5 × 10^-20, more than the tolerance 1 × 10^-20, so the recurrence goes up to k = 2:
/// b_2 = (6 − 5.999999999999999999985) × 6 = 9 × 10^-20, the final instalment (exact, by hand).
/// Since issue #561 the amounts owed are exact, and the case of 20,000 at 5% repaid by
/// 1000.0000235424873127452507414, where the rounded recurrence went up to 361, repays in 360
/// (Python `fractions`): the logarithms were right.
#[test]
fn the_recurrence_adds_the_instalment_the_logarithms_miss() {
    let input = json!({"principal": "1", "periodic_rate": "5", "timing": "ordinary",
                       "instalment": "5.999999999999999999985"});
    let out = run("loans.number_of_instalments", &input.to_string()).unwrap();
    let v = &out["value"];
    let n_star = Decimal::from_str(v["exact_number_of_periods"].as_str().unwrap()).unwrap();
    assert!((n_star - Decimal::ONE).abs() <= Decimal::from_str("1e-20").unwrap());
    assert_eq!(v["number_of_instalments"], 2);
    assert_eq!(v["final_instalment"], "0.00000000000000000009");
    let formula = step(&out, "Final instalment (amount owed on its payment date)")["formula"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(formula.contains("for k = 2 to 2; final = b_2"), "{formula}");
    let input = json!({"principal": "20000", "periodic_rate": "0.05", "timing": "ordinary",
                       "instalment": "1000.0000235424873127452507414"});
    let out = run("loans.number_of_instalments", &input.to_string()).unwrap();
    assert_eq!(out["value"]["number_of_instalments"], 360);
    assert_eq!(
        out["value"]["final_instalment"],
        "1000.0000235424873127106412629"
    );
}

/// `amortisation_schedule`: the last period of a loan with a balloon amount opens with the
/// closing balance of the period before it; a loan of one period opens with the principal.
#[test]
fn the_balloon_period_opens_with_the_previous_closing_balance() {
    for (n, formula) in [(3, "closing balance of period 2"), (1, "the principal")] {
        let input = json!({"principal": "1000", "periodic_rate": "0.01",
                           "number_of_instalments": n, "timing": "ordinary",
                           "amortisation_type": "french", "balloon_amount": "100"});
        let out = run("loans.amortisation_schedule", &input.to_string()).unwrap();
        let label = format!("Period {n}: opening balance (balloon amount included)");
        assert_eq!(step(&out, &label)["formula"], formula, "{n}");
    }
}

// ---------------------------------------------------------------- mutation testing of #484

/// The convention of the one rounding (SPEC-0015 decision D12), as `explain.conventions`
/// shows it.
const ROUNDING: &str = "each result is computed exactly and rounded once to a decimal (at most \
                        28 decimal places, 96-bit mantissa), a tie to the even last digit";

/// The convention of the series (SPEC-0015 decision D13), as `explain.conventions` shows it.
const SERIES: &str = "logarithms, exponentials and fractional powers are computed at 256 bits \
                      with 60 terms (logarithm) and 50 terms (exponential), and are within one \
                      unit of the last digit";

fn conventions(out: &Value) -> Vec<String> {
    serde_json::from_value(out["explain"]["conventions"].clone()).unwrap()
}

/// Constitution II, SPEC-0015 decisions D12 and D13: `loans.number_of_instalments` with a
/// rate per period (no conversion) reports the series when the rate is not zero (the two
/// logarithms) and not when it is (the limit form P / A), and the one rounding only when the
/// instalments are due (the principal one period before the first, a division rounded once).
#[test]
fn d12_number_of_instalments_names_the_building_blocks_it_used() {
    for (rate, timing, rounding, series) in [
        ("0.01", "ordinary", false, true),
        ("0.01", "due", true, true),
        ("0", "ordinary", false, false),
    ] {
        let input = json!({"principal": "10000", "periodic_rate": rate, "timing": timing,
                           "instalment": "500"});
        let out = run("loans.number_of_instalments", &input.to_string()).unwrap();
        let used = conventions(&out);
        assert_eq!(
            used.iter().any(|c| c == ROUNDING),
            rounding,
            "{input}: {used:#?}"
        );
        assert_eq!(
            used.iter().any(|c| c == SERIES),
            series,
            "{input}: {used:#?}"
        );
    }
}

/// SPEC-0009, relabelled by `tvm::level_factor_steps`: the annuity factor of level payments
/// is written without `(1 + 0)`, `[1 − (1 + i)^−n] / i`, and `× (1 + i)` when the
/// instalments are due.
#[test]
fn the_level_annuity_factor_steps_carry_the_level_labels_and_formulas() {
    for (timing, label, formula) in [
        (
            "ordinary",
            "Annuity factor (level payments)",
            "[1 − (1 + 0.01)^−12] / 0.01",
        ),
        (
            "due",
            "Annuity due factor (level payments)",
            "[1 − (1 + 0.01)^−12] / 0.01 × (1 + 0.01)",
        ),
    ] {
        let input = json!({"principal": "10000", "periodic_rate": "0.01", "timing": timing,
                           "number_of_instalments": 12});
        let out = run("loans.instalment", &input.to_string()).unwrap();
        assert_eq!(step(&out, label)["formula"], formula, "{timing}");
    }
}

/// SPEC-0015 decision D27: an amortisation schedule beyond the decimal range names the
/// rounding first only when the same schedule without rounding fits. A principal of 7 × 10^28
/// at 50% a period overflows with and without rounding, so the principal comes first.
#[test]
fn d27_an_overflow_that_rounding_does_not_cause_names_the_principal_first() {
    let input = json!({"principal": "70000000000000000000000000000", "periodic_rate": "0.5",
                       "number_of_instalments": 12, "timing": "ordinary",
                       "amortisation_type": "french",
                       "rounding": {"decimal_places": 2, "mode": "half_up"}});
    let e = run("loans.amortisation_schedule", &input.to_string()).unwrap_err();
    assert_eq!(e.code(), "FM-E008");
    let report = serde_json::to_value(e.to_report()).unwrap();
    assert_eq!(report["pointer"], "/principal", "{report}");
}

/// AGENTS.md and constitution II, SPEC-0015 decision D12: every convention that changes a
/// number is reported. At a rate other than zero `loans.instalment` and a `french`
/// `loans.amortisation_schedule` compute the level annuity factor exactly and round it once,
/// so the one rounding is reported in form (b) too, where no conversion of the rate reports
/// it, for both timings, and once in form (a). At a rate of zero (the limit form) and for a
/// `fixed_amortisation_schedule`, which uses no annuity factor, it is not.
#[test]
fn d12_the_level_annuity_factor_reports_the_one_rounding() {
    let count = |out: &Value| conventions(out).iter().filter(|c| *c == ROUNDING).count();
    for (input, expected) in [
        (
            json!({"principal": "10000", "periodic_rate": "0.01", "timing": "ordinary",
                   "number_of_instalments": 12}),
            1,
        ),
        (
            json!({"principal": "10000", "periodic_rate": "0.01", "timing": "due",
                   "number_of_instalments": 12, "balloon_amount": "1000"}),
            1,
        ),
        (
            json!({"principal": "10000", "rate": "0.12", "compounding": "monthly",
                   "payment_frequency": "monthly", "timing": "ordinary",
                   "number_of_instalments": 12}),
            1,
        ),
        (
            json!({"principal": "10000", "periodic_rate": "0", "timing": "ordinary",
                   "number_of_instalments": 12}),
            0,
        ),
    ] {
        let out = run("loans.instalment", &input.to_string()).unwrap();
        assert_eq!(count(&out), expected, "{input}: {:#?}", conventions(&out));
    }
    for (kind, expected) in [("french", 1), ("fixed_amortisation_schedule", 0)] {
        let input = json!({"principal": "10000", "periodic_rate": "0.01", "timing": "ordinary",
                           "number_of_instalments": 12, "amortisation_type": kind});
        let out = run("loans.amortisation_schedule", &input.to_string()).unwrap();
        assert_eq!(count(&out), expected, "{input}: {:#?}", conventions(&out));
    }
}

/// SPEC-0015 decision D27: an amortisation schedule beyond the decimal range names the
/// balloon amount among the fields to change when a `french` schedule has one.
#[test]
fn d27_an_overflow_with_a_balloon_names_the_balloon_amount() {
    let input = json!({"principal": "70000000000000000000000000000", "periodic_rate": "0.5",
                       "number_of_instalments": 12, "timing": "ordinary",
                       "amortisation_type": "french", "balloon_amount": "1000"});
    let e = run("loans.amortisation_schedule", &input.to_string()).unwrap_err();
    assert_eq!(e.code(), "FM-E008");
    let report = serde_json::to_value(e.to_report()).unwrap();
    assert_eq!(
        report["pointers"],
        json!([
            "/principal",
            "/periodic_rate",
            "/number_of_instalments",
            "/balloon_amount"
        ]),
        "{report}"
    );
}
