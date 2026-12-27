//! SPEC-0016 amendment A and SPEC-0015 amendment of 2026-12-25 (issue #556): every finding of
//! the promotion audit and review of `tvm.payback`, `tvm.profitability_index`,
//! `tvm.equivalent_annual_annuity` and `tvm.xmirr`, and `tvm.mirr` version 4. Written before
//! the implementation (tasks T17 of SPEC-0016 and T21 of SPEC-0015).
//!
//! Expected values come from closed forms written beside each test and from the 50-digit
//! reference `scripts/reference_capital_budgeting.py` (Python `decimal`, written from the
//! spec); the independent check of these values is the numerical audit.

use std::str::FromStr;

use fairmark_core::{output_schema, run};
use rust_decimal::Decimal;
use serde_json::{json, Value};

// ---------------------------------------------------------------- helpers

fn ok(method: &str, input: &Value) -> Value {
    run(method, &input.to_string()).unwrap_or_else(|e| panic!("{method}: {} {e}", e.code()))
}

fn report(method: &str, input: &Value) -> Value {
    match run(method, &input.to_string()) {
        Ok(out) => panic!("{method} succeeded: {out:#}"),
        Err(e) => serde_json::to_value(e.to_report()).unwrap(),
    }
}

fn errors(report: &Value) -> &Vec<Value> {
    report["errors"].as_array().unwrap()
}

fn entry<'a>(report: &'a Value, code: &str, pointer: &str) -> &'a Value {
    errors(report)
        .iter()
        .find(|e| e["code"] == code && e["pointer"] == pointer)
        .unwrap_or_else(|| panic!("no {code} at {pointer} in {report:#}"))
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

fn has_convention(out: &Value, text: &str) -> bool {
    conventions(out).iter().any(|c| c.contains(text))
}

fn steps(out: &Value) -> &Vec<Value> {
    out["explain"]["steps"].as_array().unwrap()
}

/// The step whose label starts with `label`.
fn step<'a>(out: &'a Value, label: &str) -> &'a Value {
    steps(out)
        .iter()
        .find(|s| s["label"].as_str().unwrap().starts_with(label))
        .unwrap_or_else(|| panic!("no step {label:?} in {:#}", out["explain"]["steps"]))
}

fn not_computed<'a>(out: &'a Value, pointer: &str) -> &'a Value {
    out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["pointer"] == pointer)
        .unwrap_or_else(|| panic!("{pointer} not listed in {:#}", out["diagnostics"]))
}

fn dated(flows: &[(&str, &str)]) -> Value {
    flows
        .iter()
        .map(|(date, amount)| json!({"date": date, "amount": amount}))
        .collect()
}

/// `|value − expected| ≤ tolerance`.
fn close(value: &Value, expected: &str, tolerance: &str) {
    let (v, e, t) = (
        d(value),
        Decimal::from_str(expected).unwrap(),
        Decimal::from_str(tolerance).unwrap(),
    );
    assert!((v - e).abs() <= t, "{v} is not within {t} of {e}");
}

/// One unit in the last digit of a decimal as written.
fn ulp(v: Decimal) -> Decimal {
    Decimal::new(1, v.scale())
}

const BELOW: &str = "below the decimal precision";

// ---------------------------------------------------------------- tvm.xmirr: netting (R23)

/// AC25 (R23, A-D1): flows of one instant under the day count are netted, as `tvm.xirr` nets
/// them. Under 30/360 the 30th and the 31st of January are one instant: −100 + 50 = −50 at the
/// origin, +100 one year later, so the growth is 100 / 50 = 2 over one year: 1.
#[test]
fn ac25_flows_of_one_instant_are_netted() {
    let out = ok(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2020-01-30", "-100"), ("2020-01-31", "50"),
                                       ("2021-01-30", "100")]),
                "finance_rate": "0.1", "reinvest_rate": "0.1", "day_count": "thirty_360"}),
    );
    let v = &out["value"];
    assert_eq!(d(&v["xmirr"]), Decimal::ONE, "{v:#}");
    let flows = v["flows"].as_array().unwrap();
    assert_eq!(flows.len(), 2);
    assert_eq!(flows[0]["date"], "2020-01-30");
    assert_eq!(d(&flows[0]["amount"]), Decimal::from(-50));
    let netting = step(&out, "Netted flows, 2020-01-30, 2020-01-31");
    assert_eq!(netting["formula"], "-100 + 50");
    assert!(
        has_convention(&out, "1 instant netted"),
        "{:#?}",
        conventions(&out)
    );
    assert!(has_convention(&out, "as tvm.xirr does"));
}

