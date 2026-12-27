//! SPEC-0016 R42 (the totals rule in the time value of money, maintainer decision of
//! 2026-12-25): the NPV of `tvm.npv`, `tvm.profitability_index` and
//! `tvm.equivalent_annual_annuity`, the XNPV of `tvm.xnpv` and the total of
//! `tvm.present_value` are the exact sum of the present values shown, rounded once, half to
//! even, never a sum of decimal additions each rounded.
//!
//! Independent source of every expected value: Python 3 `fractions.Fraction` (exact rationals),
//! written by the core engineer apart from the engine. Each present value is the exact
//! `CF_t / (1 + r)^t` rounded once to the decimal grid (at most 28 places, 96-bit mantissa, half
//! to even), checked digit for digit against the present values the engine shows; the total is
//! the exact sum of those rounded present values, rounded once the same way. The old sum, the
//! present values added one at a time in decimal arithmetic, gives one unit less or more in the
//! last digit, as each test states.

use std::str::FromStr;

use fairmark_core::run;
use rust_decimal::Decimal;
use serde_json::{json, Value};

fn ok(method: &str, input: &Value) -> Value {
    run(method, &input.to_string()).unwrap_or_else(|e| panic!("{method}: {} {e}", e.code()))
}

fn d(v: &Value) -> Decimal {
    Decimal::from_str(v.as_str().unwrap_or_else(|| panic!("not a decimal: {v}"))).unwrap()
}

fn conventions(out: &Value) -> Vec<String> {
    out["explain"]["conventions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_owned())
        .collect()
}

/// The step whose label is `label`.
fn step<'a>(out: &'a Value, label: &str) -> &'a Value {
    out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["label"] == label)
        .unwrap_or_else(|| panic!("no step {label:?} in {:#}", out["explain"]["steps"]))
}

/// The convention of the totals rule names `total`, and no line states a decimal sum.
fn states_the_totals_rule(out: &Value, total: &str) {
    let lines = conventions(out);
    assert!(
        lines
            .iter()
            .any(|c| c.starts_with("totals rule:") && c.contains(total)),
        "{lines:#?}"
    );
    assert!(
        !lines.iter().any(|c| c.contains("decimal sum")),
        "{lines:#?}"
    );
}

fn strings(values: &[&str]) -> Vec<Value> {
    values.iter().map(|v| json!(v)).collect()
}

/// The present values of −1000, 1, 1, 1 at 10%, each `CF_t / 1.1^t` rounded once.
const PVS: [&str; 4] = [
    "-1000",
    "0.9090909090909090909090909091",
    "0.8264462809917355371900826446",
    "0.7513148009015777610818933133",
];

/// Their exact sum, −997.51314800901577761081893310, rounded once (28 significant digits):
/// the decimal additions in order gave −997.5131480090157776108189332.
const NPV: &str = "-997.5131480090157776108189331";

/// AC40 (R42): the NPV of `tvm.npv` is the exact sum of the present values shown, rounded
/// once; its step writes those terms and has that value.
#[test]
fn ac40_the_npv_is_the_exact_sum_rounded_once() {
    let out = ok(
        "tvm.npv",
        &json!({"rate": "0.1", "cash_flows": ["-1000", "1", "1", "1"]}),
    );
    assert_eq!(out["value"]["present_values"], json!(strings(&PVS)));
    assert_eq!(out["value"]["npv"], NPV);
    assert_eq!(step(&out, "Net present value")["value"], NPV);
    states_the_totals_rule(&out, "the NPV");
}

/// AC40 (R42): the XNPV of `tvm.xnpv`, on dates one year apart under Actual/365 Fixed (2025,
/// 2026 and 2027 have 365 days, so the year fractions are 0, 1, 2 and 3 exactly): the same
/// present values and the same exact sum as `tvm.npv`.
#[test]
fn ac40_the_xnpv_is_the_exact_sum_rounded_once() {
    let flows: Vec<Value> = ["2025-01-01", "2026-01-01", "2027-01-01", "2028-01-01"]
        .iter()
        .zip(["-1000", "1", "1", "1"])
        .map(|(date, amount)| json!({"date": date, "amount": amount}))
        .collect();
    let out = ok("tvm.xnpv", &json!({"rate": "0.1", "cash_flows": flows}));
    let pvs: Vec<Value> = out["value"]["flows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["present_value"].clone())
        .collect();
    assert_eq!(pvs, strings(&PVS));
    assert_eq!(out["value"]["xnpv"], NPV);
    assert_eq!(step(&out, "Net present value")["value"], NPV);
    states_the_totals_rule(&out, "the XNPV");
}

/// AC40 (R42): the total of `tvm.present_value` (flows 100, 1, 1, 1 of periods 1 to 4 at 10%,
/// end of period) is the exact sum of the present values shown, 93.169865446349293081073697150,
/// rounded once; the decimal additions in order gave 93.16986544634929308107369714. Its step
/// keeps the formula `Σ present values` over the present values of the steps above, as the
/// DCF writes its present value of the explicit flows (SPEC-0015 decision D24).
#[test]
fn ac40_the_present_value_is_the_exact_sum_rounded_once() {
    let out = ok(
        "tvm.present_value",
        &json!({"rate": "0.1", "cash_flows": ["100", "1", "1", "1"], "timing": "end_of_period"}),
    );
    let pvs = [
        "90.90909090909090909090909091",
        "0.8264462809917355371900826446",
        "0.7513148009015777610818933133",
        "0.6830134553650706918926302848",
    ];
    assert_eq!(out["value"]["present_values"], json!(strings(&pvs)));
    let total = "93.16986544634929308107369715";
    assert_eq!(out["value"]["present_value"], total);
    let s = step(&out, "Present value");
    assert_eq!(s["value"], total);
    assert_eq!(s["formula"], "Σ present values");
    states_the_totals_rule(&out, "the present value");
}

/// AC41 (R42, R2, R12): the NPV that `tvm.profitability_index` and
/// `tvm.equivalent_annual_annuity` show is the NPV of `tvm.npv`, digit for digit, also where
/// the exact sum and the decimal additions differ.
#[test]
fn ac41_the_npv_coincides_across_the_three_methods() {
    let input = json!({"rate": "0.1", "cash_flows": ["-1000", "1", "1", "1"]});
    let npv = ok("tvm.npv", &input);
    for method in ["tvm.profitability_index", "tvm.equivalent_annual_annuity"] {
        let out = ok(method, &input);
        assert_eq!(out["value"]["npv"], NPV, "{method}");
        assert_eq!(out["value"]["npv"], npv["value"]["npv"], "{method}");
        assert_eq!(step(&out, "Net present value")["value"], NPV, "{method}");
        states_the_totals_rule(&out, "the NPV");
    }
}

/// AC40 (R42): only the total can leave the decimal range, never a partial sum. The largest
/// decimal twice, then minus itself, at a rate of 0: the exact total is the largest decimal,
/// where the decimal additions in order failed with `FM-E008` at the second term.
#[test]
fn ac40_a_partial_sum_beyond_the_range_is_not_an_error() {
    let max = "79228162514264337593543950335";
    let flows = json!([max, max, format!("-{max}")]);
    let out = ok("tvm.npv", &json!({"rate": "0", "cash_flows": flows}));
    assert_eq!(out["value"]["npv"], max);
    let out = ok(
        "tvm.present_value",
        &json!({"rate": "0", "cash_flows": flows, "timing": "end_of_period"}),
    );
    assert_eq!(out["value"]["present_value"], max);
    let total = d(&out["value"]["present_value"]);
    assert_eq!(total, Decimal::MAX);
}
