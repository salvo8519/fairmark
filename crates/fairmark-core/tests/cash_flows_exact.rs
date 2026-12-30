//! `statements.cash_flows` (SPEC-0011 R23, R24): every value exact and rounded once (AC16), and
//! values beyond the decimal range not computed, never an error (AC17). Expected values worked
//! with Python `fractions` (exact rationals) and written here with their derivation.

#[allow(dead_code)]
mod common;

use std::str::FromStr;

use rust_decimal::Decimal;
use serde_json::{json, Value};

const METHOD: &str = "statements.cash_flows";

fn d(s: &str) -> Option<Decimal> {
    Some(Decimal::from_str(s).unwrap())
}

fn dec(v: &Value) -> Option<Decimal> {
    v.as_str().map(|s| Decimal::from_str(s).unwrap())
}

/// A statutory year with every balance sheet aggregate given and every income statement item
/// zero.
fn year(date: &str, tangible: &str, c3: &str, cash: &str, debt: &str, equity: &str) -> Value {
    json!({
        "label": &date[..4],
        "date": date,
        "statutory": {
            "layout": "ordinary",
            "balance_sheet": {
                "subscribed_capital_unpaid": "0",
                "intangible_assets": {"total": "0"},
                "tangible_assets": {"total": tangible},
                "financial_fixed_assets": "0",
                "inventories": "0",
                "receivables": {"total": "0", "trade": "0"},
                "current_financial_assets": c3,
                "cash": cash,
                "prepayments_and_accrued_income": {"total": "0"},
                "equity": {"total": equity},
                "provisions": {"total": "0"},
                "employee_severance_indemnity": {"total": "0"},
                "payables": {"total": debt, "financial_debt": {"total": debt},
                    "shareholder_loans": {"total": "0"}, "trade": "0"},
                "accruals_and_deferred_income": {"total": "0"}
            },
            "income_statement": {
                "revenue": "0", "change_in_product_inventories": "0",
                "own_work_capitalised": "0", "other_revenue_and_income": "0",
                "purchases": "0", "services": "0", "use_of_third_party_assets": "0",
                "personnel_costs": "0",
                "depreciation_and_write_downs": {"depreciation_and_amortisation": "0",
                    "write_downs_of_fixed_assets": "0", "write_downs_of_receivables": "0"},
                "change_in_raw_material_inventories": "0", "provisions_for_risks": "0",
                "other_provisions": "0", "other_operating_expenses": "0",
                "income_from_equity_investments": "0",
                "other_financial_income": "0",
                "interest_and_other_financial_charges": "0",
                "exchange_gains_and_losses": "0",
                "revaluations_of_financial_assets": "0",
                "write_downs_of_financial_assets": "0",
                "income_taxes": "0",
                "profit_or_loss_for_the_year": "0"
            }
        }
    })
}

fn input(years: [Value; 2]) -> Value {
    json!({
        "years": years,
        "amounts_unit": "units",
        "treatments": {"shareholder_loans": "financial_debt"},
        "classification": {"interest_and_dividends": "operating"},
        "movements": [{"date": "2024-12-31", "disposals": {"proceeds": "0",
            "carrying_amount": "0"}, "revaluations": "0"}]
    })
}

