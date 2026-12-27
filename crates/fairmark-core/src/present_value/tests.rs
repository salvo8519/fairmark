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

/// SPEC-0016 R38, AC37 (ADR 0019 P2): a sum shown whose exact value lies halfway between two
/// decimals is decided by the exact fallback, never by the fixed width. −10^-28 at t = 0 and
/// −10^-28 / 2 at t = 1 (rate 1) sum to exactly −1.5 × 10^-28: half to even gives −2 × 10^-28;
/// the decimal sum of the rounded terms would give −10^-28 (the second term rounds to 0).
#[test]
fn r38_a_sum_at_a_halfway_point_takes_the_exact_route() {
    let mut sum = ValueSum::default();
    for t in [0, 1] {
        let factor = CompoundingFactor::periodic(dec("1"), Decimal::from(t)).unwrap();
        sum.add(dec("-0.0000000000000000000000000001"), &factor, true);
    }
    let (rounded, route) = sum.rounded().unwrap();
    assert_eq!(
        rounded,
        crate::wide::Rounded::Value(dec("-0.0000000000000000000000000002"))
    );
    assert_eq!(route, crate::wide::Route::Exact);
    // A sum that the bound decides stays on the fixed width: 55 + 60 = 115 at 10%.
    let mut sum = ValueSum::default();
    for (amount, t) in [("50", 1), ("60", 0)] {
        let factor = CompoundingFactor::periodic(dec("0.1"), Decimal::from(t)).unwrap();
        sum.add(dec(amount), &factor, false);
    }
    assert_eq!(
        sum.rounded().unwrap(),
        (
            crate::wide::Rounded::Value(dec("115")),
            crate::wide::Route::FixedWidth
        )
    );
}

/// SPEC-0016 R38: the exact fallback of a long sum over one period base is Horner's rule; it
/// equals the sum of the exact terms, term by term.
#[test]
fn r38_the_exact_sum_over_one_base_equals_the_sum_term_by_term() {
    let rate = dec("0.0731");
    let mut sum = ValueSum::default();
    let mut by_terms = crate::wide::Exact::of(Decimal::ZERO);
    let base = crate::wide::Exact::one().add(&crate::wide::Exact::of(rate));
    for (t, amount) in [(3, "-17.5"), (0, "-1000"), (7, "-0.001"), (1, "-250")] {
        let factor = CompoundingFactor::periodic(rate, Decimal::from(t)).unwrap();
        sum.add(dec(amount), &factor, true);
        let term = crate::wide::Exact::of(dec(amount))
            .div(&base.powi(t as u32))
            .unwrap();
        by_terms = by_terms.add(&term);
    }
    assert_eq!(sum.exact_value().round(), by_terms.round());
    assert!(sum.exact_value().compare(&by_terms).is_eq());
}

/// Mutants of the advisory run of #557 (`exact_sum_of`): factors of two period bases are summed
/// term by term, never by Horner's rule over one of them. 100 / 1.1^2 + 50 / 1.2 =
/// 124.31129476584022038567493113 rounded once (Python `fractions`).
#[test]
fn the_exact_sum_over_two_bases_is_summed_term_by_term() {
    let mut sum = ValueSum::default();
    for (amount, rate, t) in [("100", "0.1", 2), ("50", "0.2", 1)] {
        let factor = CompoundingFactor::periodic(dec(rate), Decimal::from(t)).unwrap();
        sum.add(dec(amount), &factor, true);
    }
    assert_eq!(
        sum.exact_value().round(),
        crate::wide::Rounded::Value(dec("124.31129476584022038567493113"))
    );
}

/// Missed mutant of the nightly run on `main` (`ValueSum::held`, `>=` replaced by `<`): a sum
/// of class 1 whose bound at the fixed width is weaker than `2^-200` is held from its exact
/// form, never from the fixed width. Sums of one sign keep a bound of `2^-200` or tighter, so
/// the bound is weakened by a cancellation, which [`ValueSum::add`] admits: 1 / 3 less
/// 0.3333333333333333333333333333 is exactly 1 / (3 × 10^28) (Python `fractions`:
/// `Fraction(1, 3) - Fraction(3333333333333333333333333333, 10**28)`), and the difference of the
/// two terms held at 256 bits loses the leading bits that cancel, about 93. The value held is
/// within `2^-199` of the exact sum, the contract of `held`.
#[test]
fn a_sum_with_a_weak_bound_is_held_from_its_exact_form() {
    use crate::wide::Exact;
    let third = CompoundingFactor::periodic(dec("2"), Decimal::ONE).unwrap();
    let mut sum = ValueSum::default();
    sum.add(dec("1"), &third, true);
    sum.add(
        dec("-0.3333333333333333333333333333"),
        &CompoundingFactor::one(),
        true,
    );
    let expected = Exact::one()
        .div(&Exact::of(dec("30000000000000000000000000000")))
        .unwrap();
    assert!(sum.exact_value().compare(&expected).is_eq());
    let held = sum.held().unwrap().to_exact().unwrap();
    let error = held.sub(&expected);
    let magnitude = if error.compare(&Exact::of(Decimal::ZERO)).is_lt() {
        error.neg()
    } else {
        error
    };
    let scaled = magnitude.mul(&Exact::of(Decimal::TWO).powi(199));
    assert!(
        scaled.compare(&expected).is_le(),
        "the value held is not within 2^-199 of the exact sum"
    );
}

/// Mutants of the advisory run of #557 (`exact_sum_of`): a factor that is a product of
/// different period rates (a curve) is never read as a power of its last base. 132 / (1.1 ×
/// 1.2) = 100 exactly; read as 132 / 1.2 it would be 110.
#[test]
fn the_exact_sum_of_a_curve_factor_is_its_product() {
    let factor = CompoundingFactor::one()
        .then(dec("0.1"))
        .unwrap()
        .then(dec("0.2"))
        .unwrap();
    let mut sum = ValueSum::default();
    sum.add(dec("132"), &factor, true);
    assert_eq!(
        sum.exact_value().round(),
        crate::wide::Rounded::Value(dec("100"))
    );
}
