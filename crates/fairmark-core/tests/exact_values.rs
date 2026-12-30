//! Issue #561 (maintainer decisions of 2026-12-25): every closed formula is computed exactly
//! and rounded once, and every total that the explain shows line by line is the exact sum of
//! the values shown on its lines, rounded once (ADR 0019 decision 8; the totals rule). One
//! test per method whose results change, written before the code.
//!
//! Expected values are computed independently with Python `fractions.Fraction` (exact) and one
//! rounding to the decimal type, half to even, at the largest scale up to 28 whose mantissa fits
//! 96 bits (`decimal` at 60 digits for the text), never read from the engine. Each test also
//! names the value of the version before, the one rounding after each operation, computed the
//! same way. Every input is a decimal as given (at most 28 decimal places and 96 bits of
//! mantissa), so nothing is rounded on reading.

use std::str::FromStr;

use fairmark_core::run;
use rust_decimal::Decimal;
use serde_json::{json, Value};

fn ok(id: &str, input: &Value) -> Value {
    run(id, &input.to_string()).unwrap_or_else(|e| panic!("{id}: {} {e}", e.code()))
}

fn d(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

/// The value at a JSON pointer of the result, as a decimal.
fn at(out: &Value, pointer: &str) -> Decimal {
    let v = out
        .pointer(pointer)
        .unwrap_or_else(|| panic!("no {pointer} in {}", out["value"]));
    d(v.as_str()
        .unwrap_or_else(|| panic!("{pointer} is not a decimal: {v}")))
}

fn step<'a>(out: &'a Value, label: &str) -> &'a Value {
    out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["label"] == label)
        .unwrap_or_else(|| panic!("no step {label:?}"))
}

fn step_value(out: &Value, label: &str) -> Decimal {
    d(step(out, label)["value"].as_str().unwrap())
}

fn version(out: &Value) -> &str {
    out["meta"]["method_version"].as_str().unwrap()
}

/// The conventions name the rounding of the method (constitution II).
fn states_the_rounding(out: &Value, phrase: &str) {
    let conventions = out["explain"]["conventions"].as_array().unwrap();
    assert!(
        conventions.iter().any(|c| {
            let c = c.as_str().unwrap();
            c.contains(phrase) && c.contains("rounded once")
        }),
        "no convention with {phrase:?}: {conventions:?}"
    );
}

// ---------------------------------------------------------------- terminal value

/// R-561 reproducer of the numerical audit of 2026-12-25: r − g was rounded before the
/// division (9 − 10^-28 is not a decimal), so version 2 gave 7752.528407944444444444444446.
#[test]
fn gordon_divides_by_the_exact_spread() {
    let out = ok(
        "tv.gordon",
        &json!({"rate": "9", "growth": "0.0000000000000000000000000001",
                "last_flow": "69772.755671500000000000000007"}),
    );
    assert_eq!(
        at(&out, "/value/next_flow"),
        d("69772.755671500000000000000014")
    );
    assert_eq!(
        at(&out, "/value/terminal_value"),
        d("7752.5284079444444444444444461")
    );
    assert_eq!(version(&out), "3");
    states_the_rounding(
        &out,
        "closed formulas: the flow at N + 1 and the terminal value",
    );
}

/// The same reproducer through `dcf.fcfe` (the case of the audit): the terminal value of the
/// nested technique is exact and rounded once.
#[test]
fn the_dcf_nests_the_exact_gordon_value() {
    let out = ok(
        "dcf.fcfe",
        &json!({"stages": [{"flows": ["69772.755671500000000000000007"]}],
                "cost_of_equity": "9",
                "terminal": {"tv.gordon": {"growth": "0.0000000000000000000000000001",
                                           "first_flow": "last_flow_grown"}}}),
    );
    assert_eq!(
        step_value(&out, "Terminal value: Terminal value at N"),
        d("7752.5284079444444444444444461")
    );
    assert_eq!(version(&out), "7");
}

/// Version 2: stable 109.84045071505112322931430144, extra 16.401515265143380391707565372,
/// terminal value 126.24196598019450362102186681.
#[test]
fn h_model_values_are_exact_and_their_total_is_rounded_once() {
    let out = ok(
        "tv.h_model",
        &json!({"last_flow": "469.30482500558439315175217426", "short_term_growth": "0.9",
                "long_term_growth": "0.768", "half_life": "2",
                "rate": "8.321965093992258605988054"}),
    );
    assert_eq!(
        at(&out, "/value/stable_growth_value"),
        d("109.84045071505112322931430143")
    );
    assert_eq!(
        at(&out, "/value/extra_growth_value"),
        d("16.401515265143380391707565373")
    );
    assert_eq!(
        at(&out, "/value/terminal_value"),
        d("126.2419659801945036210218668")
    );
    assert_eq!(version(&out), "3");
    states_the_rounding(&out, "totals rule: the terminal value");
}

