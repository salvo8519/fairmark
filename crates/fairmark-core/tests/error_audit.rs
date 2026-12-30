//! Round 3 of the review of #279 and the independent audit of the error report: every input
//! error of a request in one report, a pointer and a sub-kind for every input condition, and no
//! input that is silently read in another way than written (duplicate keys, positional arrays).

use std::path::Path;

use fairmark_core::run;
use serde_json::{json, Value};

fn report_text(method: &str, input: &str) -> Value {
    let err = run(method, input).expect_err("the input must be refused");
    let report = serde_json::to_value(err.to_report()).unwrap();
    assert_eq!(report["message"], err.to_string());
    report
}

fn report(method: &str, input: &Value) -> Value {
    report_text(method, &input.to_string())
}

fn golden_input(relative: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden")
        .join(relative);
    let case: Value = serde_norway::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    case["input"].clone()
}

fn pointers_of(r: &Value) -> Vec<String> {
    r["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["pointer"].as_str().unwrap_or("null").to_owned())
        .collect()
}

fn annuity() -> Value {
    json!({"payment": "1", "rate": "0.1", "periods": 2, "timing": "ordinary"})
}

fn series() -> Value {
    golden_input("series.project/annual-without-basis.yaml")
}

// ------------------------------------------------------------- audit 1: wrong kind of value

#[test]
fn a_wrong_kind_of_value_for_a_choice_is_named_with_its_values() {
    for bad in [json!(true), json!(5)] {
        let mut input = annuity();
        input["timing"] = bad.clone();
        let r = report("tvm.annuity", &input);
        assert_eq!(r["pointer"], "/timing", "{bad}: {r:#}");
        assert_eq!(r["reason"], "enum", "{bad}");
        assert_eq!(r["expected"], json!(["ordinary", "due"]), "{bad}");
        assert!(!r["message"].as_str().unwrap().contains(" line "), "{r:#}");
    }
    // SPEC-0014 R3: `null` for the required choice is the field not given.
    let mut input = annuity();
    input["timing"] = json!(null);
    let r = report("tvm.annuity", &input);
    assert_eq!(r["pointer"], "/timing", "{r:#}");
    assert_eq!(r["reason"], "missing");
    assert_eq!(r["fix"], "add the required field `timing`");
}

#[test]
fn a_single_key_choice_with_two_keys_names_the_keys() {
    let mut input = series();
    input["growth"]["x"] = json!(1);
    let r = report("series.project", &input);
    assert_eq!(r["pointer"], "/growth/x", "{r:#}");
    assert_eq!(r["reason"], "unknown_field");
    let mut input = series();
    input["growth"]["per_period"] = json!({"growth_rates": ["0.1"]});
    let r = report("series.project", &input);
    // Maintainer decision of 2026-11-17 (ADR 0014): one entry at the choice, naming the keys.
    assert_eq!(pointers_of(&r), ["/growth"], "{r:#}");
    assert_eq!(r["reason"], "length");
    assert!(
        r["message"]
            .as_str()
            .unwrap()
            .contains("(got 2 keys: constant, per_period)"),
        "{r:#}"
    );
}

#[test]
fn errors_inside_base_input_never_give_a_line_and_column() {
    let input = json!({
        "method": "tvm.annuity",
        "base_input": {"payment": "1", "rate": "0.1", "periods": 2, "timing": true},
        "variable_pointer": "/rate", "output_pointer": "/present_value", "target": "1",
        "bracket": ["0.01", "0.5"]
    });
    let r = report("analysis.goal_seek", &input);
    assert_eq!(r["pointer"], "/base_input/timing", "{r:#}");
    assert_eq!(r["reason"], "enum");
    assert!(!r["message"].as_str().unwrap().contains(" line "));
}

#[test]
fn syntax_is_only_for_text_that_is_not_json() {
    let r = report_text("tvm.npv", r#"{"rate": "#);
    assert_eq!(r["reason"], "syntax");
    assert!(r["pointer"].is_null());
}

// ------------------------------------------------------------- audit 6, 15: not an object

#[test]
fn an_input_that_is_not_an_object_is_refused_at_the_root() {
    for text in ["42", r#""x""#, "[0.1, [-100, 60, 60]]"] {
        let r = report_text("tvm.npv", text);
        assert_eq!(r["code"], "FM-E001", "{text}");
        assert_eq!(r["pointer"], "", "{text}: {r:#}");
        assert_eq!(r["reason"], "type", "{text}");
    }
}

/// Audit 15: an object written as a positional array is refused in every method, at any depth.
#[test]
fn positional_arrays_are_refused_in_every_method() {
    for m in fairmark_core::METHODS {
        let r = report_text(m.id, "[]");
        assert_eq!(r["pointer"], "", "{}", m.id);
        assert_eq!(r["reason"], "type", "{}", m.id);
    }
    let mut input = golden_input("tv.compare/seven-techniques.yaml");
    input["techniques"][0]["tv.gordon"] = json!(["0.02", "100"]);
    let r = report("tv.compare", &input);
    assert_eq!(r["pointer"], "/techniques/0/tv.gordon", "{r:#}");
    assert_eq!(r["reason"], "type");
}

// ------------------------------------------------------------- audit 14: duplicate keys

/// Audit 14: a key repeated in one object is refused in every method, never read with its last
/// value.
#[test]
fn duplicate_keys_are_refused_everywhere() {
    let r = report_text(
        "tv.compare",
        r#"{"rate": "0.1", "basis": "enterprise", "techniques": [
            {"tv.gordon": {"growth": "0.02", "next_flow": "1", "growth": "0.05"}}]}"#,
    );
    assert_eq!(r["pointer"], "/techniques/0/tv.gordon/growth", "{r:#}");
    assert_eq!(r["reason"], "duplicate");
    let r = report_text(
        "tv.compare",
        r#"{"rate": "0.1", "basis": "enterprise", "techniques": [
            {"tv.gordon": {"growth": "0.02", "next_flow": "1"},
             "tv.gordon": {"growth": "0.03", "next_flow": "1"}}]}"#,
    );
    assert_eq!(r["pointer"], "/techniques/0/tv.gordon", "{r:#}");
    assert_eq!(r["reason"], "duplicate");
    let r = report_text(
        "series.project",
        r#"{"base_value": "1", "base_period": "period_0",
            "growth": {"constant": {"growth": "0.1"}, "constant": {"growth": "0.2"}},
            "timeline": {"periods": {"number_of_periods": 2, "frequency": "annual"}}}"#,
    );
    assert_eq!(r["pointer"], "/growth/constant", "{r:#}");
    assert_eq!(r["reason"], "duplicate");
    for m in fairmark_core::METHODS {
        let r = report_text(m.id, r#"{"zz": 1, "zz": 2}"#);
        let entry = r["errors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["reason"] == "duplicate");
        assert!(
            entry.is_some_and(|e| e["pointer"] == "/zz"),
            "{}: {r:#}",
            m.id
        );
    }
}

// ------------------------------------------------------------- audit 4, 9: single-key choices

#[test]
fn technique_entries_name_their_keys() {
    let base = golden_input("tv.compare/seven-techniques.yaml");
    let mut empty = base.clone();
    empty["techniques"][0] = json!({});
    let r = report("tv.compare", &empty);
    assert_eq!(r["pointer"], "/techniques/0");
    assert_eq!(r["reason"], "length");
    assert!(r["expected"]
        .as_array()
        .unwrap()
        .contains(&json!("tv.gordon")));
    let mut two = base.clone();
    two["techniques"][0]["tv.liquidation"] = base["techniques"][6]["tv.liquidation"].clone();
    let r = report("tv.compare", &two);
    // One entry, `length` at the entry, naming the keys found (maintainer decision of 2026-11-17,
    // ADR 0014). The entry is refused as a whole: the value read in its place decides no error, so
    // the terms of `tv.gordon`, valid as given, are not reported (G5, declared reads).
    assert_eq!(pointers_of(&r), ["/techniques/0"], "{r:#}");
    assert_eq!(r["reason"], "length");
    assert!(
        r["message"]
            .as_str()
            .unwrap()
            .contains("(got 2 keys: tv.gordon, tv.liquidation)"),
        "{r:#}"
    );
    let mut gordon = base.clone();
    gordon["techniques"][0]["tv.h_model"] = json!({});
    let r = report("tv.compare", &gordon);
    assert_eq!(pointers_of(&r), ["/techniques/0"], "{r:#}");
}

/// Audit 9: a misspelt key of a single-key choice is an unknown field at the key, with the
/// closest key, in every method that has one.
#[test]
fn misspelt_choice_keys_are_unknown_fields_with_the_closest_key() {
    let mut compare = golden_input("tv.compare/seven-techniques.yaml");
    let terms = compare["techniques"][0]["tv.gordon"].clone();
    compare["techniques"][0] = json!({"tv.gordo": terms});
    let mut series = series();
    series["growth"] = json!({"constnt": {"growth": "0.1"}});
    let mut timeline = series_valid();
    timeline["timeline"] = json!({"period": {"number_of_periods": 2, "frequency": "annual"}});
    let mut dcf = golden_input("dcf.fcff/three-stage-given-linear-decline-gordon.yaml");
    let terms = dcf["terminal"]["tv.gordon"].clone();
    dcf["terminal"] = json!({"tv.gordo": terms});
    for (method, input, at, closest) in [
        ("tv.compare", compare, "/techniques/0/tv.gordo", "tv.gordon"),
        ("series.project", series, "/growth/constnt", "constant"),
        ("series.project", timeline, "/timeline/period", "periods"),
        ("dcf.fcff", dcf, "/terminal/tv.gordo", "tv.gordon"),
    ] {
        let r = report(method, &input);
        assert_eq!(r["pointer"], at, "{method}: {r:#}");
        assert_eq!(r["reason"], "unknown_field", "{method}");
        assert!(r["expected"].as_array().unwrap().contains(&json!(closest)));
        let key = at.rsplit('/').next().unwrap();
        assert_eq!(
            r["fix"],
            format!("rename `{key}` to `{closest}`"),
            "{method}"
        );
    }
}

fn series_valid() -> Value {
    series()
}

#[test]
fn suggestions_ignore_case() {
    let mut input = json!({"rate": "0.1", "cash_flows": [-100, 60]});
    input["Cash_Flows"] = input["cash_flows"].take();
    input.as_object_mut().unwrap().remove("cash_flows");
    let r = report("tvm.npv", &input);
    assert_eq!(r["fix"], "rename `Cash_Flows` to `cash_flows`");
}

// ------------------------------------------------------------- audit 8: statements kind

#[test]
fn adjustment_kind_is_an_expected_field_and_its_misspelling_is_named() {
    let mut input = golden_input("statements.reorganise/adjustment-non-recurring.yaml");
    input["adjustments"][0]["labl"] = json!("x");
    let r = report("statements.reorganise", &input);
    assert!(
        r["expected"].as_array().unwrap().contains(&json!("kind")),
        "{r:#}"
    );
    let mut input = golden_input("statements.reorganise/adjustment-non-recurring.yaml");
    let kind = input["adjustments"][0]
        .as_object_mut()
        .unwrap()
        .shift_remove("kind")
        .unwrap();
    input["adjustments"][0]["kidn"] = kind;
    let r = report("statements.reorganise", &input);
    assert_eq!(r["pointer"], "/adjustments/0/kidn", "{r:#}");
    assert_eq!(r["reason"], "unknown_field");
    assert_eq!(r["fix"], "rename `kidn` to `kind`");
}

#[test]
fn a_fixed_aggregate_lists_the_aggregates_allowed() {
    let mut input = golden_input("statements.reorganise/adjustment-non-recurring.yaml");
    input["adjustments"][0]["aggregate"] = json!("write_downs_of_financial_assets");
    let r = report("statements.reorganise", &input);
    assert_eq!(r["reason"], "enum");
    let expected = r["expected"].as_array().unwrap();
    assert!(expected.contains(&json!("services")), "{r:#}");
    assert!(!expected.contains(&json!("write_downs_of_financial_assets")));
}

// ------------------------------------------------------------- audit 11: plain descriptions

#[test]
fn type_errors_describe_the_form_in_plain_words() {
    let mut input = annuity();
    input["periods"] = json!(-1);
    let r = report("tvm.annuity", &input);
    assert_eq!(r["reason"], "range", "{r:#}");
    // The range of the method's own check of the field (audit of 2026-12-29, issue #600).
    assert_eq!(r["expected"], json!(["a whole number from 1 to 10000"]));
    let mut input = annuity();
    input["periods"] = json!("2");
    let r = report("tvm.annuity", &input);
    assert_eq!(r["reason"], "type");
    assert_eq!(r["expected"], json!(["a whole number from 1 to 10000"]));
    let r = report("tvm.npv", &json!({"rate": "0.1", "cash_flows": "1"}));
    assert_eq!(r["expected"], json!(["a list"]), "{r:#}");
    for e in [&r["expected"][0], &r["fix"]] {
        let text = e.as_str().unwrap();
        for rust in ["u32", "u64", "usize", "i64", "sequence", "map", "struct"] {
            assert!(!text.contains(rust), "{text}");
        }
    }
}

// ------------------------------------------------------------- audit 12, 13, 5, 4c, 7

#[test]
fn an_unknown_method_lists_the_methods() {
    let err = run("tvm.nope", "{}").unwrap_err();
    let r = serde_json::to_value(err.to_report()).unwrap();
    assert!(r["expected"]
        .as_array()
        .unwrap()
        .contains(&json!("tvm.npv")));
    let r = report(
        "analysis.goal_seek",
        &json!({"method": "tvm.nope", "base_input": {}, "variable_pointer": "/rate",
                "output_pointer": "/x", "target": "1", "bracket": ["0.01", "0.5"]}),
    );
    assert_eq!(r["pointer"], "/method");
    let expected = r["expected"].as_array().unwrap();
    assert!(expected.contains(&json!("tvm.npv")));
    assert!(!expected.contains(&json!("analysis.tornado")));
}

#[test]
fn a_default_growth_is_never_the_pointer() {
    let r = report(
        "tvm.perpetuity",
        &json!({"payment": "1", "rate": "0", "timing": "ordinary"}),
    );
    assert_eq!(r["code"], "FM-E004");
    assert_eq!(r["pointer"], "/rate", "{r:#}");
    assert_eq!(r["pointers"], json!(["/rate"]));
    assert!(r["fix"].as_str().unwrap().contains("growth"));
}

#[test]
fn growth_not_below_rate_names_both_fields() {
    for (method, input, growth, rate) in [
        (
            "tv.gordon",
            json!({"rate": "0.1", "growth": "0.2", "next_flow": "1"}),
            "/growth",
            "/rate",
        ),
        (
            "tv.value_driver",
            json!({"rate": "0.1", "growth": "0.2", "ronic": "0.1", "nopat_next": "1"}),
            "/growth",
            "/rate",
        ),
        (
            "tv.normalised_income",
            golden_set("tv.normalised_income", "/growth", json!("0.9")),
            "/growth",
            "/capitalisation_rate",
        ),
        (
            "tv.h_model",
            golden_set("tv.h_model", "/long_term_growth", json!("0.9")),
            "/long_term_growth",
            "/rate",
        ),
    ] {
        let r = report(method, &input);
        assert_eq!(r["code"], "FM-E004", "{method}: {r:#}");
        assert_eq!(r["pointers"], json!([growth, rate]), "{method}");
    }
    let mut compare = golden_input("tv.compare/seven-techniques.yaml");
    compare["techniques"][0]["tv.gordon"]["growth"] = json!("0.5");
    let r = report("tv.compare", &compare);
    assert_eq!(
        r["pointers"],
        json!(["/techniques/0/tv.gordon/growth", "/rate"]),
        "{r:#}"
    );
}

/// The first golden input of `method` with `pointer` set to `value`.
fn golden_set(method: &str, pointer: &str, value: Value) -> Value {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden")
        .join(method);
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    for file in files {
        let case: Value = serde_norway::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        if case.get("expect_error").is_none() {
            let mut input = case["input"].clone();
            *input
                .pointer_mut(pointer)
                .expect("the field is in the golden input") = value;
            return input;
        }
    }
    panic!("no valid golden input for {method}")
}

#[test]
fn limited_horizon_growth_is_a_range_error() {
    let r = report(
        "tv.limited_horizon",
        &json!({"rate": "0.1", "growth": "-1", "periods": 2, "flow": "1"}),
    );
    assert_eq!(r["pointer"], "/growth");
    assert_eq!(r["reason"], "range");
    assert_eq!(r["expected"], json!(["a growth greater than -1 (-100%)"]));
}

#[test]
fn rounding_too_coarse_names_the_decimal_places() {
    let r = report(
        "loans.amortisation_schedule",
        &golden_input("loans.amortisation_schedule/error-rounding-too-coarse-fixed.yaml"),
    );
    assert_eq!(r["code"], "FM-E023");
    assert_eq!(r["pointer"], "/rounding/decimal_places");
    assert_eq!(r["reason"], "range");
}

// ------------------------------------------------------------- review blocking 1, audit 2, 3

fn goal_seek() -> Value {
    json!({
        "method": "tvm.annuity",
        "base_input": annuity(),
        "variable_pointer": "/rate",
        "output_pointer": "/present_value",
        "target": "1",
        "bracket": ["0.01", "0.5"]
    })
}

#[test]
fn analysis_checks_and_base_input_are_reported_together() {
    let mut input = goal_seek();
    input["bracket"] = json!(["0.5", "0.01"]);
    input["tolerance"] = json!("0");
    input["max_iterations"] = json!(0);
    input["base_input"]["payment"] = json!("x1");
    input["base_input"]["bogus"] = json!(1);
    input["base_input"]["timng"] = json!("ordinary");
    let r = report("analysis.goal_seek", &input);
    assert_eq!(
        pointers_of(&r),
        [
            "/base_input/bogus",
            "/base_input/payment",
            "/base_input/timng",
            "/bracket",
            "/max_iterations",
            "/tolerance",
        ],
        "{r:#}"
    );
    let mut input = goal_seek();
    input["base_input"]["bogus"] = json!(1);
    input["base_input"]["timng"] = json!("ordinary");
    input["tolerance"] = json!("-1");
    let r = report("analysis.goal_seek", &input);
    assert_eq!(
        pointers_of(&r),
        ["/base_input/bogus", "/base_input/timng", "/tolerance"],
        "{r:#}"
    );
}

#[test]
fn a_variable_must_point_to_a_decimal_field() {
    let mut input = goal_seek();
    input["variable_pointer"] = json!("/periods");
    input["bracket"] = json!(["1", "5"]);
    let r = report("analysis.goal_seek", &input);
    assert_eq!(r["code"], "FM-E015", "{r:#}");
    assert_eq!(r["pointer"], "/variable_pointer");
}

#[test]
fn every_analysis_collects_its_request_errors() {
    let scenarios = json!({
        "method": "tvm.npv",
        "base_input": {"rate": "0.1", "cash_flows": [-100, 60, 60], "bogus": 1},
        "output_pointers": ["/npv", "/npv"],
        "scenarios": [
            {"name": " ", "overrides": [{"pointer": "/rate", "value": "0.2"}]},
            {"name": "b", "overrides": [{"pointer": "/rate", "value": "0.2"}]},
            {"name": "b", "overrides": [{"pointer": "/rate", "value": "0.3"}]}
        ]
    });
    let r = report("analysis.scenarios", &scenarios);
    assert_eq!(
        pointers_of(&r),
        [
            "/base_input/bogus",
            "/output_pointers/1",
            "/scenarios/0/name",
            "/scenarios/2/name"
        ],
        "{r:#}"
    );
    let tornado = json!({
        "method": "tvm.npv",
        "base_input": {"rate": "0.1", "cash_flows": [-100, 60, 60], "bogus": 1},
        "output_pointer": "/npv",
        "variables": [
            {"variable_pointer": "/rate", "low": "0.2", "high": "0.1"},
            {"variable_pointer": "/nope", "low": "0.1", "high": "0.2"}
        ]
    });
    let r = report("analysis.tornado", &tornado);
    assert_eq!(
        pointers_of(&r),
        [
            "/base_input/bogus",
            "/variables/0/low",
            "/variables/1/variable_pointer"
        ],
        "{r:#}"
    );
    let sensitivity = json!({
        "method": "tvm.npv",
        "base_input": {"rate": "0.1", "cash_flows": [-100, 60, 60], "bogus": 1},
        "output_pointer": "npv",
        "rows": {"variable_pointer": "/rate", "values": []}
    });
    let r = report("analysis.sensitivity", &sensitivity);
    assert_eq!(
        pointers_of(&r),
        ["/base_input/bogus", "/output_pointer", "/rows/values"],
        "{r:#}"
    );
}

#[test]
fn dcf_reports_every_rate_and_the_terminal_terms() {
    let mut input = golden_input("dcf.fcff/three-stage-given-linear-decline-gordon.yaml");
    let n: usize = input["stages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            s["periods"]
                .as_u64()
                .map_or_else(|| s["flows"].as_array().unwrap().len(), |p| p as usize)
        })
        .sum();
    input.as_object_mut().unwrap().remove("wacc");
    let mut rates = vec![json!("0.09"); n];
    rates[0] = json!("-1");
    rates[2] = json!("-2");
    input["wacc_per_period"] = json!(rates);
    input["terminal_wacc"] = json!("0.09");
    let r = report("dcf.fcff", &input);
    assert_eq!(
        pointers_of(&r),
        ["/wacc_per_period/0", "/wacc_per_period/2"],
        "{r:#}"
    );

    let mut input = golden_input("dcf.fcff/three-stage-given-linear-decline-gordon.yaml");
    input["wacc"] = json!("-2");
    input["terminal"]["tv.gordon"]["growth"] = json!("-2");
    let r = report("dcf.fcff", &input);
    assert_eq!(
        pointers_of(&r),
        ["/terminal/tv.gordon/growth", "/wacc"],
        "{r:#}"
    );
}

