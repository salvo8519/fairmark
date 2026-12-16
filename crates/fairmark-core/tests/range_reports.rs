//! SPEC-0015 decision D26: the two `FM-E008` without a field that task T13 left open, fixed
//! with the report shape of R13 and R19.
//!
//! (a) The present value of the balloon amount of a loan beyond the decimal range: `FM-E008`
//! at the rate given, `reason` `range`, the fields that set the size in `pointers`, the limit
//! in `expected` and a fix that names them.
//!
//! (b) A discount factor of `tvm.present_value` beyond the decimal range (a cumulative growth
//! below about 1.26 × 10^-29) while the present value of its flow fits: the partial result of
//! decision D1, the factor `null` and one `out_of_range` entry in `diagnostics.not_computed`.
//! A present value beyond the range is `FM-E008` at the flow.
//!
//! Expected values, independent of the engine: with a periodic rate of -0.99 the growth of k
//! periods is 0.01^k = 10^(-2k), so the discount factor of 15 periods is 10^30, above the
//! largest decimal, 2^96 − 1 = 79228162514264337593543950335 (about 7.9 × 10^28), and the one
//! of 14 periods, 10^28, is below it. The annuity factor of 14 ordinary payments at -0.99 is
//! (10^28 − 1) / 0.99, about 1.01 × 10^28, inside the range; a balloon of 100 is worth
//! 100 × 10^28 = 10^30 at the start, beyond it.

use fairmark_core::run;
use serde_json::{json, Value};

/// The `expected` of the report of the balloon (decision D26): the quantity refused.
const BALLOON_BEYOND_RANGE: &str =
    "a present value of the balloon amount of at most about 7.9 × 10^28";

/// The `expected` of R13, reused for a present value of `tvm.present_value`.
const RESULT_BEYOND_RANGE: &str = "a result of at most about 7.9 × 10^28 in absolute value";

fn report(method: &str, input: &Value) -> Value {
    let err = run(method, &input.to_string())
        .map(|out| panic!("{method}: a result instead of an error: {out}"))
        .unwrap_err();
    let report = serde_json::to_value(err.to_report()).unwrap();
    assert_eq!(report["code"], err.code());
    report
}

/// Asserts an `FM-E008` with `reason` `range` at `pointer`, `fields` (the pointer first) in
/// `pointers`, `expected`, the limit in the message and a fix that names every field.
fn assert_range_report(method: &str, r: &Value, fields: &[&str], expected: &str) {
    assert_eq!(r["code"], "FM-E008", "{method}: {r:#}");
    assert_eq!(r["reason"], "range", "{method}: {r:#}");
    assert_eq!(r["pointer"], fields[0], "{method}: {r:#}");
    assert_eq!(r["pointers"], json!(fields), "{method}: {r:#}");
    assert_eq!(r["expected"], json!([expected]), "{method}: {r:#}");
    assert!(
        r["message"].as_str().unwrap().contains("7.9 × 10^28"),
        "{method}: the message does not state the limit: {r:#}"
    );
    let fix = r["fix"].as_str().unwrap_or_default();
    for field in fields {
        assert!(
            fix.contains(&format!("`{field}`")),
            "{method}: the fix does not name {field}: {fix:?}"
        );
    }
    assert_eq!(r["errors"].as_array().unwrap().len(), 1, "{method}: {r:#}");
}

fn loan(rate: Value, balloon: &str) -> Value {
    let mut input = json!({
        "principal": "1000", "number_of_instalments": 14, "timing": "ordinary",
        "balloon_amount": balloon
    });
    for (key, value) in rate.as_object().unwrap() {
        input[key] = value.clone();
    }
    input
}

/// Decision D26 (a): both forms, both methods of the level instalment.
#[test]
fn d26a_a_balloon_whose_present_value_exceeds_the_range_names_the_rate() {
    let forms = [
        (
            json!({"periodic_rate": "-0.99"}),
            vec![
                "/periodic_rate",
                "/number_of_instalments",
                "/balloon_amount",
            ],
        ),
        (
            json!({"rate": "-0.99", "compounding": "annual", "payment_frequency": "annual"}),
            vec![
                "/rate",
                "/compounding",
                "/payment_frequency",
                "/number_of_instalments",
                "/balloon_amount",
            ],
        ),
    ];
    for (form, fields) in forms {
        for method in ["loans.instalment", "loans.amortisation_schedule"] {
            let mut input = loan(form.clone(), "100");
            if method == "loans.amortisation_schedule" {
                input["amortisation_type"] = json!("french");
            }
            let r = report(method, &input);
            assert_range_report(method, &r, &fields, BALLOON_BEYOND_RANGE);
            assert!(
                r["message"].as_str().unwrap().contains("balloon amount"),
                "{method}: {r:#}"
            );
        }
    }
}

/// The control of (a): a balloon of 1 is worth 10^28 at the start, inside the range, and the
/// instalment is returned.
#[test]
fn d26a_a_balloon_whose_present_value_fits_is_computed() {
    let input = loan(json!({"periodic_rate": "-0.99"}), "1");
    let out = run("loans.instalment", &input.to_string()).expect("the balloon fits");
    assert!(out["value"]["instalment"].is_string(), "{out}");
}

