//! The numerical audit and the code review of 2026-12-26 of pull request #557 (SPEC-0016
//! R43 to R48): exact netting of the flows of one instant, the function the IRR solvers set to
//! zero, the wording of the conventions, sums written as subtractions, the root of a MIRR whose
//! sum is below the precision, and the report of flows that lose a sign when netted.
//!
//! Independent source of every expected value: Python 3 `fractions.Fraction` (exact rationals)
//! for the nets, and `decimal` at 60 significant digits (`Decimal.ln`, `Decimal.exp`) for the
//! fractional powers of the XMIRR, written apart from the engine by the core engineer and
//! agreeing with the values of the numerical audit of 2026-12-26.

use std::str::FromStr;

use fairmark_core::{method, run};
use rust_decimal::Decimal;
use serde_json::{json, Value};

fn ok(method: &str, input: &Value) -> Value {
    run(method, &input.to_string()).unwrap_or_else(|e| panic!("{method}: {} {e}", e.code()))
}

fn report(method: &str, input: &Value) -> Value {
    match run(method, &input.to_string()) {
        Ok(out) => panic!("{method} succeeded: {out:#}"),
        Err(e) => serde_json::to_value(e.to_report()).unwrap(),
    }
}

fn d(v: &Value) -> Decimal {
    Decimal::from_str(v.as_str().unwrap_or_else(|| panic!("not a decimal: {v}"))).unwrap()
}

/// `|value − expected| ≤ tolerance`.
fn close(value: &Value, expected: &str, tolerance: &str) {
    let (v, e, t) = (
        d(value),
        Decimal::from_str(expected).unwrap(),
        Decimal::from_str(tolerance).unwrap(),
    );
    assert!((v - e).abs() <= t, "{v} is not within {t} of {e}");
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

fn steps(out: &Value) -> &Vec<Value> {
    out["explain"]["steps"].as_array().unwrap()
}

/// The step whose label starts with `label`.
fn step<'a>(out: &'a Value, label: &str) -> &'a Value {
    steps(out)
        .iter()
        .find(|s| s["label"].as_str().unwrap().starts_with(label))
        .unwrap_or_else(|| panic!("no step {label:?} in {:#}", out["explain"]["steps"]))
}

fn dated(flows: &[(&str, &str)]) -> Value {
    flows
        .iter()
        .map(|(date, amount)| json!({"date": date, "amount": amount}))
        .collect()
}

const E: &str = "10000000000000000000000000000";
const ULP: &str = "0.0000000000000000000000000001";

fn xmirr(flows: &[(&str, &str)]) -> Value {
    ok(
        "tvm.xmirr",
        &json!({"cash_flows": dated(flows), "finance_rate": "0.1", "reinvest_rate": "0.1"}),
    )
}

// ---------------------------------------------------------------- B1: exact netting (R43)

/// B1, reproducer B: E − 0.4 − E + 0.3 on one date nets to −0.1 exactly (the decimal
/// additions in order gave +0.3). The netting step writes its terms, a negative term as a
/// subtraction. PV− = −5 − 0.1 / 1.1^(366/365) = −5.09088535548268738236693719819…, FV+ =
/// 7, XMIRR = (7 / 5.0908…)^(365/731) − 1 = 0.17235127966705239877945802376…
#[test]
fn b1_the_net_of_one_instant_is_exact() {
    let minus_e = format!("-{E}");
    let out = xmirr(&[
        ("2020-01-01", "-5"),
        ("2021-01-01", E),
        ("2021-01-01", "-0.4"),
        ("2021-01-01", &minus_e),
        ("2021-01-01", "0.3"),
        ("2022-01-01", "7"),
    ]);
    let s = step(&out, "Netted flows, 2021-01-01");
    assert_eq!(s["value"], "-0.1");
    assert_eq!(s["formula"], format!("{E} − 0.4 − {E} + 0.3"));
    let v = &out["value"];
    assert_eq!(v["flows"][1]["amount"], "-0.1");
    close(
        &v["pv_negative_flows"],
        "-5.0908853554826873823669371982",
        ULP,
    );
    assert_eq!(v["fv_positive_flows"], "7");
    close(&v["xmirr"], "0.1723512796670523987794580238", ULP);
}

