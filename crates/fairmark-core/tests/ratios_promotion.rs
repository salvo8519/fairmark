//! SPEC-0007, amendment of 2026-12-24 (issue #552): the findings of the promotion review and
//! audit of the six ratio methods.
//!
//! Expected values are derived by hand in each test, independently of the engine: the
//! quotients are short fractions, and the decimal of a fraction with 28 decimal places is the
//! one the division of `Decimal` gives (half to even).

use fairmark_core::{output_schema, run};
use serde_json::{json, Value};

/// The largest decimal less a little, so a ratio over a tiny denominator overflows.
const NEAR_MAX: &str = "79228162514264337593543950000";
const TINY: &str = "0.0000000000000000000000000001";

fn result(method: &str, input: &Value) -> Value {
    run(method, &input.to_string())
        .unwrap_or_else(|e| panic!("{method}: {} {e} on {input}", e.code()))
}

fn report(method: &str, input: &Value) -> Value {
    let err = run(method, &input.to_string())
        .map(|out| panic!("{method}: a result instead of an error: {out}"))
        .unwrap_err();
    serde_json::to_value(err.to_report()).unwrap()
}

/// The entry of `diagnostics.not_computed` at `pointer` (from the root of the result).
fn entry<'a>(out: &'a Value, pointer: &str) -> &'a Value {
    out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["pointer"] == pointer)
        .unwrap_or_else(|| panic!("no entry at {pointer}: {:#}", out["diagnostics"]))
}

fn has_entry(out: &Value, pointer: &str) -> bool {
    out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["pointer"] == pointer)
}

/// Asserts the ratio at `ratio` (a pointer into `value`) is null and listed `not_defined` with
/// `reason`.
fn assert_not_defined(out: &Value, ratio: &str, reason: &str) {
    let value = out["value"]
        .pointer(ratio)
        .unwrap_or_else(|| panic!("{ratio}: {out}"));
    assert_eq!(value["value"], Value::Null, "{ratio}: {out:#}");
    let e = entry(out, &format!("/value{ratio}"));
    assert_eq!(e["reason_code"], "not_defined", "{ratio}: {e}");
    assert_eq!(e["reason"], reason, "{ratio}: {e}");
}

fn value_of<'a>(out: &'a Value, ratio: &str) -> &'a Value {
    &out["value"]
        .pointer(ratio)
        .unwrap_or_else(|| panic!("{ratio}: {out}"))["value"]
}

fn conventions(out: &Value) -> String {
    out["explain"]["conventions"].to_string()
}

fn out_of_range(out: &Value) -> Vec<(String, Value)> {
    out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["reason_code"] == "out_of_range")
        .map(|e| {
            assert!(e["reason"].as_str().unwrap().contains("7.9 × 10^28"), "{e}");
            (
                e["pointer"].as_str().unwrap().to_owned(),
                e["inputs_to_change_pointers"].clone(),
            )
        })
        .collect()
}

fn profitability() -> Value {
    json!({
        "balances": "closing",
        "operating_return_base": "invested_capital",
        "ebitda_definition": "reported EBITDA, no adjustments",
        "income_statement": {"revenue": "5000", "ebitda": "800", "ebit": "500",
                             "net_income": "260"},
        "closing": {"equity": "2000", "total_assets": "6000", "invested_capital": "4000",
                    "debt": "2000"},
        "leverage": {"debt_basis": "net_financial_position", "financial_charges": "100",
                     "taxes": "140", "pre_tax_income": "400"}
    })
}

fn capital_structure() -> Value {
    json!({
        "balances": "closing",
        "closing": {
            "equity": "2000", "total_assets": "6000", "fixed_assets": "3500",
            "non_current_liabilities": "1800",
            "net_financial_position": {"gross_debt": "2200", "cash": "300", "other_items": []}
        }
    })
}

fn liquidity() -> Value {
    json!({
        "balances": "closing",
        "closing": {"current_assets": "2500", "inventories": "900", "cash": "200",
                    "current_liabilities": "2000"}
    })
}

fn working_capital() -> Value {
    json!({
        "balances": "closing",
        "day_basis": "365",
        "income_statement": {"revenue": "5000", "cost_of_sales": "3000", "purchases": "2800"},
        "closing": {"trade_receivables": "1200", "inventories": "600", "trade_payables": "700"}
    })
}

fn debt_service() -> Value {
    json!({
        "balances": "closing",
        "ebitda_definition": "reported EBITDA, no adjustments",
        "interest_definition": "gross interest expense",
        "income_statement": {"ebitda": "800", "ebit": "500", "interest": "100"},
        "closing": {"net_financial_position": {"gross_debt": "2200", "cash": "300",
                                               "other_items": []}},
        "debt_schedule": {"discount_rate": "0", "debt_outstanding": "500", "reserve_balance": "0",
                          "periods": [{"cfads": "120", "debt_service": "100"},
                                      {"cfads": "150", "debt_service": "100"}]}
    })
}

fn covenant(numerator: Option<&str>, denominator: Option<&str>, threshold: &str) -> Value {
    let side = |definition: &str, amount: Option<&str>| match amount {
        Some(a) => json!({"definition": definition, "amount": a}),
        None => json!({"definition": definition}),
    };
    json!({
        "name": "net leverage",
        "test_date": "2026-12-31",
        "numerator": side("net financial debt", numerator),
        "denominator": side("EBITDA, 12 months", denominator),
        "operator": "at_most",
        "threshold": threshold,
        "if_denominator_not_positive": "breached"
    })
}

// ------------------------------------------------------------------ R15, AC14

/// The review: revenue −1000 gave a DSO of 1200 × 365 / −1000 = −438 days; now not defined.
/// The other day ratios are computed: DIO 600 × 365 / 3000 = 73.
#[test]
fn ac14_a_negative_revenue_leaves_the_dso_not_defined() {
    let mut input = working_capital();
    input["income_statement"]["revenue"] = json!("-1000");
    let out = result("ratios.working_capital", &input);
    assert_not_defined(
        &out,
        "/days_sales_outstanding",
        "revenue is negative (-1000)",
    );
    assert_not_defined(
        &out,
        "/cash_conversion_cycle",
        "days sales outstanding is not defined",
    );
    assert_eq!(value_of(&out, "/days_inventory_outstanding"), &json!("73"));
    for (field, label) in [
        ("cost_of_sales", "cost of sales"),
        ("purchases", "purchases"),
    ] {
        let mut input = working_capital();
        input["income_statement"][field] = json!("-1");
        let out = result("ratios.working_capital", &input);
        let ratio = if field == "purchases" {
            "/days_payable_outstanding"
        } else {
            "/days_inventory_outstanding"
        };
        assert_not_defined(&out, ratio, &format!("{label} is negative (-1)"));
        // DSO = 1200 × 365 / 5000 = 87.6.
        assert_eq!(value_of(&out, "/days_sales_outstanding"), &json!("87.6"));
    }
    assert!(conventions(&out).contains("revenue, cost of sales and purchases"));
}

