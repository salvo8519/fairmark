//! SPEC-0015 R9, decision D24: the explain of a curve of period rates is a chain, linear in
//! the horizon.
//!
//! Each period has one step for the cumulative growth, `G_k = G_(k−1) × (1 + r_k)`, whose
//! formula refers to the step before it and whose value is rounded once from the exact
//! product, and the discount factor and the present value of its flow divide by that `G`.
//! Before D24 every step wrote the whole product of the period bases, so the explain of
//! 1,000 periods held about 1,000,000 factors (14 MB of JSON). With one rate for every period
//! the explain is unchanged: `(1 + r)^k` is short at every horizon.
//!
//! The exact recomputation of the formulas and the recomputation from the values shown are
//! checked against exact rationals by `python/tests/test_reference_curve_explain.py`.

use fairmark_core::run;
use serde_json::{json, Value};

/// The result of `method` on `input`, as JSON.
fn ok(method: &str, input: &Value) -> Value {
    let out = run(method, &input.to_string()).unwrap_or_else(|e| panic!("{method}: {e}"));
    serde_json::to_value(out).unwrap()
}

/// The steps of a result as `(label, formula, value)`.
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

/// The step whose label is `label`, or starts with `label (` when the label carries a note.
fn step<'a>(steps: &'a [(String, String, String)], label: &str) -> &'a (String, String, String) {
    steps
        .iter()
        .find(|(l, _, _)| l == label || l.starts_with(&format!("{label} (")))
        .unwrap_or_else(|| panic!("no step {label:?} in {steps:#?}"))
}

/// A curve of `n` rates that are not all equal, from 1% to 15.9%, deterministic.
fn rates(n: usize) -> Vec<String> {
    (0..n)
        .map(|k| format!("0.{:03}", 10 + (k * 37) % 150))
        .collect()
}

/// `n` flows of 100 to 199.
fn flows(n: usize) -> Vec<String> {
    (0..n)
        .map(|k| format!("{}", 100 + (k * 13) % 100))
        .collect()
}

const TIMINGS: [&str; 3] = ["end_of_period", "mid_period", "beginning_of_period"];

/// Bytes of explain a period may take: three steps of at most [`STEP_BYTES`] each, with
/// their labels and the JSON around them.
const PERIOD_BYTES: usize = 600;
/// The longest formula of a step of a period: a growth, a discount factor or a present value
/// refers to one earlier step and one rate, whatever the horizon.
const STEP_BYTES: usize = 80;

/// D24: the size of the explain grows linearly with the horizon: at 10, 100 and 1,000 periods
/// every step of a period is at most [`STEP_BYTES`] long and the whole explain at most
/// [`PERIOD_BYTES`] a period, for the three timings of `tvm.present_value` and for `dcf.fcff`
/// with a rate per period.
#[test]
fn d24_curve_explain_is_linear_in_the_horizon() {
    for n in [10, 100, 1000] {
        for timing in TIMINGS {
            let out = ok(
                "tvm.present_value",
                &json!({"cash_flows": flows(n), "period_rates": rates(n), "timing": timing}),
            );
            let all = steps(&out);
            // Three steps a period and the sum; no growth step after the last flow when the
            // flow of period k divides by G_(k−1).
            let expected = if timing == "end_of_period" {
                3 * n + 1
            } else {
                3 * n
            };
            assert_eq!(
                all.len(),
                expected,
                "{n} periods, {timing}: {} steps",
                all.len()
            );
            for (label, formula, _) in &all {
                assert!(
                    formula.len() <= STEP_BYTES,
                    "{n} periods, {timing}: {label:?} has a formula of {} bytes",
                    formula.len()
                );
            }
            let size = out["explain"].to_string().len();
            assert!(
                size <= PERIOD_BYTES * n,
                "{n} periods, {timing}: {size} bytes of explain, {} a period",
                size / n
            );
        }
        for timing in ["end_of_period", "mid_period"] {
            let out = ok(
                "dcf.fcff",
                &json!({
                    "stages": [{"flows": flows(n)}],
                    "wacc_per_period": rates(n),
                    "timing": timing
                }),
            );
            let size = out["explain"].to_string().len();
            assert!(
                size <= 2 * PERIOD_BYTES * n,
                "dcf.fcff, {n} periods, {timing}: {size} bytes of explain, {} a period",
                size / n
            );
            for (label, formula, _) in steps(&out) {
                if label.starts_with("Period ") {
                    assert!(
                        formula.len() <= STEP_BYTES,
                        "dcf.fcff, {n} periods, {timing}: {label:?}: {formula}"
                    );
                }
            }
        }
    }
}