/// B1, reproducer A: E + 0.4 + 0.4 on one date nets to 10000000000000000000000000000.8, rounded
/// once to 10000000000000000000000000001 (each addition rounded gave E).
#[test]
fn b1_a_net_is_rounded_once() {
    let out = xmirr(&[
        ("2020-01-01", "-5"),
        ("2021-01-01", E),
        ("2021-01-01", "0.4"),
        ("2021-01-01", "0.4"),
    ]);
    assert_eq!(
        out["value"]["flows"][1]["amount"],
        "10000000000000000000000000001"
    );
}

/// B1, reproducer C: 7 × 10^28 + 7 × 10^28 − 7 × 10^28 on one date nets to 7 × 10^28, which
/// fits: no partial sum of a net is `FM-E008`.
#[test]
fn b1_a_partial_net_beyond_the_range_is_not_an_error() {
    let seven = "70000000000000000000000000000";
    let minus = format!("-{seven}");
    let out = xmirr(&[
        ("2020-01-01", "-5"),
        ("2021-01-01", seven),
        ("2021-01-01", seven),
        ("2021-01-01", &minus),
    ]);
    assert_eq!(out["value"]["flows"][1]["amount"], seven);
}

/// B1, `tvm.xirr`: −5; E + 0.4 − E − 0.3 = 0.1 (exact; the decimal additions gave −0.3);
/// −1; 10. The exact nets −5, 0.1, −1, 10 change sign three times, so the uniqueness of the
/// rate is not proven; with the rounded nets it was.
#[test]
fn b1_xirr_counts_the_signs_of_the_exact_nets() {
    let minus_e = format!("-{E}");
    let out = ok(
        "tvm.xirr",
        &json!({"cash_flows": dated(&[("2020-01-01", "-5"), ("2021-01-01", E),
                                      ("2021-01-01", "0.4"), ("2021-01-01", &minus_e),
                                      ("2021-01-01", "-0.3"), ("2022-01-01", "-1"),
                                      ("2023-01-01", "10")])}),
    );
    assert_eq!(out["value"]["uniqueness_verified"], false, "{out:#}");
}

// ---------------------------------------------------------------- S1, N3: conventions (R44)

const SOLVED_NPV: &str = "the function set to zero is the NPV of tvm.npv: each present value \
                          rounded once, their exact sum rounded once (the totals rule)";

/// S1: the IRR methods and the IRR of an acquisition state the function they set to zero.
#[test]
fn s1_the_solvers_state_the_function_they_set_to_zero() {
    let irr = ok("tvm.irr", &json!({"cash_flows": ["-100", "60", "60"]}));
    assert!(has_convention(&irr, SOLVED_NPV), "{:#?}", conventions(&irr));
    let xirr = ok(
        "tvm.xirr",
        &json!({"cash_flows": dated(&[("2020-01-01", "-100"), ("2021-01-01", "110")])}),
    );
    assert!(
        has_convention(
            &xirr,
            "the function set to zero is the XNPV of tvm.xnpv: each present value rounded once, \
             their exact sum rounded once (the totals rule)"
        ),
        "{:#?}",
        conventions(&xirr)
    );
    for (id, basis) in [("dcf.fcff", "enterprise"), ("dcf.fcfe", "equity")] {
        let input = if id == "dcf.fcff" {
            dcf_input()
        } else {
            fcfe_input()
        };
        let mut input = input;
        input["entry_price"] = json!("1400");
        input["entry_price_basis"] = json!(basis);
        let out = ok(id, &input);
        assert!(
            has_convention(
                &out,
                "IRR of the acquisition: the function set to zero is the NPV of tvm.npv"
            ),
            "{id}: {:#?}",
            conventions(&out)
        );
        // N3: the last explicit flow and the terminal value at one time form one flow.
        assert!(
            has_convention(
                &out,
                "the last flow of the acquisition is the last explicit flow plus the terminal \
                 value, their exact sum rounded once"
            ),
            "{id}: {:#?}",
            conventions(&out)
        );
    }
}

