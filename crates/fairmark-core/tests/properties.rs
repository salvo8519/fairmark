//! Property tests (issue #33): identities that must hold for every input of a family, checked
//! on generated inputs with `proptest` (SPEC-0002 time value foundations, SPEC-0009 loans and
//! future value).
//!
//! Determinism of the suite itself. Every property runs through [`check`], which builds a
//! `TestRunner` directly from [`config`]: a fixed number of cases, a fixed seed, the ChaCha
//! generator and no failure persistence. The `proptest!` macro is not used, because it passes
//! its configuration through `contextualize_config`, where environment variables such as
//! `PROPTEST_CASES` or `PROPTEST_RNG_SEED` override it; `TestRunner::new` reads no environment
//! variable, and [`config`] sets every field that one could change. So two runs generate the
//! same inputs and the suite writes no files; `case_count_ignores_environment` checks it.
//!
//! Tolerances. The engine computes with `rust_decimal` (96-bit mantissa, 28 to 29 significant
//! digits), so one operation has a relative rounding error of at most about 1e-28. Each
//! tolerance below is derived from that precision, from the solver tolerance (1e-18 on the
//! rate) or from a documented engine tolerance, with the derivation next to the constant. All
//! arithmetic in this file is decimal as well: no binary floating point is involved.

use std::fmt::Debug;
use std::str::FromStr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

use fairmark_core::dates::{self, Date, DayCount, ScheduleInput};
use fairmark_core::frequency::Frequency;
use fairmark_core::loans::{self, InstalmentInput, NumberOfInstalmentsInput};
use fairmark_core::rates::{self, Compounding, ConvertInput, FisherDirection, RealNominalInput};
use fairmark_core::series;
use fairmark_core::tvm::{
    self, AnnuityInput, AnnuityTiming, DatedCashFlow, FutureValueInput, IrrInput, MirrInput,
    NpvInput, PeriodTiming, PresentValueInput, XirrInput, XnpvInput,
};
use fairmark_core::FairmarkError;
use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, RngSeed, TestCaseResult, TestError, TestRunner};
use rust_decimal::{Decimal, MathematicalOps};
use serde_json::{Map, Value};

// ---------------------------------------------------------------- runner

/// Runner configuration: `cases` generated inputs from the fixed `seed`. Every field that a
/// `PROPTEST_*` environment variable can set is given here, so the environment values that
/// `Config::default()` picks up are all replaced (the `fork` and `timeout` features, which
/// have variables of their own, are not enabled).
fn config(cases: u32, seed: u64) -> Config {
    Config {
        cases,
        rng_algorithm: RngAlgorithm::ChaCha,
        rng_seed: RngSeed::Fixed(seed),
        failure_persistence: None,
        max_local_rejects: 65_536,
        max_global_rejects: 1_024,
        max_flat_map_regens: 1_000_000,
        max_shrink_iters: 1_024,
        max_shrink_time: 0,
        max_default_size_range: 100,
        verbose: 0,
        ..Config::default()
    }
}

/// Inputs accepted and rejected (by `prop_assume!`) in one run of a property.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stats {
    passed: u32,
    rejected: u32,
}

/// Runs `body` on `cases` inputs drawn from `strategy` with the fixed `seed`; panics with the
/// minimal failing input if the property fails, or if the run is aborted (too many rejects).
fn check<S>(
    name: &str,
    cases: u32,
    seed: u64,
    strategy: S,
    body: impl Fn(S::Value) -> TestCaseResult,
) -> Stats
where
    S: Strategy,
    S::Value: Debug,
{
    let (passed, rejected) = (AtomicU32::new(0), AtomicU32::new(0));
    let mut runner = TestRunner::new(config(cases, seed));
    let result = runner.run(&strategy, |value| {
        let r = body(value);
        match &r {
            Ok(()) => passed.fetch_add(1, Ordering::Relaxed),
            Err(TestCaseError::Reject(_)) => rejected.fetch_add(1, Ordering::Relaxed),
            Err(TestCaseError::Fail(_)) => 0,
        };
        r
    });
    match result {
        Ok(()) => {}
        Err(TestError::Fail(reason, input)) => {
            panic!("property {name} failed: {reason}\nminimal failing input: {input:#?}")
        }
        Err(TestError::Abort(reason)) => panic!("property {name} aborted: {reason}"),
    }
    let stats = Stats {
        passed: passed.into_inner(),
        rejected: rejected.into_inner(),
    };
    eprintln!(
        "property {name}: {} cases passed, {} rejected",
        stats.passed, stats.rejected
    );
    stats
}

/// The values drawn and the stats of a small probe run: 40 cases, a quarter of the draws
/// rejected.
fn probe() -> (Vec<u64>, Stats) {
    let seen = Mutex::new(Vec::new());
    let stats = check("probe", 40, 0x3300, any::<u64>(), |v| {
        prop_assume!(v % 4 != 0);
        seen.lock().unwrap().push(v);
        Ok(())
    });
    (seen.into_inner().unwrap(), stats)
}

