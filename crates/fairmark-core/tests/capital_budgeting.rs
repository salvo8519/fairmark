//! SPEC-0016 (capital budgeting indicators): the errors, the computability table, the identity
//! of the DCF with an entry price, the chained equalities with the existing methods and the
//! conventions and explain steps of each new method. The golden cases of `tests/golden/` pin
//! the values; these tests pin what a golden file cannot (booleans, conventions, every error).

use std::str::FromStr;

use fairmark_core::run;
use rust_decimal::Decimal;
use serde_json::{json, Value};

#[allow(dead_code)]
mod common;

// ---------------------------------------------------------------- helpers

/// The result envelope of `method` on `input`; panics with the error otherwise.
fn ok(method: &str, input: &Value) -> Value {
    run(method, &input.to_string()).unwrap_or_else(|e| panic!("{method}: {} {e}", e.code()))
}

/// The error report of `method` on `input`; panics when it succeeds.
fn report(method: &str, input: &Value) -> Value {
    match run(method, &input.to_string()) {
        Ok(out) => panic!("{method} succeeded: {out:#}"),
        Err(e) => serde_json::to_value(e.to_report()).unwrap(),
    }
}

/// The entry of the report with `code` at `pointer`.
fn entry<'a>(report: &'a Value, code: &str, pointer: &str) -> &'a Value {
    report["errors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["code"] == code && e["pointer"] == pointer)
        .unwrap_or_else(|| panic!("no {code} at {pointer} in {report:#}"))
}

fn d(v: &Value) -> Decimal {
    Decimal::from_str(v.as_str().unwrap_or_else(|| panic!("not a decimal: {v}"))).unwrap()
}

fn conventions(out: &Value) -> Vec<String> {
    out["explain"]["conventions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_owned())
        .collect()
}

fn has_convention(out: &Value, text: &str) -> bool {
    conventions(out).iter().any(|c| c.contains(text))
}

/// The formula of the step labelled `label`.
fn step<'a>(out: &'a Value, label: &str) -> &'a Value {
    out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["label"] == label)
        .unwrap_or_else(|| panic!("no step {label:?} in {:#}", out["explain"]["steps"]))
}

/// The entry of `diagnostics.not_computed` at `pointer`.
fn not_computed<'a>(out: &'a Value, pointer: &str) -> &'a Value {
    out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["pointer"] == pointer)
        .unwrap_or_else(|| panic!("{pointer} not listed in {:#}", out["diagnostics"]))
}

fn not_computed_pointers(out: &Value) -> Vec<String> {
    out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["pointer"].as_str().unwrap().to_owned())
        .collect()
}

fn defaults(out: &Value) -> Vec<String> {
    out["meta"]["defaults_applied"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["pointer"].as_str().unwrap().to_owned())
        .collect()
}

const AC1: [&str; 5] = ["-1000", "300", "400", "500", "200"];

fn dated(flows: &[(&str, &str)]) -> Value {
    flows
        .iter()
        .map(|(date, amount)| json!({"date": date, "amount": amount}))
        .collect()
}

const XIRR_FLOWS: [(&str, &str); 5] = [
    ("2008-01-01", "-10000"),
    ("2008-03-01", "2750"),
    ("2008-10-30", "4250"),
    ("2009-02-15", "3250"),
    ("2009-04-01", "2750"),
];

// ---------------------------------------------------------------- tvm.payback