#[test]
fn loans_check_the_rate_with_the_principal() {
    let input = json!({
        "principal": "0", "number_of_instalments": 12, "timing": "ordinary",
        "rate": "-13", "compounding": "monthly", "payment_frequency": "monthly",
        "regime": "analytical"
    });
    let r = report("loans.instalment", &input);
    assert_eq!(pointers_of(&r), ["/principal", "/rate"], "{r:#}");
    assert_eq!(r["errors"][1]["code"], "FM-E003");
}

#[test]
fn rates_and_series_check_both_fields() {
    let r = report(
        "rates.real_nominal",
        &json!({"rate": "-2", "inflation": "-2", "direction": "to_real"}),
    );
    assert_eq!(pointers_of(&r), ["/inflation", "/rate"], "{r:#}");
    let mut input = series();
    input["growth"] = json!({"linear": {"from_growth": "-2", "to_growth": "-3"}});
    let r = report("series.project", &input);
    assert_eq!(
        pointers_of(&r),
        ["/growth/linear/from_growth", "/growth/linear/to_growth"],
        "{r:#}"
    );
}

// ------------------------------------------------------------- every method, two errors

/// The pointer of the first object nested in `value` (depth first, in input order), if any.
fn first_nested_object(value: &Value, at: &str) -> Option<String> {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let p = format!("{at}/{}", k.replace('~', "~0").replace('/', "~1"));
                if v.is_object() {
                    return Some(p);
                }
                if let Some(found) = first_nested_object(v, &p) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(items) => items.iter().enumerate().find_map(|(i, v)| match v {
            Value::Object(_) => Some(format!("{at}/{i}")),
            other => first_nested_object(other, &format!("{at}/{i}")),
        }),
        _ => None,
    }
}