/// The case count, the seed and the reject limits do not come from the environment: the same
/// probe run in a child process with hostile `PROPTEST_*` variables draws the same values.
#[test]
fn case_count_ignores_environment() {
    let (values, stats) = probe();
    let line = format!("probe-result {} {:?} {:?}", stats.passed, stats, values);
    if std::env::var_os("FAIRMARK_PROPERTY_PROBE").is_some() {
        println!("{line}");
        return;
    }
    assert_eq!(stats.passed, 40);
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "case_count_ignores_environment",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("FAIRMARK_PROPERTY_PROBE", "1")
        .env("PROPTEST_CASES", "3")
        .env("PROPTEST_RNG_SEED", "7")
        .env("PROPTEST_RNG_ALGORITHM", "xs")
        .env("PROPTEST_MAX_GLOBAL_REJECTS", "0")
        .env("PROPTEST_MAX_LOCAL_REJECTS", "0")
        .env("PROPTEST_MAX_FLAT_MAP_REGENS", "0")
        .env("PROPTEST_MAX_SHRINK_ITERS", "0")
        .env("PROPTEST_MAX_DEFAULT_SIZE_RANGE", "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "child run failed:\n{stdout}");
    // The test harness may print its own text on the same line, before the result.
    let child = stdout
        .lines()
        .find_map(|l| l.find("probe-result ").map(|i| &l[i..]))
        .unwrap_or_else(|| panic!("no probe result in:\n{stdout}"));
    assert_eq!(child, line, "the environment changed the probe run");
}

fn d(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

/// Decimal from an integer mantissa and a scale: `dec(5, 2)` is 0.05.
fn dec(mantissa: i64, scale: u32) -> Decimal {
    Decimal::new(mantissa, scale)
}

// ---------------------------------------------------------------- tolerances

/// |NPV(IRR)| and |XNPV(XIRR)| relative to Σ |CF_t| × DF(IRR, t), the size of the discounted
/// terms that are summed.
///
/// The solver stops when its last Newton step, or its bisection interval, is at most 1e-18 on
/// the rate, so the rate is within about 1e-18 of the exact root. The generated flows keep the
/// root above -0.5 and have at most 28 periods (or 23 years for dated flows), so
/// |dNPV/dr| ≤ Σ t |CF_t| DF_t / (1 + r) ≤ 28 × 2 × scale = 56 × scale, and the rate error moves
/// NPV by at most 5.6e-17 × scale. Rounding adds at most (number of operations) × 1e-28 ×
/// scale, below 1e-24 × scale. 1e-16 × scale bounds the sum with a margin of about two.
const ROOT_RESIDUAL: &str = "1e-16";

/// Round trip of `rates.convert`: acceptance criterion AC3 of SPEC-0002, 1e-20 absolute.
const CONVERT_ROUND_TRIP: &str = "1e-20";

/// Round trip of `rates.real_nominal` (to real, then to nominal with the same inflation):
/// acceptance criterion AC3 of SPEC-0002, 1e-20 absolute. The round trip is one division and
/// one product, each rounded to 28 significant digits: (1 + n) / (1 + i) is at most 2 / 1e-6
/// here, so its rounding is below 1e-21, and multiplying by 1 + i (at most 2) keeps the error
/// far below the bound.
const FISHER_ROUND_TRIP: &str = "1e-20";

/// Stricter guard on the same round trip, so that a loss of precision well inside the AC3 bound
/// is noticed. The round trip is at most two growth factors ((1 + r/m)^m by squaring, m ≤ 12,
/// or `exp`), two `ln` and two `exp` (`rust_decimal` series, which stop when a term no longer
/// changes the 28-digit sum, so each is good to a few units of 1e-28 for arguments of order
/// one) and a few products: a few tens of roundings of 1e-28 on values of order one, amplified
/// at most by m = 12 in m × (root − 1). 1e-24 leaves a margin of about ten above that.
const CONVERT_ROUND_TRIP_STRICT: &str = "1e-24";

/// Relative tolerance for identities against an explicit sum (annuity, future value). The
/// engine uses g = (1 + r)^n or its reciprocal 1 / g, computed by exponentiation by squaring:
/// a rounding of relative size u in the partial power x^(2^k) reaches the result multiplied
/// by n / 2^k, so the power carries a relative error up to about n × u (not u); the test's own
/// sum by repeated multiplication has n roundings as well. u is 1e-28 for values of order one
/// or more and 1e-28 / v for a value of order v < 1 (a decimal has at most 28 decimal places).
/// Hence 2 × (n + 50) × 1e-28 × max(g, 1 / g), see `closed_form_tolerance`: about 1.3e-25 for
/// growing amounts over 600 periods, at most 1.3e-19 for the most discounted ones (the
/// generated problems keep g in [1e-6, 1e6]).
const ROUNDING: &str = "1e-28";

/// Absolute floor added to the relative tolerances above. A decimal has at most 28 decimal
/// places, so a small intermediate value (an amount of 0.01 discounted by 1e-6) is resolved
/// only to 1e-28 in absolute terms, not to 28 significant digits; the generated problems grow
/// or discount by at most 1e6, which amplifies that resolution to 1e-22. 1e-21 keeps a margin
/// of ten.
const ABSOLUTE_FLOOR: &str = "1e-21";

/// MIRR definition (1 + MIRR)^n × (−PV) = FV, relative. MIRR is computed as
/// exp(ln(FV / −PV) / n) − 1: one quotient, one `ln` and one `exp` (each good to a few units of
/// 1e-28 relative for the arguments here, ratios between about 0.003 and 3e7), so 1 + MIRR is
/// within about 1e-27 relative. Raising it to the power n ≤ 27 multiplies that error by n and
/// adds n roundings: about 27 × 1e-27 + 27 × 1e-28 ≈ 3e-26. 1e-24 keeps a margin of about
/// thirty.
const MIRR_RELATIVE: &str = "1e-24";

/// MIRR at finance rate = reinvestment rate = IRR equals IRR: the IRR is known to about 1e-18
/// (solver tolerance); this error passes to MIRR with a factor of order one (at most 2 for the
/// generated flows), and the MIRR computation adds 1e-24. 1e-17 bounds the sum.
const MIRR_AT_IRR: &str = "1e-17";

// ---------------------------------------------------------------- generators

/// Periodic flows with exactly one sign change: one to three outflows at t = 0, 1, 2, then one
/// to twenty-five inflows, every amount non-zero with two decimals. The outflows are scaled so
/// that their sum is u × (sum of the inflows), u between 0.10 and 1.90. Then NPV(-0.5) > 0
/// (each inflow is worth at least twice as much relative to the outflows, and u < 2) and
/// NPV(10) < 0 (u > 1/11), so the unique root lies in (-0.5, 10), inside the IRR grid.
fn conventional_flows() -> impl Strategy<Value = Vec<Decimal>> {
    (
        prop::collection::vec(1i64..=100_000_000, 1..=3),
        prop::collection::vec(1i64..=100_000_000, 1..=25),
        10i64..=190,
    )
        .prop_map(|(neg, pos, u)| {
            let pos: Vec<Decimal> = pos.into_iter().map(|c| dec(c, 2)).collect();
            let sum_pos: Decimal = pos.iter().sum();
            let raw: Vec<Decimal> = neg.into_iter().map(Decimal::from).collect();
            let sum_raw: Decimal = raw.iter().sum();
            let target = sum_pos * dec(u, 2);
            let mut flows: Vec<Decimal> = raw
                .iter()
                .map(|n| -(n * target / sum_raw).round_dp(2).max(dec(1, 2)))
                .collect();
            flows.extend(pos);
            flows
        })
}

/// Flows with an outflow at t = 0 and non-negative later flows, at least one of them positive:
/// NPV is then strictly decreasing in the rate on (-1, ∞).
fn outflow_then_inflows() -> impl Strategy<Value = Vec<Decimal>> {
    (
        -100_000_000i64..=0,
        prop::collection::vec(0i64..=100_000_000, 1..=30),
        1i64..=100_000_000,
    )
        .prop_map(|(c0, later, last)| {
            let mut flows = vec![dec(c0, 2)];
            flows.extend(later.into_iter().map(|c| dec(c, 2)));
            flows.push(dec(last, 2));
            flows
        })
}

/// A rate per period from -0.9000 to 1.0000 in steps of 0.0001, with tiny rates (scale 12)
/// mixed in so that the branches near zero are exercised.
fn rate() -> impl Strategy<Value = Decimal> {
    prop_oneof![
        4 => (-9_000i64..=10_000).prop_map(|m| dec(m, 4)),
        1 => (-1_000i64..=1_000).prop_map(|m| dec(m, 12)),
    ]
}

/// A rate per period from -0.5000 to 1.0000, or tiny: with at most 32 periods the growth
/// (1 + r)^t stays below 2^32, so NPV of amounts up to 1e6 cannot overflow. Below -0.5 and over
/// long horizons the discount factor exceeds the decimal range and NPV returns `FM-E008`, a
/// typed error by design, which is not what these properties test.
fn moderate_rate() -> impl Strategy<Value = Decimal> {
    prop_oneof![
        4 => (-5_000i64..=10_000).prop_map(|m| dec(m, 4)),
        1 => (-1_000i64..=1_000).prop_map(|m| dec(m, 12)),
    ]
}

/// A non-negative rate from 0 to 1, in steps of 0.0001 or tiny (scale 12).
fn positive_rate() -> impl Strategy<Value = Decimal> {
    prop_oneof![
        4 => (0i64..=10_000).prop_map(|m| dec(m, 4)),
        1 => (0i64..=1_000).prop_map(|m| dec(m, 12)),
    ]
}

/// The largest n ≤ `cap` such that (1 + r)^n stays within [1e-6, 1e6]: beyond that the
/// problems below are ill-conditioned at 28 digits (an error of 1e-28 in one input grows by
/// (1 + r)^n), and the identities would test the arithmetic rather than the engine.
fn well_conditioned_periods(r: Decimal, cap: u32) -> u32 {
    let (lo, hi) = (d("0.000001"), d("1000000"));
    let one_r = Decimal::ONE + r;
    let mut g = Decimal::ONE;
    for n in 1..=cap {
        g *= one_r;
        if g > hi || g < lo {
            return (n - 1).max(1);
        }
    }
    cap
}

/// A rate and a number of periods with (1 + r)^n within [1e-6, 1e6].
fn rate_and_periods(cap: u32) -> impl Strategy<Value = (Decimal, u32)> {
    rate().prop_flat_map(move |r| {
        let max = well_conditioned_periods(r, cap);
        (Just(r), 1..=max)
    })
}

/// A positive payment, 0.01 to 1,000,000.00.
fn payment() -> impl Strategy<Value = Decimal> {
    (1i64..=100_000_000).prop_map(|m| dec(m, 2))
}

/// Two rates and a number of periods with (1 + r)^n within [1e-6, 1e6] for both rates.
fn two_rates_and_periods(cap: u32) -> impl Strategy<Value = (Decimal, Decimal, u32)> {
    (rate(), rate()).prop_flat_map(move |(a, b)| {
        let max = well_conditioned_periods(a, cap).min(well_conditioned_periods(b, cap));
        (Just(a), Just(b), 1..=max)
    })
}

/// A rate and two numbers of periods n < m ≤ n + `extra`, with (1 + r)^m within [1e-6, 1e6].
/// Every rate from `rate()` allows at least six periods ((0.1)^6 = 1e-6), so n can be drawn.
fn rate_and_two_periods(cap: u32, extra: u32) -> impl Strategy<Value = (Decimal, u32, u32)> {
    rate()
        .prop_flat_map(move |r| {
            let max = well_conditioned_periods(r, cap);
            (Just(r), 1..max, Just(max))
        })
        .prop_flat_map(move |(r, n, max)| (Just(r), Just(n), n + 1..=(n + extra).min(max)))
}

/// The seven compounding values (SPEC-0010 R20: `four_monthly` and `bimonthly` added).
const COMPOUNDINGS: [Compounding; 7] = [
    Compounding::Annual,
    Compounding::SemiAnnual,
    Compounding::FourMonthly,
    Compounding::Quarterly,
    Compounding::Bimonthly,
    Compounding::Monthly,
    Compounding::Continuous,
];

fn timing() -> impl Strategy<Value = AnnuityTiming> {
    prop_oneof![Just(AnnuityTiming::Ordinary), Just(AnnuityTiming::Due)]
}

fn compounding() -> impl Strategy<Value = Compounding> {
    prop_oneof![
        Just(Compounding::Annual),
        Just(Compounding::SemiAnnual),
        Just(Compounding::Quarterly),
        Just(Compounding::Monthly),
        Just(Compounding::Continuous),
        Just(Compounding::Bimonthly),
        Just(Compounding::FourMonthly),
    ]
}

fn day_count() -> impl Strategy<Value = DayCount> {
    prop_oneof![
        Just(DayCount::Act365Fixed),
        Just(DayCount::Act360),
        Just(DayCount::ActActIsda),
        Just(DayCount::Thirty360),
        Just(DayCount::ThirtyE360),
    ]
}

/// Dated flows with one sign change whose exact XNPV root is a chosen rate r*: inflows on
/// strictly increasing dates (day of month at most 28, one to eighteen months apart, so that
/// no two dates share a year fraction under any day count), and one outflow on the first date
/// equal to the inflows discounted at r*, rounded to cents. XNPV is then strictly decreasing
/// in the rate with its unique root next to r* in [-0.30, 2.00].
#[derive(Debug, Clone)]
struct DatedCase {
    flows: Vec<DatedCashFlow>,
    day_count: DayCount,
    compounding: Compounding,
}

fn dated_case() -> impl Strategy<Value = DatedCase> {
    (
        (1990i32..=2100, 1u32..=12, 1u32..=28),
        prop::collection::vec((1u32..=18, 1u32..=28, 1i64..=100_000_000), 1..=15),
        -3_000i64..=20_000,
        day_count(),
        compounding(),
    )
        .prop_map(|((y, m, day), later, r_star, dc, c)| {
            let start = Date::new(y, m, day).unwrap();
            let r_star = dec(r_star, 4);
            let mut months = (y * 12) + (m as i32 - 1);
            let mut flows = Vec::with_capacity(later.len() + 1);
            let mut outflow = Decimal::ZERO;
            for (gap, day, amount) in later {
                months += gap as i32;
                let date = Date::new(months / 12, (months % 12) as u32 + 1, day).unwrap();
                let amount = dec(amount, 2);
                let (t, _) = dc.year_fraction(start, date).unwrap();
                outflow += amount * rates::discount_factor(r_star, c, t).unwrap();
                flows.push(DatedCashFlow { date, amount });
            }
            let outflow = outflow.round_dp(2).max(dec(1, 2));
            flows.insert(
                0,
                DatedCashFlow {
                    date: start,
                    amount: -outflow,
                },
            );
            DatedCase {
                flows,
                day_count: dc,
                compounding: c,
            }
        })
}

// ---------------------------------------------------------------- helpers

fn npv(rate: Decimal, flows: &[Decimal]) -> Decimal {
    tvm::npv(&NpvInput {
        rate,
        cash_flows: flows.to_vec(),
    })
    .unwrap()
    .0
    .npv
}

/// Σ |CF_t| × DF(r, t): the size of the terms summed in NPV at `r`.
fn discounted_scale(rate: Decimal, flows: &[Decimal]) -> Decimal {
    flows
        .iter()
        .enumerate()
        .map(|(t, cf)| cf.abs() * tvm::discount_factor(rate, Decimal::from(t as u64)).unwrap())
        .sum()
}

fn xnpv(rate: Decimal, case: &DatedCase) -> Decimal {
    tvm::xnpv(&XnpvInput {
        rate,
        cash_flows: case.flows.clone(),
        valuation_date: None,
        day_count: Some(case.day_count),
        compounding: Some(case.compounding),
    })
    .unwrap()
    .0
    .xnpv
}

/// 2 × (n + 50) × `ROUNDING` × max(g, 1 / g), g = (1 + r)^n.
fn closed_form_tolerance(r: Decimal, n: u32) -> Decimal {
    let g = (Decimal::ONE + r).powi(i64::from(n));
    Decimal::TWO * Decimal::from(n + 50) * d(ROUNDING) * g.max(Decimal::ONE / g)
}

/// |a − b| ≤ tol × size + `ABSOLUTE_FLOOR`, `size` the magnitude of the terms summed.
fn close_scaled(a: Decimal, b: Decimal, tol: Decimal, size: Decimal) -> bool {
    (a - b).abs() <= tol * size.abs() + d(ABSOLUTE_FLOOR)
}

/// |a − b| ≤ tol × max(|a|, |b|) + `ABSOLUTE_FLOOR`.
fn close_relative(a: Decimal, b: Decimal, tol: Decimal) -> bool {
    let size = a.abs().max(b.abs());
    (a - b).abs() <= tol * size + d(ABSOLUTE_FLOOR)
}

// ---------------------------------------------------------------- IRR, XIRR and MIRR

/// NPV at the IRR is zero within the residual tolerance, the root is reported as unique, NPV
/// changes sign across it, and `npv_at_irr` is NPV evaluated at the IRR.
#[test]
fn npv_at_irr_is_zero() {
    check(
        "npv_at_irr_is_zero",
        192,
        0x3301,
        conventional_flows(),
        |flows| {
            let (out, _) = tvm::irr(&IrrInput {
                cash_flows: flows.clone(),
                guess: None,
            })
            .map_err(|e| TestCaseError::fail(format!("irr failed: {e}")))?;
            prop_assert!(
                out.uniqueness_verified,
                "one sign change must prove uniqueness"
            );
            prop_assert!(
                out.irr > d("-0.5") && out.irr < d("10"),
                "irr {} outside (-0.5, 10)",
                out.irr
            );
            let at = npv(out.irr, &flows);
            prop_assert_eq!(at, out.npv_at_irr);
            let tol = discounted_scale(out.irr, &flows) * d(ROOT_RESIDUAL);
            prop_assert!(at.abs() <= tol, "NPV(IRR) = {} exceeds {}", at, tol);
            let h = d("0.000000001");
            prop_assert!(npv(out.irr - h, &flows) > Decimal::ZERO);
            prop_assert!(npv(out.irr + h, &flows) < Decimal::ZERO);
            Ok(())
        },
    );
}

/// MIRR satisfies its definition (1 + MIRR)^n × (−PV of outflows) = FV of inflows, and equals
/// the IRR when both the finance and the reinvestment rate are the IRR.
#[test]
fn mirr_is_consistent() {
    let rates = (-5_000i64..=10_000).prop_map(|m| dec(m, 4));
    let strategy = (conventional_flows(), rates.clone(), rates);
    check(
        "mirr_is_consistent",
        192,
        0x3302,
        strategy,
        |(flows, finance, reinvest)| {
            let n = (flows.len() - 1) as i64;
            let mirr = |f: Decimal, r: Decimal| {
                tvm::mirr(&MirrInput {
                    cash_flows: flows.clone(),
                    finance_rate: f,
                    reinvest_rate: r,
                })
            };
            let (out, _) = mirr(finance, reinvest)
                .map_err(|e| TestCaseError::fail(format!("mirr failed: {e}")))?;
            let grown = -out.pv_negative_flows * (Decimal::ONE + out.mirr).powi(n);
            prop_assert!(
                close_relative(grown, out.fv_positive_flows, d(MIRR_RELATIVE)),
                "(1 + MIRR)^n × PV = {} but FV = {}",
                grown,
                out.fv_positive_flows
            );

            let irr = tvm::irr(&IrrInput {
                cash_flows: flows.clone(),
                guess: None,
            })
            .unwrap()
            .0
            .irr;
            let (at_irr, _) = mirr(irr, irr).unwrap();
            prop_assert!(
                (at_irr.mirr - irr).abs() <= d(MIRR_AT_IRR),
                "MIRR at IRR = {} but IRR = {}",
                at_irr.mirr,
                irr
            );
            Ok(())
        },
    );
}

/// Intervals and exact roots named in an FM-E011 message: "[a, b]" and "{x}".
fn named_roots(message: &str) -> Vec<(Decimal, Decimal)> {
    let mut out = Vec::new();
    let mut rest = message;
    while let Some(i) = rest.find(['[', '{']) {
        let close = if rest.as_bytes()[i] == b'[' { ']' } else { '}' };
        let j = i + rest[i..].find(close).expect("closing bracket");
        let parts: Vec<Decimal> = rest[i + 1..j].split(", ").map(d).collect();
        out.push((parts[0], *parts.last().unwrap()));
        rest = &rest[j + 1..];
    }
    out
}

/// Two distinct roots in the grid range: IRR refuses with FM-E011 and never picks one. Flows
/// -1, y1 + y2, -y1 y2 (scaled), with y = 1 + r: NPV × (1 + r)² = -(y - y1)(y - y2) exactly, so
/// the roots are r1 and r2 (the AC8 case is r1 = 0.10, r2 = 0.20). When a grid point lies
/// strictly between the roots, the message names two intervals (or exact grid roots), each
/// containing one of them.
#[test]
fn two_roots_are_refused() {
    let grid = tvm::solver_grid();
    let strategy = (
        (-8_000i64..=9_000).prop_map(|m| dec(m, 4)),
        1i64..=1_000,
        1i64..=1_000_000,
    );
    check(
        "two_roots_are_refused",
        192,
        0x3303,
        strategy,
        |(r1, gap, scale)| {
            let r2 = r1 + dec(gap, 4);
            let (y1, y2) = (Decimal::ONE + r1, Decimal::ONE + r2);
            let s = Decimal::from(scale);
            let flows = vec![-s, (y1 + y2) * s, -(y1 * y2) * s];
            let err = tvm::irr(&IrrInput {
                cash_flows: flows,
                guess: None,
            })
            .unwrap_err();
            prop_assert_eq!(err.code(), "FM-E011");
            let FairmarkError::MultipleRates(message) = &err else {
                return Err(TestCaseError::fail(format!("got {err:?}")));
            };
            if grid.iter().any(|g| *g > r1 && *g < r2) {
                let named = named_roots(message);
                prop_assert_eq!(named.len(), 2, "message: {}", message);
                for (root, (lo, hi)) in [r1, r2].iter().zip(&named) {
                    prop_assert!(
                        lo <= root && root <= hi,
                        "root {} not in [{}, {}]: {}",
                        root,
                        lo,
                        hi,
                        message
                    );
                }
            }
            Ok(())
        },
    );
}

/// Three roots: flows -1, s1, -s2, s3 with y = 1 + r give NPV × (1 + r)³ =
/// -(y - y1)(y - y2)(y - y3), three sign changes. Whatever the solver does, it never reports a
/// unique rate: FM-E011 when it sees more than one root (or an odd number missing), otherwise
/// one of the three roots with `uniqueness_verified` false.
#[test]
fn three_roots_are_never_unique() {
    let root = (-8_000i64..=60_000).prop_map(|m| dec(m, 4));
    let strategy = (root.clone(), root.clone(), root);
    check(
        "three_roots_are_never_unique",
        128,
        0x3304,
        strategy,
        |(a, b, c)| {
            prop_assume!(a != b && b != c && a != c);
            let ys = [Decimal::ONE + a, Decimal::ONE + b, Decimal::ONE + c];
            let s1 = ys[0] + ys[1] + ys[2];
            let s2 = ys[0] * ys[1] + ys[0] * ys[2] + ys[1] * ys[2];
            let s3 = ys[0] * ys[1] * ys[2];
            let flows = vec![-Decimal::ONE, s1, -s2, s3];
            match tvm::irr(&IrrInput {
                cash_flows: flows,
                guess: None,
            }) {
                Ok((out, _)) => {
                    prop_assert!(!out.uniqueness_verified, "unique rate {} reported", out.irr);
                    let nearest = [a, b, c].iter().map(|r| (out.irr - r).abs()).min().unwrap();
                    prop_assert!(nearest <= d("1e-12"), "irr {} is not a root", out.irr);
                }
                Err(e) => prop_assert!(
                    matches!(e, FairmarkError::MultipleRates(_)),
                    "unexpected error {:?}",
                    e
                ),
            }
            Ok(())
        },
    );
}

/// XNPV at the XIRR is zero within the residual tolerance, under every day count and
/// compounding; the root is reported as unique and `xnpv_at_xirr` is XNPV at the XIRR.
#[test]
fn xnpv_at_xirr_is_zero() {
    check("xnpv_at_xirr_is_zero", 96, 0x3305, dated_case(), |case| {
        let (out, _) = tvm::xirr(&XirrInput {
            cash_flows: case.flows.clone(),
            day_count: Some(case.day_count),
            compounding: Some(case.compounding),
            guess: None,
        })
        .map_err(|e| TestCaseError::fail(format!("xirr failed: {e}")))?;
        prop_assert!(out.uniqueness_verified);
        let (xn, _) = tvm::xnpv(&XnpvInput {
            rate: out.xirr,
            cash_flows: case.flows.clone(),
            valuation_date: None,
            day_count: Some(case.day_count),
            compounding: Some(case.compounding),
        })
        .unwrap();
        prop_assert_eq!(xn.xnpv, out.xnpv_at_xirr);
        let scale: Decimal = xn.flows.iter().map(|f| f.present_value.abs()).sum();
        let tol = scale * d(ROOT_RESIDUAL);
        prop_assert!(
            xn.xnpv.abs() <= tol,
            "XNPV(XIRR) = {} exceeds {}",
            xn.xnpv,
            tol
        );
        let h = d("0.000000001");
        prop_assert!(xnpv(out.xirr - h, &case) > Decimal::ZERO);
        prop_assert!(xnpv(out.xirr + h, &case) < Decimal::ZERO);
        Ok(())
    });
}

// ---------------------------------------------------------------- monotonicity

/// NPV is strictly decreasing in the rate for an outflow followed by inflows.
#[test]
fn npv_decreases_in_rate() {
    let strategy = (outflow_then_inflows(), moderate_rate(), moderate_rate());
    check(
        "npv_decreases_in_rate",
        256,
        0x3306,
        strategy,
        |(flows, a, b)| {
            prop_assume!(a != b);
            let (lo, hi) = (a.min(b), a.max(b));
            let (v_lo, v_hi) = (npv(lo, &flows), npv(hi, &flows));
            prop_assert!(
                v_lo > v_hi,
                "NPV({}) = {} is not above NPV({}) = {}",
                lo,
                v_lo,
                hi,
                v_hi
            );
            Ok(())
        },
    );
}

fn annuity_pv(payment: Decimal, rate: Decimal, periods: u32, timing: AnnuityTiming) -> Decimal {
    tvm::annuity(&AnnuityInput {
        payment,
        rate,
        periods,
        growth: None,
        timing,
    })
    .unwrap()
    .0
    .present_value
}

/// The present value of a level annuity with a positive payment is strictly decreasing in the
/// rate, except an annuity due of one payment, which is paid at t = 0 and equals the payment.
#[test]
fn annuity_decreases_in_rate() {
    let strategy = (payment(), two_rates_and_periods(360), timing());
    check(
        "annuity_decreases_in_rate",
        256,
        0x3307,
        strategy,
        |(p, (a, b, n), timing)| {
            prop_assume!(a != b);
            let (lo, hi) = (a.min(b), a.max(b));
            let (v_lo, v_hi) = (annuity_pv(p, lo, n, timing), annuity_pv(p, hi, n, timing));
            if timing == AnnuityTiming::Due && n == 1 {
                // The factor is (1 / (1 + r)) × (1 + r): one rounding from 1.
                prop_assert!(close_relative(v_lo, p, d("1e-27")), "{}", v_lo);
                prop_assert!(close_relative(v_hi, p, d("1e-27")), "{}", v_hi);
            } else {
                prop_assert!(
                    v_lo > v_hi,
                    "PV not decreasing: r {} and {} at n {}",
                    lo,
                    hi,
                    n
                );
            }
            Ok(())
        },
    );
}

/// The present value of a level annuity with a positive payment is strictly increasing in the
/// number of payments: the added payments are worth at least payment × 1e-6, far above the
/// precision.
#[test]
fn annuity_increases_in_periods() {
    let strategy = (payment(), rate_and_two_periods(420, 60), timing());
    check(
        "annuity_increases_in_periods",
        256,
        0x3308,
        strategy,
        |(p, (r, n, m), timing)| {
            let (v_n, v_m) = (annuity_pv(p, r, n, timing), annuity_pv(p, r, m, timing));
            prop_assert!(v_m > v_n, "PV not increasing: r {} at n {} and {}", r, n, m);
            Ok(())
        },
    );
}

/// For a non-negative rate the discount factor is in (0, 1], equal to 1 at t = 0 or r = 0,
/// and non-increasing in t; with a positive rate strictly decreasing. Horizons are kept where
/// (1 + r)^t ≤ 2^90 < 1e28 (t ≤ 89.5, and 90 for the next half period): beyond that the factor
/// underflows to 0 by design. The dated discount factor is in (0, 1] and non-increasing in t
/// under every compounding.
#[test]
fn discount_factor_bounds() {
    let strategy = (positive_rate(), 0u32..=179);
    check(
        "discount_factor_bounds",
        256,
        0x3309,
        strategy,
        |(r, half_periods)| {
            let t = Decimal::from(half_periods) / Decimal::TWO;
            let next = t + d("0.5");
            let df = tvm::discount_factor(r, t).unwrap();
            prop_assert!(
                df > Decimal::ZERO && df <= Decimal::ONE,
                "DF({}, {}) = {}",
                r,
                t,
                df
            );
            if t.is_zero() || r.is_zero() {
                prop_assert_eq!(df, Decimal::ONE);
            }
            let later = tvm::discount_factor(r, next).unwrap();
            if r.is_zero() {
                prop_assert_eq!(later, df);
            } else {
                prop_assert!(
                    later < df,
                    "DF not decreasing in t at r {}: {} then {}",
                    r,
                    df,
                    later
                );
            }
            // Dated: t / 2 years, so up to 45 years.
            for c in COMPOUNDINGS {
                let now = rates::discount_factor(r, c, t / Decimal::TWO).unwrap();
                let after = rates::discount_factor(r, c, next / Decimal::TWO).unwrap();
                prop_assert!(
                    now > Decimal::ZERO && now <= Decimal::ONE,
                    "{:?}: {}",
                    c,
                    now
                );
                prop_assert!(after <= now, "{:?} at r {}: {} then {}", c, r, now, after);
            }
            Ok(())
        },
    );
}

// ---------------------------------------------------------------- round trips

/// rates.convert from any compounding to any other and back returns the rate: within the AC3
/// bound, and within the stricter guard.
#[test]
fn convert_round_trip() {
    let strategy = (
        (-5_000i64..=10_000).prop_map(|m| dec(m, 4)),
        compounding(),
        compounding(),
    );
    check(
        "convert_round_trip",
        256,
        0x330a,
        strategy,
        |(r, from, to)| {
            let there = rates::convert(&ConvertInput { rate: r, from, to })
                .unwrap()
                .0;
            let back = rates::convert(&ConvertInput {
                rate: there.rate,
                from: to,
                to: from,
            })
            .unwrap()
            .0;
            let error = (back.rate - r).abs();
            prop_assert!(
                error <= d(CONVERT_ROUND_TRIP),
                "AC3: {} {:?} -> {} {:?} -> {}",
                r,
                from,
                there.rate,
                to,
                back.rate
            );
            prop_assert!(
                error <= d(CONVERT_ROUND_TRIP_STRICT),
                "{} {:?} -> {} {:?} -> {} (error {})",
                r,
                from,
                there.rate,
                to,
                back.rate,
                error
            );
            Ok(())
        },
    );
}

/// rates.real_nominal to_real then to_nominal with the same inflation returns the rate within
/// 1e-20 (AC3), for rate and inflation in (-1, 1] (issue #176).
#[test]
fn fisher_round_trip() {
    let unit = || (-999_999i64..=1_000_000).prop_map(|m| dec(m, 6));
    check(
        "fisher_round_trip",
        256,
        0x330e,
        (unit(), unit()),
        |(rate, inflation)| {
            let real = rates::real_nominal(&RealNominalInput {
                rate,
                inflation,
                direction: FisherDirection::ToReal,
            })
            .unwrap()
            .0
            .rate;
            let back = rates::real_nominal(&RealNominalInput {
                rate: real,
                inflation,
                direction: FisherDirection::ToNominal,
            })
            .unwrap()
            .0
            .rate;
            prop_assert!(
                (back - rate).abs() <= d(FISHER_ROUND_TRIP),
                "AC3: {} with inflation {} -> real {} -> nominal {}",
                rate,
                inflation,
                real,
                back
            );
            Ok(())
        },
    );
}

/// loans.instalment then loans.number_of_instalments returns the number of instalments, with a
/// final instalment equal to the instalment within the engine's balance tolerance (1e-20 ×
/// principal, documented in the method), at positive, zero, tiny and small negative periodic
/// rates (SPEC-0009).
#[test]
fn instalment_round_trip() {
    let rate = prop_oneof![
        4 => (1i64..=500).prop_map(|m| dec(m, 4)),
        1 => (-50i64..=-1).prop_map(|m| dec(m, 4)),
        1 => (-1_000i64..=1_000).prop_map(|m| dec(m, 12)),
    ];
    let rate_and_n = rate.prop_flat_map(|i| (Just(i), 1..=well_conditioned_periods(i, 600)));
    let strategy = (
        (100_000i64..=1_000_000_000).prop_map(|m| dec(m, 2)),
        rate_and_n,
        timing(),
    );
    check(
        "instalment_round_trip",
        256,
        0x330b,
        strategy,
        |(principal, (i, n), timing)| {
            let (a, _) = loans::instalment(&InstalmentInput {
                principal,
                rate: None,
                compounding: None,
                payment_frequency: None,
                periodic_rate: Some(i),
                number_of_instalments: n,
                timing,
                balloon_amount: None,
                rounding: None,
            })
            .unwrap();
            let (back, _) = loans::number_of_instalments(&NumberOfInstalmentsInput {
                principal,
                rate: None,
                compounding: None,
                payment_frequency: None,
                periodic_rate: Some(i),
                instalment: a.instalment,
                timing,
            })
            .map_err(|e| TestCaseError::fail(format!("number_of_instalments failed: {e}")))?;
            prop_assert_eq!(
                back.number_of_instalments,
                n,
                "i {} instalment {}",
                i,
                a.instalment
            );
            let balance_tol = principal * d("1e-20");
            prop_assert!(
                (back.final_instalment - a.instalment).abs() <= balance_tol,
                "final {} vs instalment {}",
                back.final_instalment,
                a.instalment
            );
            Ok(())
        },
    );
}

/// Value at t = n of `pv` and of n payments, built period by period: ordinary
/// B_k = B_(k−1) (1 + r) + A, due B_k = (B_(k−1) + A)(1 + r), B_0 = pv. Also returns the sum of
/// the magnitudes of the accumulated terms, the size against which the rounding is measured.
fn accumulate(
    pv: Decimal,
    a: Decimal,
    r: Decimal,
    n: u32,
    timing: AnnuityTiming,
) -> (Decimal, Decimal) {
    let one_r = Decimal::ONE + r;
    let (mut b, mut size) = (pv, pv.abs());
    for _ in 0..n {
        (b, size) = match timing {
            AnnuityTiming::Ordinary => (b * one_r + a, size * one_r + a.abs()),
            AnnuityTiming::Due => ((b + a) * one_r, (size + a.abs()) * one_r),
        };
    }
    (b, size)
}

/// Present value at t = 0 of n payments, discounted period by period from the last one:
/// ordinary S_k = (S_(k+1) + A) / (1 + r), due the same with the first payment undiscounted.
fn discount_payments(a: Decimal, r: Decimal, n: u32, timing: AnnuityTiming) -> Decimal {
    let one_r = Decimal::ONE + r;
    let mut s = Decimal::ZERO;
    for _ in 0..n {
        s = (s + a) / one_r;
    }
    match timing {
        AnnuityTiming::Ordinary => s,
        AnnuityTiming::Due => s * one_r,
    }
}

/// tvm.future_value and tvm.annuity against explicit sums built in the test by repeated
/// multiplication and division, ordinary and due (SPEC-0009 future value, SPEC-0002 R11).
#[test]
fn future_and_present_value_match_explicit_sums() {
    let strategy = (
        (-100_000_000i64..=100_000_000).prop_map(|m| dec(m, 2)),
        payment(),
        rate_and_periods(600),
        timing(),
    );
    check(
        "future_and_present_value_match_explicit_sums",
        256,
        0x330c,
        strategy,
        |(amount, pmt, (r, n), timing)| {
            let tol = closed_form_tolerance(r, n);
            let fv = tvm::future_value(&FutureValueInput {
                present_value: Some(amount),
                payment: Some(pmt),
                rate: r,
                periods: n,
                timing,
            })
            .unwrap()
            .0
            .future_value;
            let (expected, size) = accumulate(amount, pmt, r, n, timing);
            prop_assert!(
                close_scaled(fv, expected, tol, size),
                "future_value {} vs explicit {}",
                fv,
                expected
            );

            let ann = tvm::annuity(&AnnuityInput {
                payment: pmt,
                rate: r,
                periods: n,
                growth: None,
                timing,
            })
            .unwrap()
            .0;
            let (fv_payments, size) = accumulate(Decimal::ZERO, pmt, r, n, timing);
            // The sample stays within the decimal range: the future value is computed.
            let ann_fv = ann
                .future_value
                .expect("the future value fits the decimal range");
            prop_assert!(
                close_scaled(ann_fv, fv_payments, tol, size),
                "annuity future value {} vs explicit {}",
                ann_fv,
                fv_payments
            );
            let pv_payments = discount_payments(pmt, r, n, timing);
            prop_assert!(
                close_scaled(ann.present_value, pv_payments, tol, pv_payments),
                "annuity present value {} vs explicit {}",
                ann.present_value,
                pv_payments
            );
            Ok(())
        },
    );
}

// ---------------------------------------------------------------- determinism through the registry

/// A method input as (key, value) pairs, in the order they are written.
type Pairs = Vec<(String, Value)>;

fn text(v: Decimal) -> Value {
    Value::String(v.to_string())
}

fn enum_value<T: serde::Serialize>(v: T) -> Value {
    serde_json::to_value(v).unwrap()
}

/// A method id and its input as (key, value) pairs, decimals written as JSON strings, for six
/// methods across the themes.
fn registry_case() -> impl Strategy<Value = (&'static str, Pairs)> {
    let npv = (rate(), conventional_flows()).prop_map(|(r, f)| {
        let cf = f.into_iter().map(text).collect();
        (
            "tvm.npv",
            vec![
                ("rate".into(), text(r)),
                ("cash_flows".into(), Value::Array(cf)),
            ],
        )
    });
    let irr = conventional_flows().prop_map(|f| {
        let cf = f.into_iter().map(text).collect();
        (
            "tvm.irr",
            vec![
                ("cash_flows".into(), Value::Array(cf)),
                ("guess".into(), text(d("0.1"))),
            ],
        )
    });
    let convert = ((-5_000i64..=10_000), compounding(), compounding()).prop_map(|(m, from, to)| {
        (
            "rates.convert",
            vec![
                ("rate".into(), text(dec(m, 4))),
                ("from".into(), enum_value(from)),
                ("to".into(), enum_value(to)),
            ],
        )
    });
    let annuity = (rate_and_periods(360), timing()).prop_map(|((r, n), t)| {
        (
            "tvm.annuity",
            vec![
                ("payment".into(), text(d("1000"))),
                ("rate".into(), text(r)),
                ("periods".into(), Value::from(n)),
                ("growth".into(), text(d("0.01"))),
                ("timing".into(), enum_value(t)),
            ],
        )
    });
    let instalment = (
        (100_000i64..=1_000_000_000),
        (1i64..=500),
        1u32..=240,
        timing(),
    )
        .prop_map(|(p, i, n, t)| {
            (
                "loans.instalment",
                vec![
                    ("principal".into(), text(dec(p, 2))),
                    ("periodic_rate".into(), text(dec(i, 4))),
                    ("number_of_instalments".into(), Value::from(n)),
                    ("timing".into(), enum_value(t)),
                ],
            )
        });
    let xnpv = (dated_case(), rate()).prop_map(|(c, r)| {
        let flows = c
            .flows
            .iter()
            .map(|f| {
                let mut o = Map::new();
                o.insert("date".into(), Value::String(f.date.to_string()));
                o.insert("amount".into(), text(f.amount));
                Value::Object(o)
            })
            .collect();
        (
            "tvm.xnpv",
            vec![
                ("rate".into(), text(r)),
                ("cash_flows".into(), Value::Array(flows)),
                ("day_count".into(), enum_value(c.day_count)),
                ("compounding".into(), enum_value(c.compounding)),
            ],
        )
    });
    prop_oneof![npv, irr, convert, annuity, instalment, xnpv]
}

/// The same value with every decimal string written as a JSON number instead (dates and
/// enumeration names do not parse as decimals and stay strings).
fn as_numbers(v: &Value) -> Value {
    match v {
        Value::String(s) if Decimal::from_str(s).is_ok() => serde_json::from_str(s).unwrap(),
        Value::Array(a) => Value::Array(a.iter().map(as_numbers).collect()),
        Value::Object(o) => {
            Value::Object(o.iter().map(|(k, v)| (k.clone(), as_numbers(v))).collect())
        }
        other => other.clone(),
    }
}

fn to_json(pairs: &[(String, Value)]) -> String {
    let mut o = Map::new();
    for (k, v) in pairs {
        o.insert(k.clone(), v.clone());
    }
    Value::Object(o).to_string()
}

/// The whole envelope (value, explain, meta) as text, or the error code and message.
fn run_text(id: &str, input: &str) -> String {
    match fairmark_core::run(id, input) {
        Ok(v) => serde_json::to_string(&v).unwrap(),
        Err(e) => format!("{}: {e}", e.code()),
    }
}

/// `meta.input_hash` of an envelope given as text, if the run succeeded.
fn input_hash(envelope: &str) -> Option<String> {
    let v: Value = serde_json::from_str(envelope).ok()?;
    v["meta"]["input_hash"].as_str().map(str::to_owned)
}

/// Determinism through the registry, in-process: the same input twice gives byte-identical
/// envelopes (value, explain and meta), and so does the same input with its keys in another
/// order or with its decimals written as JSON numbers instead of strings; `meta.input_hash`
/// is a 64-digit hexadecimal SHA-256 that depends on none of these. Bit-identical results
/// across platforms rest on the golden suite, which runs on every platform in CI.
#[test]
fn registry_is_deterministic() {
    let strategy = registry_case().prop_flat_map(|(id, pairs)| {
        let shuffled = Just(pairs.clone()).prop_shuffle();
        (Just(id), Just(pairs), shuffled)
    });
    check(
        "registry_is_deterministic",
        128,
        0x330d,
        strategy,
        |(id, pairs, shuffled)| {
            let input = to_json(&pairs);
            let first = run_text(id, &input);
            let second = run_text(id, &input);
            prop_assert_eq!(&first, &second, "two runs of {} differ", id);
            let reordered = run_text(id, &to_json(&shuffled));
            prop_assert_eq!(&first, &reordered, "key order changed the result of {}", id);
            let numbers: Pairs = pairs
                .iter()
                .map(|(k, v)| (k.clone(), as_numbers(v)))
                .collect();
            prop_assert_ne!(to_json(&numbers), input.clone());
            let as_numbers = run_text(id, &to_json(&numbers));
            prop_assert_eq!(
                &first,
                &as_numbers,
                "JSON numbers changed the result of {}",
                id
            );
            if let Some(hash) = input_hash(&first) {
                prop_assert_eq!(hash.len(), 64);
                prop_assert!(hash.bytes().all(|b| b.is_ascii_hexdigit()));
                prop_assert_eq!(input_hash(&reordered), Some(hash.clone()));
                prop_assert_eq!(input_hash(&as_numbers), Some(hash));
            }
            Ok(())
        },
    );
}

// ---------------------------------------------------------------- schedules (SPEC-0010)

/// The date `k × p` months after `start`, written out independently of the engine: the month
/// is counted from the start date, the day is the last day of the month when the start is a
/// month end, otherwise the start day clamped to the length of the month (SPEC-0010 R2).
fn months_after(start: Date, months: u32) -> Date {
    let length = |y: i32, m: u32| match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    let month_end = start.day() == length(start.year(), start.month());
    let total = start.year() * 12 + start.month() as i32 - 1 + months as i32;
    let (y, m) = (total / 12, (total % 12) as u32 + 1);
    let day = if month_end {
        length(y, m)
    } else {
        start.day().min(length(y, m))
    };
    Date::new(y, m, day).unwrap()
}

/// A start date from 1900 to 2150, a period length (one of the six names, or 1 to 36 months)
/// and a number of periods that keeps the schedule within 2199.
fn schedule_case() -> impl Strategy<Value = (Date, Option<Frequency>, u32, u32)> {
    let length = prop_oneof![
        prop::sample::select(Frequency::ALL.to_vec()).prop_map(|f| (Some(f), f.months())),
        (1u32..=36).prop_map(|m| (None, m)),
    ];
    ((1900i32..=2150, 1u32..=12, 1u32..=31), length, 1u32..=16).prop_map(
        |((y, m, day), (frequency, months), n)| {
            let day = day.min(match m {
                2 if Date::new(y, 2, 29).is_ok() => 29,
                2 => 28,
                4 | 6 | 9 | 11 => 30,
                _ => 31,
            });
            (Date::new(y, m, day).unwrap(), frequency, months, n)
        },
    )
}

/// SPEC-0010 AC2: n contiguous periods [start, end) from the start date, strictly increasing,
/// every date generated from the start date (no drift), and a named frequency equal, bit for
/// bit, to `period_months` of its tenor.
#[test]
fn schedules_are_contiguous_and_do_not_drift() {
    check(
        "schedules_are_contiguous_and_do_not_drift",
        512,
        0x3310,
        schedule_case(),
        |(start, frequency, months, n)| {
            let input = |frequency: Option<Frequency>, period_months: Option<u32>| ScheduleInput {
                start_date: start,
                frequency,
                period_months,
                number_of_periods: n,
                day_count: Some(DayCount::ActActIsda),
            };
            let given = match frequency {
                Some(f) => input(Some(f), None),
                None => input(None, Some(months)),
            };
            let (out, _) = dates::schedule(&given)
                .map_err(|e| TestCaseError::fail(format!("schedule failed: {e}")))?;
            let n = n as usize;
            prop_assert_eq!(out.start_dates.len(), n);
            prop_assert_eq!(out.end_dates.len(), n);
            prop_assert_eq!(out.start_dates[0], start);
            for k in 0..n {
                prop_assert!(out.start_dates[k] < out.end_dates[k]);
                prop_assert_eq!(
                    out.end_dates[k],
                    months_after(start, (k as u32 + 1) * months)
                );
                if k + 1 < n {
                    prop_assert_eq!(out.end_dates[k], out.start_dates[k + 1]);
                }
            }
            prop_assert_eq!(out.months_per_period, months);
            prop_assert_eq!(
                out.periods_per_year,
                (12 % months == 0).then_some(12 / months)
            );
            if let Some(f) = frequency {
                let (by_months, _) = dates::schedule(&input(None, Some(f.months())))
                    .map_err(|e| TestCaseError::fail(format!("schedule failed: {e}")))?;
                prop_assert_eq!(
                    serde_json::to_string(&out).unwrap(),
                    serde_json::to_string(&by_months).unwrap()
                );
            }
            Ok(())
        },
    );
}

// ---------------------------------------------------------------- series (SPEC-0010)

fn project(input: Value) -> Result<series::ProjectOutput, FairmarkError> {
    series::project(&serde_json::from_value(input).unwrap()).map(|(out, _)| out)
}

/// A base value, a growth rate, a second rate for a linear rule, a base period and a number of
/// periods.
fn series_case() -> impl Strategy<Value = (Decimal, Decimal, Decimal, bool, u32)> {
    (
        -1_000_000_000i64..=1_000_000_000,
        -5_000i64..=5_000,
        -5_000i64..=5_000,
        any::<bool>(),
        1u32..=40,
    )
        .prop_map(|(base, g, h, period_0, n)| (dec(base, 2), dec(g, 4), dec(h, 4), period_0, n))
}

/// SPEC-0010 AC11: `constant` g equals `per_period` with g repeated, bit for bit; `linear` with
/// equal ends equals `constant`; under `period_0` the values equal the flows of the
/// `constant_growth` and `linear_decline` stages of `dcf.fcff` with the same base flow.
#[test]
fn series_rules_agree_with_each_other_and_with_dcf_stages() {
    check(
        "series_rules_agree_with_each_other_and_with_dcf_stages",
        128,
        0x3311,
        series_case(),
        |(base, g, h, period_0, n)| {
            let base_period = if period_0 { "period_0" } else { "period_1" };
            let steps = if period_0 { n } else { n - 1 };
            let with = |growth: Value| {
                project(serde_json::json!({
                    "base_value": base.to_string(), "base_period": base_period,
                    "growth": growth, "timeline": {"periods": {"number_of_periods": n}}}))
                .map(|o| serde_json::to_string(&o.values).unwrap())
                .map_err(|e| TestCaseError::fail(format!("project failed: {e}")))
            };
            let constant = with(serde_json::json!({"constant": {"growth": g.to_string()}}))?;
            let repeated = with(serde_json::json!({"per_period": {
                "growth_rates": vec![g.to_string(); steps as usize]}}))?;
            prop_assert_eq!(&constant, &repeated);
            let flat = with(serde_json::json!({"linear": {
                "from_growth": g.to_string(), "to_growth": g.to_string()}}))?;
            prop_assert_eq!(&constant, &flat);

            if period_0 {
                let linear = with(serde_json::json!({"linear": {
                    "from_growth": g.to_string(), "to_growth": h.to_string()}}))?;
                for (projection, values) in [
                    (
                        serde_json::json!({"periods": n, "projection": "constant_growth",
                                           "growth": g.to_string()}),
                        &constant,
                    ),
                    (
                        serde_json::json!({"periods": n, "projection": "linear_decline",
                                           "from_growth": g.to_string(),
                                           "to_growth": h.to_string()}),
                        &linear,
                    ),
                ] {
                    let dcf = fairmark_core::run(
                        "dcf.fcff",
                        &serde_json::json!({
                            "stages": [projection], "base_flow": base.to_string(),
                            "cash_flow_terms": "nominal", "discount_rate_terms": "nominal",
                            "wacc": "0.50", "timing": "end_of_period",
                            "terminal": {"tv.gordon": {"growth": "0",
                                                       "first_flow": "last_flow_grown"}},
                            "net_financial_position": {"gross_debt": 0, "cash": 0}})
                        .to_string(),
                    );
                    let dcf = dcf.map_err(|e| TestCaseError::fail(format!("dcf.fcff: {e}")))?;
                    let flows: Vec<Value> = dcf["value"]["periods"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|p| p["flow"].clone())
                        .collect();
                    let ours: Vec<Value> = serde_json::from_str(values).unwrap();
                    // The same numbers: `run` writes each flow in canonical text (ADR 0019
                    // C6), the typed function returns the scale its last operation left.
                    let numbers = |values: &[Value]| -> Vec<Decimal> {
                        values
                            .iter()
                            .map(|v| Decimal::from_str(v.as_str().unwrap()).unwrap())
                            .collect()
                    };
                    prop_assert_eq!(numbers(&ours), numbers(&flows));
                }
            }
            Ok(())
        },
    );
}

// ---------------------------------------------------------------- SPEC-0015: present values

/// The explain step labelled `label`, which must exist once.
fn step<'a>(
    ex: &'a fairmark_core::explain::Explain,
    label: &str,
) -> Result<&'a fairmark_core::explain::Step, TestCaseError> {
    let mut found = ex.steps.iter().filter(|s| s.label == label);
    match (found.next(), found.next()) {
        (Some(step), None) => Ok(step),
        _ => Err(TestCaseError::fail(format!(
            "not exactly one step {label:?}"
        ))),
    }
}

