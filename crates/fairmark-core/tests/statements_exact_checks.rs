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

/// A decimal text as a whole number of units of 10^-4, exact: the amounts of these tests have
/// at most 28 digits before the point and two decimal places, which `i128` holds.
fn units(text: &str) -> i128 {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    assert!(fraction.len() <= 4, "{text}");
    let padded = format!("{whole}{fraction:0<4}");
    let value: i128 = padded.parse().unwrap_or_else(|e| panic!("{text}: {e}"));
    if negative {
        -value
    } else {
        value
    }
}

fn amount(out: &Value, pointer: &str) -> i128 {
    let value = out
        .pointer(pointer)
        .unwrap_or_else(|| panic!("no {pointer}"));
    units(
        value
            .as_str()
            .unwrap_or_else(|| panic!("{pointer}: {value}")),
    )
}

fn step_formula<'a>(out: &'a Value, label: &str) -> &'a str {
    out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["label"] == label)
        .unwrap_or_else(|| panic!("no step {label:?}"))["formula"]
        .as_str()
        .unwrap()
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
    // SPEC-0005 R66 (maintainer decision of 2026-12-27): the statement ties as shown. Each
    // total shown has one decimal place at this size, and the sources shown line by line do not
    // add up to the funds invested shown; the rounding difference is the line that does it.
    // The sum is taken here on exact integers, in units of 10^-4.
    let sheet = "/value/years/0/balance_sheet";
    let funds = amount(&out, &format!("{sheet}/total_funds_invested"));
    let sources = |field: &str| amount(&out, &format!("{sheet}/sources/{field}"));
    assert_eq!(sources("total_sources"), funds);
    let difference = sources("rounding_difference");
    assert_ne!(difference, 0);
    assert!(difference.abs() < units("1"), "{difference}");
    assert_eq!(
        sources("equity")
            + sources("quasi_equity_items_total")
            + sources("net_financial_position/total")
            + sources("debt_like_items_total")
            + difference,
        funds
    );
    let formula = step_formula(&out, "Total sources (2024)");
    assert!(formula.contains(" + rounding difference "), "{formula}");
    step_formula(&out, "Rounding difference, Total sources (2024)");
}

/// The same balance sheet with 2,000 for 2 × 10^27: every sum is exact. The funds invested are
/// 2000 + 0.63 − 1 = 1999.63 and the sources 0.56 + (2000 − 0.93) = 1999.63 (by hand), so no
/// rounding difference is applied: it is 0 and no line is written.
#[test]
fn an_ordinary_statement_has_no_rounding_difference() {
    let input = fixture("balance_sheet_consistent")
        .replace("2000000000000000000000000001", "2001")
        .replace("2000000000000000000000000000", "2000");
    let out = accepted(&input);
    let at = |field: &str| {
        out.pointer(&format!("/value/years/0/balance_sheet/{field}"))
            .unwrap_or_else(|| panic!("no {field}"))
            .clone()
    };
    assert_eq!(at("total_funds_invested"), "1999.63");
    assert_eq!(at("sources/total_sources"), "1999.63");
    assert_eq!(at("sources/rounding_difference"), "0");
    let formula = step_formula(&out, "Total sources (2024)");
    assert!(!formula.contains("rounding difference"), "{formula}");
}