fn dcf_input() -> Value {
    json!({
        "stages": [{"periods": 3, "projection": "given", "flows": ["100", "110", "120"]}],
        "wacc": "0.10",
        "timing": "end_of_period",
        "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}}
    })
}

fn fcfe_input() -> Value {
    json!({
        "stages": [{"periods": 3, "projection": "given", "flows": ["100", "110", "120"]}],
        "cost_of_equity": "0.10",
        "timing": "end_of_period",
        "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}}
    })
}

/// N1: one line states the totals rule in a sentence about one total, and the rounding
/// convention is not repeated inside it.
#[test]
fn n1_the_totals_line_is_one_sentence_without_the_rounding_repeated() {
    let flows = json!(["-100", "60", "60"]);
    let dated_flows = dated(&[("2025-01-01", "-100"), ("2026-01-01", "60")]);
    for (id, input, total) in [
        (
            "tvm.npv",
            json!({"rate": "0.1", "cash_flows": flows}),
            "the NPV",
        ),
        (
            "tvm.profitability_index",
            json!({"rate": "0.1", "cash_flows": flows}),
            "the NPV",
        ),
        (
            "tvm.equivalent_annual_annuity",
            json!({"rate": "0.1", "cash_flows": flows}),
            "the NPV",
        ),
        (
            "tvm.present_value",
            json!({"rate": "0.1", "cash_flows": ["60", "60"], "timing": "end_of_period"}),
            "the present value",
        ),
        (
            "tvm.xnpv",
            json!({"rate": "0.1", "cash_flows": dated_flows}),
            "the XNPV",
        ),
    ] {
        let out = ok(id, &input);
        let line = format!(
            "totals rule: {total} is the exact sum of the present values shown, rounded once"
        );
        let lines = conventions(&out);
        let totals: Vec<&String> = lines
            .iter()
            .filter(|c| c.starts_with("totals rule:"))
            .collect();
        assert_eq!(totals.len(), 1, "{id}: {lines:#?}");
        assert!(totals[0].starts_with(&line), "{id}: {lines:#?}");
        assert!(!totals[0].contains("each the exact sum"), "{id}");
        assert!(!totals[0].contains("96-bit mantissa"), "{id}");
    }
}

// ---------------------------------------------------------------- N2, review 5: subtractions

/// N2: the cumulative steps of `tvm.payback` write a negative term as a subtraction:
/// `-70 − 5`, never `-70 + -5`.
#[test]
fn n2_cumulative_steps_write_a_subtraction() {
    let out = ok(
        "tvm.payback",
        &json!({"cash_flows": ["-70", "-5", "100"], "interpolation": "whole_period"}),
    );
    let s = step(&out, "Cumulative cash flow, t = 1");
    assert_eq!(s["formula"], "-70 − 5");
    assert_eq!(s["value"], "-75");
    assert!(!steps(&out)
        .iter()
        .any(|s| s["formula"].as_str().unwrap().contains("+ -")));
}

/// Review 5: the sums of `tvm.mirr` are written through the shared helper: −100 and −20 at
/// t = 0 and t = 1 at a finance rate of 0.25 are −100 and −16; their sum is written
/// `-100 − 16`.
#[test]
fn review5_mirr_writes_its_sums_through_the_shared_helper() {
    let out = ok(
        "tvm.mirr",
        &json!({"cash_flows": ["-100", "-20", "200"], "finance_rate": "0.25",
                "reinvest_rate": "0.1"}),
    );
    let s = step(&out, "PV of negative flows at the finance rate");
    assert_eq!(s["formula"], "-100 − 16");
    assert_eq!(s["value"], "-116");
    let s = step(&out, "FV of positive flows at the reinvestment rate");
    assert_eq!(s["formula"], "200");
}

