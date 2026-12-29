//! The input rules shared by the methods are defined once (issue #402): the same condition
//! gives the same code, the same text and the same accepted values in every method, and the
//! field keeps its pointer. Expected texts are written from the maintainer decision of
//! 2026-12-21 (one text per condition), not read from the engine.

use fairmark_core::error::ErrorEntry;
use fairmark_core::frequency::MAX_PERIODS;
use fairmark_core::{input_schema, run, METHODS};
use serde_json::{json, Value};

/// The entry of the error report of `method` on `input` located at `pointer`.
fn entry(method: &str, input: &Value, pointer: &str) -> ErrorEntry {
    let err = run(method, &input.to_string()).expect_err("the input must be refused");
    let report = err.to_report();
    report
        .errors
        .iter()
        .find(|e| e.pointer.as_deref() == Some(pointer))
        .cloned()
        .unwrap_or_else(|| panic!("no entry at {pointer} for {method}: {report:?}"))
}

/// The accepted values and the fix of one condition.
type Guidance = (&'static [&'static str], &'static str);

/// Asserts the code, the whole message, the accepted values and the fix of the entry at
/// `pointer`.
fn assert_entry(
    method: &str,
    input: &Value,
    pointer: &str,
    code: &str,
    message: &str,
    (expected, fix): Guidance,
) {
    let e = entry(method, input, pointer);
    assert_eq!(e.code, code, "{method} {pointer}: {e:?}");
    assert_eq!(e.message, message, "{method} {pointer}");
    assert_eq!(e.expected, expected, "{method} {pointer}");
    assert_eq!(e.fix.as_deref(), Some(fix), "{method} {pointer}");
}

/// The rule of a number of periods, after the prefix of its code.
fn periods_rule(field: &str, n: u32) -> String {
    format!(
        "`{field}` is {n}: a number of periods must be from 1 to 10000, the largest number of \
         periods the engine accepts"
    )
}

fn periods(field: &str, n: u32) -> String {
    format!("invalid input: {}", periods_rule(field, n))
}

/// The same rule under the code of a terminal value outside its domain (`FM-E018`).
fn horizon(field: &str, n: u32) -> String {
    format!(
        "terminal value input outside its domain: {}",
        periods_rule(field, n)
    )
}

fn growth(field: &str, g: &str) -> String {
    format!(
        "invalid input: `{field}` is {g}: a growth must be greater than -1 (-100%); growth \
         rates are decimal fractions, 5% is 0.05"
    )
}

fn fraction(field: &str, x: &str) -> String {
    format!("invalid input: `{field}` is {x}: it must be a decimal fraction at least 0 and below 1")
}

fn empty(field: &str, item: &str) -> String {
    format!("invalid input: `{field}` is empty: give at least one {item}")
}

const PERIODS: Guidance = (
    &["a whole number from 1 to 10000"],
    "give a whole number from 1 to 10000",
);
const GROWTH: Guidance = (
    &["a growth greater than -1 (-100%)"],
    "give a growth greater than -1 (-100%) as a decimal fraction (5% is 0.05)",
);
const FRACTION: Guidance = (
    &["a decimal fraction at least 0 and below 1"],
    "give a decimal fraction at least 0 and below 1 (24% is 0.24)",
);

/// The guidance of an empty list of `item`s.
fn none(fix: &'static str) -> Guidance {
    (&[], fix)
}

#[test]
fn a_number_of_periods_out_of_range_has_one_text() {
    let annuity = json!({"payment": "100", "rate": "0.05", "periods": 0, "timing": "ordinary"});
    assert_entry(
        "tvm.annuity",
        &annuity,
        "/periods",
        "FM-E001",
        &periods("/periods", 0),
        PERIODS,
    );
    let future = json!({"payment": "100", "rate": "0.05", "periods": 10001, "timing": "due"});
    assert_entry(
        "tvm.future_value",
        &future,
        "/periods",
        "FM-E001",
        &periods("/periods", 10001),
        PERIODS,
    );
    let schedule =
        json!({"start_date": "2024-01-31", "frequency": "annual", "number_of_periods": 0});
    assert_entry(
        "dates.schedule",
        &schedule,
        "/number_of_periods",
        "FM-E001",
        &periods("/number_of_periods", 0),
        PERIODS,
    );
    let series = json!({
        "base_value": "1000", "base_period": "period_0",
        "growth": {"constant": {"growth": "0.1"}},
        "timeline": {"periods": {"number_of_periods": 0, "frequency": "annual"}}
    });
    let at = "/timeline/periods/number_of_periods";
    assert_entry(
        "series.project",
        &series,
        at,
        "FM-E001",
        &periods(at, 0),
        PERIODS,
    );
}

