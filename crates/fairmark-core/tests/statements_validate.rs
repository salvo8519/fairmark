//! Input checks of `statements.reorganise` (SPEC-0005 R2, R3, R10, R14; `statements/validate.rs`),
//! each asserted directly on its pointer and reason, so that a check removed or inverted fails
//! here and not only in the golden sweep that the mutants test profile samples (mutation run of
//! #519, December 2026).

use serde_json::{json, Value};

const METHOD: &str = "statements.reorganise";

/// Every error of a report, a single error included.
fn reports(input: &Value) -> Vec<fairmark_core::error::Details> {
    match fairmark_core::run(METHOD, &input.to_string()).expect_err("an error") {
        fairmark_core::FairmarkError::Several(s) => {
            s.errors().iter().map(|e| e.details()).collect()
        }
        other => vec![other.details()],
    }
}

/// The reason of the error at `pointer`, which must exist.
fn reason_at(input: &Value, pointer: &str) -> String {
    let all = reports(input);
    let d = all
        .iter()
        .find(|d| d.pointer.as_deref() == Some(pointer))
        .unwrap_or_else(|| panic!("no error at {pointer}: {all:?}"));
    serde_json::to_value(d.reason)
        .unwrap()
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

fn accepted(input: &Value) {
    fairmark_core::run(METHOD, &input.to_string()).unwrap_or_else(|e| panic!("{e}"));
}

/// A small statutory balance sheet that balances.
fn balance_sheet() -> Value {
    json!({
        "subscribed_capital_unpaid": "0",
        "intangible_assets": {"total": "100"},
        "tangible_assets": {"total": "900"},
        "financial_fixed_assets": "0",
        "inventories": "300",
        "receivables": {"total": "500", "beyond_one_year": "0"},
        "current_financial_assets": "0",
        "cash": "200",
        "prepayments_and_accrued_income": {"total": "0"},
        "equity": {"total": "800"},
        "provisions": {"total": "50"},
        "employee_severance_indemnity": {"total": "100"},
        "payables": {"total": "1050", "beyond_one_year": "400",
            "financial_debt": {"total": "600", "beyond_one_year": "400"},
            "shareholder_loans": {"total": "0", "beyond_one_year": "0"}},
        "accruals_and_deferred_income": {"total": "0"}
    })
}

fn year(date: Option<&str>) -> Value {
    let mut y = json!({"statutory": {"balance_sheet": balance_sheet()}});
    if let Some(d) = date {
        y["date"] = json!(d);
    }
    y
}

fn cash_entry(date: Option<&str>) -> Value {
    let mut e = json!({"kind": "operating_cash", "label": "Minimum cash", "reason": "Operations",
        "amount": "10"});
    if let Some(d) = date {
        e["date"] = json!(d);
    }
    e
}

/// R10, SPEC-0014 R22: with dated years an adjustment entry without a date is `missing`; with a
/// single undated year an entry without a date is accepted.
#[test]
fn an_adjustment_without_a_date_is_missing_only_when_the_years_are_dated() {
    let dated = json!({"years": [year(Some("2023-12-31")), year(Some("2024-12-31"))],
        "adjustments": [cash_entry(None)]});
    assert_eq!(reason_at(&dated, "/adjustments/0/date"), "missing");
    accepted(&json!({"years": [year(None)], "adjustments": [cash_entry(None)]}));
}

/// R3: a negative amount of the statutory balance sheet is refused at its pointer.
#[test]
fn a_negative_statutory_amount_is_refused() {
    let mut y = year(None);
    y["statutory"]["balance_sheet"]["cash"] = json!("-1");
    let reason = reason_at(
        &json!({"years": [y]}),
        "/years/0/statutory/balance_sheet/cash",
    );
    assert!(!reason.is_empty());
}

/// P2, R10: an interest cost is refused on a debt-like provision of `provisions` and when it is
/// negative; on the employee severance indemnity, zero or more, it is accepted.
#[test]
fn the_interest_cost_is_checked() {
    let entry = |aggregate: &str, cost: &str| {
        json!({"years": [year(None)], "adjustments": [{"kind": "debt_like_provision",
            "label": "Indemnity", "reason": "Cash settlement", "aggregate": aggregate,
            "amount": "10", "interest_cost": cost}]})
    };
    assert_eq!(
        reason_at(&entry("provisions", "1"), "/adjustments/0/interest_cost"),
        "requires"
    );
    let negative = reason_at(
        &entry("employee_severance_indemnity", "-1"),
        "/adjustments/0/interest_cost",
    );
    assert!(!negative.is_empty() && negative != "requires", "{negative}");
}

/// R14: a debt-like item of a reclassified year measured `other` needs its `basis_note`.
#[test]
fn a_reclassified_debt_like_item_measured_other_needs_its_note() {
    let input = json!({"years": [{"reclassified": {"balance_sheet": {
        "debt_like_items": [{"label": "Guarantee", "value": "10",
            "measurement_basis": "other"}]}}}]});
    assert_eq!(
        reason_at(
            &input,
            "/years/0/reclassified/balance_sheet/debt_like_items/0/basis_note"
        ),
        "missing"
    );
    let mut noted = input.clone();
    noted["years"][0]["reclassified"]["balance_sheet"]["debt_like_items"][0]["basis_note"] =
        json!("Expected cash outflow");
    accepted(&noted);
}
