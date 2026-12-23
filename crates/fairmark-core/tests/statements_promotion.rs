//! `statements.reorganise` version 4, amendment L of SPEC-0005 (issue #543): the findings of the
//! promotion review and audit. Unit tests of AC48 (R51), AC51 (R54), AC53 (R56) and AC55 (R59)
//! through the registry; the golden cases of AC49, AC50, AC52 and AC54 are in
//! `tests/golden/statements.reorganise/`.

use std::path::Path;

use serde_json::{json, Value};

const METHOD: &str = "statements.reorganise";

fn run(input: &Value) -> Value {
    fairmark_core::run(METHOD, &input.to_string()).unwrap_or_else(|e| panic!("{e}"))
}

/// The error report of a refused input.
fn refused(input: &Value) -> Value {
    match fairmark_core::run(METHOD, &input.to_string()) {
        Ok(out) => panic!("accepted: {out}"),
        Err(e) => serde_json::to_value(e.to_report()).unwrap(),
    }
}

/// The input of a golden case of this method.
fn golden_input(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden/statements.reorganise")
        .join(format!("{name}.yaml"));
    let case: Value = serde_norway::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    case["input"].clone()
}

fn conventions(out: &Value) -> Vec<String> {
    out["explain"]["conventions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_owned())
        .collect()
}

/// The conventions of R51, in order: each ends with "(D1)", "(D1); give it to have total
/// assets checked", "(D2)" or "(M2)".
fn r51_conventions(out: &Value) -> Vec<String> {
    conventions(out)
        .into_iter()
        .filter(|c| {
            c.ends_with("(D2)")
                || c.ends_with("(M2)")
                || c.ends_with("(D1); give it to have total assets checked")
        })
        .collect()
}

fn defaults(out: &Value) -> Vec<String> {
    out["meta"]["defaults_applied"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["pointer"].as_str().unwrap().to_owned())
        .collect()
}

fn status(out: &Value, id: &str) -> Value {
    out["diagnostics"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id && c["pointer"] == "/value/years/0")
        .map_or(Value::Null, |c| c["status"].clone())
}

const BS: &str = "/years/0/statutory/balance_sheet";

/// The company of the methodology page: one statutory year, B.III non-operating, shareholder
/// loans financial debt, every item of R51 given.
fn example_company() -> Value {
    json!({"years": [{"label": "2024", "date": "2024-12-31", "statutory": {"balance_sheet": {
        "subscribed_capital_unpaid": "0",
        "intangible_assets": {"total": "120000"}, "tangible_assets": {"total": "900000"},
        "financial_fixed_assets": "150000", "inventories": "400000",
        "receivables": {"total": "950000", "beyond_one_year": "50000",
            "subscribed_capital_unpaid": "0", "prepayments_and_accrued_income": "0"},
        "current_financial_assets": "60000", "cash": "240000",
        "prepayments_and_accrued_income": {"total": "30000"},
        "equity": {"total": "900000"},
        "provisions": {"total": "70000", "of_which_derivative_liabilities": "0"},
        "employee_severance_indemnity": {"total": "180000"},
        "payables": {"total": "1650000", "beyond_one_year": "600000",
            "financial_debt": {"total": "900000", "beyond_one_year": "550000"},
            "shareholder_loans": {"total": "100000", "beyond_one_year": "50000"},
            "trade": "500000", "accruals_and_deferred_income": "0"},
        "accruals_and_deferred_income": {"total": "50000"}}}}],
        "treatments": {"financial_fixed_assets": "non_operating",
            "shareholder_loans": "financial_debt"}})
}

// ---------------------------------------------------------------- AC48 (R51, decision L1)

/// AC48: item A not given is taken as zero with the same values, stated by a convention, and
/// never listed in `meta.defaults_applied`.
#[test]
fn item_a_not_given_is_a_convention_and_not_a_default() {
    let out = run(&golden_input(
        "not-checked-funds-invested-equals-sources-statutory",
    ));
    let bs = &out["value"]["years"][0]["balance_sheet"];
    assert_eq!(bs["total_funds_invested"], "1610000");
    assert_eq!(bs["sources"]["equity"], "930000");
    assert!(
        !defaults(&out)
            .iter()
            .any(|p| p.ends_with("subscribed_capital_unpaid")),
        "{:?}",
        defaults(&out)
    );
    let r51 = r51_conventions(&out);
    assert!(
        r51.contains(
            &"year 2024: subscribed capital unpaid (assets A) is not given: taken as zero (D1); \
              give it to have total assets checked"
                .to_owned()
        ),
        "{r51:?}"
    );
}

/// AC48: every item of R51 given, zero included, is a datum: no convention of R51, and the
/// relations it belongs to are checked.
#[test]
fn every_item_given_as_zero_is_a_datum_that_enters_the_checks() {
    let mut input = example_company();
    let bs = &mut input["years"][0]["statutory"]["balance_sheet"];
    bs["total_assets"] = json!("2850000");
    let out = run(&input);
    assert!(
        r51_conventions(&out).is_empty(),
        "{:?}",
        r51_conventions(&out)
    );
    assert!(!defaults(&out).iter().any(|p| [
        "subscribed_capital_unpaid",
        "of_which_derivative_liabilities",
        "receivables/prepayments_and_accrued_income",
        "payables/accruals_and_deferred_income",
    ]
    .iter()
    .any(|k| p.ends_with(k))));
    assert_eq!(status(&out, "total_assets_total"), "reconciled");
    assert_eq!(status(&out, "receivables_of_which"), "reconciled");
    assert_eq!(status(&out, "payables_of_which"), "reconciled");
    assert_eq!(status(&out, "provisions_of_which"), "reconciled");
}

/// AC48: the abridged layout with assets D within C.II and liabilities E within D, the other
/// items of R51 not given: one convention per item, in the order of art. 2424, and nothing in
/// `meta.defaults_applied`.
#[test]
fn the_items_taken_as_zero_are_stated_in_the_order_of_article_2424() {
    let mut input = example_company();
    let bs = &mut input["years"][0]["statutory"]["balance_sheet"];
    let obj = bs.as_object_mut().unwrap();
    obj.remove("subscribed_capital_unpaid");
    obj.remove("prepayments_and_accrued_income");
    obj.remove("accruals_and_deferred_income");
    bs["receivables"] = json!({"total": "980000", "beyond_one_year": "50000",
        "prepayments_and_accrued_income": "30000"});
    bs["provisions"] = json!({"total": "70000"});
    bs["payables"]["total"] = json!("1700000");
    bs["payables"]["accruals_and_deferred_income"] = json!("50000");
    let out = run(&input);
    assert_eq!(
        r51_conventions(&out),
        [
            "year 2024: subscribed capital unpaid (assets A) is not given: taken as zero (D1); \
             give it to have total assets checked",
            "year 2024: the \"of which\" part subscribed capital unpaid is not given: none within \
             receivables (C.II) (D2)",
            "year 2024: assets D are presented within receivables (C.II): no separate line D, \
             taken as zero (M2)",
            "year 2024: the \"of which\" part derivative liabilities is not given: none within \
             provisions (B) (D2)",
            "year 2024: liabilities E are presented within payables (D): no separate line E, \
             taken as zero (M2)",
        ]
    );
    let defaults = defaults(&out);
    assert!(
        defaults
            .iter()
            .all(|p| !p.ends_with("subscribed_capital_unpaid")
                && !p.ends_with("of_which_derivative_liabilities")
                && !p.ends_with("/total")
                && !p.contains("receivables/")
                && !p.contains("payables/")),
        "{defaults:?}"
    );
    // The same values as the separate lines given.
    let a = run(&example_company());
    for path in [
        "/value/years/0/balance_sheet/operating/invested_capital",
        "/value/years/0/balance_sheet/sources/total_sources",
    ] {
        assert_eq!(out.pointer(path), a.pointer(path), "{path}");
    }
}

/// AC48: the published input schema declares no `default` on any field of the statutory
/// balance sheet, at any depth of its nodes.
#[test]
fn no_field_of_the_statutory_balance_sheet_declares_a_default() {
    let root = fairmark_core::registry::input_schema(METHOD).unwrap();
    fn walk(root: &Value, node: &Value, at: &str, depth: usize, out: &mut Vec<String>) {
        if depth > 6 {
            return;
        }
        if let Some(r) = node.get("$ref").and_then(Value::as_str) {
            if let Some(def) = root.pointer(r.trim_start_matches('#')) {
                walk(root, def, at, depth + 1, out);
            }
        }
        for key in ["anyOf", "oneOf"] {
            for b in node
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                walk(root, b, at, depth + 1, out);
            }
        }
        if let Some(props) = node.get("properties").and_then(Value::as_object) {
            for (k, p) in props {
                if p.get("default").is_some() {
                    out.push(format!("{at}/{k}"));
                }
                walk(root, p, &format!("{at}/{k}"), depth + 1, out);
            }
        }
    }
    let mut found = Vec::new();
    walk(
        &root,
        &root["$defs"]["StatutoryBalanceSheet"],
        "",
        0,
        &mut found,
    );
    assert!(found.is_empty(), "{found:?}");
}