/// Revenue 7 × 10^27, purchases 0.86, other financial income 0.95, income taxes 0.09: profit
/// before tax is 7000000000000000000000000000.09 exactly and less item 20 it is item 21,
/// 7 × 10^27 (Python `fractions`). The sides rounded first differed by 0.1 and the statement
/// was refused with `FM-E026`.
#[test]
fn a_consistent_income_statement_is_accepted() {
    let out = accepted(&fixture("income_statement_consistent"));
    // SPEC-0005 R66: net income shown is item 21 as given. Profit before tax is shown as
    // 7 × 10^27 (its layers, each with one decimal place at this size, round the 0.09 away), so
    // the lines shown give 7 × 10^27 − 0.09 and the rounding difference is 0.09 (by hand; the
    // sum is checked here on exact integers, in units of 10^-4).
    let statement = "/value/years/0/income_statement";
    let field = |name: &str| amount(&out, &format!("{statement}/{name}"));
    assert_eq!(field("net_income"), units("7000000000000000000000000000"));
    assert_eq!(
        field("profit_before_tax"),
        units("7000000000000000000000000000")
    );
    assert_eq!(field("rounding_difference"), units("0.09"));
    assert_eq!(
        field("profit_before_tax") - field("income_taxes") + field("rounding_difference"),
        field("net_income")
    );
    let formula = step_formula(&out, "Net income (2024)");
    assert!(
        formula.ends_with(" + rounding difference 0.09"),
        "{formula}"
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
    // R66: each year ties as shown, so the two changes shown are equal too.
    let change = |field: &str| amount(&out, &format!("/value/changes/0/{field}"));
    assert_eq!(
        change("change_in_total_funds_invested"),
        change("change_in_total_sources")
    );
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

/// Third round of pull request #570, audit B1. Tangible assets 10^27 and cash 0.04 against
/// equity 0.54, financial debt 999999999999999999999999999.4, shareholder loans 0.06 and trade
/// payables 0.04: both sides are 10^27 + 0.04 (by hand). Gross debt, 10^27 − 0.54 exactly, is
/// shown with one decimal place, and the net financial position recomputed from it differed
/// from the exact one rounded once: `FM-E012`, on a statement that `main` accepts. The
/// position and its composition are compared on exact values.
#[test]
fn the_net_financial_position_is_compared_on_exact_values() {
    let out = accepted(&fixture("net_financial_position_consistent"));
    let sheet = "/value/years/0/balance_sheet";
    let position = format!("{sheet}/sources/net_financial_position");
    // The total shown is the one of the position as shown, gross debt − cash rounded once:
    // with one decimal place at this size, within 0.05 of the difference of the two lines.
    let lines = amount(&out, &format!("{position}/position/gross_debt"))
        - amount(&out, &format!("{position}/position/cash"));
    let total = amount(&out, &format!("{position}/total"));
    assert!((total - lines).abs() <= units("0.05"), "{total} {lines}");
    assert_eq!(
        amount(&out, &format!("{sheet}/sources/total_sources")),
        amount(&out, &format!("{sheet}/total_funds_invested"))
    );
}

/// Third round, audit B2: a reclassified year with the position given. Funds invested
/// 2 × 10^27; equity 0.86 and a position of gross debt 2 × 10^27 less cash 0.86: the sources
/// are 2 × 10^27 exactly (by hand). The total of the position entered the check rounded to
/// 2 × 10^27, the sources became 2 × 10^27 + 0.86 and the statement was refused. With equity
/// 0.9 the sources are 2 × 10^27 + 0.04: refused with the exact difference, where the rounded
/// sides were equal and the statement was accepted.
#[test]
fn a_position_given_enters_the_checks_with_its_exact_total() {
    let out = accepted(&fixture("reclassified_consistent"));
    let sheet = "/value/years/0/balance_sheet";
    let funds = amount(&out, &format!("{sheet}/total_funds_invested"));
    let sources = |field: &str| amount(&out, &format!("{sheet}/sources/{field}"));
    assert_eq!(funds, units("2000000000000000000000000000"));
    assert_eq!(sources("total_sources"), funds);
    // R66 in the reclassified form: the lines shown and the rounding difference add up.
    assert_eq!(
        sources("equity")
            + sources("quasi_equity_items_total")
            + sources("net_financial_position/total")
            + sources("debt_like_items_total")
            + sources("rounding_difference"),
        funds
    );
    let (code, message) = refused(&fixture("reclassified_off_by_0_04"));
    assert_eq!(code, "FM-E026", "{message}");
    assert!(message.contains("difference -0.04"), "{message}");
}

/// Maintainer decision of 2026-12-27, extended to every form (R66): a reclassified year whose
/// net income is derived. Profit before financing and taxes 7 × 10^27, non-recurring result
/// 0.08, financing result 0.08, income taxes 0.14: the exact net income is 7 × 10^27 + 0.02,
/// which a decimal of 29 digits shows as 7000000000000000000000000000; profit before tax is
/// shown as 7000000000000000000000000000.2, so the lines shown give …000.06 and the rounding
/// difference is −0.06 (by hand). Without it net income was shown as …000.1.
#[test]
fn a_derived_net_income_of_a_reclassified_year_ties() {
    let out = accepted(&fixture("reclassified_net_income_derived"));
    let statement = "/value/years/0/income_statement";
    let field = |name: &str| amount(&out, &format!("{statement}/{name}"));
    assert_eq!(field("net_income"), units("7000000000000000000000000000"));
    assert_eq!(
        field("profit_before_tax"),
        units("7000000000000000000000000000.2")
    );
    assert_eq!(field("rounding_difference"), units("-0.06"));
    assert_eq!(
        field("profit_before_tax") - field("income_taxes") + field("rounding_difference"),
        field("net_income")
    );
}

/// Third round, review finding 8: a refusal whose amounts exceed the range of a decimal is
/// still `FM-E026`, with the pointers of both sides and the exact amounts. Total B given as 1
/// with B.I and B.II of 2^96 − 1 each: the items add up to 158456325028528675187087900670 and
/// the difference is −158456325028528675187087900669 (by hand). It was `FM-E008` with no
/// pointer, since the rounding of an amount shown failed first.
#[test]
fn a_refusal_beyond_the_decimal_range_is_still_fm_e026() {
    let max = "79228162514264337593543950335";
    let input = json!({"years": [{"label": "2024", "date": "2024-12-31", "statutory": {
        "layout": "ordinary", "balance_sheet": {
            "fixed_assets": "1",
            "intangible_assets": {"total": max}, "tangible_assets": {"total": max},
            "financial_fixed_assets": "0"}}}]});
    let error = run("statements.reorganise", &input.to_string()).unwrap_err();
    assert_eq!(error.code(), "FM-E026", "{error}");
    let message = error.to_string();
    assert!(
        message.contains("is 158456325028528675187087900670"),
        "{message}"
    );
    assert!(
        message.contains("difference -158456325028528675187087900669"),
        "{message}"
    );
    let report = serde_json::to_value(error.to_report()).unwrap();
    let base = "/years/0/statutory/balance_sheet";
    assert_eq!(report["pointer"], format!("{base}/fixed_assets"));
    assert_eq!(report["pointers"].as_array().unwrap().len(), 4, "{report}");
}

/// Third round, review finding 2: a negative amount of the earlier year is written between
/// parentheses after the minus sign of a change. Equity of −100 in 2024 (assets 100, financial
/// debt 200) and of 50 in 2025 (assets 100, financial debt 50): the change is 50 − (−100) = 150
/// (by hand).
#[test]
fn a_change_from_a_negative_amount_writes_it_in_parentheses() {
    let year = |label: &str, debt: &str, equity: &str| {
        json!({"label": label, "date": format!("{label}-12-31"), "statutory": {
            "layout": "ordinary", "balance_sheet": {
                "subscribed_capital_unpaid": "0", "intangible_assets": {"total": "0"},
                "tangible_assets": {"total": "100"}, "financial_fixed_assets": "0",
                "inventories": "0", "receivables": {"total": "0"},
                "current_financial_assets": "0", "cash": "0",
                "prepayments_and_accrued_income": {"total": "0"},
                "equity": {"total": equity}, "provisions": {"total": "0"},
                "employee_severance_indemnity": {"total": "0"},
                "payables": {"total": debt, "financial_debt": {"total": debt},
                             "shareholder_loans": {"total": "0"}, "trade": "0"},
                "accruals_and_deferred_income": {"total": "0"}}}})
    };
    let input = json!({"years": [year("2024", "200", "-100"), year("2025", "50", "50")],
        "treatments": {"financial_fixed_assets": "non_operating",
                       "shareholder_loans": "financial_debt",
                       "derivative_liabilities": "financial_liability"}});
    let out = accepted(&input.to_string());
    assert_eq!(out["value"]["changes"][0]["change_in_equity"], "150");
    let formula = step_formula(&out, "Change in equity (2024 to 2025)");
    assert!(formula.ends_with("= 50 − (-100)"), "{formula}");
}

/// A reclassified year with `balance_sheet` or `income_statement` as given.
fn reclassified_year(statement: &str, body: Value) -> String {
    json!({"years": [{"label": "2024", "date": "2024-12-31",
        "reclassified": {statement: body}}]})
    .to_string()
}

/// The refusal of `input`: `FM-E026` with an entry, among the relations that differ, whose
/// message shows `difference` and which names every pointer of `pointers`.
fn refused_with(name: &str, input: &str, difference: &str, pointers: &[&str]) {
    let error = run("statements.reorganise", input).expect_err(name);
    assert_eq!(error.code(), "FM-E026", "{name}: {error}");
    let report = serde_json::to_value(error.to_report()).unwrap();
    let found = report["errors"].as_array().unwrap().iter().any(|entry| {
        let named: Vec<&str> = entry["pointers"]
            .as_array()
            .map(|all| all.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        entry["code"] == "FM-E026"
            && entry["message"]
                .as_str()
                .unwrap()
                .contains(&format!("(difference {difference})"))
            && pointers.iter().all(|pointer| named.contains(pointer))
    });
    assert!(found, "{name}: {report}");
}

/// Fourth round, audit B1 (SPEC-0005 R65): in the reclassified form a relation with a side
/// beyond the range of a decimal is refused with `FM-E026`, the pointers of both sides and the
/// exact difference, as in the statutory form; it was `FM-E008` with no pointer, since a total
/// was rounded for showing before the relation was decided. M = 2^96 − 1 =
/// 79228162514264337593543950335; the differences are by hand: 1 − 2M =
/// −158456325028528675187087900669, 2M − (2M − 1) = 1, (M − 1) − M = −1. The reproducer of the
/// audit for the funds against the sources gave equity as M − 0.01, which has 31 significant
/// digits: it is read as M (`FM-W001`), so that statement is consistent as read and is the
/// `FM-E008` of the next test; here equity is M − 1, which a decimal holds.
#[test]
fn a_reclassified_relation_beyond_the_decimal_range_is_fm_e026() {
    let m = "79228162514264337593543950335";
    let far = "-158456325028528675187087900669";
    let bs = "/years/0/reclassified/balance_sheet";
    let is = "/years/0/reclassified/income_statement";
    let sheet = |extra: Value| {
        let mut body = json!({"operating_provisions": "0", "non_operating_assets": [],
            "quasi_equity_items": [], "debt_like_items": []});
        for (key, value) in extra.as_object().unwrap() {
            body[key] = value.clone();
        }
        reclassified_year("balance_sheet", body)
    };
    refused_with(
        "operating working capital given against its components",
        &sheet(json!({"operating_fixed_assets": m, "equity": "1",
            "operating_working_capital": {"total": "1", "inventories": m,
                "trade_receivables": m, "other_operating_assets": "0",
                "trade_payables": "0", "other_operating_liabilities": "0"},
            "net_financial_position": {"total": "5"}})),
        far,
        &[
            &format!("{bs}/operating_working_capital/total"),
            &format!("{bs}/operating_working_capital"),
        ],
    );
    refused_with(
        "invested capital given against its components",
        &sheet(
            json!({"operating_fixed_assets": m, "equity": m, "invested_capital": "1",
            "operating_working_capital": {"total": m},
            "net_financial_position": {"total": m}}),
        ),
        far,
        &[
            &format!("{bs}/invested_capital"),
            &format!("{bs}/operating_fixed_assets"),
        ],
    );
    refused_with(
        "net financial position given against its position",
        &sheet(json!({"operating_fixed_assets": m, "equity": "1",
            "operating_working_capital": {"total": "0"},
            "net_financial_position": {"total": "1", "position": {"gross_debt": m,
                "cash": "0", "other_items": [{"name": "x", "amount": m}]}}})),
        far,
        &[
            &format!("{bs}/net_financial_position/total"),
            &format!("{bs}/net_financial_position/position"),
        ],
    );
    refused_with(
        "total sources given against its components",
        &sheet(
            json!({"operating_fixed_assets": "1", "equity": m, "total_sources": "1",
            "operating_working_capital": {"total": "0"},
            "net_financial_position": {"total": m}}),
        ),
        far,
        &[&format!("{bs}/total_sources"), &format!("{bs}/equity")],
    );
    refused_with(
        "funds invested against sources, both beyond the range",
        &sheet(json!({"operating_fixed_assets": m,
            "equity": "79228162514264337593543950334",
            "operating_working_capital": {"total": m},
            "net_financial_position": {"total": m}})),
        "1",
        &[
            &format!("{bs}/operating_fixed_assets"),
            &format!("{bs}/equity"),
        ],
    );
    refused_with(
        "value added given against its components",
        &reclassified_year(
            "income_statement",
            json!({"value_of_production": m, "external_costs": format!("-{m}"),
                "personnel_costs": "0", "depreciation_and_amortisation": "0",
                "other_charges_below_ebitda": "0", "income_from_operating_investments": "0",
                "investing_result": "0", "non_recurring_result": "0",
                "financing_result": "0", "income_taxes": "0", "value_added": "1"}),
        ),
        far,
        &[
            &format!("{is}/value_added"),
            &format!("{is}/value_of_production"),
        ],
    );
    refused_with(
        "profit before tax given against its components",
        &reclassified_year(
            "income_statement",
            json!({"profit_before_financing_and_taxes": m, "non_recurring_result": m,
                "financing_result": "0", "income_taxes": m, "profit_before_tax": "1"}),
        ),
        far,
        &[
            &format!("{is}/profit_before_tax"),
            &format!("{is}/non_recurring_result"),
        ],
    );
    refused_with(
        "net income given against components whose partial sum is beyond the range",
        &reclassified_year(
            "income_statement",
            json!({"profit_before_financing_and_taxes": m, "non_recurring_result": m,
                "financing_result": "0", "income_taxes": m,
                "net_income": "79228162514264337593543950334"}),
        ),
        "-1",
        &[&format!("{is}/net_income"), &format!("{is}/income_taxes")],
    );
    refused_with(
        "net income given against a net income beyond the range",
        &reclassified_year(
            "income_statement",
            json!({"profit_before_tax": m, "income_taxes": format!("-{m}"),
                "net_income": "1"}),
        ),
        far,
        &[&format!("{is}/net_income"), &format!("{is}/income_taxes")],
    );
}

/// Fourth round, audit B1: a reclassified year that is consistent, with a total that no
/// decimal holds, is still `FM-E008`: no relation differs, and the amount cannot be shown.
/// Fixed assets M and working capital M against equity M and net financial position M: both
/// sides are 2M exactly (by hand).
#[test]
fn a_consistent_reclassified_year_beyond_the_decimal_range_is_fm_e008() {
    let m = "79228162514264337593543950335";
    let input = reclassified_year(
        "balance_sheet",
        json!({"operating_fixed_assets": m, "operating_working_capital": {"total": m},
            "operating_provisions": "0", "non_operating_assets": [], "equity": m,
            "quasi_equity_items": [], "net_financial_position": {"total": m},
            "debt_like_items": []}),
    );
    let (code, message) = refused(&input);
    assert_eq!(code, "FM-E008", "{message}");
}

/// Fourth round, audit S3: a refusal says which of its amounts were rounded as they were read,
/// as a result does with warning `FM-W001`. Total payables is given as
/// 999999999999999999999999999.46, 29 significant digits with a scale of 2, which a decimal
/// does not hold: it is read as 999999999999999999999999999.5, so the statement, consistent as
/// written (financial debt …999.4 + shareholder loans 0.06), is refused on the amounts read.
/// Without the note the refusal showed amounts that the caller never gave.
#[test]
fn a_refusal_names_the_amounts_rounded_on_reading() {
    let error = run(
        "statements.reorganise",
        &fixture("rounded_on_reading_then_refused"),
    )
    .unwrap_err();
    assert_eq!(error.code(), "FM-E026", "{error}");
    let total = "/years/0/statutory/balance_sheet/payables/total";
    let note = format!(
        "warning FM-W001: `{total}` has more digits than a decimal holds: given \
         \"999999999999999999999999999.46\", used 999999999999999999999999999.5"
    );
    let report = serde_json::to_value(error.to_report()).unwrap();
    let entries = report["errors"].as_array().unwrap();
    let mut named = 0;
    for entry in entries {
        let names_total = entry["pointers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p == total)
            || entry["pointer"] == total;
        let message = entry["message"].as_str().unwrap();
        assert_eq!(message.contains(&note), names_total, "{entry}");
        named += usize::from(names_total);
    }
    assert!(named > 0, "{report}");
}

/// Fourth round, audit S3: a refusal of amounts read as given carries no such note.
#[test]
fn a_refusal_of_amounts_read_as_given_has_no_note() {
    let (code, message) = refused(&fixture("balance_sheet_off_by_0_02_a"));
    assert_eq!(code, "FM-E026");
    assert!(!message.contains("FM-W001"), "{message}");
}

/// A reclassified income statement of decision D (third round): profit before financing and
/// taxes 7 × 10^27, non-recurring result 0.08, financing result 0.06, income taxes 0.14, and
/// the net income as given.
fn income_statement_with_net_income(net_income: &str) -> String {
    reclassified_year(
        "income_statement",
        json!({"profit_before_financing_and_taxes": "7000000000000000000000000000",
            "non_recurring_result": "0.08", "financing_result": "0.06",
            "income_taxes": "0.14", "net_income": net_income}),
    )
}

/// Fourth round, review finding 4 (decision D with the total given): the net income given,
/// 7 × 10^27, is the exact 7 × 10^27 + 0.08 + 0.06 − 0.14, so the year is accepted and shows it.
/// Profit before tax, 7000000000000000000000000000.14 exactly, needs 30 digits and is shown as
/// 7000000000000000000000000000.1; less taxes 0.14 the lines shown add up to 7 × 10^27 − 0.04,
/// so the rounding difference is 0.04 (by hand).
#[test]
fn a_net_income_given_ties_with_its_rounding_difference() {
    let out = accepted(&income_statement_with_net_income(
        "7000000000000000000000000000",
    ));
    let is = "/value/years/0/income_statement";
    assert_eq!(
        out.pointer(&format!("{is}/net_income")).unwrap(),
        "7000000000000000000000000000"
    );
    assert_eq!(
        out.pointer(&format!("{is}/profit_before_tax")).unwrap(),
        "7000000000000000000000000000.1"
    );
    assert_eq!(
        out.pointer(&format!("{is}/rounding_difference")).unwrap(),
        "0.04"
    );
    assert!(
        step_formula(&out, "Net income from its components (2024)")
            .ends_with("+ rounding difference 0.04"),
        "{}",
        step_formula(&out, "Net income from its components (2024)")
    );
}

/// Fourth round, review finding 4: the same year with a net income given 0.1 above its exact
/// value is refused, and the difference shown is the exact one, 0.1 (by hand), not the
/// difference of the amounts shown.
#[test]
fn a_net_income_given_that_differs_is_refused_with_the_exact_difference() {
    let is = "/years/0/reclassified/income_statement";
    refused_with(
        "net income given 0.1 above its components",
        &income_statement_with_net_income("7000000000000000000000000000.1"),
        "0.1",
        &[&format!("{is}/net_income"), &format!("{is}/income_taxes")],
    );
}

/// Fourth round, review finding 4 and audit S4: a total of the sources given that equals the
/// funds invested exactly is shown as total funds invested, with the rounding difference, and
/// its step says so with the amount given. By hand, on the amounts of the fixture: operating
/// working capital 84729.537206; invested capital 400000000000000000090323269.635 exactly,
/// shown …269.64; with non-operating assets 9264.115 the funds invested are …533.75 exactly
/// and …269.64 + 9264.115 = …533.755, shown …533.76 (half to even). The sources are equity
/// 22442.554815, quasi-equity 6.642985 and a position of …310084.5522, shown …084.55: exactly
/// …533.75, the total given, and …533.7478 as shown line by line, so the rounding difference
/// is …533.76 − …533.7478 = 0.0122.
#[test]
fn total_sources_given_is_shown_as_total_funds_invested() {
    let out = accepted(&fixture("reclassified_total_sources_given"));
    let bs = "/value/years/0/balance_sheet";
    let shown = "400000000000000000090332533.76";
    assert_eq!(
        out.pointer(&format!("{bs}/total_funds_invested")).unwrap(),
        shown
    );
    assert_eq!(
        out.pointer(&format!("{bs}/sources/total_sources")).unwrap(),
        shown
    );
    assert_eq!(
        out.pointer(&format!("{bs}/sources/rounding_difference"))
            .unwrap(),
        "0.0122"
    );
    let formula = step_formula(&out, "Total sources (2024)");
    assert!(
        formula.ends_with(
            "+ rounding difference 0.0122; total sources is given as \
             400000000000000000090332533.75: it equals total funds invested on exact values \
             and is shown as total funds invested (R66)"
        ),
        "{formula}"
    );
}

/// Fourth round, review finding 4: the same year with the total of the sources given 0.01
/// higher is refused against its components, with the exact difference 0.01 (by hand).
#[test]
fn total_sources_given_that_differs_is_refused_with_the_exact_difference() {
    let mut input: Value =
        serde_json::from_str(&fixture("reclassified_total_sources_given")).unwrap();
    input["years"][0]["reclassified"]["balance_sheet"]["total_sources"] =
        json!("400000000000000000090332533.76");
    let bs = "/years/0/reclassified/balance_sheet";
    refused_with(
        "total sources given 0.01 above its components",
        &input.to_string(),
        "0.01",
        &[&format!("{bs}/total_sources"), &format!("{bs}/equity")],
    );
}

/// A total of the sources given that is shown as given carries no note in its step. Funds
/// invested 100 against equity 60 and a net financial position of 40, with the total given.
#[test]
fn total_sources_given_and_shown_alike_has_no_note() {
    let out = accepted(&reclassified_year(
        "balance_sheet",
        json!({"operating_fixed_assets": "100", "operating_working_capital": {"total": "0"},
            "operating_provisions": "0", "non_operating_assets": [], "equity": "60",
            "quasi_equity_items": [], "net_financial_position": {"total": "40"},
            "debt_like_items": [], "total_sources": "100"}),
    ));
    assert_eq!(
        step_formula(&out, "Total sources (2024)"),
        "equity 60 + quasi-equity items 0 + net financial position 40 + debt-like items 0"
    );
}

/// Fourth round, audit S3: an error that names no field says which amounts were rounded as
/// they were read, since any of them may have led to it. Equity is given as M − 0.01 with
/// M = 2^96 − 1, 31 significant digits, and read as M: funds invested of 2M then equal the
/// sources as read, and the year is `FM-E008` (its totals cannot be shown), not the `FM-E026`
/// of the amounts as written. The message names the field, the value given and the value used.
#[test]
fn an_error_with_no_field_names_every_amount_rounded_on_reading() {
    let m = "79228162514264337593543950335";
    let input = reclassified_year(
        "balance_sheet",
        json!({"operating_fixed_assets": m, "operating_working_capital": {"total": m},
            "operating_provisions": "0", "non_operating_assets": [],
            "equity": "79228162514264337593543950334.99",
            "quasi_equity_items": [], "net_financial_position": {"total": m},
            "debt_like_items": []}),
    );
    let (code, message) = refused(&input);
    assert_eq!(code, "FM-E008", "{message}");
    assert!(
        message.contains(
            "; warning FM-W001: `/years/0/reclassified/balance_sheet/equity` has more digits \
             than a decimal holds: given \"79228162514264337593543950334.99\", used \
             79228162514264337593543950335"
        ),
        "{message}"
    );
}

/// R66 item 2 with a side that no decimal shows (written for the mutation run of 4198f24,
/// `reclassified.rs`, whose mutant `||` gives the same refusal: proposed as equivalent): funds
/// invested and sources are equal on exact values, M + 0.8 with
/// M = 2^96 − 1, but only the sources can be shown. Fixed assets M − 1 and working capital 1.8
/// give funds invested M + 0.8, which rounds beyond the range; the sources add equity
/// M − 6 × 10^28 to a quasi-equity total and a net financial position of 3 × 10^28 + 0.4 each,
/// shown as 3 × 10^28, so their sum shows M. A total of the sources is shown as funds invested
/// only when both sides are shown: here neither tie nor rounding difference is applied, and the
/// year ends with the `FM-E008` of the amount that cannot be shown (by hand).
#[test]
fn sources_are_not_tied_to_funds_invested_that_no_decimal_shows() {
    let m: i128 = 79228162514264337593543950335;
    let part: i128 = 30000000000000000000000000000;
    let input = reclassified_year(
        "balance_sheet",
        json!({"operating_fixed_assets": (m - 1).to_string(),
            "operating_working_capital": {"total": "1.8"}, "operating_provisions": "0",
            "non_operating_assets": [], "equity": (m - 2 * part).to_string(),
            "quasi_equity_items": [{"label": "q1", "value": part.to_string()},
                {"label": "q2", "value": "0.4"}],
            "net_financial_position": {"position": {"gross_debt": part.to_string(),
                "cash": "0", "other_items": [{"name": "x", "amount": "0.4"}]}},
            "debt_like_items": []}),
    );
    let error = run("statements.reorganise", &input).expect_err("beyond the range");
    let report = serde_json::to_value(error.to_report()).unwrap();
    assert_eq!(report["code"], "FM-E008", "{report}");
    assert_eq!(
        report["message"], "arithmetic overflow while computing addition",
        "{report}"
    );
}
