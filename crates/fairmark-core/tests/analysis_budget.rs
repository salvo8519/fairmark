//! SPEC-0008 R22, AC17: a 21 × 21 sensitivity table on a ten-year DCF stays within budget.
//!
//! The gating test runs in the test profile with a generous ceiling, so that CI cannot flake;
//! the target on the reference runner, in release mode, is recorded by an ignored test:
//! `cargo test --release -p fairmark-core --test analysis_budget -- --ignored`.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

fn request() -> String {
    let rates: Vec<String> = (0..21).map(|i| format!("0.{:03}", 70 + i * 2)).collect();
    let growths: Vec<String> = (0..21).map(|i| format!("0.{:03}", i)).collect();
    json!({
        "method": "dcf.fcff",
        "base_input": {
            "stages": [{"periods": 10, "projection": "given",
                        "flows": [100, 105, 110, 116, 122, 128, 134, 141, 148, 155]}],
            "cash_flow_terms": "nominal", "discount_rate_terms": "nominal",
            "wacc": "0.09", "timing": "end_of_period",
            "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}},
            "net_financial_position": {"gross_debt": 300, "cash": 0}
        },
        "output_pointer": "/value_of_operations",
        "rows": {"variable_pointer": "/wacc", "values": rates},
        "columns": {"variable_pointer": "/terminal/tv.gordon/growth", "values": growths}
    })
    .to_string()
}

fn timed() -> (Value, Duration) {
    let start = Instant::now();
    let out = fairmark_core::run("analysis.sensitivity", &request()).expect("table");
    (out, start.elapsed())
}

#[test]
fn a_21_by_21_table_runs_442_evaluations_within_the_ceiling() {
    let (out, elapsed) = timed();
    let conventions = out["explain"]["conventions"].to_string();
    assert!(
        conventions.contains("442 evaluations of the inner method"),
        "{conventions}"
    );
    assert_eq!(out["value"]["cells"].as_array().unwrap().len(), 21);
    assert!(elapsed < Duration::from_secs(10), "took {elapsed:?}");
}

#[test]
#[ignore = "release-mode target, not gating: run with --release -- --ignored"]
fn target_in_release_mode() {
    let (_, elapsed) = timed();
    println!("21 × 21 table on a ten-year DCF: {elapsed:?}");
    assert!(elapsed < Duration::from_millis(250), "took {elapsed:?}");
}

// ------------------------------------------------ SPEC-0015 gate G6, decision D17
//
// The wide arithmetic of ADR 0019 must not be slower than the engine of 2026-12-13 on the
// case of 10,000 periods with the rate solver. The guard asserts no number of seconds.
//
// Until task T10 it ran the two in the same process: `tvm.irr` of that day, and the same
// solve written here on the shared present value function. From task T10 `tvm.irr` itself
// runs on the shared function, so nothing is left to compare with in the same run: the guard
// times the method and compares it with the baseline recorded below, in units of the
// calibration loop `calibration`, which runs in the same process. A ratio of two timings of
// one run depends far less on the machine than a number of seconds, but it is not free of
// it: the shared function allocates and the calibration loop does not, so a machine with a
// slow allocator moves the ratio. If the recorded baseline is ever measured again, the
// machine, the profile and the date go in this comment.
//
// Baseline recorded on 2026-12-15, development machine (two cores, Linux x86-64), `tvm.irr`
// of 2026-12-13 (before any call site moved): 5.1 s in release mode and 26.2 s in the test
// profile, 30 and 41 units (`TODAY_IN_UNITS`). The same solve on the building blocks took
// 1.9 s to 2.0 s and 10.1 s in the same runs, 11 to 12 and 16 units.
//
// Measured after task T10 on 2026-12-16, the same machine: `tvm.irr` on the shared function,
// its slope taken from the same present values, 2.3 s in release mode, 13.4 units.

/// Flows of the case, the first at t = 0.
const FLOWS: usize = 10_000;

/// Evaluations of the solver of 2026-12-13 on this case, 138 sums and 1 slope, counted with
/// a probe that was not committed: the size of the calibration loop.
const EVALUATIONS_TODAY: usize = 139;

/// `tvm.irr` of 2026-12-13 on this case, in units of [`calibration`]: (release, test
/// profile).
const TODAY_IN_UNITS: (f64, f64) = (30.0, 41.0);

/// The margin on the recorded baseline: none. Decision D17 reads "not slower", and the
/// measured value after task T10 is below half of the baseline, so the noise of a ratio of
/// two timings of one run does not reach the threshold. A margin above 1 would be a weaker
/// bound, which only the maintainer can decide (gate G6).
const MARGIN: f64 = 1.0;

/// An outflow of 1000, then inflows of 7 to 11: one sign change, a rate of about 0.9% a
/// period.
fn solver_flows() -> Vec<i64> {
    (0..FLOWS as i64)
        .map(|i| if i == 0 { -1000 } else { 7 + i % 5 })
        .collect()
}

/// The unit of the recorded baseline: as many divisions and additions of `Decimal` as the
/// solver of 2026-12-13 computed present values on this case.
fn calibration(flows: &[rust_decimal::Decimal]) -> Duration {
    let start = Instant::now();
    let divisor: rust_decimal::Decimal = "1.0089999198722709752157333796".parse().unwrap();
    let mut total = rust_decimal::Decimal::ZERO;
    for _ in 0..EVALUATIONS_TODAY {
        for flow in flows {
            total += std::hint::black_box(*flow) / std::hint::black_box(divisor);
        }
    }
    std::hint::black_box(total);
    start.elapsed()
}

/// Times `tvm.irr` on the case and asserts decision D17 against `baseline_in_units`.
fn tvm_irr_is_not_slower_than_the_engine_of_2026_12_13(baseline_in_units: f64) {
    let flows = solver_flows();
    let input = json!({ "cash_flows": flows }).to_string();
    let amounts: Vec<rust_decimal::Decimal> = flows
        .iter()
        .map(|f| rust_decimal::Decimal::from(*f))
        .collect();

    let start = Instant::now();
    let out = fairmark_core::run("tvm.irr", &input).expect("a rate");
    let elapsed = start.elapsed();

    let unit = calibration(&amounts);
    let in_units = elapsed.as_secs_f64() / unit.as_secs_f64();
    println!(
        "10,000 periods with the solver: tvm.irr {elapsed:?} ({in_units:.1} units), unit \
         {unit:?}; recorded baseline {baseline_in_units} units, margin {MARGIN}"
    );

    // The case is solved: one sign change, a rate inside the grid interval [0, 0.05].
    let irr: rust_decimal::Decimal = out["value"]["irr"]
        .as_str()
        .expect("a rate as text")
        .parse()
        .unwrap();
    assert!(
        irr > rust_decimal::Decimal::ZERO && irr < "0.05".parse().unwrap(),
        "{irr}"
    );
    assert_eq!(out["value"]["uniqueness_verified"], true);
    // Decision D17.
    assert!(
        in_units <= baseline_in_units * MARGIN,
        "tvm.irr took {in_units:.1} units ({elapsed:?}), the engine of 2026-12-13 \
         {baseline_in_units} units"
    );
}

#[test]
fn spec_0015_g6_ten_thousand_periods_with_the_solver() {
    tvm_irr_is_not_slower_than_the_engine_of_2026_12_13(TODAY_IN_UNITS.1);
}

#[test]
#[ignore = "the same guard in release mode: run with --release -- --ignored"]
fn spec_0015_g6_ten_thousand_periods_with_the_solver_in_release_mode() {
    tvm_irr_is_not_slower_than_the_engine_of_2026_12_13(TODAY_IN_UNITS.0);
}