/// The review: with D on the net financial position basis, D −200 gave i = 100 / −200 =
/// −0.5 and a leverage form on a negative cost of debt; now i, and the leverage form built
/// on it, are not defined. D / equity = −200 / 2000 = −0.1 keeps its sign (D is its numerator).
#[test]
fn ac14_a_net_cash_position_leaves_the_cost_of_debt_not_defined() {
    let mut input = profitability();
    input["closing"]["debt"] = json!("-200");
    let out = result("ratios.profitability", &input);
    assert_not_defined(
        &out,
        "/roe_leverage/cost_of_debt",
        "net financial position is negative (-200)",
    );
    assert_not_defined(
        &out,
        "/roe_leverage/leverage_effect",
        "cost of debt is not defined",
    );
    assert_not_defined(&out, "/roe_leverage/roe", "pre-tax ROE is not defined");
    assert_eq!(
        value_of(&out, "/roe_leverage/debt_basis_to_equity"),
        &json!("-0.1")
    );
    // ROE = 260 / 2000 = 0.13, unchanged.
    assert_eq!(value_of(&out, "/roe"), &json!("0.13"));
}

/// The review: a negative total assets gave a ROA. ROA, ROI on total assets, the asset
/// turnover, the capital turnover and the equity multiplier, whose numerator total assets is
/// positive by nature (decision (b) of 2026-12-25), are not defined; ROS = 500 / 5000 = 0.1.
#[test]
fn ac14_a_negative_total_assets_leaves_its_ratios_not_defined() {
    let mut input = profitability();
    input["operating_return_base"] = json!("total_assets");
    input["closing"]["total_assets"] = json!("-6000");
    let out = result("ratios.profitability", &input);
    let reason = "total assets is negative (-6000)";
    for ratio in [
        "/roa",
        "/roi",
        "/capital_turnover",
        "/roe_three_factor/asset_turnover",
        "/roe_three_factor/equity_multiplier",
    ] {
        assert_not_defined(&out, ratio, reason);
    }
    assert_eq!(value_of(&out, "/ros"), &json!("0.1"));
    assert!(conventions(&out).contains("revenue, total assets"));
}

/// Revenue is the denominator of four ratios and the numerator of the two turnovers, positive
/// by nature in both places (decision (b) of 2026-12-25): a negative revenue makes the six not
/// defined.
#[test]
fn ac14_a_negative_revenue_leaves_the_margins_not_defined() {
    let mut input = profitability();
    input["income_statement"]["revenue"] = json!("-1000");
    let out = result("ratios.profitability", &input);
    for ratio in [
        "/ros",
        "/ebit_margin",
        "/ebitda_margin",
        "/roe_three_factor/net_margin",
    ] {
        assert_not_defined(&out, ratio, "revenue is negative (-1000)");
    }
    assert_not_defined(&out, "/capital_turnover", "revenue is negative (-1000)");
    assert_not_defined(
        &out,
        "/roe_three_factor/asset_turnover",
        "revenue is negative (-1000)",
    );
    assert_not_defined(&out, "/roe_three_factor/roe", "net margin is not defined");
}

/// Invested capital is positive by nature also for the capital turnover: 5000 / −500 was −10.
#[test]
fn ac14_a_negative_invested_capital_leaves_the_capital_turnover_not_defined() {
    let mut input = profitability();
    input["closing"]["invested_capital"] = json!("-500");
    let out = result("ratios.profitability", &input);
    assert_not_defined(
        &out,
        "/capital_turnover",
        "invested capital is negative (-500)",
    );
    assert_not_defined(&out, "/roi", "invested capital is negative (-500)");
}

/// Capital structure: total assets and fixed assets positive by nature; the structure margins
/// are amounts and are computed: 2000 − (−1) = 2001 and 2000 + 1800 − (−1) = 3801.
#[test]
fn ac14_capital_structure_denominators_are_positive_by_nature() {
    let mut input = capital_structure();
    input["closing"]["total_assets"] = json!("-6000");
    input["closing"]["fixed_assets"] = json!("-1");
    let out = result("ratios.capital_structure", &input);
    assert_not_defined(&out, "/equity_ratio", "total assets is negative (-6000)");
    for ratio in [
        "/primary_fixed_asset_coverage",
        "/secondary_fixed_asset_coverage",
    ] {
        assert_not_defined(&out, ratio, "fixed assets is negative (-1)");
    }
    assert_eq!(out["value"]["primary_structure_margin"], json!("2001"));
    assert_eq!(out["value"]["secondary_structure_margin"], json!("3801"));
    // D/E = 2200 / 2000 = 1.1, unchanged.
    assert_eq!(value_of(&out, "/debt_to_equity"), &json!("1.1"));
}

/// Liquidity: current liabilities positive by nature; the margins are computed:
/// 2500 − (−100) = 2600 and 2500 − 900 − (−100) = 1700.
#[test]
fn ac14_negative_current_liabilities_leave_the_three_ratios_not_defined() {
    let mut input = liquidity();
    input["closing"]["current_liabilities"] = json!("-100");
    let out = result("ratios.liquidity", &input);
    for ratio in ["/current_ratio", "/quick_ratio", "/cash_ratio"] {
        assert_not_defined(&out, ratio, "current liabilities is negative (-100)");
    }
    assert_eq!(out["value"]["net_working_capital"], json!("2600"));
    assert_eq!(out["value"]["treasury_margin"], json!("1700"));
}

/// A numerator may be negative: a net loss gives a negative ROE, a negative EBIT a negative
/// ROS, and a loss before taxes a tax rate with the sign of the quotient (140 / −400 = −0.35).
#[test]
fn ac14_numerators_keep_their_sign() {
    let mut input = profitability();
    input["income_statement"]["net_income"] = json!("-260");
    input["income_statement"]["ebit"] = json!("-500");
    input["leverage"]["pre_tax_income"] = json!("-400");
    let out = result("ratios.profitability", &input);
    assert_eq!(value_of(&out, "/roe"), &json!("-0.13"));
    assert_eq!(value_of(&out, "/ros"), &json!("-0.1"));
    assert_eq!(value_of(&out, "/roe_leverage/tax_rate"), &json!("-0.35"));
}

