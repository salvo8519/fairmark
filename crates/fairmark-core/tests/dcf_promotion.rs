//! SPEC-0001, amendment of 2026-12-23 (issue #539): the findings of the promotion review and
//! the promotion audit of `dcf.fcff`, `dcf.fcfe` and `dcf.free_cash_flows`, one test per
//! acceptance criterion (AC27 to AC42) and per defect. Expected values are written by hand
//! from the rules of the amendment (R37 to R52), never read from the engine.

use std::str::FromStr;

use fairmark_core::{input_schema, method, output_schema, run};
use rust_decimal::Decimal;
use serde_json::{json, Value};

fn ok(id: &str, input: &Value) -> Value {
    run(id, &input.to_string()).unwrap_or_else(|e| panic!("{id}: {} {e}", e.code()))
}

/// The error report of a refused input.
fn refused(id: &str, input: &Value) -> Value {
    match run(id, &input.to_string()) {
        Ok(out) => panic!("{id}: accepted, want an error: {}", out["value"]),
        Err(e) => serde_json::to_value(e.to_report()).unwrap(),
    }
}

/// `(code, pointer)` of every entry of an error report.
fn entries(report: &Value) -> Vec<(String, Option<String>)> {
    report["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["code"].as_str().unwrap().to_owned(),
                e["pointer"].as_str().map(str::to_owned),
            )
        })
        .collect()
}

fn has_entry(report: &Value, code: &str, pointer: Option<&str>) -> bool {
    entries(report)
        .iter()
        .any(|(c, p)| c == code && p.as_deref() == pointer)
}

/// `(code, pointer)` of every warning of a result.
fn warnings(out: &Value) -> Vec<(String, Option<String>)> {
    out["diagnostics"]["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            (
                w["code"].as_str().unwrap().to_owned(),
                w["pointer"].as_str().map(str::to_owned),
            )
        })
        .collect()
}

fn count_code(out: &Value, code: &str) -> usize {
    warnings(out).iter().filter(|(c, _)| c == code).count()
}

fn warning_message<'a>(out: &'a Value, code: &str) -> &'a str {
    out["diagnostics"]["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["code"] == code)
        .and_then(|w| w["message"].as_str())
        .unwrap_or_else(|| panic!("no {code}"))
}

fn conventions(out: &Value) -> Vec<String> {
    serde_json::from_value(out["explain"]["conventions"].clone()).unwrap()
}

fn step<'a>(out: &'a Value, label: &str) -> Option<&'a Value> {
    out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["label"] == label)
}

/// `pointer -> reason_code` of every entry of `diagnostics.not_computed`.
fn not_computed(out: &Value) -> Vec<(String, String)> {
    out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| {
            (
                n["pointer"].as_str().unwrap().to_owned(),
                n["reason_code"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn defaults(out: &Value) -> Vec<String> {
    out["meta"]["defaults_applied"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|d| d["pointer"].as_str().unwrap().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------- R37, Decision 27

/// AC26: the rate of the interest tax shield of every period repeats the rate given, also in
/// a period where the `zero` treatment applies to a negative EBIT; the shield applied is in
/// `interest_tax_shield` (zero there).
#[test]
fn interest_tax_rate_of_every_period_repeats_the_rate_given() {
    let input = json!({
        "notional_tax_rate": "0.25",
        "negative_ebit": "zero",
        "periods": [
            {"ebit": "-40", "depreciation_and_amortisation": "10", "capital_expenditure": "5",
             "change_in_net_working_capital": "0", "interest_expense": "8", "net_borrowing": "0"},
            {"ebit": "60", "depreciation_and_amortisation": "10", "capital_expenditure": "5",
             "change_in_net_working_capital": "0", "interest_expense": "8", "net_borrowing": "0"}
        ]
    });
    let out = ok("dcf.free_cash_flows", &input);
    let v = &out["value"];
    assert_eq!(v["interest_tax_rate"], "0.25");
    for k in 0..2 {
        assert_eq!(
            v["periods"][k]["interest_tax_rate"],
            "0.25",
            "period {}",
            k + 1
        );
    }
    // Shield applied: 0 under zero with EBIT −40; 0.25 × min(8, 60) = 2 in period 2.
    assert_eq!(v["periods"][0]["interest_tax_shield"], "0");
    assert_eq!(v["periods"][1]["interest_tax_shield"], "2");
}

// ---------------------------------------------------------------- R38, Decision 28

fn linear_decline(from: &str, to: &str) -> Value {
    json!({
        "stages": [{"periods": 2, "projection": "linear_decline", "from_growth": from,
                    "to_growth": to}],
        "base_flow": "100",
        "wacc": "0.1"
    })
}

/// AC27: a rising growth in a `linear_decline` stage is computed as given, with one FM-W021
/// at `/stages/0/to_growth` whose message names the field. Hand computation: g_1 = 0.03 +
/// (0.05 − 0.03) × 1 / 2 = 0.04, g_2 = 0.05; CF_1 = 100 × 1.04 = 104, CF_2 = 104 × 1.05 = 109.2.
#[test]
fn a_rising_linear_decline_is_computed_with_a_warning() {
    let out = ok("dcf.fcff", &linear_decline("0.03", "0.05"));
    let periods = &out["value"]["periods"];
    assert_eq!(periods[0]["growth"], "0.04");
    assert_eq!(periods[1]["growth"], "0.05");
    assert_eq!(periods[0]["flow"], "104");
    assert_eq!(periods[1]["flow"], "109.2");
    assert!(
        warnings(&out).contains(&("FM-W021".to_owned(), Some("/stages/0/to_growth".to_owned())))
    );
    assert_eq!(count_code(&out, "FM-W021"), 1);
    assert!(warning_message(&out, "FM-W021").contains("to_growth"));
    for (from, to) in [("0.04", "0.04"), ("0.05", "0.03")] {
        let out = ok("dcf.fcff", &linear_decline(from, to));
        assert_eq!(count_code(&out, "FM-W021"), 0, "{from} to {to}");
    }
}

// ---------------------------------------------------------------- R39, Decision 29

/// AC28: FM-W007 when the terminal value is negative or its weight leaves 0 to 1, once, for
/// every terminal option; none for a weight inside 0 to 1.
#[test]
fn terminal_value_weight_warning_covers_every_unusual_weight() {
    // A negative given terminal value: FM-W006 and one FM-W007.
    let given = ok(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["100", "110"]}], "wacc": "0.1",
                "terminal": {"given": {"value": "-100"}}}),
    );
    assert_eq!(count_code(&given, "FM-W006"), 1);
    assert_eq!(count_code(&given, "FM-W007"), 1);
    // Negative explicit flows and a positive terminal value: the weight is above 1.
    let above = ok(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["-100", "-50"]}], "wacc": "0.1",
                "terminal": {"given": {"value": "1000"}}}),
    );
    let weight =
        Decimal::from_str(above["value"]["terminal_value_weight"].as_str().unwrap()).unwrap();
    assert!(weight > Decimal::ONE, "{weight}");
    assert_eq!(count_code(&above, "FM-W007"), 1);
    assert!(warnings(&above).contains(&(
        "FM-W007".to_owned(),
        Some("/value/terminal_value_weight".to_owned())
    )));
    // A technique with a negative terminal value: a liquidation whose liabilities exceed the
    // assets, 100 − 300 = −200.
    let liquidation = ok(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["100", "110"]}], "wacc": "0.1",
                "terminal": {"tv.liquidation": {
                    "assets": [{"label": "Plant", "value": "100"}],
                    "liabilities": [{"label": "Payables", "value": "300"}],
                    "liquidation_costs": [], "tax_on_gains": "0", "basis": "enterprise"}}}),
    );
    assert_eq!(liquidation["value"]["terminal"]["terminal_value"], "-200");
    assert_eq!(count_code(&liquidation, "FM-W007"), 1);
    // A weight inside 0 to 1: no warning.
    let usual = ok(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["100", "110"]}], "wacc": "0.1",
                "terminal": {"given": {"value": "1000"}}}),
    );
    assert_eq!(count_code(&usual, "FM-W007"), 0);
}

