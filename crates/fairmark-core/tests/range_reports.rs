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
        "balloon_amount": balloon, "regime": "analytical"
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

// ---------------------------------------------------------------- decision D27, DCF

/// A value just below the largest decimal: two of them exceed the decimal range.
const NEAR_MAX: &str = "70000000000000000000000000000";

/// Fifteen flows of one, with `last` as the flow of period 15.
fn fifteen(last: &str) -> Vec<Value> {
    let mut flows = vec![json!("1"); 15];
    flows[14] = json!(last);
    flows
}

fn dcf(flows: Vec<Value>, rate: Value, terminal: Value) -> Value {
    let mut input = json!({"stages": [{"flows": flows}], "terminal": terminal});
    for (key, value) in rate.as_object().unwrap() {
        input[key] = value.clone();
    }
    input
}

/// The `out_of_range` entries of a result, by pointer, with their inputs to change.
fn out_of_range(out: &Value) -> Vec<(String, Value)> {
    out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["reason_code"] == "out_of_range")
        .map(|e| {
            assert_eq!(e["missing_any_of"], json!([]), "{e}");
            assert_eq!(e["permitted"], json!([]), "{e}");
            assert!(e["reason"].as_str().unwrap().contains("7.9 × 10^28"), "{e}");
            (
                e["pointer"].as_str().unwrap().to_owned(),
                e["inputs_to_change_pointers"].clone(),
            )
        })
        .collect()
}

/// Decision D27 (1): the present value of a flow beyond the range is `FM-E008` at the
/// discount rate, then the flow. At -0.99 the factor of period 15 is 10^30.
#[test]
fn d27_dcf_a_present_value_beyond_the_range_names_the_rate_then_the_flow() {
    let none = json!({"none": {}});
    let fcff = dcf(fifteen("1"), json!({"wacc": "-0.99"}), none.clone());
    let r = report("dcf.fcff", &fcff);
    assert_range_report(
        "dcf.fcff",
        &r,
        &["/wacc", "/stages/0/flows/14"],
        RESULT_BEYOND_RANGE,
    );
    let fcfe = dcf(fifteen("1"), json!({"cost_of_equity": "-0.99"}), none);
    let r = report("dcf.fcfe", &fcfe);
    assert_range_report(
        "dcf.fcfe",
        &r,
        &["/cost_of_equity", "/stages/0/flows/14"],
        RESULT_BEYOND_RANGE,
    );
}

/// Decision D27 (1): a discount factor beyond the range while the present value of its flow
/// fits is `null`, listed `out_of_range` with the discount rate input, never `FM-E008`.
#[test]
fn d27_dcf_a_discount_factor_beyond_the_range_is_not_computed() {
    let input = dcf(
        fifteen("0.0000000001"),
        json!({"wacc": "-0.99"}),
        json!({"none": {}}),
    );
    let out = run("dcf.fcff", &input.to_string()).unwrap_or_else(|e| panic!("{}: {e}", e.code()));
    let periods = out["value"]["periods"].as_array().unwrap();
    assert_eq!(periods[14]["discount_factor"], Value::Null, "{out}");
    assert_eq!(
        periods[14]["present_value"],
        json!("100000000000000000000"),
        "{out}"
    );
    assert_eq!(
        periods[13]["discount_factor"],
        json!("10000000000000000000000000000")
    );
    assert_eq!(
        out_of_range(&out),
        vec![(
            "/value/periods/14/discount_factor".to_owned(),
            json!(["/wacc"])
        )]
    );
    let conventions = out["explain"]["conventions"].as_array().unwrap();
    assert!(
        conventions.iter().any(|c| c
            .as_str()
            .unwrap()
            .starts_with("1 discount factor not computed")),
        "{conventions:?}"
    );
    // No step shows the discount factor not computed.
    assert!(!out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["label"]
            .as_str()
            .unwrap()
            .starts_with("Period 15: discount factor")));
}