// ---------------------------------------------------------------- growth before the rounding

/// SPEC-0015 AC22 (R20): `tvm.mirr` version 4 takes the root of the quotient of the sums before
/// their rounding. PV− = −100 / (1 + 10^14)^2, shown −0.00000000000000000000000001 (two
/// significant digits); FV+ = 50 × 1.1 + 60 = 115. Closed form
/// 1.15^(1/4) × (1 + 10^14)^(1/2) − 1 = 10355579.763416272802888176849… (50-digit reference).
#[test]
fn mirr_v4_the_growth_is_that_of_the_sums_before_their_rounding() {
    let out = ok(
        "tvm.mirr",
        &json!({"cash_flows": ["0", "0", "-100", "50", "60"],
                "finance_rate": "100000000000000", "reinvest_rate": "0.1"}),
    );
    let v = &out["value"];
    assert_eq!(out["meta"]["method_version"], "4");
    close(
        &v["mirr"],
        "10355579.763416272802888176849",
        "0.000000000000000000001",
    );
    assert_eq!(v["pv_negative_flows"], "-0.00000000000000000000000001");
    assert_eq!(v["fv_positive_flows"], "115");
    // R46 (second audit A1): −PV− is shown with one significant digit, from which the root
    // does not give the rate within one unit of its last digit, so the step writes the symbols
    // and takes the exact sums.
    let s = step(&out, "Modified internal rate of return");
    assert_eq!(s["formula"], "(FV+ / −PV−)^(1/4) − 1");
    assert!(s["label"]
        .as_str()
        .unwrap()
        .contains("computed from the exact FV+ and −PV−"));
    assert!(
        has_convention(&out, "before their rounding"),
        "{:#?}",
        conventions(&out)
    );
}

/// SPEC-0015 AC23 (R21): a rate below the precision is 0 and says so; it is never silent.
/// Flows −1, 1, 0 at a reinvestment rate of 10^-28: q = 1 + 10^-28 over two periods, so the rate
/// is about 5 × 10^-29 − 1.25 × 10^-57, below half of 10^-28.
#[test]
fn mirr_v4_a_rate_below_the_precision_is_reported() {
    let out = ok(
        "tvm.mirr",
        &json!({"cash_flows": ["-1", "1", "0"], "finance_rate": "0.1",
                "reinvest_rate": "0.0000000000000000000000000001"}),
    );
    assert_eq!(out["value"]["mirr"], "0");
    let s = step(&out, "Modified internal rate of return");
    assert!(s["label"].as_str().unwrap().contains(BELOW), "{s:#}");
    assert!(has_convention(&out, BELOW), "{:#?}", conventions(&out));
}

/// SPEC-0015 AC23 (R21): only a rate that no decimal holds is `FM-E008`, and its message says
/// that it exceeds the range. q = 7 × 10^28 / 10^-28 over one period.
#[test]
fn mirr_v4_a_rate_beyond_the_range_is_an_error_that_says_so() {
    let r = report(
        "tvm.mirr",
        &json!({"cash_flows": ["-0.0000000000000000000000000001", "70000000000000000000000000000"],
                "finance_rate": "0", "reinvest_rate": "0"}),
    );
    let e = entry(&r, "FM-E008", "/cash_flows");
    let message = e["message"].as_str().unwrap();
    assert!(
        message.contains("modified internal rate of return"),
        "{e:#}"
    );
    assert!(message.contains("exceeds the decimal range"), "{e:#}");
}