#[test]
fn a_finite_horizon_keeps_its_code_with_the_same_text() {
    // FM-E018 for a technique of terminal value (SPEC-0006 R10): the code is unchanged, the
    // rule reads as everywhere else, with the same accepted values and fix.
    let input = json!({"flow": "100", "rate": "0.08", "periods": 0});
    let e = entry("tv.limited_horizon", &input, "/periods");
    assert_eq!(e.code, "FM-E018");
    assert_eq!(e.message, horizon("/periods", 0));
    assert_eq!(e.expected, PERIODS.0);
    assert_eq!(e.fix.as_deref(), Some(PERIODS.1));
}

#[test]
fn a_growth_of_minus_one_or_lower_has_one_text() {
    let annuity = json!({"payment": "100", "rate": "0.05", "periods": 3, "growth": "-1",
                         "timing": "ordinary"});
    assert_entry(
        "tvm.annuity",
        &annuity,
        "/growth",
        "FM-E001",
        &growth("/growth", "-1"),
        GROWTH,
    );
    let perpetuity = json!({"payment": "100", "rate": "0.05", "growth": "-2", "timing": "due"});
    assert_entry(
        "tvm.perpetuity",
        &perpetuity,
        "/growth",
        "FM-E001",
        &growth("/growth", "-2"),
        GROWTH,
    );
    let gordon = json!({"rate": "0.09", "growth": "-1", "next_flow": "100"});
    assert_entry(
        "tv.gordon",
        &gordon,
        "/growth",
        "FM-E001",
        &growth("/growth", "-1"),
        GROWTH,
    );
    let horizon = json!({"flow": "100", "rate": "0.08", "periods": 5, "growth": "-1.5"});
    assert_entry(
        "tv.limited_horizon",
        &horizon,
        "/growth",
        "FM-E001",
        &growth("/growth", "-1.5"),
        GROWTH,
    );
    let series = json!({
        "base_value": "1000", "base_period": "period_0",
        "growth": {"linear": {"from_growth": "-1", "to_growth": "0.1"}},
        "timeline": {"periods": {"number_of_periods": 3, "frequency": "annual"}}
    });
    let at = "/growth/linear/from_growth";
    assert_entry(
        "series.project",
        &series,
        at,
        "FM-E001",
        &growth(at, "-1"),
        GROWTH,
    );
    let dcf = json!({
        "stages": [{"periods": 2, "projection": "constant_growth", "growth": "-1"}],
        "base_flow": "100",
        "cash_flow_terms": "nominal", "discount_rate_terms": "nominal",
        "wacc": "0.09", "timing": "end_of_period",
        "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}},
        "net_financial_position": {"gross_debt": 0, "cash": 0}
    });
    assert_entry(
        "dcf.fcff",
        &dcf,
        "/stages/0/growth",
        "FM-E001",
        &growth("/stages/0/growth", "-1"),
        GROWTH,
    );
}

