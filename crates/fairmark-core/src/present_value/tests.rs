//! The errors, the text and the explain steps of the shared present value function
//! (SPEC-0015 R1, R2, R7, R9, R13). The numbers are tested against the reference in
//! `crates/fairmark-core/tests/present_value.rs`.

use rust_decimal::Decimal;

use super::*;
use crate::error::{beyond_range, Reason};

fn dec(text: &str) -> Decimal {
    Decimal::from_str_exact(text).expect("a decimal")
}

#[test]
fn r1_the_domain_rule_is_one_function_for_rates_and_present_values() {
    for (rate, compounding, inside) in [
        ("-1", Compounding::Annual, false),
        ("-0.9999999999999999999999999999", Compounding::Annual, true),
        ("-4", Compounding::Quarterly, false),
        (
            "-3.9999999999999999999999999999",
            Compounding::Quarterly,
            true,
        ),
        ("-12", Compounding::Monthly, false),
        ("-1000", Compounding::Continuous, true),
    ] {
        assert_eq!(in_domain(dec(rate), compounding), inside, "{rate}");
        assert_eq!(
            crate::rates::in_domain(dec(rate), compounding),
            inside,
            "{rate}"
        );
    }
}

#[test]
fn refusals_become_the_errors_of_the_engine() {
    let out_of_domain: FairmarkError = CompoundingFactor::periodic(dec("-1"), Decimal::ONE)
        .unwrap_err()
        .into();
    assert_eq!(out_of_domain.code(), "FM-E003");
    // R2: `FM-E008` at the rate, with the contract of plan section A, never `FM-E003`.
    let below: FairmarkError = CompoundingFactor::dated(
        dec("-3.9999999999999999999999999999"),
        Some(4),
        Decimal::ONE,
    )
    .unwrap_err()
    .into();
    assert_eq!(below.code(), "FM-E008");
    let details = below.details();
    assert_eq!(details.pointer.as_deref(), Some("/rate"));
    assert_eq!(details.reason, Some(Reason::Range));
    assert_eq!(
        details.expected,
        ["a rate whose base 1 + rate / 4 is at least 10^-28"]
    );
    assert!(details.fix.unwrap().starts_with("raise the rate"));
    let growth: FairmarkError = Annuity {
        rate: dec("0.05"),
        growth: dec("-1"),
        periods: 3,
        due: false,
    }
    .factor()
    .unwrap_err()
    .into();
    assert_eq!(growth.code(), "FM-E001");
    assert_eq!(growth.details().pointer.as_deref(), Some("/growth"));
    let defect: FairmarkError = CompoundingFactor::one()
        .half_period(dec("0.05"))
        .unwrap()
        .then(dec("0.05"))
        .unwrap_err()
        .into();
    assert_eq!(defect.code(), "FM-E012");
}

#[test]
fn r9_the_formula_shows_the_division_performed() {
    let text = |amount: &str, factor: &CompoundingFactor| {
        present_value(dec(amount), factor).unwrap().formula
    };
    let periodic = CompoundingFactor::periodic(dec("0.05"), dec("1000")).unwrap();
    assert_eq!(text("1000000", &periodic), "1000000 / (1 + 0.05)^1000");
    let curve = CompoundingFactor::one()
        .then(dec("0.05"))
        .unwrap()
        .then(dec("0.06"))
        .unwrap();
    assert_eq!(text("100", &curve), "100 / [(1 + 0.05) × (1 + 0.06)]");
    let mid = curve.half_period(dec("0.07")).unwrap();
    assert_eq!(
        text("100", &mid),
        "100 / [(1 + 0.05) × (1 + 0.06) × (1 + 0.07)^0.5]"
    );
    assert_eq!(text("100", &CompoundingFactor::one()), "100 / 1");
    let monthly = CompoundingFactor::dated(dec("0.12"), Some(12), dec("2")).unwrap();
    assert_eq!(text("100", &monthly), "100 / (1 + 0.12 / 12)^24");
    let fractional = CompoundingFactor::dated(dec("0.12"), Some(12), dec("0.4")).unwrap();
    assert_eq!(text("100", &fractional), "100 / (1 + 0.12 / 12)^(12 × 0.4)");
    let annual = CompoundingFactor::periodic(dec("0.12"), dec("0.5")).unwrap();
    assert_eq!(text("100", &annual), "100 / (1 + 0.12)^0.5");
    let continuous = CompoundingFactor::dated(dec("0.12"), None, dec("0.4")).unwrap();
    assert_eq!(text("100", &continuous), "100 / e^(0.12 × 0.4)");
    let before = CompoundingFactor::periodic(dec("0.05"), dec("-3")).unwrap();
    assert_eq!(text("100", &before), "100 / (1 + 0.05)^(-3)");
}