/// Reinvestment rate 0.0689742403121245627156767591 and free cash flow
/// 51686.491325544325336319676444 (unchanged); version 2 rounded r − g first: terminal value
/// 5663.7622417445105747172582113.
#[test]
fn value_driver_divides_by_the_exact_spread() {
    let out = ok(
        "tv.value_driver",
        &json!({"nopat_next": "55515.6404511",
                "growth": "0.2552046891548608820480040086", "ronic": "3.7",
                "rate": "9.3810276173475935514"}),
    );
    assert_eq!(
        at(&out, "/value/next_free_cash_flow"),
        d("51686.491325544325336319676444")
    );
    assert_eq!(
        at(&out, "/value/terminal_value"),
        d("5663.762241744510574717258211")
    );
    assert_eq!(version(&out), "3");
}

/// R / (i − g) with the exact spread: 10959.923343492605820372019842 (version 2 rounded
/// i − g first: 10959.923343492605820372019843).
#[test]
fn normalised_income_divides_by_the_exact_spread() {
    let out = ok(
        "tv.normalised_income",
        &json!({"income": "99009.097346",
                "capitalisation_rate": "9.68852699735342935584",
                "growth": "0.6547870483613493369278396455", "basis": "equity"}),
    );
    assert_eq!(
        at(&out, "/value/terminal_value"),
        d("10959.923343492605820372019842")
    );
    assert_eq!(version(&out), "3");
}

/// 10^28 + 0.4 + 0.4 = 10^28 + 0.8, rounded once to 10000000000000000000000000001 (version 2
/// added one line at a time and gave 10^28); the net value 10^28 + 0.8 − 0.6 rounds to 10^28
/// (version 2: 9999999999999999999999999999).
#[test]
fn liquidation_totals_follow_the_totals_rule() {
    let line = |label: &str, value: &str| json!({"label": label, "value": value});
    let out = ok(
        "tv.liquidation",
        &json!({"assets": [line("Plant", "10000000000000000000000000000"),
                           line("Stock", "0.4"), line("Receivables", "0.4")],
                "liabilities": [line("Payables", "0.3"), line("Taxes", "0.3")],
                "liquidation_costs": [], "tax_on_gains": "0", "basis": "equity"}),
    );
    assert_eq!(
        at(&out, "/value/total_assets"),
        d("10000000000000000000000000001")
    );
    assert_eq!(at(&out, "/value/total_liabilities"), d("0.6"));
    assert_eq!(
        at(&out, "/value/terminal_value"),
        d("10000000000000000000000000000")
    );
    assert_eq!(version(&out), "3");
    states_the_rounding(&out, "totals rule: the total assets");
}

/// `tv.compare` runs the techniques of their new versions.
#[test]
fn compare_reports_the_exact_technique_values() {
    let out = ok(
        "tv.compare",
        &json!({"rate": "9", "basis": "equity",
                "techniques": [{"tv.gordon": {"growth": "0.0000000000000000000000000001",
                                              "last_flow": "69772.755671500000000000000007"}}]}),
    );
    assert_eq!(
        at(&out, "/value/results/0/terminal_value"),
        d("7752.5284079444444444444444461")
    );
    assert_eq!(version(&out), "5");
}

// ---------------------------------------------------------------- DCF

/// The growth of period 2 of a `linear_decline` stage of 4 periods from
/// 0.2664038783778396328781321449 to 0.6 is from + (to − from) × 2 / 4 exactly,
/// 0.4332019391889198164390660724 (version 7: 0.4332019391889198164390660725). The implied
/// growth of the last given period 315.0032526665 / 39.19515986208721 − 1 is
/// 7.0367895876653156838209940254 (version 7: 7.036789587665315683820994025).
#[test]
fn dcf_growths_are_exact_closed_formulas() {
    let out = ok(
        "dcf.fcff",
        &json!({"stages": [{"periods": 1, "flows": ["100"]},
                           {"periods": 4, "projection": "linear_decline",
                            "from_growth": "0.2664038783778396328781321449",
                            "to_growth": "0.6"}],
                "wacc": "0.09",
                "terminal": {"tv.gordon": {"growth": "0.02",
                                           "first_flow": "last_flow_grown"}}}),
    );
    assert_eq!(
        step_value(&out, "Period 3: growth"),
        d("0.4332019391889198164390660724")
    );
    assert_eq!(version(&out), "9");
    states_the_rounding(
        &out,
        "closed formulas: the growth of a linear_decline period",
    );

    let out = ok(
        "dcf.fcff",
        &json!({"stages": [{"flows": ["39.19515986208721", "315.0032526665"]}],
                "wacc": "0.09",
                "terminal": {"tv.gordon": {"growth": "0.02",
                                           "first_flow": "last_flow_grown"}}}),
    );
    assert_eq!(
        step_value(&out, "Implied growth of the last given period"),
        d("7.0367895876653156838209940254")
    );
}