#[test]
fn a_fraction_outside_zero_to_one_has_one_text() {
    let wacc = json!({"cost_of_equity": "0.10", "pre_tax_cost_of_debt": "0.06",
                      "tax_rate": "1", "debt_weight": "1.2", "weight_basis": "market_value",
                      "capital_structure_reference": "current", "debt_definition": "gross"});
    assert_entry(
        "coc.wacc",
        &wacc,
        "/tax_rate",
        "FM-E001",
        &fraction("/tax_rate", "1"),
        FRACTION,
    );
    assert_entry(
        "coc.wacc",
        &wacc,
        "/debt_weight",
        "FM-E001",
        &fraction("/debt_weight", "1.2"),
        FRACTION,
    );
    let peers = json!({
        "formula": "hamada", "statistic": "median",
        "procedure": "unlever_each_then_aggregate", "debt_to_equity_basis": "market_value",
        "capital_structure_reference": "current", "debt_definition": "gross",
        "target_debt_to_equity": "0.5", "target_tax_rate": "0.24",
        "peers": [{"name": "A", "levered_beta": "1.1", "debt_to_equity": "0.4",
                   "tax_rate": "-0.1"}]
    });
    assert_entry(
        "coc.beta_peers",
        &peers,
        "/peers/0/tax_rate",
        "FM-E001",
        &fraction("/peers/0/tax_rate", "-0.1"),
        FRACTION,
    );
    let flows = json!({
        "interest_tax_rate": "1",
        "periods": [{"ebit": "845.7", "operating_taxes": "236.0",
                     "depreciation_and_amortisation": "120.4",
                     "capital_expenditure": "180", "change_in_net_working_capital": "22.15",
                     "interest_expense": "41.2", "net_borrowing": "25"}]
    });
    assert_entry(
        "dcf.free_cash_flows",
        &flows,
        "/interest_tax_rate",
        "FM-E001",
        &fraction("/interest_tax_rate", "1"),
        FRACTION,
    );
}

/// The base input of the analysis requests below.
fn base() -> Value {
    json!({
        "stages": [{"periods": 2, "projection": "given", "flows": [100, 110]}],
        "cash_flow_terms": "nominal", "discount_rate_terms": "nominal",
        "wacc": "0.09", "timing": "end_of_period",
        "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}},
        "net_financial_position": {"gross_debt": 0, "cash": 0}
    })
}

#[test]
fn an_empty_list_of_an_analysis_has_one_text() {
    let scenarios = json!({"method": "dcf.fcff", "base_input": base(),
                           "output_pointers": [], "scenarios": []});
    assert_entry(
        "analysis.scenarios",
        &scenarios,
        "/output_pointers",
        "FM-E001",
        &empty("/output_pointers", "output pointer"),
        none("give at least one output pointer"),
    );
    assert_entry(
        "analysis.scenarios",
        &scenarios,
        "/scenarios",
        "FM-E001",
        &empty("/scenarios", "scenario"),
        none("give at least one scenario"),
    );
    let sensitivity = json!({"method": "dcf.fcff", "base_input": base(),
                             "output_pointer": "/enterprise_value",
                             "rows": {"variable_pointer": "/wacc", "values": []}});
    assert_entry(
        "analysis.sensitivity",
        &sensitivity,
        "/rows/values",
        "FM-E001",
        &empty("/rows/values", "value"),
        none("give at least one value"),
    );
    let tornado = json!({"method": "dcf.fcff", "base_input": base(),
                         "output_pointer": "/enterprise_value", "variables": []});
    assert_entry(
        "analysis.tornado",
        &tornado,
        "/variables",
        "FM-E001",
        &empty("/variables", "variable"),
        none("give at least one variable"),
    );
}

#[test]
fn a_rate_of_minus_one_or_lower_has_one_text() {
    // Already one variant (FM-E003); kept here so that the shared check cannot drift.
    let text = |field: &str| {
        format!(
            "`{field}` is -1: a rate must be greater than -1 (-100%); rates are decimal \
             fractions, 10% is 0.1"
        )
    };
    let annuity = json!({"payment": "100", "rate": "-1", "periods": 3, "timing": "ordinary"});
    let horizon = json!({"flow": "100", "rate": "-1", "periods": 5});
    let real = json!({"rate": "-1", "inflation": "0.02", "direction": "to_real"});
    for (method, input) in [
        ("tvm.annuity", annuity),
        ("tv.limited_horizon", horizon),
        ("rates.real_nominal", real),
    ] {
        let e = entry(method, &input, "/rate");
        assert_eq!(e.code, "FM-E003", "{method}");
        assert_eq!(e.message, text("/rate"), "{method}");
    }
}