/// AC26 (R24): +1 on 1900-01-01 and −1 on 2199-12-31. Both values share the year fraction T, so
/// q = (1.1 × (1 + f))^T and the rate is 1.1 (1 + f) − 1 exactly: 0.32 and 0.43. The present
/// value of the outflow is about 1.7 × 10^-24 at 0.2 (five significant digits shown) and about
/// 6.2 × 10^-35 at 0.3 (below the precision, shown 0): neither is refused.
#[test]
fn ac26_a_long_horizon_computes_from_the_sums_before_their_rounding() {
    for (finance, expected) in [("0.2", "0.32"), ("0.3", "0.43")] {
        let out = ok(
            "tvm.xmirr",
            &json!({"cash_flows": dated(&[("1900-01-01", "1"), ("2199-12-31", "-1")]),
                    "finance_rate": finance, "reinvest_rate": "0.1"}),
        );
        close(
            &out["value"]["xmirr"],
            expected,
            "0.0000000000000000000000000001",
        );
    }
}

/// AC27 (R24): FV+ = 10^-20 × 0.01^(3652 / 365) ≈ 9.75 × 10^-41 is below the precision: shown
/// 0 and marked, while the rate is computed from it: (FV+ / 100)^(365 / 3653) − 1 =
/// −0.99993656130662306393446212041… (50-digit reference).
#[test]
fn ac27_a_sum_below_the_precision_still_gives_the_rate() {
    let out = ok(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2020-01-01", "-100"),
                                       ("2020-01-02", "0.00000000000000000001"),
                                       ("2030-01-01", "0")]),
                "finance_rate": "0.1", "reinvest_rate": "-0.99"}),
    );
    let v = &out["value"];
    assert_eq!(v["fv_positive_flows"], "0");
    let s = step(&out, "FV of positive flows at the reinvestment rate");
    assert!(s["label"].as_str().unwrap().contains(BELOW), "{s:#}");
    // Review 2 of #557 (R46): the root takes the exact FV+, never the 0 shown.
    let s = step(&out, "Modified internal rate of return (dated flows)");
    assert!(s["label"]
        .as_str()
        .unwrap()
        .contains("computed from the exact FV+"));
    assert!(!s["formula"].as_str().unwrap().contains("(0 /"), "{s:#}");
    close(
        &v["xmirr"],
        "-0.9999365613066230639344621204",
        "0.0000000000000000000000000001",
    );
    assert_eq!(out["diagnostics"]["warnings"][0]["code"], "FM-W019");
}

// ---------------------------------------------------------------- tvm.payback (R25, R35)

/// AC28 (R25): a cumulative value is the exact cumulative value rounded once. Present values
/// −1, 1/3, 1/3, 1/3 at 0.5: the cumulative present value at period 3 is exactly 0, shown 0;
/// −1000, 141.3 / 1.1, 1054.57 / 1.21 at 0.10: exactly 0 at period 2. The sums of the rounded
/// values give −10^-28 and 10^-24 or so instead.
#[test]
fn ac28_a_cumulative_value_is_the_exact_value_rounded_once() {
    for (flows, rate, at) in [
        (json!(["-1", "0.5", "0.75", "1.125"]), "0.5", 3),
        (json!(["-1000", "141.3", "1054.57"]), "0.10", 2),
    ] {
        let out = ok(
            "tvm.payback",
            &json!({"cash_flows": flows, "rate": rate, "interpolation": "whole_period"}),
        );
        let cumulative = &out["value"]["cumulative_present_values"];
        assert_eq!(cumulative[at], "0", "{flows}: {cumulative}");
        assert_eq!(
            step(&out, &format!("Cumulative present value, t = {at}"))["value"],
            "0"
        );
        assert_eq!(
            d(&out["value"]["discounted_payback_period"]),
            Decimal::from(at)
        );
        assert!(has_convention(&out, "exact sum rounded once"));
    }
}