// ---------------------------------------------------------------- time value, rates, series

/// P / (r − g) with the exact spread: 10959.923343492605820372019842 (version 2 rounded
/// r − g first: 10959.923343492605820372019843).
#[test]
fn perpetuity_divides_by_the_exact_spread() {
    let out = ok(
        "tvm.perpetuity",
        &json!({"payment": "99009.097346", "rate": "9.68852699735342935584",
                "growth": "0.6547870483613493369278396455", "timing": "ordinary"}),
    );
    assert_eq!(
        at(&out, "/value/present_value"),
        d("10959.923343492605820372019842")
    );
    assert_eq!(version(&out), "3");
}

/// (1 + r) / (1 + i) − 1 exactly: 0.6285483159611985102695529184 (version 2, with 1 + r and
/// the quotient rounded before the subtraction: 0.6285483159611985102695529183).
#[test]
fn fisher_relation_is_one_exact_expression() {
    let out = ok(
        "rates.real_nominal",
        &json!({"rate": "7.2870456175349983901442394065", "inflation": "4.088609",
                "direction": "to_real"}),
    );
    assert_eq!(at(&out, "/value/rate"), d("0.6285483159611985102695529184"));
    assert_eq!(version(&out), "3");
}

/// A monthly growth of 0.198 has the effective annual growth 1.198^12 − 1 =
/// 7.7394040104568885961612677274 (version 3, with the power rounded before the
/// subtraction: 7.739404010456888596161267727).
#[test]
fn series_effective_growth_is_rounded_once() {
    let out = ok(
        "series.project",
        &json!({"base_value": "100", "base_period": "period_0",
                "growth": {"constant": {"growth": "0.198"}}, "growth_basis": "per_period",
                "timeline": {"periods": {"number_of_periods": 1, "frequency": "monthly"}}}),
    );
    assert_eq!(
        at(&out, "/value/periods/0/effective_annual_growth"),
        d("7.7394040104568885961612677274")
    );
    assert_eq!(version(&out), "4");
    states_the_rounding(&out, "closed formulas: the value of each period");
}

// ---------------------------------------------------------------- loans

/// The final instalment is the exact balance recurrence from the exact b_1 = P (1 + i) =
/// 48394.1205833316428743628101544273 (shown 48394.120583331642874362810154), rounded once:
/// 2.6896843895113554987789218262 at N = 291 (Python `fractions`, maintainer decision of
/// 2026-12-28; with b_1 rounded once 2.6896843895113554987789211189; version 3, each amount
/// owed rounded: 2.6896843895113554987789155555).
#[test]
fn final_instalment_is_the_exact_recurrence() {
    let out = ok(
        "loans.number_of_instalments",
        &json!({"principal": "48310.1", "periodic_rate": "0.001739192908556241331787973",
                "instalment": "212.2480531", "timing": "ordinary", "regime": "analytical"}),
    );
    assert_eq!(out["value"]["number_of_instalments"], 291);
    assert_eq!(
        at(&out, "/value/final_instalment"),
        d("2.6896843895113554987789218262")
    );
    assert_eq!(version(&out), "5");
    // n* from the exact share of the instalment left after the interest on b_1 as shown,
    // (A (1 + i) − i b_1) / (A (1 + i)): 290.01266149845910318574575130 (Python `decimal` at 90
    // digits on the share taken with `fractions`), within one unit of the last digit. With
    // b_1 not rounded it is 290.01266149845910318574575130 to the same digits.
    let n_star = step_value(&out, "Exact number of periods");
    let expected = d("290.01266149845910318574575130");
    assert!(
        (n_star - expected).abs() <= d("0.00000000000000000000000001"),
        "{n_star}"
    );
}