fn flows(n: usize, last: &str) -> Vec<Value> {
    let mut flows = vec![json!("0"); n];
    flows[0] = json!("1");
    flows[n - 1] = json!(last);
    flows
}

/// The `not_computed` entry of a discount factor, and the rest of the result.
fn assert_factor_not_computed(out: &Value, index: usize, inputs: &[&str]) {
    let value = &out["value"];
    let dfs = value["discount_factors"].as_array().unwrap();
    for (k, df) in dfs.iter().enumerate() {
        if k == index {
            assert_eq!(df, &Value::Null, "{out}");
        } else {
            assert!(df.is_string(), "factor {k}: {out}");
        }
    }
    assert!(value["present_value"].is_string(), "{out}");
    for pv in value["present_values"].as_array().unwrap() {
        assert!(pv.is_string(), "{out}");
    }
    let listed = out["diagnostics"]["not_computed"].as_array().unwrap();
    assert_eq!(listed.len(), 1, "{listed:?}");
    let e = &listed[0];
    assert_eq!(e["pointer"], format!("/value/discount_factors/{index}"));
    assert_eq!(e["reason_code"], "out_of_range");
    assert_eq!(e["inputs_to_change_pointers"], json!(inputs));
    assert_eq!(e["missing_any_of"], json!([]));
    assert_eq!(e["permitted"], json!([]));
    let reason = e["reason"].as_str().unwrap();
    assert!(reason.contains("7.9 × 10^28"), "{reason}");
    assert!(
        reason.contains(&format!("period {}", index + 1)),
        "{reason}"
    );
    let lines: Vec<&str> = out["explain"]["conventions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap())
        .filter(|c| c.contains("not computed"))
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("discount factor"), "{}", lines[0]);
    assert!(lines[0].contains("7.9 × 10^28"), "{}", lines[0]);
    // No step shows the discount factor not computed.
    let label = format!("Period {}: discount factor", index + 1);
    assert!(
        !out["explain"]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["label"].as_str().unwrap().starts_with(&label)),
        "{out}"
    );
}

/// Decision D26 (b), one rate: the discount factor of period 15 at -0.99 is 10^30; the flow
/// of 10^-10 is worth 10^20, which fits.
#[test]
fn d26b_one_rate_a_discount_factor_beyond_the_range_is_not_computed() {
    let input = json!({
        "cash_flows": flows(15, "0.0000000001"), "rate": "-0.99", "timing": "end_of_period"
    });
    let out = run("tvm.present_value", &input.to_string())
        .unwrap_or_else(|e| panic!("{}: {e}", e.code()));
    assert_factor_not_computed(&out, 14, &["/rate"]);
    assert_eq!(
        out["value"]["present_values"][14],
        json!("100000000000000000000")
    );
    assert_eq!(
        out["value"]["discount_factors"][13],
        json!("10000000000000000000000000000")
    );
}

/// Decision D26 (b), a curve: G_2 = 10^-16 × 10^-14 = 10^-30, so the discount factor of
/// period 2 is 10^30; the flow of 10^-10 is worth 10^20.
#[test]
fn d26b_a_curve_a_discount_factor_beyond_the_range_is_not_computed() {
    let input = json!({
        "cash_flows": ["1", "0.0000000001"],
        "period_rates": ["-0.9999999999999999", "-0.99999999999999"],
        "timing": "end_of_period"
    });
    let out = run("tvm.present_value", &input.to_string())
        .unwrap_or_else(|e| panic!("{}: {e}", e.code()));
    assert_factor_not_computed(&out, 1, &["/period_rates"]);
    assert_eq!(
        out["value"]["present_values"][1],
        json!("100000000000000000000")
    );
}

/// Decision D26 (b): a present value beyond the range is `FM-E008` at its flow, with the rate.
#[test]
fn d26b_a_present_value_beyond_the_range_names_the_flow() {
    let one = json!({"cash_flows": flows(15, "1"), "rate": "-0.99", "timing": "end_of_period"});
    let r = report("tvm.present_value", &one);
    assert_range_report(
        "tvm.present_value",
        &r,
        &["/cash_flows/14", "/rate"],
        RESULT_BEYOND_RANGE,
    );
    let curve = json!({
        "cash_flows": ["1", "1"],
        "period_rates": ["-0.9999999999999999", "-0.99999999999999"],
        "timing": "end_of_period"
    });
    let r = report("tvm.present_value", &curve);
    assert_range_report(
        "tvm.present_value",
        &r,
        &["/cash_flows/1", "/period_rates"],
        RESULT_BEYOND_RANGE,
    );
}

/// Decision D26 (b): the sum of present values beyond the range is `FM-E008` at the flows.
#[test]
fn d26b_a_sum_beyond_the_range_names_the_flows() {
    let input = json!({
        "cash_flows": ["50000000000000000000000000000", "50000000000000000000000000000"],
        "rate": "0", "timing": "beginning_of_period"
    });
    let r = report("tvm.present_value", &input);
    assert_range_report(
        "tvm.present_value",
        &r,
        &["/cash_flows", "/rate"],
        RESULT_BEYOND_RANGE,
    );
}