// ---------------------------------------------------------------- review 2: no division by 0

/// Review 2: `tvm.mirr` with flows 0, −10^-28, 1 at a finance rate of 1: PV− = −0.5 ×
/// 10^-28, below the precision, shown 0. The step of the rate divides by the exact −PV−,
/// says so, and never writes a division by the 0 shown.
#[test]
fn review2_the_rate_never_divides_by_a_zero_shown() {
    let out = ok(
        "tvm.mirr",
        &json!({"cash_flows": ["0", "-0.0000000000000000000000000001", "1"],
                "finance_rate": "1", "reinvest_rate": "0"}),
    );
    assert_eq!(out["value"]["pv_negative_flows"], "0");
    let s = step(&out, "Modified internal rate of return");
    let formula = s["formula"].as_str().unwrap();
    assert!(!formula.contains("/ 0)"), "{s:#}");
    assert_eq!(formula, "(1 / −PV−)^(1/2) − 1");
    assert!(
        s["label"]
            .as_str()
            .unwrap()
            .contains("divided by the exact −PV−"),
        "{s:#}"
    );
}

/// Review 2 with AC27: an XMIRR whose FV+ is below the precision, under annual and continuous
/// compounding: the step takes the exact FV+, never `(0 / x)` nor `ln(0 / x)`.
#[test]
fn review2_the_xmirr_root_never_takes_a_zero_shown() {
    // Under continuous compounding the rate has no bound: −10 over ten years compounds
    // 10^-20 to about 10^-63, below the precision.
    for (compounding, reinvest) in [("annual", "-0.99"), ("continuous", "-10")] {
        let out = ok(
            "tvm.xmirr",
            &json!({"cash_flows": dated(&[("2020-01-01", "-100"),
                                           ("2020-01-02", "0.00000000000000000001"),
                                           ("2030-01-01", "0")]),
                    "finance_rate": "0.1", "reinvest_rate": reinvest,
                    "compounding": compounding}),
        );
        assert_eq!(out["value"]["fv_positive_flows"], "0");
        let s = step(&out, "Modified internal rate of return (dated flows)");
        let formula = s["formula"].as_str().unwrap();
        assert!(
            !formula.contains("(0 /") && !formula.contains("ln(0"),
            "{s:#}"
        );
        assert!(formula.contains("FV+"), "{s:#}");
        assert!(
            s["label"].as_str().unwrap().contains("the exact FV+"),
            "{compounding}: {s:#}"
        );
    }
}

// ---------------------------------------------------------------- review 1: netted signs