/// D24: the steps of three periods as an agent reads them, at the end of each period.
#[test]
fn d24_three_periods_read_as_a_chain() {
    let out = ok(
        "tvm.present_value",
        &json!({
            "cash_flows": ["100", "100", "100"],
            "period_rates": ["0.1", "0.12", "0.15"],
            "timing": "end_of_period"
        }),
    );
    let all = steps(&out);
    let read: Vec<(&str, &str, &str)> = all
        .iter()
        .map(|(l, f, v)| (l.as_str(), f.as_str(), v.as_str()))
        .collect();
    assert_eq!(
        read,
        [
            ("Period 1: cumulative growth G_1", "1 + 0.1", "1.1"),
            (
                "Period 1: discount factor",
                "1 / G_1",
                "0.9090909090909090909090909091"
            ),
            (
                "Period 1: present value",
                "100 / G_1",
                "90.90909090909090909090909091"
            ),
            (
                "Period 2: cumulative growth G_2",
                "G_1 × (1 + 0.12)",
                "1.232"
            ),
            (
                "Period 2: discount factor",
                "1 / G_2",
                "0.8116883116883116883116883117"
            ),
            (
                "Period 2: present value",
                "100 / G_2",
                "81.16883116883116883116883117"
            ),
            (
                "Period 3: cumulative growth G_3",
                "G_2 × (1 + 0.15)",
                "1.4168"
            ),
            (
                "Period 3: discount factor",
                "1 / G_3",
                "0.7058159232072275550536420102"
            ),
            (
                "Period 3: present value",
                "100 / G_3",
                "70.581592320722755505364201016"
            ),
            (
                "Present value",
                "Σ present values",
                "242.6595143986448334274421231"
            ),
        ]
    );
    let conventions = out["explain"]["conventions"].to_string();
    assert!(
        conventions.contains("chain form"),
        "the convention of D24 is missing: {conventions}"
    );
}

/// D24 at mid period and at the beginning of the period: the flow of period k divides by
/// `G_(k−1) × (1 + r_k)^0.5` or by `G_(k−1)`; `G_0` is 1 and has no step. The step of `G_k`
/// follows the present value of period k, and the last period has none: no flow divides by
/// it.
#[test]
fn d24_mid_and_beginning_of_period_refer_to_the_growth_before() {
    let input = |timing: &str| {
        json!({
            "cash_flows": ["100", "200", "300"],
            "period_rates": ["0.1", "0.12", "0.15"],
            "timing": timing
        })
    };
    let mid = steps(&ok("tvm.present_value", &input("mid_period")));
    assert_eq!(
        step(&mid, "Period 1: present value").1,
        "100 / (1 + 0.1)^0.5"
    );
    assert_eq!(step(&mid, "Period 1: cumulative growth G_1").1, "1 + 0.1");
    assert_eq!(
        step(&mid, "Period 2: present value").1,
        "200 / [G_1 × (1 + 0.12)^0.5]"
    );
    assert_eq!(
        step(&mid, "Period 3: discount factor").1,
        "1 / [G_2 × (1 + 0.15)^0.5]"
    );
    assert!(!mid.iter().any(|(l, _, _)| l.contains("G_3")), "{mid:#?}");
    let beginning = steps(&ok("tvm.present_value", &input("beginning_of_period")));
    assert_eq!(step(&beginning, "Period 1: present value").1, "100 / 1");
    assert_eq!(step(&beginning, "Period 3: present value").1, "300 / G_2");
    assert_eq!(
        step(&beginning, "Period 2: cumulative growth G_2").1,
        "G_1 × (1 + 0.12)"
    );
}

