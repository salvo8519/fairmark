//! SPEC-0015 decision D27: the paths of the version table that still returned an `FM-E008`
//! without a field, found by a scan with extreme inputs (rates near the lower bound, long
//! horizons, amounts near 10^28), each with the report shape of R13, R19 and D26.
//!
//! An amount beyond the decimal range is `FM-E008` with `reason` `range` at the input that
//! drives it, the other inputs in `pointers`, the limit in `expected` and a fix that names
//! them. A factor, a ratio or a growth rate that can be left out is `null`, listed in
//! `diagnostics.not_computed` with the reason code `out_of_range` and the inputs to change.
//!
//! Expected values, independent of the engine: at a rate of -0.99 the growth of k periods is
//! 10^(-2k), so 15 periods give a factor of 10^30, above the largest decimal,
//! 2^96 − 1 = 79228162514264337593543950335 (about 7.9 × 10^28). Two amounts of 7 × 10^28 add
//! up to 1.4 × 10^29, beyond it.

use fairmark_core::run;
use serde_json::{json, Value};

/// The `expected` of R13.
const RESULT_BEYOND_RANGE: &str = "a result of at most about 7.9 × 10^28 in absolute value";

/// The `expected` of an amount of a `ratios.*` method beyond the range (SPEC-0007 R18).
const AMOUNT_BEYOND_RANGE: &str = "an amount of at most about 7.9 × 10^28 in absolute value";

/// A value just below the largest decimal: two of them exceed the decimal range.
const NEAR_MAX: &str = "70000000000000000000000000000";

fn report(method: &str, input: &Value) -> Value {
    let err = run(method, &input.to_string())
        .map(|out| panic!("{method}: a result instead of an error: {out}"))
        .unwrap_err();
    let report = serde_json::to_value(err.to_report()).unwrap();
    assert_eq!(report["code"], err.code());
    report
}

fn result(method: &str, input: &Value) -> Value {
    run(method, &input.to_string()).unwrap_or_else(|e| panic!("{method}: {}: {e}", e.code()))
}

/// Asserts an `FM-E008` with `reason` `range` at `fields[0]`, `fields` in `pointers`,
/// `expected`, the limit in the message and a fix that names every field.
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

/// The `out_of_range` entries of a result: pointer and inputs to change.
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