/// The totals of the rows: the exact sums rounded once. The principal portions of a french
/// schedule add up to the principal exactly, 726069002117942170573040437 (version 4, adding
/// one row at a time: 726069002117942170573040437.01).
#[test]
fn schedule_totals_follow_the_totals_rule() {
    let out = ok(
        "loans.amortisation_schedule",
        &json!({"principal": "726069002117942170573040437.0",
                "periodic_rate": "0.017481125915488220415882927",
                "number_of_instalments": 11, "timing": "ordinary",
                "amortisation_type": "french", "regime": "analytical"}),
    );
    assert_eq!(
        at(&out, "/value/totals/principal"),
        d("726069002117942170573040437")
    );
    assert_eq!(version(&out), "6");
    states_the_rounding(&out, "totals rule: the final adjustment");
}

/// SPEC-0009 R35 (maintainer decision of 2026-12-26, option (b)): each closing balance is
/// P − Σ principal portions so far, exact and rounded once. 150,000 at 0% over 1,200 periods
/// with 2 periods of grace: A = 150000 / 1198 = 125.20868113522537562604340568 (rounded once);
/// the balance after period 600 is 150000 − 598 × A = 75125.208681135225375626043403 and the
/// last principal portion 150000 − 1197 × A = 125.20868113522537562604340104 (Python
/// `fractions`), so the principal portions add up to 150000 exactly. Version 4 rounded each
/// balance from the one before it and its portions added up to the principal only within
/// 2.6 × 10^-21, outside AC14. Version 6 (SPEC-0009 Amendment B): the loan without rounding is
/// analytical, at the scale 19 (X = 1200 × 150000 = 1.8 × 10^8, q = 9): A =
/// 125.208681135225375626, the balance after period 600 75125.208681135225375652 and the last
/// principal portion 125.208681135225375678, every amount exact at that scale
/// (`schedule_exact` of `scripts/reference_loans.py`).
#[test]
fn schedule_balances_are_exact_and_portions_add_up_to_the_principal() {
    let out = ok(
        "loans.amortisation_schedule",
        &json!({"principal": "150000", "periodic_rate": "0", "number_of_instalments": 1200,
                "timing": "ordinary", "amortisation_type": "french",
                "principal_grace_periods": 2, "regime": "analytical"}),
    );
    assert_eq!(
        at(&out, "/value/rows/599/outstanding_balance"),
        d("75125.208681135225375652")
    );
    assert_eq!(
        at(&out, "/value/rows/1199/principal_portion"),
        d("125.208681135225375678")
    );
    assert_eq!(at(&out, "/value/totals/principal"), d("150000"));
    states_the_rounding(&out, "closed formulas: each closing balance");
}

/// Total paid n × A + B with the instalment as returned, exact and rounded once: 21 ×
/// 28640213345839909793775821.407 + 9297426240867799006.70712 =
/// 601444489560064346537091256.25 (version 4 rounded 21 × A first and gave
/// 601444489560064346537091256.26); total interest 65656734334925697302049832.85.
#[test]
fn total_paid_is_one_exact_expression() {
    let out = ok(
        "loans.instalment",
        &json!({"principal": "535787755225138649235041423.4",
                "periodic_rate": "0.0107569007200317167", "number_of_instalments": 21,
                "balloon_amount": "9297426240867799006.70712", "timing": "ordinary",
                "regime": "contractual",
                "rounding": {"decimal_places": 3, "mode": "half_even"}}),
    );
    assert_eq!(
        at(&out, "/value/instalment"),
        d("28640213345839909793775821.407")
    );
    assert_eq!(
        at(&out, "/value/total_paid"),
        d("601444489560064346537091256.25")
    );
    assert_eq!(
        at(&out, "/value/total_interest"),
        d("65656734334925697302049832.85")
    );
    // Version 6 (SPEC-0009 Amendment B): the same values under `contractual` with the places
    // of the instalment of version 5.
    assert_eq!(version(&out), "6");
}

// ---------------------------------------------------------------- cost of capital

/// rf 10^28 and three terms of 0.4: the exact sum 10^28 + 1.2 rounds once to
/// 10000000000000000000000000001 (version 2 added one term at a time and gave 10^28).
#[test]
fn cost_of_equity_is_one_exact_total() {
    let out = ok(
        "coc.cost_of_equity",
        &json!({"risk_free_rate": "10000000000000000000000000000", "levered_beta": "1",
                "equity_risk_premium": "0.4", "size_premium": "0.4",
                "specific_risk_premium": "0.4",
                "specific_risk_justification": "Dependence on one customer"}),
    );
    assert_eq!(
        at(&out, "/value/cost_of_equity"),
        d("10000000000000000000000000001")
    );
    // Version 3 made the sum exact; version 4 (issue #577) changes no number.
    assert_eq!(version(&out), "4");
    states_the_rounding(&out, "totals rule: the cost of equity");
}

