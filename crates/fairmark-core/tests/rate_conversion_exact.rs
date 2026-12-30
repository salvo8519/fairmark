//! A converted rate is computed from the exact quantities of the rate given, never from the
//! rounded growth over one year (issue #561, defect D-R of the final audit of ade1d08). When
//! that growth is tiny its rounding to 28 places is far from the exact growth, and a rate
//! derived from it is wrong from the fifth decimal: −64.5 continuous to monthly gave
//! −11.944300933996646653291079084, and every continuous rate from −64.2 to −64.5 gave the
//! monthly rate of the growth 10^-28.
//!
//! Every expected value is the exact expression rounded once to the last representable digit,
//! computed with Python `decimal` at 90 significant digits (`exp` and `ln` are correctly
//! rounded there): for example `12 * ((Decimal("-64.5") / 12).exp() - 1)`.

use fairmark_core::run;
use serde_json::{json, Value};

/// The step of the explain whose label is `label`.
fn step<'a>(out: &'a Value, label: &str) -> &'a Value {
    out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["label"] == label)
        .unwrap_or_else(|| panic!("no step {label:?} in {out}"))
}

/// `rates.convert` of `rate` from `from` to `to`: the equivalent rate.
fn converted(rate: &str, from: &str, to: &str) -> Value {
    let input = json!({"rate": rate, "from": from, "to": to});
    run("rates.convert", &input.to_string()).unwrap_or_else(|e| panic!("{} {e}", e.code()))
}

/// The conversions whose growth over one year is not held exactly by a decimal: a continuous
/// rate, and a periodic rate whose source frequency is not a multiple of the target.
/// - −64.5 continuous to monthly: 12 (e^(−64.5 / 12) − 1);
/// - −3.997131 quarterly to monthly: 12 ((1 − 3.997131 / 4)^(4/12) − 1), whose growth
///   (0.00071725)^4 = 2.6465629456219140625 × 10^-13 has 32 decimal places;
/// - −3.997131 quarterly to continuous: 4 ln(1 − 3.997131 / 4);
/// - −11.9 monthly to continuous: 12 ln(1 − 11.9 / 12), whose growth is about 1.1 × 10^-25.
#[test]
fn a_converted_rate_is_computed_from_the_rate_given() {
    for (rate, from, to, expected) in [
        (
            "-64.5",
            "continuous",
            "monthly",
            "-11.944428975197601046887750884",
        ),
        (
            "-3.997131",
            "quarterly",
            "monthly",
            "-10.925833925996781785423478686",
        ),
        (
            "-3.997131",
            "quarterly",
            "continuous",
            "-28.960344412411199736548596959",
        ),
        (
            "-11.9",
            "monthly",
            "continuous",
            "-57.449900913384551930972411214",
        ),
    ] {
        let out = converted(rate, from, to);
        assert_eq!(out["meta"]["method_version"], "4", "{out}");
        assert_eq!(out["value"]["rate"], expected, "{rate} {from} to {to}");
        assert_eq!(
            step(&out, "Equivalent rate")["value"],
            expected,
            "{rate} {from} to {to}"
        );
    }
}

/// The formula of the equivalent rate writes the exact expression of the rate given, so that
/// its value can be recomputed from what the step writes; the growth over one year stays a
/// step of its own.
#[test]
fn the_equivalent_rate_writes_its_exact_expression() {
    for (rate, from, to, formula) in [
        (
            "-64.5",
            "continuous",
            "monthly",
            "12 × (e^((-64.5) / 12) − 1)",
        ),
        (
            "-3.997131",
            "quarterly",
            "monthly",
            "12 × ((1 + (-3.997131) / 4)^(4/12) − 1)",
        ),
        (
            "-3.997131",
            "quarterly",
            "continuous",
            "4 × ln(1 + (-3.997131) / 4)",
        ),
        ("0.05", "annual", "continuous", "ln(1 + 0.05)"),
        ("0.05", "continuous", "annual", "e^0.05 − 1"),
    ] {
        let out = converted(rate, from, to);
        assert_eq!(
            step(&out, "Equivalent rate")["formula"],
            formula,
            "{rate} {from} to {to}"
        );
        assert!(
            out["explain"]["steps"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["label"] == "Growth over one year"),
            "{out}"
        );
    }
}