// ---------------------------------------------------------------- R40, Decision 29

fn gordon_on(flows: Value) -> Value {
    json!({"stages": [{"flows": flows}], "wacc": "0.1",
           "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}}})
}

/// AC29: the implied growth of the last given period is a step with the flows substituted,
/// or a convention that says why it is not defined; FM-W008 is never raised for given flows.
#[test]
fn implied_growth_of_the_last_given_period_is_reported_not_compared() {
    let out = ok("dcf.fcff", &gordon_on(json!(["100", "110"])));
    let s = step(&out, "Implied growth of the last given period").expect("the step");
    assert_eq!(s["value"], "0.1");
    assert_eq!(s["formula"], "110 / 100 − 1");
    assert_eq!(count_code(&out, "FM-W008"), 0);
    assert!(conventions(&out)
        .iter()
        .any(|c| c
            .contains("FM-W008 compares the perpetual growth only with a generated last stage")));

    for (flows, reason) in [
        (json!(["-24", "153"]), "zero or below"),
        (json!(["100"]), "single period"),
    ] {
        let out = ok("dcf.fcff", &gordon_on(flows.clone()));
        assert!(step(&out, "Implied growth of the last given period").is_none());
        assert!(
            conventions(&out).iter().any(|c| c
                .starts_with("implied growth of the last given period not defined")
                && c.contains(reason)),
            "{flows}: {:?}",
            conventions(&out)
        );
        assert_eq!(count_code(&out, "FM-W008"), 0);
    }

    // A generated last stage keeps FM-W008 when its growth differs from the perpetual growth.
    let generated = ok(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["100"]},
                           {"periods": 2, "projection": "constant_growth", "growth": "0.05"}],
                "wacc": "0.1",
                "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}}}),
    );
    assert_eq!(count_code(&generated, "FM-W008"), 1);
    assert!(step(&generated, "Implied growth of the last given period").is_none());
}

// ---------------------------------------------------------------- R41, Decision 30

/// AC30: no discount rate is below the minimum input (FM-E027), its sets naming the forms of
/// the rate, the terminal rate when the terminal value uses one; reported with the other
/// refusals of the input.
#[test]
fn no_discount_rate_is_below_the_minimum_input() {
    let gordon = refused(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["100", "110"]}],
                "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}}}),
    );
    assert_eq!(gordon["code"], "FM-E027");
    assert_eq!(gordon["pointer"], Value::Null);
    assert_eq!(
        gordon["missing_any_of"],
        json!([["/wacc"], ["/wacc_per_period", "/terminal_wacc"]])
    );
    let none = refused("dcf.fcff", &json!({"stages": [{"flows": ["100", "110"]}]}));
    assert_eq!(
        none["missing_any_of"],
        json!([["/wacc"], ["/wacc_per_period"]])
    );
    let equity = refused("dcf.fcfe", &json!({"stages": [{"flows": ["100", "110"]}]}));
    assert_eq!(
        equity["missing_any_of"],
        json!([["/cost_of_equity"], ["/cost_of_equity_per_period"]])
    );
    // With another refusal: both in one report.
    let both = refused(
        "dcf.fcff",
        &json!({"stages": [{"periods": 2, "projection": "constant_growth", "growth": "-1"}],
                "base_flow": "100"}),
    );
    assert!(has_entry(&both, "FM-E027", None), "{both}");
    assert!(
        has_entry(&both, "FM-E001", Some("/stages/0/growth")),
        "{both}"
    );
}

// ---------------------------------------------------------------- R42

fn liquidation() -> Value {
    json!({"tv.liquidation": {
        "assets": [{"label": "Plant", "value": "900"}],
        "liabilities": [{"label": "Payables", "value": "100"}],
        "liquidation_costs": [], "tax_on_gains": "0", "basis": "enterprise"}})
}

fn exit_without_next_flow() -> Value {
    json!({"tv.exit_multiple": {"multiple": "7", "metric": "ebitda", "metric_value": "100"}})
}

/// AC31: a terminal rate only when the terminal value uses it: not required, refused and
/// reported as `null` for a liquidation and an exit multiple without a next flow at the
/// horizon; required for both at N − 0.5.
#[test]
fn terminal_rate_is_required_only_when_used() {
    for terminal in [liquidation(), exit_without_next_flow()] {
        let input = json!({"stages": [{"flows": ["100", "110"]}],
                           "wacc_per_period": ["0.1", "0.09"], "terminal": terminal});
        let out = ok("dcf.fcff", &input);
        let v = &out["value"];
        assert_eq!(v["terminal"]["rate"], Value::Null, "{terminal}");
        assert_eq!(v["terms"]["terminal_rate_given"], Value::Null);
        assert_eq!(v["terms"]["terminal_rate_used"], Value::Null);
        assert_eq!(v["terms"]["terminal_inflation"], Value::Null);

        let mut with_rate = input.clone();
        with_rate["terminal_wacc"] = json!("0.08");
        let report = refused("dcf.fcff", &with_rate);
        assert!(
            has_entry(&report, "FM-E001", Some("/terminal_wacc")),
            "{report}"
        );

        let mut shifted = input.clone();
        shifted["timing"] = json!("mid_period");
        shifted["terminal_discount_time"] = json!("mid_period");
        let report = refused("dcf.fcff", &shifted);
        assert!(
            has_entry(&report, "FM-E001", Some("/terminal_wacc")),
            "{report}"
        );
        shifted["terminal_wacc"] = json!("0.08");
        let out = ok("dcf.fcff", &shifted);
        assert_eq!(out["value"]["terminal"]["rate"], "0.08");
    }
    // One rate with a liquidation at the horizon: the rate is not reported as a terminal rate.
    let one = ok(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["100", "110"]}], "wacc": "0.1", "terminal": liquidation()}),
    );
    assert_eq!(one["value"]["terminal"]["rate"], Value::Null);
}

// ---------------------------------------------------------------- R43

/// AC32 (review B1): the net financial position of `dcf.fcfe` is refused with the other
/// refusals of the input, in one report.
#[test]
fn net_financial_position_of_fcfe_is_validated_in_one_pass() {
    let report = refused(
        "dcf.fcfe",
        &json!({"stages": [{"flows": ["100", "110"]}], "cost_of_equity": "-1",
                "net_financial_position": {"gross_debt": "500", "cash": "80"}}),
    );
    assert!(
        has_entry(&report, "FM-E019", Some("/net_financial_position")),
        "{report}"
    );
    assert!(
        has_entry(&report, "FM-E003", Some("/cost_of_equity")),
        "{report}"
    );
}

/// AC32 (audit F1): a base flow given with a given first stage keeps the horizon, so the
/// count of the rates and the tax fields without lines are checked too.
#[test]
fn misplaced_base_flow_does_not_hide_the_other_checks() {
    let input = json!({"stages": [{"flows": ["10", "20"]}], "base_flow": "5",
                       "wacc_per_period": ["0.1", "0.1", "0.1"], "notional_tax_rate": "0.2",
                       "negative_ebit": "zero"});
    let report = refused("dcf.fcff", &input);
    for (code, pointer) in [
        ("FM-E025", "/base_flow"),
        ("FM-E025", "/wacc_per_period"),
        ("FM-E001", "/notional_tax_rate"),
        ("FM-E001", "/negative_ebit"),
    ] {
        assert!(
            has_entry(&report, code, Some(pointer)),
            "{code} {pointer}: {report}"
        );
    }
}