/// Decision (b) of 2026-12-25: a zero revenue gives no turnover (it was 0) and a zero total
/// assets no equity multiplier.
#[test]
fn ac14_a_zero_numerator_positive_by_nature_leaves_its_ratio_not_defined() {
    let mut input = profitability();
    input["income_statement"]["revenue"] = json!("0");
    let out = result("ratios.profitability", &input);
    for ratio in ["/capital_turnover", "/roe_three_factor/asset_turnover"] {
        assert_not_defined(&out, ratio, "revenue is zero");
    }
    let mut input = profitability();
    input["closing"]["total_assets"] = json!("0");
    let out = result("ratios.profitability", &input);
    assert_not_defined(
        &out,
        "/roe_three_factor/equity_multiplier",
        "total assets is zero",
    );
    assert!(conventions(&out).contains("numerators positive by nature"));
}

/// Decision (c) of 2026-12-25: a balance item that can legitimately be zero is used with its
/// sign, so a zero numerator gives a ratio of 0, never a ratio not defined (R15). Expected
/// values: 0 / a positive denominator is 0.
#[test]
fn ac14_a_zero_balance_item_gives_a_ratio_of_zero() {
    let zero = json!("0");
    let mut input = liquidity();
    for field in ["current_assets", "inventories", "cash"] {
        input["closing"][field] = zero.clone();
    }
    let out = result("ratios.liquidity", &input);
    for ratio in ["/current_ratio", "/quick_ratio", "/cash_ratio"] {
        assert_eq!(value_of(&out, ratio), &zero, "{ratio}: {out:#}");
    }

    let mut input = working_capital();
    for field in ["trade_receivables", "inventories", "trade_payables"] {
        input["closing"][field] = zero.clone();
    }
    let out = result("ratios.working_capital", &input);
    for ratio in [
        "/days_sales_outstanding",
        "/days_inventory_outstanding",
        "/days_payable_outstanding",
        "/cash_conversion_cycle",
    ] {
        assert_eq!(value_of(&out, ratio), &zero, "{ratio}: {out:#}");
    }

    let mut input = capital_structure();
    input["closing"]["net_financial_position"] =
        json!({"gross_debt": "0", "cash": "0", "other_items": []});
    let out = result("ratios.capital_structure", &input);
    for ratio in ["/debt_to_equity", "/nfp_to_equity"] {
        assert_eq!(value_of(&out, ratio), &zero, "{ratio}: {out:#}");
    }

    // Gross debt 300 less cash 300: a net financial position of zero.
    let mut input = debt_service();
    input["closing"]["net_financial_position"] =
        json!({"gross_debt": "300", "cash": "300", "other_items": []});
    let out = result("ratios.debt_service", &input);
    assert_eq!(value_of(&out, "/nfp_to_ebitda"), &zero, "{out:#}");

    let mut input = profitability();
    input["closing"]["debt"] = zero.clone();
    let out = result("ratios.profitability", &input);
    assert_eq!(
        value_of(&out, "/roe_leverage/debt_basis_to_equity"),
        &zero,
        "{out:#}"
    );
    assert!(conventions(&out).contains("a zero numerator gives a ratio of 0"));
}

/// The leverage effect built on a D / equity not defined names that ratio by its own name.
#[test]
fn ac14_a_part_not_defined_is_named_by_its_name() {
    let mut input = profitability();
    input["closing"]["equity"] = json!("-1");
    let out = result("ratios.profitability", &input);
    assert_not_defined(
        &out,
        "/roe_leverage/leverage_effect",
        "D / equity (debt basis) is not defined",
    );
}

// ------------------------------------------------------------------ R16, AC16

#[test]
fn ac16_the_leverage_form_names_its_debt_basis() {
    let schema = output_schema("ratios.profitability").unwrap();
    let text = schema.to_string();
    let defs = &schema["$defs"]["RoeLeverage"]["properties"];
    assert!(defs.get("debt_basis_to_equity").is_some(), "{text}");
    assert!(defs.get("debt_to_equity").is_none(), "{text}");
    let out = result("ratios.profitability", &profitability());
    // D / E = 2000 / 2000 = 1.
    assert_eq!(
        value_of(&out, "/roe_leverage/debt_basis_to_equity"),
        &json!("1")
    );
    assert!(out["value"]["roe_leverage"].get("debt_to_equity").is_none());
}

// ------------------------------------------------------------------ R17, AC17, AC18

/// The audit reproducer with a positive revenue: ROE = 69554 / 894 = 34777 / 447. The three
/// rounded factors 69554, 1 / 86368000 and 86368000 / 894 multiplied in `Decimal` gave a
/// product that differed from it in the last digits; the exact product is the same fraction.
#[test]
fn ac17_the_three_factor_roe_equals_the_direct_roe() {
    let input = json!({
        "balances": "closing", "operating_return_base": "total_assets",
        "income_statement": {"revenue": "1", "net_income": "69554"},
        "closing": {"equity": "894", "total_assets": "86368000"}
    });
    let out = result("ratios.profitability", &input);
    let roe = value_of(&out, "/roe");
    assert_eq!(value_of(&out, "/roe_three_factor/roe"), roe, "{out:#}");
    // 34777 / 447 = 77.8008948545861297539149888143… : 28 decimal places do not fit the 96-bit
    // mantissa with two integer digits, so 27 are kept.
    assert_eq!(roe, &json!("77.800894854586129753914988814"));
}

/// The three-factor ROE equals the direct ROE on a seeded sample of awkward amounts.
#[test]
fn ac17_the_three_factor_roe_equals_the_direct_roe_on_a_sample() {
    let mut state: u64 = 0x5eed_0552;
    let mut next = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) % 9_999_991 + 1
    };
    for _ in 0..200 {
        let input = json!({
            "balances": "closing", "operating_return_base": "total_assets",
            "income_statement": {"revenue": format!("{}.{}", next(), next()),
                                 "net_income": format!("-{}.{:03}", next(), next() % 1000)},
            "closing": {"equity": format!("{}", next()),
                        "total_assets": format!("{}.7", next())}
        });
        let out = result("ratios.profitability", &input);
        assert_eq!(
            value_of(&out, "/roe_three_factor/roe"),
            value_of(&out, "/roe"),
            "{input}"
        );
    }
}