/// The canonical text of a decimal (ADR 0019 C1), written here by hand from the text of the
/// `Decimal` and not with the formatter of the core, so that a defect of the one definition
/// cannot hide itself: no trailing zero in the fraction, no point for a whole number, and
/// zero without a sign.
fn canonical(value: Decimal) -> String {
    let text = value.to_string();
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    };
    if text == "-0" {
        "0".to_owned()
    } else {
        text
    }
}

/// The canonical text drops the trailing zeros of a value read with places, and the sign of
/// a zero.
#[test]
fn canonical_text_of_the_tests_follows_adr_0019() {
    for (value, text) in [
        ("1000.00", "1000"),
        ("0.0000", "0"),
        ("-0.0000", "0"),
        ("0.0500", "0.05"),
        ("-12.30", "-12.3"),
        ("100", "100"),
        ("0.000000000001", "0.000000000001"),
    ] {
        assert_eq!(
            canonical(Decimal::from_str(value).unwrap()),
            text,
            "{value}"
        );
    }
}

/// SPEC-0015 R9: the step shows `amount` divided by its compounding factor, and its value is
/// the present value the method returns. Every decimal of the formula is in canonical text
/// (ADR 0019 C6).
fn division_step(
    ex: &fairmark_core::explain::Explain,
    label: &str,
    amount: Decimal,
    present_value: Decimal,
) -> TestCaseResult {
    let step = step(ex, label)?;
    prop_assert!(
        step.formula
            .starts_with(&format!("{} / ", canonical(amount))),
        "{}: {:?} does not divide the amount {}",
        label,
        step.formula,
        canonical(amount)
    );
    prop_assert_eq!(step.value, present_value, "{}", label);
    Ok(())
}