fn check(out: &Value, id: &str) -> String {
    out["diagnostics"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id)
        .unwrap()["status"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// AC16 (R23): 2023 with tangible assets 1000, current financial assets 0.5, cash 100.5 and
/// equity 1101; 2024 with tangible assets 10^28, current financial assets 0.3, cash 200.6,
/// financial debt 10^28 and equity 200.9. By exact rationals:
/// B = −(10^28 − 1000) + 0.2 = −9999999999999999999999998999.8, which a decimal holds only to
/// the unit: −9999999999999999999999999000 (rounded once, half to even);
/// C = 10^28 + (200.9 − 1101) = 9999999999999999999999999099.9, shown 9999999999999999999999999100;
/// A = 0; the change in cash is 100.1. The totals shown add to 100, one unit of their last digit
/// away from 100.1, yet the check compares exact values and is reconciled. The reconciliation
/// with the net financial position: its lines shown add exactly to
/// 0 − 9999999999999999999999999000 + 9999999999999999999999999100 − 0 − 10^28 − 0.2 =
/// −9999999999999999999999999900.2, shown −9999999999999999999999999900; its exact value
/// −9999999999999999999999999900.1 equals minus the exact change in the net financial position
/// (−101 to 9999999999999999999999999799.1), so it is reconciled.
#[test]
fn ac16_totals_are_exact_sums_and_checks_compare_exact_values() {
    let out = common::run_ok(
        METHOD,
        &input([
            year("2023-12-31", "1000", "0.5", "100.5", "0", "1101"),
            year(
                "2024-12-31",
                "10000000000000000000000000000",
                "0.3",
                "200.6",
                "10000000000000000000000000000",
                "200.9",
            ),
        ]),
    );
    let pair = &out["value"]["pairs"][0];
    assert_eq!(dec(&pair["operating_activities"]["total"]), d("0"));
    assert_eq!(
        dec(&pair["investing_activities"]["total"]),
        d("-9999999999999999999999999000")
    );
    assert_eq!(
        dec(&pair["financing_activities"]["total"]),
        d("9999999999999999999999999100")
    );
    assert_eq!(dec(&pair["change_in_cash"]), d("100.1"));
    assert_eq!(
        dec(&pair["net_financial_position_reconciliation"]["total"]),
        d("-9999999999999999999999999900")
    );
    assert_eq!(check(&out, "change_in_cash_equals_flows"), "reconciled");
    assert_eq!(
        check(&out, "net_financial_position_reconciles"),
        "reconciled"
    );
    // A test on the rounded values shown would fail here.
    let shown: Decimal = [
        "operating_activities",
        "investing_activities",
        "financing_activities",
    ]
    .iter()
    .map(|s| dec(&pair[*s]["total"]).unwrap())
    .sum();
    assert_ne!(Some(shown), dec(&pair["change_in_cash"]));
    let conventions = common::conventions(&out).join("\n");
    assert!(conventions.contains("totals rule"), "{conventions}");
    assert!(conventions.contains("half to even") || conventions.contains("tie to the even"));
}

/// AC17 (R24): equity of −7 × 10^28 in 2023 (financial debt 7 × 10^28 + 1100, assets 1100) and
/// of 7 × 10^28 in 2024 (assets 7 × 10^28, no debt): the equity movements, 1.4 × 10^29, exceed
/// the decimal range, so `other_equity_movements`, C and the reconciliation are null with
/// `out_of_range` and the balance sheets as the inputs to change; the check is not checked; A,
/// B and the change in cash (100) are returned; no error.
#[test]
fn ac17_values_beyond_the_range_are_not_computed() {
    let out = common::run_ok(
        METHOD,
        &input([
            year(
                "2023-12-31",
                "1000",
                "0",
                "100",
                "70000000000000000000000001100",
                "-70000000000000000000000000000",
            ),
            year(
                "2024-12-31",
                "69999999999999999999999999800",
                "0",
                "200",
                "0",
                "70000000000000000000000000000",
            ),
        ]),
    );
    let pair = &out["value"]["pairs"][0];
    assert_eq!(dec(&pair["change_in_cash"]), d("100"));
    assert_eq!(dec(&pair["operating_activities"]["total"]), d("0"));
    assert_eq!(
        dec(&pair["investing_activities"]["total"]),
        d("-69999999999999999999999998800")
    );
    assert!(pair["financing_activities"]["total"].is_null());
    let entries = out["diagnostics"]["not_computed"].as_array().unwrap();
    let entry = |pointer: &str| {
        entries
            .iter()
            .find(|e| e["pointer"] == pointer)
            .unwrap_or_else(|| panic!("{pointer} not listed"))
            .clone()
    };
    let lines = pair["financing_activities"]["lines"].as_array().unwrap();
    let n = lines
        .iter()
        .position(|l| l["id"] == "other_equity_movements")
        .unwrap();
    for pointer in [
        format!("/value/pairs/0/financing_activities/lines/{n}/value"),
        "/value/pairs/0/financing_activities/total".to_owned(),
    ] {
        let e = entry(&pointer);
        assert_eq!(e["reason_code"], "out_of_range", "{pointer}");
        assert!(e["missing_any_of"].as_array().unwrap().is_empty());
        assert_eq!(
            e["inputs_to_change_pointers"],
            json!([
                "/years/0/statutory/balance_sheet",
                "/years/1/statutory/balance_sheet"
            ])
        );
    }
    assert_eq!(check(&out, "change_in_cash_equals_flows"), "not_checked");
    assert_eq!(
        check(&out, "net_financial_position_reconciles"),
        "not_checked"
    );
}

/// AC17 (R24, R19): the lines of the synthetic company fit, while taxes on EBIT of the smallest
/// decimal (a refund) make the free cash flow to the firm 362000 plus
/// 79228162514264337593543950335 plus 160000 − 280000 − 50000 + 20000, beyond the range: both
/// free cash flows are null with
/// `out_of_range`, the statement is complete and nothing is refused.
#[test]
fn ac17_a_free_cash_flow_beyond_the_range_is_not_computed() {
    let path = common::repository("tests/golden/statements.cash_flows/synthetic-ordinary.yaml");
    let case: Value = serde_norway::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut input = case["input"].clone();
    input["free_cash_flow_taxes"] = json!({
        "kind": "amounts",
        "operating_taxes": [{"date": "2024-12-31", "value": common::MIN}],
        "interest_tax_rate": "0.24"
    });
    let out = common::run_ok(METHOD, &input);
    let pair = &out["value"]["pairs"][0];
    assert!(!pair["free_cash_flow_lines"].is_null());
    assert_eq!(dec(&pair["operating_activities"]["total"]), d("382000"));
    for key in ["free_cash_flow_to_firm", "free_cash_flow_to_equity"] {
        assert!(pair[key].is_null(), "{key}");
        let e = out["diagnostics"]["not_computed"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["pointer"] == format!("/value/pairs/0/{key}"))
            .unwrap()
            .clone();
        assert_eq!(e["reason_code"], "out_of_range", "{key}");
    }
}