/// (β_L + β_D × k) / (1 + k) with k = D/E (Harris-Pringle): 1.3260610372248871956981190557
/// (version 2: 1.3260610372248871956981190556).
#[test]
fn unlevered_beta_is_one_exact_expression() {
    let out = ok(
        "coc.beta_relever",
        &json!({"beta": "2.3655013684484818272535965069", "direction": "unlever",
                "debt_to_equity": "0.918427792133772205", "tax_rate": "0",
                "formula": "harris_pringle", "debt_beta": "0.194300500222108289168",
                "debt_to_equity_basis": "market_value", "capital_structure_reference": "current",
                "debt_definition": "gross"}),
    );
    assert_eq!(at(&out, "/value/beta"), d("1.3260610372248871956981190557"));
    // Version 3 made the beta exact; version 4 (issue #577) changes no number.
    assert_eq!(version(&out), "4");
}

/// Two comparables without debt: the median (a + b) / 2 is 3.9646425996437776006120467133
/// (version 2 rounded a + b first: 3.9646425996437776006120467135); the sum of the unlevered
/// betas is 7.929285199287555201224093427 and the mean, the sum shown divided by 2,
/// 3.9646425996437776006120467135.
#[test]
fn peer_median_is_one_exact_expression() {
    let peer = |name: &str, beta: &str| {
        json!({"name": name, "levered_beta": beta,
               "debt_to_equity": "0", "tax_rate": "0"})
    };
    let out = ok(
        "coc.beta_peers",
        &json!({"formula": "harris_pringle", "statistic": "median",
                "procedure": "unlever_each_then_aggregate",
                "debt_to_equity_basis": "market_value", "capital_structure_reference": "current",
                "debt_definition": "gross",
                "target_debt_to_equity": "0", "target_tax_rate": "0",
                "peers": [peer("A", "3.9313032270699183587305429686"),
                          peer("B", "3.997981972217636842493550458")]}),
    );
    assert_eq!(
        at(&out, "/value/median_unlevered_beta"),
        d("3.9646425996437776006120467133")
    );
    assert_eq!(
        at(&out, "/value/mean_unlevered_beta"),
        d("3.9646425996437776006120467135")
    );
    assert_eq!(
        step_value(&out, "Sum of unlevered betas"),
        d("7.929285199287555201224093427")
    );
    // Version 3 made the median exact; version 4 (issue #577) adds the second procedure and
    // changes no number of the first.
    assert_eq!(version(&out), "4");
}

// ---------------------------------------------------------------- statements

/// Financial debt 10^28, cash 0.4 and current financial assets 0.4: the net financial position
/// is the exact 10^28 − 0.8 rounded once, 9999999999999999999999999999, equal to the sum of its
/// composition. Version 5 added one term at a time, so the total and the sum of its composition
/// differed and the request failed with `FM-E012`.
#[test]
fn statements_sums_follow_the_totals_rule() {
    let out = ok(
        "statements.reorganise",
        &json!({"years": [{"label": "2024", "date": "2024-12-31", "statutory": {
                    "layout": "abridged", "balance_sheet": {
                        "cash": "0.4", "current_financial_assets": "0.4",
                        "financial_fixed_assets": "0",
                        "payables": {"financial_debt": {"total": "10000000000000000000000000000"},
                                     "shareholder_loans": {"total": "0"}}}}}],
                "treatments": {"financial_fixed_assets": "non_operating",
                               "shareholder_loans": "financial_debt",
                               "derivative_liabilities": "financial_liability"}}),
    );
    let nfp = "/value/years/0/balance_sheet/sources/net_financial_position";
    assert_eq!(
        at(&out, &format!("{nfp}/total")),
        d("9999999999999999999999999999")
    );
    assert_eq!(version(&out), "6");
    states_the_rounding(&out, "totals rule: every aggregate");
}