/// SPEC-0015 R9, AC11: the explain of `tvm.npv` shows each present value as the division
/// performed, `CF / (1 + r)^t` with the numbers substituted in canonical text (ADR 0019 C6):
/// a rate drawn as `0.0000` reads `0`, a flow of `12.30` reads `12.3`.
#[test]
fn ac11_npv_steps_show_the_division() {
    check(
        "ac11_npv_steps_show_the_division",
        64,
        0x0015_1101,
        (rate(), conventional_flows()),
        |(r, flows)| {
            let (out, ex) = tvm::npv(&NpvInput {
                rate: r,
                cash_flows: flows.clone(),
            })
            .map_err(|e| TestCaseError::fail(format!("npv failed: {e}")))?;
            for (t, cf) in flows.iter().enumerate() {
                let label = format!("Present value, t = {t}");
                division_step(&ex, &label, *cf, out.present_values[t])?;
                let formula = &step(&ex, &label)?.formula;
                prop_assert_eq!(
                    formula,
                    &format!("{} / (1 + {})^{t}", canonical(*cf), canonical(r))
                );
            }
            Ok(())
        },
    );
}

fn period_timing() -> impl Strategy<Value = PeriodTiming> {
    prop_oneof![
        Just(PeriodTiming::EndOfPeriod),
        Just(PeriodTiming::MidPeriod),
        Just(PeriodTiming::BeginningOfPeriod),
    ]
}

