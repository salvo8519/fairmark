//! Every `FM-E003` names the rate by its JSON pointer and states the rule that applies to it
//! (issue #174, SPEC-0001 R27): one plus the rate per period, or per compounding period, must
//! be positive.
//!
//! SPEC-0015 R2 and R4 (issue #217): a rate inside its domain whose base or whose growth over
//! one year is below the precision of a decimal is `FM-E008` at the rate, never `FM-E003`,
//! never `FM-E012` and never the boundary rate of the target domain.

use fairmark_core::run;
use serde_json::{json, Value};

/// Asserts `FM-E003`, the pointer and every part in the message.
fn assert_rate_error(method: &str, input: &Value, pointer: &str, parts: &[&str]) {
    let err = run(method, &input.to_string()).expect_err("the rate must be refused");
    let message = err.to_string();
    assert_eq!(err.code(), "FM-E003", "{message}");
    assert!(message.contains(&format!("`{pointer}`")), "{message}");
    assert!(message.contains("10% is 0.1"), "{message}");
    for part in parts {
        assert!(message.contains(part), "missing {part:?} in: {message}");
    }
}

fn dated_flows() -> Value {
    json!([
        {"date": "2024-01-01", "amount": -100},
        {"date": "2025-01-01", "amount": 110}
    ])
}

#[test]
fn rates_convert_names_the_rate_and_the_compounding_rule() {
    assert_rate_error(
        "rates.convert",
        &json!({"rate": "-1", "from": "annual", "to": "monthly"}),
        "/rate",
        &["is -1", "greater than -1 (-100%)"],
    );
    assert_rate_error(
        "rates.convert",
        &json!({"rate": "-12", "from": "monthly", "to": "annual"}),
        "/rate",
        &[
            "is -12",
            "12 compounding periods a year",
            "-12 / 12",
            "greater than -12",
        ],
    );
    // Inside the domain of monthly compounding: accepted.
    run(
        "rates.convert",
        &json!({"rate": "-1.5", "from": "monthly", "to": "annual"}).to_string(),
    )
    .unwrap();
}

#[test]
fn xnpv_names_the_rate() {
    assert_rate_error(
        "tvm.xnpv",
        &json!({"rate": "-1", "cash_flows": dated_flows()}),
        "/rate",
        &["is -1"],
    );
    assert_rate_error(
        "tvm.xnpv",
        &json!({"rate": "-4", "compounding": "quarterly", "cash_flows": dated_flows()}),
        "/rate",
        &["4 compounding periods a year", "greater than -4"],
    );
}

#[test]
fn loans_name_the_rate_of_either_form() {
    for method in [
        "loans.instalment",
        "loans.amortisation_schedule",
        "loans.number_of_instalments",
    ] {
        let size = if method == "loans.number_of_instalments" {
            ("instalment", json!("100"))
        } else {
            ("number_of_instalments", json!(12))
        };
        let mut form_b = json!({"principal": "1000", "periodic_rate": "-1", "timing": "ordinary",
                                "regime": "analytical"});
        form_b[size.0] = size.1.clone();
        if method == "loans.amortisation_schedule" {
            form_b["amortisation_type"] = json!("french");
        }
        assert_rate_error(method, &form_b, "/periodic_rate", &["is -1"]);

        let mut form_a = json!({
            "principal": "1000", "rate": "-30", "compounding": "monthly",
            "payment_frequency": "monthly", "timing": "ordinary", "regime": "analytical"
        });
        form_a[size.0] = size.1;
        if method == "loans.amortisation_schedule" {
            form_a["amortisation_type"] = json!("french");
        }
        assert_rate_error(
            method,
            &form_a,
            "/rate",
            &["is -30", "12 compounding periods a year"],
        );
    }
}