/// AC1a (R1a): `interpolation` is required, with no default; an unknown value is `enum`.
#[test]
fn ac1a_interpolation_is_required_and_has_no_default() {
    let r = report("tvm.payback", &json!({"cash_flows": AC1}));
    let e = entry(&r, "FM-E001", "/interpolation");
    assert_eq!(e["reason"], "missing", "{r:#}");
    let expected: Vec<&str> = e["expected"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(
        expected.contains(&"linear") && expected.contains(&"whole_period"),
        "{e:#}"
    );
    let r = report(
        "tvm.payback",
        &json!({"cash_flows": AC1, "interpolation": "whole_periods"}),
    );
    assert_eq!(entry(&r, "FM-E001", "/interpolation")["reason"], "enum");
}

/// AC1 (R1, R1a): the choice is reported as given; nothing is in `meta.defaults_applied`.
#[test]
fn ac1_the_interpolation_is_reported_as_given() {
    for (choice, period) in [("linear", "2.6"), ("whole_period", "3")] {
        let out = ok(
            "tvm.payback",
            &json!({"cash_flows": AC1, "interpolation": choice}),
        );
        assert_eq!(
            d(&out["value"]["payback_period"]),
            Decimal::from_str(period).unwrap()
        );
        assert_eq!(out["value"]["recovered"], true);
        assert!(defaults(&out).is_empty(), "{:#}", out["meta"]);
        assert!(
            has_convention(&out, &format!("interpolation: {choice} (given)")),
            "{:#?}",
            conventions(&out)
        );
    }
}

/// AC2 (R1): a cumulative value of exactly zero at period 3 gives 3 under both options.
#[test]
fn ac2_zero_cumulative_value_gives_the_period_under_both_options() {
    for choice in ["linear", "whole_period"] {
        let out = ok(
            "tvm.payback",
            &json!({"cash_flows": ["-1000", "300", "300", "400", "100"], "interpolation": choice}),
        );
        assert_eq!(
            d(&out["value"]["payback_period"]),
            Decimal::from(3),
            "{choice}"
        );
    }
}

/// AC3 (R2): every present value of the discounted payback equals that of `tvm.npv`, digit for
/// digit.
#[test]
fn ac3_present_values_are_those_of_npv() {
    let payback = ok(
        "tvm.payback",
        &json!({"cash_flows": AC1, "rate": "0.10", "interpolation": "linear"}),
    );
    let npv = ok("tvm.npv", &json!({"cash_flows": AC1, "rate": "0.10"}));
    assert_eq!(
        payback["value"]["present_values"], npv["value"]["present_values"],
        "the present values differ from tvm.npv"
    );
    assert_eq!(payback["value"]["discounted_recovered"], true);
    assert_eq!(
        d(&payback["value"]["discounted_payback_period"]),
        Decimal::from_str("3.154").unwrap()
    );
}

/// AC4 (R3): a series never recovered is a result, with `recovered` false and the reason naming
/// the cumulative value at the last period.
#[test]
fn ac4_not_recovered_is_a_result() {
    let out = ok(
        "tvm.payback",
        &json!({"cash_flows": ["-1000", "300", "300"], "interpolation": "linear"}),
    );
    assert!(out["value"]["payback_period"].is_null());
    assert_eq!(out["value"]["recovered"], false);
    let e = not_computed(&out, "/value/payback_period");
    assert_eq!(e["reason_code"], "not_defined");
    assert!(e["reason"].as_str().unwrap().contains("-400"), "{e:#}");
    assert!(
        has_convention(&out, "not recovered within the horizon"),
        "{:#?}",
        conventions(&out)
    );
    // The discounted payback is not recovered while the undiscounted one is.
    let out = ok(
        "tvm.payback",
        &json!({"cash_flows": ["-1000", "600", "500"], "rate": "0.20", "interpolation": "linear"}),
    );
    assert_eq!(out["value"]["recovered"], true);
    assert_eq!(out["value"]["discounted_recovered"], false);
    assert!(out["value"]["discounted_payback_period"].is_null());
    let e = not_computed(&out, "/value/discounted_payback_period");
    assert_eq!(e["reason_code"], "not_defined");
    assert!(e["reason"].as_str().unwrap().contains("-152.7"), "{e:#}");
}

/// AC5 (R4): nothing to recover is `FM-E006`; a first non-zero flow that is positive is
/// `FM-E001` `sign` at that flow.
#[test]
fn ac5_payback_needs_an_investment_first() {
    for flows in [json!(["0", "0"]), json!(["100", "200"])] {
        let r = report(
            "tvm.payback",
            &json!({"cash_flows": flows, "interpolation": "linear"}),
        );
        assert_eq!(r["code"], "FM-E006", "{r:#}");
        assert_eq!(r["pointer"], "/cash_flows", "{r:#}");
        assert!(r["message"].as_str().unwrap().contains("negative"), "{r:#}");
        assert_eq!(r["reason"], "sign", "{r:#}");
        assert_eq!(
            r["fix"],
            "give the investment as a negative amount, before the returns it earns"
        );
    }
    let r = report(
        "tvm.payback",
        &json!({"cash_flows": ["100", "-300", "400"], "interpolation": "linear"}),
    );
    let e = entry(&r, "FM-E001", "/cash_flows/0");
    assert_eq!(e["reason"], "sign");
    assert_eq!(
        e["expected"][0],
        "an outflow (a negative amount): the investment precedes its returns"
    );
    let r = report(
        "tvm.payback",
        &json!({"cash_flows": ["0", "100", "-300", "400"], "interpolation": "linear"}),
    );
    entry(&r, "FM-E001", "/cash_flows/1");
}

/// AC6 (R5): the payback keeps the first recovery and reports a cumulative value negative
/// again, with a convention line and no warning.
#[test]
fn ac6_cumulative_negative_again() {
    let out = ok(
        "tvm.payback",
        &json!({"cash_flows": ["-1000", "600", "600", "-500", "100"], "interpolation": "linear"}),
    );
    let v = &out["value"];
    assert_eq!(v["recovered"], true);
    assert_eq!(v["cumulative_negative_again"], true);
    assert_eq!(v["cumulative_negative_again_period"], 3);
    assert!(
        has_convention(&out, "negative again in period 3 (-300)"),
        "{:#?}",
        conventions(&out)
    );
    assert!(out["diagnostics"]["warnings"]
        .as_array()
        .unwrap()
        .is_empty());
    let out = ok(
        "tvm.payback",
        &json!({"cash_flows": AC1, "interpolation": "linear"}),
    );
    assert_eq!(out["value"]["cumulative_negative_again"], false);
    assert!(out["value"]["cumulative_negative_again_period"].is_null());
    let out = ok(
        "tvm.payback",
        &json!({"cash_flows": ["-1000", "300", "300"], "interpolation": "linear"}),
    );
    for field in [
        "cumulative_negative_again",
        "cumulative_negative_again_period",
    ] {
        assert!(out["value"][field].is_null(), "{field}");
        assert_eq!(
            not_computed(&out, &format!("/value/{field}"))["reason_code"],
            "not_applicable"
        );
    }
}

/// AC24, computability of `tvm.payback`: the rate is the only input whose absence leaves an
/// output not computed, each listed with `missing_input` and `[["/rate"]]`.
#[test]
fn ac24_payback_without_a_rate_lists_the_discounted_outputs() {
    let out = ok(
        "tvm.payback",
        &json!({"cash_flows": AC1, "interpolation": "linear"}),
    );
    let pointers = not_computed_pointers(&out);
    let discounted = [
        "/value/cumulative_present_values",
        "/value/discounted_cumulative_negative_again",
        "/value/discounted_cumulative_negative_again_period",
        "/value/discounted_payback_period",
        "/value/discounted_recovered",
        "/value/present_values",
    ];
    assert_eq!(pointers, discounted, "{:#}", out["diagnostics"]);
    for p in discounted {
        let e = not_computed(&out, p);
        assert_eq!(e["reason_code"], "missing_input");
        assert_eq!(e["missing_any_of"], json!([["/rate"]]));
        assert!(out.pointer(p).unwrap().is_null(), "{p}");
    }
    assert!(defaults(&out).is_empty());
    let r = report("tvm.payback", &json!({"interpolation": "linear"}));
    assert_eq!(entry(&r, "FM-E001", "/cash_flows")["reason"], "missing");
    let r = report(
        "tvm.payback",
        &json!({"cash_flows": [], "interpolation": "linear"}),
    );
    assert_eq!(r["code"], "FM-E002");
    let r = report(
        "tvm.payback",
        &json!({"cash_flows": AC1, "rate": "-1", "interpolation": "linear"}),
    );
    entry(&r, "FM-E003", "/rate");
}

/// AC22 (R21): the explain of `tvm.payback` shows the cumulative sums, the interpolation and
/// each present value as a division.
#[test]
fn ac22_payback_explain() {
    let out = ok(
        "tvm.payback",
        &json!({"cash_flows": AC1, "rate": "0.10", "interpolation": "linear"}),
    );
    assert_eq!(
        step(&out, "Cumulative cash flow, t = 1")["formula"],
        "-1000 + 300"
    );
    assert_eq!(step(&out, "Payback period")["formula"], "2 + 300 / 500");
    assert_eq!(
        step(&out, "Present value, t = 2")["formula"],
        "400 / (1 + 0.1)^2"
    );
    assert!(step(&out, "Discounted payback period")["formula"]
        .as_str()
        .unwrap()
        .starts_with("3 + 21.03681442524417731"));
    assert!(has_convention(&out, "cash_flows[0] occurs at t = 0"));
    let whole = ok(
        "tvm.payback",
        &json!({"cash_flows": AC1, "interpolation": "whole_period"}),
    );
    assert_eq!(step(&whole, "Payback period")["value"], "3");
}

// ---------------------------------------------------------------- tvm.profitability_index

/// AC7 (R6): the NPV equals that of `tvm.npv`, digit for digit, and so does every present value.
#[test]
fn ac7_profitability_index_npv_is_that_of_npv() {
    let input = json!({"rate": "0.10", "cash_flows": AC1});
    let pi = ok("tvm.profitability_index", &input);
    let npv = ok("tvm.npv", &input);
    assert_eq!(pi["value"]["npv"], npv["value"]["npv"]);
    assert_eq!(
        pi["value"]["present_values"],
        npv["value"]["present_values"]
    );
    assert_eq!(pi["value"]["initial_investment"], "1000");
    assert!(has_convention(&pi, "cash_flows[0] occurs at t = 0"));
    assert_eq!(
        step(&pi, "Profitability index")["formula"],
        format!(
            "{} / 1000",
            pi["value"]["pv_future_flows"].as_str().unwrap()
        )
    );
}

/// AC8 (R7): a first flow that is not an outflow is `FM-E001` `sign`; a later outflow is
/// accepted.
#[test]
fn ac8_profitability_index_needs_an_initial_investment() {
    for first in ["0", "500"] {
        let r = report(
            "tvm.profitability_index",
            &json!({"rate": "0.1", "cash_flows": [first, "300", "800"]}),
        );
        let e = entry(&r, "FM-E001", "/cash_flows/0");
        assert_eq!(e["reason"], "sign");
        assert_eq!(
            e["expected"][0],
            "an amount less than 0 (the initial investment, an outflow)"
        );
    }
    ok(
        "tvm.profitability_index",
        &json!({"rate": "0.1", "cash_flows": ["-1000", "800", "-200", "700"]}),
    );
}

/// R6, R12: two flows, the investment and one return, are enough for the profitability index
/// and the equivalent annual annuity (mutation testing of #496).
#[test]
fn two_flows_are_enough_for_the_index_and_the_annuity() {
    let input = json!({"rate": "0.10", "cash_flows": ["-100", "121"]});
    let pi = ok("tvm.profitability_index", &input);
    assert_eq!(d(&pi["value"]["profitability_index"]), Decimal::new(11, 1));
    let eaa = ok("tvm.equivalent_annual_annuity", &input);
    assert_eq!(eaa["value"]["life_periods"], 1);
    assert_eq!(
        d(&eaa["value"]["equivalent_annual_annuity"]),
        Decimal::from(11)
    );
}

/// AC24, computability of `tvm.profitability_index`: both inputs are required.
#[test]
fn ac24_profitability_index_requires_both_inputs() {
    let r = report("tvm.profitability_index", &json!({"cash_flows": AC1}));
    assert_eq!(entry(&r, "FM-E001", "/rate")["reason"], "missing");
    let r = report("tvm.profitability_index", &json!({"rate": "0.1"}));
    assert_eq!(entry(&r, "FM-E001", "/cash_flows")["reason"], "missing");
    let r = report(
        "tvm.profitability_index",
        &json!({"rate": "0.1", "cash_flows": ["-100"]}),
    );
    assert_eq!(entry(&r, "FM-E001", "/cash_flows")["reason"], "length");
    let r = report(
        "tvm.profitability_index",
        &json!({"rate": "0.1", "cash_flows": []}),
    );
    assert_eq!(r["code"], "FM-E002");
    let r = report(
        "tvm.profitability_index",
        &json!({"rate": "-1", "cash_flows": AC1}),
    );
    entry(&r, "FM-E003", "/rate");
}

// ---------------------------------------------------------------- tvm.equivalent_annual_annuity

/// AC13 (R12): the NPV equals that of `tvm.npv` and the factor the ordinary `factor` of
/// `tvm.annuity`, digit for digit; at a rate of zero, NPV / n with its own step.
#[test]
fn ac13_eaa_npv_and_factor_are_those_of_npv_and_annuity() {
    let input = json!({"rate": "0.10", "cash_flows": AC1});
    let eaa = ok("tvm.equivalent_annual_annuity", &input);
    let npv = ok("tvm.npv", &input);
    let annuity = ok(
        "tvm.annuity",
        &json!({"payment": "1", "rate": "0.10", "periods": 4, "timing": "ordinary"}),
    );
    assert_eq!(eaa["value"]["npv"], npv["value"]["npv"]);
    assert_eq!(eaa["value"]["annuity_factor"], annuity["value"]["factor"]);
    assert_eq!(eaa["value"]["life_periods"], 4);
    for text in ["end of each period", "\"annual\" names the period", "life"] {
        assert!(
            has_convention(&eaa, text),
            "{text}: {:#?}",
            conventions(&eaa)
        );
    }
    let zero = ok(
        "tvm.equivalent_annual_annuity",
        &json!({"rate": "0", "cash_flows": AC1}),
    );
    assert_eq!(zero["value"]["equivalent_annual_annuity"], "100");
    assert_eq!(
        step(&zero, "Equivalent annual annuity (rate zero, NPV / n)")["formula"],
        "400 / 4"
    );
}

/// AC14 (R12): two projects of lives 3 and 5 are ranked by their EAA as by their replacement
/// chains over 15 periods, each EAA equal to NPV(chain) / AF(15) within one unit of its last
/// digit.
#[test]
fn ac14_eaa_ranks_as_the_replacement_chain() {
    let rate = "0.10";
    let mut eaas = Vec::new();
    for flows in [
        vec!["-1000", "500", "500", "500"],
        vec!["-1500", "450", "450", "450", "450", "450"],
    ] {
        let life = flows.len() - 1;
        let eaa = ok(
            "tvm.equivalent_annual_annuity",
            &json!({"rate": rate, "cash_flows": flows}),
        );
        let mut chain = vec![Decimal::ZERO; 16];
        for start in (0..15).step_by(life) {
            for (t, cf) in flows.iter().enumerate() {
                chain[start + t] += Decimal::from_str(cf).unwrap();
            }
        }
        let chain: Vec<String> = chain.iter().map(Decimal::to_string).collect();
        let npv = ok("tvm.npv", &json!({"rate": rate, "cash_flows": chain}));
        let factor = ok(
            "tvm.annuity",
            &json!({"payment": "1", "rate": rate, "periods": 15, "timing": "ordinary"}),
        );
        let chained = d(&npv["value"]["npv"]) / d(&factor["value"]["factor"]);
        let direct = d(&eaa["value"]["equivalent_annual_annuity"]);
        assert!(
            (chained - direct).abs() <= Decimal::new(1, 24),
            "{direct} vs {chained}"
        );
        eaas.push(direct);
    }
    assert!(eaas[0] > eaas[1], "{eaas:?}");
}

/// AC24, computability of `tvm.equivalent_annual_annuity`: both inputs are required; a life
/// beyond the annuity factor's 10,000 periods is refused at the flows.
#[test]
fn ac24_eaa_requires_both_inputs() {
    let r = report("tvm.equivalent_annual_annuity", &json!({"cash_flows": AC1}));
    assert_eq!(entry(&r, "FM-E001", "/rate")["reason"], "missing");
    let r = report("tvm.equivalent_annual_annuity", &json!({"rate": "0.1"}));
    assert_eq!(entry(&r, "FM-E001", "/cash_flows")["reason"], "missing");
    let r = report(
        "tvm.equivalent_annual_annuity",
        &json!({"rate": "0.1", "cash_flows": ["-100"]}),
    );
    assert_eq!(entry(&r, "FM-E001", "/cash_flows")["reason"], "length");
    let r = report(
        "tvm.equivalent_annual_annuity",
        &json!({"rate": "-1", "cash_flows": AC1}),
    );
    entry(&r, "FM-E003", "/rate");
    let long: Vec<&str> = std::iter::once("-1")
        .chain(std::iter::repeat_n("1", 10_001))
        .collect();
    let r = report(
        "tvm.equivalent_annual_annuity",
        &json!({"rate": "0.1", "cash_flows": long}),
    );
    assert_eq!(entry(&r, "FM-E001", "/cash_flows")["reason"], "length");
}

// ---------------------------------------------------------------- tvm.xmirr

/// AC9 (R10): with whole year fractions and annual compounding, `tvm.xmirr` equals `tvm.mirr`
/// digit for digit.
#[test]
fn ac9_whole_years_give_the_digits_of_mirr() {
    let ecma = ["-120000", "39000", "30000", "21000", "37000", "46000"];
    for (n, reinvest) in [(6, "0.12"), (4, "0.12"), (6, "0.14")] {
        let flows = &ecma[..n];
        let dates: Vec<String> = (0..n).map(|k| format!("{}-01-01", 2010 + k)).collect();
        let pairs: Vec<(&str, &str)> = dates
            .iter()
            .map(String::as_str)
            .zip(flows.iter().copied())
            .collect();
        let x = ok(
            "tvm.xmirr",
            &json!({"cash_flows": dated(&pairs), "finance_rate": "0.10",
                    "reinvest_rate": reinvest, "day_count": "thirty_360"}),
        );
        let m = ok(
            "tvm.mirr",
            &json!({"cash_flows": flows, "finance_rate": "0.10", "reinvest_rate": reinvest}),
        );
        assert_eq!(x["value"]["xmirr"], m["value"]["mirr"], "{n} {reinvest}");
        for f in ["pv_negative_flows", "fv_positive_flows"] {
            assert_eq!(x["value"][f], m["value"][f], "{f}");
        }
    }
}

/// AC10 (R9): the time of a positive flow to the horizon is τ(D_j, D_N), and the convention
/// says so.
#[test]
fn ac10_time_to_the_horizon_is_measured_between_the_two_dates() {
    let out = ok(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2024-01-15", "-1000"), ("2024-01-31", "300"),
                                       ("2025-01-15", "900")]),
                "finance_rate": "0.10", "reinvest_rate": "0.12", "day_count": "thirty_360"}),
    );
    assert_eq!(
        d(&out["value"]["flows"][1]["years_to_horizon"]),
        Decimal::from(345) / Decimal::from(360)
    );
    assert!(
        has_convention(&out, "never as the difference"),
        "{:#?}",
        conventions(&out)
    );
}