/// Decision D27 (1), a curve of `dcf.fcfe`: the entry names the list of rates.
#[test]
fn d27_dcf_a_curve_names_the_list_of_rates() {
    let mut rates = vec![json!("-0.99"); 14];
    rates.push(json!("-0.9"));
    let mut flows = vec![json!("0"); 15];
    flows[0] = json!("1");
    flows[14] = json!("0.0000000001");
    let input = dcf(
        flows,
        json!({"cost_of_equity_per_period": rates}),
        json!({"none": {}}),
    );
    let out = run("dcf.fcfe", &input.to_string()).unwrap_or_else(|e| panic!("{}: {e}", e.code()));
    assert_eq!(
        out_of_range(&out),
        vec![(
            "/value/periods/14/discount_factor".to_owned(),
            json!(["/cost_of_equity_per_period"])
        )]
    );
    assert_eq!(
        out["value"]["periods"][14]["present_value"],
        json!("10000000000000000000")
    );
}

/// Decision D27 (1): the present value of the terminal value beyond the range names the
/// discount rate, then the terminal value; its discount factor alone beyond the range is
/// `null` and listed.
#[test]
fn d27_dcf_the_terminal_value_beyond_the_range() {
    let zeros = vec![json!("0"); 15];
    let given = |v: &str| json!({"given": {"value": v}});
    let r = report(
        "dcf.fcff",
        &dcf(zeros.clone(), json!({"wacc": "-0.99"}), given("1")),
    );
    assert_range_report(
        "dcf.fcff",
        &r,
        &["/wacc", "/terminal/given/value"],
        RESULT_BEYOND_RANGE,
    );
    let out = run(
        "dcf.fcff",
        &dcf(zeros, json!({"wacc": "-0.99"}), given("0")).to_string(),
    )
    .unwrap_or_else(|e| panic!("{}: {e}", e.code()));
    assert_eq!(out["value"]["terminal"]["discount_factor"], Value::Null);
    assert_eq!(out["value"]["terminal"]["present_value"], json!("0"));
    assert_eq!(
        out_of_range(&out),
        vec![
            (
                "/value/periods/14/discount_factor".to_owned(),
                json!(["/wacc"])
            ),
            (
                "/value/terminal/discount_factor".to_owned(),
                json!(["/wacc"])
            ),
        ]
    );
}

/// Decision D27 (1): a terminal value beyond the range names the terminal rate, the
/// technique and the last flow when the technique reads it; the report of a technique that
/// names its own fields is moved to the fields of the DCF.
#[test]
fn d27_dcf_a_terminal_technique_beyond_the_range_names_the_dcf_fields() {
    let gordon = json!({"tv.gordon": {"growth": "0.05", "first_flow": "last_flow_grown"}});
    let r = report(
        "dcf.fcff",
        &dcf(vec![json!(NEAR_MAX)], json!({"wacc": "0.1"}), gordon),
    );
    assert_range_report(
        "dcf.fcff",
        &r,
        &["/wacc", "/terminal/tv.gordon", "/stages/0/flows/0"],
        RESULT_BEYOND_RANGE,
    );
    let multiple = json!({"tv.exit_multiple": {
        "metric": "ebitda", "metric_value": NEAR_MAX, "multiple": "10"
    }});
    let r = report(
        "dcf.fcff",
        &dcf(vec![json!("1")], json!({"wacc": "0.1"}), multiple),
    );
    assert_range_report(
        "dcf.fcff",
        &r,
        &["/terminal/tv.exit_multiple"],
        RESULT_BEYOND_RANGE,
    );
    let limited = json!({"tv.limited_horizon": {
        "flow": NEAR_MAX, "periods": 5, "growth": "0", "residual_value": "0"
    }});
    let r = report(
        "dcf.fcff",
        &dcf(vec![json!("1")], json!({"wacc": "0.1"}), limited),
    );
    assert_range_report(
        "dcf.fcff",
        &r,
        &[
            "/wacc",
            "/terminal/tv.limited_horizon/periods",
            "/terminal/tv.limited_horizon/growth",
            "/terminal/tv.limited_horizon/flow",
        ],
        RESULT_BEYOND_RANGE,
    );
}