// ---------------------------------------------------------------- AC51 (R54, decision L5)

fn reconcile_entries(report: &Value) -> Vec<String> {
    report["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            format!(
                "{} {}",
                e["code"].as_str().unwrap(),
                e["pointer"].as_str().unwrap_or("-")
            )
        })
        .collect()
}

/// AC51: one year with two relations that differ (total C and the profit of A.IX against item
/// 21) gives both entries in one report.
#[test]
fn two_relations_that_differ_in_one_year_are_both_reported() {
    let mut input = example_company();
    let y = &mut input["years"][0]["statutory"];
    y["balance_sheet"]["current_assets"] = json!("1650001");
    y["balance_sheet"]["equity"]["profit_or_loss_for_the_year"] = json!("150000");
    y["income_statement"] = json!({"profit_or_loss_for_the_year": "140000"});
    let report = refused(&input);
    assert_eq!(report["code"], "FM-E026");
    // Total C given one more than its parts also unbalances the balance sheet, whose relation
    // names item A first: every relation that differs is reported (R54).
    assert_eq!(
        reconcile_entries(&report),
        [
            format!("FM-E026 {BS}/current_assets"),
            format!("FM-E026 {BS}/equity/profit_or_loss_for_the_year"),
            format!("FM-E026 {BS}/subscribed_capital_unpaid"),
        ]
    );
}

