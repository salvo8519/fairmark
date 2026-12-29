//! The numerical audit of 2026-12-29 of `dates.schedule` and `series.project` (SPEC-0010 T22,
//! issue #600): no value, date, error code or pointer was wrong; eight findings in the error
//! report, the messages and the explain. Each test below reproduces one finding.
//!
//! Independent source of the expected texts: the ranges of the specification (SPEC-0010 R3, R7,
//! R14: `period_months` a positive whole number, `number_of_periods` from 1 to 10000) and the
//! method's own checks of the same fields, which state one range per field (maintainer decision
//! of 2026-12-21: one condition, one text, one list of accepted values, one fix). The value of
//! period 2 under `period_1` (finding 8) is 100 × 1.05 = 105, by hand.

use fairmark_core::run;
use serde_json::{json, Value};

fn report(method: &str, input: &Value) -> Value {
    match run(method, &input.to_string()) {
        Ok(out) => panic!("{method} succeeded: {out:#}"),
        Err(e) => {
            let report = serde_json::to_value(e.to_report()).unwrap();
            assert_eq!(report["message"], e.to_string());
            report
        }
    }
}

/// The entry of `report` at `pointer`.
fn at<'a>(report: &'a Value, pointer: &str) -> &'a Value {
    report["errors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["pointer"] == pointer)
        .unwrap_or_else(|| panic!("no error at {pointer}: {report:#}"))
}

fn schedule(field: &str, value: Value) -> Value {
    let mut input = json!({"start_date": "2025-01-31", "frequency": "monthly",
                           "number_of_periods": 1});
    if field == "period_months" {
        input.as_object_mut().unwrap().remove("frequency");
    }
    input[field] = value;
    input
}


/// An error entry carries a structured `fix`, the same text as the fix its message ends with
/// (R24, ADR 0014 G5).
fn fix_as_in_message(entry: &Value) {
    let fix = entry["fix"]
        .as_str()
        .unwrap_or_else(|| panic!("no fix: {entry:#}"));
    let message = entry["message"].as_str().unwrap();
    assert!(message.ends_with(fix), "{message} | {fix}");
    assert!(fix.starts_with("give") || fix.starts_with("use"), "{fix}");
}

fn series(growth: Value, basis: Option<&str>, timeline: Value) -> Value {
    let mut input = json!({"base_value": "100", "base_period": "period_0", "growth": growth,
                           "timeline": timeline});
    if let Some(b) = basis {
        input["growth_basis"] = json!(b);
    }
    input
}

// ------------------------------------------------------------- finding 3: the structured fix

#[test]
fn every_period_length_error_carries_its_fix() {
    let zero = report("dates.schedule", &schedule("period_months", json!(0)));
    fix_as_in_message(at(&zero, "/period_months"));
    let mut both = schedule("period_months", json!(1));
    both["frequency"] = json!("monthly");
    let r = report("dates.schedule", &both);
    fix_as_in_message(at(&r, "/frequency"));
    let mut neither = schedule("period_months", json!(1));
    neither.as_object_mut().unwrap().remove("period_months");
    let r = report("dates.schedule", &neither);
    fix_as_in_message(at(&r, "/frequency"));
    let r = report(
        "series.project",
        &series(
            json!({"constant": {"growth": "0.1"}}),
            None,
            json!({"periods": {"number_of_periods": 2, "period_months": 0}}),
        ),
    );
    fix_as_in_message(at(&r, "/timeline/periods/period_months"));
}

#[test]
fn every_growth_basis_and_count_error_carries_its_fix() {
    let constant = json!({"constant": {"growth": "0.1"}});
    let cases = [
        // Missing with monthly periods.
        series(
            constant.clone(),
            None,
            json!({"periods": {"number_of_periods": 2, "frequency": "monthly"}}),
        ),
        // An annual basis without a period length.
        series(
            constant.clone(),
            Some("annual_compound"),
            json!({"periods": {"number_of_periods": 2}}),
        ),
        // An annual basis with 5-month periods.
        series(
            constant.clone(),
            Some("annual_simple"),
            json!({"periods": {"number_of_periods": 2, "period_months": 5}}),
        ),
    ];
    for input in &cases {
        let r = report("series.project", input);
        fix_as_in_message(at(&r, "/growth_basis"));
    }
    let r = report(
        "series.project",
        &series(
            json!({"per_period": {"growth_rates": ["0.1"]}}),
            None,
            json!({"periods": {"number_of_periods": 2}}),
        ),
    );
    let entry = at(&r, "/growth/per_period/growth_rates");
    fix_as_in_message(entry);
    assert_eq!(entry["fix"], "give 2 rates");
}