/// AC11 (R8): the monthly result converted to annual by `rates.convert` gives the annual
/// result within one unit of its last digit.
#[test]
fn ac11_the_result_is_a_rate_of_the_chosen_compounding() {
    let base = json!({"cash_flows": dated(&XIRR_FLOWS), "finance_rate": "0.10",
                      "reinvest_rate": "0.12"});
    let annual = ok("tvm.xmirr", &base);
    let mut monthly_input = base.clone();
    monthly_input["compounding"] = json!("monthly");
    // The same economic rates quoted monthly: each converted from annual.
    for field in ["finance_rate", "reinvest_rate"] {
        let converted = ok(
            "rates.convert",
            &json!({"rate": base[field], "from": "annual", "to": "monthly"}),
        );
        monthly_input[field] = converted["value"]["rate"].clone();
    }
    let monthly = ok("tvm.xmirr", &monthly_input);
    let back = ok(
        "rates.convert",
        &json!({"rate": monthly["value"]["xmirr"], "from": "monthly", "to": "annual"}),
    );
    let (a, b) = (d(&annual["value"]["xmirr"]), d(&back["value"]["rate"]));
    assert!((a - b).abs() <= Decimal::new(1, 25), "{a} vs {b}");
}

/// AC11a (R8a): a flow netted on a date gives the result of the flows netted by hand, digit
/// for digit, one entry per date and the netting shown.
#[test]
fn ac11a_flows_of_a_date_are_netted_first() {
    let mut with = XIRR_FLOWS.to_vec();
    with.push(("2008-01-01", "40"));
    let mut by_hand = XIRR_FLOWS.to_vec();
    by_hand[0] = ("2008-01-01", "-9960");
    let input = |flows: &[(&str, &str)]| json!({"cash_flows": dated(flows), "finance_rate": "0.10", "reinvest_rate": "0.12"});
    let netted = ok("tvm.xmirr", &input(&with));
    let hand = ok("tvm.xmirr", &input(&by_hand));
    assert_eq!(netted["value"], hand["value"]);
    assert_eq!(netted["value"]["flows"].as_array().unwrap().len(), 5);
    assert_eq!(
        step(&netted, "Netted flows, 2008-01-01")["formula"],
        "-10000 + 40"
    );
    assert!(
        has_convention(&netted, "are netted (1 instant netted)"),
        "{:#?}",
        conventions(&netted)
    );
}