/// AC51: an adjustment larger than its source in 2023 and a total that differs in 2024 are both
/// reported: every year is computed before the call returns an error.
#[test]
fn an_error_of_each_year_is_reported_in_one_call() {
    let y2023 = json!({"label": "2023", "date": "2023-12-31", "statutory": {"balance_sheet": {
        "cash": "100000"}}});
    let y2024 = json!({"label": "2024", "date": "2024-12-31", "statutory": {"balance_sheet": {
        "intangible_assets": "120000", "tangible_assets": "900000",
        "financial_fixed_assets": "150000", "fixed_assets": "1170001"}}});
    let input = json!({"years": [y2023, y2024], "adjustments": [{"kind": "operating_cash",
        "date": "2023-12-31", "label": "Minimum cash", "reason": "working float",
        "amount": "100001"}]});
    let report = refused(&input);
    assert_eq!(
        reconcile_entries(&report),
        [
            "FM-E026 /adjustments/0/amount".to_owned(),
            "FM-E026 /years/1/statutory/balance_sheet/fixed_assets".to_owned(),
        ]
    );
}

/// AC51: a single relation that differs gives a single entry. Equity A.IX against item 21 is
/// the only relation that reads both, so nothing else differs.
#[test]
fn a_single_relation_that_differs_gives_one_entry() {
    let mut input = example_company();
    input["years"][0]["statutory"]["balance_sheet"]["equity"]["profit_or_loss_for_the_year"] =
        json!("150000");
    input["years"][0]["statutory"]["income_statement"] =
        json!({"profit_or_loss_for_the_year": "140000"});
    let report = refused(&input);
    assert_eq!(
        reconcile_entries(&report),
        [format!("FM-E026 {BS}/equity/profit_or_loss_for_the_year")]
    );
}

// ---------------------------------------------------------------- AC53 (R56)

/// AC53: an `operating_cash` adjustment in a year without C.IV is not applied: the outputs it
/// reaches are not computed with the pointer of C.IV, a convention names it, and there is no
/// `FM-E026`.
#[test]
fn an_adjustment_whose_source_is_missing_leaves_its_destination_not_computed() {
    let mut input = example_company();
    input["years"][0]["statutory"]["balance_sheet"]
        .as_object_mut()
        .unwrap()
        .remove("cash");
    input["adjustments"] = json!([{"kind": "operating_cash", "date": "2024-12-31",
        "label": "Minimum cash", "reason": "working float", "amount": "10000"}]);
    let out = run(&input);
    let ic = &out["value"]["years"][0]["balance_sheet"]["operating"]["invested_capital"];
    assert!(ic.is_null(), "{ic}");
    let entry = out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["pointer"] == "/value/years/0/balance_sheet/operating/invested_capital")
        .unwrap();
    let missing: Vec<&str> = entry["missing_any_of"][0]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap())
        .collect();
    assert_eq!(missing, [format!("{BS}/cash")]);
    assert!(conventions(&out).iter().any(|c| c
        == &format!(
            "adjustment 0 'Minimum cash' not applied to 2024: its source `{BS}/cash` is \
             missing; the outputs it reaches are not computed"
        )));
}

// ---------------------------------------------------------------- AC55 (R59)

/// AC55: the closed lists of the output are enumerations of the output schema.
#[test]
fn the_closed_lists_of_the_output_are_enumerations() {
    let root = fairmark_core::registry::output_schema(METHOD).unwrap();
    let defs = &root["$defs"];
    // A documented enumeration is written as `oneOf` of constants, one per value.
    let enum_of = |def: &str| -> Vec<String> {
        let values: Vec<String> = match defs[def]["enum"].as_array() {
            Some(values) => values
                .iter()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect(),
            None => defs[def]["oneOf"]
                .as_array()
                .unwrap_or_else(|| panic!("{def} is not an enumeration: {}", defs[def]))
                .iter()
                .map(|v| v["const"].as_str().unwrap().to_owned())
                .collect(),
        };
        assert!(!values.is_empty(), "{def}");
        values
    };
    assert_eq!(
        defs["AppliedAdjustment"]["properties"]["kind"]["$ref"],
        "#/$defs/AdjustmentKind"
    );
    assert_eq!(enum_of("AdjustmentKind").len(), 12);
    assert_eq!(
        enum_of("AdjustmentLine"),
        [
            "asset",
            "liability",
            "prepayment",
            "equity_effect",
            "payments",
            "depreciation",
            "interest",
            "interest_cost"
        ]
    );
    assert_eq!(enum_of("EsmaLineLetter"), ["E", "F", "I", "J"]);
    assert_eq!(
        enum_of("EsmaSumField"),
        [
            "current_financial_indebtedness",
            "non_current_financial_debt_and_debt_instruments"
        ]
    );
}