/// The maximum of every whole-number field of every input schema.
fn maxima(schema: &Value, name: &str, out: &mut Vec<(String, u64)>) {
    match schema {
        Value::Object(map) => {
            if let Some(max) = map.get("maximum").and_then(Value::as_u64) {
                out.push((name.to_owned(), max));
            }
            for (key, value) in map {
                let child = if key == "properties" { name } else { key };
                if let Value::Object(props) = value {
                    if key == "properties" {
                        for (field, s) in props {
                            maxima(s, field, out);
                        }
                        continue;
                    }
                }
                maxima(value, child, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|s| maxima(s, name, out)),
        _ => {}
    }
}

#[test]
fn every_periods_maximum_in_the_schemas_is_max_periods() {
    // The fields whose maximum is not a number of periods, by name, with their bound.
    const OTHER: &[(&str, u64)] = &[("decimal_places", 6)];
    let mut periods_fields = 0;
    for m in METHODS {
        let schema = input_schema(m.id).expect("schema");
        let mut found = Vec::new();
        maxima(&schema, "", &mut found);
        for (field, max) in found {
            if let Some((_, bound)) = OTHER.iter().find(|(f, _)| *f == field) {
                assert_eq!(max, *bound, "{} {field}", m.id);
                continue;
            }
            periods_fields += 1;
            assert_eq!(
                max,
                u64::from(MAX_PERIODS),
                "{} {field}: a maximum that is not MAX_PERIODS",
                m.id
            );
        }
    }
    assert!(
        periods_fields > 0,
        "no periods maximum found in the schemas"
    );
}

#[test]
fn an_empty_list_has_the_same_fix_in_every_method() {
    let covenants = json!({"covenants": []});
    let e = entry("ratios.covenants", &covenants, "/covenants");
    assert_eq!(e.code, "FM-E001");
    assert_eq!(e.message, empty("/covenants", "covenant"));
    assert_eq!(e.fix.as_deref(), Some("give at least one covenant"));
    let tornado = json!({"method": "dcf.fcff", "base_input": base(),
                         "output_pointer": "/enterprise_value", "variables": []});
    let e = entry("analysis.tornado", &tornado, "/variables");
    assert_eq!(e.fix.as_deref(), Some("give at least one variable"));
}

/// A DCF whose terminal value is `terminal`.
fn dcf_with(terminal: Value) -> Value {
    let mut input = base();
    input["terminal"] = terminal;
    input
}

#[test]
fn a_technique_inside_the_dcf_names_its_field_once() {
    // The technique names its own field; the DCF puts the pointer in its place, the code and
    // the pointer of the technique's check unchanged (SPEC-0001 R27).
    let gordon = dcf_with(json!({"tv.gordon": {"growth": "-1", "first_flow": "last_flow_grown"}}));
    let at = "/terminal/tv.gordon/growth";
    assert_entry(
        "dcf.fcff",
        &gordon,
        at,
        "FM-E001",
        &growth(at, "-1"),
        GROWTH,
    );
    let finite = dcf_with(json!({"tv.limited_horizon": {
        "flow": "100", "periods": 0, "growth": "0", "residual_value": "0"}}));
    let at = "/terminal/tv.limited_horizon/periods";
    let e = entry("dcf.fcff", &finite, at);
    assert_eq!(e.code, "FM-E018");
    assert_eq!(e.message, horizon(at, 0));
    assert_eq!(e.fix.as_deref(), Some(PERIODS.1));
    // The fix of the technique's check is kept inside the DCF.
    let liquidation = dcf_with(json!({"tv.liquidation": {
        "assets": [], "liabilities": [], "liquidation_costs": [], "basis": "enterprise",
        "tax_on_gains": "0"}}));
    let e = entry("dcf.fcff", &liquidation, "/terminal/tv.liquidation/assets");
    assert_eq!(e.code, "FM-E001");
    assert_eq!(
        e.message,
        "invalid input: `/terminal/tv.liquidation/assets` is empty: give at least one asset"
    );
    assert_eq!(e.fix.as_deref(), Some("give at least one asset"));
}

#[test]
fn a_technique_inside_a_comparison_is_named_by_its_pointer() {
    let input = json!({"rate": "0.09", "basis": "enterprise",
                       "techniques": [{"tv.gordon": {"growth": "-1", "next_flow": "100"}}]});
    let at = "/techniques/0/tv.gordon/growth";
    assert_entry(
        "tv.compare",
        &input,
        at,
        "FM-E001",
        &growth(at, "-1"),
        GROWTH,
    );
}
