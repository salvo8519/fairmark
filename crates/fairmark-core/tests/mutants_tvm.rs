//! Behaviour tests for `tvm` and `rates` written to kill the missed mutants of the first
//! mutation-testing baseline (issue #282, `tests/mutants/triage.md`). Each test cites the
//! requirement or the documented behaviour it checks (SPEC-0002, the methodology pages).
//!
//! Expected values come from sources independent of the engine: the solver iterations and
//! rates from `scripts/reference_solver.py` (Python `decimal`, 50 digits, the solver as the
//! methodology pages document it), rates chosen as the roots of a polynomial (exact by
//! construction), or the documented rules themselves. Explain formulas are checked against the
//! values the same result reports, so that the audit trail substitutes the numbers that were
//! actually used (constitution, principle II).

use fairmark_core::run;
use rust_decimal::Decimal;
use serde_json::{json, Value};

fn ok(method: &str, input: &Value) -> Value {
    run(method, &input.to_string()).unwrap_or_else(|e| panic!("{method}: {e}"))
}

fn err(method: &str, input: &Value) -> (String, String) {
    let e = run(method, &input.to_string()).expect_err("the input must be refused");
    (e.code().to_owned(), e.to_string())
}

fn dec(v: &Value) -> Decimal {
    v.as_str()
        .unwrap_or_else(|| panic!("not a decimal string: {v}"))
        .parse()
        .unwrap()
}

fn steps(out: &Value) -> Vec<(String, String, String)> {
    out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["label"].as_str().unwrap().to_owned(),
                s["formula"].as_str().unwrap().to_owned(),
                s["value"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// The formula of the step with this exact label.
fn formula(out: &Value, label: &str) -> String {
    steps(out)
        .into_iter()
        .find(|(l, _, _)| l == label)
        .unwrap_or_else(|| panic!("no step {label:?} in {:?}", steps(out)))
        .1
}

/// The value of the step with this exact label.
fn value(out: &Value, label: &str) -> Decimal {
    let found = steps(out)
        .into_iter()
        .find(|(l, _, _)| l == label)
        .unwrap_or_else(|| panic!("no step {label:?} in {:?}", steps(out)));
    found.2.parse().unwrap()
}

fn labels(out: &Value) -> Vec<String> {
    steps(out).into_iter().map(|(l, _, _)| l).collect()
}

fn assert_close(actual: Decimal, expected: &str, tolerance: &str) {
    let expected: Decimal = expected.parse().unwrap();
    let tolerance: Decimal = tolerance.parse().unwrap();
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} is not within {tolerance} of {expected}"
    );
}

// ------------------------------------------------------------- IRR solver (SPEC-0002 R8, R9)

/// SPEC-0002 R9, tvm-irr.md "Solver" step 3 and its example (`newton 5`): one root interval,
/// Newton's method from the default guess 0.10 converges inside it. Newton's method converges
/// quadratically, so the documented stopping rule (step at most 1e-18) is met after 5 steps;
/// `scripts/reference_solver.py` gives the same count and rate at 50 digits. A wrong
/// derivative or a rejected Newton result shows as more iterations or as `bisection`.
#[test]
fn irr_documented_example_converges_by_newton_in_five_iterations() {
    let out = ok(
        "tvm.irr",
        &json!({"cash_flows": ["-1000", "300", "400", "500"]}),
    );
    let v = &out["value"];
    assert_eq!(v["solver"], "newton");
    assert_eq!(v["iterations"], 5);
    assert_eq!(v["uniqueness_verified"], true);
    assert_close(
        dec(&v["irr"]),
        "0.088963394693349935317765679686868942760827791027568",
        "1e-26",
    );
    assert_eq!(
        formula(&out, "Internal rate of return"),
        "newton, 5 iterations"
    );
}

/// SPEC-0002 R9, tvm-irr.md "Solver" step 3: with no root interval on the grid and one sign
/// change, Newton's method from the guess is accepted when it converges. The flows -1, 20 have
/// the single rate 19 (1 + r = 20), outside the grid [-0.99, 10]: no root is isolated, and the
/// rate is still returned. Reference: 11 Newton iterations from 0.10
/// (`scripts/reference_solver.py`).
#[test]
fn irr_outside_the_grid_is_found_by_newton_from_the_guess() {
    let out = ok("tvm.irr", &json!({"cash_flows": ["-1", "20"]}));
    let v = &out["value"];
    assert_eq!(v["solver"], "newton");
    assert_eq!(v["iterations"], 11);
    assert_eq!(v["uniqueness_verified"], true);
    assert_close(dec(&v["irr"]), "19", "1e-24");
    // No root interval or grid root is reported: the grid isolated none.
    assert!(
        !labels(&out).iter().any(|l| l.starts_with("Root")),
        "{:?}",
        labels(&out)
    );
}