// ---------------------------------------------------------------- R44

/// AC33 (audit F2): a value of the build-up beyond the decimal range is located at the lines.
#[test]
fn free_cash_flows_beyond_the_range_name_the_lines() {
    let max = "79228162514264337593543950335";
    let report = refused(
        "dcf.free_cash_flows",
        &json!({"periods": [{"ebit": max, "operating_taxes": "0",
                             "depreciation_and_amortisation": max, "capital_expenditure": "0",
                             "change_in_net_working_capital": "0"}]}),
    );
    assert_eq!(report["code"], "FM-E008");
    assert_eq!(report["pointer"], "/periods");
    assert_eq!(report["reason"], "range");
    assert!(!report["expected"].as_array().unwrap().is_empty());
    assert!(report["fix"].is_string());
}

// ---------------------------------------------------------------- R45

fn lines_with(field: &str, value: &str) -> Value {
    let mut line = json!({"ebit": "100", "operating_taxes": "24",
                          "depreciation_and_amortisation": "10", "capital_expenditure": "12",
                          "change_in_net_working_capital": "3", "interest_expense": "5",
                          "net_borrowing": "0"});
    line[field] = json!(value);
    json!({"interest_tax_rate": "0.24", "periods": [line]})
}

/// AC34 (review S2): a negative interest expense is not sent to `other_adjustments`.
#[test]
fn negative_interest_hint_names_the_non_operating_assets() {
    let report = refused("dcf.free_cash_flows", &lines_with("interest_expense", "-5"));
    let message = report["message"].as_str().unwrap();
    assert!(message.contains("from zero up"), "{message}");
    assert!(message.contains("non-operating assets"), "{message}");
    assert!(!message.contains("other_adjustments"), "{message}");
    let capex = refused(
        "dcf.free_cash_flows",
        &lines_with("capital_expenditure", "-5"),
    );
    assert!(capex["message"]
        .as_str()
        .unwrap()
        .contains("other_adjustments"));
}

// ---------------------------------------------------------------- R46

/// AC35 (review S3): every `null` field of `terminal` has its entry.
#[test]
fn null_terminal_fields_have_their_entries() {
    let none = ok(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["100", "110"]}], "wacc": "0.1"}),
    );
    let entries = not_computed(&none);
    for field in [
        "technique_version",
        "rate",
        "discount_time",
        "discount_factor",
        "output",
    ] {
        assert!(
            entries.contains(&(
                format!("/value/terminal/{field}"),
                "not_applicable".to_owned()
            )),
            "none, {field}: {entries:?}"
        );
    }
    let given = ok(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["100", "110"]}], "wacc": "0.1",
                "terminal": {"given": {"value": "500"}}}),
    );
    let entries = not_computed(&given);
    for field in ["technique_version", "output", "rate"] {
        assert!(
            entries.contains(&(
                format!("/value/terminal/{field}"),
                "not_applicable".to_owned()
            )),
            "given, {field}: {entries:?}"
        );
    }
    assert_eq!(entries.len(), 3, "{entries:?}");
    let liquidation = ok(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["100", "110"]}], "wacc": "0.1", "terminal": liquidation()}),
    );
    assert_eq!(
        not_computed(&liquidation),
        [(
            "/value/terminal/rate".to_owned(),
            "not_applicable".to_owned()
        )]
    );
    let gordon = ok("dcf.fcff", &gordon_on(json!(["100", "110"])));
    assert!(not_computed(&gordon).is_empty());
}

/// AC35: a terminal value weight with a zero denominator is `null` and `not_defined`.
#[test]
fn undefined_terminal_value_weight_has_its_entry() {
    let out = ok(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["0", "0"]}], "wacc": "0.1"}),
    );
    assert_eq!(out["value"]["terminal_value_weight"], Value::Null);
    assert!(not_computed(&out).contains(&(
        "/value/terminal_value_weight".to_owned(),
        "not_defined".to_owned()
    )));
}

/// AC35: the FCFE fields of the build-up without the financing lines, each `missing_input`
/// with the interest expense and the net borrowing of every period.
#[test]
fn free_cash_flows_without_financing_list_the_missing_inputs() {
    let line = json!({"ebit": "100", "operating_taxes": "24",
                      "depreciation_and_amortisation": "10", "capital_expenditure": "12",
                      "change_in_net_working_capital": "3"});
    let out = ok(
        "dcf.free_cash_flows",
        &json!({"periods": [line.clone(), line]}),
    );
    let entries = out["diagnostics"]["not_computed"].as_array().unwrap();
    let mut want = vec![
        "/value/free_cash_flows_to_equity".to_owned(),
        "/value/interest_tax_rate".to_owned(),
    ];
    for k in 0..2 {
        for f in [
            "free_cash_flow_to_equity",
            "interest_after_taxes",
            "interest_tax_rate",
            "interest_tax_shield",
        ] {
            want.push(format!("/value/periods/{k}/{f}"));
        }
    }
    let mut got: Vec<String> = entries
        .iter()
        .map(|e| e["pointer"].as_str().unwrap().to_owned())
        .collect();
    got.sort();
    want.sort();
    assert_eq!(got, want);
    let set = json!([[
        "/periods/0/interest_expense",
        "/periods/0/net_borrowing",
        "/periods/1/interest_expense",
        "/periods/1/net_borrowing"
    ]]);
    for e in entries {
        assert_eq!(e["reason_code"], "missing_input");
        assert_eq!(e["missing_any_of"], set);
    }
}

// ---------------------------------------------------------------- R47

/// AC36 (review S9, ADR 0014 G3): an absent bridge list is the documented default `[]`,
/// reported in input order; a list given as `[]` is not a default; the hash is unchanged.
#[test]
fn absent_bridge_lists_are_reported_defaults() {
    let minimal = json!({"stages": [{"flows": ["100", "110"]}], "wacc": "0.1"});
    let out = ok("dcf.fcff", &minimal);
    let got = defaults(&out);
    let tail: Vec<&str> = got.iter().rev().take(4).rev().map(String::as_str).collect();
    assert_eq!(
        tail,
        [
            "/net_financial_position",
            "/non_operating_assets",
            "/debt_like_items",
            "/non_controlling_interests"
        ]
    );
    for d in out["meta"]["defaults_applied"].as_array().unwrap() {
        let list = [
            "/non_operating_assets",
            "/debt_like_items",
            "/non_controlling_interests",
        ];
        if list.contains(&d["pointer"].as_str().unwrap()) {
            assert_eq!(d["value"], json!([]), "{d}");
            assert_eq!(d["reason"], "no item of this kind enters the bridge", "{d}");
        }
    }
    let mut empty = minimal.clone();
    for list in [
        "non_operating_assets",
        "debt_like_items",
        "non_controlling_interests",
    ] {
        empty[list] = json!([]);
    }
    let given = ok("dcf.fcff", &empty);
    assert!(!defaults(&given)
        .iter()
        .any(|p| p.contains("non_") || p.contains("debt_like")));
    assert_eq!(out["meta"]["input_hash"], given["meta"]["input_hash"]);
    assert_eq!(out["value"], given["value"]);

    let equity = ok(
        "dcf.fcfe",
        &json!({"stages": [{"flows": ["100", "110"]}], "cost_of_equity": "0.1"}),
    );
    let got = defaults(&equity);
    let tail: Vec<&str> = got.iter().rev().take(3).rev().map(String::as_str).collect();
    assert_eq!(
        tail,
        [
            "/non_operating_assets",
            "/debt_like_items",
            "/non_controlling_interests"
        ]
    );
}

