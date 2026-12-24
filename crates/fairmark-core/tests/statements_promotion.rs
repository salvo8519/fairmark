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
            "adjustment 0 'Minimum cash' not applied to 2024: its source `{BS}/cash` is not \
             given; the outputs it reaches are not computed"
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

// ---------------------------------------------------------------- R60 items 2 and 4 (nits)

/// R60 item 4 (nit N9): when the funds invested differ from the sources because an item taken
/// as zero is not zero, the fix names the totals of the balance sheet not given, whose
/// relations would locate the amount that differs; it names neither when both are given.
#[test]
fn the_fix_of_the_identity_names_the_totals_not_given() {
    let mut input = golden_input("reconcile-funds-invested-equals-sources-statutory");
    let given = refused(&input);
    assert!(
        !given["fix"]
            .as_str()
            .unwrap()
            .contains("total_liabilities_and_equity`"),
        "{given}"
    );
    let bs = input["years"][0]["statutory"]["balance_sheet"]
        .as_object_mut()
        .unwrap();
    bs.remove("total_assets");
    bs.remove("total_liabilities_and_equity");
    let report = refused(&input);
    assert_eq!(report["code"], "FM-E026");
    let fix = report["fix"].as_str().unwrap();
    assert!(
        fix.ends_with(&format!(
            "; give `{BS}/total_assets` and `{BS}/total_liabilities_and_equity`, whose \
             relations of R7 locate the amount that differs"
        )),
        "{fix}"
    );
}

/// R60 item 4 (nit N10): the relation of the parts of a split of shareholder loans reported as
/// not checked names the `beyond_one_year` of each `financial_debt` part that does not give it.
#[test]
fn a_split_part_without_its_maturity_is_named_by_the_relation_not_checked() {
    let mut input = example_company();
    input["years"][0]["treatment_overrides"] = json!({"shareholder_loans": {"split": [
        {"destination": "financial_debt", "label": "Bridge loan", "amount": "60000",
            "beyond_one_year": "30000"},
        {"destination": "financial_debt", "label": "Term loan", "amount": "40000"}]}});
    let out = run(&input);
    let check = out["diagnostics"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "shareholder_loans_split_parts_beyond_one_year")
        .unwrap()
        .clone();
    assert_eq!(check["status"], "not_checked");
    let split = "/years/0/treatment_overrides/shareholder_loans/split";
    assert_eq!(
        check["pointers"],
        json!([
            format!("{split}/0/beyond_one_year"),
            format!("{split}/1/beyond_one_year")
        ])
    );
}

/// R60 item 2 (nit N1): the conventions of R46 agree in number with their item.
#[test]
fn the_conventions_of_a_zero_amount_agree_in_number() {
    let mut input = example_company();
    let bs = &mut input["years"][0]["statutory"]["balance_sheet"];
    bs["provisions"] = json!({"total": "0", "of_which_derivative_liabilities": "0"});
    bs["employee_severance_indemnity"] = json!({"total": "0"});
    bs["equity"] = json!({"total": "1150000"});
    let conv = conventions(&run(&input));
    for text in [
        "year 2024: provisions (B) are given as zero without their part beyond one year: their \
         parts within and beyond one year are zero (R43)",
        "year 2024: employee severance indemnity (C) is given as zero without its part beyond \
         one year: its parts within and beyond one year are zero (R43)",
    ] {
        assert!(conv.contains(&text.to_owned()), "missing {text}: {conv:?}");
    }
}

// ---------------------------------------------------------------- AC49, AC52: entries

/// The entry of `diagnostics.not_computed` at `pointer`: its reason code and its ways.
fn entry(out: &Value, pointer: &str) -> (String, Vec<Vec<String>>) {
    let e = out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["pointer"] == pointer)
        .unwrap_or_else(|| panic!("no entry at {pointer}"));
    let ways = e["missing_any_of"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            w.as_array()
                .unwrap()
                .iter()
                .map(|p| p.as_str().unwrap().to_owned())
                .collect()
        })
        .collect();
    (e["reason_code"].as_str().unwrap().to_owned(), ways)
}

/// AC49 (R52): a year without an income statement lists `income_from_operating_investments`
/// with the pointer of the income statement; a year without a balance sheet lists the lists and
/// totals that were zero with the pointer of the balance sheet.
#[test]
fn a_statement_not_given_names_itself_for_the_outputs_that_were_zero() {
    let out = run(&golden_input("year-without-income-statement"));
    assert_eq!(
        entry(
            &out,
            "/value/years/0/income_statement/income_from_operating_investments"
        ),
        (
            "missing_input".to_owned(),
            vec![vec!["/years/0/statutory/income_statement".to_owned()]]
        )
    );
    let out = run(&golden_input("year-without-balance-sheet"));
    for at in [
        "balance_sheet/non_operating_assets",
        "balance_sheet/non_operating_assets_total",
        "balance_sheet/sources/quasi_equity_items",
        "balance_sheet/sources/quasi_equity_items_total",
        "balance_sheet/sources/debt_like_items",
        "balance_sheet/sources/debt_like_items_total",
        "balance_sheet/sources/net_financial_position/esma_view/cash_equivalents",
    ] {
        assert_eq!(
            entry(&out, &format!("/value/years/0/{at}")),
            ("missing_input".to_owned(), vec![vec![BS.to_owned()]]),
            "{at}"
        );
    }
}