/// AC12 (R11): one sign after netting is `FM-E006` naming the netting; a rate at or below -m is
/// `FM-E003` at the rate, every rate reported.
#[test]
fn ac12_xmirr_errors() {
    let r = report(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2024-01-01", "-100"), ("2024-01-01", "100"),
                                       ("2025-01-01", "50")]),
                "finance_rate": "0.1", "reinvest_rate": "0.1"}),
    );
    assert_eq!(r["code"], "FM-E006");
    assert!(r["message"].as_str().unwrap().contains("netted"), "{r:#}");
    let flows = dated(&[("2024-01-01", "-100"), ("2025-01-01", "110")]);
    let r = report(
        "tvm.xmirr",
        &json!({"cash_flows": flows, "finance_rate": "-1", "reinvest_rate": "0.1"}),
    );
    entry(&r, "FM-E003", "/finance_rate");
    let r = report(
        "tvm.xmirr",
        &json!({"cash_flows": flows, "finance_rate": "-12", "reinvest_rate": "-13",
                "compounding": "monthly"}),
    );
    assert_eq!(r["errors"].as_array().unwrap().len(), 2, "{r:#}");
    let e = entry(&r, "FM-E003", "/reinvest_rate");
    assert!(
        e["pointers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p == "/compounding"),
        "{e:#}"
    );
    let r = report(
        "tvm.xmirr",
        &json!({"cash_flows": [{"date": "2024-02-30", "amount": "-1"},
                               {"date": "2025-01-01", "amount": "2"}],
                "finance_rate": "0.1", "reinvest_rate": "0.1"}),
    );
    assert_eq!(r["code"], "FM-E009");
    let r = report(
        "tvm.xmirr",
        &json!({"cash_flows": [], "finance_rate": "0.1", "reinvest_rate": "0.1"}),
    );
    assert_eq!(r["code"], "FM-E002");
}

/// Orchestrator decision of 2026-12-19 on an open case of R8: flows whose earliest and latest
/// dates are zero years apart under the day count (30 and 31 January under 30/360) have no
/// horizon to grow over: `FM-E001` `range` at `/cash_flows`, with `/day_count` read.
#[test]
fn xmirr_zero_horizon_is_refused_at_the_flows() {
    let r = report(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2024-01-30", "-100"), ("2024-01-31", "110")]),
                "finance_rate": "0.1", "reinvest_rate": "0.1", "day_count": "thirty_360"}),
    );
    let e = entry(&r, "FM-E001", "/cash_flows");
    assert_eq!(e["reason"], "range", "{r:#}");
    assert!(
        e["pointers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p == "/day_count"),
        "{e:#}"
    );
    // The same dates under Actual/365 Fixed are one day apart.
    ok(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2024-01-30", "-100"), ("2024-01-31", "110")]),
                "finance_rate": "0.1", "reinvest_rate": "0.1"}),
    );
}

/// AC24, computability of `tvm.xmirr`: the three inputs are required; the day count and the
/// compounding are documented defaults listed in `meta.defaults_applied`.
#[test]
fn ac24_xmirr_requires_three_inputs_and_reports_its_defaults() {
    let full = json!({"cash_flows": dated(&XIRR_FLOWS), "finance_rate": "0.1",
                      "reinvest_rate": "0.12"});
    for field in ["cash_flows", "finance_rate", "reinvest_rate"] {
        let mut input = full.clone();
        input.as_object_mut().unwrap().remove(field);
        let r = report("tvm.xmirr", &input);
        assert_eq!(
            entry(&r, "FM-E001", &format!("/{field}"))["reason"],
            "missing"
        );
    }
    let out = ok("tvm.xmirr", &full);
    assert_eq!(defaults(&out), ["/day_count", "/compounding"]);
    assert!(has_convention(&out, "day count: Actual/365 (Fixed)"));
}

/// AC22 (R21): the explain of `tvm.xmirr` shows each discounted and compounded flow and the
/// root with the numbers substituted.
#[test]
fn ac22_xmirr_explain() {
    let out = ok(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&XIRR_FLOWS), "finance_rate": "0.1", "reinvest_rate": "0.12"}),
    );
    assert!(step(
        &out,
        "PV at 2008-01-01 of the flow of 2008-01-01 (finance rate)"
    )["formula"]
        .as_str()
        .unwrap()
        .starts_with("-10000 / "));
    assert!(step(
        &out,
        "FV at 2009-04-01 of the flow of 2008-03-01 (reinvestment rate)"
    )["formula"]
        .as_str()
        .unwrap()
        .starts_with("2750 × (1 + 0.12)^("));
    assert!(
        step(&out, "Modified internal rate of return (dated flows)")["formula"]
            .as_str()
            .unwrap()
            .contains("^(1 / (456 / 365))")
    );
}

/// R21 (mutation testing of #496): the root shows the compounded positive flows over the
/// discounted negative ones as a positive amount; each choice is marked given or default on its
/// own; a date with one flow has no netting step.
#[test]
fn xmirr_explain_marks_each_choice_and_shows_the_root() {
    let out = ok(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&XIRR_FLOWS), "finance_rate": "0.1", "reinvest_rate": "0.12",
                "day_count": "act_365_fixed"}),
    );
    assert_eq!(defaults(&out), ["/compounding"]);
    assert!(
        has_convention(
            &out,
            "day count: Actual/365 (Fixed), ISDA 2006 §4.16(d) (given)"
        ),
        "{:#?}",
        conventions(&out)
    );
    assert!(
        has_convention(
            &out,
            "finance rate, reinvestment rate and result quoted with annual compounding \
             (effective annual rate) (default, ECMA-376)"
        ),
        "{:#?}",
        conventions(&out)
    );
    let v = &out["value"];
    assert_eq!(
        step(&out, "Modified internal rate of return (dated flows)")["formula"],
        format!(
            "({} / {})^(1 / (456 / 365)) − 1",
            v["fv_positive_flows"].as_str().unwrap(),
            -d(&v["pv_negative_flows"])
        )
    );
    let steps = out["explain"]["steps"].as_array().unwrap();
    assert!(
        !steps
            .iter()
            .any(|s| s["label"].as_str().unwrap().starts_with("Netted flows")),
        "{steps:#?}"
    );
}

// ---------------------------------------------------------------- entry price

fn dcf_base() -> Value {
    json!({
        "stages": [{"periods": 3, "projection": "given", "flows": ["100", "110", "120"]}],
        "wacc": "0.10",
        "timing": "end_of_period",
        "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}},
        "net_financial_position": {"gross_debt": "500", "cash": "120",
            "other_items": [{"name": "lease liabilities", "amount": "80"},
                            {"name": "derivative assets", "amount": "-15"}]},
        "non_operating_assets": [{"label": "Land held for sale", "value": "60"},
                                 {"label": "Equity investment", "value": "40"}]
    })
}

fn with_price(mut input: Value, price: &str, basis: Option<&str>) -> Value {
    input["entry_price"] = json!(price);
    if let Some(b) = basis {
        input["entry_price_basis"] = json!(b);
    }
    input
}