/// Review of #279, round 3: for every method, two independent bad fields give two errors. The
/// property is checked on the first valid golden input of each method, with an unknown key at
/// the root and another in its first nested object (inside an analysis, under `base_input`).
#[test]
fn every_method_reports_two_independent_errors() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden");
    let mut checked = 0;
    for m in fairmark_core::METHODS {
        let mut files: Vec<_> = std::fs::read_dir(root.join(m.id))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        let input = files.iter().find_map(|f| {
            let case: Value = serde_norway::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
            case.get("expect").map(|_| case["input"].clone())
        });
        let Some(mut input) = input else {
            panic!("{}: no valid golden input", m.id)
        };
        let nested = first_nested_object(&input, "");
        input["zz_first"] = json!(1);
        let mut want = vec!["/zz_first".to_owned()];
        if let Some(at) = nested {
            input.pointer_mut(&at).unwrap()["zz_second"] = json!(2);
            want.push(format!("{at}/zz_second"));
        }
        let r = report(m.id, &input);
        let got = pointers_of(&r);
        for w in &want {
            assert!(got.contains(w), "{}: {w} not in {got:?}", m.id);
        }
        checked += 1;
    }
    assert_eq!(checked, fairmark_core::METHODS.len());
}

// ------------------------------------------------------------- round 4: every reading error