#[test]
fn debt_service_names_the_discount_rate() {
    let input = json!({
        "balances": "closing",
        "ebitda_definition": "EBITDA as reported",
        "interest_definition": "gross interest expense",
        "income_statement": {"ebitda": "800", "ebit": "500", "interest": "100"},
        "closing": {"net_financial_position": {"gross_debt": "2200", "cash": "300"}},
        "debt_schedule": {
            "discount_rate": "-1",
            "debt_outstanding": "1000",
            "periods": [{"cfads": "250", "debt_service": "200"}]
        }
    });
    assert_rate_error(
        "ratios.debt_service",
        &input,
        "/debt_schedule/discount_rate",
        &["is -1"],
    );
}

#[test]
fn limited_horizon_names_the_rate() {
    assert_rate_error(
        "tv.limited_horizon",
        &json!({"rate": "-1", "flow": "100", "periods": 5}),
        "/rate",
        &["is -1"],
    );
}

// ------------------------------------------------- SPEC-0015: rates at the precision limit

/// The JSON report of the error `method` must raise on `input`.
fn report(method: &str, input: &Value) -> Value {
    let err = run(method, &input.to_string()).expect_err("the input must be refused");
    serde_json::to_value(err.to_report()).unwrap()
}

/// A loan in rate form (a) with annual payments: the input measured by task T1 of SPEC-0015.
fn loan_form_a(rate: &str, compounding: &str) -> Value {
    json!({
        "principal": "1000", "rate": rate, "compounding": compounding,
        "payment_frequency": "annual", "number_of_instalments": 5, "timing": "ordinary",
        "regime": "analytical"
    })
}

/// The report of plan section A for a rate at the precision limit: `FM-E008` at `/rate`,
/// `reason` `range`, the pointers and `expected` of the contract, the parts of the message
/// and of the fix that carry the meaning, and one entry in `errors`.
fn assert_precision_report(
    r: &Value,
    pointers: [&str; 2],
    expected: &str,
    message_parts: &[&str],
    fix_parts: &[&str],
) {
    assert_eq!(r["code"], "FM-E008", "{r}");
    assert_eq!(r["pointer"], "/rate", "{r}");
    assert_eq!(r["reason"], "range", "{r}");
    assert_eq!(r["pointers"], json!(pointers), "{r}");
    assert_eq!(r["expected"], json!([expected]), "{r}");
    let message = r["message"].as_str().unwrap();
    for part in message_parts {
        assert!(message.contains(part), "missing {part:?} in: {message}");
    }
    let fix = r["fix"].as_str().unwrap_or_default();
    for part in fix_parts {
        assert!(fix.contains(part), "missing {part:?} in the fix: {fix}");
    }
    assert_eq!(r["errors"].as_array().unwrap().len(), 1, "{r}");
}

/// The R2 report for `rate`, inside the domain of `m` compounding periods a year.
fn assert_base_below_precision(r: &Value, rate: &str, m: u32, pointers: [&str; 2]) {
    assert_precision_report(
        r,
        pointers,
        &format!("a rate whose base 1 + rate / {m} is at least 10^-28"),
        &[
            &format!("`/rate` is {rate}"),
            &format!("it is greater than -{m}"),
            &format!("1 + rate / {m} is smaller than a decimal can hold"),
            "28 decimal places",
        ],
        &["raise the rate", &format!("-{m}")],
    );
}

const GROWTH_EXPECTED: &str = "a rate whose growth over one year is at least 10^-28";

/// The R4 report (decision D3) for a given rate whose growth over one year is 0 as a decimal.
fn assert_growth_below_precision(r: &Value, rate: &str, pointers: [&str; 2]) {
    assert_precision_report(
        r,
        pointers,
        GROWTH_EXPECTED,
        &[
            &format!("`/rate` is {rate}"),
            "its growth over one year is smaller than a decimal can hold",
            "28 decimal places",
            "only through the finite precision",
        ],
        &["raise the rate", "no equivalent rate"],
    );
}

/// Whether a report is the R4 report, by its contract field.
fn is_growth_report(r: &Value) -> bool {
    r["code"] == "FM-E008" && r["expected"] == json!([GROWTH_EXPECTED])
}