/// The value of a result without its `acquisition`, and its diagnostics without the entries of
/// `acquisition`: what R14 requires identical.
fn outside_acquisition(out: &Value) -> (Value, Value) {
    let mut value = out["value"].clone();
    value.as_object_mut().unwrap().remove("acquisition");
    let mut diagnostics = out["diagnostics"].clone();
    diagnostics["not_computed"]
        .as_array_mut()
        .unwrap()
        .retain(|e| {
            !e["pointer"]
                .as_str()
                .unwrap()
                .starts_with("/value/acquisition")
        });
    (value, diagnostics)
}

/// R14, R19: every existing golden input of `dcf.fcff` and `dcf.fcfe` that succeeds gives, with
/// an entry price added, the same outputs outside `acquisition`, digit for digit; without the
/// price, `acquisition` is null and nothing is listed for it.
#[test]
fn r14_the_entry_price_changes_nothing_else() {
    let mut checked = 0;
    for file in common::golden_files() {
        let case: Value = serde_norway::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let method = case["method"].as_str().unwrap();
        if !["dcf.fcff", "dcf.fcfe"].contains(&method) || case.get("expect_error").is_some() {
            continue;
        }
        if case["input"].get("entry_price").is_some() {
            continue;
        }
        let plain = ok(method, &case["input"]);
        assert!(
            plain["value"]["acquisition"].is_null(),
            "{}",
            file.display()
        );
        assert!(
            !not_computed_pointers(&plain)
                .iter()
                .any(|p| p.starts_with("/value/acquisition")),
            "{}",
            file.display()
        );
        let basis = (method == "dcf.fcff").then_some("enterprise");
        for price in ["1", "1000"] {
            let priced = ok(method, &with_price(case["input"].clone(), price, basis));
            assert_eq!(
                outside_acquisition(&priced),
                outside_acquisition(&plain),
                "{} with a price of {price}",
                file.display()
            );
            assert!(!priced["value"]["acquisition"].is_null());
        }
        checked += 1;
    }
    assert!(checked > 40, "{checked} DCF golden inputs checked");
}

/// AC15 (R14, R15): the NPV of the acquisition is the value compared minus the price; its IRR
/// equals that of `tvm.irr` on the flows of R15, digit for digit; the conventions name the
/// fixed terminal value and `analysis.goal_seek` on `/wacc`.
#[test]
fn ac15_acquisition_irr_is_that_of_irr_on_the_flows() {
    let out = ok(
        "dcf.fcff",
        &with_price(dcf_base(), "1400", Some("enterprise")),
    );
    let v = &out["value"];
    let a = &v["acquisition"];
    assert_eq!(a["basis"], "enterprise");
    assert_eq!(a["value_compared"], v["enterprise_value"]);
    assert_eq!(
        d(&a["npv"]),
        d(&v["enterprise_value"]) - Decimal::from(1400)
    );
    let discounted = d(&v["pv_explicit_period"]) + d(&v["terminal"]["present_value"]);
    let t0 = -Decimal::from(1400) + (d(&v["enterprise_value"]) - discounted);
    let mut flows: Vec<Decimal> = vec![t0];
    flows.extend(
        v["periods"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| d(&p["flow"])),
    );
    *flows.last_mut().unwrap() += d(&v["terminal"]["terminal_value"]);
    let flows: Vec<String> = flows.iter().map(Decimal::to_string).collect();
    let irr = ok("tvm.irr", &json!({"cash_flows": flows}));
    assert_eq!(a["irr"], irr["value"]["irr"]);
    assert_eq!(a["npv_at_irr"], irr["value"]["npv_at_irr"]);
    assert_eq!(a["solver"], irr["value"]["solver"]);
    assert_eq!(a["iterations"], irr["value"]["iterations"]);
    assert_eq!(a["tolerance"], irr["value"]["tolerance"]);
    assert_eq!(a["uniqueness_verified"], true);
    assert!(has_convention(
        &out,
        "terminal value enters as a fixed inflow"
    ));
    assert!(has_convention(&out, "analysis.goal_seek on /wacc"));
    assert_eq!(
        step(&out, "Acquisition: flow at t = 0")["formula"],
        format!(
            "-1400 + ({} − {})",
            v["enterprise_value"].as_str().unwrap(),
            discounted.normalize()
        )
    );
}

/// AC15a (R15): the discount rate at which the DCF value equals the price, with the terminal
/// value recomputed, differs from the IRR of the acquisition.
#[test]
fn ac15a_goal_seek_on_the_wacc_is_the_other_reading() {
    let priced = ok(
        "dcf.fcff",
        &with_price(dcf_base(), "1400", Some("enterprise")),
    );
    let irr = d(&priced["value"]["acquisition"]["irr"]);
    let seek = ok(
        "analysis.goal_seek",
        &json!({"method": "dcf.fcff", "base_input": dcf_base(), "variable_pointer": "/wacc",
                "output_pointer": "/enterprise_value", "target": "1400",
                "bracket": ["0.05", "0.5"]}),
    );
    let rate = d(&seek["value"]["solution"]);
    assert!((rate - irr).abs() > Decimal::new(1, 4), "{rate} vs {irr}");
}

/// AC16 (R15): on the equity basis the flow at t = 0 carries the net financial position.
#[test]
fn ac16_equity_basis_carries_the_net_financial_position() {
    let out = ok("dcf.fcff", &with_price(dcf_base(), "900", Some("equity")));
    let v = &out["value"];
    assert_eq!(v["acquisition"]["value_compared"], v["equity_value"]);
    let discounted = d(&v["pv_explicit_period"]) + d(&v["terminal"]["present_value"]);
    // 1076.4876... − 1421.4876... = −345: the net financial position, the lines added.
    assert_eq!(d(&v["equity_value"]) - discounted, Decimal::from(-345));
}

/// AC17 (R16): no outflow left, or two rates: the IRR is null with `not_defined`, the value and
/// the NPV are returned, never an error.
#[test]
fn ac17_irr_not_isolated_is_null() {
    let out = ok(
        "dcf.fcff",
        &with_price(dcf_base(), "50", Some("enterprise")),
    );
    let a = &out["value"]["acquisition"];
    assert!(a["irr"].is_null());
    for f in [
        "uniqueness_verified",
        "npv_at_irr",
        "solver",
        "iterations",
        "tolerance",
    ] {
        assert!(a[f].is_null(), "{f}");
    }
    assert!(!a["npv"].is_null());
    let e = not_computed(&out, "/value/acquisition/irr");
    assert_eq!(e["reason_code"], "not_defined");
    assert!(e["reason"].as_str().unwrap().contains("negative"), "{e:#}");
    let two = json!({"stages": [{"flows": ["230", "-132"]}], "wacc": "0.15",
                     "terminal": {"none": {}}, "entry_price": "100",
                     "entry_price_basis": "enterprise"});
    let out = ok("dcf.fcff", &two);
    assert!(out["value"]["acquisition"]["irr"].is_null());
    let e = not_computed(&out, "/value/acquisition/irr");
    assert!(
        e["reason"].as_str().unwrap().contains("{0.1}, {0.2}"),
        "{e:#}"
    );
}

/// AC18 (R17): `dcf.fcff` without a basis computes everything else and asks for the choice;
/// `dcf.fcfe` takes `equity` as a documented default and refuses `enterprise`.
#[test]
fn ac18_basis_of_the_entry_price() {
    let out = ok("dcf.fcff", &with_price(dcf_base(), "1400", None));
    let a = &out["value"]["acquisition"];
    assert_eq!(a["entry_price"], "1400");
    for f in ["npv", "irr", "basis", "value_compared"] {
        assert!(a[f].is_null(), "{f}: {a:#}");
    }
    for p in ["/value/acquisition/irr", "/value/acquisition/npv"] {
        let e = not_computed(&out, p);
        assert_eq!(e["reason_code"], "choice_required");
        assert_eq!(
            e["permitted"],
            json!([{"pointer": "/entry_price_basis", "values": ["enterprise", "equity"]}])
        );
    }
    assert!(!defaults(&out).contains(&"/entry_price_basis".to_owned()));
    let fcfe = json!({"stages": [{"flows": ["80", "85"]}], "cost_of_equity": "0.11",
                      "entry_price": "100"});
    let out = ok("dcf.fcfe", &fcfe);
    assert!(defaults(&out).contains(&"/entry_price_basis".to_owned()));
    assert_eq!(out["value"]["acquisition"]["basis"], "equity");
    let mut enterprise = fcfe.clone();
    enterprise["entry_price_basis"] = json!("enterprise");
    let r = report("dcf.fcfe", &enterprise);
    entry(&r, "FM-E019", "/entry_price_basis");
}