// ---------------------------------------------------------------- R53

/// One period of build-up lines without `other_adjustments`.
fn lines_without_adjustments(ebit: &str) -> Value {
    json!({"ebit": ebit, "depreciation_and_amortisation": "10", "capital_expenditure": "12",
           "change_in_net_working_capital": "3"})
}

/// AC46 (G3, R53): `other_adjustments` not given is the documented default `[]`, reported once
/// per period of the build-up and per line of a stage, in input order, with no warning; a list
/// given as `[]` is not a default; the value and the hash are those of `[]`.
#[test]
fn absent_other_adjustments_are_reported_defaults() {
    let build_up = json!({"notional_tax_rate": "0.25", "negative_ebit": "zero",
        "periods": [lines_without_adjustments("100"), lines_without_adjustments("120")]});
    let out = ok("dcf.free_cash_flows", &build_up);
    assert_eq!(
        defaults(&out),
        [
            "/periods/0/other_adjustments",
            "/periods/1/other_adjustments"
        ]
    );
    for d in out["meta"]["defaults_applied"].as_array().unwrap() {
        assert_eq!(d["value"], json!([]), "{d}");
        assert_eq!(
            d["reason"],
            "no adjustment, the sum of the adjustments is 0"
        );
    }
    assert!(warnings(&out).is_empty(), "{:?}", warnings(&out));
    // FCFF = 100 − 25 + 10 − 12 − 3 = 70 and 120 − 30 + 10 − 12 − 3 = 85 (hand computation).
    assert_eq!(out["value"]["free_cash_flows_to_firm"], json!(["70", "85"]));
    assert_eq!(out["value"]["periods"][0]["other_adjustments_total"], "0");
    let mut given = build_up.clone();
    for p in given["periods"].as_array_mut().unwrap() {
        p["other_adjustments"] = json!([]);
    }
    let given = ok("dcf.free_cash_flows", &given);
    assert!(defaults(&given).is_empty(), "{:?}", defaults(&given));
    assert_eq!(out["value"], given["value"]);
    assert_eq!(out["meta"]["input_hash"], given["meta"]["input_hash"]);

    let stage = json!({"stages": [{"lines": [lines_without_adjustments("100"),
            lines_without_adjustments("120")]}],
        "notional_tax_rate": "0.25", "negative_ebit": "zero", "wacc": "0.1",
        "terminal": {"none": {}}, "net_financial_position": {"gross_debt": "0", "cash": "0",
            "other_items": []},
        "non_operating_assets": [], "debt_like_items": [], "non_controlling_interests": []});
    let out = ok("dcf.fcff", &stage);
    let got = defaults(&out);
    let at = |p: &str| got.iter().position(|x| x == p);
    let (first, second) = (
        at("/stages/0/lines/0/other_adjustments"),
        at("/stages/0/lines/1/other_adjustments"),
    );
    assert!(first.is_some() && first < second, "{got:?}");
    assert!(!warnings(&out).iter().any(|(_, p)| p
        .as_deref()
        .is_some_and(|p| p.ends_with("other_adjustments"))));
}

/// AC47 (G3, R53): the schema of `other_adjustments` states the default `[]` and how it is
/// reported, in every method that reads the lines.
#[test]
fn other_adjustments_schema_states_the_reported_default() {
    for id in ["dcf.fcff", "dcf.fcfe", "dcf.free_cash_flows"] {
        let schema = input_schema(id).unwrap();
        let field = &def(&schema, "FreeCashFlowLines")["properties"]["other_adjustments"];
        assert_eq!(field["default"], json!([]), "{id}: {field}");
        let d = field["description"].as_str().unwrap();
        assert!(d.contains("`meta.defaults_applied`"), "{id}: {d}");
    }
}

// ---------------------------------------------------------------- R54

/// AC48 (G3, R54): the `other_items` of a net financial position not given are the documented
/// default `[]`, reported with no warning: in `dcf.fcff` and in a reclassified year of
/// `statements.reorganise`, the two methods that read the type; a list given as `[]` is not a
/// default; the value and the hash are those of `[]`.
#[test]
fn absent_other_items_of_the_net_financial_position_are_reported_defaults() {
    let base = json!({"stages": [{"flows": ["100", "110"]}], "wacc": "0.1",
        "net_financial_position": {"gross_debt": "50", "cash": "20"}});
    let out = ok("dcf.fcff", &base);
    let entry = out["meta"]["defaults_applied"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["pointer"] == "/net_financial_position/other_items")
        .unwrap_or_else(|| panic!("{}", out["meta"]["defaults_applied"]));
    assert_eq!(entry["value"], json!([]));
    assert_eq!(
        entry["reason"],
        "no other items of the net financial position given: none, the net financial position \
         is gross debt less cash"
    );
    let got = defaults(&out);
    let at = |p: &str| got.iter().position(|x| x == p).unwrap();
    assert!(
        at("/net_financial_position/other_items") < at("/non_operating_assets"),
        "{got:?}"
    );
    assert!(!warnings(&out)
        .iter()
        .any(|(c, _)| c == "FM-W012" || c == "FM-W013"));
    // 50 − 20 = 30 (hand computation).
    assert_eq!(out["value"]["bridge"]["net_financial_position"], "30");
    let mut given = base.clone();
    given["net_financial_position"]["other_items"] = json!([]);
    let given = ok("dcf.fcff", &given);
    assert!(!defaults(&given).iter().any(|p| p.ends_with("other_items")));
    assert_eq!(out["value"], given["value"]);
    assert_eq!(out["meta"]["input_hash"], given["meta"]["input_hash"]);

    let year = |position: Value| {
        json!({"years": [{"label": "2024", "date": "2024-12-31", "reclassified": {
            "balance_sheet": {"net_financial_position": {"position": position}}}}]})
    };
    let pointer = "/years/0/reclassified/balance_sheet/net_financial_position/position/other_items";
    let out = ok(
        "statements.reorganise",
        &year(json!({"gross_debt": "1000", "cash": "240"})),
    );
    assert!(
        defaults(&out).contains(&pointer.to_owned()),
        "{:?}",
        defaults(&out)
    );
    assert!(!warnings(&out).iter().any(|(c, _)| c == "FM-W013"));
    let given = ok(
        "statements.reorganise",
        &year(json!({"gross_debt": "1000", "cash": "240", "other_items": []})),
    );
    assert!(!defaults(&given).contains(&pointer.to_owned()));
    assert_eq!(out["value"], given["value"]);
    assert_eq!(out["meta"]["input_hash"], given["meta"]["input_hash"]);
}

/// AC49 (R54, review of #539): the description of `other_items` states the reported default,
/// never "Default: none", in every schema that carries the type.
#[test]
fn other_items_schema_states_the_reported_default() {
    for id in ["dcf.fcff", "dcf.fcfe", "statements.reorganise"] {
        let mut schemas = vec![input_schema(id).unwrap()];
        if id == "statements.reorganise" {
            schemas.push(output_schema(id).unwrap());
        }
        for schema in schemas {
            let field = &def(&schema, "NetFinancialPosition")["properties"]["other_items"];
            let d = field["description"].as_str().unwrap();
            assert!(!d.contains("Default: none"), "{id}: {d}");
            assert!(d.contains("`meta.defaults_applied`"), "{id}: {d}");
            assert_eq!(field["default"], json!([]), "{id}: {field}");
        }
    }
}

// ---------------------------------------------------------------- R48, R50, R52

