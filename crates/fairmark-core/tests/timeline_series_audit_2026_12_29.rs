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
/// An error entry states `expected` and its `fix`, and its message names no Rust type and
/// ends with the same range.
fn states_range(entry: &Value, reason: &str, expected: &str, fix: &str) {
    assert_eq!(entry["code"], "FM-E001", "{entry:#}");
    assert_eq!(entry["reason"], reason, "{entry:#}");
    assert_eq!(entry["expected"], json!([expected]), "{entry:#}");
    assert_eq!(entry["fix"], fix, "{entry:#}");
    let message = entry["message"].as_str().unwrap();
    assert!(
        message.ends_with(&format!(", expected {expected}")),
        "{message}"
    );
    for rust in ["u32", "u64", "0 or more"] {
        assert!(!message.contains(rust), "{message}");
    }
}

// ------------------------------------------------------------- finding 1: integers beyond u32

/// `number_of_periods` beyond a whole number of the reader (−1, 2^32) states the range of the
/// method, from 1 to 10000, as its check does for 0 and 10001 (R7, R14).
#[test]
fn a_number_of_periods_beyond_the_reader_states_the_range_of_the_method() {
    for n in [json!(-1), json!(4_294_967_296_u64)] {
        let r = report("dates.schedule", &schedule("number_of_periods", n.clone()));
        states_range(
            at(&r, "/number_of_periods"),
            "range",
            "a whole number from 1 to 10000",
            "give a whole number from 1 to 10000",
        );
        let input = json!({"base_value": "1", "base_period": "period_0",
            "growth": {"constant": {"growth": "0.1"}},
            "timeline": {"periods": {"number_of_periods": n}}});
        let r = report("series.project", &input);
        states_range(
            at(&r, "/timeline/periods/number_of_periods"),
            "range",
            "a whole number from 1 to 10000",
            "give a whole number from 1 to 10000",
        );
    }
}

/// A negative `period_months` states the range of the method's own check of 0, a positive
/// whole number of months (R3).
#[test]
fn a_negative_period_months_states_the_range_of_the_method() {
    let zero = report("dates.schedule", &schedule("period_months", json!(0)));
    let zero = at(&zero, "/period_months");
    for p in [json!(-3), json!(-1)] {
        let r = report("dates.schedule", &schedule("period_months", p));
        let entry = at(&r, "/period_months");
        states_range(
            entry,
            "range",
            "a whole number of months, 1 or more",
            zero["fix"].as_str().unwrap(),
        );
        assert_eq!(entry["expected"], zero["expected"]);
    }
    let input = json!({"base_value": "1", "base_period": "period_0",
        "growth": {"constant": {"growth": "0.1"}}, "growth_basis": "per_period",
        "timeline": {"schedule": {"start_date": "2025-01-31", "period_months": -3,
                                  "number_of_periods": 2}},
        "timing": "end_of_period"});
    let r = report("series.project", &input);
    assert_eq!(
        at(&r, "/timeline/schedule/period_months")["expected"],
        json!(["a whole number of months, 1 or more"])
    );
}

/// A `period_months` above the largest whole number the reader holds: the method accepts every
/// positive number up to it (R3, R7), so `expected` is the range of the schema, from 1 to
/// 4294967295, never "0 or more"; the fix is that of the method's own check of the field, a
/// tenor such as 3 or 18 months (code review of pull request #601, finding S2).
#[test]
fn a_period_months_above_the_reader_states_its_upper_limit() {
    let zero = report("dates.schedule", &schedule("period_months", json!(0)));
    let r = report(
        "dates.schedule",
        &schedule("period_months", json!(4_294_967_296_u64)),
    );
    states_range(
        at(&r, "/period_months"),
        "range",
        "a whole number from 1 to 4294967295",
        at(&zero, "/period_months")["fix"].as_str().unwrap(),
    );
}