/// AC28 (R25): a cumulative value below the precision is shown 0, marked, and the decision
/// reads its sign. At rate 2, 2.9999999999999999999999999999 / 3 = 1 − 3.33… × 10^-29, so the
/// cumulative present value at period 1 is −3.33… × 10^-29: negative, below the precision.
#[test]
fn ac28_a_cumulative_value_below_the_precision_is_marked() {
    let out = ok(
        "tvm.payback",
        &json!({"cash_flows": ["-1", "2.9999999999999999999999999999"], "rate": "2",
                "interpolation": "linear"}),
    );
    let v = &out["value"];
    assert_eq!(v["cumulative_present_values"][1], "0");
    let s = step(&out, "Cumulative present value, t = 1");
    assert!(s["label"].as_str().unwrap().contains(BELOW), "{s:#}");
    assert_eq!(v["discounted_recovered"], false);
    let reason = not_computed(&out, "/value/discounted_payback_period")["reason"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(reason.contains("below zero"), "{reason}");
    assert!(reason.contains(BELOW), "{reason}");
}

/// AC35 (R35): the fields that follow a recovery, named in the conventions.
#[test]
fn ac35_the_fields_after_a_recovery_are_named_in_the_conventions() {
    let never = ok(
        "tvm.payback",
        &json!({"cash_flows": ["-1000", "300", "300"], "interpolation": "linear"}),
    );
    assert!(
        has_convention(
            &never,
            "cumulative_negative_again and cumulative_negative_again_period are null: no period \
             follows a recovery"
        ),
        "{:#?}",
        conventions(&never)
    );
    let once = ok(
        "tvm.payback",
        &json!({"cash_flows": ["-1000", "300", "400", "500", "200"], "rate": "0.1",
                "interpolation": "linear"}),
    );
    assert!(
        has_convention(
            &once,
            "cumulative_negative_again is false and cumulative_negative_again_period is null"
        ),
        "{:#?}",
        conventions(&once)
    );
    assert!(has_convention(
        &once,
        "discounted_cumulative_negative_again is false and \
         discounted_cumulative_negative_again_period is null"
    ));
}

// ---------------------------------------------------------------- tvm.xmirr: errors (R26, R27, R32)

/// AC29 (R26): every flow on one date gives the sign error and the zero horizon in one report,
/// under the default day count.
#[test]
fn ac29_one_date_reports_the_signs_and_the_zero_horizon() {
    let r = report(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2024-01-01", "-100"), ("2024-01-01", "50")]),
                "finance_rate": "0.1", "reinvest_rate": "0.1"}),
    );
    entry(&r, "FM-E006", "/cash_flows");
    let zero = errors(&r)
        .iter()
        .find(|e| e["code"] == "FM-E001" && e["pointer"] == "/cash_flows")
        .unwrap_or_else(|| panic!("no zero horizon in {r:#}"));
    assert_eq!(zero["reason"], "range");
}

/// AC35 (R32): the fix of the zero horizon asks for dates whose year fraction is above zero.
#[test]
fn ac35_the_fix_of_the_zero_horizon() {
    let r = report(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2024-01-30", "-100"), ("2024-01-31", "150")]),
                "finance_rate": "0.1", "reinvest_rate": "0.1", "day_count": "thirty_360"}),
    );
    let e = entry(&r, "FM-E001", "/cash_flows");
    assert!(
        e["fix"]
            .as_str()
            .unwrap()
            .contains("dates whose year fraction under the day count is above zero"),
        "{e:#}"
    );
}