/// SPEC-0002 R9, tvm-irr.md "Solver" step 3: Newton's result is accepted only inside the root
/// interval. The flows are the coefficients of -(x − 1.11)(x − 1.12)(x − 1.53), x = 1 + r, so
/// the rates are 0.11, 0.12 and 0.53 exactly. The grid isolates 0.53 in [0.50, 0.55] (the pair
/// 0.11, 0.12 lies inside one grid step); Newton's method from 0.10 converges to 0.11, below
/// the interval (`scripts/reference_solver.py`), so bisection inside the interval gives 0.53.
#[test]
fn irr_newton_result_below_the_interval_falls_back_to_bisection() {
    let out = ok(
        "tvm.irr",
        &json!({"cash_flows": ["-1", "3.76", "-4.6551", "1.902096"]}),
    );
    let v = &out["value"];
    assert_eq!(v["solver"], "bisection");
    assert_eq!(v["uniqueness_verified"], false);
    assert_close(dec(&v["irr"]), "0.53", "1e-17");
}

/// As above with the pair above the interval: rates 0.21, 0.61 and 0.62 exactly (flows of
/// -(x − 1.21)(x − 1.61)(x − 1.62)). The grid isolates 0.21 in [0.20, 0.25]; Newton's method
/// from the guess 0.60 converges to 0.61, above the interval, so bisection gives 0.21.
#[test]
fn irr_newton_result_above_the_interval_falls_back_to_bisection() {
    let out = ok(
        "tvm.irr",
        &json!({"cash_flows": ["-1", "4.44", "-6.5165", "3.155922"], "guess": "0.60"}),
    );
    let v = &out["value"];
    assert_eq!(v["solver"], "bisection");
    assert_eq!(v["uniqueness_verified"], false);
    assert_close(dec(&v["irr"]), "0.21", "1e-17");
}

/// The root interval is closed: a Newton result equal to its lower end is inside it and
/// accepted (tvm-irr.md "Solver" step 3). The rate of -5,000,000 then
/// 7,500,000.0000000000000000000001 is 0.5 + 2 × 10^-29, which is 0.5 to the 28 decimal places
/// of the engine; the grid sees NPV(0.50) > 0 and NPV(0.55) < 0.
#[test]
fn irr_newton_result_on_the_lower_end_of_the_interval_is_accepted() {
    let out = ok(
        "tvm.irr",
        &json!({"cash_flows": ["-5000000", "7500000.0000000000000000000001"]}),
    );
    let v = &out["value"];
    assert_eq!(
        value(&out, "Root interval on the grid, lower rate"),
        Decimal::new(50, 2)
    );
    assert_eq!(
        value(&out, "Root interval on the grid, upper rate"),
        Decimal::new(55, 2)
    );
    assert_eq!(v["solver"], "newton");
    assert_eq!(dec(&v["irr"]), Decimal::new(5, 1));
}

/// As above at the upper end: the rate of -1,000,000 then 1,549,999.9999999999999999999998 is
/// 0.5499999999999999999999999998 (0.55 − 2 × 10^-28, exact), inside the interval
/// [0.50, 0.55] by less than the decimal precision; Newton's result, at or within the stopping
/// step of the upper end, is accepted.
#[test]
fn irr_newton_result_on_the_upper_end_of_the_interval_is_accepted() {
    let out = ok(
        "tvm.irr",
        &json!({"cash_flows": ["-1000000", "1549999.9999999999999999999998"]}),
    );
    let v = &out["value"];
    assert_eq!(
        value(&out, "Root interval on the grid, lower rate"),
        Decimal::new(50, 2)
    );
    assert_eq!(
        value(&out, "Root interval on the grid, upper rate"),
        Decimal::new(55, 2)
    );
    assert_eq!(v["solver"], "newton");
    assert_close(dec(&v["irr"]), "0.5499999999999999999999999998", "1e-18");
}