/// D24: one rate for every period keeps the explain of today, one power of the base.
#[test]
fn d24_one_rate_keeps_the_power() {
    for input in [
        json!({"cash_flows": ["100", "100", "100"], "rate": "0.1", "timing": "end_of_period"}),
        json!({
            "cash_flows": ["100", "100", "100"],
            "period_rates": ["0.1", "0.1", "0.1"],
            "timing": "end_of_period"
        }),
    ] {
        let out = ok("tvm.present_value", &input);
        let all = steps(&out);
        assert_eq!(step(&all, "Period 3: present value").1, "100 / (1 + 0.1)^3");
        assert!(
            !all.iter().any(|(l, _, _)| l.contains("cumulative growth")),
            "{all:#?}"
        );
        assert!(
            !out["explain"]["conventions"]
                .to_string()
                .contains("chain form"),
            "{out:#}"
        );
    }
}

/// D24: a cumulative growth beyond the decimal range is kept exact and its step says so; the
/// present value that divides by it still shows its value. 1.9 and 2.1 alternate, so G_k
/// passes 7.9 × 10^28 near period 96.
#[test]
fn d24_a_growth_beyond_the_range_is_kept_exact() {
    let n = 100;
    let rates: Vec<&str> = (0..n)
        .map(|k| if k % 2 == 0 { "0.9" } else { "1.1" })
        .collect();
    let flows = vec!["100000000000000000000"; n];
    let out = ok(
        "tvm.present_value",
        &json!({"cash_flows": flows, "period_rates": rates, "timing": "end_of_period"}),
    );
    let all = steps(&out);
    let growth = step(&all, "Period 100: cumulative growth G_100");
    assert!(
        growth.0.contains("beyond the decimal range") && growth.0.contains("kept exact"),
        "{growth:?}"
    );
    let pv = step(&all, "Period 100: present value");
    assert_eq!(pv.1, "100000000000000000000 / G_100");
    assert!(pv.0.contains("divided by the exact G_100"), "{pv:?}");
    assert_ne!(pv.2, "0", "{pv:?}");
    assert_eq!(
        out["value"]["present_values"][99].as_str().unwrap(),
        pv.2,
        "{pv:?}"
    );
}

/// D24: a cumulative growth below the precision (negative rates) is kept exact and its step
/// says so; no present value divides by a 0 shown. Seven periods at -0.9999 give G_7 = 10^-28
/// and an eighth at -0.7 gives G_8 = 3 × 10^-29, below the precision, while the discount
/// factor 1 / G_8, about 3.3 × 10^28, is still a decimal.
#[test]
fn d24_a_growth_below_the_precision_is_kept_exact() {
    let mut rates = vec!["-0.9999"; 7];
    rates.push("-0.7");
    let flows = ["0.000000000001"; 8];
    let out = ok(
        "tvm.present_value",
        &json!({"cash_flows": flows, "period_rates": rates, "timing": "end_of_period"}),
    );
    let all = steps(&out);
    let growth = step(&all, "Period 8: cumulative growth G_8");
    assert!(
        growth.0.contains("below the decimal precision") && growth.0.contains("kept exact"),
        "{growth:?}"
    );
    let pv = step(&all, "Period 8: present value");
    assert_eq!(pv.1, "0.000000000001 / G_8");
    assert!(pv.0.contains("divided by the exact G_8"), "{pv:?}");
    for (label, formula, _) in &all {
        assert!(!formula.ends_with("/ 0"), "{label}: {formula}");
    }
}