/// SPEC-0015 R9, AC11: the explain of `tvm.present_value` shows each present value as the
/// flow divided by its compounding factor, for one rate and for a rate per period, at every
/// timing.
#[test]
fn ac11_present_value_steps_show_the_division() {
    let rates_and_flows = prop::collection::vec((1i64..=2_500, -1_000_000i64..=1_000_000), 1..=12);
    check(
        "ac11_present_value_steps_show_the_division",
        64,
        0x0015_1102,
        (rates_and_flows, period_timing(), any::<bool>()),
        |(pairs, timing, flat)| {
            let flows: Vec<Decimal> = pairs.iter().map(|(_, cf)| dec(*cf, 2)).collect();
            let rates: Vec<Decimal> = pairs
                .iter()
                .map(|(r, _)| dec(if flat { pairs[0].0 } else { *r }, 4))
                .collect();
            let (out, ex) = tvm::present_value(&PresentValueInput {
                cash_flows: flows.clone(),
                rate: flat.then_some(rates[0]),
                period_rates: (!flat).then(|| rates.clone()),
                timing,
            })
            .map_err(|e| TestCaseError::fail(format!("present value failed: {e}")))?;
            for (k, cf) in flows.iter().enumerate() {
                let label = format!("Period {}: present value", k + 1);
                division_step(&ex, &label, *cf, out.present_values[k])?;
            }
            Ok(())
        },
    );
}