/// The leverage form equals the direct ROE when invested capital = equity + D, profit before
/// taxes = EBIT − financial charges and net income = profit before taxes − taxes (R22):
/// ROE = 260 / 2000 = 0.13. Awkward amounts, so the rounded parts would not multiply back.
#[test]
fn ac17_the_leverage_form_equals_the_direct_roe_under_its_condition() {
    let input = json!({
        "balances": "closing",
        "operating_return_base": "invested_capital",
        "income_statement": {"ebit": "1234.567", "net_income": "700.001"},
        "closing": {"equity": "3333.3", "invested_capital": "7777.7", "debt": "4444.4"},
        "leverage": {"debt_basis": "gross_financial_debt", "financial_charges": "111.111",
                     "taxes": "423.455", "pre_tax_income": "1123.456"}
    });
    let out = result("ratios.profitability", &input);
    assert_eq!(
        value_of(&out, "/roe_leverage/roe"),
        value_of(&out, "/roe"),
        "{out:#}"
    );
}

/// The review: trade receivables and revenue of 10^27 on 365 days: 10^27 × 365 exceeds the
/// decimal range, the DSO 365 does not.
#[test]
fn ac18_a_day_ratio_is_one_exact_fraction() {
    let big = "1000000000000000000000000000";
    let mut input = working_capital();
    input["income_statement"]["revenue"] = json!(big);
    input["closing"]["trade_receivables"] = json!(big);
    let out = result("ratios.working_capital", &input);
    assert_eq!(value_of(&out, "/days_sales_outstanding"), &json!("365"));
}

/// The final audit: a part beyond the decimal range enters its composite with its exact value.
/// Asset turnover = 10^10 / 10^-20 = 10^30 is beyond the range, yet the three-factor ROE
/// (100 / 10^10) × 10^30 × (10^-20 / 1) = 100 equals ROE = 100 / 1.
#[test]
fn ac17_a_composite_is_computed_when_a_part_is_beyond_the_range() {
    let input = json!({
        "balances": "closing", "operating_return_base": "total_assets",
        "income_statement": {"revenue": "10000000000", "net_income": "100"},
        "closing": {"equity": "1", "total_assets": "0.00000000000000000001"}
    });
    let out = result("ratios.profitability", &input);
    assert_eq!(
        value_of(&out, "/roe_three_factor/asset_turnover"),
        &Value::Null
    );
    assert_eq!(value_of(&out, "/roe"), &json!("100"));
    assert_eq!(
        value_of(&out, "/roe_three_factor/roe"),
        &json!("100"),
        "{out:#}"
    );
    assert!(!has_entry(&out, "/value/roe_three_factor/roe"));
}

/// The final audit: margins are exact sums of the exact averages, rounded once. Average
/// current assets 333675833656668058.451605, inventories 0.0000000027163804819326785 and
/// current liabilities 4.7631606908378: the exact treasury margin rounds to ...30645, where
/// subtracting the rounded quick assets first gives ...30644 (Python fractions, by hand from
/// the inputs).
#[test]
fn ac17_margins_are_exact_sums_rounded_once() {
    let input = json!({
        "balances": "average",
        "closing": {"current_assets": "667351667313336116.90321",
                    "inventories": "5.807460963865357E-9", "current_liabilities": "9.4950"},
        "opening": {"current_assets": "0", "inventories": "-3.747E-10",
                    "current_liabilities": "0.0313213816756"}
    });
    let out = result("ratios.liquidity", &input);
    assert_eq!(
        out["value"]["net_working_capital"],
        json!("333675833656668053.68844430916")
    );
    assert_eq!(
        out["value"]["treasury_margin"],
        json!("333675833656668053.68844430645")
    );
}

/// The average of two balances near the largest decimal is computed exactly: their sum would
/// exceed the range, their average does not.
#[test]
fn ac18_an_average_of_two_large_balances_is_exact() {
    let mut input = liquidity();
    input["balances"] = json!("average");
    input["closing"]["current_assets"] = json!(NEAR_MAX);
    input["opening"] = input["closing"].clone();
    let out = result("ratios.liquidity", &input);
    assert_eq!(
        out["value"]["net_working_capital"],
        json!("79228162514264337593543948000")
    );
}

// ------------------------------------------------------------------ R18, AC19

/// The review: net income 10^10 over equity 10^-20 is 10^30, beyond the range: ROE null and
/// listed with its two inputs; the other ratios computed (ROS = 500 / 5000 = 0.1).
#[test]
fn ac19_profitability_a_ratio_beyond_the_range_is_not_computed() {
    let mut input = profitability();
    input["income_statement"]["net_income"] = json!("10000000000");
    input["closing"]["equity"] = json!("0.00000000000000000001");
    let out = result("ratios.profitability", &input);
    assert_eq!(value_of(&out, "/roe"), &Value::Null);
    let listed = out_of_range(&out);
    assert!(
        listed.contains(&(
            "/value/roe".to_owned(),
            json!(["/income_statement/net_income", "/closing/equity"])
        )),
        "{listed:?}"
    );
    assert_eq!(value_of(&out, "/ros"), &json!("0.1"));
    assert!(conventions(&out).contains("not computed (listed in diagnostics.not_computed)"));
}

#[test]
fn ac19_capital_structure_a_ratio_beyond_the_range_is_not_computed() {
    let mut input = capital_structure();
    input["closing"]["equity"] = json!(TINY);
    input["closing"]["net_financial_position"]["gross_debt"] = json!(NEAR_MAX);
    let out = result("ratios.capital_structure", &input);
    assert_eq!(value_of(&out, "/debt_to_equity"), &Value::Null);
    let listed = out_of_range(&out);
    assert!(
        listed.contains(&(
            "/value/debt_to_equity".to_owned(),
            json!([
                "/closing/net_financial_position/gross_debt",
                "/closing/equity"
            ])
        )),
        "{listed:?}"
    );
    // Equity ratio = 10^-28 / 6000, below half of 10^-28: 0.
    assert_eq!(value_of(&out, "/equity_ratio"), &json!("0"));
}

#[test]
fn ac19_liquidity_a_ratio_beyond_the_range_is_not_computed() {
    let mut input = liquidity();
    input["closing"]["current_liabilities"] = json!(TINY);
    input["closing"]["cash"] = json!("0");
    let out = result("ratios.liquidity", &input);
    assert_eq!(value_of(&out, "/current_ratio"), &Value::Null);
    assert_eq!(value_of(&out, "/cash_ratio"), &json!("0"));
    let listed = out_of_range(&out);
    assert!(
        listed.contains(&(
            "/value/quick_ratio".to_owned(),
            json!([
                "/closing/current_assets",
                "/closing/inventories",
                "/closing/current_liabilities"
            ])
        )),
        "{listed:?}"
    );
}