/// AC19 (R18): a price of zero or below is `FM-E001` `range`; a basis without a price is
/// `FM-E001` `requires`.
#[test]
fn ac19_entry_price_errors() {
    for price in ["0", "-5"] {
        let r = report(
            "dcf.fcff",
            &with_price(dcf_base(), price, Some("enterprise")),
        );
        let e = entry(&r, "FM-E001", "/entry_price");
        assert_eq!(e["reason"], "range");
        assert_eq!(e["expected"][0], "an amount greater than 0");
    }
    let mut basis_alone = dcf_base();
    basis_alone["entry_price_basis"] = json!("equity");
    let r = report("dcf.fcff", &basis_alone);
    assert_eq!(
        entry(&r, "FM-E001", "/entry_price_basis")["reason"],
        "requires"
    );
    let r = report(
        "dcf.fcfe",
        &json!({"stages": [{"flows": ["80"]}], "cost_of_equity": "0.11",
                "entry_price_basis": "equity"}),
    );
    assert_eq!(
        entry(&r, "FM-E001", "/entry_price_basis")["reason"],
        "requires"
    );
}

/// R19, AC20: the four methods are registered with status `preview`, at version 1 except
/// `tvm.xmirr` (version 2, SPEC-0016 R37); the DCF methods keep their versions.
#[test]
fn r19_versions_and_status() {
    // `tvm.xmirr` moved to version 2 by SPEC-0016 R37 (issue #556): its output fields of R34.
    for (id, version) in [
        ("tvm.payback", "1"),
        ("tvm.profitability_index", "1"),
        ("tvm.xmirr", "2"),
        ("tvm.equivalent_annual_annuity", "1"),
    ] {
        let m = fairmark_core::method(id).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(m.version, version, "{id}");
        assert_eq!(format!("{:?}", m.status).to_lowercase(), "preview", "{id}");
    }
    // Moved since by SPEC-0001, amendment of 2026-12-23 (issue #539).
    // Moved again by SPEC-0001 Decision 33 (issue #552): the exact net financial position.
    // Moved again by SPEC-0016 R42 (issue #556): the IRR of the acquisition on the NPV of the
    // totals rule.
    // Moved again by the amendment of 2026-12-26 (issue #561): every closed formula exact.
    assert_eq!(fairmark_core::method("dcf.fcff").unwrap().version, "9");
    // Moved again by SPEC-0001 Decision 34 (issue #552): the totals rule; then by SPEC-0016 R42.
    // Moved again by issue #561.
    assert_eq!(fairmark_core::method("dcf.fcfe").unwrap().version, "7");
}

// ---------------------------------------------------------------- code review of #496

/// B1 (R14): an entry price whose acquisition values exceed the decimal range never makes the
/// DCF fail: the fields it drives are null, listed as `out_of_range` with `/entry_price` and the
/// bridge line that sets their size among the inputs to change; every other output is that of
/// the input without the price.
#[test]
fn b1_an_acquisition_beyond_the_range_never_fails_the_dcf() {
    let mut base = dcf_base();
    base["net_financial_position"] =
        json!({"gross_debt": "70000000000000000000000000000", "cash": "0"});
    base.as_object_mut().unwrap().remove("non_operating_assets");
    let plain = ok("dcf.fcff", &base);
    let priced = ok(
        "dcf.fcff",
        &with_price(
            base.clone(),
            "70000000000000000000000000000",
            Some("equity"),
        ),
    );
    assert_eq!(
        outside_acquisition(&priced).0,
        outside_acquisition(&plain).0
    );
    let a = &priced["value"]["acquisition"];
    assert_eq!(a["entry_price"], "70000000000000000000000000000");
    assert!(!a["value_compared"].is_null());
    for f in [
        "npv",
        "irr",
        "uniqueness_verified",
        "npv_at_irr",
        "solver",
        "iterations",
        "tolerance",
    ] {
        assert!(a[f].is_null(), "{f}: {a:#}");
        let e = not_computed(&priced, &format!("/value/acquisition/{f}"));
        if f == "npv" || f == "irr" {
            let pointers = e["inputs_to_change_pointers"].as_array().unwrap();
            assert_eq!(e["reason_code"], "out_of_range", "{e:#}");
            assert!(pointers.iter().any(|p| p == "/entry_price"), "{e:#}");
            assert!(
                pointers.iter().any(|p| p == "/net_financial_position"),
                "{e:#}"
            );
        }
    }
}

/// S2: the basis of the entry price has no `default` keyword in either schema: its default
/// applies only with a price (`dcf.fcfe`), and the schema would state it unconditionally.
#[test]
fn s2_the_entry_price_basis_declares_no_default() {
    for method in ["dcf.fcff", "dcf.fcfe"] {
        let schema = fairmark_core::input_schema(method).unwrap();
        let field = &schema["properties"]["entry_price_basis"];
        assert!(!field.is_null(), "{method}");
        assert!(field.get("default").is_none(), "{method}: {field:#}");
    }
}

/// S4 (R11): flows whose dates span no time under the day count are refused at the flows,
/// with the day count given among the pointers and a fix that says what to change.
#[test]
fn s4_zero_horizon_says_what_to_change() {
    let r = report(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2024-01-30", "-100"), ("2024-01-31", "110")]),
                "finance_rate": "0.1", "reinvest_rate": "0.1", "day_count": "thirty_360"}),
    );
    let e = entry(&r, "FM-E001", "/cash_flows");
    assert!(
        e["message"].as_str().unwrap().contains("span no period"),
        "{e:#}"
    );
    let fix = e["fix"].as_str().unwrap_or_default();
    assert!(fix.contains("/day_count") && fix.contains("dates"), "{e:#}");
}

/// S5 (R8): every date given counts for the origin and the horizon, a date whose flows net to
/// zero included, as leading zero periods count in `tvm.mirr`; a zero net flow at the first or
/// the last date is warned, naming the date and its effect.
#[test]
fn s5_a_zero_flow_at_an_end_date_counts_and_is_warned() {
    let with_zero = ok(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2023-01-01", "0"), ("2024-01-01", "-1000"),
                                       ("2025-01-01", "1500")]),
                "finance_rate": "0.1", "reinvest_rate": "0.12"}),
    );
    assert_eq!(
        d(&with_zero["value"]["horizon_year_fraction"]),
        Decimal::from(731) / Decimal::from(365)
    );
    let w = &with_zero["diagnostics"]["warnings"][0];
    assert_eq!(w["code"], "FM-W019", "{:#}", with_zero["diagnostics"]);
    assert_eq!(w["pointer"], "/cash_flows/0");
    assert!(
        w["message"].as_str().unwrap().contains("2023-01-01"),
        "{w:#}"
    );
    assert!(has_convention(&with_zero, "every date given counts"));
    let without = ok(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2024-01-01", "-1000"), ("2025-01-01", "1500")]),
                "finance_rate": "0.1", "reinvest_rate": "0.12"}),
    );
    assert!(without["diagnostics"]["warnings"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(d(&with_zero["value"]["xmirr"]) < d(&without["value"]["xmirr"]));
    // The same meaning as tvm.mirr: a leading zero period lengthens the horizon.
    let mirr = ok(
        "tvm.mirr",
        &json!({"cash_flows": ["0", "-1000", "1500"], "finance_rate": "0.1",
                "reinvest_rate": "0.12"}),
    );
    let yearly = ok(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2023-01-01", "0"), ("2024-01-01", "-1000"),
                                       ("2025-01-01", "1500")]),
                "finance_rate": "0.1", "reinvest_rate": "0.12", "day_count": "thirty_360"}),
    );
    assert_eq!(yearly["value"]["xmirr"], mirr["value"]["mirr"]);
}