/// One line of `explain.conventions` that says what was not computed and states the limit.
fn assert_one_convention(out: &Value, starts: &str) {
    let lines: Vec<&str> = out["explain"]["conventions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap())
        .filter(|c| c.starts_with(starts))
        .collect();
    assert_eq!(lines.len(), 1, "{starts}: {lines:?}");
    assert!(lines[0].contains("7.9 × 10^28"), "{}", lines[0]);
}

/// Sixteen flows at t = 0..15: 1 at t = 0, `last` at t = 15, 0 between.
fn sixteen(last: &str) -> Vec<Value> {
    let mut flows = vec![json!("0"); 16];
    flows[0] = json!("1");
    flows[15] = json!(last);
    flows
}

#[test]
fn d27_npv_a_present_value_or_a_sum_beyond_the_range_names_the_flows() {
    let r = report(
        "tvm.npv",
        &json!({"rate": "-0.99", "cash_flows": sixteen("1")}),
    );
    assert_range_report(
        "tvm.npv",
        &r,
        &["/cash_flows/15", "/rate"],
        RESULT_BEYOND_RANGE,
    );
    let r = report(
        "tvm.npv",
        &json!({"rate": "0", "cash_flows": [NEAR_MAX, NEAR_MAX]}),
    );
    assert_range_report(
        "tvm.npv",
        &r,
        &["/cash_flows", "/rate"],
        RESULT_BEYOND_RANGE,
    );
}

fn dated(last: &str) -> Value {
    json!([{"date": "2020-01-01", "amount": "1"}, {"date": "2035-01-02", "amount": last}])
}

#[test]
fn d27_xnpv_an_amount_beyond_the_range_names_the_flow() {
    let r = report(
        "tvm.xnpv",
        &json!({"rate": "-0.99", "cash_flows": dated("1")}),
    );
    assert_range_report(
        "tvm.xnpv",
        &r,
        &["/cash_flows/1/amount", "/rate"],
        RESULT_BEYOND_RANGE,
    );
    let r = report(
        "tvm.xnpv",
        &json!({"rate": "0", "cash_flows": [
            {"date": "2020-01-01", "amount": NEAR_MAX}, {"date": "2021-01-01", "amount": NEAR_MAX}
        ]}),
    );
    assert_range_report(
        "tvm.xnpv",
        &r,
        &["/cash_flows", "/rate"],
        RESULT_BEYOND_RANGE,
    );
}

/// The discount factor of 2035-01-02 at -0.99, about 10^30, while the present value of an
/// amount of 10^-10, about 10^20, fits: the factor is `null` and listed.
#[test]
fn d27_xnpv_a_discount_factor_beyond_the_range_is_not_computed() {
    let out = result(
        "tvm.xnpv",
        &json!({"rate": "-0.99", "cash_flows": dated("0.0000000001")}),
    );
    let flows = out["value"]["flows"].as_array().unwrap();
    assert_eq!(flows[1]["discount_factor"], Value::Null, "{out}");
    assert!(flows[1]["present_value"].is_string(), "{out}");
    assert_eq!(flows[0]["discount_factor"], json!("1"));
    assert_eq!(
        out_of_range(&out),
        vec![(
            "/value/flows/1/discount_factor".to_owned(),
            json!(["/rate"])
        )]
    );
    assert_one_convention(&out, "1 discount factor not computed");
}

/// The flows of one time are netted before the rate is solved: a net amount beyond the range
/// names the flows and the day count that puts them at one time.
#[test]
fn d27_xirr_a_net_amount_beyond_the_range_names_the_flows() {
    let input = json!({"day_count": "thirty_360", "cash_flows": [
        {"date": "2024-01-01", "amount": "-100"},
        {"date": "2024-01-31", "amount": NEAR_MAX},
        {"date": "2024-02-01", "amount": NEAR_MAX}
    ]});
    let r = report("tvm.xirr", &input);
    assert_range_report(
        "tvm.xirr",
        &r,
        &["/cash_flows", "/day_count"],
        "flows of one time whose sum is at most about 7.9 × 10^28 in absolute value",
    );
}

#[test]
fn d27_mirr_a_value_beyond_the_range_names_the_flows_and_the_rate() {
    // The present value at t = 0 of -1 at t = 15, at a finance rate of -0.99: -10^30.
    let mut flows = vec![json!("0"); 16];
    flows[0] = json!("1");
    flows[15] = json!("-1");
    let r = report(
        "tvm.mirr",
        &json!({"cash_flows": flows, "finance_rate": "-0.99", "reinvest_rate": "0"}),
    );
    assert_range_report(
        "tvm.mirr",
        &r,
        &["/cash_flows/15", "/finance_rate"],
        RESULT_BEYOND_RANGE,
    );
    // The value at t = 5 of 1 at t = 0, at a reinvestment rate of 999999: 10^30.
    let r = report(
        "tvm.mirr",
        &json!({"cash_flows": ["1", "0", "0", "0", "0", "-1"],
                "finance_rate": "0", "reinvest_rate": "999999"}),
    );
    assert_range_report(
        "tvm.mirr",
        &r,
        &["/cash_flows/0", "/reinvest_rate"],
        RESULT_BEYOND_RANGE,
    );
    // The sum of the values at t = n.
    let r = report(
        "tvm.mirr",
        &json!({"cash_flows": ["-1", NEAR_MAX, NEAR_MAX],
                "finance_rate": "0", "reinvest_rate": "0"}),
    );
    assert_range_report(
        "tvm.mirr",
        &r,
        &["/cash_flows", "/reinvest_rate"],
        RESULT_BEYOND_RANGE,
    );
    // The rate itself: (7 × 10^28 / 10^-28)^(1/1) − 1. Version 4 names the rate (SPEC-0015
    // R21).
    let r = report(
        "tvm.mirr",
        &json!({"cash_flows": ["-0.0000000000000000000000000001", NEAR_MAX],
                "finance_rate": "0", "reinvest_rate": "0"}),
    );
    assert_range_report(
        "tvm.mirr",
        &r,
        &["/cash_flows", "/finance_rate", "/reinvest_rate"],
        "the modified internal rate of return of at most about 7.9 × 10^28 in absolute value",
    );
}

#[test]
fn d27_perpetuity_a_value_beyond_the_range_names_the_payment() {
    let r = report(
        "tvm.perpetuity",
        &json!({"payment": NEAR_MAX, "rate": "0.1", "timing": "ordinary"}),
    );
    assert_range_report(
        "tvm.perpetuity",
        &r,
        &["/payment", "/rate"],
        RESULT_BEYOND_RANGE,
    );
    // The ordinary value fits, the value due does not: 7 × 10^27 / 0.1 × 1.5.
    let r = report(
        "tvm.perpetuity",
        &json!({"payment": "7000000000000000000000000000", "rate": "0.5",
                "growth": "0.4", "timing": "due"}),
    );
    assert_range_report(
        "tvm.perpetuity",
        &r,
        &["/payment", "/rate", "/growth"],
        RESULT_BEYOND_RANGE,
    );
}

fn debt_service(schedule: Value) -> Value {
    json!({
        "balances": "closing",
        "ebitda_definition": "reported EBITDA, no adjustments",
        "interest_definition": "gross interest expense",
        "income_statement": {"ebitda": "800", "ebit": "500", "interest": "100"},
        "closing": {"net_financial_position": {"gross_debt": "2200", "cash": "300", "other_items": []}},
        "debt_schedule": schedule
    })
}

/// A ratio beyond the range is `null` and listed with its two inputs; the other ratios are
/// returned.
#[test]
fn d27_debt_service_a_ratio_beyond_the_range_is_not_computed() {
    let mut input = debt_service(json!({
        "discount_rate": "0", "debt_outstanding": "0.0000000000000000000000000001",
        "reserve_balance": "0",
        "periods": [{"cfads": NEAR_MAX, "debt_service": "0.0000000000000000000000000001"}]
    }));
    input["income_statement"] = json!({
        "ebitda": "0.0000000000000000000000000001", "ebit": NEAR_MAX,
        "interest": "0.0000000000000000000000000001"
    });
    let out = result("ratios.debt_service", &input);
    for ratio in ["interest_cover_ebit", "llcr"] {
        assert_eq!(out["value"][ratio]["value"], Value::Null, "{ratio}: {out}");
    }
    assert_eq!(out["value"]["dscr"][0]["value"], Value::Null, "{out}");
    // EBITDA / interest = 1 and NFP / EBITDA = 1900 × 10^28 beyond the range.
    assert_eq!(out["value"]["interest_cover_ebitda"]["value"], json!("1"));
    assert_eq!(out["value"]["nfp_to_ebitda"]["value"], Value::Null);
    // The net financial position names its amounts (SPEC-0007 R18, review S5).
    let nfp = "/closing/net_financial_position";
    let (gross, cash) = (format!("{nfp}/gross_debt"), format!("{nfp}/cash"));
    // In the order of the result (pointers compared token by token).
    assert_eq!(
        out_of_range(&out),
        vec![
            (
                "/value/dscr/0".to_owned(),
                json!([
                    "/debt_schedule/periods/0/cfads",
                    "/debt_schedule/periods/0/debt_service"
                ])
            ),
            (
                "/value/interest_cover_ebit".to_owned(),
                json!(["/income_statement/ebit", "/income_statement/interest"])
            ),
            (
                "/value/llcr".to_owned(),
                json!([
                    "/debt_schedule/periods",
                    "/debt_schedule/discount_rate",
                    "/debt_schedule/reserve_balance",
                    "/debt_schedule/debt_outstanding"
                ])
            ),
            (
                "/value/nfp_to_ebitda".to_owned(),
                json!([gross, cash, "/income_statement/ebitda"])
            ),
        ]
    );
    assert_one_convention(&out, "4 ratios not computed");
}

#[test]
fn d27_debt_service_an_amount_beyond_the_range_names_its_inputs() {
    let mut periods = vec![json!({"cfads": "0", "debt_service": "1"}); 15];
    periods[14] = json!({"cfads": "1", "debt_service": "1"});
    let input = debt_service(json!({
        "discount_rate": "-0.99", "debt_outstanding": "1", "periods": periods
    }));
    let r = report("ratios.debt_service", &input);
    assert_range_report(
        "ratios.debt_service",
        &r,
        &[
            "/debt_schedule/periods/14/cfads",
            "/debt_schedule/discount_rate",
        ],
        RESULT_BEYOND_RANGE,
    );
    let two =
        json!([{"cfads": NEAR_MAX, "debt_service": "1"}, {"cfads": NEAR_MAX, "debt_service": "1"}]);
    let input =
        debt_service(json!({"discount_rate": "0", "debt_outstanding": "1", "periods": two}));
    let r = report("ratios.debt_service", &input);
    assert_range_report(
        "ratios.debt_service",
        &r,
        &["/debt_schedule/periods", "/debt_schedule/discount_rate"],
        AMOUNT_BEYOND_RANGE,
    );
    assert!(r["message"]
        .as_str()
        .unwrap()
        .contains("the present value of CFADS"));
    // The present value with the reserve is not an output: it enters the LLCR exactly, and
    // the LLCR beyond the range is listed (SPEC-0007 R17, R18).
    let one = json!([{"cfads": NEAR_MAX, "debt_service": "1"}]);
    let input = debt_service(json!({
        "discount_rate": "0", "debt_outstanding": "1", "reserve_balance": NEAR_MAX,
        "periods": one
    }));
    let out = result("ratios.debt_service", &input);
    assert_eq!(out["value"]["pv_cfads"], json!(NEAR_MAX), "{out}");
    assert_eq!(
        out_of_range(&out),
        vec![(
            "/value/llcr".to_owned(),
            json!([
                "/debt_schedule/periods",
                "/debt_schedule/discount_rate",
                "/debt_schedule/reserve_balance",
                "/debt_schedule/debt_outstanding"
            ])
        )]
    );
    // The net financial position, at the closing date and on average.
    let mut input = debt_service(json!({"discount_rate": "0", "debt_outstanding": "1",
                                        "periods": [{"cfads": "1", "debt_service": "1"}]}));
    input["closing"]["net_financial_position"]["cash"] = json!(format!("-{NEAR_MAX}"));
    input["closing"]["net_financial_position"]["gross_debt"] = json!(NEAR_MAX);
    let r = report("ratios.debt_service", &input);
    assert_range_report(
        "ratios.debt_service",
        &r,
        &[
            "/closing/net_financial_position/gross_debt",
            "/closing/net_financial_position/cash",
        ],
        AMOUNT_BEYOND_RANGE,
    );
    assert!(r["message"]
        .as_str()
        .unwrap()
        .contains("the net financial position"));
    // The average of two positions near the largest decimal is exact (SPEC-0007 R17): their
    // sum exceeds the range, their average does not, so the result is computed.
    input["closing"]["net_financial_position"]["cash"] = json!("0");
    input["balances"] = json!("average");
    input["opening"] =
        json!({"net_financial_position": {"gross_debt": NEAR_MAX, "cash": "0", "other_items": []}});
    let out = result("ratios.debt_service", &input);
    assert_eq!(
        out["value"]["net_financial_position"],
        json!(NEAR_MAX),
        "{out}"
    );
    // An average beyond the range names the amounts of both balance sheets.
    input["opening"]["net_financial_position"]["cash"] = json!(format!("-{NEAR_MAX}"));
    let r = report("ratios.debt_service", &input);
    assert_range_report(
        "ratios.debt_service",
        &r,
        &[
            "/closing/net_financial_position/gross_debt",
            "/closing/net_financial_position/cash",
            "/opening/net_financial_position/gross_debt",
            "/opening/net_financial_position/cash",
        ],
        AMOUNT_BEYOND_RANGE,
    );
}

fn series(base: &str, growth: &str, basis: Option<&str>, periods: u32, frequency: &str) -> Value {
    let mut input = json!({
        "base_value": base, "base_period": "period_0",
        "growth": {"constant": {"growth": growth}},
        "timeline": {"periods": {"number_of_periods": periods, "frequency": frequency}}
    });
    if let Some(b) = basis {
        input["growth_basis"] = json!(b);
    }
    input
}

#[test]
fn d27_series_a_value_beyond_the_range_names_the_base_value() {
    let r = report(
        "series.project",
        &series(NEAR_MAX, "0.5", None, 2, "annual"),
    );
    assert_range_report(
        "series.project",
        &r,
        &["/base_value", "/growth/constant/growth", "/timeline"],
        RESULT_BEYOND_RANGE,
    );
    // A growth per period of a period of 10 years: (1 + 999999)^10 − 1 = 10^60 − 1.
    let mut input = series("1", "999999", Some("annual_compound"), 1, "annual");
    input["timeline"] = json!({"periods": {"number_of_periods": 1, "period_months": 120}});
    let r = report("series.project", &input);
    assert_range_report(
        "series.project",
        &r,
        &["/growth/constant/growth", "/growth_basis", "/timeline"],
        RESULT_BEYOND_RANGE,
    );
}

/// Numerical audit S3 of pull request #570: with `annual_compound` and periods that divide a
/// year, the growth is converted as by `rates.convert`, which reported a growth whose base
/// 1 + g exceeds the range at its own field, `/rate`, with no other pointer. The largest
/// decimal, 2^96 − 1 = 79228162514264337593543950335, has 1 + g = 2^96, beyond the range: the
/// report names the stated growth, the basis and the timeline.
#[test]
fn s3_series_a_growth_whose_base_is_beyond_the_range_names_the_stated_growth() {
    let r = report(
        "series.project",
        &series("100", MAX, Some("annual_compound"), 4, "quarterly"),
    );
    assert_range_report(
        "series.project",
        &r,
        &["/growth/constant/growth", "/growth_basis", "/timeline"],
        RESULT_BEYOND_RANGE,
    );
}

/// The effective annual growth of a bimonthly rate of 166666 is about 2 × 10^31: `null`, listed
/// for each row, while the values fit.
#[test]
fn d27_series_an_effective_annual_growth_beyond_the_range_is_not_computed() {
    let out = result(
        "series.project",
        &series("1", "999996", Some("annual_simple"), 2, "bimonthly"),
    );
    let rows = out["value"]["periods"].as_array().unwrap();
    for row in rows {
        // Present and null, not left out.
        assert_eq!(
            row.get("effective_annual_growth"),
            Some(&Value::Null),
            "{out}"
        );
        assert!(row["value"].is_string(), "{out}");
    }
    assert_eq!(
        out_of_range(&out),
        vec![
            (
                "/value/periods/0/effective_annual_growth".to_owned(),
                json!(["/growth/constant/growth", "/growth_basis"])
            ),
            (
                "/value/periods/1/effective_annual_growth".to_owned(),
                json!(["/growth/constant/growth", "/growth_basis"])
            ),
        ]
    );
    assert_one_convention(&out, "2 effective annual growth rates not computed");
}

/// A number of periods beyond the range is more than the 10000 instalments allowed: the report
/// of that limit, at the instalment; an amount of the loan beyond the range names the
/// principal. At a rate of zero n* = P / A = 10^31 (1000 / 10^-28) and at a rate of −10^-28 it
/// is −ln(1 + 10^-28 × b_1 / (10^-28 × (1 − 10^-28))) / ln(1 − 10^-28), about ln(10001) × 10^28
/// = 9.2 × 10^28 with b_1 = 10000 × (1 − 10^-28) (Python `decimal` at 90 digits): both beyond
/// the largest decimal, about 7.9 × 10^28. Since n* is taken from the exact share (fourth round
/// of pull request #570), the share no longer exceeds the range by itself: 1000 at −5% repaid
/// by 10^-28 has n* = 1333.2, within the range.
#[test]
fn d27_number_of_instalments_beyond_the_range() {
    for (principal, rate) in [("1000", "0"), ("10000", "-0.0000000000000000000000000001")] {
        let input = json!({"principal": principal, "periodic_rate": rate,
                           "instalment": "0.0000000000000000000000000001", "timing": "ordinary", "regime": "analytical"});
        let r = report("loans.number_of_instalments", &input);
        assert_eq!(r["code"], "FM-E001", "{r:#}");
        assert_eq!(r["pointer"], "/instalment", "{r:#}");
        assert_eq!(r["fix"], "raise `instalment`", "{r:#}");
        assert!(
            r["message"]
                .as_str()
                .unwrap()
                .contains("beyond the decimal range"),
            "{r:#}"
        );
    }
    let input = json!({"principal": "1000", "periodic_rate": "-0.9999999999999999999999999999",
                       "instalment": "1", "timing": "due", "regime": "analytical"});
    let r = report("loans.number_of_instalments", &input);
    assert_range_report(
        "loans.number_of_instalments",
        &r,
        &["/principal", "/periodic_rate", "/timing"],
        RESULT_BEYOND_RANGE,
    );
}

/// The largest decimal, 2^96 − 1: a rate this large has a base 1 + rate beyond the range.
const MAX: &str = "79228162514264337593543950335";

/// Asserts the `FM-E008` of a rate whose base `1 + rate` exceeds the decimal range, at `field`.
fn assert_base_beyond_range(method: &str, input: &Value, field: &str) {
    let r = report(method, input);
    assert_eq!(r["code"], "FM-E008", "{method}: {r:#}");
    assert_eq!(r["reason"], "range", "{method}: {r:#}");
    assert_eq!(r["pointer"], field, "{method}: {r:#}");
    assert_eq!(
        r["expected"],
        json!(["a rate whose base 1 + rate is at most about 7.9 × 10^28"]),
        "{method}: {r:#}"
    );
    let message = r["message"].as_str().unwrap();
    assert!(message.contains("7.9 × 10^28"), "{method}: {message}");
    assert!(
        message.contains(&format!("`{field}`")),
        "{method}: {message}"
    );
    let fix = r["fix"].as_str().unwrap();
    assert!(fix.contains(&format!("`{field}`")), "{method}: {fix}");
}

/// From the second scan (rates up to the largest decimal): a rate whose base `1 + rate`
/// exceeds the decimal range is `FM-E008` at the rate field, in every method that checks a
/// rate per period.
#[test]
fn d27_a_rate_whose_base_exceeds_the_range_names_the_rate() {
    assert_base_beyond_range(
        "tvm.npv",
        &json!({"rate": MAX, "cash_flows": ["-1", "2"]}),
        "/rate",
    );
    assert_base_beyond_range(
        "tvm.present_value",
        &json!({"period_rates": [MAX, "0.1"], "cash_flows": ["1", "1"], "timing": "end_of_period"}),
        "/period_rates/0",
    );
    assert_base_beyond_range(
        "tvm.xnpv",
        &json!({"rate": MAX, "cash_flows": dated("1")}),
        "/rate",
    );
    assert_base_beyond_range(
        "tvm.mirr",
        &json!({"cash_flows": ["-1", "2"], "finance_rate": MAX, "reinvest_rate": "0"}),
        "/finance_rate",
    );
    assert_base_beyond_range(
        "tvm.future_value",
        &json!({"payment": "1", "rate": MAX, "periods": 2, "timing": "due"}),
        "/rate",
    );
    assert_base_beyond_range(
        "tvm.perpetuity",
        &json!({"payment": "1", "rate": MAX, "timing": "due"}),
        "/rate",
    );
    assert_base_beyond_range(
        "ratios.debt_service",
        &debt_service(json!({"discount_rate": MAX, "debt_outstanding": "1",
                             "periods": [{"cfads": "1", "debt_service": "1"}]})),
        "/debt_schedule/discount_rate",
    );
    assert_base_beyond_range(
        "loans.number_of_instalments",
        &json!({"principal": "1000", "periodic_rate": MAX, "instalment": "1", "timing": "ordinary", "regime": "analytical"}),
        "/periodic_rate",
    );
}

/// From the second scan: the exact Fisher relation with a rate whose base exceeds the range
/// names the rate, then the inflation, in `rates.real_nominal` and in the DCF.
#[test]
fn d27_a_fisher_conversion_beyond_the_range_names_the_rate_and_the_inflation() {
    let r = report(
        "rates.real_nominal",
        &json!({"rate": MAX, "inflation": "0.03", "direction": "to_nominal"}),
    );
    assert_range_report(
        "rates.real_nominal",
        &r,
        &["/rate", "/inflation"],
        RESULT_BEYOND_RANGE,
    );
    let r = report(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["1"]}], "cash_flow_terms": "real", "wacc": MAX,
                "inflation": "0.02", "terminal": {"none": {}}}),
    );
    assert_range_report(
        "dcf.fcff",
        &r,
        &["/wacc", "/inflation"],
        RESULT_BEYOND_RANGE,
    );
}