/// The definition `name` of the `$defs` of a schema.
fn def<'a>(schema: &'a Value, name: &str) -> &'a Value {
    &schema["$defs"][name]
}

/// The values of an enumeration schema: `enum`, or `oneOf` of `const` each with a
/// description; panics when a value has no description.
fn enum_values(schema: &Value) -> Vec<String> {
    if let Some(values) = schema["enum"].as_array() {
        assert!(schema["description"].is_string(), "{schema}");
        return values
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
    }
    schema["oneOf"]
        .as_array()
        .unwrap_or_else(|| panic!("not an enumeration: {schema}"))
        .iter()
        .map(|v| {
            assert!(
                v["description"].is_string(),
                "value without a description: {v}"
            );
            v["const"].as_str().unwrap().to_owned()
        })
        .collect()
}

/// The schema a property refers to, through `$ref`, `anyOf` with null, or inline.
fn resolve<'a>(schema: &'a Value, property: &'a Value) -> &'a Value {
    if let Some(r) = property["$ref"].as_str() {
        return def(schema, r.trim_start_matches("#/$defs/"));
    }
    if let Some(any) = property["anyOf"].as_array() {
        for p in any {
            if p["type"] != "null" {
                return resolve(schema, p);
            }
        }
    }
    property
}

/// AC37: `terminal.technique` and `acquisition.solver` are documented enumerations, and every
/// branch of `terminal.output` requires its constant discriminant `technique`.
#[test]
fn terminal_technique_and_solver_are_enumerations() {
    for id in ["dcf.fcff", "dcf.fcfe"] {
        let schema = output_schema(id).unwrap();
        let terminal = def(&schema, "TerminalOutput");
        let technique = resolve(&schema, &terminal["properties"]["technique"]);
        let values = enum_values(technique);
        assert_eq!(
            values,
            [
                "tv.gordon",
                "tv.h_model",
                "tv.value_driver",
                "tv.exit_multiple",
                "tv.limited_horizon",
                "tv.normalised_income",
                "tv.liquidation",
                "given",
                "none"
            ],
            "{id}"
        );
        let output = resolve(&schema, &terminal["properties"]["output"]);
        let branches = output["oneOf"]
            .as_array()
            .unwrap_or_else(|| panic!("{output}"));
        assert_eq!(branches.len(), 7);
        for b in branches {
            // The branch states the discriminant beside the `$ref` of the technique's output.
            let required: Vec<&str> = b["required"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r.as_str().unwrap())
                .collect();
            assert!(required.contains(&"technique"), "{b}");
            assert!(b["properties"]["technique"]["const"].is_string(), "{b}");
        }
        let acquisition = def(&schema, "Acquisition");
        let solver = resolve(&schema, &acquisition["properties"]["solver"]);
        assert_eq!(
            enum_values(solver),
            ["newton", "bisection", "grid_exact_root"]
        );
    }
}

/// SPEC-0002 R14, AC12: the solver of `tvm.irr`, `tvm.xirr`, `dcf.fcff` and `dcf.fcfe` is one
/// documented enumeration, the same definition in the four output schemas; an exact grid root
/// is `grid_exact_root` in the output and in the explain step of the rate.
#[test]
fn irr_solver_is_one_enumeration_in_four_methods() {
    let solver_of = |id: &str| {
        let schema = output_schema(id).unwrap();
        let property = if id.starts_with("dcf.") {
            def(&schema, "Acquisition")["properties"]["solver"].clone()
        } else {
            schema["properties"]["solver"].clone()
        };
        resolve(&schema, &property).clone()
    };
    let shared = solver_of("dcf.fcff");
    assert_eq!(
        enum_values(&shared),
        ["newton", "bisection", "grid_exact_root"]
    );
    for id in ["dcf.fcfe", "tvm.irr", "tvm.xirr"] {
        assert_eq!(solver_of(id), shared, "{id}");
    }
    let out = ok("tvm.irr", &json!({"cash_flows": ["-1", "2"]}));
    assert_eq!(out["value"]["solver"], "grid_exact_root");
    let rate = step(&out, "Internal rate of return").unwrap();
    assert_eq!(rate["formula"], "grid_exact_root, 0 iterations");
}

/// Every `description` of a schema, with its path.
fn descriptions(v: &Value, path: &str, out: &mut Vec<(String, String)>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                if k == "description" {
                    if let Some(d) = x.as_str() {
                        out.push((path.to_owned(), d.to_owned()));
                    }
                } else {
                    descriptions(x, &format!("{path}/{k}"), out);
                }
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                descriptions(x, &format!("{path}/{i}"), out);
            }
        }
        _ => {}
    }
}

/// AC39 (review S7, S8): no description states a method version; the projection of a stage
/// has no schema default; no field of the DCF says "Default: none", the type of the net
/// financial position shared with `statements.reorganise` included (R54).
#[test]
fn schema_descriptions_state_no_version() {
    for id in ["dcf.fcff", "dcf.fcfe", "dcf.free_cash_flows"] {
        for schema in [input_schema(id).unwrap(), output_schema(id).unwrap()] {
            let mut all = Vec::new();
            descriptions(&schema, "", &mut all);
            for (path, d) in all {
                let lower = d.to_lowercase();
                let versioned = lower
                    .match_indices("version ")
                    .any(|(i, _)| lower[i + 8..].starts_with(|c: char| c.is_ascii_digit()));
                assert!(!versioned, "{id} {path}: {d}");
                assert!(!d.contains("Default: none"), "{id} {path}: {d}");
            }
        }
    }
    for id in ["dcf.fcff", "dcf.fcfe"] {
        let schema = input_schema(id).unwrap();
        let projection = &def(&schema, "Stage")["properties"]["projection"];
        assert!(projection.get("default").is_none(), "{id}: {projection}");
    }
}

/// AC41 (review nit, R52): the financing lines say that `dcf.fcff` refuses them.
#[test]
fn financing_lines_state_the_refusal_of_fcff() {
    for id in ["dcf.fcff", "dcf.fcfe", "dcf.free_cash_flows"] {
        let schema = input_schema(id).unwrap();
        let lines = def(&schema, "FreeCashFlowLines");
        for field in ["interest_expense", "net_borrowing"] {
            let d = lines["properties"][field]["description"].as_str().unwrap();
            assert!(
                d.contains("dcf.fcff") && d.contains("refuse"),
                "{id} {field}: {d}"
            );
            assert!(d.contains("dcf.fcfe"), "{id} {field}: {d}");
        }
    }
}

// ---------------------------------------------------------------- R49

/// AC38 (review S12): the convention of the acquisition names the rate field given.
#[test]
fn acquisition_convention_names_the_rate_field_given() {
    let fcff = ok(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["100", "110"]}], "wacc_per_period": ["0.1", "0.1"],
                "entry_price": "150", "entry_price_basis": "enterprise"}),
    );
    assert!(conventions(&fcff)
        .iter()
        .any(|c| c.starts_with("IRR of the acquisition")
            && c.contains("analysis.goal_seek on /wacc_per_period")));
    let fcfe = ok(
        "dcf.fcfe",
        &json!({"stages": [{"flows": ["100", "110"]}],
                "cost_of_equity_per_period": ["0.1", "0.1"], "entry_price": "150"}),
    );
    assert!(conventions(&fcfe)
        .iter()
        .any(|c| c.starts_with("IRR of the acquisition")
            && c.contains("analysis.goal_seek on /cost_of_equity_per_period")));
}

// ---------------------------------------------------------------- versions

