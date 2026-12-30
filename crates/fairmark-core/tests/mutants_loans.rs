//! Mutants of `loans.rs` missed by the weekly mutation testing run of 2026-11-22 (run
//! 44972766259, shard 4; issue #368).

use std::str::FromStr;

use fairmark_core::run;
use rust_decimal::Decimal;
use serde_json::{json, Value};

/// The step of the explain whose label is `label`.
fn step<'a>(out: &'a Value, label: &str) -> &'a Value {
    out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["label"] == label)
        .unwrap_or_else(|| panic!("no step {label:?}"))
}

/// `number_of_instalments`: the final instalment is the amount owed on its payment date. 1 at
/// a periodic rate of 5 (500%) repaid by 5.999999999999999999985: n* is 1 + 7.0 × 10^-21, so
/// the search starts at 2 (an n* within 10^-20 of a whole number was taken as that number
/// before the maintainer decision of 2026-12-28, and the recurrence moved it from 1). b_1 = 6
/// exceeds the instalment, and b_2 = (6 − 5.999999999999999999985) × 6 = 9 × 10^-20 is the
/// final instalment (exact, by hand). The interval of the number of instalments, with e_A =
/// 10^-21, holds no whole number (n_lo = 2, n_hi = 1), so N = 2 (Python `fractions`,
/// `scripts/reference_loans.py`).
/// Since issue #561 the amounts owed are exact, and the case of 20,000 at 5% repaid by
/// 1000.0000235424873127452507414, where the rounded recurrence went up to 361, repays in 360
/// (Python `fractions`): the logarithms were right.
#[test]
fn the_recurrence_adds_the_instalment_the_logarithms_miss() {
    let input = json!({"principal": "1", "periodic_rate": "5", "timing": "ordinary",
                       "instalment": "5.999999999999999999985", "regime": "analytical"});
    let out = run("loans.number_of_instalments", &input.to_string()).unwrap();
    let v = &out["value"];
    let n_star = Decimal::from_str(v["exact_number_of_periods"].as_str().unwrap()).unwrap();
    assert!((n_star - Decimal::ONE).abs() <= Decimal::from_str("1e-20").unwrap());
    assert_eq!(v["number_of_instalments"], 2);
    assert_eq!(v["final_instalment"], "0.00000000000000000009");
    let formula = step(&out, "Final instalment (amount owed on its payment date)")["formula"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(formula.contains("for k = 2 to 2; final = b_2"), "{formula}");
    let confirmed = step(&out, "Number of instalments")["formula"]
        .as_str()
        .unwrap();
    assert!(
        confirmed.contains(
            "⌉ = 2, confirmed by the balance recurrence (first k whose amount owed does not \
             exceed 5.999999999999999999985); n_hi = 1 < n_lo = 2"
        ),
        "{confirmed}"
    );
    let input = json!({"principal": "20000", "periodic_rate": "0.05", "timing": "ordinary",
                       "instalment": "1000.0000235424873127452507414", "regime": "analytical"});
    let out = run("loans.number_of_instalments", &input.to_string()).unwrap();
    assert_eq!(out["value"]["number_of_instalments"], 360);
    assert_eq!(
        out["value"]["final_instalment"],
        "1000.0000235424873127106412629"
    );
}

/// `amortisation_schedule`: the last period of a loan with a balloon amount opens with the
/// closing balance of the period before it; a loan of one period opens with the principal.
#[test]
fn the_balloon_period_opens_with_the_previous_closing_balance() {
    for (n, formula) in [(3, "closing balance of period 2"), (1, "the principal")] {
        let input = json!({"principal": "1000", "periodic_rate": "0.01",
                           "number_of_instalments": n, "timing": "ordinary",
                           "amortisation_type": "french", "balloon_amount": "100", "regime": "analytical"});
        let out = run("loans.amortisation_schedule", &input.to_string()).unwrap();
        let label = format!("Period {n}: opening balance (balloon amount included)");
        assert_eq!(step(&out, &label)["formula"], formula, "{n}");
    }
}

// ---------------------------------------------------------------- mutation testing of #484

/// The convention of the one rounding (SPEC-0015 decision D12), as `explain.conventions`
/// shows it.
const ROUNDING: &str = "each result is computed exactly and rounded once to a decimal (at most \
                        28 decimal places, 96-bit mantissa), a tie to the even last digit";

/// The convention of the series (SPEC-0015 decision D13), as `explain.conventions` shows it.
const SERIES: &str = "logarithms, exponentials and fractional powers are computed at 256 bits \
                      with 60 terms (logarithm) and 50 terms (exponential), and are within one \
                      unit of the last digit";

fn conventions(out: &Value) -> Vec<String> {
    serde_json::from_value(out["explain"]["conventions"].clone()).unwrap()
}

/// Constitution II, SPEC-0015 decisions D12 and D13: `loans.number_of_instalments` with a
/// rate per period (no conversion) reports the series when the rate is not zero (the two
/// logarithms) and not when it is (the limit form P / A). Since the fourth round of pull
/// request #570 it divides no principal by 1 + i, so the one rounding of the building blocks
/// is not reported on its own: the closed formulas have their convention.
#[test]
fn d12_number_of_instalments_names_the_building_blocks_it_used() {
    for (rate, timing, rounding, series) in [
        ("0.01", "ordinary", false, true),
        ("0.01", "due", false, true),
        ("0", "ordinary", false, false),
    ] {
        let input = json!({"principal": "10000", "periodic_rate": rate, "timing": timing,
                           "instalment": "500", "regime": "analytical"});
        let out = run("loans.number_of_instalments", &input.to_string()).unwrap();
        let used = conventions(&out);
        assert_eq!(
            used.iter().any(|c| c == ROUNDING),
            rounding,
            "{input}: {used:#?}"
        );
        assert_eq!(
            used.iter().any(|c| c == SERIES),
            series,
            "{input}: {used:#?}"
        );
    }
}

/// SPEC-0009, relabelled by `tvm::level_factor_steps`: the annuity factor of level payments
/// is written without `(1 + 0)`, `[1 − (1 + i)^−n] / i`, and `× (1 + i)` when the
/// instalments are due.
#[test]
fn the_level_annuity_factor_steps_carry_the_level_labels_and_formulas() {
    for (timing, label, formula) in [
        (
            "ordinary",
            "Annuity factor (level payments)",
            "[1 − (1 + 0.01)^−12] / 0.01",
        ),
        (
            "due",
            "Annuity due factor (level payments)",
            "[1 − (1 + 0.01)^−12] / 0.01 × (1 + 0.01)",
        ),
    ] {
        let input = json!({"principal": "10000", "periodic_rate": "0.01", "timing": timing,
                           "number_of_instalments": 12, "regime": "analytical"});
        let out = run("loans.instalment", &input.to_string()).unwrap();
        assert_eq!(step(&out, label)["formula"], formula, "{timing}");
    }
}

/// SPEC-0015 decision D27: an amortisation schedule beyond the decimal range names the
/// rounding first only when the same schedule without rounding fits. A principal of 7 × 10^28
/// at 50% a period overflows with and without rounding, so the principal comes first.
#[test]
fn d27_an_overflow_that_rounding_does_not_cause_names_the_principal_first() {
    let input = json!({"principal": "70000000000000000000000000000", "periodic_rate": "0.5",
                       "number_of_instalments": 12, "timing": "ordinary",
                       "amortisation_type": "french",
                       "rounding": {"decimal_places": 2, "mode": "half_up", "applies_to": "constant_amount"}, "regime": "contractual"});
    let e = run("loans.amortisation_schedule", &input.to_string()).unwrap_err();
    assert_eq!(e.code(), "FM-E008");
    let report = serde_json::to_value(e.to_report()).unwrap();
    assert_eq!(report["pointer"], "/principal", "{report}");
}

/// AGENTS.md and constitution II, SPEC-0015 decision D12: every convention that changes a
/// number is reported. At a rate other than zero `loans.instalment` and a `french`
/// `loans.amortisation_schedule` compute the level annuity factor exactly and round it once,
/// so the one rounding is reported in form (b) too, where no conversion of the rate reports
/// it, for both timings, and once in form (a). At a rate of zero (the limit form) and for a
/// `fixed_amortisation_schedule`, which uses no annuity factor, it is not.
#[test]
fn d12_the_level_annuity_factor_reports_the_one_rounding() {
    let count = |out: &Value| conventions(out).iter().filter(|c| *c == ROUNDING).count();
    for (input, expected) in [
        (
            json!({"principal": "10000", "periodic_rate": "0.01", "timing": "ordinary",
                   "number_of_instalments": 12, "regime": "analytical"}),
            1,
        ),
        (
            json!({"principal": "10000", "periodic_rate": "0.01", "timing": "due",
                   "number_of_instalments": 12, "balloon_amount": "1000", "regime": "analytical"}),
            1,
        ),
        (
            json!({"principal": "10000", "rate": "0.12", "compounding": "monthly",
                   "payment_frequency": "monthly", "timing": "ordinary",
                   "number_of_instalments": 12, "regime": "analytical"}),
            1,
        ),
        (
            json!({"principal": "10000", "periodic_rate": "0", "timing": "ordinary",
                   "number_of_instalments": 12, "regime": "analytical"}),
            0,
        ),
    ] {
        let out = run("loans.instalment", &input.to_string()).unwrap();
        assert_eq!(count(&out), expected, "{input}: {:#?}", conventions(&out));
    }
    for (kind, expected) in [("french", 1), ("fixed_amortisation_schedule", 0)] {
        let input = json!({"principal": "10000", "periodic_rate": "0.01", "timing": "ordinary",
                           "number_of_instalments": 12, "amortisation_type": kind, "regime": "analytical"});
        let out = run("loans.amortisation_schedule", &input.to_string()).unwrap();
        assert_eq!(count(&out), expected, "{input}: {:#?}", conventions(&out));
    }
}

/// SPEC-0015 decision D27: an amortisation schedule beyond the decimal range names the
/// balloon amount among the fields to change when a `french` schedule has one.
#[test]
fn d27_an_overflow_with_a_balloon_names_the_balloon_amount() {
    let input = json!({"principal": "70000000000000000000000000000", "periodic_rate": "0.5",
                       "number_of_instalments": 12, "timing": "ordinary",
                       "amortisation_type": "french", "balloon_amount": "1000", "regime": "analytical"});
    let e = run("loans.amortisation_schedule", &input.to_string()).unwrap_err();
    assert_eq!(e.code(), "FM-E008");
    let report = serde_json::to_value(e.to_report()).unwrap();
    assert_eq!(
        report["pointers"],
        json!([
            "/principal",
            "/periodic_rate",
            "/number_of_instalments",
            "/balloon_amount"
        ]),
        "{report}"
    );
}

/// SPEC-0009 R36, AC31 (numerical audit of pull request #570): `FM-E021` is the condition of the
/// balance recurrence itself, on exact values. A loan of 10^27 with payments in advance at a
/// periodic rate of 0.02563, repaid by 24989518637325351247525910.904: i × P / (1 + i) is
/// 24989518637325351247525910.9036… exactly, below the instalment, so the amounts owed fall
/// and the loan is repaid; the interest on P / (1 + i) rounded first equalled the instalment
/// and gave `FM-E021`. n* is −ln((A × (1 + i) − i × P) / (A × (1 + i))) / ln(1 + i) =
/// 2614.6700112713238806960143486 (Python `decimal` at 90 digits on the exact share, taken with
/// `fractions`), and with b_1 = P and b_k = (b_(k−1) − A) × 1.02563 the first k whose amount
/// owed exceeds A by at most 10^-20 × P is 2615, with b_2615 rounded once
/// 16813069909771889857472349.31 (Python `fractions`, the recurrence iterated exactly).
#[test]
fn fm_e021_is_the_exact_condition_of_the_recurrence() {
    let run_loan = |principal: &str, rate: &str, instalment: &str| {
        let input = json!({"principal": principal, "periodic_rate": rate, "timing": "due",
                           "instalment": instalment, "regime": "analytical"});
        run("loans.number_of_instalments", &input.to_string())
    };
    let out = run_loan(
        "1000000000000000000000000000",
        "0.02563",
        "24989518637325351247525910.904",
    )
    .unwrap_or_else(|e| panic!("{} {e}", e.code()));
    let v = &out["value"];
    let n_star = Decimal::from_str(v["exact_number_of_periods"].as_str().unwrap()).unwrap();
    let expected = Decimal::from_str("2614.6700112713238806960143486").unwrap();
    let unit = Decimal::from_str("0.0000000000000000000000001").unwrap();
    assert!((n_star - expected).abs() <= unit, "{n_star}");
    assert_eq!(
        step(&out, "Exact number of periods")["formula"],
        "−ln((24989518637325351247525910.904 × (1 + 0.02563) − 0.02563 × \
         1000000000000000000000000000) / (24989518637325351247525910.904 × (1 + 0.02563))) / \
         ln(1 + 0.02563)"
    );
    assert_eq!(v["number_of_instalments"], 2615);
    assert_eq!(v["final_instalment"], "16813069909771889857472349.31");
    // One unit of the last digit lower, the instalment is below i × P / (1 + i): never repaid.
    let refused = run_loan(
        "1000000000000000000000000000",
        "0.02563",
        "24989518637325351247525910.903",
    )
    .unwrap_err();
    assert_eq!(refused.code(), "FM-E021");
    // 1000 at 0.05 in advance: i × P / (1 + i) = 50 / 1.05 = 47.619047619047619047619047619…,
    // and the instalment 47.61904761904761904761904762 is above it by 9.5 × 10^-28. P / 1.05
    // rounded to 28 digits made the interest equal to the instalment (`FM-E021`); the loan is
    // repaid in 1355 instalments, the last of 19.740778790706331283379794989 (Python
    // `fractions`).
    let out = run_loan("1000", "0.05", "47.61904761904761904761904762")
        .unwrap_or_else(|e| panic!("{} {e}", e.code()));
    assert_eq!(out["value"]["number_of_instalments"], 1355);
    assert_eq!(
        out["value"]["final_instalment"],
        "19.740778790706331283379794989"
    );
    // 150 at 0.02563 in advance: i × P / (1 + i) = 3.84450 / 1.02563. The instalment
    // 3.7484277955988026871288866355 is below it (A × (1 + i) − i × P = −3.2 × 10^-29), so the
    // amounts owed never fall: `FM-E021`, at once, where the product with P / (1 + i) rounded
    // let it pass and the search never ended. One unit of the last digit higher it is above
    // (by 7.0 × 10^-29) and the loan is repaid in 2615 instalments, the last of
    // 2.5219604864657834786208523965 (Python `fractions`, the recurrence on exact integers).
    // The third loan is refused the same way (A × (1 + i) − i × P = −6.5 × 10^-7), where the
    // logarithms gave n* = 2603 and the search ended at the limit with `FM-E001`.
    let never = run_loan("150", "0.02563", "3.7484277955988026871288866355").unwrap_err();
    assert_eq!(never.code(), "FM-E021");
    // The refusal names the amount the instalment must exceed, i × b_1 / (1 + i) rounded
    // towards zero: 3.84450 / 1.02563 = 3.74842779559880268712888663553…, so
    // 3.7484277955988026871288866355 (Python `fractions`), the instalment itself here; one
    // unit of its last digit more is the loan accepted below.
    assert!(
        never
            .to_string()
            .contains("must exceed 3.7484277955988026871288866355"),
        "{never}"
    );
    let out = run_loan("150", "0.02563", "3.7484277955988026871288866356")
        .unwrap_or_else(|e| panic!("{} {e}", e.code()));
    assert_eq!(out["value"]["number_of_instalments"], 2615);
    assert_eq!(
        out["value"]["final_instalment"],
        "2.5219604864657834786208523965"
    );
    let never = run_loan(
        "819945763876112785388094.1",
        "0.02563",
        "20490049947978092186750.438055",
    )
    .unwrap_err();
    assert_eq!(never.code(), "FM-E021");
    // Its amount to exceed is 20490049947978092186750.438055 too (Python `fractions`, rounded
    // towards zero), and one unit of its last digit more is repaid in 2616 instalments (the
    // closed form of the recurrence, bisected exactly).
    assert!(
        never
            .to_string()
            .contains("must exceed 20490049947978092186750.438055"),
        "{never}"
    );
    let out = run_loan(
        "819945763876112785388094.1",
        "0.02563",
        "20490049947978092186750.438056",
    )
    .unwrap_or_else(|e| panic!("{} {e}", e.code()));
    assert_eq!(out["value"]["number_of_instalments"], 2616);
}

/// Fourth round of pull request #570, audit item 1, in arrears: the amount the instalment must
/// exceed is i × b_1 / (1 + i) with b_1 = P × (1 + i) held exactly (maintainer decision of
/// 2026-12-28), that is i × P. For 819945763876112785388094.1 at 0.02563 it is
/// 21015209928144770689496.851783 exactly; its step shows b_1 = P × 1.02563 =
/// 840960973804257556077590.951783 rounded once, 840960973804257556077590.9518. That
/// instalment is refused (A × (1 + i) ≤ i × b_1) and one unit of its last digit more is repaid
/// in 2577 instalments, the last of 19994309893071607244510.75242; next to the boundary the
/// slow corner, one unit of the last nonzero decimal place lower, does not repay the loan, so
/// FM-W022 is raised (Python `fractions`, the
/// recurrence in closed form on exact rationals, bisected, `number_of_instalments` of
/// `scripts/reference_loans.py`).
#[test]
fn fm_e021_names_the_amount_to_exceed_in_arrears() {
    let run_loan = |instalment: &str| {
        let input = json!({"principal": "819945763876112785388094.1", "periodic_rate": "0.02563",
                           "timing": "ordinary", "instalment": instalment, "regime": "analytical"});
        run("loans.number_of_instalments", &input.to_string())
    };
    let never = run_loan("21015209928144770689496.851783").unwrap_err();
    assert_eq!(never.code(), "FM-E021");
    assert!(
        never
            .to_string()
            .contains("must exceed 21015209928144770689496.851783"),
        "{never}"
    );
    let out =
        run_loan("21015209928144770689496.851784").unwrap_or_else(|e| panic!("{} {e}", e.code()));
    assert_eq!(
        step(&out, "First amount owed, b_1")["value"],
        "840960973804257556077590.9518"
    );
    assert_eq!(
        step(&out, "Amount the instalment must exceed")["value"],
        "21015209928144770689496.851783"
    );
    assert_eq!(out["value"]["number_of_instalments"], 2577);
    assert_eq!(
        out["value"]["final_instalment"],
        "19994309893071607244510.75242"
    );
    assert_eq!(warning_codes(&out), ["FM-W022"]);
}

/// Fourth round of pull request #570, review blocking 2: n* is taken from the exact share of
/// the instalment left after the interest in every case, so it is right next to the boundary
/// too. 150 at 0.02563 in advance repaid by 3.748427795598802687128886636: the exact n* is
/// 2538.7777103070489265102833354 (Python `decimal` at 90 digits on the share taken with
/// `fractions`) and N is 2539; the form with the quotient P' / A rounded first showed
/// 2547.6048.
#[test]
fn n_star_is_exact_next_to_the_boundary() {
    let input = json!({"principal": "150", "periodic_rate": "0.02563", "timing": "due",
                       "instalment": "3.748427795598802687128886636", "regime": "analytical"});
    let out = run("loans.number_of_instalments", &input.to_string()).unwrap();
    let v = &out["value"];
    let n_star = Decimal::from_str(v["exact_number_of_periods"].as_str().unwrap()).unwrap();
    let expected = Decimal::from_str("2538.7777103070489265102833354").unwrap();
    let unit = Decimal::from_str("0.0000000000000000000000001").unwrap();
    assert!((n_star - expected).abs() <= unit, "{n_star}");
    assert_eq!(v["number_of_instalments"], 2539);
    let formula = step(&out, "Number of instalments")["formula"]
        .as_str()
        .unwrap();
    assert!(formula.starts_with("⌈2538.777710307"), "{formula}");
    assert!(
        formula.contains("confirmed by the balance recurrence"),
        "{formula}"
    );
}

/// Numerical audit S1 of the fourth round: a loan of 9991 instalments next to the boundary.
/// 150,000 in arrears at 0.0034469485218691528261124614 repaid by
/// 517.04227828037353247786336849 took 67 seconds in a debug build: every probe of the search
/// fell back to the exact powers, because A (1 + i) − i b_1 cancelled at the fixed width. The
/// closed form takes that difference exactly, and the answer comes at once. Version 5
/// (SPEC-0009 R45): the count is the first k whose amount owed does not exceed the instalment,
/// 9991, with the exact residual 0.0000000000769413802052508011; the interval of the analytical
/// declaration (e_A = 5 × 10^-27, scale 26) holds only 9990, so the notice FM-W025 gives the
/// contractual reading, 9990 instalments, the last of 517.04227828045020955612703709 (Python
/// `fractions`, `number_of_instalments_v5` of `scripts/reference_loans.py`).
#[test]
fn a_long_loan_next_to_the_boundary_is_answered_at_once() {
    let input = json!({"principal": "150000", "timing": "ordinary",
                       "periodic_rate": "0.0034469485218691528261124614",
                       "instalment": "517.04227828037353247786336849", "regime": "analytical"});
    let started = std::time::Instant::now();
    let out = run("loans.number_of_instalments", &input.to_string()).unwrap();
    assert_eq!(out["value"]["number_of_instalments"], 9991);
    assert_eq!(
        out["value"]["final_instalment"],
        "0.0000000000769413802052508011"
    );
    assert_eq!(warning_codes(&out), ["FM-W025"]);
    let message = out["diagnostics"]["warnings"][0]["message"]
        .as_str()
        .unwrap();
    assert!(
        message.contains("the last of 517.04227828045020955612703709"),
        "{message}"
    );
    // Generous for a debug build on a loaded machine; the call took 67 s before.
    assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
}

/// Review of pull request #570 (missed mutants of `Amounts::closing` under `every_amount`): a
/// balance of exactly zero before the last period is not below zero. 0.02 over 3 periods at a
/// rate of zero, every amount rounded to the cent: the instalment is 0.02 / 3 rounded, 0.01,
/// so the balances are 0.01, 0 and 0 and the last instalment is 0 (by hand). Version 6
/// (SPEC-0009 Amendment B R54) refuses a last instalment that rounds to 0 with `FM-E023`; the
/// refusal is that of the last row, not that of a balance below zero in period 2, which a
/// mutant taking 0 for a balance below zero would give.
#[test]
fn a_balance_of_zero_before_the_last_period_is_not_refused() {
    let input = json!({"principal": "0.02", "periodic_rate": "0", "number_of_instalments": 3,
                       "timing": "ordinary", "amortisation_type": "french",
                       "rounding": {"decimal_places": 2, "mode": "half_up",
                                    "applies_to": "every_amount"}, "regime": "contractual"});
    let e = run("loans.amortisation_schedule", &input.to_string()).unwrap_err();
    assert_eq!(e.code(), "FM-E023");
    let message = e.to_string();
    assert!(
        message.contains("the last principal portion (0) or instalment (0)"),
        "{message}"
    );
    assert!(!message.contains("would become negative"), "{message}");
}

/// The codes of the warnings of a result.
fn warning_codes(out: &Value) -> Vec<String> {
    out["diagnostics"]["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["code"].as_str().unwrap().to_owned())
        .collect()
}

/// Maintainer decisions of 2026-12-28, restated for version 5 (SPEC-0009 R45, R54): the number
/// of instalments is decided on exact values, with no tolerance. 1000 at −5% in arrears repaid
/// by 10^-28: b_1 = 950 and b_k = (b_(k−1) − 10^-28) × 0.95; the first k with b_k ≤ 10^-28 is
/// 1334, with b_1334 = 1.9948 × 10^-29, shown 0 with its step (R54). The analytical scale is 28
/// (the places of the instalment), so e_A = 5 × 10^-29: the fast corner gives n_lo = 1326 and
/// the slow corner n_hi = 1346, an interval of more than one whole number, hence FM-W022
/// beside FM-W024 (Python `fractions`, `scripts/reference_loans.py`). With the tolerance of
/// 10^-20 × principal of the first text the recurrence stopped at 898, with a final
/// instalment of 9.9 × 10^-18.
#[test]
fn the_number_of_instalments_is_decided_with_no_tolerance() {
    let input = json!({"principal": "1000", "periodic_rate": "-0.05", "timing": "ordinary",
                       "instalment": "0.0000000000000000000000000001", "regime": "analytical"});
    let out = run("loans.number_of_instalments", &input.to_string())
        .unwrap_or_else(|e| panic!("{} {e}", e.code()));
    let v = &out["value"];
    assert_eq!(v["number_of_instalments"], 1334);
    assert_eq!(v["final_instalment"], "0");
    assert_eq!(step(&out, "Fast corner, n_lo")["value"], "1326");
    assert_eq!(warning_codes(&out), ["FM-W024", "FM-W022"]);
    assert!(
        step(&out, "Final instalment below the precision of a decimal")["formula"]
            .as_str()
            .unwrap()
            .contains("is above zero"),
        "the step of R54"
    );
}

/// The counterexamples of the review of c7a10ca, restated for version 5 (SPEC-0009 R45, AC56),
/// expected values from `scripts/reference_loans.py` (`number_of_instalments_v5`, Python
/// `fractions`): the count is the first k whose exact amount owed does not exceed the
/// instalment. 1016 at 5% in arrears repaid by 131.57 leaves 0.08361990372115234375 after 10
/// instalments, so 11, the last of 0.0878008989072099609375 (version 4: 10 with the final
/// adjustment); by 131.58, 10, the last of 131.5378409783656640625; by 131.5766481649, 11, the
/// last of 0.0000000000528618534919042969. Under the analytical declaration e_A is about
/// 10^-20, so the interval of each holds no whole number (n_lo = 11, n_hi = 10 for 131.57) and
/// no loan carries a diagnostic; the loans written to their units or tenths, which carried
/// FM-W022 under the digit rule of version 4, keep their count and carry none.
#[test]
fn the_final_adjustment_and_the_counterexamples_of_the_review() {
    let cases = [
        (
            "1016",
            "0.05",
            "ordinary",
            "131.57",
            11,
            "0.0878008989072099609375",
        ),
        (
            "1016",
            "0.05",
            "ordinary",
            "131.58",
            10,
            "131.5378409783656640625",
        ),
        (
            "1016",
            "0.05",
            "ordinary",
            "131.5766481649",
            11,
            "0.0000000000528618534919042969",
        ),
        ("2.21", "1", "ordinary", "3", 2, "2.84"),
        ("481.87", "1.5", "due", "289.2", 9, "283.6357421875"),
        ("313.24", "1.1", "due", "165", 7, "164.05162704"),
        ("0.9", "5", "due", "1", 1, "0.9"),
    ];
    for (principal, rate, timing, instalment, count, last) in cases {
        let input = json!({"principal": principal, "periodic_rate": rate, "timing": timing,
                           "instalment": instalment, "regime": "analytical"});
        let out = run("loans.number_of_instalments", &input.to_string())
            .unwrap_or_else(|e| panic!("{instalment}: {} {e}", e.code()));
        assert_eq!(out["value"]["number_of_instalments"], count, "{instalment}");
        assert_eq!(out["value"]["final_instalment"], last, "{instalment}");
        assert!(
            warning_codes(&out).is_empty(),
            "{instalment}: {:?}",
            warning_codes(&out)
        );
    }
    let input = json!({"principal": "1016", "periodic_rate": "0.05", "timing": "ordinary",
                       "instalment": "131.57", "regime": "analytical"});
    let out = run("loans.number_of_instalments", &input.to_string()).unwrap();
    assert_eq!(step(&out, "Fast corner, n_lo")["value"], "11");
    assert_eq!(step(&out, "Slow corner, n_hi")["value"], "10");
    assert!(out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .all(|s| !s["label"].as_str().unwrap().starts_with("Final adjustment")));
}

/// Auditor finding D1 of the review of c7a10ca: a periodic rate from a fractional power of a
/// small growth over one year (a large negative rate) can be far more than half a unit of its
/// last place from the exact rate, since the growth is rounded first. The interval of the rate
/// bounds each rounding in its direction (SPEC-0009 R36 item 7), so the instalment of n periods
/// at the exact rate, (1 + r / m)^(m / m') − 1 or e^(r / m') − 1 at 120 digits, gives back n:
/// i P / (1 − (1 + i)^-n), divided by 1 + i in advance, rounded half to even to the digits a
/// decimal holds (Python `decimal` and `fractions`). At c7a10ca each of these gave n + 1 with no
/// warning (run of 2026-12-28 on a build of that commit). Version 5 (SPEC-0009 R45): each gives
/// back n with only FM-W024, except the instalment at −329.226% compounded continuously, which
/// rounded down: 2 instalments, the last 1.16 × 10^-26, with FM-W025 naming the contract of 1
/// (`number_of_instalments_v5` of `scripts/reference_loans.py`).
#[test]
fn a_rate_from_a_small_growth_gives_back_its_number_of_instalments() {
    for (rate, compounding, frequency, timing, instalment, n) in [
        (
            "-2.84507",
            "four_monthly",
            "quarterly",
            "ordinary",
            "108.33298245187381185820777712",
            1,
        ),
        (
            "-2.84507",
            "four_monthly",
            "quarterly",
            "ordinary",
            "10.588907190107556865429883474",
            2,
        ),
        (
            "-2.84507",
            "four_monthly",
            "quarterly",
            "due",
            "97.74407526176625499277789365",
            2,
        ),
        (
            "-4.44778",
            "bimonthly",
            "quarterly",
            "ordinary",
            "1.9830219066375643870362027068",
            3,
        ),
        (
            "-4.44778",
            "bimonthly",
            "quarterly",
            "due",
            "15.070389435862181044171190014",
            3,
        ),
        (
            "-3.29226",
            "continuous",
            "bimonthly",
            "ordinary",
            "577.69455589345580708683407118",
            2,
        ),
    ] {
        let input = json!({"principal": "1000", "rate": rate, "compounding": compounding,
                           "payment_frequency": frequency, "timing": timing,
                           "instalment": instalment, "regime": "analytical"});
        let out = run("loans.number_of_instalments", &input.to_string())
            .unwrap_or_else(|e| panic!("{rate}: {} {e}", e.code()));
        assert_eq!(out["value"]["number_of_instalments"], n, "{input}");
        let expected = if n == 2 && rate == "-3.29226" {
            vec!["FM-W024", "FM-W025"]
        } else {
            vec!["FM-W024"]
        };
        assert_eq!(warning_codes(&out), expected, "{input}");
    }
}

/// Auditor finding D3 of the review of c7a10ca: the `final_adjustment` of a fixed principal
/// schedule is what its definition says, the last instalment less the balloon amount less the
/// regular instalment of the period (its interest plus the constant principal portion), one
/// exact sum rounded once. 999999999999999999999999999.7 at 0.0123456789 over 2 periods: the
/// last instalment 506172839449999999999999999.85 is the sum of the interest
/// 6172839449999999999999999.9981 and the principal 499999999999999999999999999.85 rounded to
/// 28 significant digits, so the adjustment is 506172839449999999999999999.85 −
/// 506172839449999999999999999.8481 = 0.0019 (by hand); it was 0, from the principal portion.
/// Version 6: the same numbers under `contractual` with `constant_amount` to 2 places (the
/// principal portion is exact to the cent; under `analytical` the scale of this principal is 1).
#[test]
fn the_final_adjustment_of_a_fixed_schedule_follows_its_definition() {
    let input = json!({"principal": "999999999999999999999999999.7",
                       "periodic_rate": "0.0123456789", "number_of_instalments": 2,
                       "timing": "ordinary", "amortisation_type": "fixed_amortisation_schedule",
                       "regime": "contractual",
                       "rounding": {"decimal_places": 2, "mode": "half_up",
                                    "applies_to": "constant_amount"}});
    let out = run("loans.amortisation_schedule", &input.to_string()).unwrap();
    assert_eq!(out["value"]["final_adjustment"], "0.0019");
    assert_eq!(
        step(&out, "Final adjustment")["formula"],
        "506172839449999999999999999.85 − 0 − (6172839449999999999999999.9981 + \
         499999999999999999999999999.85), the last instalment less the balloon amount less the \
         regular instalment of the period"
    );
}

/// AC53 (SPEC-0009 R45): trailing zeros of the instalment change nothing, since e_A comes from
/// the declaration. 1016 at 5% repaid by "131.5700000000" is the loan repaid by "131.57": 11
/// instalments, the last of 0.0878008989072099609375; the ECMA-376 instalment with one zero
/// more, "1037.0320893591521756520948290", is the instalment 1037.032089359152175652094829: 11
/// instalments, the last of 0.0000000000000000000000053039, with the notice FM-W025 of the
/// contract of 10 (`scripts/reference_loans.py`).
#[test]
fn trailing_zeros_of_the_instalment_change_nothing() {
    for (input, count, last, codes) in [
        (
            json!({"principal": "1016", "periodic_rate": "0.05", "timing": "ordinary",
                   "instalment": "131.5700000000", "regime": "analytical"}),
            11,
            "0.0878008989072099609375",
            vec![],
        ),
        (
            json!({"principal": "10000", "rate": "0.08", "compounding": "monthly",
                   "payment_frequency": "monthly", "timing": "ordinary",
                   "instalment": "1037.0320893591521756520948290", "regime": "analytical"}),
            11,
            "0.0000000000000000000000053039",
            vec!["FM-W025"],
        ),
    ] {
        let out = run("loans.number_of_instalments", &input.to_string())
            .unwrap_or_else(|e| panic!("{} {e}", e.code()));
        assert_eq!(out["value"]["number_of_instalments"], count, "{input}");
        assert_eq!(out["value"]["final_instalment"], last, "{input}");
        assert_eq!(warning_codes(&out), codes, "{input}");
    }
}

/// Second review of d17f72f, finding 1: a rate whose growth over one year rounds to the
/// smallest decimal still has an interval. 1000 at −6447% compounded continuously with monthly
/// payments, repaid by 1000: the periodic rate is e^(−64.47 / 12) − 1 =
/// −0.9953574894859446532259289815, from the rate given (Python `decimal` at 90 digits), and
/// its interval is that rate within one unit of its last place, above zero: n_lo = 1,
/// n_hi = 0, one instalment of 4.6425105140553467740710185 = 1000 × (1 + i), and only the
/// warning of a negative rate, FM-W024 (`scripts/reference_loans.py` agrees). Declared to the
/// units under `contractual`, e_A = 0.5, and the steps show the instalment of each corner as a
/// number.
#[test]
fn a_rate_from_a_growth_at_the_precision_has_an_interval() {
    let input = json!({"principal": "1000", "instalment": "1000", "timing": "ordinary",
                       "rate": "-64.47", "compounding": "continuous",
                       "payment_frequency": "monthly", "regime": "contractual",
                       "rounding": {"decimal_places": 0, "mode": "half_up"}});
    let out = run("loans.number_of_instalments", &input.to_string())
        .unwrap_or_else(|e| panic!("{} {e}", e.code()));
    assert_eq!(out["value"]["number_of_instalments"], 1);
    assert_eq!(
        out["value"]["final_instalment"],
        "4.6425105140553467740710185"
    );
    assert_eq!(warning_codes(&out), ["FM-W024"]);
    assert_eq!(
        step(&out, "Uncertainty of the instalment, e_A")["value"],
        "0.5"
    );
    let fast = step(&out, "Fast corner, n_lo")["formula"].as_str().unwrap();
    assert!(fast.contains("at A + e_A = 1000.5 and u_lo = "), "{fast}");
    let slow = step(&out, "Slow corner, n_hi")["formula"].as_str().unwrap();
    assert!(slow.contains("at A − e_A = 999.5 and u_hi = "), "{slow}");
    assert_eq!(step(&out, "Slow corner, n_hi")["value"], "0");
}

/// AC53 (SPEC-0009 R45): e_A is half a unit of the declared places. Analytical:
/// 517.04227828037353247786336849 on 150000 has the scale 26 (q = 10, s0 = 18, raised by its
/// 26 places), e_A = 5 × 10^-27; 1010 on 10000 at 5% has the scale 19 (X = 10000 × 10000 ×
/// 1.05 = 1.05 × 10^8, q = 9), e_A = 5 × 10^-20. Contractual with 0 places: 0.5 (by hand).
#[test]
fn the_uncertainty_of_the_instalment_is_shown() {
    for (instalment, rate, principal, contract, e_a) in [
        (
            "517.04227828037353247786336849",
            "0.0034469485218691528261124614",
            "150000",
            None,
            "0.000000000000000000000000005",
        ),
        ("1010", "0.05", "10000", None, "0.00000000000000000005"),
        ("1010", "0.05", "10000", Some(0), "0.5"),
    ] {
        let mut input = json!({"principal": principal, "periodic_rate": rate,
                               "timing": "ordinary", "instalment": instalment,
                               "regime": "analytical"});
        if let Some(places) = contract {
            input["regime"] = json!("contractual");
            input["rounding"] = json!({"decimal_places": places, "mode": "half_even"});
        }
        let out = run("loans.number_of_instalments", &input.to_string()).unwrap();
        assert_eq!(
            step(&out, "Uncertainty of the instalment, e_A")["value"],
            e_a,
            "{instalment}"
        );
    }
}

/// Maintainer decision of 2026-12-29, restated for version 5 (SPEC-0009 R45): an instalment is
/// the amount it states. 424002 at 0.717% in arrears repaid by 20900: 23 instalments, the last
/// of 40.147121276861403264287323931, no diagnostic, in both regimes; e_A is 0.5 under
/// `contractual` with 0 places, never 1 from the digits of 20900 (`scripts/reference_loans.py`).
#[test]
fn an_instalment_rounded_to_hundreds_is_the_amount_it_states() {
    for (contract, e_a) in [(None, "0.0000000000000000005"), (Some(0), "0.5")] {
        let mut input = json!({"principal": "424002", "periodic_rate": "0.00717",
                               "timing": "ordinary", "instalment": "20900",
                               "regime": "analytical"});
        if let Some(places) = contract {
            input["regime"] = json!("contractual");
            input["rounding"] = json!({"decimal_places": places, "mode": "half_up"});
        }
        let out = run("loans.number_of_instalments", &input.to_string()).unwrap();
        assert_eq!(out["value"]["number_of_instalments"], 23);
        assert_eq!(
            out["value"]["final_instalment"],
            "40.147121276861403264287323931"
        );
        assert!(warning_codes(&out).is_empty());
        assert_eq!(
            step(&out, "Uncertainty of the instalment, e_A")["value"],
            e_a
        );
    }
}

/// SPEC-0009 R45 (Migration impact): the limit of 10000 instalments applies to N0. 150000 at
/// 0.01% in arrears repaid by 23.730341: the first k whose amount owed does not exceed the
/// instalment is 10001, so FM-E001; under `contractual` with 6 places (e_A = 5 × 10^-7) the
/// interval holds only 10000, and the message names the contractual reading, 10000 instalments,
/// the last of 23.732051547395352725505443541 (version 4 returned that reading as the count).
/// Under `analytical` the interval decides nothing and the message names no reading; repaid by
/// 23.73, FM-E001 as before (`scripts/reference_loans.py`).
#[test]
fn the_interval_decides_before_the_limit_of_instalments() {
    let loan = |instalment: &str, contract: bool| {
        let mut input = json!({"principal": "150000", "periodic_rate": "0.0001",
                               "timing": "ordinary", "instalment": instalment,
                               "regime": "analytical"});
        if contract {
            input["regime"] = json!("contractual");
            input["rounding"] = json!({"decimal_places": 6, "mode": "half_up"});
        }
        run("loans.number_of_instalments", &input.to_string())
    };
    let e = loan("23.730341", true).unwrap_err();
    assert_eq!(e.code(), "FM-E001");
    assert!(
        e.to_string().contains(
            "with the final adjustment the contract has 10000 instalments, the last of \
             23.732051547395352725505443541"
        ),
        "{e}"
    );
    let e = loan("23.730341", false).unwrap_err();
    assert_eq!(e.code(), "FM-E001");
    assert!(!e.to_string().contains("the contract has"), "{e}");
    assert_eq!(loan("23.73", false).unwrap_err().code(), "FM-E001");
}

/// F-E1 of the second audit of d17f72f: e_A, u_lo and u_hi are written exactly in the formulas
/// of their steps, where a decimal cannot hold them. 1000 at −5% repaid by 10^-28, analytical,
/// has the scale 28 and e_A = 5 × 10^-29; 6% compounded monthly with monthly payments has
/// i = 0.005 exactly and u_lo = 1.005 − 5 × 10^-29, u_hi = 1.005 + 5 × 10^-29 (by hand).
#[test]
fn the_uncertainty_and_the_rate_interval_are_written_exactly() {
    let input = json!({"principal": "1000", "periodic_rate": "-0.05", "timing": "ordinary",
                       "instalment": "0.0000000000000000000000000001", "regime": "analytical"});
    let out = run("loans.number_of_instalments", &input.to_string()).unwrap();
    let e_a = step(&out, "Uncertainty of the instalment, e_A")["formula"]
        .as_str()
        .unwrap();
    assert!(e_a.ends_with(&format!("= 0.{}5", "0".repeat(28))), "{e_a}");
    let input = json!({"principal": "10000", "rate": "0.06", "compounding": "monthly",
                       "payment_frequency": "monthly", "timing": "ordinary",
                       "instalment": "608.44", "regime": "analytical"});
    let out = run("loans.number_of_instalments", &input.to_string()).unwrap();
    for (label, exact) in [
        (
            "Lowest gross periodic rate, u_lo",
            "1.00499999999999999999999999995",
        ),
        (
            "Highest gross periodic rate, u_hi",
            "1.00500000000000000000000000005",
        ),
    ] {
        let formula = step(&out, label)["formula"].as_str().unwrap();
        assert!(formula.ends_with(&format!(": {exact}")), "{formula}");
    }
}

/// Mutation run of 4198f24 (`error.rs`, `FairmarkError::details`): the report of `FM-E021`
/// names the instalment, the reason `range` and the fix with the interest of the first period.
/// 1000 at 5% in arrears repaid by 50: the interest of the first period is
/// i × b_1 / (1 + i) = 0.05 × 1050 / 1.05 = 50 (by hand), which the instalment does not
/// exceed.
#[test]
fn a_loan_never_repaid_names_the_instalment_and_its_floor() {
    let input = json!({"principal": "1000", "periodic_rate": "0.05", "timing": "ordinary",
                       "instalment": "50", "regime": "analytical"});
    let error = run("loans.number_of_instalments", &input.to_string()).unwrap_err();
    let report = serde_json::to_value(error.to_report()).unwrap();
    assert_eq!(report["code"], "FM-E021", "{report}");
    assert_eq!(report["pointer"], "/instalment", "{report}");
    assert_eq!(report["reason"], "range", "{report}");
    assert_eq!(
        report["fix"], "raise `instalment` above 50, the interest of the first period",
        "{report}"
    );
}

/// Mutation run of 4198f24 (`number_of_instalments`): a slow corner that repays the loan but
/// needs more than the 10000 instalments allowed is named as such in `FM-W022`, not as a slow
/// corner that does not repay. 1000 at 0.1% in arrears repaid by 1.00005, declared to 5 places
/// (e_A = 5 × 10^-6): the interest of the first period is 1, so the slow corner 1.000045
/// exceeds it; its fractional number of instalments is ln(1.000045 / 0.000045) / ln(1.001),
/// about 10014 (by hand), beyond the limit, while the instalment given needs
/// ln(1.00005 / 0.00005) / ln(1.001) = 9908.5, so 9909 instalments.
#[test]
fn a_slow_corner_beyond_the_limit_is_named_in_the_warning() {
    let input = json!({"principal": "1000", "periodic_rate": "0.001", "timing": "ordinary",
                       "instalment": "1.00005", "regime": "contractual",
                       "rounding": {"decimal_places": 5, "mode": "half_up"}});
    let out = run("loans.number_of_instalments", &input.to_string())
        .unwrap_or_else(|e| panic!("{} {e}", e.code()));
    assert_eq!(out["value"]["number_of_instalments"], 9909);
    assert_eq!(warning_codes(&out), ["FM-W022"]);
    let message = out["diagnostics"]["warnings"][0]["message"]
        .as_str()
        .unwrap();
    assert!(
        message.contains(
            "it cannot be decided by the interval of the declaration. The slow corner, A − e_A \
             at u_hi, needs more than the 10000 instalments allowed."
        ),
        "{message}"
    );
}

// ------------------------------------------- SPEC-0009 Amendment B (issue #580), version 5
//
// `loans.number_of_instalments` version 5 (R45): the count is always N0, the first k whose
// exact amount owed does not exceed the instalment; e_A comes from the declaration (AC53); the
// interval decides only FM-W025 and FM-W022 (AC57). Expected values from the exact reference
// of Amendment B, `scripts/reference_loans.py` (`number_of_instalments_v5`, Python fractions).

/// The result of `loans.number_of_instalments` version 5 for `instalment`, analytical, or
/// contractual with `places` and `mode`.
fn term_v5(
    principal: &str,
    rate: &str,
    instalment: &str,
    timing: &str,
    contract: Option<(u32, &str)>,
) -> Value {
    let mut input = json!({"principal": principal, "periodic_rate": rate,
                           "instalment": instalment, "timing": timing,
                           "regime": "analytical"});
    if let Some((places, mode)) = contract {
        input["regime"] = json!("contractual");
        input["rounding"] = json!({"decimal_places": places, "mode": mode});
    }
    run("loans.number_of_instalments", &input.to_string())
        .unwrap_or_else(|e| panic!("{input}: {} {e}", e.code()))
}

/// AC53: e_A is 10^-d / 2 under `contractual`, in both modes, and 10^-s / 2 under
/// `analytical`; the digits of the instalment never decide it.
#[test]
fn ac53_the_uncertainty_comes_from_the_declaration() {
    for (places, e_a) in [(0, "0.5"), (2, "0.005"), (6, "0.0000005")] {
        for mode in ["half_up", "half_even"] {
            let out = term_v5("1016", "0.05", "132", "ordinary", Some((places, mode)));
            assert_eq!(
                step(&out, "Uncertainty of the instalment, e_A")["value"],
                e_a,
                "{places} {mode}"
            );
        }
    }
    // Analytical: 1016 at 5% with n = 10000, X = 10000 × 1016 × 1.05 = 10668000, q = 8,
    // s = 20, e_A = 5 × 10^-21, whatever the digits of the instalment.
    for instalment in ["132", "131.5", "131.50", "131.57"] {
        let out = term_v5("1016", "0.05", instalment, "ordinary", None);
        assert_eq!(out["value"]["scale"], 20, "{instalment}");
        assert_eq!(
            step(&out, "Uncertainty of the instalment, e_A")["value"],
            "0.000000000000000000005",
            "{instalment}"
        );
    }
    // The same value written 131.50 and 131.5: the same e_A, decision and result in both
    // regimes (the value carries no declaration).
    for contract in [None, Some((2, "half_even"))] {
        let a = term_v5("1016", "0.05", "131.50", "ordinary", contract);
        let b = term_v5("1016", "0.05", "131.5", "ordinary", contract);
        assert_eq!(a["value"], b["value"], "{contract:?}");
        assert_eq!(warning_codes(&a), warning_codes(&b), "{contract:?}");
    }
    // 20900 under contractual with d = 0: e_A = 0.5, not 1 (version 4 read the units).
    let out = term_v5(
        "424002",
        "0.00717",
        "20900",
        "ordinary",
        Some((0, "half_up")),
    );
    assert_eq!(
        step(&out, "Uncertainty of the instalment, e_A")["value"],
        "0.5"
    );
    // The meaning and the fix of FM-W022 name the declaration and never ask to change the
    // amount.
    let entry = fairmark_core::CATALOGUE
        .iter()
        .find(|e| e.code == "FM-W022")
        .unwrap();
    for text in [entry.meaning, entry.fix] {
        assert!(
            text.contains("`rounding.decimal_places` and `rounding.mode`")
                || text.contains("rounding.decimal_places and rounding.mode"),
            "{text}"
        );
    }
    assert!(
        !entry.fix.contains("change the instalment"),
        "{}",
        entry.fix
    );
}

/// AC56 (AC31 restated for version 5): the loans whose version 4 result carried a final
/// adjustment above the instalment now return N0 = that count + 1 and a final instalment
/// equal to the residual times 1 + i; the others keep their count and final instalment.
#[test]
fn ac56_the_count_is_the_mathematical_one() {
    for (principal, rate, instalment, timing, count, last) in [
        (
            "1016",
            "0.05",
            "131.57",
            "ordinary",
            11,
            "0.0878008989072099609375",
        ),
        (
            "1016",
            "0.05",
            "131.5766481649",
            "ordinary",
            11,
            "0.0000000000528618534919042969",
        ),
        (
            "1016",
            "0.05",
            "131.58",
            "ordinary",
            10,
            "131.5378409783656640625",
        ),
        ("2.21", "1", "3", "ordinary", 2, "2.84"),
    ] {
        let out = term_v5(principal, rate, instalment, timing, None);
        assert_eq!(out["value"]["number_of_instalments"], count, "{instalment}");
        assert_eq!(out["value"]["final_instalment"], last, "{instalment}");
    }
    for (principal, rate, instalment, count) in [
        ("481.87", "1.5", "289.2", 9),
        ("313.24", "1.1", "165", 7),
        ("0.9", "5", "1", 1),
    ] {
        let out = term_v5(principal, rate, instalment, "due", None);
        assert_eq!(out["value"]["number_of_instalments"], count, "{instalment}");
    }
    // 150,000 at 0.0034469485218691528261124614 repaid by 517.04227828037353247786336849:
    // N0 = 9991, the final instalment about 7.694 × 10^-11 (version 4: 9990 with the final
    // adjustment); the interval (e_A = 5 × 10^-27, scale 26) holds only 9990: FM-W025.
    let out = term_v5(
        "150000",
        "0.0034469485218691528261124614",
        "517.04227828037353247786336849",
        "ordinary",
        None,
    );
    assert_eq!(out["value"]["number_of_instalments"], 9991);
    let last = Decimal::from_str(out["value"]["final_instalment"].as_str().unwrap()).unwrap();
    assert!(
        last > Decimal::from_str("0.00000000007694").unwrap()
            && last < Decimal::from_str("0.00000000007695").unwrap(),
        "{last}"
    );
    assert_eq!(warning_codes(&out), ["FM-W025"]);
    // The boundary of FM-E021 is unchanged.
    let refused = run(
        "loans.number_of_instalments",
        &json!({"principal": "1000", "periodic_rate": "0.01", "instalment": "10",
                "timing": "ordinary", "regime": "analytical"})
        .to_string(),
    )
    .unwrap_err();
    assert_eq!(refused.code(), "FM-E021");
}

/// One case of AC57: the instalment, the declaration (None for analytical), N0, n_lo, n_hi and
/// the diagnostic expected.
type Ac57Case<'a> = (
    &'a str,
    Option<(u32, &'a str)>,
    u64,
    &'a str,
    &'a str,
    Option<&'a str>,
);

/// AC57: the count is N0 whatever the diagnostic; FM-W025 and FM-W022 are never given
/// together; FM-W025 is given exactly when n_lo = n_hi = N0 − 1 and its message names N0 − 1,
/// the exact amount owed b_(N0−1) and `loans.amortisation_schedule`.
#[test]
fn ac57_the_notice_and_the_warning_are_exclusive_and_exact() {
    // (instalment, regime, N0, n_lo, n_hi, diagnostic), from the exact reference.
    let cases: [Ac57Case; 4] = [
        ("402.11", Some((2, "half_up")), 4, "3", "3", Some("FM-W025")),
        (
            "402.114803625377643504531722",
            None,
            4,
            "3",
            "3",
            Some("FM-W025"),
        ),
        ("402.12", Some((2, "half_up")), 3, "3", "2", None),
        ("400", None, 4, "4", "3", None),
    ];
    for (instalment, contract, count, n_lo, n_hi, diagnostic) in cases {
        let out = term_v5("1000", "0.1", instalment, "ordinary", contract);
        assert_eq!(out["value"]["number_of_instalments"], count, "{instalment}");
        assert_eq!(
            step(&out, "Fast corner, n_lo")["value"],
            n_lo,
            "{instalment}"
        );
        assert_eq!(
            step(&out, "Slow corner, n_hi")["value"],
            n_hi,
            "{instalment}"
        );
        let codes = warning_codes(&out);
        assert!(
            !(codes.contains(&"FM-W025".to_owned()) && codes.contains(&"FM-W022".to_owned())),
            "{codes:?}"
        );
        assert_eq!(
            codes,
            diagnostic.into_iter().collect::<Vec<_>>(),
            "{instalment}"
        );
    }
    let out = term_v5("1000", "0.1", "402.11", "ordinary", Some((2, "half_up")));
    let notice = &out["diagnostics"]["warnings"][0];
    assert_eq!(notice["pointer"], "/instalment");
    let message = notice["message"].as_str().unwrap();
    for part in ["3 instalments", "402.1259", "loans.amortisation_schedule"] {
        assert!(message.contains(part), "{message}");
    }
    // FM-W022 on a slow corner that does not repay the loan: the count is still N0.
    let out = term_v5(
        "1000",
        "-0.05",
        "0.0000000000000000000000000001",
        "ordinary",
        None,
    );
    assert_eq!(out["value"]["number_of_instalments"], 1334);
    assert!(warning_codes(&out).contains(&"FM-W022".to_owned()));
    assert!(!warning_codes(&out).contains(&"FM-W025".to_owned()));
}
