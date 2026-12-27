//! SPEC-0005 R64 (maintainer rule of 2026-12-26; numerical audit of pull request #570): every
//! relation of `FM-E026`, the identity of the funds invested against the sources and every
//! check of `statements.reorganise` compare exact values, the exact sums of the amounts given,
//! never sums rounded to the decimal type. A consistent statement is never refused; one whose
//! sides differ, by any amount, is always refused with `FM-E026`, never accepted and never
//! `FM-E012`.
//!
//! The inputs are the reproducers of the audit (`tests/fixtures/statements_exact/`), with
//! amounts near 10^27 beside amounts with two decimal places, so that a sum of 29 digits rounds
//! its last decimal place. Whether each statement is consistent, and the exact difference of
//! one that is not, are computed with Python `fractions.Fraction` on the amounts given, never
//! read from the engine.

use fairmark_core::run;
use serde_json::{json, Value};

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/statements_exact/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn accepted(input: &str) -> Value {
    run("statements.reorganise", input).unwrap_or_else(|e| panic!("{} {e}", e.code()))
}

/// The code and the message of the refusal of `input`.
fn refused(input: &str) -> (String, String) {
    let e = run("statements.reorganise", input).expect_err("the statement is not consistent");
    (e.code().to_owned(), e.to_string())
}

/// Tangible assets 2 × 10^27, inventories 0.63, cash 0.93; financial debt 2 × 10^27, trade
/// payables 1, equity 0.56: both sides are 2000000000000000000000000001.56 exactly (Python
/// `fractions`). Version 6 before this fix compared sides rounded to 29 digits at different
/// stages and failed with `FM-E012`.
#[test]
fn a_consistent_balance_sheet_is_accepted() {
    let out = accepted(&fixture("balance_sheet_consistent"));
    let checks = &out["diagnostics"]["checks"];
    assert!(
        checks.to_string().contains("funds_invested_equals_sources"),
        "{checks}"
    );
}