/// A whole number beyond 64 bits is quoted as written, never as the floating-point text of the
/// reader (code review of pull request #601, finding S3).
#[test]
fn a_whole_number_beyond_64_bits_is_quoted_as_written() {
    for raw in ["100000000000000000000000000000000", "-18446744073709551617"] {
        let text = format!(
            r#"{{"start_date": "2025-01-31", "frequency": "monthly", "number_of_periods": {raw}}}"#
        );
        let err = run("dates.schedule", &text).unwrap_err();
        let r = serde_json::to_value(err.to_report()).unwrap();
        let entry = at(&r, "/number_of_periods");
        assert_eq!(
            entry["message"],
            format!(
                "invalid input at `/number_of_periods`: invalid value: integer `{raw}`, expected \
                 a whole number from 1 to 10000"
            ),
            "{entry:#}"
        );
        assert_eq!(entry["reason"], "range");
    }
}

/// A number written as text at a bounded whole-number field is a wrong type, with the range of
/// the method.
#[test]
fn a_whole_number_as_text_states_the_range_of_the_method() {
    let r = report("dates.schedule", &schedule("number_of_periods", json!("3")));
    let entry = at(&r, "/number_of_periods");
    assert_eq!(entry["reason"], "type", "{entry:#}");
    assert_eq!(entry["expected"], json!(["a whole number from 1 to 10000"]));
    assert_eq!(entry["fix"], "give a whole number from 1 to 10000");
}

/// Other methods with a whole-number field state the range of their own check of it: periods of
/// an annuity from 1 to 10000, decimal places of a loan from 0 to 6. Every field of the golden
/// inputs is covered by `whole_number_ranges.rs`.
#[test]
fn other_methods_state_the_range_of_their_whole_number_fields() {
    let annuity = json!({"payment": "1", "rate": "0.1", "periods": -1, "timing": "ordinary"});
    let r = report("tvm.annuity", &annuity);
    states_range(
        at(&r, "/periods"),
        "range",
        "a whole number from 1 to 10000",
        "give a whole number from 1 to 10000",
    );
    let loan = json!({"principal": "1000", "periodic_rate": "0.01", "number_of_instalments": 12,
        "timing": "ordinary", "rounding": {"decimal_places": -1, "mode": "half_up"}});
    let r = report("loans.instalment", &loan);
    let entry = at(&r, "/rounding/decimal_places");
    assert_eq!(
        entry["expected"],
        json!(["a whole number from 0 to 6"]),
        "{entry:#}"
    );
    assert_eq!(entry["reason"], "range");
}

/// The iterations of a goal seek: from 1 to 1000, the limit of SPEC-0008, for 0, 1001, −1 and
/// 2^32 alike (code review of pull request #601, finding B1).
#[test]
fn the_iterations_of_a_goal_seek_state_their_range() {
    let base = json!({"method": "dcf.fcff",
        "base_input": {"stages": [{"periods": 3, "projection": "given", "flows": [100, 110, 120]}],
            "cash_flow_terms": "nominal", "discount_rate_terms": "nominal", "wacc": "0.10",
            "timing": "end_of_period",
            "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}},
            "net_financial_position": {"gross_debt": 200, "cash": 0}},
        "variable_pointer": "/wacc", "output_pointer": "/enterprise_value", "target": "1300",
        "bracket": ["0.05", "0.5"]});
    for n in [json!(0), json!(1001), json!(-1), json!(4_294_967_296_u64)] {
        let mut input = base.clone();
        input["max_iterations"] = n.clone();
        let r = report("analysis.goal_seek", &input);
        let entry = at(&r, "/max_iterations");
        assert_eq!(entry["reason"], "range", "{n}: {entry:#}");
        assert_eq!(
            entry["expected"],
            json!(["a whole number from 1 to 1000"]),
            "{n}"
        );
        assert_eq!(entry["fix"], "give a whole number from 1 to 1000", "{n}");
    }
}

/// The grace periods of a loan of 10 instalments: from 0 to 9, for 10, −1 and 2^32 alike.
#[test]
fn the_grace_periods_of_a_loan_state_their_range() {
    let base = json!({"principal": "1000", "periodic_rate": "0.01", "number_of_instalments": 10,
        "timing": "ordinary", "amortisation_type": "french"});
    for g in [json!(10), json!(-1), json!(4_294_967_296_u64)] {
        let mut input = base.clone();
        input["principal_grace_periods"] = g.clone();
        let r = report("loans.amortisation_schedule", &input);
        let entry = at(&r, "/principal_grace_periods");
        assert_eq!(
            entry["expected"],
            json!(["a whole number from 0 to 9"]),
            "{g}: {entry:#}"
        );
        assert_eq!(entry["fix"], "give a whole number from 0 to 9", "{g}");
    }
}