/// AC30 (R27): a compounded value beyond the range is located at its flow, with the rate it
/// takes, and the fix names its date and the horizon. 10^28 × 11^30 has no decimal.
#[test]
fn ac30_a_value_beyond_the_range_is_located_at_its_flow() {
    let r = report(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2000-01-01", "10000000000000000000000000000"),
                                       ("2030-01-01", "-1")]),
                "finance_rate": "0.1", "reinvest_rate": "10"}),
    );
    let e = entry(&r, "FM-E008", "/cash_flows/0");
    let pointers: Vec<&str> = e["pointers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap())
        .collect();
    assert!(pointers.contains(&"/reinvest_rate"), "{e:#}");
    let message = e["message"].as_str().unwrap();
    assert!(message.contains("value at the latest date"), "{e:#}");
    let fix = e["fix"].as_str().unwrap();
    assert!(
        fix.contains("2000-01-01") && fix.contains("2030-01-01"),
        "{e:#}"
    );
}

/// AC30 (R27): an XMIRR beyond the range over one day is caused by the dates: the fix names
/// them, not the rates. q = 10^20 over 1/365 of a year.
#[test]
fn ac30_a_rate_beyond_the_range_names_the_dates() {
    let r = report(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2024-01-01", "-1"), ("2024-01-02", "100000000000000000000")]),
                "finance_rate": "0", "reinvest_rate": "0"}),
    );
    let e = entry(&r, "FM-E008", "/cash_flows");
    assert!(e["message"].as_str().unwrap().contains("XMIRR"), "{e:#}");
    let fix = e["fix"].as_str().unwrap();
    assert!(
        fix.contains("2024-01-01") && fix.contains("2024-01-02"),
        "{e:#}"
    );
    assert!(!fix.contains("_rate`"), "{e:#}");
    let pointers: Vec<&str> = e["pointers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap())
        .collect();
    assert!(pointers.contains(&"/cash_flows/0/date"), "{e:#}");
    assert!(pointers.contains(&"/cash_flows/1/date"), "{e:#}");
}

// ---------------------------------------------------------------- messages (R28)

/// AC31 (R28): each `FM-E008` of the index and of the annuity names its value.
#[test]
fn ac31_messages_name_the_value_beyond_the_range() {
    let message = |method: &str, input: Value| -> String {
        let r = report(method, &input);
        let e = errors(&r)
            .iter()
            .find(|e| e["code"] == "FM-E008")
            .unwrap_or_else(|| panic!("no FM-E008 in {r:#}"));
        e["message"].as_str().unwrap().to_owned()
    };
    // 6 × 10^28 twice: the NPV fits (−5 × 10^28 first), the future flows do not.
    let m = message(
        "tvm.profitability_index",
        json!({"rate": "0", "cash_flows": ["-50000000000000000000000000000",
               "60000000000000000000000000000", "60000000000000000000000000000"]}),
    );
    assert!(m.contains("present value of the future flows"), "{m}");
    // 7 × 10^28 / 10^-28.
    let m = message(
        "tvm.profitability_index",
        json!({"rate": "0", "cash_flows": ["-0.0000000000000000000000000001",
               "70000000000000000000000000000"]}),
    );
    assert!(m.contains("profitability index"), "{m}");
    let m = message(
        "tvm.profitability_index",
        json!({"rate": "0", "cash_flows": ["-1", "60000000000000000000000000000",
               "60000000000000000000000000000"]}),
    );
    assert!(m.contains("net present value"), "{m}");
    // (1 − 0.9999999)^−10 = 10^70: the annuity factor has no decimal.
    let m = message(
        "tvm.equivalent_annual_annuity",
        json!({"rate": "-0.9999999", "cash_flows": ["-1", "0", "0", "0", "0", "0", "0", "0",
               "0", "0", "0"]}),
    );
    assert!(m.contains("annuity factor"), "{m}");
    // NPV ≈ 10^10 over a factor of about 10^-20.
    let m = message(
        "tvm.equivalent_annual_annuity",
        json!({"rate": "100000000000000000000", "cash_flows": ["10000000000", "0"]}),
    );
    assert!(m.contains("equivalent annual annuity"), "{m}");
}

// ---------------------------------------------------------------- the bound of R29