/// S6: the IRR of the acquisition is stated in the terms of the cash flows; with terms that
/// differ, the convention says that goal seek on the rate gives a rate in the terms of the
/// discount rates.
#[test]
fn s6_the_acquisition_irr_names_its_terms() {
    let out = ok(
        "dcf.fcff",
        &with_price(dcf_base(), "1400", Some("enterprise")),
    );
    assert!(has_convention(
        &out,
        "in the terms of the cash flows (nominal, as cash_flow_terms)"
    ));
    let mut real = dcf_base();
    real["cash_flow_terms"] = json!("real");
    real["inflation"] = json!("0.02");
    let out = ok("dcf.fcff", &with_price(real, "1400", Some("enterprise")));
    assert!(has_convention(
        &out,
        "in the terms of the cash flows (real, as cash_flow_terms)"
    ));
    assert!(
        has_convention(
            &out,
            "a rate in nominal terms, the terms of discount_rate_terms"
        ),
        "{:#?}",
        conventions(&out)
    );
}

/// S7: a price equal to the value compared has an NPV of zero and an IRR equal to the one
/// discount rate of the DCF, at end of period and at mid period, the terminal value at N or at
/// N − 0.5: the flows of R15 at that rate are the value of the DCF.
#[test]
fn s7_a_price_equal_to_the_value_returns_the_discount_rate() {
    let mid = |at: &str| {
        let mut v = dcf_base();
        v["timing"] = json!("mid_period");
        v["terminal_discount_time"] = json!(at);
        v
    };
    for base in [dcf_base(), mid("horizon"), mid("mid_period")] {
        let plain = ok("dcf.fcff", &base);
        let ev = plain["value"]["enterprise_value"]
            .as_str()
            .unwrap()
            .to_owned();
        let out = ok(
            "dcf.fcff",
            &with_price(base.clone(), &ev, Some("enterprise")),
        );
        let a = &out["value"]["acquisition"];
        assert_eq!(d(&a["npv"]), Decimal::ZERO);
        let irr = d(&a["irr"]);
        assert!(
            (irr - Decimal::new(10, 2)).abs() <= Decimal::new(1, 17),
            "{}: {irr}",
            base["timing"]
        );
    }
}

/// S8 (AC22): every step of `tvm.profitability_index` and `tvm.equivalent_annual_annuity` at a
/// rate other than zero, with the numbers substituted.
#[test]
fn s8_steps_of_profitability_index_and_eaa() {
    let input = json!({"rate": "0.1", "cash_flows": ["-1000", "300", "400", "500", "200"]});
    let pi = ok("tvm.profitability_index", &input);
    let future = pi["value"]["pv_future_flows"].as_str().unwrap();
    for (label, formula) in [
        ("Present value, t = 0", "-1000 / (1 + 0.1)^0"),
        ("Present value, t = 1", "300 / (1 + 0.1)^1"),
        ("Present value, t = 4", "200 / (1 + 0.1)^4"),
        ("Initial investment", "−(-1000)"),
    ] {
        assert_eq!(step(&pi, label)["formula"], formula, "{label}");
    }
    // The sums write their terms (SPEC-0016 R31, AC34).
    let pvs: Vec<&str> = pi["value"]["present_values"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap())
        .collect();
    assert_eq!(
        step(&pi, "Present value of the future flows")["formula"],
        pvs[1..].join(" + ")
    );
    assert_eq!(step(&pi, "Net present value")["formula"], pvs.join(" + "));
    assert_eq!(
        step(&pi, "Profitability index")["formula"],
        format!("{future} / 1000")
    );
    assert_eq!(
        step(&pi, "Present value of the future flows")["value"],
        future
    );
    let eaa = ok("tvm.equivalent_annual_annuity", &input);
    let v = &eaa["value"];
    assert_eq!(
        step(&eaa, "Present value, t = 3")["formula"],
        "500 / (1 + 0.1)^3"
    );
    assert_eq!(step(&eaa, "Net present value")["value"], v["npv"]);
    let factor = step(&eaa, "Annuity factor (level payments)");
    assert_eq!(factor["formula"], "[1 − (1 + 0.1)^−4] / 0.1");
    assert_eq!(factor["value"], v["annuity_factor"]);
    assert_eq!(
        step(&eaa, "Equivalent annual annuity")["formula"],
        format!(
            "{} / {}",
            v["npv"].as_str().unwrap(),
            v["annuity_factor"].as_str().unwrap()
        )
    );
}

/// Nit 9: a linear payback below the decimal precision is never a silent 0: it is null, listed
/// as `out_of_range` with the flows that set it. (The share of the period of recovery is at most
/// 1, so the period is never beyond the range.)
#[test]
fn n9_a_payback_period_out_of_the_range_is_reported() {
    for flows in [
        json!([
            "-0.0000000000000000000000000001",
            "79000000000000000000000000000"
        ]),
        json!([
            "-0.0000000000000000000000000001",
            "70000000000000000000000000000",
            "1"
        ]),
    ] {
        let out = ok(
            "tvm.payback",
            &json!({"cash_flows": flows, "interpolation": "linear"}),
        );
        assert!(out["value"]["payback_period"].is_null(), "{flows}");
        assert_eq!(out["value"]["recovered"], true);
        let e = not_computed(&out, "/value/payback_period");
        assert_eq!(e["reason_code"], "out_of_range", "{e:#}");
        assert_eq!(
            e["inputs_to_change_pointers"],
            json!(["/cash_flows/0", "/cash_flows/1"])
        );
    }
}

/// Nit 10 (ADR 0014 G5): `tvm.xmirr` reports every input error in one report.
#[test]
fn n10_xmirr_reports_every_error() {
    let r = report(
        "tvm.xmirr",
        &json!({"cash_flows": [], "finance_rate": "-1", "reinvest_rate": "-2"}),
    );
    entry(&r, "FM-E002", "/cash_flows");
    entry(&r, "FM-E003", "/finance_rate");
    entry(&r, "FM-E003", "/reinvest_rate");
    let r = report(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2024-01-01", "100"), ("2025-01-01", "50")]),
                "finance_rate": "-1", "reinvest_rate": "0.1"}),
    );
    entry(&r, "FM-E006", "/cash_flows");
    entry(&r, "FM-E003", "/finance_rate");
}

/// Nit 11: the netting of a date writes a negative amount as a subtraction.
#[test]
fn n11_netting_writes_a_subtraction() {
    let out = ok(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2024-01-01", "-100"), ("2024-01-01", "-40"),
                                       ("2025-01-01", "200")]),
                "finance_rate": "0.1", "reinvest_rate": "0.1"}),
    );
    assert_eq!(
        step(&out, "Netted flows, 2024-01-01")["formula"],
        "-100 − 40"
    );
}

/// Audit D1 (R1, R20): the recovery is decided on the exact cumulative present value, so an
/// exact break-even is recovered at its period, never null or one period late; the values shown
/// stay rounded once each.
#[test]
fn d1_an_exact_break_even_is_recovered_at_its_period() {
    for (flows, rate, interpolation, period) in [
        (json!(["-1", "0.5", "0.75", "1.125"]), "0.5", "linear", 3),
        (
            json!(["-1", "0.5", "0.75", "1.125", "1"]),
            "0.5",
            "whole_period",
            3,
        ),
        (json!(["-1000", "141.3", "1054.57"]), "0.10", "linear", 2),
    ] {
        let out = ok(
            "tvm.payback",
            &json!({"cash_flows": flows, "rate": rate, "interpolation": interpolation}),
        );
        let v = &out["value"];
        assert_eq!(v["discounted_recovered"], true, "{flows}");
        assert_eq!(
            d(&v["discounted_payback_period"]),
            Decimal::from(period),
            "{flows}"
        );
        assert_eq!(v["discounted_cumulative_negative_again"], false, "{flows}");
        assert!(
            has_convention(&out, "exact cumulative present value"),
            "{flows}"
        );
    }
}

/// Audit D2, amended by the promotion audit F6 (SPEC-0016 R29) and by R42: the convention
/// states the bound that holds, from the last digits of the values shown (tested in
/// `capital_budgeting_promotion.rs`, AC32).
#[test]
fn d2_the_pi_convention_names_the_digit() {
    let out = ok(
        "tvm.profitability_index",
        &json!({"rate": "0.1", "cash_flows": ["-1000", "300", "400"]}),
    );
    assert!(has_convention(
        &out,
        "at most (n + 2)/2 units in the last digit of the largest of those values"
    ));
}