/// Decision D27 (1): the sums of the DCF beyond the range name the discount rate, then the
/// inputs given that the sum adds.
#[test]
fn d27_dcf_a_sum_beyond_the_range_names_the_rate_then_its_inputs() {
    let none = json!({"none": {}});
    let zero = json!({"wacc": "0"});
    // The present value of the explicit flows.
    let r = report(
        "dcf.fcff",
        &dcf(
            vec![json!(NEAR_MAX), json!(NEAR_MAX)],
            zero.clone(),
            none.clone(),
        ),
    );
    assert_range_report("dcf.fcff", &r, &["/wacc", "/stages"], RESULT_BEYOND_RANGE);
    // The value of operations.
    let given = json!({"given": {"value": NEAR_MAX}});
    let r = report(
        "dcf.fcff",
        &dcf(vec![json!(NEAR_MAX)], zero.clone(), given.clone()),
    );
    assert_range_report(
        "dcf.fcff",
        &r,
        &["/wacc", "/stages", "/terminal/given/value"],
        RESULT_BEYOND_RANGE,
    );
    // The same sum of `dcf.fcfe`.
    let r = report(
        "dcf.fcfe",
        &dcf(vec![json!(NEAR_MAX)], json!({"cost_of_equity": "0"}), given),
    );
    assert_range_report(
        "dcf.fcfe",
        &r,
        &["/cost_of_equity", "/stages", "/terminal/given/value"],
        RESULT_BEYOND_RANGE,
    );
    // The enterprise value.
    let mut input = dcf(vec![json!(NEAR_MAX)], zero.clone(), none.clone());
    input["non_operating_assets"] = json!([{"label": "Land", "value": NEAR_MAX}]);
    let r = report("dcf.fcff", &input);
    assert_range_report(
        "dcf.fcff",
        &r,
        &["/wacc", "/stages", "/non_operating_assets"],
        RESULT_BEYOND_RANGE,
    );
    // The equity value.
    let mut input = dcf(
        vec![json!(format!("-{NEAR_MAX}"))],
        zero.clone(),
        none.clone(),
    );
    input["net_financial_position"] = json!({"gross_debt": NEAR_MAX, "cash": "0"});
    let r = report("dcf.fcff", &input);
    assert_range_report(
        "dcf.fcff",
        &r,
        &["/wacc", "/stages", "/net_financial_position"],
        RESULT_BEYOND_RANGE,
    );
    let mut input = dcf(vec![json!(NEAR_MAX)], json!({"cost_of_equity": "0"}), none);
    input["non_operating_assets"] = json!([{"label": "Land", "value": NEAR_MAX}]);
    let r = report("dcf.fcfe", &input);
    assert_range_report(
        "dcf.fcfe",
        &r,
        &["/cost_of_equity", "/stages", "/non_operating_assets"],
        RESULT_BEYOND_RANGE,
    );
}

/// Decision D27, from the scan: a total of the bridge beyond the range names its lines.
#[test]
fn d27_dcf_a_bridge_total_beyond_the_range_names_its_lines() {
    let line = |label: &str| json!({"label": label, "value": NEAR_MAX});
    let mut input = dcf(vec![json!("1")], json!({"wacc": "0"}), json!({"none": {}}));
    input["non_operating_assets"] = json!([line("A"), line("B")]);
    let r = report("dcf.fcff", &input);
    assert_range_report(
        "dcf.fcff",
        &r,
        &["/non_operating_assets"],
        RESULT_BEYOND_RANGE,
    );
    let mut input = dcf(vec![json!("1")], json!({"wacc": "0"}), json!({"none": {}}));
    input["net_financial_position"] =
        json!({"gross_debt": NEAR_MAX, "cash": format!("-{NEAR_MAX}")});
    let r = report("dcf.fcff", &input);
    assert_range_report(
        "dcf.fcff",
        &r,
        &["/net_financial_position"],
        RESULT_BEYOND_RANGE,
    );
    let claim = |label: &str| json!({"label": label, "value": NEAR_MAX, "measurement_basis": "other", "basis_note": "n"});
    for field in ["debt_like_items", "non_controlling_interests"] {
        let mut input = dcf(vec![json!("1")], json!({"wacc": "0"}), json!({"none": {}}));
        input[field] = json!([claim("A"), claim("B")]);
        let r = report("dcf.fcff", &input);
        assert_range_report("dcf.fcff", &r, &[&format!("/{field}")], RESULT_BEYOND_RANGE);
    }
}