/// AC32 (R29, as amended by R42): the NPV and PV(1..n) − I_0 can differ by more than one unit
/// in the last digit of PV(1..n); the difference is within the bound the convention states,
/// which the test computes from the units of the last digits of the values shown.
#[test]
fn ac32_the_npv_and_the_future_flows_are_within_the_stated_bound() {
    let flows = [
        "-7654777807748",
        "19831.15",
        "46748.7",
        "3",
        "123456.789",
        "0.001",
        "98765432.1",
        "7",
        "0.5",
        "1234567890.12",
    ];
    let out = ok(
        "tvm.profitability_index",
        &json!({"rate": "0.07", "cash_flows": flows}),
    );
    let v = &out["value"];
    let pvs: Vec<Decimal> = v["present_values"]
        .as_array()
        .unwrap()
        .iter()
        .map(d)
        .collect();
    let future = d(&v["pv_future_flows"]);
    // Exact differences, as whole numbers of 10^-24: a decimal subtraction would round them.
    let exact = |x: Decimal| -> i128 {
        assert!(x.scale() <= 24, "{x}");
        x.mantissa() * 10i128.pow(24 - x.scale())
    };
    let difference =
        (exact(d(&v["npv"])) - (exact(future) - exact(d(&v["initial_investment"])))).abs();
    assert!(
        difference > exact(ulp(future)),
        "{difference} within one unit of {future}"
    );
    // R29 as amended by R42: half a unit of the NPV, of each present value shown after t = 0
    // and of PV(1..n): the NPV rounds the exact sum of the values shown once.
    let half = Decimal::new(5, 1);
    let npv = d(&v["npv"]);
    let (mut bound, mut largest) = (half * (ulp(future) + ulp(npv)), ulp(future).max(ulp(npv)));
    for pv in &pvs[1..] {
        bound += half * ulp(*pv);
        largest = largest.max(ulp(*pv));
    }
    // The bound rounded up to the 24 places of the comparison: it only grows.
    let ceiling = bound.round_dp_with_strategy(24, rust_decimal::RoundingStrategy::AwayFromZero);
    assert!(difference <= exact(ceiling), "{difference} beyond {bound}");
    let n = Decimal::from(pvs.len() - 1);
    assert!(bound <= (n + Decimal::TWO) / Decimal::TWO * largest);
    assert!(
        has_convention(
            &out,
            "at most (n + 2)/2 units in the last digit of the largest of those values"
        ),
        "{:#?}",
        conventions(&out)
    );
}

// ---------------------------------------------------------------- outputs and schema (R30, R34)

/// AC33 (R30): the descriptions of the year fractions, the payback period and the recovery.
#[test]
fn ac33_the_descriptions_say_what_the_engine_does() {
    let schema = output_schema("tvm.xmirr").unwrap().to_string();
    assert!(
        !schema.contains("rounded once to 28 decimal places"),
        "{schema}"
    );
    assert!(schema.contains("96-bit mantissa"));
    let schema = output_schema("tvm.payback").unwrap().to_string();
    assert!(schema.contains("out_of_range"));
    assert!(schema.contains("after it first fell below zero"));
    let out = ok(
        "tvm.payback",
        &json!({"cash_flows": ["0", "-100"], "interpolation": "linear"}),
    );
    assert_eq!(out["value"]["recovered"], false);
}

/// AC33 (R34): two valuation dates, two fields, the one that does not apply null and listed.
#[test]
fn ac33_each_flow_has_one_field_per_valuation_date() {
    let out = ok(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2024-01-01", "-1000"), ("2024-07-01", "0"),
                                       ("2025-01-01", "1500")]),
                "finance_rate": "0.1", "reinvest_rate": "0.12"}),
    );
    let flows = out["value"]["flows"].as_array().unwrap();
    assert!(flows[0].get("value").is_none(), "{:#}", flows[0]);
    assert_eq!(flows[0]["present_value_at_origin"], "-1000");
    assert_eq!(flows[0]["value_at_horizon"], Value::Null);
    assert_eq!(
        not_computed(&out, "/value/flows/0/value_at_horizon")["reason_code"],
        "not_applicable"
    );
    assert_eq!(flows[1]["present_value_at_origin"], "0");
    assert_eq!(flows[1]["value_at_horizon"], "0");
    assert_eq!(flows[2]["present_value_at_origin"], Value::Null);
    assert_eq!(flows[2]["value_at_horizon"], "1500");
    assert_eq!(
        not_computed(&out, "/value/flows/2/present_value_at_origin")["reason_code"],
        "not_applicable"
    );
}