/// SPEC-0002 R10 (MIRR) and the IRR input rule: the flows need a positive and a negative
/// amount; a zero is neither, so flows of one sign and zeros are refused with `FM-E006`.
#[test]
fn zero_flows_are_neither_positive_nor_negative() {
    for flows in [json!(["-100", "0", "0"]), json!(["100", "0", "0"])] {
        let (code, _) = err(
            "tvm.mirr",
            &json!({"cash_flows": flows, "finance_rate": "0.10", "reinvest_rate": "0.12"}),
        );
        assert_eq!(code, "FM-E006", "MIRR {flows}");
        let (code, _) = err("tvm.irr", &json!({"cash_flows": flows}));
        assert_eq!(code, "FM-E006", "IRR {flows}");
    }
}

// ------------------------------------------------------------- XIRR solver (SPEC-0002 R8)

fn xirr_flows() -> Value {
    json!([
        {"date": "2008-01-01", "amount": "-10000"},
        {"date": "2008-03-01", "amount": "2750"},
        {"date": "2008-10-30", "amount": "4250"},
        {"date": "2009-02-15", "amount": "3250"},
        {"date": "2009-04-01", "amount": "2750"}
    ])
}

/// SPEC-0002 R8 and the example of tvm-xirr.md (`newton 6 1E-18`): the same deterministic
/// solver as IRR, reporting solver, iterations and tolerance. Reference at 50 digits:
/// 0.37336253351883151030845541191 in 6 Newton iterations (`scripts/reference_solver.py`,
/// Actual/365 Fixed, annual compounding).
#[test]
fn xirr_documented_example_converges_by_newton_in_six_iterations() {
    let out = ok("tvm.xirr", &json!({"cash_flows": xirr_flows()}));
    let v = &out["value"];
    assert_eq!(v["solver"], "newton");
    assert_eq!(v["iterations"], 6);
    assert_eq!(dec(&v["tolerance"]), "1e-18".parse::<Decimal>().unwrap());
    assert_close(dec(&v["xirr"]), "0.37336253351883151030845541191", "1e-18");
}

/// SPEC-0002 R3, R8: XIRR with continuous compounding solves Σ A_i e^(−r t_i) = 0 with the same
/// solver. Reference at 50 digits: 0.31726213673828026851126103301 in 6 Newton iterations
/// (`scripts/reference_solver.py`); it equals ln(1 + 0.37336...), the annual rate above.
#[test]
fn xirr_continuous_compounding_converges_by_newton_in_six_iterations() {
    let out = ok(
        "tvm.xirr",
        &json!({"cash_flows": xirr_flows(), "compounding": "continuous"}),
    );
    let v = &out["value"];
    assert_eq!(v["solver"], "newton");
    assert_eq!(v["iterations"], 6);
    assert_close(dec(&v["xirr"]), "0.31726213673828026851126103301", "1e-18");
}

/// As above with monthly compounding: Newton's method on (1 + r/12)^(−12 t) needs the
/// derivative −t (1 + r/12)^(−12 t − 1). Reference at 50 digits: 0.32149331240979578460749799185
/// in 6 Newton iterations (`scripts/reference_solver.py`), the annual rate above restated
/// monthly, 12 × ((1.37336...)^(1/12) − 1).
#[test]
fn xirr_monthly_compounding_converges_by_newton_in_six_iterations() {
    let out = ok(
        "tvm.xirr",
        &json!({"cash_flows": xirr_flows(), "compounding": "monthly"}),
    );
    let v = &out["value"];
    assert_eq!(v["solver"], "newton");
    assert_eq!(v["iterations"], 6);
    assert_close(dec(&v["xirr"]), "0.32149331240979578460749799185", "1e-18");
}

// ------------------------------------------------------------- present value (SPEC-0002 R5)

