//! `statements.cash_flows` version 1 (SPEC-0011 and its Amendment A of 2026-12-30): the contract
//! test of AC3, the floor and the input errors (AC12, AC13), the rows of the computability table
//! and the documented defaults (AC14), explain and determinism (AC15), zero and absent (AC18),
//! the exchange warning (AC19), a negative depreciation or interest expense (AC20), the ESMA
//! inputs (AC21) and the classification of Amendment A (AC22). Every expected value is written
//! out here, worked by hand from the synthetic company of `scripts/reference_cash_flows.py`
//! (the golden case `synthetic-ordinary.yaml`): A 382000, B −282000, C 20000, change in cash
//! 120000 for 2023 to 2024.

#[allow(dead_code)]
mod common;

use std::str::FromStr;

use rust_decimal::Decimal;
use serde_json::{json, Value};

const METHOD: &str = "statements.cash_flows";
const LATER: &str = "/years/1/statutory";

/// The input of a golden case of this method.
fn golden(name: &str) -> Value {
    let path = common::repository(&format!("tests/golden/statements.cash_flows/{name}.yaml"));
    let case: Value = serde_norway::from_str(&std::fs::read_to_string(&path).unwrap())
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    case["input"].clone()
}

/// The synthetic company of AC1.
fn company() -> Value {
    golden("synthetic-ordinary")
}

fn run(input: &Value) -> Value {
    common::run_ok(METHOD, input)
}

/// The error report of an input the method refuses.
fn refused(input: &Value) -> Value {
    let e = fairmark_core::run(METHOD, &input.to_string()).expect_err("refused");
    serde_json::to_value(e.to_report()).unwrap()
}

fn dec(v: &Value) -> Option<Decimal> {
    v.as_str().map(|s| Decimal::from_str(s).unwrap())
}

fn d(s: &str) -> Option<Decimal> {
    Some(Decimal::from_str(s).unwrap())
}

/// The line `id` of `section` of pair `p`, with its position.
fn line_at(out: &Value, p: usize, section: &str, id: &str) -> (usize, Value) {
    let lines = out["value"]["pairs"][p][section]["lines"]
        .as_array()
        .unwrap();
    lines
        .iter()
        .enumerate()
        .find(|(_, l)| l["id"] == id)
        .map(|(n, l)| (n, l.clone()))
        .unwrap_or_else(|| panic!("no line {id} in {section}: {lines:?}"))
}

/// The value of line `id` of `section` of the first pair.
fn line(out: &Value, section: &str, id: &str) -> Option<Decimal> {
    dec(&line_at(out, 0, section, id).1["value"])
}

fn has_line(out: &Value, section: &str, id: &str) -> bool {
    out["value"]["pairs"][0][section]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .any(|l| l["id"] == id)
}

fn total(out: &Value, section: &str) -> Option<Decimal> {
    dec(&out["value"]["pairs"][0][section]["total"])
}

/// The entry of `diagnostics.not_computed` at `pointer`.
fn not_computed(out: &Value, pointer: &str) -> Value {
    out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["pointer"] == pointer)
        .cloned()
        .unwrap_or_else(|| {
            panic!(
                "{pointer} not listed: {}",
                out["diagnostics"]["not_computed"]
            )
        })
}

/// The pointer of the value of line `id` of `section` of the first pair.
fn value_pointer(out: &Value, section: &str, id: &str) -> String {
    let (n, _) = line_at(out, 0, section, id);
    format!("/value/pairs/0/{section}/lines/{n}/value")
}