/// SPEC-0015 R2, AC2: 1 + rate / m rounds to 0 for these rates, which are greater than -m.
/// 1/6 and 1/4 of 10^-28 are below half a unit of the 28th decimal place.
#[test]
fn ac2_rates_convert_reports_a_base_below_the_precision() {
    for (rate, from, m) in [
        ("-5.9999999999999999999999999999", "bimonthly", 6),
        ("-5.9999999999999999999999999998", "bimonthly", 6),
        ("-3.9999999999999999999999999999", "quarterly", 4),
        ("-2.9999999999999999999999999999", "four_monthly", 3),
    ] {
        for to in ["annual", "monthly", "continuous"] {
            let r = report(
                "rates.convert",
                &json!({"rate": rate, "from": from, "to": to}),
            );
            assert_base_below_precision(&r, rate, m, ["/rate", "/from"]);
        }
    }
}

#[test]
fn ac2_xnpv_reports_a_base_below_the_precision() {
    let rate = "-3.9999999999999999999999999999";
    let r = report(
        "tvm.xnpv",
        &json!({"rate": rate, "compounding": "quarterly", "cash_flows": dated_flows()}),
    );
    assert_base_below_precision(&r, rate, 4, ["/rate", "/compounding"]);
}

#[test]
fn ac2_loan_form_a_reports_a_base_below_the_precision() {
    let rate = "-5.9999999999999999999999999999";
    let r = report("loans.instalment", &loan_form_a(rate, "bimonthly"));
    assert_base_below_precision(&r, rate, 6, ["/rate", "/compounding"]);
}

/// SPEC-0015 R4, AC5, decision D3: e^-66 is about 2.2 × 10^-29 and rounds to 0; e^-100 is
/// about 3.7 × 10^-44 and its exponential cannot be evaluated. One condition, one report,
/// for every target compounding: never the boundary rate -1 that the annual target returned.
#[test]
fn ac5_rates_convert_refuses_a_growth_of_zero_for_every_target() {
    for rate in ["-66", "-100"] {
        for to in [
            "annual",
            "semi_annual",
            "four_monthly",
            "quarterly",
            "bimonthly",
            "monthly",
        ] {
            let r = report(
                "rates.convert",
                &json!({"rate": rate, "from": "continuous", "to": to}),
            );
            assert_growth_below_precision(&r, rate, ["/rate", "/from"]);
        }
    }
}

/// SPEC-0015 R4, AC5: the loans report the same condition at their own rate, never `FM-E012`.
#[test]
fn ac5_loan_form_a_refuses_a_growth_of_zero_and_never_reports_a_defect() {
    for rate in ["-66", "-100"] {
        let r = report("loans.instalment", &loan_form_a(rate, "continuous"));
        assert_ne!(r["code"], "FM-E012", "{r}");
        assert_growth_below_precision(&r, rate, ["/rate", "/compounding"]);
    }
}

/// SPEC-0015 R4 as written: the condition is the growth over one year as a decimal, whatever
/// the compounding of the given rate. With monthly compounding the base of this rate is
/// 10^-28, representable (not R2), and its twelfth power, 10^-336, is 0 as a decimal.
#[test]
fn r4_rates_convert_refuses_a_periodic_rate_whose_growth_is_zero() {
    let rate = "-11.999999999999999999999999999";
    for to in ["annual", "quarterly", "continuous"] {
        let r = report(
            "rates.convert",
            &json!({"rate": rate, "from": "monthly", "to": to}),
        );
        assert_growth_below_precision(&r, rate, ["/rate", "/from"]);
    }
}