// ---------------------------------------------------------------- sums with numbers (R31)

/// AC34 (R31): the sums write their terms, `tvm.npv` from version 5 included (R39).
#[test]
fn ac34_sums_write_their_terms() {
    let input = json!({"rate": "0.1", "cash_flows": ["-1000", "300", "400"]});
    let pi = ok("tvm.profitability_index", &input);
    let pvs: Vec<String> = pi["value"]["present_values"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        step(&pi, "Present value of the future flows")["formula"],
        format!("{} + {}", pvs[1], pvs[2])
    );
    assert_eq!(
        step(&pi, "Net present value")["formula"],
        format!("-1000 + {} + {}", pvs[1], pvs[2])
    );
    let eaa = ok("tvm.equivalent_annual_annuity", &input);
    assert_eq!(
        step(&eaa, "Net present value")["formula"],
        format!("-1000 + {} + {}", pvs[1], pvs[2])
    );
    // tvm.npv version 5 (R39): the same helper, the value unchanged.
    let npv = ok("tvm.npv", &input);
    assert_eq!(
        step(&npv, "Net present value")["formula"],
        format!("-1000 + {} + {}", pvs[1], pvs[2])
    );
    assert_eq!(
        step(&npv, "Net present value")["value"],
        npv["value"]["npv"]
    );
    assert_eq!(npv["value"]["npv"], pi["value"]["npv"]);
    let x = ok(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2024-01-01", "-1000"), ("2025-01-01", "-500"),
                                       ("2026-01-01", "2000")]),
                "finance_rate": "0.1", "reinvest_rate": "0.12", "day_count": "thirty_360"}),
    );
    let flows = x["value"]["flows"].as_array().unwrap();
    assert_eq!(
        step(&x, "PV of negative flows at the finance rate")["formula"],
        format!(
            "-1000 − {}",
            flows[1]["present_value_at_origin"]
                .as_str()
                .unwrap()
                .trim_start_matches('-')
        )
    );
    assert_eq!(
        step(&x, "FV of positive flows at the reinvestment rate")["formula"],
        "2000"
    );
}

// ---------------------------------------------------------------- versions (R37)

/// AC36 (R37): three methods stay at version 1, `tvm.xmirr` moves to version 2 (its output
/// fields of R34 are a breaking change of the version 1 snapshot); `tvm.mirr` is at version 4.
#[test]
fn ac36_versions() {
    for (method, version) in [
        ("tvm.payback", "1"),
        ("tvm.profitability_index", "1"),
        ("tvm.equivalent_annual_annuity", "1"),
        ("tvm.xmirr", "2"),
        ("tvm.mirr", "4"),
        ("tvm.npv", "5"),
        ("tvm.xnpv", "4"),
    ] {
        assert_eq!(
            fairmark_core::method(method).unwrap().version,
            version,
            "{method}"
        );
    }
}

// ---------------------------------------------------------------- sums rounded once (R38)

/// AC37 (R38, SPEC-0015 AC23a): a sum shown is the exact sum rounded once, decided by the exact
/// fallback at a halfway point. PV− = −10^-28 − 10^-28 / 2 = −1.5 × 10^-28 exactly: half to
/// even gives −2 × 10^-28; the decimal sum of the rounded terms gave −10^-28.
#[test]
fn ac37_a_sum_at_a_halfway_point_is_rounded_by_the_exact_fallback() {
    let out = ok(
        "tvm.mirr",
        &json!({"cash_flows": ["-0.0000000000000000000000000001",
                               "-0.0000000000000000000000000001", "1"],
                "finance_rate": "1", "reinvest_rate": "0"}),
    );
    assert_eq!(
        out["value"]["pv_negative_flows"],
        "-0.0000000000000000000000000002"
    );
    assert!(has_convention(
        &out,
        "each sum shown is the exact sum of the exact values"
    ));
    assert!(has_convention(&out, "within one unit of its last digit"));
}