/// From the second scan: a linear rule from the largest decimal. Since version 4 (issue #561)
/// each stated growth, from + (to − from) × j / steps, is computed exactly and rounded once: it
/// lies between `from` and `to`, so it is never beyond the range (version 3 rounded
/// (to − from) × j first, which left the range). The value of the first period,
/// 100 × (1 + 0.8 × MAX − 0.1), is beyond it and names the base value, the rule and the
/// timeline.
#[test]
fn d27_series_a_linear_step_beyond_the_range_names_the_rule() {
    let input = json!({
        "base_value": "100", "base_period": "period_0",
        "growth": {"linear": {"from_growth": MAX, "to_growth": "-0.5"}},
        "timeline": {"periods": {"number_of_periods": 5}}
    });
    let r = report("series.project", &input);
    assert_range_report(
        "series.project",
        &r,
        &["/base_value", "/growth/linear", "/timeline"],
        RESULT_BEYOND_RANGE,
    );
}

/// `tv.compare` with one technique that holds and `technique` second, at `/techniques/1`.
fn compare(basis: &str, technique: Value) -> Value {
    json!({"rate": "0.09", "basis": basis, "techniques": [
        {"tv.gordon": {"growth": "0.02", "next_flow": "100"}},
        technique
    ]})
}

/// Code review T19 (S1): a technique of `tv.compare` whose terminal value exceeds the range
/// gets the report of R13, as inside `dcf.fcff` (decision D27 (1)): the shared rate first
/// when the technique uses it, then the fields the technique names, moved under its entry,
/// or else the technique.
#[test]
fn d27_compare_a_technique_beyond_the_range_names_its_fields() {
    let at = |id: &str, field: &str| format!("/techniques/1/{id}{field}");
    let cases = [
        (
            "equity",
            json!({"tv.gordon": {"growth": "0.02", "next_flow": NEAR_MAX}}),
            vec!["/rate".to_owned(), at("tv.gordon", "")],
        ),
        (
            "equity",
            json!({"tv.value_driver": {"nopat_next": NEAR_MAX, "growth": "0.02", "ronic": "0.1"}}),
            vec!["/rate".to_owned(), at("tv.value_driver", "")],
        ),
        (
            "equity",
            json!({"tv.h_model": {"last_flow": NEAR_MAX, "short_term_growth": "0.05",
                                  "long_term_growth": "0.02", "half_life": "2"}}),
            vec!["/rate".to_owned(), at("tv.h_model", "")],
        ),
        (
            "enterprise",
            json!({"tv.exit_multiple": {"metric": "ebitda", "metric_value": MAX,
                                        "multiple": "10"}}),
            vec![at("tv.exit_multiple", "")],
        ),
        (
            "equity",
            json!({"tv.limited_horizon": {"flow": NEAR_MAX, "periods": 5}}),
            vec![
                "/rate".to_owned(),
                at("tv.limited_horizon", "/periods"),
                at("tv.limited_horizon", "/flow"),
            ],
        ),
        (
            "equity",
            json!({"tv.normalised_income": {"income": NEAR_MAX, "capitalisation_rate": "0.05",
                                            "basis": "equity"}}),
            vec![at("tv.normalised_income", "")],
        ),
        (
            "equity",
            json!({"tv.liquidation": {"assets": [{"label": "Land", "value": NEAR_MAX},
                                                 {"label": "Plant", "value": NEAR_MAX}],
                                      "liabilities": [], "liquidation_costs": [],
                                      "tax_on_gains": "0", "basis": "equity"}}),
            vec![at("tv.liquidation", "")],
        ),
    ];
    for (basis, technique, fields) in cases {
        let r = report("tv.compare", &compare(basis, technique));
        let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
        assert_range_report("tv.compare", &r, &fields, RESULT_BEYOND_RANGE);
    }
}