/// AC52 (R55): with the part beyond one year of provisions given without their total, only the
/// current liabilities wait, for the total of provisions alone.
#[test]
fn only_the_outputs_that_read_the_total_wait_for_it() {
    let out = run(&golden_input("provisions-beyond-one-year-without-total"));
    assert_eq!(
        entry(
            &out,
            "/value/years/0/current_non_current/current_liabilities"
        ),
        (
            "missing_input".to_owned(),
            vec![vec![format!("{BS}/provisions/total")]]
        )
    );
    assert_eq!(
        out["value"]["years"][0]["current_non_current"]["non_current_liabilities"],
        "860000"
    );
}

/// R56 (finding L-2 of the audit of #545): a source whose node is given but whose amount is not
/// computed is named with what is missing, not as missing itself.
#[test]
fn a_source_not_computed_names_the_input_it_lacks() {
    let mut input = example_company();
    input["years"][0]["statutory"]["balance_sheet"]["receivables"] =
        json!({"beyond_one_year": "50000"});
    input["adjustments"] = json!([{"kind": "financial_receivable", "date": "2024-12-31",
        "label": "Loan to a customer", "reason": "interest-bearing", "amount": "10000",
        "maturity": "within_one_year"}]);
    let out = run(&input);
    assert!(
        conventions(&out).contains(&format!(
            "adjustment 0 'Loan to a customer' not applied to 2024: its source \
             `{BS}/receivables` is not computed: `{BS}/receivables/total` not given; the outputs \
             it reaches are not computed"
        )),
        "{:?}",
        conventions(&out)
    );
}

/// M-1 of the audit of #545 (R51, R55): with liabilities E presented within payables D and the
/// separate node E given with its part beyond one year only, the node is the separate line with
/// its total missing: the relations that read it are not checked, as the outputs that read it are
/// not computed, and no convention of R51 takes it as zero.
#[test]
fn a_separate_line_given_without_its_total_is_one_reading() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/statements_m1_separate_line_without_total.json");
    let input: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let out = run(&input);
    let year = &out["value"]["years"][0];
    assert!(year["balance_sheet"]["operating"]["operating_working_capital"].is_null());
    assert!(year["current_non_current"]["current_liabilities"].is_null());
    // The relation that reads E as a part of total liabilities and equity is not checked; the
    // balance of the totals given (both given) still is.
    assert_eq!(
        status(&out, "total_liabilities_and_equity_total"),
        "not_checked"
    );
    assert!(
        !conventions(&out)
            .iter()
            .any(|c| c.contains("no separate line E, taken as zero")),
        "{:?}",
        conventions(&out)
    );
    let (code, ways) = entry(
        &out,
        "/value/years/0/current_non_current/current_liabilities",
    );
    assert_eq!(code, "missing_input");
    assert_eq!(
        ways,
        vec![vec![format!("{BS}/accruals_and_deferred_income/total")]]
    );
}

/// R57 (review 2 of #545): a label equal to the name of a year without a label, its date, names
/// two years alike: refused at the label, naming the label and the date.
#[test]
fn a_label_equal_to_the_date_of_another_year_is_refused() {
    let input = json!({"years": [
        {"label": "2024-12-31", "date": "2023-12-31", "statutory": {"balance_sheet": {"cash": "1"}}},
        {"date": "2024-12-31", "statutory": {"balance_sheet": {"cash": "2"}}}]});
    let report = refused(&input);
    assert_eq!(report["code"], "FM-E001");
    assert_eq!(report["pointer"], "/years/0/label");
    assert_eq!(report["reason"], "duplicate");
    assert_eq!(
        report["pointers"],
        json!(["/years/0/label", "/years/1/date"])
    );
}

/// R57: two years without labels named by the same date are one condition, the `conflict` of
/// their dates (SPEC-0014 R19), reported once.
#[test]
fn two_years_named_by_the_same_date_are_one_error() {
    let input = json!({"years": [
        {"date": "2024-12-31", "statutory": {"balance_sheet": {"cash": "1"}}},
        {"date": "2024-12-31", "statutory": {"balance_sheet": {"cash": "2"}}}]});
    let report = refused(&input);
    assert_eq!(report["code"], "FM-E001");
    assert_eq!(report["reason"], "conflict");
    assert_eq!(report["errors"].as_array().map(Vec::len), Some(1));
}

// ------------------------------------------- mutation run of #545: boundaries of R53, D3-IS, R51