// ------------------------------------------------- finding 2: a fix that applies to the basis

/// Under `annual_compound` with 24-month periods, a stated growth of −1 + 10^-28 has
/// (1 + g)^2 = 10^-56, which rounds to 0: the rate per period is −1 (R17). The basis is already
/// `annual_compound`, so the fix asks for a higher growth and never suggests that basis.
#[test]
fn a_compound_conversion_to_minus_one_asks_for_a_higher_growth() {
    let input = series(
        json!({"constant": {"growth": "-0.9999999999999999999999999999"}}),
        Some("annual_compound"),
        json!({"periods": {"number_of_periods": 2, "period_months": 24}}),
    );
    let r = report("series.project", &input);
    let entry = at(&r, "/growth/constant/growth");
    assert_eq!(entry["code"], "FM-E001");
    fix_as_in_message(entry);
    let fix = entry["fix"].as_str().unwrap();
    assert!(!fix.contains("annual_compound"), "{fix}");
    assert!(fix.contains("higher"), "{fix}");
}

/// Under `annual_simple` with 24-month periods a growth of −0.6 becomes −0.6 × 2 = −1.2 per
/// period; `annual_compound` gives 0.4^2 − 1 = −0.84, so it is a fix that applies.
#[test]
fn a_simple_conversion_to_minus_one_suggests_the_compound_basis() {
    let input = series(
        json!({"constant": {"growth": "-0.6"}}),
        Some("annual_simple"),
        json!({"periods": {"number_of_periods": 2, "period_months": 24}}),
    );
    let r = report("series.project", &input);
    let entry = at(&r, "/growth/constant/growth");
    fix_as_in_message(entry);
    assert!(
        entry["fix"].as_str().unwrap().contains("`annual_compound`"),
        "{entry:#}"
    );
    let mut compound = input.clone();
    compound["growth_basis"] = json!("annual_compound");
    let out = run("series.project", &compound.to_string()).unwrap();
    assert_eq!(out["value"]["periods"][0]["growth_per_period"], "-0.84");
}

// ------------------------------------------- finding 4: FM-E009 at the number of periods

/// A schedule whose first period ends after 2199-12-31: no number of periods fits, and the
/// report says so in words that describe a number of periods, never a date (R7).
#[test]
fn no_period_fits_describes_a_number_of_periods() {
    let input = json!({"start_date": "2199-12-15", "frequency": "monthly", "number_of_periods": 1});
    let r = report("dates.schedule", &input);
    let entry = at(&r, "/number_of_periods");
    assert_eq!(entry["code"], "FM-E009");
    let message = entry["message"].as_str().unwrap();
    assert!(message.contains("no period of 1 month fits"), "{message}");
    assert!(!message.contains("1 months"), "{message}");
    let expected = entry["expected"][0].as_str().unwrap();
    assert!(expected.contains("number of periods"), "{expected}");
    assert!(!expected.contains("YYYY-MM-DD"), "{expected}");
    fix_as_in_message(entry);
}