/// A day ratio beyond the range, and the cash conversion cycle built on it.
#[test]
fn ac19_working_capital_a_ratio_beyond_the_range_is_not_computed() {
    let mut input = working_capital();
    input["income_statement"]["revenue"] = json!(TINY);
    let out = result("ratios.working_capital", &input);
    assert_eq!(value_of(&out, "/days_sales_outstanding"), &Value::Null);
    assert_eq!(value_of(&out, "/cash_conversion_cycle"), &Value::Null);
    let listed = out_of_range(&out);
    assert!(
        listed.contains(&(
            "/value/days_sales_outstanding".to_owned(),
            json!(["/closing/trade_receivables", "/income_statement/revenue"])
        )),
        "{listed:?}"
    );
    assert!(has_entry(&out, "/value/cash_conversion_cycle"));
    assert_eq!(
        entry(&out, "/value/cash_conversion_cycle")["reason_code"],
        "out_of_range"
    );
}

/// A margin beyond the range is `FM-E008` with its fields, never without one.
#[test]
fn ac19_a_margin_beyond_the_range_names_its_inputs() {
    let mut input = capital_structure();
    input["closing"]["equity"] = json!(NEAR_MAX);
    input["closing"]["fixed_assets"] = json!(format!("-{NEAR_MAX}"));
    let r = report("ratios.capital_structure", &input);
    assert_eq!(r["code"], "FM-E008", "{r:#}");
    assert_eq!(r["pointer"], "/closing/equity", "{r:#}");
    assert_eq!(
        r["pointers"],
        json!(["/closing/equity", "/closing/fixed_assets"]),
        "{r:#}"
    );
    let mut input = liquidity();
    input["closing"]["current_assets"] = json!(NEAR_MAX);
    input["closing"]["current_liabilities"] = json!(format!("-{NEAR_MAX}"));
    let r = report("ratios.liquidity", &input);
    assert_eq!(r["code"], "FM-E008", "{r:#}");
    assert_eq!(r["pointer"], "/closing/current_assets", "{r:#}");
    assert!(r["message"]
        .as_str()
        .unwrap()
        .contains("net working capital: it exceeds the decimal range"));
}

/// The net financial position beyond the range names its amounts and itself (review S5).
#[test]
fn ac19_a_net_financial_position_beyond_the_range_names_its_amounts() {
    let mut input = capital_structure();
    let nfp = &mut input["closing"]["net_financial_position"];
    nfp["gross_debt"] = json!(NEAR_MAX);
    nfp["cash"] = json!(format!("-{NEAR_MAX}"));
    nfp["other_items"] = json!([{"name": "leases", "amount": "1"}]);
    let r = report("ratios.capital_structure", &input);
    assert_eq!(r["code"], "FM-E008", "{r:#}");
    assert_eq!(
        r["pointers"],
        json!([
            "/closing/net_financial_position/gross_debt",
            "/closing/net_financial_position/cash",
            "/closing/net_financial_position/other_items/0/amount"
        ])
    );
    assert!(r["message"]
        .as_str()
        .unwrap()
        .contains("the net financial position"));
}

// ------------------------------------------------------------------ R19, AC20

/// A covenant decided by its rule (denominator zero, rule breached) lists `value` and
/// `headroom` `not_defined`, with the reason of the denominator.
#[test]
fn ac20_a_covenant_decided_by_its_rule_lists_its_null_outputs() {
    let input = json!({"covenants": [covenant(Some("100"), Some("0"), "3.5")]});
    let out = result("ratios.covenants", &input);
    assert_eq!(out["value"]["covenants"][0]["outcome"], "breached");
    for output in ["value", "headroom"] {
        let e = entry(&out, &format!("/value/covenants/0/{output}"));
        assert_eq!(e["reason_code"], "not_defined", "{e}");
        assert_eq!(e["reason"], "denominator is zero: EBITDA, 12 months", "{e}");
    }
    assert!(!has_entry(&out, "/value/covenants/0/value_unrounded"));
}

/// With `rounding`, a null `value_unrounded` is listed too.
#[test]
fn ac20_a_rounded_covenant_lists_its_unrounded_value() {
    let mut c = covenant(Some("100"), Some("-5"), "3.5");
    c["rounding"] = json!({"decimal_places": 2, "mode": "half_up"});
    let out = result("ratios.covenants", &json!({"covenants": [c]}));
    let e = entry(&out, "/value/covenants/0/value_unrounded");
    assert_eq!(e["reason_code"], "not_defined", "{e}");
    assert_eq!(
        e["reason"],
        "denominator is negative (-5): EBITDA, 12 months"
    );
}

/// A tested value beyond the range: the three outputs `out_of_range`, with the two amounts,
/// and the threshold for the headroom and the relative headroom.
#[test]
fn ac20_a_covenant_whose_tested_value_overflows_lists_its_outputs_out_of_range() {
    let input = json!({"covenants": [covenant(Some(NEAR_MAX), Some(TINY), "3.5")]});
    let out = result("ratios.covenants", &input);
    assert_eq!(out["value"]["covenants"][0]["not_tested_code"], "overflow");
    let amounts = [
        "/covenants/0/numerator/amount",
        "/covenants/0/denominator/amount",
    ];
    assert_eq!(
        out_of_range(&out),
        vec![
            (
                "/value/covenants/0/headroom".to_owned(),
                json!([amounts[0], amounts[1], "/covenants/0/threshold"])
            ),
            (
                "/value/covenants/0/headroom_relative".to_owned(),
                json!([amounts[0], amounts[1], "/covenants/0/threshold"])
            ),
            ("/value/covenants/0/value".to_owned(), json!(amounts)),
        ]
    );
}

/// The relative headroom beyond the range is `out_of_range`, no longer `not_defined`: a tested
/// value of −10^6 at most a threshold of 10^-28 passes with a headroom of about 10^6, which
/// over the threshold is about 10^34.
#[test]
fn ac20_a_relative_headroom_beyond_the_range_is_out_of_range() {
    let c = covenant(Some("-1000000"), Some("1"), TINY);
    let out = result("ratios.covenants", &json!({"covenants": [c]}));
    assert_eq!(out["value"]["covenants"][0]["outcome"], "passed");
    let e = entry(&out, "/value/covenants/0/headroom_relative");
    assert_eq!(e["reason_code"], "out_of_range", "{e}");
    assert_eq!(
        e["inputs_to_change_pointers"],
        json!([
            "/covenants/0/numerator/amount",
            "/covenants/0/denominator/amount",
            "/covenants/0/threshold"
        ])
    );
}