/// SPEC-0002 R5: the discount factor of period k is the product of (1 + r_i)^-1 for i ≤ k.
/// SPEC-0015 R8, R9 (task T10): the explain shows the division actually performed, 1 divided
/// by the exact product of the period bases, and the factor is rounded once from that
/// product; it is no longer the rounded factor of the previous period divided again
/// (constitution, principle II). Decision D24: the product is written as a chain, each
/// cumulative growth G_k = G_(k−1) × (1 + r_k) a step of its own, so the explain stays linear
/// in the horizon; the factor divides by the exact G_k.
#[test]
fn present_value_explain_chains_the_discount_factors() {
    let out = ok(
        "tvm.present_value",
        &json!({
            "cash_flows": ["100", "100", "100"],
            "period_rates": ["0.05", "0.06", "0.07"],
            "timing": "end_of_period"
        }),
    );
    let dfs: Vec<String> = out["value"]["discount_factors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(formula(&out, "Period 1: cumulative growth G_1"), "1 + 0.05");
    assert_eq!(
        formula(&out, "Period 2: cumulative growth G_2"),
        "G_1 × (1 + 0.06)"
    );
    assert_eq!(
        formula(&out, "Period 3: cumulative growth G_3"),
        "G_2 × (1 + 0.07)"
    );
    assert_eq!(formula(&out, "Period 1: discount factor"), "1 / G_1");
    assert_eq!(formula(&out, "Period 2: discount factor"), "1 / G_2");
    assert_eq!(formula(&out, "Period 3: discount factor"), "1 / G_3");
    assert_eq!(formula(&out, "Period 3: present value"), "100 / G_3");
    // DF_2 = 1 / (1.05 × 1.06), the value of the methodology page, correctly rounded to 28
    // decimal places from 0.898472596585804132973944294699... (Python `decimal`, 60 digits).
    assert_eq!(dfs[1], "0.8984725965858041329739442947");
}

/// SPEC-0002 R5: one rate per period; a curve of another length is refused and the message
/// states the count of rates and of flows.
#[test]
fn present_value_period_rates_of_the_wrong_length_name_both_counts() {
    let (code, message) = err(
        "tvm.present_value",
        &json!({
            "cash_flows": ["100", "100", "100"],
            "period_rates": ["0.05", "0.06"],
            "timing": "end_of_period"
        }),
    );
    assert_eq!(code, "FM-E001");
    assert!(
        message.contains("period_rates has 2 rates for 3 cash flows"),
        "{message}"
    );
}

// ------------------------------------------------------------- XNPV explain (SPEC-0002 R6)

/// SPEC-0002 R6, R13: each discount factor of XNPV is written out with the rate, the
/// compounding and the year fraction substituted: 1 / (1 + r)^t, 1 / (1 + r / m)^(m × t) or
/// e^(−r × t). The year fraction is the exact ratio of the day count, as the step "Year
/// fraction" writes it, also when it is a whole number of years (SPEC-0015 decision D23).
#[test]
fn xnpv_explain_writes_out_each_discount_factor() {
    let flows = json!([
        {"date": "2024-01-01", "amount": "-100"},
        {"date": "2024-12-31", "amount": "110"}
    ]);
    for (compounding, rate, expected) in [
        ("annual", "0.10", "1 / (1 + 0.1)^({t})"),
        ("monthly", "0.12", "1 / (1 + 0.12 / 12)^(12 × {t})"),
        ("continuous", "0.05", "e^(−0.05 × {t})"),
    ] {
        let out = ok(
            "tvm.xnpv",
            &json!({"rate": rate, "cash_flows": flows, "compounding": compounding}),
        );
        let t = formula(&out, "Year fraction, 2024-12-31");
        assert_eq!(t, "365 / 365");
        assert_eq!(
            dec(&out["value"]["flows"][1]["year_fraction"]),
            Decimal::ONE
        );
        assert_eq!(
            formula(&out, "Discount factor, 2024-12-31"),
            expected.replace("{t}", &t),
            "{compounding}"
        );
    }
}

// ------------------------------------------------------------- annuity factor (SPEC-0002 R11)

/// SPEC-0015 decision D16: the whole annuity factor is one rational expression rounded
/// once, so the closed form applies at every gap between the rate and the growth other than
/// zero, however small; no direct sum is left. `r = g` keeps its own form, `n / (1 + r)`.
#[test]
fn annuity_closed_form_applies_at_every_gap_other_than_zero() {
    for growth in [
        "0.049999999",
        "0.0499999991",
        "0.0499999999999999999",
        "0.0499999999999999999999999999",
        "0.0500000000000000000000000001",
    ] {
        let out = ok(
            "tvm.annuity",
            &json!({"payment": "1", "rate": "0.05", "growth": growth, "periods": 10,
                    "timing": "ordinary"}),
        );
        assert_eq!(
            formula(&out, "Annuity factor"),
            format!("[1 − ((1 + {growth}) / (1 + 0.05))^10] / (0.05 − {growth})")
        );
        assert!(
            !labels(&out).iter().any(|l| l.contains("direct sum")),
            "{growth}: {:?}",
            labels(&out)
        );
    }
    let equal = ok(
        "tvm.annuity",
        &json!({"payment": "1", "rate": "0.05", "growth": "0.05", "periods": 10,
                "timing": "ordinary"}),
    );
    assert_eq!(formula(&equal, "Annuity factor (r = g)"), "10 / (1 + 0.05)");
}

/// tv-limited-horizon.md and tvm-annuity.md "Long horizons": a growth-to-discount ratio above 1
/// raised to a long horizon leaves the decimal range; that is an overflow (`FM-E008`), never a
/// value taken as 0 (only a ratio below 1 tends to 0).
#[test]
fn limited_horizon_growth_above_rate_overflows_at_a_long_horizon() {
    let (code, _) = err(
        "tv.limited_horizon",
        &json!({"flow": "1", "rate": "0", "growth": "1", "periods": 10000}),
    );
    assert_eq!(code, "FM-E008");
}

/// tvm-annuity.md "Long horizons" (SPEC-0015 R14, decision D1): at 50% per period over
/// 10,000 periods the present value and the factor fit and are returned; the future value
/// exceeds the decimal range and is `null`, listed in `not_computed`. It is never an error.
#[test]
fn annuity_long_horizon_returns_the_present_value_without_the_future_value() {
    let out = ok(
        "tvm.annuity",
        &json!({"payment": "1", "rate": "0.5", "periods": 10000, "timing": "ordinary"}),
    );
    assert_eq!(dec(&out["value"]["present_value"]), Decimal::from(2));
    assert_eq!(dec(&out["value"]["factor"]), Decimal::from(2));
    assert_eq!(out["value"]["future_value"], Value::Null);
    let listed = out["diagnostics"]["not_computed"].as_array().unwrap();
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0]["pointer"], "/value/future_value");
    assert_eq!(listed[0]["reason_code"], "out_of_range");
}