/// Decision D27, from the scan: a projected flow beyond the range names its stage and the
/// base flow; a flow built up from lines names the lines.
#[test]
fn d27_dcf_a_flow_beyond_the_range_names_its_stage() {
    let input = json!({
        "stages": [{"periods": 30, "projection": "constant_growth", "growth": "9"}],
        "base_flow": "1", "wacc": "0.1", "terminal": {"none": {}}
    });
    let r = report("dcf.fcff", &input);
    assert_range_report(
        "dcf.fcff",
        &r,
        &["/stages/0", "/base_flow"],
        RESULT_BEYOND_RANGE,
    );
    let line = |ebit: &str| {
        json!({"ebit": ebit, "depreciation_and_amortisation": NEAR_MAX,
               "capital_expenditure": "0", "change_in_net_working_capital": "0"})
    };
    let input = json!({
        "stages": [{"periods": 1, "projection": "given", "lines": [line(NEAR_MAX)]}],
        "notional_tax_rate": "0", "negative_ebit": "zero",
        "wacc": "0.1", "terminal": {"none": {}}
    });
    let r = report("dcf.fcff", &input);
    assert_range_report("dcf.fcff", &r, &["/stages/0/lines"], RESULT_BEYOND_RANGE);
}

// ---------------------------------------------------------------- decision D27, loans

/// Decision D27 (2): an instalment, a total paid or a total of interest beyond the range is
/// the report of R13 at the principal, the fields of the rate and the number of instalments.
#[test]
fn d27_loans_an_amount_beyond_the_range_names_the_principal() {
    // A = 10^28 × 101 at a periodic rate of 100 over one period.
    let instalment = json!({
        "principal": "10000000000000000000000000000", "periodic_rate": "100",
        "number_of_instalments": 1, "timing": "ordinary", "regime": "analytical"
    });
    let fields = ["/principal", "/periodic_rate", "/number_of_instalments"];
    let r = report("loans.instalment", &instalment);
    assert_range_report("loans.instalment", &r, &fields, RESULT_BEYOND_RANGE);
    // The instalment fits, the total paid of two instalments does not.
    let total = json!({
        "principal": NEAR_MAX, "periodic_rate": "0.5",
        "number_of_instalments": 2, "timing": "ordinary", "regime": "analytical"
    });
    let r = report("loans.instalment", &total);
    assert_range_report("loans.instalment", &r, &fields, RESULT_BEYOND_RANGE);
    // Form (a), with a balloon amount: every field given that sets the size.
    let form_a = json!({
        "principal": NEAR_MAX, "rate": "0.5", "compounding": "annual",
        "payment_frequency": "annual", "number_of_instalments": 2, "timing": "ordinary",
        "balloon_amount": "1", "regime": "analytical"
    });
    let r = report("loans.instalment", &form_a);
    assert_range_report(
        "loans.instalment",
        &r,
        &[
            "/principal",
            "/rate",
            "/compounding",
            "/payment_frequency",
            "/number_of_instalments",
            "/balloon_amount",
        ],
        RESULT_BEYOND_RANGE,
    );
    // The schedule: the interest of the first period, 1.5 × 7 × 10^28.
    let mut schedule = json!({
        "principal": NEAR_MAX, "periodic_rate": "1.5",
        "number_of_instalments": 2, "timing": "ordinary", "regime": "analytical"
    });
    for kind in ["french", "fixed_amortisation_schedule", "bullet"] {
        schedule["amortisation_type"] = json!(kind);
        let r = report("loans.amortisation_schedule", &schedule);
        assert_range_report(
            "loans.amortisation_schedule",
            &r,
            &fields,
            RESULT_BEYOND_RANGE,
        );
    }
}