/// SPEC-0015 R4, AC5: e^-65 is about 6.0 × 10^-29, which is 10^-28 as a decimal: the rate is
/// valid and is converted. Since decision D34 (issue #561) the rate comes from the rate given,
/// 12 (e^(−65 / 12) − 1), never from the growth as shown; version 3 gave the rate of a growth
/// of exactly 10^-28, −11.944300933996646653291079084. Source of the expected rate,
/// independent of the engine: Python `decimal` at 90 digits,
/// −11.946696858888788494905680025731160404184747615897... The exponential of the conversion
/// is a series, hence the tolerance.
#[test]
fn ac5_rates_convert_converts_a_growth_of_one_unit_of_the_last_place() {
    let out = run(
        "rates.convert",
        &json!({"rate": "-65", "from": "continuous", "to": "monthly"}).to_string(),
    )
    .expect("a growth of 10^-28 is valid");
    let value = serde_json::to_value(out).unwrap();
    let decimal = |pointer: &str| -> rust_decimal::Decimal {
        value
            .pointer(pointer)
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("{pointer} missing in {value}"))
            .parse()
            .unwrap()
    };
    let expected: rust_decimal::Decimal = "-11.946696858888788494905680026".parse().unwrap();
    let tolerance = rust_decimal::Decimal::new(1, 24);
    let rate = decimal("/value/rate");
    assert!((rate - expected).abs() <= tolerance, "{rate}");
    assert_eq!(
        decimal("/value/annual_growth_factor"),
        rust_decimal::Decimal::new(1, 28)
    );
}

/// The `expected` of SPEC-0015 R19: the quantity the analyst can change, the periodic rate
/// and its annuity factor (decision D21), not the `expected` of R13.
const BEYOND_RANGE: &str = "a periodic rate whose annuity factor is at most about 7.9 × 10^28";

/// SPEC-0015 R19, AC21, decision D14: at -65 the conversion is valid (AC5) and the periodic
/// rate is -0.9999999999999999999999999999, so the annuity factor of five annual payments,
/// about 10^140, exceeds the decimal range. Both methods of the level instalment return
/// `FM-E008` with `reason` `range` at `/rate`, the other fields the size depends on in
/// `pointers`, the limit in `expected` and a fix that names every field; never an `FM-E008`
/// without a pointer, never `FM-E012`, never the R4 report and never an instalment of 0.
/// Before the fix the report had no pointer (the error of decision D14).
#[test]
fn ac21_loan_form_a_at_a_continuous_rate_of_minus_65_names_the_rate() {
    let wanted = [
        "/rate",
        "/compounding",
        "/payment_frequency",
        "/number_of_instalments",
    ];
    for method in ["loans.instalment", "loans.amortisation_schedule"] {
        let mut input = loan_form_a("-65", "continuous");
        if method == "loans.amortisation_schedule" {
            input["amortisation_type"] = json!("french");
        }
        let r = match run(method, &input.to_string()) {
            Ok(out) => panic!("{method}: a result instead of the R19 report: {out}"),
            Err(err) => serde_json::to_value(err.to_report()).unwrap(),
        };
        assert_eq!(r["code"], "FM-E008", "{method}: {r:#}");
        assert!(!is_growth_report(&r), "{method}: the R4 report: {r:#}");
        assert_eq!(r["reason"], "range", "{method}: {r:#}");
        assert_eq!(r["pointer"], "/rate", "{method}: {r:#}");
        let mut pointers: Vec<&str> = r["pointers"]
            .as_array()
            .unwrap_or_else(|| panic!("{method}: no pointers: {r:#}"))
            .iter()
            .map(|p| p.as_str().unwrap())
            .collect();
        assert_eq!(pointers.first(), Some(&"/rate"), "{method}: {r:#}");
        pointers.sort_unstable();
        let mut sorted = wanted;
        sorted.sort_unstable();
        assert_eq!(pointers, sorted, "{method}: {r:#}");
        assert_eq!(r["expected"], json!([BEYOND_RANGE]), "{method}: {r:#}");
        let fix = r["fix"].as_str().unwrap_or_default();
        for field in wanted {
            let name = field.trim_start_matches('/');
            assert!(
                fix.contains(name),
                "{method}: the fix does not name {name}: {fix:?}"
            );
        }
        assert_eq!(r["errors"].as_array().unwrap().len(), 1, "{method}: {r:#}");
    }
}