/// When no period fits, the report names the three fields that decide it, and the fix gives the
/// longest period that fits from the start date, whole months to 2199-12-31, and an earlier start
/// date when there is one (code review of pull request #601, finding S1).
#[test]
fn no_period_fits_names_its_fields_and_the_longest_period() {
    let cases = [
        (
            json!({"start_date": "2199-06-30", "frequency": "annual", "number_of_periods": 1}),
            "/frequency",
            "give a period length of at most 6 months, or an earlier start date",
        ),
        (
            json!({"start_date": "2190-01-01", "period_months": 120, "number_of_periods": 1}),
            "/period_months",
            "give a period length of at most 119 months, or an earlier start date",
        ),
        (
            json!({"start_date": "2199-12-15", "frequency": "monthly", "number_of_periods": 1}),
            "/frequency",
            "give an earlier start date",
        ),
        (
            json!({"start_date": "2199-11-30", "frequency": "bimonthly", "number_of_periods": 1}),
            "/frequency",
            "give a period length of at most 1 month, or an earlier start date",
        ),
        (
            json!({"start_date": "1900-01-01", "period_months": 4_294_967_295_u32,
                "number_of_periods": 1}),
            "/period_months",
            "give a period length of at most 3599 months",
        ),
    ];
    for (input, length, fix) in cases {
        let r = report("dates.schedule", &input);
        let entry = at(&r, "/number_of_periods");
        assert_eq!(entry["code"], "FM-E009", "{entry:#}");
        assert_eq!(
            entry["pointers"],
            json!(["/number_of_periods", length, "/start_date"]),
            "{entry:#}"
        );
        assert_eq!(entry["fix"], fix, "{entry:#}");
        fix_as_in_message(entry);
    }
    // Within `series.project`, under the schedule timeline.
    let input = json!({"base_value": "1", "base_period": "period_0",
        "growth": {"constant": {"growth": "0.1"}}, "timing": "end_of_period",
        "timeline": {"schedule": {"start_date": "2199-06-30", "frequency": "annual",
                                  "number_of_periods": 1}}});
    let r = report("series.project", &input);
    let entry = at(&r, "/timeline/schedule/number_of_periods");
    assert_eq!(
        entry["pointers"],
        json!([
            "/timeline/schedule/number_of_periods",
            "/timeline/schedule/frequency",
            "/timeline/schedule/start_date"
        ])
    );
}

/// A schedule whose period 3 ends after 2199-12-31: at most 2 periods fit (R7).
#[test]
fn some_periods_fit_states_their_number() {
    let input =
        json!({"start_date": "2199-06-30", "frequency": "quarterly", "number_of_periods": 3});
    let r = report("dates.schedule", &input);
    let entry = at(&r, "/number_of_periods");
    assert_eq!(entry["code"], "FM-E009");
    assert_eq!(entry["expected"], json!(["a whole number from 1 to 2"]));
    fix_as_in_message(entry);
}

/// The explain of a monthly schedule writes the unit in the singular.
#[test]
fn a_one_month_tenor_is_written_in_the_singular() {
    let out = run(
        "dates.schedule",
        &json!({"start_date": "2025-01-31", "period_months": 1, "number_of_periods": 2})
            .to_string(),
    )
    .unwrap();
    let text = out["explain"].to_string();
    assert!(!text.contains(" 1 months"), "{text}");
}

// ------------------------------------------ finding 6: the annual_compound convention

/// The convention says what is computed, the root of the exact base rounded once, and does not
/// invite dividing the equivalent rate of `rates.convert` by m (R13 as amended).
#[test]
fn the_compound_convention_states_the_root_without_a_division() {
    let input = series(
        json!({"constant": {"growth": "0.12"}}),
        Some("annual_compound"),
        json!({"periods": {"number_of_periods": 12, "frequency": "monthly"}}),
    );
    let out = run("series.project", &input.to_string()).unwrap();
    let conventions = out["explain"]["conventions"].as_array().unwrap();
    let basis = conventions
        .iter()
        .filter_map(Value::as_str)
        .find(|c| c.starts_with("growth basis:"))
        .unwrap();
    assert!(basis.contains("(1 + g)^(1/12) − 1"), "{basis}");
    assert!(basis.contains("rounded once"), "{basis}");
    assert!(!basis.contains("rates.convert"), "{basis}");
}

// ------------------------------------------------- finding 7: no FM-E008 at a linear step

/// A linear step lies between its two ends, both decimals, so it is always held: even with ends
/// at the limits of the decimal range no FM-E008 names `/growth/linear` (the projection then
/// stops at its first value, at `/base_value`).
#[test]
fn a_linear_step_is_never_beyond_the_decimal_range() {
    let max = "79228162514264337593543950335";
    let input = series(
        json!({"linear": {"from_growth": "-0.9999999999999999999999999999", "to_growth": max}}),
        None,
        json!({"periods": {"number_of_periods": 7}}),
    );
    let r = report("series.project", &input);
    assert_eq!(r["code"], "FM-E008", "{r:#}");
    assert_eq!(r["pointer"], "/base_value", "{r:#}");
    for e in r["errors"].as_array().unwrap() {
        assert_ne!(e["pointer"], "/growth/linear", "{r:#}");
    }
}