/// AC38 (R40): the description of the year fraction of `tvm.xnpv` version 4.
#[test]
fn ac38_the_year_fraction_of_xnpv_is_described_as_computed() {
    let schema = output_schema("tvm.xnpv").unwrap().to_string();
    assert!(
        !schema.contains("rounded once to 28 decimal places"),
        "{schema}"
    );
    assert!(schema.contains("at most 28 decimal places and a 96-bit mantissa"));
}

/// AC39 (R39, R41, as amended by R42): the step "Net present value" of `tvm.npv` version 5 and
/// of `tvm.xnpv` version 4 writes its terms through the helper of R31, a negative term after the
/// first as a subtraction; its value is the exact sum of the present values shown, rounded once,
/// which the convention of the totals rule states.
#[test]
fn ac39_the_npv_and_the_xnpv_write_their_terms() {
    // The terms written: the present values shown, the sign of a later negative one as `−`.
    fn written(pvs: &[&str]) -> String {
        let mut formula = pvs[0].to_owned();
        for pv in &pvs[1..] {
            match pv.strip_prefix('-') {
                Some(magnitude) => formula.push_str(&format!(" − {magnitude}")),
                None => formula.push_str(&format!(" + {pv}")),
            }
        }
        formula
    }
    // The value is the exact sum rounded once: within half a unit of its last digit of the
    // exact sum, computed in whole numbers of 10^-28 (no decimal addition rounds it).
    fn is_the_exact_sum_rounded_once(value: Decimal, pvs: &[&str]) -> bool {
        let units = |x: Decimal| x.mantissa() * 10i128.pow(28 - x.scale());
        let exact: i128 = pvs
            .iter()
            .map(|p| units(Decimal::from_str(p).unwrap()))
            .sum();
        2 * (units(value) - exact).abs() <= units(ulp(value))
    }

    let npv = ok(
        "tvm.npv",
        &json!({"rate": "0.1", "cash_flows": ["-1000", "300", "-50", "800"]}),
    );
    let pvs: Vec<&str> = npv["value"]["present_values"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap())
        .collect();
    assert!(pvs[2].starts_with('-'), "{pvs:?}");
    let s = step(&npv, "Net present value");
    assert_eq!(s["formula"], written(&pvs));
    assert!(s["formula"].as_str().unwrap().contains(" − "), "{s:#}");
    assert_eq!(s["value"], npv["value"]["npv"]);
    assert!(is_the_exact_sum_rounded_once(d(&npv["value"]["npv"]), &pvs));
    assert!(has_convention(&npv, "totals rule: the NPV"));

    let xnpv = ok(
        "tvm.xnpv",
        &json!({"rate": "0.1",
                "cash_flows": dated(&[("2024-01-01", "-1000"), ("2025-01-01", "300"),
                                      ("2025-07-01", "-50"), ("2026-01-01", "800")])}),
    );
    let pvs: Vec<&str> = xnpv["value"]["flows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["present_value"].as_str().unwrap())
        .collect();
    // The flow at the valuation date is not discounted; the third is a payment.
    assert_eq!(pvs[0], "-1000");
    assert!(pvs[2].starts_with('-'), "{pvs:?}");
    let s = step(&xnpv, "Net present value");
    assert_eq!(s["formula"], written(&pvs));
    assert!(s["formula"].as_str().unwrap().contains(" − "), "{s:#}");
    assert_eq!(s["value"], xnpv["value"]["xnpv"]);
    assert!(is_the_exact_sum_rounded_once(
        d(&xnpv["value"]["xnpv"]),
        &pvs
    ));
    assert!(has_convention(&xnpv, "totals rule: the XNPV"));
}