/// The report of `input` with only the field at `pointer` changed to `value` (or removed when
/// `value` is `None`).
fn with_field(input: &Value, pointer: &str, value: Option<Value>) -> Value {
    let mut out = input.clone();
    let (parent, key) = pointer.rsplit_once('/').unwrap();
    let holder = out.pointer_mut(parent).unwrap().as_object_mut().unwrap();
    match value {
        Some(v) => {
            holder.insert(key.to_owned(), v);
        }
        None => {
            holder.shift_remove(key);
        }
    }
    out
}

/// Changes to an input: each field (a JSON pointer) set to a value, or removed.
type Changes<'a> = Vec<(&'a str, Option<Value>)>;

/// Round 4, item 1: k independent type, enumeration and missing-field errors give k entries,
/// each with the message, pointer, reason, expected and fix serde gives when it is the only
/// one.
#[test]
fn every_reading_error_is_reported_as_serde_reports_it_alone() {
    let dcf = golden_input("dcf.fcff/three-stage-given-linear-decline-gordon.yaml");
    let annuity_case = annuity();
    let loan = golden_input("loans.instalment/annual-rate-form.yaml");
    let cases: Vec<(&str, Value, Changes)> = vec![
        (
            "tvm.annuity",
            annuity_case,
            vec![
                ("/payment", Some(json!(true))),
                ("/periods", Some(json!("2"))),
                ("/timing", Some(json!("late"))),
            ],
        ),
        (
            "dcf.fcff",
            dcf,
            vec![
                ("/wacc", Some(json!([1]))),
                ("/timing", Some(json!(5))),
                ("/terminal/tv.gordon/growth", None),
                ("/cash_flow_terms", Some(json!(1))),
            ],
        ),
        (
            "loans.instalment",
            loan,
            vec![
                ("/principal", None),
                ("/number_of_instalments", Some(json!(-1))),
                ("/compounding", Some(json!("weekly"))),
            ],
        ),
    ];
    for (method, base, changes) in cases {
        let mut all = base.clone();
        for (p, v) in &changes {
            all = with_field(&all, p, v.clone());
        }
        let r = report(method, &all);
        let entries = r["errors"].as_array().unwrap();
        assert_eq!(entries.len(), changes.len(), "{method}: {r:#}");
        for (p, v) in &changes {
            let alone = report(method, &with_field(&base, p, v.clone()));
            let mut expected = alone["errors"][0].clone();
            expected.as_object_mut().unwrap().remove("errors");
            assert!(
                entries.contains(&expected),
                "{method} {p}: {expected:#} not in {r:#}"
            );
        }
    }
}