/// AC42: the three versions move by one; `dcf.fcff` moves once more by Decision 33 (AC50),
/// `dcf.fcfe` and `dcf.free_cash_flows` once more by Decision 34 (AC51); `dcf.fcff` and
/// `dcf.fcfe` once more by SPEC-0016 R42 (the IRR of the acquisition on the NPV of the totals
/// rule) and once more by the amendment of 2026-12-26 (issue #561, AC53).
#[test]
fn versions_of_the_promotion() {
    assert_eq!(method("dcf.fcff").unwrap().version, "9");
    assert_eq!(method("dcf.fcfe").unwrap().version, "7");
    assert_eq!(method("dcf.free_cash_flows").unwrap().version, "5");
}

// ---------------------------------------------------------------- mutants of the advisory run
//
// Run 51466951512 of pull request #541: one test per missed mutant, each on its boundary.
// Every expected value is derived by hand in the comment beside it, from the rule of the spec.

/// The entry of `code` at `pointer` of an error report.
fn entry<'a>(report: &'a Value, code: &str, pointer: &str) -> &'a Value {
    report["errors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["code"] == code && e["pointer"] == pointer)
        .unwrap_or_else(|| panic!("no {code} at {pointer}: {report}"))
}

/// R25, R27: an amount of exactly zero is "zero or more" for an asset and for a claim; the
/// equity value is the enterprise value, 110 / 1.1 = 100, less nothing.
#[test]
fn bridge_lines_of_exactly_zero_are_accepted() {
    let claim = json!([{"label": "Nil claim", "value": "0", "measurement_basis": "book_value"}]);
    let out = ok(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["110"]}], "wacc": "0.1",
                "net_financial_position": {"gross_debt": "0", "cash": "0", "other_items": []},
                "non_operating_assets": [{"label": "Nil asset", "value": "0"}],
                "debt_like_items": claim, "non_controlling_interests": claim}),
    );
    assert_eq!(out["value"]["equity_value"], "100");
}

/// R47: the canonical input that `meta.input_hash` covers writes a bridge list given with items
/// and leaves out a list absent or empty, so an absent list and `[]` hash as in version 5.
#[test]
fn canonical_input_leaves_out_only_the_empty_bridge_lists() {
    use fairmark_core::dcf::DcfFcffInput;
    use fairmark_core::Method;
    let canonical = |input: Value| {
        let mut typed: DcfFcffInput = serde_json::from_value(input).unwrap();
        fairmark_core::dcf::Fcff::run_typed(&mut typed).unwrap();
        serde_json::to_value(&typed).unwrap()
    };
    let minimal = json!({"stages": [{"flows": ["110"]}], "wacc": "0.1"});
    for input in [minimal.clone(), {
        let mut empty = minimal.clone();
        empty["non_operating_assets"] = json!([]);
        empty
    }] {
        let c = canonical(input);
        for list in [
            "non_operating_assets",
            "debt_like_items",
            "non_controlling_interests",
        ] {
            assert!(c.get(list).is_none(), "{list}: {c}");
        }
    }
    let mut given = minimal;
    given["non_operating_assets"] = json!([{"label": "Land", "value": "5"}]);
    assert_eq!(
        canonical(given)["non_operating_assets"],
        json!([{"label": "Land", "value": "5"}])
    );
}

/// SPEC-0015 D27: a value beyond the decimal range in the equity bridge names the claims given
/// and never the net financial position, which `dcf.fcff` does not have here. Hand
/// computation: 110 / 1.1 = 100; 100 − 0 − M fits, 100 − M − M is below −M (M the largest
/// decimal, 79228162514264337593543950335).
#[test]
fn bridge_beyond_the_range_names_only_the_lines_given() {
    let max = "79228162514264337593543950335";
    let claim = json!([{"label": "Large claim", "value": max, "measurement_basis": "book_value"}]);
    let report = refused(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["110"]}], "wacc": "0.1",
                "debt_like_items": claim, "non_controlling_interests": claim}),
    );
    assert_eq!(report["code"], "FM-E008", "{report}");
    let named = report.to_string();
    assert!(named.contains("/debt_like_items"), "{report}");
    assert!(named.contains("/non_controlling_interests"), "{report}");
    assert!(!named.contains("/net_financial_position"), "{report}");
}

/// R26: an equity value of exactly zero is not negative: no `FM-W011`. Hand computation:
/// 110 / 1.1 = 100 of enterprise value, less a net financial position of 100 − 0 = 100.
#[test]
fn equity_value_of_exactly_zero_raises_no_warning() {
    let out = ok(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["110"]}], "wacc": "0.1",
                "net_financial_position": {"gross_debt": "100", "cash": "0", "other_items": []}}),
    );
    assert_eq!(out["value"]["equity_value"], "0");
    assert_eq!(count_code(&out, "FM-W011"), 0, "{:?}", warnings(&out));
}

/// R43: a base flow given with a `given` first stage names the projection only when the
/// analyst gave it; a projection left to its default is read, never named.
#[test]
fn misplaced_base_flow_names_the_projection_only_when_given() {
    let input = |stage: Value| json!({"stages": [stage], "base_flow": "5", "wacc": "0.1"});
    let defaulted = refused("dcf.fcff", &input(json!({"flows": ["10", "20"]})));
    let e = entry(&defaulted, "FM-E025", "/base_flow");
    assert!(!e.to_string().contains("/stages/0/projection\""), "{e}");
    assert!(
        !e["pointers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p == "/stages/0/projection"),
        "{e}"
    );
    let explicit = refused(
        "dcf.fcff",
        &input(json!({"projection": "given", "flows": ["10", "20"]})),
    );
    let e = entry(&explicit, "FM-E025", "/base_flow");
    assert_eq!(
        e["pointers"],
        json!(["/base_flow", "/stages/0/projection"]),
        "{e}"
    );
}

/// R10: growth applied to a flow of exactly zero is not growth on a negative flow: no
/// `FM-W003`. Hand computation: 0 × 1.05 = 0 in period 2.
#[test]
fn growth_on_a_zero_flow_raises_no_warning() {
    let out = ok(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["0"]},
                           {"periods": 1, "projection": "constant_growth", "growth": "0.05"}],
                "wacc": "0.1"}),
    );
    assert_eq!(count_code(&out, "FM-W003"), 0, "{:?}", warnings(&out));
    assert_eq!(out["value"]["periods"][1]["flow"], "0");
}

/// Decision 30: the report of a DCF without a discount rate names its method.
#[test]
fn no_discount_rate_names_the_method() {
    for (id, field) in [("dcf.fcff", "/wacc"), ("dcf.fcfe", "/cost_of_equity")] {
        let report = refused(id, &json!({"stages": [{"flows": ["100", "110"]}]}));
        let message = report["message"].as_str().unwrap();
        assert!(
            message.starts_with(&format!("below the minimum input of `{id}`:")),
            "{message}"
        );
        assert!(message.contains(field), "{message}");
    }
}

/// Decision 29 on its boundaries, with a given terminal value at N = 1 and a WACC of 10%:
/// flows 110 and a value of 0 give a weight of 0 / 100 = 0; flows 0 and a value of 110 give
/// 100 / 100 = 1; neither raises `FM-W007`, nor does a given value of exactly 0 raise
/// `FM-W006`. Flows −220 and a value of 110 give 100 / (−200 + 100) = −1: one `FM-W007`.
#[test]
fn terminal_value_weight_boundaries() {
    let dcf = |flow: &str, value: &str| {
        ok(
            "dcf.fcff",
            &json!({"stages": [{"flows": [flow]}], "wacc": "0.1",
                    "terminal": {"given": {"value": value}}}),
        )
    };
    let zero = dcf("110", "0");
    assert_eq!(zero["value"]["terminal_value_weight"], "0");
    assert_eq!(count_code(&zero, "FM-W007"), 0, "{:?}", warnings(&zero));
    assert_eq!(count_code(&zero, "FM-W006"), 0, "{:?}", warnings(&zero));
    let one = dcf("0", "110");
    assert_eq!(one["value"]["terminal_value_weight"], "1");
    assert_eq!(count_code(&one, "FM-W007"), 0, "{:?}", warnings(&one));
    let negative = dcf("-220", "110");
    assert_eq!(negative["value"]["terminal_value_weight"], "-1");
    assert_eq!(
        count_code(&negative, "FM-W007"),
        1,
        "{:?}",
        warnings(&negative)
    );
}