// ------------------------------------------------------------------ R20, AC21

#[test]
fn ac21_no_schema_description_names_a_version() {
    for method in [
        "ratios.profitability",
        "ratios.capital_structure",
        "ratios.liquidity",
        "ratios.working_capital",
        "ratios.debt_service",
        "ratios.covenants",
    ] {
        for schema in [
            fairmark_core::input_schema(method).unwrap(),
            output_schema(method).unwrap(),
        ] {
            let text = schema.to_string();
            for n in 1..10 {
                assert!(
                    !text.contains(&format!("version {n}")),
                    "{method}: a description names version {n}"
                );
            }
            assert!(
                !text.contains("calculation date"),
                "{method}: calculation date"
            );
        }
    }
}

// ------------------------------------------------------------------ R21, AC22

#[test]
fn ac22_the_message_of_fm_e027_says_what_was_given() {
    let only_choices = json!({"balances": "closing"});
    let err = run("ratios.liquidity", &only_choices.to_string()).unwrap_err();
    assert_eq!(err.code(), "FM-E027");
    assert!(
        err.to_string()
            .ends_with("the method choices alone compute nothing"),
        "{err}"
    );
    let with_amounts = json!({"balances": "closing", "closing": {"current_liabilities": "0"}});
    let err = run("ratios.liquidity", &with_amounts.to_string()).unwrap_err();
    assert!(
        err.to_string()
            .ends_with("the inputs given compute no output"),
        "{err}"
    );
}

// ------------------------------------------------------------------ R24, AC24

#[test]
fn ac24_an_empty_schedule_names_the_periods() {
    let mut input = debt_service();
    input["debt_schedule"]["periods"] = json!([]);
    let r = report("ratios.debt_service", &input);
    assert_eq!(r["code"], "FM-E002", "{r:#}");
    assert_eq!(r["pointer"], "/debt_schedule/periods", "{r:#}");
    let message = r["message"].as_str().unwrap();
    assert!(message.contains("period"), "{message}");
    assert!(!message.contains("cash flow series"), "{message}");
}

#[test]
fn ac24_a_rounding_with_too_many_places_has_a_fix() {
    let mut c = covenant(Some("1"), Some("1"), "3.5");
    c["rounding"] = json!({"decimal_places": 7, "mode": "half_up"});
    let r = report("ratios.covenants", &json!({"covenants": [c]}));
    assert_eq!(r["code"], "FM-E001", "{r:#}");
    let fix = r["fix"].as_str().unwrap_or_else(|| panic!("no fix: {r:#}"));
    assert!(fix.contains("decimal_places"), "{fix}");
}