/// Round 4, item 1: a decimal written as a string follows the number grammar of ADR 0014 G7
/// (`^-?\d+(\.\d+)?([eE][+-]?\d+)?$`): no sign `+`, no underscores, no missing digits.
#[test]
fn decimal_strings_follow_the_schema_grammar() {
    for bad in ["+0.1", "0_1", "1_000", ".1", "1."] {
        let r = report(
            "tvm.npv",
            &json!({"rate": bad, "cash_flows": [-100, 60, 60]}),
        );
        assert_eq!(r["pointer"], "/rate", "{bad}: {r:#}");
        assert_eq!(r["reason"], "type", "{bad}");
    }
    let r = report(
        "tvm.npv",
        &json!({"rate": "+0.1", "cash_flows": ["-100", "6_0", "60"]}),
    );
    assert_eq!(pointers_of(&r), ["/cash_flows/1", "/rate"], "{r:#}");
    for good in ["0.1", "-0.1", "1e2", "10", "0"] {
        assert!(
            run(
                "tvm.npv",
                &json!({"rate": good, "cash_flows": [-100, 60, 60]}).to_string()
            )
            .is_ok(),
            "{good}"
        );
    }
}

/// True when the input schema `schema` describes the root field `key` as a decimal.
fn root_decimal(schema: &Value, key: &str) -> bool {
    let resolve = |s: &Value| -> Value {
        match s.get("$ref").and_then(Value::as_str) {
            Some(r) => schema
                .pointer(r.trim_start_matches('#'))
                .cloned()
                .unwrap_or(Value::Null),
            None => s.clone(),
        }
    };
    let Some(field) = schema["properties"].get(key).map(resolve) else {
        return false;
    };
    let decimal = |s: &Value| s["pattern"] == fairmark_core::DECIMAL_PATTERN;
    decimal(&field)
        || field["anyOf"]
            .as_array()
            .is_some_and(|b| b.iter().map(resolve).any(|b| decimal(&b)))
}