/// The rate per payment period of a loan in rate form (a) is the exact expression of the rate
/// given rounded once: 1000 at −64.5 continuous, monthly, has the periodic rate
/// e^(−64.5 / 12) − 1 = −0.9953690812664667539073125737, where the engine gave
/// −0.9953584111663872211075899237 (u = 0.0046415888336127788924100763, the root of the growth
/// 10^-28). Repaid by 1000 it takes one instalment, the first amount owed
/// 1000 × (1 + i) = 4.6309187335332460926874263. At −64.47 the periodic rate is
/// −0.9953574894859446532259289815 and the final instalment 4.6425105140553467740710185.
#[test]
fn the_periodic_rate_of_a_loan_is_computed_from_the_rate_given() {
    for (rate, periodic, last) in [
        (
            "-64.5",
            "-0.9953690812664667539073125737",
            "4.6309187335332460926874263",
        ),
        (
            "-64.47",
            "-0.9953574894859446532259289815",
            "4.6425105140553467740710185",
        ),
    ] {
        let input = json!({"principal": "1000", "instalment": "1000", "timing": "ordinary",
                           "rate": rate, "compounding": "continuous",
                           "payment_frequency": "monthly", "regime": "analytical"});
        let out = run("loans.number_of_instalments", &input.to_string())
            .unwrap_or_else(|e| panic!("{} {e}", e.code()));
        assert_eq!(out["value"]["periodic_rate"], periodic, "{rate}");
        assert_eq!(out["value"]["number_of_instalments"], 1, "{rate}");
        assert_eq!(out["value"]["final_instalment"], last, "{rate}");
        assert_eq!(
            step(&out, "Periodic rate")["formula"],
            format!("e^(({rate}) / 12) − 1"),
            "{rate}"
        );
    }
}

/// Audit of 23e3002, regression R-A: with annual payments the gross periodic rate e^r of a
/// continuous rate from −64.2 to −65 rounds to 10^-28, one unit of its last place, so the rate
/// rounded less one unit is 0 and no interval was left (`FM-W022`, "the rate given cannot be
/// bounded above zero"), where ade1d08 gave one instalment. The lower end of the interval is
/// never below a proven positive lower bound of the exact gross rate (SPEC-0009 R36 item 7).
/// Each loan of 1000 repaid by 1000 or 1,000,000 takes one instalment, 1000 × (1 + i), with no
/// warning; the same rates with quarterly and monthly payments give the same. Expected values:
/// i = e^(r / m') − 1 rounded to 28 places, Python `decimal` at 90 digits.
#[test]
fn a_gross_rate_of_one_unit_keeps_an_interval_above_zero() {
    let cases = [
        ("-64.2", "annual", "0.0000000000000000000000001"),
        ("-64.4", "annual", "0.0000000000000000000000001"),
        ("-64.47", "annual", "0.0000000000000000000000001"),
        ("-64.5", "annual", "0.0000000000000000000000001"),
        ("-65", "annual", "0.0000000000000000000000001"),
        ("-64.2", "quarterly", "0.0001070467694842881477032"),
        ("-64.47", "quarterly", "0.0001000595828393579940557"),
        ("-65", "quarterly", "0.000087642482194436362887"),
        ("-64.2", "monthly", "4.7481509994114755842143093"),
        ("-65", "monthly", "4.4419284259342920911933312"),
    ];
    for (rate, frequency, last) in cases {
        for instalment in ["1000", "1000000"] {
            let input = json!({"principal": "1000", "instalment": instalment,
                               "timing": "ordinary", "rate": rate,
                               "compounding": "continuous", "payment_frequency": frequency, "regime": "analytical"});
            let out = run("loans.number_of_instalments", &input.to_string())
                .unwrap_or_else(|e| panic!("{} {e}", e.code()));
            let case = format!("{rate} {frequency} {instalment}");
            assert_eq!(out["value"]["number_of_instalments"], 1, "{case}");
            assert_eq!(out["value"]["final_instalment"], last, "{case}");
            // The rate below zero raises FM-W024 (SPEC-0009 R50), and nothing else.
            let codes: Vec<&str> = out["diagnostics"]["warnings"]
                .as_array()
                .map(|w| w.iter().map(|w| w["code"].as_str().unwrap()).collect())
                .unwrap_or_default();
            assert_eq!(codes, ["FM-W024"], "{case}: {}", out["diagnostics"]);
        }
    }
}