// ------------------------------------------------------------- future value (SPEC-0009)

/// tvm-future-value.md: `periods` from 1 to 10,000; both ends are accepted, 0 and 10,001 are
/// refused with `FM-E001`. With the rate zero the value is PV + n × A whatever n is.
#[test]
fn future_value_accepts_one_to_ten_thousand_periods() {
    for (periods, expected) in [(1u32, "100"), (10_000, "100")] {
        let out = ok(
            "tvm.future_value",
            &json!({"present_value": "100", "rate": "0", "periods": periods,
                    "timing": "ordinary"}),
        );
        assert_eq!(dec(&out["value"]["future_value"]), dec(&json!(expected)));
    }
    for periods in [0u32, 10_001] {
        let (code, message) = err(
            "tvm.future_value",
            &json!({"present_value": "100", "rate": "0", "periods": periods,
                    "timing": "ordinary"}),
        );
        assert_eq!(code, "FM-E001", "{periods}");
        assert!(message.contains("from 1 to 10000"), "{message}");
    }
}

/// SPEC-0015 R11 and decision D16: the future value is one rational expression of the
/// inputs, rounded once, and its step writes that expression with the numbers substituted,
/// one term for each amount given; a rate close to 0 has the same closed form, no direct sum.
#[test]
fn future_value_shows_one_expression_of_the_inputs() {
    let out = ok(
        "tvm.future_value",
        &json!({"payment": "100", "rate": "0.05", "periods": 10, "timing": "ordinary"}),
    );
    assert_eq!(
        formula(&out, "Future value"),
        "100 × [(1 + 0.05)^10 − 1] / 0.05"
    );
    let both = ok(
        "tvm.future_value",
        &json!({"present_value": "-300", "payment": "100", "rate": "0.05", "periods": 10,
                "timing": "due"}),
    );
    assert_eq!(
        formula(&both, "Future value"),
        "-300 × (1 + 0.05)^10 + 100 × [(1 + 0.05)^10 − 1] / 0.05 × (1 + 0.05)"
    );
    let near_zero = ok(
        "tvm.future_value",
        &json!({"payment": "100", "rate": "0.0000000001", "periods": 10, "timing": "ordinary"}),
    );
    assert_eq!(
        formula(&near_zero, "Future value"),
        "100 × [(1 + 0.0000000001)^10 − 1] / 0.0000000001"
    );
    assert!(
        !labels(&near_zero).iter().any(|l| l.contains("direct sum")),
        "{:?}",
        labels(&near_zero)
    );
}

// ------------------------------------------------------------- rates.convert (SPEC-0002 R3)