/// Round 4, item 1, as a property over every method: on the first valid golden input of each
/// method, up to three decimal fields at the root are given a value of the wrong type; there
/// are as many errors as fields, each the error serde gives for that field alone.
#[test]
fn every_method_reports_every_type_error() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden");
    let mut with_three = 0;
    for m in fairmark_core::METHODS {
        let mut files: Vec<_> = std::fs::read_dir(root.join(m.id))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        let Some(base) = files.iter().find_map(|f| {
            let case: Value = serde_norway::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
            case.get("expect").map(|_| case["input"].clone())
        }) else {
            continue;
        };
        let schema = fairmark_core::input_schema(m.id).unwrap();
        let fields: Vec<String> = base
            .as_object()
            .unwrap()
            .keys()
            .filter(|k| root_decimal(&schema, k))
            .take(3)
            .map(|k| format!("/{k}"))
            .collect();
        if fields.is_empty() {
            continue;
        }
        let mut all = base.clone();
        for f in &fields {
            all = with_field(&all, f, Some(json!(true)));
        }
        let r = report(m.id, &all);
        let entries = r["errors"].as_array().unwrap();
        assert_eq!(entries.len(), fields.len(), "{}: {r:#}", m.id);
        for f in &fields {
            let alone = report(m.id, &with_field(&base, f, Some(json!(true))));
            let mut expected = alone["errors"][0].clone();
            expected.as_object_mut().unwrap().remove("errors");
            assert!(entries.contains(&expected), "{} {f}: {r:#}", m.id);
        }
        if fields.len() == 3 {
            with_three += 1;
        }
    }
    assert!(with_three >= 5, "{with_three}");
}