/// SPEC-0015 R9, AC11: the explain of `tvm.xnpv` shows each present value as the amount
/// divided by its compounding factor, for every compounding and day count.
#[test]
fn ac11_xnpv_steps_show_the_division() {
    check(
        "ac11_xnpv_steps_show_the_division",
        64,
        0x0015_1103,
        (dated_case(), 1i64..=3_000),
        |(case, r)| {
            let r = dec(r, 4);
            let (out, ex) = tvm::xnpv(&XnpvInput {
                rate: r,
                cash_flows: case.flows.clone(),
                valuation_date: None,
                day_count: Some(case.day_count),
                compounding: Some(case.compounding),
            })
            .map_err(|e| TestCaseError::fail(format!("xnpv failed: {e}")))?;
            let mut seen = std::collections::BTreeSet::new();
            for (flow, value) in case.flows.iter().zip(&out.flows) {
                // Two flows on one date share a label: the first is checked.
                if !seen.insert(flow.date.to_string()) {
                    continue;
                }
                let label = format!("Present value, {}", flow.date);
                let first = ex.steps.iter().find(|s| s.label == label);
                let first = first.ok_or_else(|| TestCaseError::fail(format!("no step {label}")))?;
                prop_assert!(
                    first
                        .formula
                        .starts_with(&format!("{} / ", canonical(flow.amount))),
                    "{}: {:?} does not divide the amount",
                    label,
                    first.formula
                );
                prop_assert!(first.formula.contains(&canonical(r)), "{:?}", first.formula);
                prop_assert_eq!(first.value, value.present_value);
            }
            Ok(())
        },
    );
}