// ------------------------------------------- finding 8: the first grown value under period_1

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

/// Base 100, `constant` 0.05, `period_1`, 3 periods: period 1 is the base value, period 2 the
/// first grown value 100 × 1.05 = 105, period 3 the last, 105 × 1.05 = 110.25 (by hand).
#[test]
fn period_one_shows_the_first_grown_value() {
    let mut input = series(
        json!({"constant": {"growth": "0.05"}}),
        None,
        json!({"periods": {"number_of_periods": 3}}),
    );
    input["base_period"] = json!("period_1");
    let out = run("series.project", &input.to_string()).unwrap();
    let steps = steps(&out);
    let value = |label: &str| {
        steps
            .iter()
            .find(|(l, _, _)| l == label)
            .unwrap_or_else(|| panic!("no step {label}: {steps:?}"))
            .clone()
    };
    assert_eq!(value("Value of period 1").2, "100");
    let second = value("Value of period 2");
    assert_eq!(second.1, "100 × (1 + 0.05)");
    assert_eq!(second.2, "105");
    let last = value("Value of period 3");
    assert_eq!(last.1, "105 × (1 + 0.05)");
    assert_eq!(last.2, "110.25");
    // With two periods, period 2 is both the first grown value and the last: shown once.
    input["timeline"]["periods"]["number_of_periods"] = json!(2);
    let two = steps_of(&input);
    assert_eq!(
        two.iter()
            .filter(|(l, _, _)| l == "Value of period 2")
            .count(),
        1
    );
    // The number of steps does not grow with the number of periods.
    input["timeline"]["periods"]["number_of_periods"] = json!(3);
    let three = steps_of(&input).len();
    input["timeline"]["periods"]["number_of_periods"] = json!(300);
    assert_eq!(steps_of(&input).len(), three);
}

fn steps_of(input: &Value) -> Vec<(String, String, String)> {
    steps(&run("series.project", &input.to_string()).unwrap())
}

// ------------------------------------------- mutation run of the review round (finding S4)

/// The range of a field comes from the method's check of that field only, never from an error
/// the same check reports at another field first (`period_months` 0 is checked before the
/// number of periods), and the method's checks still run when another value of the input is
/// replaced to read it (a decimal outside the number grammar).
#[test]
fn the_range_comes_from_the_check_of_the_same_field() {
    let input = json!({"start_date": "2025-01-31", "period_months": 0, "number_of_periods": -1});
    let r = report("dates.schedule", &input);
    assert_eq!(
        at(&r, "/number_of_periods")["expected"],
        json!(["a whole number from 1 to 10000"]),
        "{r:#}"
    );
    assert_eq!(
        at(&r, "/period_months")["expected"],
        json!(["a whole number of months, 1 or more"])
    );
    // An error of the check at a field listed before (`/growth/...` before `/timeline/...`),
    // with its own range and one accepted value: never taken for the number of periods.
    let input = json!({"base_value": "1", "base_period": "period_0",
        "growth": {"linear": {"from_growth": "-1", "to_growth": "0.1"}},
        "timeline": {"periods": {"number_of_periods": -1}}});
    let r = report("series.project", &input);
    assert_eq!(
        at(&r, "/growth/linear/from_growth")["expected"],
        json!(["a growth greater than -1 (-100%)"]),
        "{r:#}"
    );
    assert_eq!(
        at(&r, "/timeline/periods/number_of_periods")["expected"],
        json!(["a whole number from 1 to 10000"]),
        "{r:#}"
    );
    let input = json!({"base_value": "1,5", "base_period": "period_0",
        "growth": {"constant": {"growth": "0.1"}},
        "timeline": {"periods": {"number_of_periods": -1, "period_months": 0}}});
    let r = report("series.project", &input);
    assert_eq!(at(&r, "/base_value")["reason"], "type", "{r:#}");
    // A method error on a field that was read, beside the replaced decimal.
    assert_eq!(
        at(&r, "/timeline/periods/period_months")["expected"],
        json!(["a whole number of months, 1 or more"]),
        "{r:#}"
    );
    assert_eq!(
        at(&r, "/timeline/periods/number_of_periods")["expected"],
        json!(["a whole number from 1 to 10000"]),
        "{r:#}"
    );
}