/// R2: one adjustment is its own step; only two or more get a sum step.
#[test]
fn adjustments_are_summed_only_when_more_than_one() {
    let period = |adjustments: Value| {
        let mut l = lines_without_adjustments("100");
        l["other_adjustments"] = adjustments;
        ok(
            "dcf.free_cash_flows",
            &json!({"notional_tax_rate": "0.25", "negative_ebit": "zero", "periods": [l]}),
        )
    };
    let one = period(json!([{"label": "Disposal", "value": "7"}]));
    assert!(step(&one, "Adjustment, period 1: Disposal").is_some());
    assert!(step(&one, "Adjustments, period 1").is_none());
    let two = period(json!([{"label": "Disposal", "value": "7"},
                            {"label": "Provision", "value": "-2"}]));
    // 7 + (−2) = 5 (hand computation).
    assert_eq!(step(&two, "Adjustments, period 1").unwrap()["value"], "5");
}

/// Decision 22 on its boundary: an EBIT of exactly zero is not negative, so the shield is the
/// limited one, 0.25 × min(10, max(0, 0)) = 0, not the shield of a negative EBIT.
#[test]
fn shield_on_an_ebit_of_exactly_zero_is_the_limited_one() {
    let mut l = lines_without_adjustments("0");
    l["interest_expense"] = json!("10");
    l["net_borrowing"] = json!("0");
    let out = ok(
        "dcf.free_cash_flows",
        &json!({"notional_tax_rate": "0.25", "negative_ebit": "zero", "periods": [l]}),
    );
    let s = step(&out, "Interest tax shield, period 1").unwrap();
    assert_eq!(s["value"], "0");
    let formula = s["formula"].as_str().unwrap();
    assert!(
        formula.starts_with("0.25 × min(10, max(0, 0))"),
        "{formula}"
    );
    assert!(!formula.contains("negative"), "{formula}");
}

/// R42, Decision 16: with mid-period timing the terminal rate is used for the half-period
/// shift only when the terminal value is discounted at N − 0.5; discounted at the horizon N, a
/// given value takes none, so `wacc_per_period` without `terminal_wacc` is valued.
#[test]
fn mid_period_timing_at_the_horizon_takes_no_terminal_rate() {
    let out = ok(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["110"]}], "wacc_per_period": ["0.1"],
                "timing": "mid_period", "terminal_discount_time": "horizon",
                "terminal": {"given": {"value": "110"}}}),
    );
    assert_eq!(out["value"]["terminal"]["rate"], Value::Null);
}