/// The value cases of a golden folder: (file name, input).
fn golden_inputs(method: &str) -> Vec<(String, Value)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden")
        .join(method);
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    paths
        .into_iter()
        .filter_map(|path| {
            let case: Value =
                serde_norway::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            case.get("expect_error")
                .is_none()
                .then(|| (name, case["input"].clone()))
        })
        .collect()
}

/// The decimal at `pointer` of a result: compared as a number, never as text.
fn decimal_at(result: &Value, pointer: &str) -> Decimal {
    let text = result
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("{pointer} missing in {result}"));
    Decimal::from_str(text)
        .or_else(|_| Decimal::from_scientific(text))
        .unwrap_or_else(|_| panic!("{pointer}: {text} is not a decimal"))
}

/// SPEC-0015 R10, AC12: over the golden inputs of `tvm.irr`, `npv_at_irr` equals the `npv`
/// of `tvm.npv` at the returned rate, exactly: the solver and the method evaluate one
/// function.
#[test]
fn ac12_npv_at_irr_equals_npv_at_the_returned_rate_on_the_golden_inputs() {
    let cases = golden_inputs("tvm.irr");
    assert!(
        cases.len() >= 2,
        "the golden cases of tvm.irr were not found"
    );
    for (name, input) in cases {
        let solved = fairmark_core::run("tvm.irr", &input.to_string()).unwrap();
        let again = fairmark_core::run(
            "tvm.npv",
            &serde_json::json!({
                "rate": solved["value"]["irr"], "cash_flows": input["cash_flows"]
            })
            .to_string(),
        )
        .unwrap();
        assert_eq!(
            decimal_at(&solved, "/value/npv_at_irr"),
            decimal_at(&again, "/value/npv"),
            "{name}"
        );
    }
}

/// SPEC-0015 R10, AC12: over the golden inputs of `tvm.xirr`, `xnpv_at_xirr` equals the
/// `xnpv` of `tvm.xnpv` at the returned rate with the same flows, day count and compounding,
/// exactly.
#[test]
fn ac12_xnpv_at_xirr_equals_xnpv_at_the_returned_rate_on_the_golden_inputs() {
    let cases = golden_inputs("tvm.xirr");
    assert!(
        cases.len() >= 3,
        "the golden cases of tvm.xirr were not found"
    );
    for (name, input) in cases {
        let solved = fairmark_core::run("tvm.xirr", &input.to_string()).unwrap();
        let mut dated = Map::new();
        dated.insert("rate".to_owned(), solved["value"]["xirr"].clone());
        for field in ["cash_flows", "day_count", "compounding"] {
            if let Some(given) = input.get(field) {
                dated.insert(field.to_owned(), given.clone());
            }
        }
        let again = fairmark_core::run("tvm.xnpv", &Value::Object(dated).to_string()).unwrap();
        assert_eq!(
            decimal_at(&solved, "/value/xnpv_at_xirr"),
            decimal_at(&again, "/value/xnpv"),
            "{name}"
        );
    }
}

/// SPEC-0015 R7, AC9 (issue #302 item 1): a present value below the decimal precision is 0,
/// its limit, with an explain step that says so, for continuous compounding as for annual
/// compounding on the same dates; never `FM-E008`. With a rate of 10, the flow of 2199 is
/// worth 1000 / e^2992 (continuous) or 1000 / 11^299.2 (annual) at 1900-01-01: both are far
/// below 10^-28.
#[test]
fn ac9_a_present_value_below_the_precision_is_zero_with_an_explain_step() {
    for compounding in ["continuous", "annual"] {
        let input = serde_json::json!({
            "rate": "10", "compounding": compounding,
            "cash_flows": [
                {"date": "1900-01-01", "amount": "-1000"},
                {"date": "1901-01-01", "amount": "1000"},
                {"date": "2199-01-01", "amount": "1000"}
            ]
        });
        let out = fairmark_core::run("tvm.xnpv", &input.to_string())
            .unwrap_or_else(|e| panic!("{compounding}: {} {e}", e.code()));
        assert_eq!(
            decimal_at(&out, "/value/flows/2/present_value"),
            Decimal::ZERO,
            "{compounding}"
        );
        let steps = out["explain"]["steps"].as_array().unwrap();
        let said = steps.iter().any(|s| {
            let label = s["label"].as_str().unwrap();
            let formula = s["formula"].as_str().unwrap();
            label.contains("2199-01-01")
                && (label.contains("below the decimal precision")
                    || formula.contains("below the decimal precision"))
        });
        assert!(
            said,
            "{compounding}: no step of the flow of 2199-01-01 says that its present value is \
             below the decimal precision: {steps:#?}"
        );
        // The flow of 1901 is not below the precision: no such step for it.
        assert!(
            !steps.iter().any(|s| {
                s["label"].as_str().unwrap().contains("1901-01-01")
                    && (s["label"]
                        .as_str()
                        .unwrap()
                        .contains("below the decimal precision")
                        || s["formula"]
                            .as_str()
                            .unwrap()
                            .contains("below the decimal precision"))
            }),
            "{compounding}: the flow of 1901-01-01 is reported below the precision"
        );
    }
}

// ---------------------------------------------------------------- closure of a schedule

/// A value as an exact integer of units of 10^-28, so that the reported principal portions are
/// summed without any rounding. The generated principals are at most 10^9 and no principal
/// portion exceeds the principal, so every value and every partial sum stays below 10^37 units,
/// within an `i128`.
fn units_of_1e_28(x: Decimal) -> i128 {
    i128::from_str(&x.mantissa().to_string()).unwrap() * 10i128.pow(28 - x.scale())
}

/// True when `value` is within 10^-26 of `principal` in relative terms, both in units of
/// 10^-28: `|value − principal| × 10^26 ≤ principal`, in exact integers.
fn within_ac14(value: i128, principal: i128) -> bool {
    (value - principal)
        .abs()
        .checked_mul(10i128.pow(26))
        .is_some_and(|scaled| scaled <= principal)
}

/// SPEC-0009 AC14, the closure of a schedule (decision D28 of SPEC-0015). For French, fixed
/// amortisation and bullet schedules, with and without grace periods, balloon amount and
/// rounding, on 512 seeded loans:
/// - the closing balance of the last row is exactly 0: the last period repays the opening
///   balance, by construction;
/// - the reported principal portions, summed exactly (as integers of 10^-28, no rounding), and
///   `totals.principal` equal the principal to the last of the engine's 28 significant
///   digits, read as in `schedule_properties_hold_on_a_grid` (`loans.rs`): within 10^-26 of
///   the principal.
///
/// The sum is not exact in general, by one rounding only since version 5 (SPEC-0009 R35): each
/// closing balance is P − Σ principal portions so far, exact and rounded once, so the
/// portions telescope and only the last one, the last opening balance, carries a rounding.
/// Version 4 rounded each balance from the one before it, and no row repaid that residual.
/// Measured on this sample and asserted (code review T19, S4: the figures of
/// `loans-amortisation-schedule.md`): at most 2.2 × 10^-27 of the principal, in 118 of the 512
/// loans a difference other than zero (246 in version 4).
#[test]
fn schedule_principal_portions_sum_to_the_principal() {
    use fairmark_core::loans::{
        AmortisationScheduleInput, AmortisationType, RoundingMode, ScheduleRounding,
    };
    let kind = prop_oneof![
        Just(AmortisationType::French),
        Just(AmortisationType::FixedAmortisationSchedule),
        Just(AmortisationType::Bullet),
    ];
    let rounding = prop_oneof![
        2 => Just(None),
        1 => (0u32..=6, prop_oneof![Just(RoundingMode::HalfUp), Just(RoundingMode::HalfEven)])
            .prop_map(|(decimal_places, mode)| Some(ScheduleRounding {
                decimal_places,
                mode: Some(mode),
                applies_to: None,
            })),
    ];
    let strategy = (
        kind,
        (100i64..=1_000_000_000, 0u32..=2).prop_map(|(m, s)| dec(m, s)),
        prop_oneof![
            4 => (0i64..=300).prop_map(|m| dec(m, 4)),
            1 => (-200i64..=-1).prop_map(|m| dec(m, 4)),
            1 => (1i64..=99_999_999).prop_map(|m| dec(m, 9)),
        ],
        1u32..=120,
        0u32..=100,
        prop_oneof![Just(None), (1i64..=99).prop_map(Some)],
        rounding,
    );
    // Loans whose sum differs from the principal, and loans whose difference exceeds
    // 2.2 × 10^-27 of the principal.
    let (differing, above_measured) = (AtomicU32::new(0), AtomicU32::new(0));
    let stats = check(
        "schedule_principal_portions_sum_to_the_principal",
        512,
        0x0d28,
        strategy,
        |(kind, principal, i, n, grace_draw, balloon_percent, rounding)| {
            let bullet = kind == AmortisationType::Bullet;
            let grace = (!bullet && grace_draw % 3 == 0).then_some(grace_draw % n);
            let balloon = if bullet {
                None
            } else {
                balloon_percent.map(|p| (principal * Decimal::new(p, 2)).round_dp(2))
            };
            let input = AmortisationScheduleInput {
                principal,
                rate: None,
                compounding: None,
                payment_frequency: None,
                periodic_rate: Some(i),
                number_of_instalments: n,
                timing: AnnuityTiming::Ordinary,
                amortisation_type: kind,
                principal_grace_periods: grace,
                balloon_amount: balloon,
                rounding,
            };
            let output = match loans::amortisation_schedule(&input) {
                Ok((output, _)) => output,
                // A rounding too coarse for the loan is refused, never closed by a guess.
                Err(e) if matches!(e.kind(), FairmarkError::RoundingTooCoarse(_)) => {
                    return Err(TestCaseError::reject("rounding too coarse"))
                }
                Err(e) => panic!("{input:?}: {e}"),
            };
            let last = output.rows.last().unwrap();
            prop_assert_eq!(last.outstanding_balance, Decimal::ZERO, "{:?}", input);
            let exact = output
                .rows
                .iter()
                .try_fold(0i128, |s, r| {
                    s.checked_add(units_of_1e_28(r.principal_portion))
                })
                .unwrap();
            let p = units_of_1e_28(principal);
            if exact != p {
                differing.fetch_add(1, Ordering::Relaxed);
            }
            // |exact − p| × 10^28 ≤ 22 p, in exact unsigned integers: 22 p < 2.3 × 10^38 fits a
            // `u128`, and a product that does not fit exceeds it.
            let within_measured = (exact - p)
                .unsigned_abs()
                .checked_mul(10u128.pow(28))
                .is_some_and(|scaled| scaled <= 22 * p.unsigned_abs());
            if !within_measured {
                above_measured.fetch_add(1, Ordering::Relaxed);
            }
            prop_assert!(
                within_ac14(exact, p),
                "exact sum of the principal portions {} units of 10^-28 from the principal: {:?}",
                exact - p,
                input
            );
            prop_assert!(
                within_ac14(units_of_1e_28(output.totals.principal), p),
                "totals.principal {}: {:?}",
                output.totals.principal,
                input
            );
            Ok(())
        },
    );
    let (differing, above_measured) = (differing.into_inner(), above_measured.into_inner());
    assert_eq!(stats.passed, 512, "{stats:?}");
    assert_eq!(
        differing, 118,
        "loans whose principal portions do not sum to the principal"
    );
    assert_eq!(
        above_measured, 0,
        "loans beyond 2.2 × 10^-27 of the principal"
    );
}