/// Review 1: under 30/360 the 30th and the 31st of January are one instant: −100 + 50 = −50,
/// then −10, so the flows lose their positive sign when netted. `tvm.xmirr` and `tvm.xirr` say
/// so, name the day count and the dates of the instant, and the fix names them.
#[test]
fn review1_the_netted_sign_error_names_the_day_count_and_the_dates() {
    let flows = dated(&[
        ("2020-01-30", "-100"),
        ("2020-01-31", "50"),
        ("2021-01-30", "-10"),
    ]);
    for (id, input) in [
        (
            "tvm.xmirr",
            json!({"cash_flows": flows, "finance_rate": "0.1", "reinvest_rate": "0.1",
                    "day_count": "thirty_360"}),
        ),
        (
            "tvm.xirr",
            json!({"cash_flows": flows, "day_count": "thirty_360"}),
        ),
    ] {
        let r = report(id, &input);
        let e = &r["errors"][0];
        assert_eq!(e["code"], "FM-E006", "{id}: {r:#}");
        assert_eq!(
            e["message"],
            "`cash_flows` needs at least one positive and one negative amount after the flows of \
             one instant under the day count are netted",
            "{id}"
        );
        let pointers: Vec<&str> = e["pointers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap())
            .collect();
        for p in ["/cash_flows/0/date", "/cash_flows/1/date", "/day_count"] {
            assert!(pointers.contains(&p), "{id}: {pointers:?}");
        }
        let fix = e["fix"].as_str().unwrap();
        for text in ["2020-01-30, 2020-01-31", "`/day_count`"] {
            assert!(fix.contains(text), "{id}: {fix}");
        }
    }
    assert!(method("tvm.xmirr")
        .unwrap()
        .description
        .contains("flows of one instant under the day count are netted first"));
}

// ---------------------------------------------------------------- second review and audit

/// Second review S1 (R47): only the instants whose flows have both signs are named. Under
/// 30/360, −100 on 2020-01-30 and +50 on 2020-01-31 are one instant whose flows have both
/// signs; −10 and −20 on 2021-01-30 are one instant of one sign, which the netting did not
/// make lose a sign: its dates are neither in `pointers` nor in the fix.
#[test]
fn review_s1_only_instants_of_both_signs_are_named() {
    let flows = dated(&[
        ("2020-01-30", "-100"),
        ("2020-01-31", "50"),
        ("2021-01-30", "-10"),
        ("2021-01-30", "-20"),
    ]);
    for (id, input) in [
        (
            "tvm.xmirr",
            json!({"cash_flows": flows, "finance_rate": "0.1", "reinvest_rate": "0.1",
                    "day_count": "thirty_360"}),
        ),
        (
            "tvm.xirr",
            json!({"cash_flows": flows, "day_count": "thirty_360"}),
        ),
    ] {
        let r = report(id, &input);
        let e = &r["errors"][0];
        assert_eq!(e["code"], "FM-E006", "{id}: {r:#}");
        let pointers: Vec<&str> = e["pointers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap())
            .collect();
        assert_eq!(
            pointers,
            ["/cash_flows/0/date", "/cash_flows/1/date", "/day_count"],
            "{id}"
        );
        let fix = e["fix"].as_str().unwrap();
        assert!(fix.contains("2020-01-30, 2020-01-31"), "{id}: {fix}");
        assert!(!fix.contains("2021-01-30"), "{id}: {fix}");
    }
}

/// Second audit A1 (R46): a rate step is recomputable from what it writes. The sums shown,
/// 857045129590706.5517492753115 and −0.0000000000000000000000679688 (six significant
/// digits), give (FV+ / −PV−)^(1/7) − 1 = 199570.79134475493871569282… (`decimal` at 60
/// digits), not the rate 199570.795809397423281938592 computed from the exact sums: the step
/// writes the symbols and says that it takes the exact sums.
#[test]
fn audit_a1_a_rate_step_never_writes_sums_that_do_not_give_its_rate() {
    let out = ok(
        "tvm.mirr",
        &json!({"finance_rate": "0.15", "reinvest_rate": "0.19949095526427592",
                "cash_flows": ["-0.0000000000000000000000679405", "8804.001243", "49000000",
                               "0.000000000000643179", "496606840000000",
                               "-0.0000000000000000000000000569", "0", "0"]}),
    );
    assert_eq!(out["value"]["mirr"], "199570.795809397423281938592");
    let s = step(&out, "Modified internal rate of return");
    assert_eq!(s["formula"], "(FV+ / −PV−)^(1/7) − 1", "{s:#}");
    assert!(
        s["label"]
            .as_str()
            .unwrap()
            .contains("computed from the exact FV+ and −PV−"),
        "{s:#}"
    );
}

/// Second audit A1 (R46): sums shown that give the rate within one unit of its last digit are
/// written with their numbers: −116 and 200 are exact, and (200 / 116)^(1/2) − 1 =
/// 0.31306432859722556649334672882… (`decimal` at 60 digits).
#[test]
fn audit_a1_exact_sums_are_written_with_their_numbers() {
    let out = ok(
        "tvm.mirr",
        &json!({"cash_flows": ["-100", "-20", "200"], "finance_rate": "0.25",
                "reinvest_rate": "0.1"}),
    );
    close(&out["value"]["mirr"], "0.3130643285972255664933467288", ULP);
    let s = step(&out, "Modified internal rate of return");
    assert_eq!(s["formula"], "(200 / 116)^(1/2) − 1");
    assert!(!s["label"].as_str().unwrap().contains("exact"), "{s:#}");
}

/// Second audit A2 (R49): `tvm.xirr` solves on the flows as given (SPEC-0015 R10). Under
/// Actual/Actual (ISDA), +7 × 10^28 and −7 × 10^28 on 2026-06-30 have present values beyond
/// the decimal range at the trial rates, so the solver cannot converge: `FM-E005` names the
/// first such flow and says that netting the flows of that instant lets the rate be computed.
/// Netted, the flows give 14.314174126752072893238970393520… (bisection in `decimal` at 60
/// digits on the exact year fractions 140/365 + 1 + 181/365 and 140/365 + 7 + 301/365).
#[test]
fn audit_a2_a_member_beyond_the_range_is_named_with_the_way_out() {
    let seven = "70000000000000000000000000000";
    let minus = format!("-{seven}");
    let given = dated(&[
        ("2021-08-14", "-66.9739"),
        ("2023-07-01", "11304"),
        ("2026-06-30", seven),
        ("2026-06-30", &minus),
        ("2029-10-29", "5067.17"),
    ]);
    let r = report(
        "tvm.xirr",
        &json!({"cash_flows": given, "day_count": "act_act_isda"}),
    );
    let e = &r["errors"][0];
    assert_eq!(e["code"], "FM-E005", "{r:#}");
    assert_eq!(e["pointer"], "/cash_flows/2/amount", "{r:#}");
    let message = e["message"].as_str().unwrap();
    assert!(
        message.contains("leaves the decimal range at the trial rates"),
        "{message}"
    );
    let fix = e["fix"].as_str().unwrap();
    assert!(fix.contains("2026-06-30") && fix.contains("net"), "{fix}");
    let netted = ok(
        "tvm.xirr",
        &json!({"cash_flows": dated(&[("2021-08-14", "-66.9739"), ("2023-07-01", "11304"),
                                      ("2029-10-29", "5067.17")]),
                "day_count": "act_act_isda"}),
    );
    close(
        &netted["value"]["xirr"],
        "14.31417412675207289323897039",
        "0.000000000000000001",
    );
}

// ---------------------------------------------------------------- mutants of the advisory run

/// Mutants of the advisory run of #557 (R47): a flow of zero is neither positive nor negative.
/// Under 30/360, +100 on 2020-01-30 and −50 on 2020-01-31 are one instant of both signs; +10 and
/// 0 on 2021-01-30 are one instant of one sign, which is not named.
#[test]
fn mutants_a_zero_flow_gives_an_instant_no_second_sign() {
    let r = report(
        "tvm.xirr",
        &json!({"cash_flows": dated(&[("2020-01-30", "100"), ("2020-01-31", "-50"),
                                      ("2021-01-30", "10"), ("2021-01-30", "0")]),
                "day_count": "thirty_360"}),
    );
    let e = &r["errors"][0];
    assert_eq!(e["code"], "FM-E006", "{r:#}");
    assert_eq!(
        e["pointers"],
        json!(["/cash_flows/0/date", "/cash_flows/1/date", "/day_count"])
    );
    assert!(!e["fix"].as_str().unwrap().contains("2021-01-30"), "{e:#}");
}

/// Mutants of the advisory run of #557 (R25): a cumulative value below the precision keeps the
/// sign of the exact value. −10^-28 + 10^-28 / 0.8 = +0.25 × 10^-28 exactly: shown 0, positive,
/// so the investment is recovered in period 1.
#[test]
fn mutants_a_positive_cumulative_value_below_the_precision_recovers() {
    let out = ok(
        "tvm.payback",
        &json!({"cash_flows": ["-0.0000000000000000000000000001",
                               "0.0000000000000000000000000001"],
                "rate": "-0.2", "interpolation": "whole_period"}),
    );
    let v = &out["value"];
    assert_eq!(v["cumulative_present_values"][1], "0");
    assert_eq!(v["discounted_recovered"], true, "{v:#}");
    assert_eq!(v["discounted_payback_period"], "1", "{v:#}");
}

/// Mutants of the advisory run of #557 (R46): sums shown that give a rate below the precision,
/// as the rate is, are written with their numbers. FV+ = 1 × (1 + 10^-28) and −PV− = 1, so
/// (1.0000000000000000000000000001 / 1)^(1/2) − 1 is about 5 × 10^-29, below the precision.
#[test]
fn mutants_a_rate_below_the_precision_writes_the_sums_that_give_it() {
    let out = ok(
        "tvm.mirr",
        &json!({"cash_flows": ["-1", "1", "0"], "finance_rate": "0.1",
                "reinvest_rate": "0.0000000000000000000000000001"}),
    );
    let s = step(&out, "Modified internal rate of return");
    assert_eq!(
        s["formula"],
        "(1.0000000000000000000000000001 / 1)^(1/2) − 1"
    );
}

/// Mutants of the advisory run of #557 (R43): a net beyond the decimal range (7 × 10^28 twice
/// is 1.4 × 10^29) names the day count when it is given, and only then.
#[test]
fn mutants_a_net_beyond_the_range_names_the_day_count_given() {
    let seven = "70000000000000000000000000000";
    let flows = dated(&[
        ("2020-01-01", "-5"),
        ("2021-01-01", seven),
        ("2021-01-01", seven),
    ]);
    let given = report(
        "tvm.xmirr",
        &json!({"cash_flows": flows, "finance_rate": "0.1", "reinvest_rate": "0.1",
                "day_count": "act_365_fixed"}),
    );
    let e = &given["errors"][0];
    assert_eq!(e["code"], "FM-E008", "{given:#}");
    assert_eq!(e["pointers"], json!(["/cash_flows", "/day_count"]), "{e:#}");
    let defaulted = report(
        "tvm.xmirr",
        &json!({"cash_flows": flows, "finance_rate": "0.1", "reinvest_rate": "0.1"}),
    );
    let e = &defaulted["errors"][0];
    assert_eq!(e["code"], "FM-E008", "{defaulted:#}");
    assert!(!e["pointers"].to_string().contains("/day_count"), "{e:#}");
}

/// Mutants of the advisory run of #557 (R27): an XMIRR beyond the range names the date of the
/// first and of the last instant at the index where each is given, here the third and the
/// second entry of `cash_flows`.
#[test]
fn mutants_a_rate_beyond_the_range_names_the_dates_where_given() {
    let r = report(
        "tvm.xmirr",
        &json!({"cash_flows": dated(&[("2024-01-02", "100000000000000000000"),
                                      ("2024-01-03", "5"), ("2024-01-01", "-1")]),
                "finance_rate": "0", "reinvest_rate": "0"}),
    );
    let e = &r["errors"][0];
    assert_eq!(e["code"], "FM-E008", "{r:#}");
    let pointers = e["pointers"].to_string();
    assert!(
        pointers.contains("/cash_flows/2/date") && pointers.contains("/cash_flows/1/date"),
        "{e:#}"
    );
    assert!(!pointers.contains("/cash_flows/0/date"), "{e:#}");
}