/// Revenue 7 × 10^27, purchases 0.86, other financial income 0.95, income taxes 0.09: profit
/// before tax is 7000000000000000000000000000.09 exactly and less item 20 it is item 21,
/// 7 × 10^27 (Python `fractions`). The sides rounded first differed by 0.1 and the statement
/// was refused with `FM-E026`.
#[test]
fn a_consistent_income_statement_is_accepted() {
    let out = accepted(&fixture("income_statement_consistent"));
    // The amount shown follows the totals rule on the lines shown, each with one decimal place
    // at this size: it is within the rounding of its subtotals of item 21 (the methodology
    // page, Accuracy, gives this example).
    let shown: rust_decimal::Decimal = out["value"]["years"][0]["income_statement"]["net_income"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let item_21: rust_decimal::Decimal = "7000000000000000000000000000".parse().unwrap();
    assert!(
        (shown - item_21).abs() <= rust_decimal::Decimal::new(5, 1),
        "{shown}"
    );
}

/// A balance sheet and an income statement of amounts with up to 28 digits and decimals of
/// every length: total assets and total liabilities and equity are both
/// 750827261531364274546196715307658673929 / 500000000000, and A − B ± C ± D − item 20 is item
/// 21, 948432515388006813596154129 (Python `fractions`).
#[test]
fn consistent_statements_of_long_amounts_are_accepted() {
    accepted(&fixture("both_statements_consistent"));
}

/// The balance sheets above with equity raised by 0.02 (0.58 for 0.56, and 0.78 with
/// inventories 0.8 and cash 0.96): total assets less total liabilities and equity is exactly
/// −0.02 (Python `fractions`). The first was `FM-E012`, the second was accepted: 29 digits
/// hold one decimal place, and both sides rounded to the same amount.
#[test]
fn a_balance_sheet_off_by_two_hundredths_is_fm_e026() {
    for name in ["balance_sheet_off_by_0_02_a", "balance_sheet_off_by_0_02_b"] {
        let (code, message) = refused(&fixture(name));
        assert_eq!(code, "FM-E026", "{name}: {message}");
        assert!(message.contains("difference -0.02"), "{name}: {message}");
    }
}

/// Two consistent years: the balance sheet above, and the same with inventories 0.8, cash 0.96
/// and equity 0.76 (both sides 2000000000000000000000000001.76, Python `fractions`). The
/// change in total funds invested equals the change in total sources exactly, so the relation
/// of the pair is reconciled; compared on the changes shown, each a difference of totals shown
/// with one decimal place, it was the internal error `FM-E012`.
#[test]
fn the_changes_of_two_consistent_years_reconcile() {
    let first: Value = serde_json::from_str(&fixture("balance_sheet_consistent")).unwrap();
    let mut second = first["years"][0].clone();
    second["label"] = json!("2025");
    second["date"] = json!("2025-12-31");
    let sheet = &mut second["statutory"]["balance_sheet"];
    sheet["inventories"] = json!("0.8");
    sheet["cash"] = json!("0.96");
    sheet["equity"]["total"] = json!("0.76");
    let mut input = first.clone();
    input["years"].as_array_mut().unwrap().push(second);
    let out = accepted(&input.to_string());
    let pair = out["diagnostics"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "change_in_funds_invested_equals_change_in_sources")
        .expect("the relation of the pair");
    assert_eq!(pair["status"], "reconciled", "{pair}");
}

fn income_statement(items: Value, adjustments: Value) -> String {
    let mut statement = json!({
        "revenue": "8000000000000000000000000000", "change_in_product_inventories": "0",
        "own_work_capitalised": "0", "other_revenue_and_income": "0", "purchases": "0",
        "services": "0", "use_of_third_party_assets": "0", "personnel_costs": "0",
        "depreciation_and_write_downs": {"depreciation_and_amortisation": "0",
                                         "write_downs_of_fixed_assets": "0",
                                         "write_downs_of_receivables": "0"},
        "change_in_raw_material_inventories": "0", "provisions_for_risks": "0",
        "other_provisions": "0", "other_operating_expenses": "0",
        "income_from_equity_investments": "0", "other_financial_income": "0",
        "interest_and_other_financial_charges": "0", "revaluations_of_financial_assets": "0",
        "write_downs_of_financial_assets": "0", "income_taxes": "0"});
    for (key, value) in items.as_object().unwrap() {
        statement[key] = value.clone();
    }
    json!({"years": [{"label": "2024", "date": "2024-12-31", "statutory": {
               "layout": "ordinary", "income_statement": statement}}],
           "adjustments": adjustments})
    .to_string()
}

fn non_recurring(aggregate: &str, amounts: &[&str]) -> Value {
    amounts
        .iter()
        .enumerate()
        .map(|(k, amount)| {
            json!({"kind": "non_recurring", "label": format!("part {k}"),
                   "reason": "notes to the accounts", "aggregate": aggregate,
                   "date": "2024-12-31", "amount": amount})
        })
        .collect()
}

/// Audit finding S2. Services of 7 × 10^27 with non-recurring parts 0.04, 0.04, 0.03 and
/// 6999999999999999999999999999.9: the parts add up to 7000000000000000000000000000.01, so
/// the last one exceeds what remains, 6999999999999999999999999999.89, by exactly 0.01 (Python
/// `fractions`). The refusal shows that difference, never "difference 0". With a third part
/// of 0.02 the parts add up to the source exactly and the statement is accepted.
#[test]
fn a_refusal_shows_the_exact_difference() {
    let services = json!({"services": "7000000000000000000000000000"});
    let parts = |third: &'static str| {
        non_recurring(
            "services",
            &["0.04", "0.04", third, "6999999999999999999999999999.9"],
        )
    };
    let (code, message) = refused(&income_statement(services.clone(), parts("0.03")));
    assert_eq!(code, "FM-E026", "{message}");
    assert!(message.contains("difference 0.01"), "{message}");
    accepted(&income_statement(services, parts("0.02")));
}
