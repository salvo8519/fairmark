//! Refusals of the DCF input that a mutation run of #515 found untested. Expected values are
//! written from SPEC-0001, not read from the engine.

use fairmark_core::run;
use serde_json::{json, Value};

/// A valid `dcf.fcff` input whose terminal value is `terminal`.
fn dcf(terminal: Value) -> Value {
    json!({
        "stages": [{"periods": 2, "projection": "given", "flows": [100, 110]}],
        "cash_flow_terms": "nominal", "discount_rate_terms": "nominal",
        "wacc": "0.09", "timing": "end_of_period",
        "terminal": terminal,
        "net_financial_position": {"gross_debt": 0, "cash": 0}
    })
}

/// The report of the refusal of `input`.
fn report(input: &Value) -> fairmark_core::error::ErrorReport {
    run("dcf.fcff", &input.to_string())
        .expect_err("the input must be refused")
        .to_report()
}

#[test]
fn an_h_model_on_the_last_flow_refuses_a_normalised_base_flow() {
    // SPEC-0001 R20 (Decision 15): `normalised_base_flow` replaces CF_N only with
    // `first_flow` = `normalised_base_flow`; given with `last_flow_grown` it would be ignored,
    // so it is refused (constitution III), at the field to remove.
    let input = dcf(json!({"tv.h_model": {
        "short_term_growth": "0.06", "long_term_growth": "0.02", "half_life": "2",
        "first_flow": "last_flow_grown", "normalised_base_flow": "120"}}));
    let r = report(&input);
    assert_eq!(r.errors.len(), 1, "{r:?}");
    let e = &r.errors[0];
    assert_eq!(e.code, "FM-E001");
    assert_eq!(
        e.pointer.as_deref(),
        Some("/terminal/tv.h_model/normalised_base_flow")
    );
    assert_eq!(e.reason, Some(fairmark_core::error::Reason::Requires));
    assert_eq!(
        e.pointers,
        [
            "/terminal/tv.h_model/normalised_base_flow",
            "/terminal/tv.h_model/first_flow"
        ]
    );
}

#[test]
fn a_stage_with_flows_and_lines_and_no_projection_is_a_conflict() {
    // SPEC-0001 R6 (Decision 24): the projection defaults to `given` for a stage with `flows`
    // or `lines`; with both there is no default, and the two fields conflict.
    let mut input = dcf(json!({"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}}));
    input["stages"] = json!([{"periods": 1, "flows": [100],
                              "lines": [{"ebit": "100", "operating_taxes": "24",
                                         "depreciation_and_amortisation": "0",
                                         "capital_expenditure": "0",
                                         "change_in_net_working_capital": "0"}]}]);
    let e = &report(&input).errors[0];
    assert_eq!(e.code, "FM-E001");
    assert_eq!(e.pointer.as_deref(), Some("/stages/0/flows"));
    assert_eq!(e.reason, Some(fairmark_core::error::Reason::Conflict));
    assert_eq!(e.pointers, ["/stages/0/flows", "/stages/0/lines"]);
    // Neither field: the projection is missing, with the values it accepts.
    input["stages"] = json!([{"periods": 1}]);
    let e = &report(&input).errors[0];
    assert_eq!(e.pointer.as_deref(), Some("/stages/0/projection"));
    assert_eq!(e.reason, Some(fairmark_core::error::Reason::Missing));
}