/// SPEC-0002 R3: the conversion shows the growth over one year with the given rate and its
/// compounding substituted, then the equivalent rate written as the one exact expression of
/// the given rate that the engine rounds once: a whole power when the source frequency is a
/// whole multiple of the target (SPEC-0015 decision D32), otherwise a power, a logarithm or an
/// exponential of the exact base, never a function of the rounded growth (issue #561, defect
/// D-R).
#[test]
fn rates_convert_explain_writes_out_both_conversions() {
    for (from, to, growth, inverse) in [
        (
            "monthly",
            "annual",
            "(1 + 0.12 / 12)^12",
            "(1 + 0.12 / 12)^12 − 1",
        ),
        (
            "monthly",
            "quarterly",
            "(1 + 0.12 / 12)^12",
            "4 × ((1 + 0.12 / 12)^3 − 1)",
        ),
        (
            "quarterly",
            "monthly",
            "(1 + 0.12 / 4)^4",
            "12 × ((1 + 0.12 / 4)^(4/12) − 1)",
        ),
        (
            "annual",
            "quarterly",
            "1 + 0.12",
            "4 × ((1 + 0.12)^(1/4) − 1)",
        ),
        ("annual", "continuous", "1 + 0.12", "ln(1 + 0.12)"),
        ("continuous", "annual", "e^0.12", "e^0.12 − 1"),
    ] {
        let out = ok(
            "rates.convert",
            &json!({"rate": "0.12", "from": from, "to": to}),
        );
        assert_eq!(formula(&out, "Growth over one year"), growth, "{from}");
        assert_eq!(formula(&out, "Equivalent rate"), inverse, "{from} to {to}");
    }
}

// ------------------------------------------------------------- defects found by the triage

/// tv-limited-horizon.md: when ((1 + g)/(1 + r))^n falls below the decimal precision "it is
/// taken as 0, its limit, and an explain step says so". At 50% per period over 10,000 periods
/// the ratio (1/1.5)^10000 is far below 10^-28: the factor is 1 / 0.5 = 2 and the step is
/// written with the numbers substituted. At 10 periods the power is well inside the precision
/// and no such step is written. Defect found by the triage of issue #282.
#[test]
fn limited_horizon_reports_the_power_taken_as_zero() {
    let out = ok(
        "tv.limited_horizon",
        &json!({"flow": "1", "rate": "0.5", "periods": 10000}),
    );
    assert_eq!(dec(&out["value"]["annuity_factor"]), Decimal::TWO);
    let label = "Growth-to-discount ratio to the power n (below the decimal precision \
                 (10^-28), taken as 0, its limit)";
    assert_eq!(formula(&out, label), "((1 + 0) / (1 + 0.5))^10000");
    // One condition, one wording (SPEC-0015 T20, finding N3): at 1% over 6,600 periods both
    // the power and the discount factor are below the precision, and both labels say so with
    // the same words.
    let far = ok(
        "tv.limited_horizon",
        &json!({"flow": "100", "rate": "0.01", "periods": 6600,
                "residual_value": "100000000000000000000"}),
    );
    let below: Vec<String> = labels(&far)
        .into_iter()
        .filter(|l| l.contains("below the decimal precision"))
        .collect();
    assert_eq!(below.len(), 2, "{below:?}");
    for l in &below {
        assert!(
            l.ends_with(" (below the decimal precision (10^-28), taken as 0, its limit)"),
            "{l}"
        );
    }
    let short = ok(
        "tv.limited_horizon",
        &json!({"flow": "1", "rate": "0.5", "periods": 10}),
    );
    assert!(
        !labels(&short).contains(&label.to_owned()),
        "{:?}",
        labels(&short)
    );
}

/// loans-instalment.md: the level annuity factor reports (1 + i)^−n below the decimal precision
/// as 0, with the level formula. At 50% per period over 10,000 instalments the factor is
/// 1 / 0.5 = 2, so a principal of 100 gives an instalment of exactly 50.
#[test]
fn loan_instalment_reports_the_discount_factor_taken_as_zero() {
    let out = ok(
        "loans.instalment",
        &json!({"principal": "100", "periodic_rate": "0.5", "number_of_instalments": 10000,
                "timing": "ordinary", "regime": "analytical"}),
    );
    assert_eq!(dec(&out["value"]["instalment"]), Decimal::from(50));
    let label =
        "Discount factor of period n (below the decimal precision (10^-28), taken as 0, its limit)";
    assert_eq!(formula(&out, label), "(1 + 0.5)^−10000");
    assert!(
        !labels(&out)
            .iter()
            .any(|l| l.starts_with("Growth-to-discount")),
        "{:?}",
        labels(&out)
    );
}