/// Rule 8 and ADR 0019 C6: every decimal of a formula is written in its canonical text, so a
/// value held with trailing zeros, as an amount of two places or a rate read from `"0.050"`,
/// reads as the same number everywhere in the result.
#[test]
fn rule_8_the_formula_writes_every_decimal_in_canonical_text() {
    let text = |amount: &str, factor: &CompoundingFactor| {
        present_value(dec(amount), factor).unwrap().formula
    };
    let periodic = CompoundingFactor::periodic(dec("0.050"), dec("1000")).unwrap();
    assert_eq!(text("1000.00", &periodic), "1000 / (1 + 0.05)^1000");
    let mid = CompoundingFactor::one()
        .then(dec("0.0600"))
        .unwrap()
        .half_period(dec("0.070"))
        .unwrap();
    assert_eq!(
        text("100.50", &mid),
        "100.5 / [(1 + 0.06) × (1 + 0.07)^0.5]"
    );
    let fractional = CompoundingFactor::dated(dec("0.120"), Some(12), dec("0.40")).unwrap();
    assert_eq!(text("0.00", &fractional), "0 / (1 + 0.12 / 12)^(12 × 0.4)");
    let annual = CompoundingFactor::periodic(dec("0.10"), dec("0.50")).unwrap();
    assert_eq!(text("-2.0", &annual), "-2 / (1 + 0.1)^0.5");
    let continuous = CompoundingFactor::dated(dec("0.120"), None, dec("0.40")).unwrap();
    assert_eq!(text("100.0", &continuous), "100 / e^(0.12 × 0.4)");
    let growth: FairmarkError = Annuity {
        rate: dec("0.05"),
        growth: dec("-1.50"),
        periods: 3,
        due: false,
    }
    .factor()
    .unwrap_err()
    .into();
    assert!(
        growth.to_string().contains("`/growth` is -1.5:"),
        "{growth}"
    );
}

#[test]
fn rule_4_the_reported_discount_factor_is_the_present_value_of_one() {
    let factor = CompoundingFactor::periodic(dec("0.15"), dec("5")).unwrap();
    let df = discount_factor(&factor).unwrap();
    assert_eq!(df, present_value(Decimal::ONE, &factor).unwrap());
    assert_eq!(df.formula, "1 / (1 + 0.15)^5");
    assert_eq!(value(Decimal::ONE, &factor).unwrap(), df.value);
}

#[test]
fn r7_a_value_below_the_precision_is_zero_and_its_step_says_so() {
    let factor = CompoundingFactor::periodic(dec("0.01"), dec("6600")).unwrap();
    let pv = discount_factor(&factor).unwrap();
    assert!(pv.below_precision);
    assert_eq!(pv.value, Decimal::ZERO);
    let mut ex = Explain::new("");
    step(&mut ex, "Discount factor of period n", &pv);
    step(
        &mut ex,
        "Present value",
        &present_value(dec("100"), &CompoundingFactor::one()).unwrap(),
    );
    assert_eq!(
        ex.steps[0].label,
        format!("Discount factor of period n ({BELOW_PRECISION_STEP})")
    );
    assert_eq!(ex.steps[0].formula, "1 / (1 + 0.01)^6600");
    assert_eq!(ex.steps[0].value, Decimal::ZERO);
    assert_eq!(ex.steps[1].label, "Present value");
    // Continuous compounding with a large r t: 0, never an error (issue #302 item 1).
    let continuous = CompoundingFactor::dated(dec("10"), None, dec("300")).unwrap();
    assert!(
        present_value(dec("1000"), &continuous)
            .unwrap()
            .below_precision
    );
}

#[test]
fn r13_a_value_beyond_the_range_is_an_error_with_its_cause() {
    let factor = CompoundingFactor::periodic(dec("-0.9"), dec("40")).unwrap();
    let error = present_value(dec("100"), &factor).unwrap_err();
    assert_eq!(error.code(), "FM-E008");
    assert!(error.to_string().contains("present value"), "{error}");
    // The report a method of R13 builds for it.
    let report = beyond_range("/periods", &["/rate", "/payment"]);
    assert_eq!(report.code(), "FM-E008");
    assert!(report.to_string().contains("7.9 × 10^28"), "{report}");
    let details = report.details();
    assert_eq!(details.pointer.as_deref(), Some("/periods"));
    assert_eq!(details.reason, Some(Reason::Range));
    assert_eq!(details.pointers, ["/periods", "/rate", "/payment"]);
    assert_eq!(
        details.expected,
        ["a result of at most about 7.9 × 10^28 in absolute value"]
    );
    let fix = details.fix.unwrap();
    for field in ["periods", "rate", "payment"] {
        assert!(fix.contains(field), "{fix}");
    }
}