/// R42 (final review of #539): a terminal rate given alone. Not used by the terminal value, it
/// is refused with the fix "remove"; used, the fix offers the two forms that are accepted.
/// Following each fix (and the set of `FM-E027` that names the rate) gives an accepted input.
#[test]
fn terminal_rate_given_alone_has_a_fix_that_is_accepted() {
    let flows = json!([{"flows": ["100", "110"]}]);
    let unused = refused(
        "dcf.fcff",
        &json!({"stages": flows, "terminal_wacc": "0.1"}),
    );
    let e = entry(&unused, "FM-E001", "/terminal_wacc");
    assert_eq!(e["fix"], "remove `/terminal_wacc`", "{e}");
    assert!(
        e["message"].as_str().unwrap().contains("is not used"),
        "{e}"
    );
    assert!(has_entry(&unused, "FM-E027", None), "{unused}");
    ok("dcf.fcff", &json!({"stages": flows, "wacc": "0.1"}));

    let gordon = json!({"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}});
    let used = refused(
        "dcf.fcff",
        &json!({"stages": flows, "terminal": gordon, "terminal_wacc": "0.1"}),
    );
    let e = entry(&used, "FM-E001", "/terminal_wacc");
    assert_eq!(
        e["fix"],
        "give `/wacc_per_period` too, or replace `/terminal_wacc` with one value in `/wacc`",
        "{e}"
    );
    ok(
        "dcf.fcff",
        &json!({"stages": flows, "terminal": gordon, "terminal_wacc": "0.1",
                "wacc_per_period": ["0.1", "0.1"]}),
    );
    ok(
        "dcf.fcff",
        &json!({"stages": flows, "terminal": gordon, "wacc": "0.1"}),
    );
}

// ---------------------------------------------------------------- Decision 33

/// AC50 (R55): the net financial position of `dcf.fcff` is one exact sum rounded once. Gross
/// debt 10^19, cash 0 and two other items of −0.0000000004 sum exactly to
/// 9999999999999999999.9999999992 (29 significant digits), which rounds once, half to even, to
/// 9999999999999999999.999999999 (9 decimal places, the most a 96-bit mantissa holds here).
/// Computed independently with Python `decimal` at 60 digits of precision; the same script
/// gives 10000000000000000000 for the sum rounded after each addition, the value of version 6.
/// The value of operations is 110 / 1.1 = 100, so the equity value is
/// 100 − 9999999999999999999.999999999 = −9999999999999999899.999999999.
#[test]
fn the_net_financial_position_is_one_exact_sum() {
    let out = ok(
        "dcf.fcff",
        &json!({
            "stages": [{"flows": ["110"]}],
            "wacc": "0.1",
            "net_financial_position": {
                "gross_debt": "10000000000000000000",
                "cash": "0",
                "other_items": [
                    {"name": "derivative assets", "amount": "-0.0000000004"},
                    {"name": "other financial assets", "amount": "-0.0000000004"}
                ]
            }
        }),
    );
    let value = &out["value"];
    assert_eq!(value["value_of_operations"], "100");
    assert_eq!(
        value["bridge"]["net_financial_position"],
        "9999999999999999999.999999999"
    );
    assert_eq!(value["equity_value"], "-9999999999999999899.999999999");
    // Version 9 since issue #561 (AC53), with the same value.
    assert_eq!(out["meta"]["method_version"], "9");
    // Constitution II (code review C3 of issue #552): the convention states that the net
    // financial position is one exact sum rounded once, with the rounding of the exact fraction.
    let rounding = "each result is computed exactly and rounded once to a decimal (at most 28 \
                    decimal places, 96-bit mantissa), a tie to the even last digit";
    assert!(
        conventions(&out)
            .iter()
            .any(|c| c.starts_with("totals rule:")
                && c.contains("the net financial position")
                && c.contains("the equity value")
                && c.ends_with(rounding)),
        "{:?}",
        conventions(&out)
    );
}

// ---------------------------------------------------------------- the totals rule (AC51, AC52)
//
// Decision 34: every total the explain shows line by line is the exact sum of the values on its
// lines, rounded once. Expected values computed independently with Python `decimal` at 60
// digits, rounded once half to even to the largest number of decimal places, at most 28, whose
// mantissa fits 96 bits.

/// AC51, reproducer A of the audit of issue #552: 100 − (7.14826E-23 − 6.04660E-23) −
/// 47.1460073663 = 52.8539926336999999999999889834 exactly, which rounds once to
/// 52.853992633699999999999988983 (27 decimal places). Version 7 before the rule rounded
/// 100 − 1.10166E-23 first, to 99.99999999999999999999998898, and gave
/// 52.85399263369999999999998898.
#[test]
fn the_equity_bridge_is_one_exact_sum() {
    let out = ok(
        "dcf.fcff",
        &json!({
            "stages": [{"flows": ["110"]}],
            "wacc": "0.1",
            "net_financial_position": {
                "gross_debt": "7.14826E-23", "cash": "6.04660E-23", "other_items": []
            },
            "debt_like_items": [
                {"label": "d0", "value": "47.1460073663", "measurement_basis": "book_value"}
            ]
        }),
    );
    let value = &out["value"];
    assert_eq!(
        value["bridge"]["net_financial_position"],
        "0.0000000000000000000000110166"
    );
    assert_eq!(value["equity_value"], "52.853992633699999999999988983");
    let equity = step(&out, "Equity value").unwrap();
    assert_eq!(
        equity["formula"],
        "100 − 0.0000000000000000000000110166 − 47.1460073663 − 0"
    );
}

/// AC51, reproducer B of the audit of issue #552: a net financial position of
/// −79228162514264337593543950300 (net cash) and one debt-like item of 1000 give
/// 100 + 79228162514264337593543950300 − 1000 = 79228162514264337593543949400, within the
/// decimal range: no partial difference is formed, so no `FM-E008`. The formula writes the
/// negative net financial position between parentheses after the minus.
#[test]
fn an_equity_value_that_fits_is_never_refused_for_a_partial_sum() {
    let out = ok(
        "dcf.fcff",
        &json!({
            "stages": [{"flows": ["110"]}],
            "wacc": "0.1",
            "net_financial_position": {
                "gross_debt": "0", "cash": "79228162514264337593543950300", "other_items": []
            },
            "debt_like_items": [
                {"label": "d0", "value": "1000", "measurement_basis": "book_value"}
            ]
        }),
    );
    assert_eq!(
        out["value"]["equity_value"],
        "79228162514264337593543949400"
    );
    assert_eq!(
        step(&out, "Equity value").unwrap()["formula"],
        "100 − (-79228162514264337593543950300) − 1000 − 0"
    );
}

/// AC51 on the equity basis: 100 + 9999999999999999999999999900 is 10^28, then 10^28 − 0.4 −
/// 0.4 = 9999999999999999999999999999.2 exactly, which rounds once to
/// 9999999999999999999999999999; subtracting one claim at a time rounded 10^28 − 0.4 back to
/// 10^28 twice and gave 10000000000000000000000000000. The step before the claims is the same
/// total as the enterprise value of `dcf.fcff`, so the two methods agree to the last digit.
/// `dcf.fcfe` is version 5.
#[test]
fn the_equity_value_of_fcfe_is_one_exact_sum() {
    let claim =
        |label: &str| json!([{"label": label, "value": "0.4", "measurement_basis": "book_value"}]);
    let out = ok(
        "dcf.fcfe",
        &json!({
            "stages": [{"flows": ["110"]}],
            "cost_of_equity": "0.1",
            "non_operating_assets": [{"label": "a0", "value": "9999999999999999999999999900"}],
            "debt_like_items": claim("d0"),
            "non_controlling_interests": claim("n0")
        }),
    );
    assert_eq!(out["value"]["equity_value"], "9999999999999999999999999999");
    assert_eq!(
        step(&out, GROSS_EQUITY).unwrap()["value"],
        "10000000000000000000000000000"
    );
    assert_eq!(
        step(&out, "Equity value").unwrap()["formula"],
        "10000000000000000000000000000 − 0.4 − 0.4"
    );
    // Version 7 since issue #561 (AC53), with the same value.
    assert_eq!(out["meta"]["method_version"], "7");
    assert!(conventions(&out)
        .iter()
        .any(|c| c.starts_with("totals rule:") && c.contains("the equity value")));
}

/// The step of `dcf.fcfe` before the claims: the present value of the explicit FCFE and the
/// terminal value, plus the non-operating assets.
const GROSS_EQUITY: &str =
    "Present value of the explicit FCFE and the terminal value, plus non-operating assets";

/// Numerical audit N2 (second round) of pull request #555: the total of the non-operating
/// assets is a step of its own, like "Debt-like items, total", so it is not only an operand of
/// the next step. 1.5 + 0.25 + 1.75 = 3.5 (by hand); one flow of 110 at 10% is 100 today,
/// so the enterprise value of `dcf.fcff` and the step before the claims of `dcf.fcfe` are 103.5.
/// Without assets there is no total step, as for the claims.
#[test]
fn n2_the_non_operating_assets_total_is_a_step() {
    let assets = json!([
        {"label": "a0", "value": "1.5"},
        {"label": "a1", "value": "0.25"},
        {"label": "a2", "value": "1.75"}
    ]);
    let cases = [
        (
            "dcf.fcff",
            json!({"stages": [{"flows": ["110"]}], "wacc": "0.1",
                   "non_operating_assets": assets}),
            "Enterprise value",
        ),
        (
            "dcf.fcfe",
            json!({"stages": [{"flows": ["110"]}], "cost_of_equity": "0.1",
                   "non_operating_assets": assets}),
            GROSS_EQUITY,
        ),
    ];
    for (id, input, next) in cases {
        let out = ok(id, &input);
        let total = step(&out, "Non-operating assets, total")
            .unwrap_or_else(|| panic!("{id}: no total step"));
        assert_eq!(total["formula"], "1.5 + 0.25 + 1.75", "{id}");
        assert_eq!(total["value"], "3.5", "{id}");
        assert_eq!(
            out["value"]["bridge"]["non_operating_assets_total"], "3.5",
            "{id}"
        );
        let next = step(&out, next).unwrap();
        assert_eq!(next["formula"], "100 + 3.5", "{id}");
        assert_eq!(next["value"], "103.5", "{id}");
        let mut without = input.clone();
        without
            .as_object_mut()
            .unwrap()
            .remove("non_operating_assets");
        let out = ok(id, &without);
        assert!(step(&out, "Non-operating assets, total").is_none(), "{id}");
    }
}

/// AC52: the FCFF of a period is ebit − taxes + D&A − capex − ΔNWC + adjustments in one
/// exact sum. 10^28 + 0.4 − 0.4 = 10^28 exactly; adding one line at a time rounded 10^28 + 0.4 to
/// 10^28 and gave 9999999999999999999999999999.6. At the largest decimal, 2^96 − 1 + 1 − 1 fits
/// and is no longer refused with `FM-E008`.
#[test]
fn the_fcff_of_a_period_is_one_exact_sum() {
    let period = |ebit: &str, da: &str| {
        json!({"periods": [{"ebit": ebit, "operating_taxes": "0",
                            "depreciation_and_amortisation": da, "capital_expenditure": da,
                            "change_in_net_working_capital": "0"}]})
    };
    let out = ok(
        "dcf.free_cash_flows",
        &period("10000000000000000000000000000", "0.4"),
    );
    assert_eq!(
        out["value"]["periods"][0]["free_cash_flow_to_firm"],
        "10000000000000000000000000000"
    );
    assert_eq!(out["meta"]["method_version"], "5");
    assert!(conventions(&out)
        .iter()
        .any(|c| c.starts_with("totals rule:") && c.contains("the FCFF of each period")));
    let max = ok(
        "dcf.free_cash_flows",
        &period("79228162514264337593543950335", "1"),
    );
    assert_eq!(
        max["value"]["periods"][0]["free_cash_flow_to_firm"],
        "79228162514264337593543950335"
    );
}