/// `tvm::discount_factor` (public Rust API) is documented as `1 / (1 + rate)^t`. For t = −163 at
/// 50% the value is 1.5^163 = 5.0451632789815171509443825809 × 10^28 (Python `decimal`, 50
/// digits), inside the decimal range; SPEC-0002 does not restrict t, so the value is computed,
/// never 0. Beyond the decimal range (t = −200) it is `FM-E008`. Defect found by the triage of
/// issue #282.
#[test]
fn discount_factor_at_a_negative_time_is_the_compounding_factor() {
    let df = fairmark_core::tvm::discount_factor(Decimal::new(5, 1), Decimal::from(-163))
        .expect("inside the decimal range");
    // The integer power keeps 29 significant digits here, the last one a unit: it returns
    // ...807 against the exact ...808.9955, two units in the last place (4 × 10^-29 relative).
    assert_close(
        df,
        "50451632789815171509443825808.995501445114117692757",
        "2",
    );
    let e = fairmark_core::tvm::discount_factor(Decimal::new(5, 1), Decimal::from(-200))
        .expect_err("beyond the decimal range");
    assert_eq!(e.code(), "FM-E008");
    // At a negative rate the compounding factor is below 1: (1 − 0.5)^2 = 0.25.
    assert_eq!(
        fairmark_core::tvm::discount_factor(Decimal::new(-5, 1), Decimal::from(-2)).unwrap(),
        Decimal::new(25, 2)
    );
}

/// At a negative time and a negative rate the value (1 + r)^|t| is below 1; it is computed as
/// 1 / (1 / (1 + r))^|t|, with the precision of a discount factor at a positive time. At −3%
/// and t = −7.5 the value is 0.97^7.5 = 0.79577081445400432959153238265 (Python `decimal`,
/// 60 digits); raising 0.97 directly to the power 7.5 would be off by 6 × 10^-27.
#[test]
fn discount_factor_at_a_negative_time_below_one_keeps_full_precision() {
    let df = fairmark_core::tvm::discount_factor("-0.03".parse().unwrap(), "-7.5".parse().unwrap())
        .unwrap();
    assert_close(df, "0.79577081445400432959153238265", "1e-27");
}

/// At a negative time and a base 1 + r below 1, the value (1 + r)^|t| tends to 0; below the
/// decimal precision it is 0, its limit, for integer and fractional times alike (`FM-E008` is
/// only for a value beyond the decimal range). At −90%: 0.1^1000.5 and 0.1^1499.5 are far below
/// 10^-28.
#[test]
fn discount_factor_at_a_negative_time_underflows_to_zero() {
    use fairmark_core::rates::{self, Compounding};
    for t in ["-1000.5", "-1499.5", "-1000"] {
        let t: Decimal = t.parse().unwrap();
        let r: Decimal = "-0.9".parse().unwrap();
        assert_eq!(
            fairmark_core::tvm::discount_factor(r, t).unwrap(),
            Decimal::ZERO,
            "tvm {t}"
        );
        assert_eq!(
            rates::discount_factor(r, Compounding::Annual, t).unwrap(),
            Decimal::ZERO,
            "rates {t}"
        );
    }
}

/// The value of the shared present value function for 1 received at period `t` at `rate` per
/// period, read from `tvm.npv` (flows 0 at t = 0..t − 1, then `amount` at t).
fn npv_of_one_at(rate: &str, t: usize, amount: &str) -> Decimal {
    let mut flows = vec![json!("0"); t + 1];
    flows[t] = json!(amount);
    let out = run(
        "tvm.npv",
        &json!({"rate": rate, "cash_flows": flows}).to_string(),
    )
    .unwrap();
    out["value"]["npv"].as_str().unwrap().parse().unwrap()
}