/// Code review of #371, item 13 (ADR 0014 G5): a check that compares a field with a refused
/// one is skipped. In `tv.compare` a shared rate of -5 is refused (by the techniques that
/// check its range), so no technique compares its growth with it; the same holds in the DCF
/// for a refused discount rate.
#[test]
fn no_growth_is_compared_with_a_refused_rate() {
    let mut compare = golden_input("tv.compare/seven-techniques.yaml");
    compare["rate"] = json!("-5");
    let r = report("tv.compare", &compare);
    assert_eq!(pointers_of(&r), ["/rate"], "{r:#}");
    // An error that does not compare with the rate is still reported beside it.
    compare["techniques"][6]["tv.liquidation"]["tax_on_gains"] = json!("-1");
    let r = report("tv.compare", &compare);
    assert_eq!(
        pointers_of(&r),
        ["/rate", "/techniques/6/tv.liquidation/tax_on_gains"],
        "{r:#}"
    );
    for (file, rate) in [
        ("dcf.fcff/bridge-every-line.yaml", "wacc"),
        (
            "dcf.fcfe/bridge-negative-equity-value.yaml",
            "cost_of_equity",
        ),
    ] {
        let mut dcf = golden_input(file);
        dcf[rate] = json!("-5");
        let method = file.split('/').next().unwrap();
        let r = report(method, &dcf);
        assert_eq!(pointers_of(&r), [format!("/{rate}")], "{r:#}");
    }
}

/// Mutation testing of #371: with a valid shared rate, a growth at or above it is still
/// reported, alone and beside an error of another technique; only a refused rate skips the
/// comparison.
#[test]
fn a_growth_above_a_valid_rate_is_reported() {
    let mut compare = golden_input("tv.compare/seven-techniques.yaml");
    compare["techniques"][0]["tv.gordon"]["growth"] = json!("0.2");
    let r = report("tv.compare", &compare);
    assert_eq!(pointers_of(&r), ["/techniques/0/tv.gordon/growth"], "{r:#}");
    assert_eq!(r["code"], "FM-E004");
    compare["techniques"][6]["tv.liquidation"]["tax_on_gains"] = json!("-1");
    let r = report("tv.compare", &compare);
    assert_eq!(
        pointers_of(&r),
        [
            "/techniques/0/tv.gordon/growth",
            "/techniques/6/tv.liquidation/tax_on_gains"
        ],
        "{r:#}"
    );
}