/// Decision D27 (2): a rounded regular amount moves the balance by its rounding error,
/// compounded over the periods; beyond the range the report names the rounding first.
///
/// From version 4 (SPEC-0009 R32) a rounding that lets the balance grow, the case of the scan
/// (50,000 over 10,000 semi-annual instalments rounded to the cent), is refused with `FM-E023`
/// before any amount leaves the range (`loans_rounding.rs`). The case here was found by
/// bisection on the principal: at 0.01% a period over 10,000 periods, the largest principal
/// whose unrounded schedule fits; the instalment rounded to the unit, half to even, lowers it by
/// a fraction of a unit, the balances stay higher by up to 10,000 such fractions, and the total
/// of the instalments leaves the range.
///
/// Found with the release binary (`cargo build --release -p fairmark-cli`) by bisection on the
/// principal P between 10^20 and 2^96 − 1 of
/// `echo '{"principal": "<P>", "periodic_rate": "0.0001", "number_of_instalments": 10000,
/// "timing": "ordinary", "amortisation_type": "french"}' | target/release/fairmark run
/// loans.amortisation_schedule --value-only`, keeping the largest P whose exit status is 0, then
/// the same input with `"rounding": {"decimal_places": 0, "mode": "half_even"}` gives `FM-E008`.
/// Since version 5 (issue #561) the total of the instalments is the exact sum of the rows rounded
/// once, which a decimal no longer held for the principal found before
/// (50080293103587675113970109883, whose rows rounded one addition at a time stayed below the
/// limit); the bisection repeated with version 5 gives the principal below.
///
/// Version 6 (SPEC-0009 Amendment B): the reference is the same schedule in the analytical
/// regime, whose scale is derived (R40). At 0.01% over 10,000 periods it is no longer a
/// rounding to the unit that breaks the range: the analytical scale is then 0 too, and the
/// largest principal it holds, 50080293103587675113970108406, is below the one of
/// `constant_amount` rounded to the unit, 50080293103587675113970108423 (bisection with the
/// debug binary, 2026-12-29). The case is a rounding to more places than a decimal holds: a
/// principal of 27 digits over 3 periods, instalments rounded to 6 places, while its analytical
/// scale is 1.
#[test]
fn d27_loans_a_rounded_schedule_beyond_the_range_names_the_rounding() {
    let mut input = json!({
        "principal": "123456789012345678901234567", "periodic_rate": "0.0001",
        "number_of_instalments": 3, "timing": "ordinary", "amortisation_type": "french",
        "regime": "analytical"});
    assert!(run("loans.amortisation_schedule", &input.to_string()).is_ok());
    input["regime"] = json!("contractual");
    input["rounding"] =
        json!({"decimal_places": 6, "mode": "half_even", "applies_to": "constant_amount"});
    let r = report("loans.amortisation_schedule", &input);
    assert_range_report(
        "loans.amortisation_schedule",
        &r,
        &[
            "/rounding",
            "/principal",
            "/periodic_rate",
            "/number_of_instalments",
        ],
        RESULT_BEYOND_RANGE,
    );
}

/// R46 and decision D27: a terminal discount factor beyond the range has its `out_of_range`
/// entry only, never a second `not_applicable` one (run 51466951512 of pull request #541). At
/// −0.99 the factor of period 15 is 1 / 0.01^15 = 10^30, beyond 7.9 × 10^28.
#[test]
fn d27_dcf_a_terminal_discount_factor_beyond_the_range_has_one_entry() {
    let out = run(
        "dcf.fcff",
        &dcf(
            vec![json!("0"); 15],
            json!({"wacc": "-0.99"}),
            json!({"given": {"value": "0"}}),
        )
        .to_string(),
    )
    .unwrap_or_else(|e| panic!("{}: {e}", e.code()));
    let at: Vec<&Value> = out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["pointer"] == "/value/terminal/discount_factor")
        .collect();
    assert_eq!(at.len(), 1, "{at:?}");
    assert_eq!(at[0]["reason_code"], "out_of_range");
}