/// Code review T19 (S2), decision D29: the public discount factor helpers return the value of
/// the building block, the present value of 1 rounded once (ADR 0019 P2). At −2% over 100
/// periods they rounded twice and were up to 271 units of the last place below it.
#[test]
fn d29_the_public_discount_factors_are_the_value_of_the_building_block() {
    use fairmark_core::rates::{self, Compounding};
    let r: Decimal = "-0.02".parse().unwrap();
    let t = Decimal::from(100);
    let shared = npv_of_one_at("-0.02", 100, "1");
    assert_eq!(fairmark_core::tvm::discount_factor(r, t).unwrap(), shared);
    assert_eq!(
        rates::discount_factor(r, Compounding::Annual, t).unwrap(),
        shared
    );
    // Quarterly compounding: (1 − 0.02 / 4)^(−4 × 25) at a rate per period of −0.005.
    assert_eq!(
        rates::discount_factor(r, Compounding::Quarterly, Decimal::from(25)).unwrap(),
        npv_of_one_at("-0.005", 100, "1")
    );
    // The slope d/dr (1 + r)^−t = −t (1 + r)^(−t − 1): −100 received one period later,
    // rounded once.
    assert_eq!(
        rates::discount_factor_derivative(r, Compounding::Annual, t).unwrap(),
        npv_of_one_at("-0.02", 101, "-100")
    );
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

/// Constitution II, SPEC-0015 decisions D12 and D13: the conventions name the building blocks
/// a result used. `tvm.npv` divides by whole powers of `1 + r` only: the one rounding, no
/// series. `tvm.xnpv` with a flow half a year after the first divides by a fractional power:
/// the series.
#[test]
fn d12_the_conventions_name_the_building_blocks_of_whole_and_fractional_times() {
    let out = ok(
        "tvm.npv",
        &json!({"rate": "0.1", "cash_flows": ["-100", "50", "60"]}),
    );
    let used = conventions(&out);
    assert!(used.iter().any(|c| c == ROUNDING), "{used:#?}");
    assert!(!used.iter().any(|c| c == SERIES), "{used:#?}");
    let out = ok(
        "tvm.xnpv",
        &json!({"rate": "0.1", "cash_flows": [
            {"date": "2026-01-01", "amount": "-100"},
            {"date": "2026-07-01", "amount": "110"}]}),
    );
    let used = conventions(&out);
    assert!(used.iter().any(|c| c == SERIES), "{used:#?}");
}

/// SPEC-0015 R12 and constitution II: the step of the future value of `tvm.annuity` writes
/// the accumulation with the numbers of the input: `[(1 + r)^n − (1 + g)^n] / (r − g)` for
/// a growth other than the rate, `n × (1 + r)^(n − 1)` when they are equal, each times the
/// payment, and `× (1 + r)` when the annuity is due.
#[test]
fn r12_the_future_value_step_writes_the_accumulation_with_the_input_numbers() {
    let cases = [
        (
            json!({"payment": "1000", "rate": "0.08", "growth": "0.03", "periods": 20,
                   "timing": "ordinary"}),
            "1000 × [(1 + 0.08)^20 − (1 + 0.03)^20] / (0.08 − 0.03)",
        ),
        (
            json!({"payment": "1000", "rate": "0.06", "growth": "0.06", "periods": 15,
                   "timing": "ordinary"}),
            "1000 × 15 × (1 + 0.06)^14",
        ),
        (
            json!({"payment": "1000", "rate": "0.06", "growth": "0.06", "periods": 15,
                   "timing": "due"}),
            "1000 × 15 × (1 + 0.06)^14 × (1 + 0.06)",
        ),
    ];
    for (input, expected) in cases {
        let out = ok("tvm.annuity", &input);
        assert_eq!(formula(&out, "Future value at t = n"), expected, "{input}");
    }
}

/// SPEC-0002 R5, SPEC-0015 R8: the discount factors of a sequence of period rates are
/// `1 / Π_(i ≤ k) (1 + r_i)`, each correctly rounded. For 0.1, 0.2 and 0.05 at the end of
/// each period: 1 / 1.1, 1 / 1.32 and 1 / 1.386 (Python `decimal` at 60 digits).
#[test]
fn r8_period_discount_factors_are_the_correctly_rounded_products() {
    use fairmark_core::tvm::{period_discount_factors, PeriodTiming};
    let rates: Vec<Decimal> = ["0.1", "0.2", "0.05"]
        .iter()
        .map(|r| r.parse().unwrap())
        .collect();
    let expected: Vec<Decimal> = [
        "0.9090909090909090909090909091",
        "0.7575757575757575757575757576",
        "0.7215007215007215007215007215",
    ]
    .iter()
    .map(|v| v.parse().unwrap())
    .collect();
    assert_eq!(
        period_discount_factors(&rates, PeriodTiming::EndOfPeriod).unwrap(),
        expected
    );
}