// ------------------------------------------- SPEC-0015 decision D19: growth beyond the range

/// The largest rates whose growth over one year a decimal can hold, independent of the
/// engine: Python `decimal` at 80 digits, with the largest decimal M = 79228162514264337593543950335
/// (2^96 − 1).
/// - Continuous: ln M = 66.5421293337547497040542836599723..., and the growth of the next
///   decimal up, 66.54212933375474970405428366 in canonical text, exceeds M + 0.5 (ln(M + 0.5) =
///   66.5421293337547497040542836599786...), so it is beyond the range.
/// - Monthly: 12 × (M^(1/12) − 1) = 3059.99999999999999999999999999677...; the next decimal
///   up, 3060, has the growth 256^12 = 2^96 = M + 1, beyond the range.
const LARGEST_CONTINUOUS: &str = "66.542129333754749704054283659";
const LARGEST_CONTINUOUS_NEXT: &str = "66.54212933375474970405428366";
const LARGEST_MONTHLY: &str = "3059.9999999999999999999999999";
const LARGEST_MONTHLY_NEXT: &str = "3060";

/// The `expected` of decision D19 for the largest rate `largest`.
fn growth_beyond_range_expected(largest: &str) -> String {
    format!("a rate of at most {largest}, whose growth over one year is at most about 7.9 × 10^28")
}

/// The report of decision D19: the report of the lower bound (R4) for a growth over one year
/// beyond the decimal range, with the largest rate in `expected` and the condition in the fix.
fn assert_growth_beyond_range(r: &Value, rate: &str, largest: &str, growth: &str) {
    assert_precision_report(
        r,
        ["/rate", "/from"],
        &growth_beyond_range_expected(largest),
        &[
            &format!("`/rate` is {rate}"),
            &format!("its growth over one year, {growth}, exceeds the decimal range"),
        ],
        &[
            "lower the rate",
            &format!("at most {largest}"),
            &format!("{growth}, must be at most about 7.9 × 10^28"),
        ],
    );
}

/// Decision D19: a continuous rate whose growth e^rate exceeds the decimal range names the
/// largest rate that is converted, ln M, computed by the engine, for every target.
#[test]
fn d19_rates_convert_names_the_largest_continuous_rate() {
    for rate in ["1000000", LARGEST_CONTINUOUS_NEXT] {
        for to in ["annual", "monthly"] {
            let r = report(
                "rates.convert",
                &json!({"rate": rate, "from": "continuous", "to": to}),
            );
            assert_growth_beyond_range(&r, rate, LARGEST_CONTINUOUS, "e^rate");
            assert!(
                r["fix"].as_str().unwrap().contains("natural logarithm"),
                "{r:#}"
            );
        }
    }
    // The largest rate itself is converted.
    run(
        "rates.convert",
        &json!({"rate": LARGEST_CONTINUOUS, "from": "continuous", "to": "monthly"}).to_string(),
    )
    .expect("the largest continuous rate is converted");
}

/// Decision D19 for a periodic rate: (1 + rate / 12)^12 beyond the range names
/// 12 × (M^(1/12) − 1), computed by the engine.
#[test]
fn d19_rates_convert_names_the_largest_monthly_rate() {
    for rate in ["10000", LARGEST_MONTHLY_NEXT] {
        let r = report(
            "rates.convert",
            &json!({"rate": rate, "from": "monthly", "to": "annual"}),
        );
        assert_growth_beyond_range(&r, rate, LARGEST_MONTHLY, "(1 + rate / 12)^12");
    }
    run(
        "rates.convert",
        &json!({"rate": LARGEST_MONTHLY, "from": "monthly", "to": "annual"}).to_string(),
    )
    .expect("the largest monthly rate is converted");
}