/// The input of `c17-bis-derived-from-parts.yaml` (C17-bis not given, exchange gains 5000 and
/// losses 3000) with one `non_recurring` adjustment of C17-bis of `amount`.
fn derived_c17_bis_with_part(amount: &str) -> Value {
    let mut input = golden_input("c17-bis-derived-from-parts");
    input["adjustments"] = json!([{"kind": "non_recurring", "date": "2024-12-31",
        "label": "One-off exchange", "reason": "Exceptional (art. 2427 n. 13)",
        "aggregate": "exchange_gains_and_losses", "amount": amount}]);
    input
}

/// R53, R35, R28: a part of a C17-bis derived from its parts is read from the exchange losses
/// when it is a loss (negative) and from the exchange gains otherwise, zero and minus zero
/// included. By hand: C17-bis = 5000 − 3000 = 2000 and C17 = 40000, so the financing result is
/// 2000 − 40000 = −38000 before the move; moving −1000 leaves a core C17-bis of 3000 (−37000),
/// moving 1000 leaves 1000 (−39000), moving zero leaves −38000.
#[test]
fn a_part_of_a_derived_c17_bis_is_read_from_the_side_of_its_sign() {
    let is = "/years/0/statutory/income_statement";
    for (amount, side, financing) in [
        ("-1000", "exchange_losses", "-37000"),
        ("1000", "exchange_gains", "-39000"),
        ("0", "exchange_gains", "-38000"),
        ("-0", "exchange_gains", "-38000"),
    ] {
        let out = run(&derived_c17_bis_with_part(amount));
        let year = &out["value"]["years"][0];
        let applied = year["adjustments_applied"].as_array().unwrap();
        assert_eq!(applied.len(), 1, "{amount}");
        assert_eq!(
            applied[0]["source_pointer"],
            format!("{is}/{side}"),
            "{amount}"
        );
        assert_eq!(applied[0]["target"], "non_recurring_result", "{amount}");
        assert_eq!(
            year["income_statement"]["financing_result"], financing,
            "{amount}"
        );
    }
    // C17-bis given (2000) and its parts not given: the part is read from C17-bis itself. By
    // hand: 2000 − 1000 − 40000 = −39000.
    let mut input = derived_c17_bis_with_part("1000");
    let statement = &mut input["years"][0]["statutory"]["income_statement"];
    statement["exchange_gains_and_losses"] = json!("2000");
    let parts = statement.as_object_mut().unwrap();
    parts.remove("exchange_gains");
    parts.remove("exchange_losses");
    let out = run(&input);
    let year = &out["value"]["years"][0];
    assert_eq!(
        year["adjustments_applied"][0]["source_pointer"],
        format!("{is}/exchange_gains_and_losses")
    );
    assert_eq!(year["income_statement"]["financing_result"], "-39000");
}

/// D3-IS: two `interest_cost` entries of one year. With B9 given (250000 ≥ 4000 + 1000) the
/// check is `reconciled` for both; with B9 not given it is `not_checked`. Either way it names
/// each interest cost and B9 once, in the order read: entry 0, B9, entry 1.
#[test]
fn the_interest_cost_check_of_two_entries_names_each_once() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/statements_two_interest_costs.json");
    let cases: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for (case, status) in [("b9_given", "reconciled"), ("b9_missing", "not_checked")] {
        let out = run(&cases[case]);
        let check = out["diagnostics"]["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == "interest_cost_within_personnel_costs")
            .unwrap_or_else(|| panic!("{case}: no check"));
        assert_eq!(check["status"], status, "{case}");
        assert_eq!(
            check["pointers"],
            json!([
                "/adjustments/0/interest_cost",
                "/years/0/statutory/income_statement/personnel_costs",
                "/adjustments/1/interest_cost"
            ]),
            "{case}"
        );
    }
}

/// R51 item 3, M1: the `FM-E026` of R12 for subscribed capital unpaid taken as zero names it in
/// its message only: no field in `pointer` or `pointers` (the errors reference: `pointer` is
/// null for an `FM-E026` whose message names only items taken as zero).
#[test]
fn the_identity_error_names_no_item_taken_as_zero_in_its_pointers() {
    let report = refused(&golden_input(
        "reconcile-funds-invested-equals-sources-statutory",
    ));
    assert_eq!(report["code"], "FM-E026");
    assert_eq!(report["pointer"], Value::Null);
    assert_eq!(report["pointers"], json!([]));
    assert!(report["message"]
        .as_str()
        .unwrap()
        .contains("/years/0/statutory/balance_sheet/subscribed_capital_unpaid"));
}

/// R57: a label of spaces only names no year: `FM-E001` `blank` at the label, whatever the
/// other years are called (by hand from R57).
#[test]
fn a_label_of_spaces_is_blank() {
    let input = json!({"years": [
        {"label": "   ", "date": "2023-12-31", "statutory": {"balance_sheet": {"cash": "1"}}},
        {"label": "2024", "date": "2024-12-31", "statutory": {"balance_sheet": {"cash": "2"}}}]});
    let report = refused(&input);
    assert_eq!(report["code"], "FM-E001");
    assert_eq!(report["pointer"], "/years/0/label");
    assert_eq!(report["reason"], "blank");
    assert_eq!(report["errors"].as_array().map(Vec::len), Some(1));
}
