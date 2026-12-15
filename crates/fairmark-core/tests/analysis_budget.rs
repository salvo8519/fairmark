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
// The wide arithmetic of ADR 0019 must not be slower than the engine of today on the case of
// 10,000 periods with the rate solver. The guard asserts no number of seconds: it runs the
// two in the same process, on the same machine and in the same build profile, and compares
// them.
//
// - Today: `tvm.irr` on 10,000 flows, through the public entry of the engine.
// - The building blocks: the same solve written here on the shared present value function
//   (`src/present_value/arithmetic.rs`, compiled from its source with `wide.rs`): the sum of
//   the present values on the 77 rates of the solver grid, a bisection of the interval where
//   the sum changes sign down to the tolerance of the solver, and as many further sums as it
//   takes to reach the number of evaluations the solver of today makes on this case. That
//   number was counted on 2026-12-13 with a probe in `tvm.rs` that was not committed: 138
//   sums and 1 slope. The slope is counted as one more sum.
//
// The two must find the same rate, which shows that the two timings measure the same
// work.
//
// From task T10 on. `tvm.irr` itself runs on the building blocks, so nothing is left to
// compare with in the same run. The guard is then pointed at the method (replace
// `solve_on_the_building_blocks` by the call of `tvm.irr`) and compared with the baseline
// recorded below, in units of the calibration loop `calibration`, which runs in the same
// process: `TODAY_IN_UNITS` times the unit, times a stated margin. A ratio of two timings of
// one run depends far less on the machine than a number of seconds, but it is not free of
// it: the building blocks allocate and the calibration loop does not, so a machine with a
// slow allocator moves the ratio. If the recorded baseline is ever measured again, the
// machine, the profile and the date go in this comment.
//
// Baseline recorded on 2026-12-15, development machine (two cores, Linux x86-64), `tvm.irr`
// of that day (before any call site moved): 5.1 s in release mode and 26.2 s in the test
// profile, 30 and 41 units (`TODAY_IN_UNITS`). The building blocks took 1.9 s to 2.0 s and
// 10.1 s in the same runs, 11 to 12 and 16 units.

#[allow(dead_code)]
#[path = "../src/present_value/arithmetic.rs"]
mod arithmetic;
#[allow(dead_code)]
#[path = "../src/wide.rs"]
mod wide;

use std::cell::Cell;

use rust_decimal::Decimal;

/// Flows of the case, the first at t = 0.
const FLOWS: usize = 10_000;

/// Evaluations of the solver of today on this case: 138 sums and 1 slope.
const EVALUATIONS_TODAY: usize = 139;

/// `tvm.irr` of 2026-12-13 on this case, in units of [`calibration`]: (release, test
/// profile). Not asserted before T10; printed next to the value of the run.
const TODAY_IN_UNITS: (u32, u32) = (30, 41);

fn decimal(text: &str) -> Decimal {
    Decimal::from_str_exact(text).expect("a decimal")
}

/// An outflow of 1000, then inflows of 7 to 11: one sign change, a rate of about 0.9% a
/// period.
fn solver_flows() -> Vec<i64> {
    (0..FLOWS as i64)
        .map(|i| if i == 0 { -1000 } else { 7 + i % 5 })
        .collect()
}

/// The grid of the solver, as its convention states it: -0.99, -0.95, -0.90 to 1.00 step
/// 0.05, 1.25 to 10 step 0.25.
fn solver_grid() -> Vec<Decimal> {
    let mut grid = vec![decimal("-0.99"), decimal("-0.95")];
    grid.extend((-18..=20).map(|k| Decimal::new(k * 5, 2)));
    grid.extend((5..=40).map(|k| Decimal::new(k * 25, 2)));
    grid
}

/// The sum of the present values of `flows` at `rate`, each from the shared function, and
/// the number of values that took the exact fallback. No sum when a present value is beyond
/// the decimal range (a rate far below zero on a long horizon): the evaluation stops there,
/// as the one of the solver of today does.
fn sum_of_present_values(rate: Decimal, flows: &[Decimal]) -> (Option<Decimal>, usize) {
    let mut factor = arithmetic::CompoundingFactor::one();
    let (mut total, mut fallbacks) = (Decimal::ZERO, 0);
    for (period, flow) in flows.iter().enumerate() {
        if period > 0 {
            factor = factor.then(rate).expect("a rate in its domain");
        }
        let outcome = arithmetic::present_value(*flow, &factor);
        fallbacks += usize::from(outcome.route == wide::Route::Exact);
        let Some(sum) = outcome.rounded.value().and_then(|v| total.checked_add(v)) else {
            return (None, fallbacks);
        };
        total = sum;
    }
    (Some(total), fallbacks)
}