// ---------------------------------------------------------------- statements.cash_flows

/// The synthetic company of SPEC-0011 AC1 (`tests/golden/statements.cash_flows/`).
fn cash_flows_company() -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden/statements.cash_flows/synthetic-ordinary.yaml");
    let case: Value = serde_norway::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    case["input"].clone()
}

/// A valid input of `statements.cash_flows` drawn around the company: the 2024 amounts of
/// tangible assets, inventories, receivables, current financial assets, provisions, financial
/// debt, trade payables and cash each moved by up to ± 50% of itself (`moves` in units of
/// 1 / 200000 of the amount), the equity rebalancing the year
/// (given as its total only); the movements kept (except loans and disposals) or dropped, the
/// classification either.
fn cash_flows_input(
    moves: [i64; 8],
    keep_movements: bool,
    by_source: bool,
    rate_percent: u32,
) -> Value {
    let mut input = cash_flows_company();
    let bs = &mut input["years"][1]["statutory"]["balance_sheet"];
    let base: [(&str, i64); 8] = [
        ("/tangible_assets/total", 900_000),
        ("/inventories", 330_000),
        ("/receivables/total", 760_000),
        ("/current_financial_assets", 40_000),
        ("/provisions/total", 70_000),
        ("/payables/financial_debt/total", 650_000),
        ("/payables/trade", 380_000),
        ("/cash", 240_000),
    ];
    let mut amounts = [0i64; 8];
    for (n, ((pointer, value), delta)) in base.iter().zip(moves).enumerate() {
        amounts[n] = value + delta * value / 200_000;
        *bs.pointer_mut(pointer).unwrap() = Value::from(amounts[n].to_string());
    }
    // Receivables keep their trade part within them; payables are financial debt, shareholder
    // loans, trade payables and 60000 of other payables.
    bs["receivables"]["trade"] = Value::from((amounts[2] - 110_000).to_string());
    let payables = amounts[5] + 100_000 + amounts[6] + 60_000;
    bs["payables"]["total"] = Value::from(payables.to_string());
    let assets =
        120_000 + amounts[0] + 170_000 + amounts[1] + amounts[2] + amounts[3] + amounts[7] + 25_000;
    let liabilities = amounts[4] + 150_000 + payables + 45_000;
    bs["equity"] = serde_json::json!({"total": (assets - liabilities).to_string()});
    let obj = bs.as_object_mut().unwrap();
    obj.remove("total_assets");
    obj.remove("total_liabilities_and_equity");
    if keep_movements {
        // The movements that must agree with the balance sheets drawn are left out: loans
        // (R10, their difference is the change in debt) and disposals (a gross investment
        // below zero is refused).
        let m = input["movements"][0].as_object_mut().unwrap();
        for key in ["loans_raised", "loans_repaid", "disposals"] {
            m.remove(key);
        }
    } else {
        input.as_object_mut().unwrap().remove("movements");
    }
    if by_source {
        input["classification"]["interest_and_dividends"] = Value::from("by_source");
    }
    input["free_cash_flow_taxes"]["notional_tax_rate"] =
        Value::from(format!("0.{rate_percent:02}"));
    input
}

fn cash_flows_strategy() -> impl Strategy<Value = ([i64; 8], bool, bool, u32)> {
    (
        proptest::array::uniform8(-100_000i64..100_000),
        any::<bool>(),
        any::<bool>(),
        0u32..60,
    )
}

fn amount_at(out: &Value, pointer: &str) -> Option<Decimal> {
    out.pointer(pointer)
        .and_then(Value::as_str)
        .map(|s| Decimal::from_str(s).unwrap())
}

/// SPEC-0011 AC9 (R16, R17) and AC2: on random valid inputs, A + B + C equals the change in
/// cash and the reconciliation equals minus the change in the net financial position of
/// `statements.reorganise`, both checks reconciled when every side is computed; and the change
/// in cash does not depend on the classification.
#[test]
fn spec0011_ac9_the_statement_reconciles_with_cash_and_net_financial_position() {
    check(
        "spec0011_ac9",
        64,
        0x0011_0009,
        cash_flows_strategy(),
        |(moves, keep, by_source, rate)| {
            let input = cash_flows_input(moves, keep, by_source, rate);
            let out = fairmark_core::run("statements.cash_flows", &input.to_string())
                .map_err(|e| TestCaseError::fail(format!("{e}")))?;
            let at = |p: &str| amount_at(&out, &format!("/value/pairs/0{p}"));
            let sections = [
                at("/operating_activities/total"),
                at("/investing_activities/total"),
                at("/financing_activities/total"),
            ];
            let statuses: Vec<(String, String)> = out["diagnostics"]["checks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| {
                    (
                        c["id"].as_str().unwrap().to_owned(),
                        c["status"].as_str().unwrap().to_owned(),
                    )
                })
                .collect();
            let status = |id: &str| {
                statuses
                    .iter()
                    .find(|(i, _)| i == id)
                    .map(|(_, s)| s.clone())
                    .unwrap()
            };
            if sections.iter().all(Option::is_some) {
                let sum: Decimal = sections.iter().map(|s| s.unwrap()).sum();
                prop_assert_eq!(Some(sum), at("/change_in_cash"));
                prop_assert_eq!(status("change_in_cash_equals_flows"), "reconciled");
            } else {
                prop_assert_eq!(status("change_in_cash_equals_flows"), "not_checked");
            }
            let mut reorganise = serde_json::json!({});
            for key in ["years", "amounts_unit", "treatments", "adjustments"] {
                if let Some(v) = input.get(key) {
                    reorganise[key] = v.clone();
                }
            }
            let r = fairmark_core::run("statements.reorganise", &reorganise.to_string()).unwrap();
            let change = amount_at(&r, "/value/changes/0/change_in_net_financial_position");
            match at("/net_financial_position_reconciliation/total") {
                Some(total) => {
                    prop_assert_eq!(Some(-total), change);
                    prop_assert_eq!(status("net_financial_position_reconciles"), "reconciled");
                }
                None => prop_assert_eq!(status("net_financial_position_reconciles"), "not_checked"),
            }
            let mut other = input.clone();
            other["classification"]["interest_and_dividends"] =
                Value::from(if by_source { "operating" } else { "by_source" });
            let out2 = fairmark_core::run("statements.cash_flows", &other.to_string()).unwrap();
            prop_assert_eq!(
                &out["value"]["pairs"][0]["change_in_cash"],
                &out2["value"]["pairs"][0]["change_in_cash"]
            );
            Ok(())
        },
    );
}

/// SPEC-0011 AC10 (R18): the free cash flow to the firm of `dcf.free_cash_flows` from the free
/// cash flow lines, with a notional rate, equals operating profit × (1 − rate) − (change in
/// invested capital − non-cash changes), exactly, for a non-negative operating profit; the
/// non-cash changes are the revaluations given less the write-downs of fixed assets outside
/// depreciation and amortisation.
#[test]
fn spec0011_ac10_free_cash_flow_to_the_firm_is_nopat_less_the_investment() {
    check(
        "spec0011_ac10",
        64,
        0x0011_0010,
        cash_flows_strategy(),
        |(moves, keep, by_source, rate)| {
            let input = cash_flows_input(moves, keep, by_source, rate);
            let out = fairmark_core::run("statements.cash_flows", &input.to_string()).unwrap();
            let pair = &out["value"]["pairs"][0];
            let lines = &pair["free_cash_flow_lines"];
            let ebit = amount_at(lines, "/ebit").unwrap();
            prop_assume!(ebit >= Decimal::ZERO);
            let fcff = amount_at(pair, "/free_cash_flow_to_firm").unwrap();
            let mut reorganise = serde_json::json!({});
            for key in ["years", "amounts_unit", "treatments", "adjustments"] {
                if let Some(v) = input.get(key) {
                    reorganise[key] = v.clone();
                }
            }
            let r = fairmark_core::run("statements.reorganise", &reorganise.to_string()).unwrap();
            let dic = amount_at(&r, "/value/changes/0/change_in_invested_capital").unwrap();
            let non_cash = pair["non_cash_transactions"]["lines"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|l| match l["id"].as_str() {
                    Some("revaluations_of_fixed_assets") => amount_at(l, "/value"),
                    Some("write_downs_of_fixed_assets") => amount_at(l, "/value").map(|v| -v),
                    _ => None,
                })
                .sum::<Decimal>();
            let t = Decimal::from(rate) / Decimal::from(100);
            prop_assert_eq!(fcff, ebit * (Decimal::ONE - t) - (dic - non_cash));
            Ok(())
        },
    );
}

/// SPEC-0011 AC6 (R3): with three years, the sum of the changes in cash equals the cash of the
/// last year minus the cash of the first, whatever the cash of the middle year.
#[test]
fn spec0011_ac6_changes_in_cash_add_up_over_the_years() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden/statements.cash_flows/three-years.yaml");
    let case: Value = serde_norway::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    check(
        "spec0011_ac6",
        32,
        0x0011_0006,
        -100_000i64..100_000,
        |delta| {
            let mut input = case["input"].clone();
            let bs = &mut input["years"][1]["statutory"]["balance_sheet"];
            bs["cash"] = Value::from((240_000 + delta).to_string());
            bs["equity"] = serde_json::json!({"total": (1_130_000 + delta).to_string()});
            let obj = bs.as_object_mut().unwrap();
            obj.remove("total_assets");
            obj.remove("total_liabilities_and_equity");
            let out = fairmark_core::run("statements.cash_flows", &input.to_string()).unwrap();
            let sum: Decimal = (0..2)
                .map(|p| amount_at(&out, &format!("/value/pairs/{p}/change_in_cash")).unwrap())
                .sum();
            prop_assert_eq!(sum, Decimal::from(320_000 - 120_000));
            Ok(())
        },
    );
}