fn check(out: &Value, id: &str) -> String {
    out["diagnostics"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id && c["pointer"] == "/value/pairs/0")
        .unwrap_or_else(|| panic!("no check {id}"))["status"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn warnings(out: &Value) -> Vec<(String, String)> {
    out["diagnostics"]["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            (
                w["code"].as_str().unwrap().to_owned(),
                w["pointer"].as_str().unwrap_or("").to_owned(),
            )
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

/// A + B + C = change in cash for every pair whose three totals are computed.
fn assert_identity(out: &Value) {
    for pair in out["value"]["pairs"].as_array().unwrap() {
        let totals: Vec<Option<Decimal>> = [
            "operating_activities",
            "investing_activities",
            "financing_activities",
        ]
        .iter()
        .map(|s| dec(&pair[*s]["total"]))
        .collect();
        if totals.iter().all(Option::is_some) {
            let sum: Decimal = totals.iter().map(|t| t.unwrap()).sum();
            assert_eq!(Some(sum), dec(&pair["change_in_cash"]), "{pair}");
        }
    }
}

// ---------------------------------------------------------------- AC3, AC21

/// AC3 (R1): for every golden input of this method, each reorganised amount the statement shows
/// equals the output of `statements.reorganise` on the same years, treatments and adjustments.
#[test]
fn ac3_reorganised_amounts_equal_those_of_statements_reorganise() {
    let mut seen = 0;
    for file in common::golden_files() {
        let case: Value = serde_norway::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        if case["method"] != METHOD || case.get("expect_error").is_some() {
            continue;
        }
        let input = &case["input"];
        let out = run(input);
        let mut reorganise_input = json!({});
        for key in ["years", "amounts_unit", "treatments", "adjustments"] {
            if let Some(v) = input.get(key) {
                reorganise_input[key] = v.clone();
            }
        }
        let r = common::run_ok("statements.reorganise", &reorganise_input);
        for (p, pair) in out["value"]["pairs"].as_array().unwrap().iter().enumerate() {
            let later = &r["value"]["years"][p + 1];
            let profit = line_at(&out, p, "operating_activities", "profit_or_loss").1;
            assert_eq!(profit["value"], later["income_statement"]["net_income"]);
            let da = line_at(
                &out,
                p,
                "operating_activities",
                "depreciation_and_amortisation",
            )
            .1;
            assert_eq!(
                da["value"],
                later["income_statement"]["depreciation_and_amortisation"]
            );
            let taxes = line_at(&out, p, "operating_activities", "income_taxes").1;
            assert_eq!(taxes["value"], later["income_statement"]["income_taxes"]);
            assert_eq!(
                pair["operating_activities"]["profit_before_tax"],
                later["income_statement"]["profit_before_tax"]
            );
            let change = &r["value"]["changes"][p];
            if let Some(lines) = pair["free_cash_flow_lines"].as_object() {
                assert_eq!(lines["ebit"], later["income_statement"]["operating_profit"]);
                assert_eq!(
                    lines["change_in_net_working_capital"],
                    change["change_in_operating_working_capital"]
                );
            }
            if let Some(t) = dec(&pair["net_financial_position_reconciliation"]["total"]) {
                assert_eq!(
                    Some(-t),
                    dec(&change["change_in_net_financial_position"]),
                    "{file:?}"
                );
            }
            seen += 1;
        }
    }
    assert!(seen >= 9, "{seen}");
}

/// AC21 (R2; Open question 24): the ESMA inputs of the reorganisation are accepted, change no
/// line, and a convention says so only when one is given.
#[test]
fn ac21_esma_inputs_change_no_line() {
    let plain = run(&company());
    let mut input = company();
    input["net_financial_position_views"] = json!(["esma"]);
    let esma = run(&input);
    assert_eq!(plain["value"], esma["value"]);
    let says = |out: &Value| {
        common::conventions(out)
            .iter()
            .any(|c| c.contains("ESMA") && c.contains("functional net financial position"))
    };
    assert!(says(&esma));
    assert!(!says(&plain));
}

// ---------------------------------------------------------------- AC12, AC13

/// AC12 (R4): one year, two years without the cash of either year, and no profit of the later
/// year are below the floor: `FM-E027`, with the alternative sets and the fix.
#[test]
fn ac12_inputs_below_the_floor_are_refused_with_fm_e027() {
    let mut one = company();
    one["years"].as_array_mut().unwrap().truncate(1);
    one["movements"] = json!([]);
    let e = refused(&one);
    assert_eq!(e["code"], "FM-E027");
    assert!(!e["missing_any_of"].as_array().unwrap().is_empty(), "{e}");
    assert!(e["fix"].as_str().is_some_and(|f| !f.is_empty()), "{e}");

    let mut no_cash = company();
    for i in 0..2 {
        no_cash["years"][i]["statutory"]["balance_sheet"]
            .as_object_mut()
            .unwrap()
            .remove("cash");
        no_cash["years"][i]["statutory"]["balance_sheet"]
            .as_object_mut()
            .unwrap()
            .remove("total_assets");
    }
    let e = refused(&no_cash);
    assert_eq!(e["code"], "FM-E027");
    let sets = e["missing_any_of"].to_string();
    assert!(
        sets.contains("/years/0/statutory/balance_sheet/cash"),
        "{e}"
    );
    assert!(
        sets.contains("/years/1/statutory/balance_sheet/cash"),
        "{e}"
    );

    let mut no_profit = company();
    no_profit["years"][1]["statutory"]
        .as_object_mut()
        .unwrap()
        .remove("income_statement");
    let e = refused(&no_profit);
    assert_eq!(e["code"], "FM-E027");
    assert!(
        e["missing_any_of"]
            .to_string()
            .contains("/years/1/statutory/income_statement/profit_or_loss_for_the_year"),
        "{e}"
    );
}

/// AC12: years without dates and an ambiguous unit are refused with the codes of the
/// `statements.reorganise` contract.
#[test]
fn ac12_dates_and_unit_follow_the_reorganise_contract() {
    let reorganise_code = |input: &Value| {
        let mut r = json!({});
        for key in ["years", "amounts_unit", "treatments"] {
            if let Some(v) = input.get(key) {
                r[key] = v.clone();
            }
        }
        fairmark_core::run("statements.reorganise", &r.to_string())
            .expect_err("refused")
            .code()
    };
    let mut undated = company();
    undated["years"][0].as_object_mut().unwrap().remove("date");
    undated["movements"] = json!([]);
    assert_eq!(refused(&undated)["code"], reorganise_code(&undated));
    let mut unit = company();
    unit["amounts_unit"] = json!("hundreds");
    assert_eq!(refused(&unit)["code"], reorganise_code(&unit));
}

/// AC13 (R9): a movement date that is not the later date of a pair, a date given twice and a
/// negative amount are `FM-E001` with the pointer.
#[test]
fn ac13_movements_are_validated() {
    let mut early = company();
    early["movements"][0]["date"] = json!("2023-12-31");
    let e = refused(&early);
    assert_eq!(e["code"], "FM-E001");
    assert_eq!(e["pointer"], "/movements/0/date");
    assert_eq!(e["expected"], json!(["2024-12-31"]));

    let mut twice = company();
    let first = twice["movements"][0].clone();
    twice["movements"].as_array_mut().unwrap().push(first);
    let e = refused(&twice);
    assert_eq!(e["code"], "FM-E001");
    assert_eq!(e["pointer"], "/movements/1/date");

    let mut negative = company();
    negative["movements"][0]["interest_paid"] = json!("-1");
    let e = refused(&negative);
    assert_eq!(e["code"], "FM-E001");
    assert_eq!(e["pointer"], "/movements/0/interest_paid");
}

/// AC13 (R10): a disposal whose carrying amount leaves a gross investment below zero is
/// `FM-E026` with both sides. B.II falls by 620000 in 2024 (the equity with it): the gross
/// investment is −500000 + 160000 − 0 + 20000 = −320000.
#[test]
fn ac13_a_gross_investment_below_zero_is_fm_e026() {
    let mut input = company();
    let bs = &mut input["years"][1]["statutory"]["balance_sheet"];
    bs["tangible_assets"] = json!({"total": "280000"});
    bs["total_assets"] = json!("1965000");
    bs["total_liabilities_and_equity"] = json!("1965000");
    bs["equity"]["total"] = json!("510000");
    bs["equity"]["other_reserves"] = json!("-50000");
    let e = refused(&input);
    assert_eq!(e["code"], "FM-E026", "{e}");
    let pointers = e["pointers"].to_string();
    assert!(
        pointers.contains("/movements/0/disposals/carrying_amount"),
        "{e}"
    );
    assert!(pointers.contains("tangible_assets"), "{e}");
}

/// R10: loans raised and repaid given together must equal the change in financial debt
/// (`FM-E026`); one given alone implies the other, and the relation is reconciled.
#[test]
fn loans_raised_and_repaid_reconcile_with_the_change_in_debt() {
    let out = run(&company());
    assert_eq!(check(&out, "loans_within_change"), "reconciled");
    let mut only_raised = company();
    only_raised["movements"][0]
        .as_object_mut()
        .unwrap()
        .remove("loans_repaid");
    let out = run(&only_raised);
    let details = &out["value"]["pairs"][0]["financing_activities"]["details"];
    assert_eq!(details[0]["id"], "loans_raised");
    assert_eq!(dec(&details[0]["value"]), d("200000"));
    assert_eq!(details[1]["id"], "loans_repaid");
    assert_eq!(dec(&details[1]["value"]), d("-150000"));
    let mut differ = company();
    differ["movements"][0]["loans_repaid"] = json!("100000");
    assert_eq!(refused(&differ)["code"], "FM-E026");
    let mut none = company();
    let m = none["movements"][0].as_object_mut().unwrap();
    m.remove("loans_raised");
    m.remove("loans_repaid");
    assert_eq!(check(&run(&none), "loans_within_change"), "not_checked");
}

// ---------------------------------------------------------------- AC14

/// AC14: item 20 not given: `income_taxes`, line 1 and A are not computed; the change in cash
/// is.
#[test]
fn ac14_income_taxes_missing() {
    let mut input = company();
    let inc = input["years"][1]["statutory"]["income_statement"]
        .as_object_mut()
        .unwrap();
    inc.remove("income_taxes");
    let out = run(&input);
    assert_eq!(line(&out, "operating_activities", "income_taxes"), None);
    let e = not_computed(
        &out,
        &value_pointer(&out, "operating_activities", "income_taxes"),
    );
    assert_eq!(e["reason_code"], "missing_input");
    assert!(e["missing_any_of"]
        .to_string()
        .contains(&format!("{LATER}/income_statement/income_taxes")));
    assert_eq!(
        dec(&out["value"]["pairs"][0]["operating_activities"]["line_1"]),
        None
    );
    assert_eq!(total(&out, "operating_activities"), None);
    assert_eq!(
        dec(&out["value"]["pairs"][0]["change_in_cash"]),
        d("120000")
    );
    assert_eq!(check(&out, "change_in_cash_equals_flows"), "not_checked");
}

/// AC14: C15 not given: `dividends_received` and A are not computed.
#[test]
fn ac14_dividends_missing() {
    let mut input = company();
    input["years"][1]["statutory"]["income_statement"]
        .as_object_mut()
        .unwrap()
        .remove("income_from_equity_investments");
    let out = run(&input);
    assert_eq!(
        line(&out, "operating_activities", "dividends_received"),
        None
    );
    let e = not_computed(
        &out,
        &value_pointer(&out, "operating_activities", "dividends_received"),
    );
    assert!(e["missing_any_of"]
        .to_string()
        .contains("income_from_equity_investments"));
    assert_eq!(total(&out, "operating_activities"), None);
}

/// AC14: the trade part of receivables not given in 2023: the trade receivables line is not
/// computed, its amount stays in the residual line, and A is unchanged (382000).
#[test]
fn ac14_trade_parts_missing_stay_in_the_residual_line() {
    let mut input = company();
    input["years"][0]["statutory"]["balance_sheet"]["receivables"]
        .as_object_mut()
        .unwrap()
        .remove("trade");
    let out = run(&input);
    assert_eq!(
        line(&out, "operating_activities", "change_in_trade_receivables"),
        None
    );
    let e = not_computed(
        &out,
        &value_pointer(&out, "operating_activities", "change_in_trade_receivables"),
    );
    assert_eq!(e["reason_code"], "missing_input");
    assert!(e["missing_any_of"]
        .to_string()
        .contains("/years/0/statutory/balance_sheet/receivables/trade"));
    // −10000 − 50000: the trade receivables (−50000) are now in the residual line.
    assert_eq!(
        line(
            &out,
            "operating_activities",
            "other_changes_in_working_capital"
        ),
        d("-60000")
    );
    assert_eq!(total(&out, "operating_activities"), d("382000"));
    assert_identity(&out);
}

/// AC14: inventories not given in 2024: the inventories line and the residual line are not
/// computed, and so are line 3 and A.
#[test]
fn ac14_inventories_missing_stop_line_3() {
    let mut input = company();
    let bs = input["years"][1]["statutory"]["balance_sheet"]
        .as_object_mut()
        .unwrap();
    bs.remove("inventories");
    bs.remove("total_assets");
    let out = run(&input);
    assert_eq!(
        line(&out, "operating_activities", "change_in_inventories"),
        None
    );
    assert_eq!(
        line(
            &out,
            "operating_activities",
            "other_changes_in_working_capital"
        ),
        None
    );
    assert_eq!(
        dec(&out["value"]["pairs"][0]["operating_activities"]["line_3"]),
        None
    );
    assert_eq!(total(&out, "operating_activities"), None);
}

/// AC14: B.III not given in 2023: its line and B are not computed.
#[test]
fn ac14_financial_fixed_assets_missing_stop_b() {
    let mut input = company();
    let bs = input["years"][0]["statutory"]["balance_sheet"]
        .as_object_mut()
        .unwrap();
    bs.remove("financial_fixed_assets");
    bs.remove("total_assets");
    let out = run(&input);
    assert_eq!(
        line(
            &out,
            "investing_activities",
            "change_in_financial_fixed_assets"
        ),
        None
    );
    assert_eq!(total(&out, "investing_activities"), None);
}

/// AC14 (R11, Amendment A.7): interest paid not given under `operating`: its line is null with
/// the movement pointer, and A is unchanged; under `by_source`, A and C are not computed, B is
/// (interest and dividends received are given), and the change in cash is.
#[test]
fn ac14_cash_amounts_not_given() {
    let mut input = company();
    input["movements"][0]
        .as_object_mut()
        .unwrap()
        .remove("interest_paid");
    let out = run(&input);
    assert_eq!(line(&out, "operating_activities", "interest_paid"), None);
    let e = not_computed(
        &out,
        &value_pointer(&out, "operating_activities", "interest_paid"),
    );
    assert_eq!(e["missing_any_of"], json!([["/movements/0/interest_paid"]]));
    assert_eq!(total(&out, "operating_activities"), d("382000"));
    assert_identity(&out);

    input["classification"]["interest_and_dividends"] = json!("by_source");
    let out = run(&input);
    assert_eq!(total(&out, "operating_activities"), None);
    assert_eq!(total(&out, "financing_activities"), None);
    assert_eq!(total(&out, "investing_activities"), d("-274000"));
    assert_eq!(
        dec(&out["value"]["pairs"][0]["change_in_cash"]),
        d("120000")
    );
}

/// AC14 (R11, Amendment A.4): use of provisions not given: `change_in_provisions` is the net
/// change (20000), `use_of_provisions` is null, and A is unchanged.
#[test]
fn ac14_use_of_provisions_not_given() {
    let mut input = company();
    input["movements"][0]
        .as_object_mut()
        .unwrap()
        .remove("use_of_provisions");
    let out = run(&input);
    assert_eq!(
        line(&out, "operating_activities", "change_in_provisions"),
        d("20000")
    );
    assert_eq!(
        line(&out, "operating_activities", "use_of_provisions"),
        None
    );
    assert_eq!(total(&out, "operating_activities"), d("382000"));
}

/// AC14, the documented defaults: classification, disposals and revaluations, each in
/// `meta.defaults_applied` with its warning (the revaluation warning only when A.III rises).
#[test]
fn ac14_documented_defaults_are_listed_with_their_warnings() {
    let mut input = company();
    input.as_object_mut().unwrap().remove("classification");
    let m = input["movements"][0].as_object_mut().unwrap();
    m.remove("disposals");
    m.remove("revaluations");
    let out = run(&input);
    let listed = defaults(&out);
    for p in [
        "/classification/interest_and_dividends",
        "/movements/0/disposals",
        "/movements/0/revaluations",
    ] {
        assert!(listed.contains(&p.to_owned()), "{p}: {listed:?}");
    }
    let w = warnings(&out);
    assert!(w.contains(&(
        "FM-W024".to_owned(),
        "/classification/interest_and_dividends".to_owned()
    )));
    assert!(w.contains(&("FM-W025".to_owned(), "/value/pairs/0".to_owned())));
    assert!(!w.iter().any(|(c, _)| c == "FM-W026"), "{w:?}");
    // No disposals: the gain of 10000 stays in A, B is 10000 lower.
    assert_eq!(total(&out, "operating_activities"), d("392000"));
    assert_eq!(total(&out, "investing_activities"), d("-292000"));
    assert_identity(&out);
}

/// Amendment A.2: without any movement, an entry of only the later date is filled in, so that
/// the defaults are named; an explicit entry is never changed.
#[test]
fn a_movement_entry_is_filled_in_for_the_defaults() {
    let mut input = company();
    input.as_object_mut().unwrap().remove("movements");
    let out = run(&input);
    let listed = defaults(&out);
    assert!(
        listed.contains(&"/movements/0/disposals".to_owned()),
        "{listed:?}"
    );
    assert!(listed.contains(&"/movements/0/revaluations".to_owned()));
    assert_eq!(
        dec(&out["value"]["pairs"][0]["change_in_cash"]),
        d("120000")
    );
}

// ---------------------------------------------------------------- AC15

/// The value of the right-hand side of a step formula: decimals joined by `+` and `−`, a
/// negative operand between parentheses.
fn evaluate(formula: &str) -> Decimal {
    let rhs = formula.rsplit(" = ").next().unwrap();
    let mut sum = Decimal::ZERO;
    let mut sign = Decimal::ONE;
    for token in rhs.split_whitespace() {
        match token {
            "+" => sign = Decimal::ONE,
            "−" => sign = -Decimal::ONE,
            t => {
                let v = Decimal::from_str(t.trim_start_matches('(').trim_end_matches(')'))
                    .unwrap_or_else(|_| panic!("not a number: {t} in {formula}"));
                sum += sign * v;
                sign = Decimal::ONE;
            }
        }
    }
    sum
}

/// AC15 (R20): every line computed has a step, labelled with its id, whose value is the line;
/// every step can be recomputed from the values it writes.
#[test]
fn ac15_every_line_has_a_recomputable_step() {
    let out = run(&company());
    let steps = out["explain"]["steps"].as_array().unwrap();
    for step in steps {
        let value = dec(&step["value"]).unwrap();
        assert_eq!(
            evaluate(step["formula"].as_str().unwrap()),
            value,
            "{}",
            step["label"]
        );
    }
    let pair = &out["value"]["pairs"][0];
    for section in [
        "operating_activities",
        "investing_activities",
        "financing_activities",
        "non_cash_transactions",
        "net_financial_position_reconciliation",
    ] {
        for l in pair[section]["lines"].as_array().unwrap() {
            let Some(v) = dec(&l["value"]) else { continue };
            let id = l["id"].as_str().unwrap();
            assert!(
                steps.iter().any(
                    |s| s["label"].as_str().unwrap().contains(&format!("`{id}`"))
                        && dec(&s["value"]) == Some(v)
                ),
                "{section} {id}"
            );
        }
    }
}

/// AC15: the conventions of the table appear when they apply; two runs are identical; the
/// schemas have no boolean.
#[test]
fn ac15_conventions_determinism_and_no_boolean() {
    let out = run(&company());
    let conventions = common::conventions(&out).join("\n");
    for text in [
        "OIC 10",
        "indirect method",
        "C.IV in full",
        "interest_and_dividends `operating`",
        "income taxes in operating activities",
        "dividends paid in financing activities",
        "non-cash transactions",
        "exchange rates",
        "totals rule",
        "statements.reorganise version 6",
        "dcf.free_cash_flows version 5",
    ] {
        assert!(conventions.contains(text), "{text}:\n{conventions}");
    }
    assert_eq!(run(&company()), out);
    for schema in [
        fairmark_core::registry::input_schema(METHOD).unwrap(),
        fairmark_core::registry::output_schema(METHOD).unwrap(),
    ] {
        assert!(
            !schema.to_string().contains("\"boolean\""),
            "a boolean in the schema"
        );
    }
}

// ---------------------------------------------------------------- AC18

/// AC18 (R25): two identical balance sheets give every change line as 0, not null, and both
/// checks reconciled.
#[test]
fn ac18_identical_balance_sheets_give_zero_changes() {
    let mut input = company();
    let earlier = input["years"][0]["statutory"]["balance_sheet"].clone();
    input["years"][1]["statutory"]["balance_sheet"] = earlier;
    input["movements"] = json!([]);
    let out = run(&input);
    for id in [
        "change_in_provisions",
        "change_in_inventories",
        "change_in_trade_receivables",
        "change_in_trade_payables",
        "change_in_prepayments_and_accrued_income",
        "change_in_accruals_and_deferred_income",
    ] {
        assert_eq!(line(&out, "operating_activities", id), d("0"), "{id}");
    }
    for id in [
        "change_in_financial_fixed_assets",
        "change_in_current_financial_assets",
    ] {
        assert_eq!(
            line(&out, "investing_activities", id),
            if id == "change_in_financial_fixed_assets" {
                d("-2000")
            } else {
                d("0")
            },
            "{id}"
        );
    }
    assert_eq!(dec(&out["value"]["pairs"][0]["change_in_cash"]), d("0"));
    assert_eq!(check(&out, "change_in_cash_equals_flows"), "reconciled");
    assert_eq!(
        check(&out, "net_financial_position_reconciles"),
        "reconciled"
    );
    assert_identity(&out);
}

/// AC18: a movement given as 0 gives its line as 0; without a `lease` adjustment the lease
/// principal repaid is 0 with a convention and no default.
#[test]
fn ac18_a_zero_given_is_a_value_and_no_lease_is_a_fact() {
    let out = run(&company());
    assert_eq!(line(&out, "financing_activities", "capital_repaid"), d("0"));
    assert_eq!(
        line(&out, "financing_activities", "lease_principal_repaid"),
        d("0")
    );
    assert!(common::conventions(&out)
        .iter()
        .any(|c| c.contains("no `lease` adjustment")));
    assert!(!defaults(&out).iter().any(|p| p.contains("lease")));
}

/// AC18: a year without an income statement gives null, with `missing_input`, for every line
/// that reads it: the second pair of the three-year company without its 2025 income statement.
#[test]
fn ac18_a_year_without_income_statement_gives_null_lines() {
    let mut input = golden("three-years");
    input["years"][2]["statutory"]
        .as_object_mut()
        .unwrap()
        .remove("income_statement");
    let out = run(&input);
    let (n, l) = line_at(&out, 1, "operating_activities", "profit_or_loss");
    assert!(l["value"].is_null());
    let e = not_computed(
        &out,
        &format!("/value/pairs/1/operating_activities/lines/{n}/value"),
    );
    assert_eq!(e["reason_code"], "missing_input");
    assert!(!out["value"]["pairs"][0]["operating_activities"]["total"].is_null());
}

/// AC18: no result of a golden case of this method has an entry `not_defined` or
/// `not_representable`.
#[test]
fn ac18_no_golden_result_is_not_defined() {
    for file in common::golden_files() {
        let case: Value = serde_norway::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        if case["method"] != METHOD || case.get("expect_error").is_some() {
            continue;
        }
        let out = run(&case["input"]);
        let text = out["diagnostics"]["not_computed"].to_string();
        assert!(!text.contains("not_defined"), "{file:?}");
        assert!(!text.contains("not_representable"), "{file:?}");
    }
}

// ---------------------------------------------------------------- AC19

/// One change of the income statement of 2024.
type Setter<'a> = dyn Fn(&mut serde_json::Map<String, Value>) + 'a;

/// AC19 (R26): C17-bis given and not zero, and derived from its parts and not zero, give the
/// warning once; given as zero, derived as zero, and neither given nor derivable give none; the
/// limitation is stated in all five cases. The income statement stays consistent: a C17-bis of
/// 1000 raises the profit before tax to 329000 and the taxes to 69000.
#[test]
fn ac19_the_exchange_warning() {
    let with = |set: &Setter<'_>| {
        let mut input = company();
        let inc = input["years"][1]["statutory"]["income_statement"]
            .as_object_mut()
            .unwrap();
        set(inc);
        run(&input)
    };
    let nonzero = |inc: &mut serde_json::Map<String, Value>| {
        inc.insert("profit_before_tax".into(), json!("329000"));
        inc.insert("income_taxes".into(), json!("69000"));
    };
    let cases: [(&Setter<'_>, usize); 5] = [
        (
            &|inc| {
                inc.insert("exchange_gains_and_losses".into(), json!("1000"));
                nonzero(inc);
            },
            1,
        ),
        (
            &|inc| {
                inc.remove("exchange_gains_and_losses");
                inc.insert("exchange_gains".into(), json!("3000"));
                inc.insert("exchange_losses".into(), json!("2000"));
                nonzero(inc);
            },
            1,
        ),
        (&|_| {}, 0),
        (
            &|inc| {
                inc.remove("exchange_gains_and_losses");
                inc.insert("exchange_gains".into(), json!("2000"));
                inc.insert("exchange_losses".into(), json!("2000"));
            },
            0,
        ),
        (
            &|inc| {
                inc.remove("exchange_gains_and_losses");
            },
            0,
        ),
    ];
    for (n, (set, count)) in cases.iter().enumerate() {
        let out = with(set);
        let found = warnings(&out)
            .iter()
            .filter(|(c, p)| c == "FM-W027" && p == "/value/pairs/0")
            .count();
        assert_eq!(found, *count, "case {n}");
        assert!(
            common::conventions(&out)
                .iter()
                .any(|c| c.contains("effect of exchange rates on cash is not separated")),
            "case {n}"
        );
    }
}

// ---------------------------------------------------------------- AC20

/// AC20 (R19; Open question 23): a negative depreciation and amortisation as reorganised, and
/// a negative interest expense, give the free cash flow lines and both free cash flows null with
/// `not_applicable`; the statement is complete and nothing is refused. The income statements
/// stay consistent: B10 a, b of −20000 lowers the costs by 170000 (profit before tax 498000,
/// taxes 238000); C17 of −5000 raises the profit before tax to 373000 (taxes 113000).
#[test]
fn ac20_negative_lines_of_the_free_cash_flows() {
    let mut da = company();
    let inc = &mut da["years"][1]["statutory"]["income_statement"];
    inc["depreciation_and_write_downs"]["depreciation_and_amortisation"] = json!("-20000");
    inc["depreciation_and_write_downs"]["total"] = json!("-6000");
    inc["profit_before_tax"] = json!("498000");
    inc["income_taxes"] = json!("238000");
    let mut interest = company();
    let inc = &mut interest["years"][1]["statutory"]["income_statement"];
    inc["interest_and_other_financial_charges"] = json!("-5000");
    inc["profit_before_tax"] = json!("373000");
    inc["income_taxes"] = json!("113000");
    for (input, what) in [(da, "depreciation"), (interest, "interest")] {
        let out = run(&input);
        let pair = &out["value"]["pairs"][0];
        for key in [
            "free_cash_flow_lines",
            "free_cash_flow_to_firm",
            "free_cash_flow_to_equity",
        ] {
            assert!(pair[key].is_null(), "{what} {key}");
            let e = not_computed(&out, &format!("/value/pairs/0/{key}"));
            assert_eq!(e["reason_code"], "not_applicable", "{what} {key}");
            assert!(e["reason"].as_str().unwrap().contains("negative"), "{e}");
            assert!(e["missing_any_of"].as_array().unwrap().is_empty());
        }
        assert!(!pair["operating_activities"]["total"].is_null(), "{what}");
        assert_identity(&out);
    }
}

// ---------------------------------------------------------------- AC22 (Amendment A)

/// One adjustment for 2024 added to the company.
fn with_adjustment(adjustment: Value) -> Value {
    let mut input = company();
    input["adjustments"] = json!([adjustment]);
    input
}

fn adjustment(kind: &str, amount: &str, extra: Value) -> Value {
    let mut a = json!({"kind": kind, "date": "2024-12-31", "label": "Part", "reason": "Test",
        "amount": amount});
    for (k, v) in extra.as_object().unwrap() {
        a[k] = v.clone();
    }
    a
}

/// AC22 (A1, A3): a financial receivable moves to B on its own line; a non-operating part of
/// receivables moves to B on the line of other non-operating assets; A + B + C still equals
/// the change in cash.
#[test]
fn ac22_receivables_moved_by_adjustments_are_investing() {
    let out = run(&with_adjustment(adjustment(
        "financial_receivable",
        "30000",
        json!({"maturity": "within_one_year"}),
    )));
    assert_eq!(
        line(
            &out,
            "investing_activities",
            "change_in_financial_receivables"
        ),
        d("-30000")
    );
    assert_eq!(total(&out, "investing_activities"), d("-312000"));
    assert_eq!(total(&out, "operating_activities"), d("412000"));
    assert_identity(&out);
    let out = run(&with_adjustment(adjustment(
        "non_operating_asset",
        "20000",
        json!({"aggregate": "receivables"}),
    )));
    assert_eq!(
        line(
            &out,
            "investing_activities",
            "change_in_other_non_operating_assets"
        ),
        d("-20000")
    );
    assert_identity(&out);
}

/// AC22 (A1): intercompany financing received is financing, within the change in financial
/// debt (50000 + 40000).
#[test]
fn ac22_intercompany_financing_is_financing() {
    let mut input = with_adjustment(adjustment(
        "intercompany_financing",
        "40000",
        json!({"counterparty": "parents", "maturity": "within_one_year"}),
    ));
    input["years"][1]["statutory"]["balance_sheet"]["payables"]["to_parents"] = json!("40000");
    let out = run(&input);
    assert_eq!(
        line(&out, "financing_activities", "change_in_financial_debt"),
        d("90000")
    );
    assert_eq!(total(&out, "financing_activities"), d("60000"));
    assert_eq!(total(&out, "operating_activities"), d("342000"));
    assert_identity(&out);
}

/// AC22 (A1): accrued interest, tax instalments and non-current trade payables stay in the
/// working capital of A: the statement equals the one without the adjustment.
#[test]
fn ac22_operating_adjustments_change_no_line() {
    let base = run(&company());
    for adjustment in [
        adjustment("accrued_interest", "5000", json!({})),
        adjustment(
            "tax_instalments",
            "10000",
            json!({"maturity": "beyond_one_year"}),
        ),
        adjustment("non_current_trade_payables", "10000", json!({})),
    ] {
        let out = run(&with_adjustment(adjustment.clone()));
        for section in [
            "operating_activities",
            "investing_activities",
            "financing_activities",
        ] {
            assert_eq!(
                out["value"]["pairs"][0][section], base["value"]["pairs"][0][section],
                "{adjustment} {section}"
            );
        }
    }
}

/// AC22 (A2): B.III treated as `operating` is counted once: B is the same as with the treatment
/// `financial_asset`, and the free cash flow capital expenditure includes it (280000 + 20000).
#[test]
fn ac22_operating_financial_fixed_assets_are_counted_once() {
    let mut input = company();
    input["treatments"]["financial_fixed_assets"] = json!("operating");
    let out = run(&input);
    assert_eq!(
        line(
            &out,
            "investing_activities",
            "net_investment_in_fixed_assets"
        ),
        d("-270000")
    );
    assert_eq!(total(&out, "investing_activities"), d("-282000"));
    assert_eq!(
        dec(&out["value"]["pairs"][0]["free_cash_flow_lines"]["capital_expenditure"]),
        d("300000")
    );
    assert_identity(&out);
}

/// The company with a derivative liability of 5000 within the provisions of 2024.
fn with_derivative() -> Value {
    let mut input = company();
    input["years"][1]["statutory"]["balance_sheet"]["provisions"]
        ["of_which_derivative_liabilities"] = json!("5000");
    input["treatments"]["derivative_liabilities"] = json!("financial_liability");
    input
}

/// AC22 (A4): derivatives given without their section: the line and the three totals are not
/// computed, `choice_required` with the three values; the change in cash is computed.
#[test]
fn ac22_derivatives_need_their_section() {
    let out = run(&with_derivative());
    for section in [
        "operating_activities",
        "investing_activities",
        "financing_activities",
    ] {
        assert_eq!(total(&out, section), None, "{section}");
        let e = not_computed(&out, &format!("/value/pairs/0/{section}/total"));
        assert_eq!(e["reason_code"], "choice_required");
        assert_eq!(
            e["permitted"][0]["values"],
            json!(["operating", "investing", "financing"])
        );
        assert_eq!(
            e["permitted"][0]["pointer"],
            "/classification/hedging_derivatives"
        );
    }
    assert_eq!(
        dec(&out["value"]["pairs"][0]["change_in_cash"]),
        d("120000")
    );
}

/// AC22 (A4 item 2): with the section `financing`, the derivative line (+5000) is in C and the
/// provisions of A are 5000 lower.
#[test]
fn ac22_derivatives_in_their_section() {
    let mut input = with_derivative();
    input["classification"]["hedging_derivatives"] = json!("financing");
    let out = run(&input);
    assert_eq!(
        line(&out, "financing_activities", "hedging_derivatives"),
        d("5000")
    );
    assert!(!has_line(
        &out,
        "operating_activities",
        "hedging_derivatives"
    ));
    assert_eq!(total(&out, "operating_activities"), d("377000"));
    assert_eq!(total(&out, "financing_activities"), d("25000"));
    assert_identity(&out);
}

/// AC22 (A4 item 1): with A.VII given in both years (0, then −5000), the derivative line is
/// 5000 − 5000 = 0, the change in A.VII is out of the equity movements and listed among the
/// non-cash transactions.
#[test]
fn ac22_the_hedging_reserve_is_not_cash() {
    let mut input = with_derivative();
    input["classification"]["hedging_derivatives"] = json!("financing");
    input["years"][0]["statutory"]["balance_sheet"]["equity"]["cash_flow_hedge_reserve"] =
        json!("0");
    let eq = &mut input["years"][1]["statutory"]["balance_sheet"]["equity"];
    eq["cash_flow_hedge_reserve"] = json!("-5000");
    eq["other_reserves"] = json!("575000");
    let out = run(&input);
    assert_eq!(
        line(&out, "financing_activities", "hedging_derivatives"),
        d("0")
    );
    assert_eq!(
        line(&out, "financing_activities", "other_equity_movements"),
        d("5000")
    );
    assert!(out["value"]["pairs"][0]["non_cash_transactions"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .any(|l| l["id"] == "change_in_cash_flow_hedge_reserve" && dec(&l["value"]) == d("-5000")));
    assert_identity(&out);
}

/// AC22 (A4 item 3): A.VII alone changes nothing and needs no section.
#[test]
fn ac22_the_hedging_reserve_alone_changes_nothing() {
    let base = run(&company());
    let mut input = company();
    input["years"][0]["statutory"]["balance_sheet"]["equity"]["cash_flow_hedge_reserve"] =
        json!("0");
    let eq = &mut input["years"][1]["statutory"]["balance_sheet"]["equity"];
    eq["cash_flow_hedge_reserve"] = json!("-5000");
    eq["other_reserves"] = json!("575000");
    let out = run(&input);
    assert_eq!(out["value"]["pairs"], base["value"]["pairs"]);
}