/// The solve of the case on the building blocks: the rate found, the number of sums and
/// the number of exact fallbacks.
fn solve_on_the_building_blocks(flows: &[Decimal]) -> (Decimal, usize, usize) {
    let (sums, fallbacks) = (Cell::new(0), Cell::new(0));
    let sum_at = |rate: Decimal| {
        let (total, exact) = sum_of_present_values(rate, flows);
        sums.set(sums.get() + 1);
        fallbacks.set(fallbacks.get() + exact);
        total
    };
    // A rate of the grid without a sum is left out, as the solver does.
    let on_grid: Vec<(Decimal, Decimal)> = solver_grid()
        .into_iter()
        .filter_map(|rate| Some((rate, sum_at(rate)?)))
        .collect();
    let bracket = on_grid
        .windows(2)
        .find(|pair| pair[0].1.is_sign_negative() != pair[1].1.is_sign_negative())
        .expect("one sign change on the grid");
    let (mut low, mut high, low_is_negative) =
        (bracket[0].0, bracket[1].0, bracket[0].1.is_sign_negative());
    let tolerance = decimal("0.000000000000000001");
    while high - low > tolerance {
        let middle = (low + high) / Decimal::TWO;
        let at_the_middle = sum_at(middle).expect("a sum between two rates that have one");
        if at_the_middle.is_sign_negative() == low_is_negative {
            low = middle;
        } else {
            high = middle;
        }
    }
    let rate = (low + high) / Decimal::TWO;
    while sums.get() < EVALUATIONS_TODAY {
        sum_at(rate);
    }
    (rate, sums.get(), fallbacks.get())
}

/// The unit of the recorded baseline: as many divisions and additions of `Decimal` as the
/// case has present values.
fn calibration(flows: &[Decimal]) -> Duration {
    let start = Instant::now();
    let divisor = decimal("1.0089999198722709752157333796");
    let mut total = Decimal::ZERO;
    for _ in 0..EVALUATIONS_TODAY {
        for flow in flows {
            total += std::hint::black_box(*flow) / std::hint::black_box(divisor);
        }
    }
    std::hint::black_box(total);
    start.elapsed()
}

/// Runs the case both ways and asserts decision D17.
fn the_building_blocks_are_not_slower_than_the_engine_of_today() {
    let flows = solver_flows();
    let input = json!({ "cash_flows": flows }).to_string();
    let amounts: Vec<Decimal> = flows.iter().map(|f| Decimal::from(*f)).collect();

    let start = Instant::now();
    let out = fairmark_core::run("tvm.irr", &input).expect("a rate");
    let today = start.elapsed();

    let start = Instant::now();
    let (rate, sums, fallbacks) = solve_on_the_building_blocks(&amounts);
    let blocks = start.elapsed();

    let unit = calibration(&amounts);
    let in_units = |time: Duration| time.as_secs_f64() / unit.as_secs_f64();
    println!(
        "10,000 periods with the solver: today {today:?} ({:.1} units), building blocks \
         {blocks:?} ({:.1} units, {sums} sums, {fallbacks} exact fallbacks), unit {unit:?}; \
         recorded baseline of today in units (release, test profile): {TODAY_IN_UNITS:?}",
        in_units(today),
        in_units(blocks),
    );

    // The same work: the two solves find the same rate, within the tolerance of the solver.
    let irr = decimal(out["value"]["irr"].as_str().expect("a rate as text"));
    assert!(
        (rate - irr).abs() <= decimal("0.00000000000000001"),
        "{rate} against {irr}"
    );
    assert!(sums >= EVALUATIONS_TODAY, "{sums} sums");
    // Decision D17.
    assert!(
        blocks <= today,
        "the building blocks took {blocks:?}, the engine of today {today:?}"
    );
}

#[test]
fn spec_0015_g6_ten_thousand_periods_with_the_solver() {
    the_building_blocks_are_not_slower_than_the_engine_of_today();
}

#[test]
#[ignore = "the same guard in release mode: run with --release -- --ignored"]
fn spec_0015_g6_ten_thousand_periods_with_the_solver_in_release_mode() {
    the_building_blocks_are_not_slower_than_the_engine_of_today();
}