/// SPEC-0005 R64 (maintainer decision of 2026-12-26): the identities with A − B compare exact
/// values. Revenue 1856333561263430792547905616 with costs and financial items of a few units
/// with decimals: the layers, each rounded once as shown, and A − B ± C ± D summed in one go
/// differ in the last digit, and version 5 (as `main` before it) failed with the internal error
/// `FM-E012`. The exact profit before tax, A − B ± C ± D of the inputs, rounded once, is
/// 1856333561263430792547831622 (Python `fractions`); the reorganised one, rounded layer by
/// layer as its steps show, is within one unit of its last place of it.
#[test]
fn statements_identities_compare_exact_values() {
    let input = json!({"years": [{"label": "2024", "date": "2024-12-31", "statutory": {
        "layout": "ordinary", "income_statement": {
            "revenue": "1856333561263430792547905616", "change_in_product_inventories": "2.141",
            "own_work_capitalised": "7.76", "other_revenue_and_income": "3.7",
            "purchases": "0.69", "services": "0.743", "use_of_third_party_assets": "9.5",
            "personnel_costs": "0.0",
            "depreciation_and_write_downs": {"depreciation_and_amortisation": "70000",
                                             "write_downs_of_fixed_assets": "0",
                                             "write_downs_of_receivables": "4000"},
            "change_in_raw_material_inventories": "8.6", "provisions_for_risks": "3.08",
            "other_provisions": "3.78", "other_operating_expenses": "3.33",
            "income_from_equity_investments": "7.06", "other_financial_income": "8.124",
            "interest_and_other_financial_charges": "1.586", "exchange_gains_and_losses": "8.344",
            "revaluations_of_financial_assets": "9.86", "write_downs_of_financial_assets": "9.7",
            "income_taxes": "3.662"}}}]});
    let out = ok("statements.reorganise", &input);
    assert_eq!(version(&out), "6");
    let pbt = at(&out, "/value/years/0/income_statement/profit_before_tax");
    assert!(
        (pbt - d("1856333561263430792547831622")).abs() <= d("0.1"),
        "{pbt}"
    );
}

/// Review of pull request #570 (sign notation): a negative value written after an operator is
/// written between parentheses, through the one helper `num::operand`, so that a sign never
/// follows an operator. A Gordon value of 100 at a rate of 0.09 with a growth of −0.02 is
/// 100 / 0.11 = 909.0909090909090909090909091, the 28 digits a decimal holds at this size (by
/// hand: the period 09 repeats, and the 29th digit, 9, rounds the last one up); a
/// cost of equity of 0.03 + 1.2 × 0.05 with a size premium of −0.01 is 0.08 (by hand).
#[test]
fn a_negative_operand_after_an_operator_is_in_parentheses() {
    let out = ok(
        "tv.gordon",
        &json!({"rate": "0.09", "growth": "-0.02", "next_flow": "100"}),
    );
    assert_eq!(
        step(&out, "Terminal value at N")["formula"],
        "100 / (0.09 − (-0.02))"
    );
    assert_eq!(
        at(&out, "/value/terminal_value"),
        d("909.0909090909090909090909091")
    );
    let out = ok(
        "coc.cost_of_equity",
        &json!({"risk_free_rate": "0.03", "equity_risk_premium": "0.05", "levered_beta": "1.2",
                "size_premium": "-0.01"}),
    );
    assert_eq!(
        step(&out, "Cost of equity")["formula"],
        "0.03 + 0.06 + 0 + (-0.01) + 0"
    );
    assert_eq!(at(&out, "/value/cost_of_equity"), d("0.08"));
}

/// SPEC-0009 Amendment B AC42 (R45): the loan of AC29 under `analytical` (n = 10000,
/// X = 10000 × 48394.12… = 483941205.8…, q = 9, s0 = 19, places(A) = 7, so s = 19 and
/// e_A = 5 × 10^-20) has N0 = 291 instalments, as in version 4, and the final instalment
/// 2.6896843895113554987789218262, the exact amount owed rounded once to a decimal, not to the
/// grid, with neither FM-W025 nor FM-W022 (Python `fractions`, `scripts/reference_loans.py`).
#[test]
fn ac42_the_final_instalment_is_the_exact_amount_owed_in_both_regimes() {
    let out = ok(
        "loans.number_of_instalments",
        &json!({"principal": "48310.1", "periodic_rate": "0.001739192908556241331787973",
                "instalment": "212.2480531", "timing": "ordinary", "regime": "analytical"}),
    );
    assert_eq!(out["value"]["number_of_instalments"], 291);
    assert_eq!(out["value"]["scale"], 19);
    assert_eq!(
        at(&out, "/value/final_instalment"),
        d("2.6896843895113554987789218262")
    );
    assert!(out["diagnostics"]["warnings"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(version(&out), "5");
}