/// Audit D3: the starting point of the acquisition IRR is fixed, not a default.
#[test]
fn d3_the_starting_point_of_the_acquisition_irr_is_fixed() {
    let out = ok(
        "dcf.fcff",
        &with_price(dcf_base(), "1400", Some("enterprise")),
    );
    assert!(has_convention(&out, "Newton starting point: 0.1 (fixed)"));
    assert!(!has_convention(
        &out,
        "Newton starting point: 0.1 (default)"
    ));
}

// ---------------------------------------------------------------- second review of #496

/// Second review N1: the exact signs of the payback take linear memory and bounded time at the
/// longest series accepted, 10,001 flows at a rate of 28 decimals; one flow more is refused as
/// for `tvm.equivalent_annual_annuity` (`FM-E001` `length`).
#[test]
fn n1_payback_at_the_longest_series_is_linear() {
    let rate = "0.0123456789012345678901234567";
    let mut flows: Vec<String> = vec!["-100".to_owned()];
    flows.extend((1..10_001).map(|k| format!("{}.{:04}", k % 7, k % 10_000)));
    let input = json!({"cash_flows": flows, "rate": rate, "interpolation": "linear"});
    let started = std::time::Instant::now();
    let out = ok("tvm.payback", &input);
    let elapsed = started.elapsed();
    assert_eq!(out["value"]["discounted_recovered"], true);
    let npv = std::time::Instant::now();
    ok("tvm.npv", &json!({"cash_flows": flows, "rate": rate}));
    let npv = npv.elapsed();
    // A bound of the order of tvm.npv on the same series, not of the square of the horizon.
    assert!(
        elapsed <= npv * 20 + std::time::Duration::from_secs(2),
        "tvm.payback {elapsed:?}, tvm.npv {npv:?}"
    );
    let mut longer = flows.clone();
    longer.push("1".to_owned());
    let r = report(
        "tvm.payback",
        &json!({"cash_flows": longer, "rate": rate, "interpolation": "linear"}),
    );
    assert_eq!(entry(&r, "FM-E001", "/cash_flows")["reason"], "length");
}

/// Second review N8: a long series whose cumulative stays too close to zero for the displayed
/// values to decide its sign, so the exact recurrence runs to the recovery period and beyond.
/// Expected value from an exact rational reference (Python `fractions`): recovery in period
/// 539, payback 538.63397666739268254173206659933..., shown with 28 significant digits.
#[test]
fn n8_payback_decided_by_the_exact_recurrence_on_a_long_series() {
    let mut flows: Vec<String> = vec!["-8.100000072900000663390006038".to_owned()];
    flows.extend((0..10_000).map(|_| "1".to_owned()));
    let input = json!({
        "cash_flows": flows,
        "rate": "0.1234567890123456789012345678",
        "interpolation": "linear"
    });
    let out = ok("tvm.payback", &input);
    assert_eq!(out["value"]["discounted_recovered"], true);
    assert_eq!(
        out["value"]["discounted_payback_period"],
        "538.6339766673926825417320666"
    );
}

/// Second review N2: the warning of a zero net flow at an end date says which way the XMIRR
/// moves: towards the reinvestment rate for a later horizon, as in this case where it rises.
#[test]
fn n2_the_zero_end_date_warning_says_which_way_the_rate_moves() {
    let base = [("2024-01-01", "-1000"), ("2025-01-01", "1010")];
    let mut later = base.to_vec();
    later.push(("2026-01-01", "0"));
    let input = |flows: &[(&str, &str)]| json!({"cash_flows": dated(flows), "finance_rate": "0.10", "reinvest_rate": "0.12"});
    let without = ok("tvm.xmirr", &input(&base));
    let with = ok("tvm.xmirr", &input(&later));
    assert!(d(&with["value"]["xmirr"]) > d(&without["value"]["xmirr"]));
    let message = with["diagnostics"]["warnings"][0]["message"]
        .as_str()
        .unwrap();
    assert!(
        message.contains("towards the reinvestment rate"),
        "{message}"
    );
    assert!(!message.contains("towards zero"), "{message}");
    let earlier = ok(
        "tvm.xmirr",
        &input(&[
            ("2023-01-01", "0"),
            ("2024-01-01", "-1000"),
            ("2025-01-01", "1500"),
        ]),
    );
    let message = earlier["diagnostics"]["warnings"][0]["message"]
        .as_str()
        .unwrap();
    assert!(message.contains("towards the finance rate"), "{message}");
}

/// Re-audit N1: an IRR not computed because the flow at t = 0 (the price plus the bridge lines)
/// exceeds the decimal range says so, not that the IRR exceeds it.
#[test]
fn a1_the_out_of_range_reason_names_the_flow_at_t_zero() {
    let mut base = dcf_base();
    base["net_financial_position"] =
        json!({"gross_debt": "70000000000000000000000000000", "cash": "0"});
    base.as_object_mut().unwrap().remove("non_operating_assets");
    let out = ok(
        "dcf.fcff",
        &with_price(base, "70000000000000000000000000000", Some("equity")),
    );
    let reason = not_computed(&out, "/value/acquisition/irr")["reason"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(reason.contains("flow at t = 0"), "{reason}");
    assert!(
        !reason.contains("IRR of the acquisition exceeds"),
        "{reason}"
    );
}

/// R16 (mutation testing of #496): a solver that does not converge leaves the IRR not defined,
/// with the iterations in its reason; the DCF and the NPV of the acquisition are returned. A
/// price far above the value puts the rate below the grid, where Newton's method from 0.1 does
/// not settle within 200 iterations.
#[test]
fn an_irr_that_does_not_converge_is_not_defined() {
    let mut base = dcf_base();
    base.as_object_mut().unwrap().remove("non_operating_assets");
    let out = ok(
        "dcf.fcff",
        &with_price(base, "1000000000000000000000000000", Some("enterprise")),
    );
    let a = &out["value"]["acquisition"];
    assert!(a["irr"].is_null(), "{a:#}");
    assert!(!a["npv"].is_null(), "{a:#}");
    let e = not_computed(&out, "/value/acquisition/irr");
    assert_eq!(e["reason_code"], "not_defined", "{e:#}");
    assert_eq!(
        e["reason"],
        "the solver did not converge after 200 iterations"
    );
    assert!(
        has_convention(
            &out,
            "IRR of the acquisition not defined: the solver did not converge after 200 iterations"
        ),
        "{:#?}",
        conventions(&out)
    );
}

/// R15 (mutation testing of #496): the convention of the trial rate in the half periods is
/// written under mid-period timing only.
#[test]
fn the_mid_period_convention_of_the_irr_follows_the_timing() {
    const MID: &str = "IRR of the acquisition under mid-period timing";
    let end = ok("dcf.fcff", &with_price(dcf_base(), "1000", Some("equity")));
    assert!(!end["value"]["acquisition"]["irr"].is_null());
    assert!(!has_convention(&end, MID), "{:#?}", conventions(&end));
    let mut mid = dcf_base();
    mid["timing"] = json!("mid_period");
    mid["terminal_discount_time"] = json!("horizon");
    let mid = ok("dcf.fcff", &with_price(mid, "1000", Some("equity")));
    assert!(!mid["value"]["acquisition"]["irr"].is_null());
    assert!(has_convention(&mid, MID), "{:#?}", conventions(&mid));
}

/// B1 on the enterprise basis (mutation testing of #496): an NPV beyond the range names the
/// price and the bridge lines between the discounted flows and the enterprise value, the
/// non-operating assets, and never the lines of the equity bridge.
#[test]
fn an_enterprise_npv_beyond_the_range_names_the_enterprise_lines() {
    let mut base = dcf_base();
    base["stages"][0]["flows"] = json!(["-1", "-1", "-5000000000000000000000000000"]);
    let out = ok(
        "dcf.fcff",
        &with_price(base, "50000000000000000000000000000", Some("enterprise")),
    );
    assert!(out["value"]["acquisition"]["npv"].is_null());
    let e = not_computed(&out, "/value/acquisition/npv");
    assert_eq!(e["reason_code"], "out_of_range", "{e:#}");
    assert_eq!(
        e["inputs_to_change_pointers"],
        json!(["/entry_price", "/non_operating_assets"]),
        "{e:#}"
    );
}