/// `FM-W014` when the LLCR is not defined (debt outstanding zero): the assumption changes no
/// number.
#[test]
fn ac24_the_reserve_warning_says_when_the_llcr_is_not_defined() {
    let mut input = debt_service();
    let schedule = input["debt_schedule"].as_object_mut().unwrap();
    schedule.remove("reserve_balance");
    schedule.insert("debt_outstanding".into(), json!("0"));
    let out = result("ratios.debt_service", &input);
    let warning = out["diagnostics"]["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["code"] == "FM-W014")
        .unwrap_or_else(|| panic!("no FM-W014: {:#}", out["diagnostics"]));
    let message = warning["message"].as_str().unwrap();
    assert!(message.contains("LLCR is not defined"), "{message}");
}

/// Every explain step of a sum writes the words of its formula before the numbers.
#[test]
fn ac24_steps_of_sums_write_the_words_of_their_formula() {
    let out = result("ratios.capital_structure", &capital_structure());
    let steps = out["explain"]["steps"].as_array().unwrap();
    let formula = |label: &str| {
        steps
            .iter()
            .find(|s| s["label"] == label)
            .unwrap_or_else(|| panic!("no step {label}"))["formula"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(
        formula("Equity and non-current liabilities"),
        "equity + non-current liabilities = 2000 + 1800"
    );
    assert_eq!(
        formula("Net financial position (closing)"),
        "gross debt − cash + other items = 2200 − 300"
    );
}

/// Review S10: a headroom beyond the range is set by the threshold too, so every entry of the
/// covenant names it. Tested value 79228162514264337593543950000 at most
/// −79228162514264337593543950000: the headroom, threshold − value, is about −1.6 × 10^29.
#[test]
fn ac20_a_headroom_beyond_the_range_names_the_threshold_everywhere() {
    let c = covenant(Some(NEAR_MAX), Some("1"), &format!("-{NEAR_MAX}"));
    let out = result("ratios.covenants", &json!({"covenants": [c]}));
    let with_threshold = json!([
        "/covenants/0/numerator/amount",
        "/covenants/0/denominator/amount",
        "/covenants/0/threshold"
    ]);
    for (_, inputs) in out_of_range(&out) {
        assert_eq!(inputs, with_threshold);
    }
    assert_eq!(out_of_range(&out).len(), 3);
}

/// Audit (4): a rounded value that does not fit the decimal type is a question of digits:
/// (10^24 + 1) / 3 at 6 decimal places needs 30 digits.
#[test]
fn ac20_a_rounded_value_that_does_not_fit_says_so() {
    let mut c = covenant(Some("1000000000000000000000001"), Some("3"), "3.5");
    c["rounding"] = json!({"decimal_places": 6, "mode": "half_up"});
    let out = result("ratios.covenants", &json!({"covenants": [c]}));
    assert_eq!(
        out["value"]["covenants"][0]["not_tested_code"],
        "not_representable"
    );
    let e = entry(&out, "/value/covenants/0/value");
    assert_eq!(e["reason_code"], "not_representable", "{e}");
    let reason = e["reason"].as_str().unwrap();
    assert!(reason.contains(NOT_REPRESENTABLE), "{reason}");
    assert!(!reason.contains("7.9 × 10^28"), "{reason}");
    // The unrounded quotient fits: 333333333333333333333333.666… (Python `decimal`) to 29
    // significant digits, 5 decimal places.
    assert_eq!(
        out["value"]["covenants"][0]["value_unrounded"],
        "333333333333333333333333.66667"
    );
}

/// The one wording of a rounded value the decimal type cannot hold (audit finding D2 of issue
/// #552).
const NOT_REPRESENTABLE: &str = "the tested value rounded as the agreement states is not \
                                 exactly representable in the decimal type (28 to 29 significant \
                                 digits)";

/// Audit finding D2, first counter-example: −8697957 / 10^-21 at 6 decimal places is
/// −8697957 × 10^21 exactly (Python `decimal`, 60 digits), a whole number of 28 digits that the
/// decimal type holds, so the covenant is tested although 6 decimal places of it would need 34
/// digits: what decides is whether the rounded value is representable, not the places asked.
#[test]
fn d2_a_rounded_value_held_with_fewer_places_is_tested() {
    let mut c = covenant(Some("-8697957"), Some("0.000000000000000000001"), "0");
    c["rounding"] = json!({"decimal_places": 6, "mode": "half_up"});
    let out = result("ratios.covenants", &json!({"covenants": [c]}));
    let r = &out["value"]["covenants"][0];
    assert_eq!(r["value"], "-8697957000000000000000000000", "{r}");
    assert_eq!(r["outcome"], "passed", "{r}");
}

/// Audit finding D2, second counter-example: 36309784262977815190705004147 /
/// 5.1945299370536863180842049705 is 6990003850776256989461337740.9368… (Python `decimal`, 60
/// digits), inside the decimal range; at 2 decimal places it is
/// 6990003850776256989461337740.94, 30 significant digits, which the decimal type cannot hold.
/// The covenant is not tested (code `not_representable`, not `overflow`), and no text says the
/// value exceeds the range.
#[test]
fn d2_a_rounded_value_inside_the_range_is_not_representable() {
    let mut c = covenant(
        Some("36309784262977815190705004147"),
        Some("5.1945299370536863180842049705"),
        "2905154",
    );
    c["rounding"] = json!({"decimal_places": 2, "mode": "half_up"});
    let out = result("ratios.covenants", &json!({"covenants": [c]}));
    let r = &out["value"]["covenants"][0];
    assert_eq!(r["outcome"], "not_tested", "{r}");
    assert_eq!(r["not_tested_code"], "not_representable", "{r}");
    assert_eq!(r["not_tested_reason"], NOT_REPRESENTABLE, "{r}");
    let e = entry(&out, "/value/covenants/0/value");
    assert_eq!(
        e["reason"],
        format!("{NOT_REPRESENTABLE}: the covenant is not tested"),
        "{e}"
    );
    assert_eq!(e["reason_code"], "not_representable", "{e}");
    // The unrounded quotient fits the range: 6990003850776256989461337740.9368… to 29
    // significant digits (Python `decimal`).
    assert_eq!(
        r["value_unrounded"], "6990003850776256989461337740.9",
        "{r}"
    );
    let all = conventions(&out);
    assert!(all.contains(NOT_REPRESENTABLE), "{all}");
    assert!(!all.contains("rounded tested value exceeds"), "{all}");
}

/// Numerical audit S1 (second round) of pull request #555: a covenant not tested because its
/// rounded value is not exactly representable lists `value`, `headroom` and
/// `headroom_relative` with the shared reason code `not_representable` (maintainer decision of
/// 2026-12-25, SPEC-0012 decision 16), never `out_of_range`, and no input to change; the
/// unrounded quotient fits the range, so `value_unrounded` is returned and not listed.
/// 285826.708870 / 5.15963E-23 = 5539674528406106639429571500.2819969… (Python `fractions`,
/// then `decimal` at 80 digits): to 29 significant digits 5539674528406106639429571500.3; at 4
/// decimal places it needs 32 digits.
#[test]
fn s1_a_value_not_representable_is_listed_not_representable() {
    let input = json!({"covenants": [{
        "name": "c",
        "test_date": "2026-12-31",
        "numerator": {"definition": "n", "amount": "285826.708870"},
        "denominator": {"definition": "d", "amount": "5.15963E-23"},
        "operator": "less_than",
        "threshold": "-2",
        "if_denominator_not_positive": "passed",
        "rounding": {"decimal_places": 4, "mode": "half_up"}
    }]});
    let out = result("ratios.covenants", &input);
    let r = &out["value"]["covenants"][0];
    assert_eq!(r["outcome"], "not_tested", "{r}");
    assert_eq!(r["not_tested_code"], "not_representable", "{r}");
    assert_eq!(r["value"], Value::Null, "{r}");
    assert_eq!(
        r["value_unrounded"], "5539674528406106639429571500.3",
        "{r}"
    );
    let entries = out["diagnostics"]["not_computed"].as_array().unwrap();
    let pointers: Vec<&str> = entries
        .iter()
        .map(|e| e["pointer"].as_str().unwrap())
        .collect();
    assert_eq!(
        pointers,
        [
            "/value/covenants/0/headroom",
            "/value/covenants/0/headroom_relative",
            "/value/covenants/0/value"
        ]
    );
    for e in entries {
        assert_eq!(e["reason_code"], "not_representable", "{e}");
        assert_eq!(
            e["reason"],
            format!("{NOT_REPRESENTABLE}: the covenant is not tested"),
            "{e}"
        );
        assert!(e.get("inputs_to_change_pointers").is_none(), "{e}");
        assert_eq!(e["missing_any_of"], json!([]), "{e}");
    }
}

/// Numerical audit S2 (second round) of pull request #555: the headroom is the exact
/// difference of the tested value as shown and the threshold, rounded once (the totals rule),
/// and the conventions say so. 10000000000 / 3 is shown as 3333333333.3333333333333333333 (29
/// significant digits, the most the decimal type holds below 2^96); minus 3333333333 it is
/// 0.3333333333333333333 exactly (19 decimal places, by hand), not 0.333… to 28 places.
#[test]
fn s2_the_headroom_follows_the_totals_rule_and_the_conventions_say_so() {
    let mut c = covenant(Some("10000000000"), Some("3"), "3333333333");
    c["operator"] = json!("at_least");
    let out = result("ratios.covenants", &json!({"covenants": [c]}));
    let r = &out["value"]["covenants"][0];
    assert_eq!(r["value"], "3333333333.3333333333333333333", "{r}");
    assert_eq!(r["headroom"], "0.3333333333333333333", "{r}");
    let all = conventions(&out);
    assert!(
        all.contains(
            "totals rule: the headroom of each covenant (its lines: the threshold and the tested \
             value as shown, rounded when rounding is given, with the signs of its formula), \
             each the exact sum of the values shown on its lines, rounded once"
        ),
        "{all}"
    );
    assert!(
        all.contains(
            "tested value before any contractual rounding (numerator / denominator) and \
             relative headroom (headroom as shown / threshold): each result is computed \
             exactly and rounded once"
        ),
        "{all}"
    );
    assert!(
        !all.contains("tested value, headroom and relative headroom"),
        "{all}"
    );
}

/// Numerical audit N3 (second round): with `rounding` the headroom step names the rounded
/// tested value it is computed from. 3504 / 1000 at 2 decimal places, half up, is 3.50; at most
/// 3.6 the headroom is 3.6 − 3.50 = 0.1 (by hand).
#[test]
fn n3_the_headroom_formula_names_the_rounded_tested_value() {
    let mut c = covenant(Some("3504"), Some("1000"), "3.6");
    c["rounding"] = json!({"decimal_places": 2, "mode": "half_up"});
    let out = result("ratios.covenants", &json!({"covenants": [c]}));
    assert_eq!(out["value"]["covenants"][0]["headroom"], "0.1");
    assert_eq!(
        formula_of(&out, "covenant 1, net leverage (2026-12-31): headroom"),
        "threshold − rounded tested value = 3.6 − 3.5"
    );
}

/// Code review C4 of issue #552: the conventions of `ratios.covenants` state the one rounding
/// of the exact fraction.
#[test]
fn c4_covenants_state_the_one_rounding() {
    let c = covenant(Some("10"), Some("3"), "4");
    let out = result("ratios.covenants", &json!({"covenants": [c]}));
    assert!(conventions(&out).contains(
        "tested value before any contractual rounding (numerator / denominator) and relative \
         headroom (headroom as shown / threshold): each result is computed exactly and rounded \
         once to a decimal (at most 28 decimal places, 96-bit mantissa), a tie to the even last \
         digit"
    ));
}

/// The formula of the step `label` of a result.
fn formula_of(out: &Value, label: &str) -> String {
    out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["label"] == label)
        .unwrap_or_else(|| panic!("no step {label}: {:#}", out["explain"]["steps"]))["formula"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Audit finding D3 of issue #552: with average balances, equity closing 10^-28 and opening 0
/// average 5 × 10^-29, which the step "Average equity" shows rounded to 0. The ROE, 1 / (5 ×
/// 10^-29) = 2 × 10^28 (exact, by hand), writes the average as its expression, so recomputing
/// the step from what it writes gives the value it shows; it never writes "1 / 0".
#[test]
fn d3_a_ratio_on_a_rounded_average_writes_its_exact_operand() {
    let input = json!({
        "balances": "average",
        "operating_return_base": "total_assets",
        "ebitda_definition": "reported EBITDA, no adjustments",
        "income_statement": {"net_income": "1"},
        "closing": {"equity": "0.0000000000000000000000000001"},
        "opening": {"equity": "0"}
    });
    let out = result("ratios.profitability", &input);
    assert_eq!(
        out["value"]["roe"]["value"],
        "20000000000000000000000000000"
    );
    assert_eq!(
        formula_of(&out, "Average equity"),
        "(opening + closing) / 2 = (0 + 0.0000000000000000000000000001) / 2"
    );
    let roe = formula_of(&out, "ROE");
    assert!(
        roe.ends_with("= 1 / ((0 + 0.0000000000000000000000000001) / 2)"),
        "{roe}"
    );
    assert!(conventions(&out).contains(
        "an operand written in a step is its value when that value is exact, otherwise its \
         expression with the amounts substituted, between parentheses"
    ));
}

/// Audit nit of issue #552: a negative term after a minus is written between parentheses,
/// never as a double sign.
#[test]
fn a_negative_operand_after_a_minus_is_written_in_parentheses() {
    let input = json!({
        "balances": "closing",
        "closing": {
            "current_assets": "79228162514264337593543950335",
            "inventories": "-1",
            "current_liabilities": "1"
        }
    });
    let out = result("ratios.liquidity", &input);
    assert_eq!(
        formula_of(&out, "Treasury margin"),
        "current assets − inventories − current liabilities = \
         79228162514264337593543950335 − (-1) − 1"
    );
    assert_eq!(
        out["value"]["treasury_margin"],
        "79228162514264337593543950335"
    );
}

// ------------------------------------------------------------------ mutation run of PR #555

/// Audit finding D3 of issue #552: the pre-tax ROE of the leverage form writes the leverage
/// effect as its expression when its value is not exact. By hand: ROI = 500 / 3000 = 1/6 and
/// the leverage effect (1/6 − 0.05) × 1 = 7/60 have no exact 28-place decimal; the pre-tax ROE
/// is 1/6 + 7/60 = 17/60 = 0.2833333333333333333333333333 (rounded to 28 places).
#[test]
fn d3_the_leverage_form_writes_the_leverage_effect_as_its_expression() {
    let mut input = profitability();
    input["closing"]["invested_capital"] = json!("3000");
    let out = result("ratios.profitability", &input);
    assert_eq!(
        formula_of(&out, "Pre-tax ROE, leverage form"),
        "ROI + leverage effect = (500 / 3000) + (((500 / 3000) − 0.05) × 1)"
    );
    assert_eq!(
        out["value"]["roe_leverage"]["pre_tax_roe"]["value"],
        "0.2833333333333333333333333333"
    );
}

/// R18: the convention of the ratios beyond the decimal range is stated only when one is.
#[test]
fn ac19_no_ratio_beyond_the_range_states_no_range_convention() {
    let out = result("ratios.profitability", &profitability());
    assert!(out_of_range(&out).is_empty());
    assert!(
        !conventions(&out).contains("not computed (listed in diagnostics.not_computed)"),
        "{}",
        conventions(&out)
    );
}

/// R21, AC22: an empty list gives no amount, so the message says the choices alone compute
/// nothing; a list with an item gives something.
#[test]
fn ac22_an_empty_list_is_not_an_amount_given() {
    let empty = json!({"balances": "closing",
                       "closing": {"net_financial_position": {"other_items": []}}});
    let err = run("ratios.capital_structure", &empty.to_string()).unwrap_err();
    assert_eq!(err.code(), "FM-E027");
    assert!(
        err.to_string()
            .ends_with("the method choices alone compute nothing"),
        "{err}"
    );
    let item = json!({"balances": "closing", "closing": {"net_financial_position":
                      {"other_items": [{"name": "leases"}]}}});
    let err = run("ratios.capital_structure", &item.to_string()).unwrap_err();
    assert!(
        err.to_string()
            .ends_with("the inputs given compute no output"),
        "{err}"
    );
}

/// AC24: the condition of an empty schedule is a length condition, also before it is located.
#[test]
fn ac24_an_empty_schedule_is_a_length_condition() {
    let e = fairmark_core::FairmarkError::EmptyPeriods("no period");
    assert_eq!(e.code(), "FM-E002");
    assert_eq!(
        e.details().reason,
        Some(fairmark_core::error::Reason::Length)
    );
}
