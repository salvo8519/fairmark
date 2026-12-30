//! Time value of money: present values, NPV and XNPV, IRR and XIRR, MIRR, annuities and
//! perpetuities (SPEC-0002), future value (SPEC-0009).
//!
//! Conventions:
//! * rates are decimal fractions (`0.10` = 10%), per period for periodic methods and per year
//!   with an explicit compounding for dated methods;
//! * in `tvm.npv`, `tvm.irr` and `tvm.mirr`, `cash_flows[0]` happens at t = 0;
//! * in `tvm.present_value`, the flows are those of periods 1..n.

use crate::num::{operand, text};
use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::dates::{Date, DayCount};
use crate::diagnostics::NotComputed;
use crate::error::{self, rate_field, FairmarkError, Found, Reason, Result};
use crate::explain::{DefaultApplied, Explain, Step};
use crate::input_checks::{check_compounded_rate, check_growth, check_periods, check_rate};
use crate::method::Method;
use crate::num;
use crate::present_value::{
    self as shared, Basis, CompoundingFactor, FlowTime, Time, ValueSum, YearRatio,
    BELOW_PRECISION_STEP,
};
use crate::rates::{self, BuildingBlocks, Compounding};
use crate::wide::{Exact, Rounded};

mod capital_budgeting;

pub use capital_budgeting::{
    equivalent_annual_annuity, payback, profitability_index, xmirr, EquivalentAnnualAnnuity,
    EquivalentAnnualAnnuityInput, EquivalentAnnualAnnuityOutput, Payback, PaybackInput,
    PaybackInterpolation, PaybackOutput, ProfitabilityIndex, ProfitabilityIndexInput,
    ProfitabilityIndexOutput, Xmirr, XmirrFlow, XmirrInput, XmirrOutput, XmirrRateApplied,
};

/// The lines of the totals of `tvm.npv`, `tvm.xnpv`, `tvm.present_value`,
/// `tvm.profitability_index` and `tvm.equivalent_annual_annuity` ([`num::total_convention`]).
pub(crate) const PRESENT_VALUES_SHOWN: &str = "the present values shown";

/// The function that the solvers of `tvm.irr` and of the IRR of an acquisition set to zero
/// (SPEC-0016 R44): the NPV of `tvm.npv`, under the totals rule.
pub(crate) const SOLVED_NPV: &str = "the function set to zero is the NPV of tvm.npv: each present \
     value rounded once, their exact sum rounded once (the totals rule)";

/// The function that the solver of `tvm.xirr` sets to zero (SPEC-0016 R44).
const SOLVED_XNPV: &str = "the function set to zero is the XNPV of tvm.xnpv: each present value \
     rounded once, their exact sum rounded once (the totals rule)";

/// Absolute tolerance on the rate for the IRR solver.
pub const IRR_TOLERANCE: Decimal = Decimal::from_parts(1, 0, 0, false, 18); // 1e-18
/// Maximum iterations for each solver stage.
pub const IRR_MAX_ITERATIONS: u32 = 200;

/// `1 / (1 + rate)^t`, a public Rust function: the present value of 1 by the shared function
/// (`present_value::discount_factor`, ADR 0019 P2), the exact quotient rounded once. A whole
/// `t` gives the correctly rounded value (class 1), a fractional `t` a value within one unit
/// of the last representable digit (class 3). A value below the precision (very long
/// horizons) is 0, its limit. A negative `t` (before the valuation date) gives the
/// compounding factor (1 + rate)^|t|, or `FM-E008` beyond the decimal range. A rate of −100%
/// or lower is `FM-E003`. The methods of `tvm` take their present values and discount factors
/// from the shared function directly (SPEC-0015 R5); this function returns the same number
/// (decision D29).
pub fn discount_factor(rate: Decimal, t: Decimal) -> Result<Decimal> {
    let factor = CompoundingFactor::periodic(rate, t)?;
    shared::discount_factor(&factor).map(|df| df.value)
}

/// The compounding factor of each flow at one rate per period, `(1 + r)^t` for t = 0, 1, ...:
/// the curve of the shared function, one period more at a time (SPEC-0015 R5). `each`
/// receives the time, the flow and its factor. `tvm.npv` and the function of the solver of
/// `tvm.irr` both walk this curve, so they divide the same flows by the same factors (R10).
fn for_each_period(
    rate: Decimal,
    cash_flows: &[Decimal],
    mut each: impl FnMut(u64, Decimal, &CompoundingFactor) -> Result<()>,
) -> Result<()> {
    let mut factor = CompoundingFactor::one();
    for (t, cf) in (0_u64..).zip(cash_flows) {
        if t > 0 {
            factor = factor.then(rate)?;
        }
        each(t, *cf, &factor)?;
    }
    Ok(())
}

/// The present values `pv_t` at the times `t`, in the order given, their total and, for the
/// slope of the solver, `Σ t · pv_t`. The total is the one `tvm.npv` and `tvm.xnpv` report, the
/// exact sum of the present values rounded once by the shared [`num::total`] (the totals rule,
/// SPEC-0016 R42), so the function a solver sets to zero is that NPV (SPEC-0015 R10).
#[derive(Debug, Clone, Default)]
pub(crate) struct PresentValueSum {
    terms: Vec<Decimal>,
    weighted: Decimal,
}

impl PresentValueSum {
    /// Adds `pv` at time `t`; `weighted` is kept only when the slope is asked for. Adding a
    /// term never fails on the size of the total, which only [`PresentValueSum::total`] can
    /// find beyond the decimal range. Only the weighted sum of the slope can fail here
    /// (`FM-E008`), and only when the slope is asked for: the solvers then skip that rate.
    pub(crate) fn add(&mut self, pv: Decimal, t: Decimal, slope: bool) -> Result<()> {
        self.terms.push(pv);
        if slope {
            self.weighted = num::add(self.weighted, num::mul(t, pv)?)?;
        }
        Ok(())
    }

    /// The exact sum of the present values added, rounded once ([`num::total`]); `FM-E008`
    /// when it exceeds the decimal range.
    pub(crate) fn total(&self) -> Result<Decimal> {
        num::total(self.terms.iter().copied())
    }

    /// The slope of the sum in the rate, `−Σ t · pv_t / base`: the derivative of every
    /// `amount / base^(m t)` is `−t · pv / base` (`base` is `1 + r / m`, or 1 for continuous
    /// compounding, where the derivative of `e^(−r t)` is `−t e^(−r t)`). A slope steers
    /// Newton's method and is not a result: it is taken from the present values already
    /// computed, so the solver never computes a second, exact discount factor (SPEC-0015
    /// task T10; `golden-impact.md`, gate G6).
    pub(crate) fn slope(&self, base: Decimal) -> Result<Decimal> {
        num::div(-self.weighted, base)
    }
}

/// NPV at `rate` from the shared function, and `Σ t · PV_t` when `slope` is asked for.
fn npv_sum(rate: Decimal, cash_flows: &[Decimal], slope: bool) -> Result<PresentValueSum> {
    let mut sum = PresentValueSum::default();
    for_each_period(rate, cash_flows, |t, cf, factor| {
        sum.add(shared::value(cf, factor)?, Decimal::from(t), slope)
    })?;
    Ok(sum)
}

/// The function the solver of `tvm.irr` sets to zero: the NPV of `tvm.npv`, the same number.
fn npv_raw(rate: Decimal, cash_flows: &[Decimal]) -> Result<Decimal> {
    npv_sum(rate, cash_flows, false)?.total()
}

/// A value of the function that `tvm.irr` or `tvm.xirr` sets to zero and checks at the rate
/// found, with a value beyond the decimal range located at `/cash_flows` (SPEC-0015 decision
/// D27). The grid and Newton's method skip a rate they cannot evaluate; the bisection and the
/// final check propagate the error, which then names the field to change. The flows set both
/// the rate and the size of the value; the guess moves neither and is not named.
fn search_value(value: Result<Decimal>) -> Result<Decimal> {
    value.map_err(|e| match e {
        FairmarkError::Overflow(_) => error::npv_beyond_range("/cash_flows", &[]),
        other => other,
    })
}

/// The NPV that `tvm.irr` sets to zero and checks at the rate found, located (`search_value`).
fn irr_npv(rate: Decimal, cash_flows: &[Decimal]) -> Result<Decimal> {
    search_value(npv_raw(rate, cash_flows))
}

/// The NPV and its slope `d NPV / d r = −Σ t · PV_t / (1 + r)`, for Newton's method.
fn npv_and_slope(rate: Decimal, cash_flows: &[Decimal]) -> Result<(Decimal, Decimal)> {
    let sum = npv_sum(rate, cash_flows, true)?;
    Ok((sum.total()?, sum.slope(num::one_plus(rate)?)?))
}

// ---------------------------------------------------------------- NPV

/// Input of `tvm.npv`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NpvInput {
    /// Discount rate per period as a decimal fraction (0.10 = 10%).
    pub rate: Decimal,
    /// Cash flows in currency units; the first one occurs at t = 0 (no discounting).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub cash_flows: Vec<Decimal>,
}

/// Output of `tvm.npv`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct NpvOutput {
    /// Net present value at t = 0, in the currency units of the cash flows: the exact sum of
    /// `present_values`, rounded once.
    pub npv: Decimal,
    /// Present value of each cash flow at t = 0, in the order of `cash_flows`.
    pub present_values: Vec<Decimal>,
}

/// Every input error of `npv`, without computing (ADR 0014 G5).
fn check_npv(input: &NpvInput) -> Result<()> {
    // Every input error is reported (ADR 0014 G5), in the order of the checks.
    let mut found = Found::new();
    if input.cash_flows.is_empty() {
        found.push(FairmarkError::EmptyCashFlows);
    }
    found.check(check_compounded_rate(input.rate, "/rate"));
    found.finish()
}

pub fn npv(input: &NpvInput) -> Result<(NpvOutput, Explain)> {
    check_npv(input)?;
    let mut ex = Explain::new("NPV = Σ CF_t / (1 + r)^t");
    ex.convention("cash_flows[0] occurs at t = 0 and is not discounted");
    ex.convention(num::total_convention("the NPV", PRESENT_VALUES_SHOWN));
    let series = discount_series(&mut ex, input.rate, &input.cash_flows)?;
    // The sum written with its terms (version 5, SPEC-0016 R31).
    sum_step(
        &mut ex,
        "Net present value",
        &series.present_values,
        series.total,
    );
    series.blocks.report(&mut ex);
    Ok((
        NpvOutput {
            npv: series.total,
            present_values: series.present_values,
        },
        ex,
    ))
}

/// The present values of a periodic series at one rate per period, the first flow at t = 0,
/// and their sum in the order given: the one calculation of `tvm.npv`, which `tvm.payback`,
/// `tvm.profitability_index` and `tvm.equivalent_annual_annuity` reuse so that their present
/// values and their NPV are those of `tvm.npv`, digit for digit (SPEC-0016 R2, R6, R12).
pub(crate) struct DiscountedSeries {
    /// `CF_t / (1 + r)^t` of each flow, rounded once by the shared function.
    pub present_values: Vec<Decimal>,
    /// The exact sum of the present values shown, rounded once (the totals rule, SPEC-0016
    /// R42): the NPV of `tvm.npv`.
    pub total: Decimal,
    /// The building blocks used, for `explain.conventions`.
    pub blocks: BuildingBlocks,
    /// The present values of the flows after t = 0 before their rounding, whose exact sum
    /// `tvm.profitability_index` shows rounded once (SPEC-0016 R38).
    pub future: ValueSum,
}

/// [`DiscountedSeries`] of `cash_flows` at `rate`, with one explain step per present value
/// (`Present value, t = k`, the division written out, SPEC-0015 R9). A present value or the sum
/// beyond the decimal range names the flows, then the rate (SPEC-0015 decision D27); a rate out
/// of its domain is `FM-E003` at `/rate`.
pub(crate) fn discount_series(
    ex: &mut Explain,
    rate: Decimal,
    cash_flows: &[Decimal],
) -> Result<DiscountedSeries> {
    discount_series_named(ex, rate, cash_flows, false)
}

/// [`discount_series`] whose `FM-E008` names the value beyond the range when `named` (a present
/// value of a flow, or the net present value; SPEC-0016 R28); `tvm.npv` keeps its report.
pub(crate) fn discount_series_named(
    ex: &mut Explain,
    rate: Decimal,
    cash_flows: &[Decimal],
    named: bool,
) -> Result<DiscountedSeries> {
    let beyond = |pointer: &str, sum: bool| {
        if !named {
            error::beyond_range(pointer, &["/rate"])
        } else if sum {
            error::named_beyond_range(
                error::exceeds!("the net present value"),
                "the net present value",
                pointer,
                &["/rate"],
            )
        } else {
            error::named_beyond_range(
                error::exceeds!("the present value of a flow"),
                "the present value of the flow",
                pointer,
                &["/rate"],
            )
        }
    };
    let mut present_values = Vec::with_capacity(cash_flows.len());
    let mut sum = PresentValueSum::default();
    let mut blocks = BuildingBlocks::default();
    let mut future = ValueSum::default();
    for_each_period(rate, cash_flows, |t, cf, factor| {
        let time = Decimal::from(t);
        blocks = blocks.and(shared::blocks(factor));
        // The division performed, written as the formula of the method writes it.
        let pv = shared::present_value_over(
            cf,
            factor,
            dated_divisor(rate, Compounding::Annual, &Time::Decimal(time)),
        )
        .map_err(|e| match e {
            FairmarkError::Overflow(_) => beyond(&format!("/cash_flows/{t}"), false),
            other => other,
        })?;
        shared::step(ex, format!("Present value, t = {t}"), &pv);
        if t > 0 {
            future.add(cf, factor, true);
        }
        sum.add(pv.value, time, false)?;
        present_values.push(pv.value);
        Ok(())
    })
    .map_err(rate_field("/rate", None))?;
    // The totals rule (SPEC-0016 R42): only the total can exceed the range, never a partial sum.
    let total = sum.total().map_err(|e| match e {
        FairmarkError::Overflow(_) => beyond("/cash_flows", true),
        other => other,
    })?;
    Ok(DiscountedSeries {
        present_values,
        total,
        blocks,
        future,
    })
}

/// `FM-E001` `length` at `/cash_flows` for a series of fewer than two flows, which `name`
/// (`MIRR`, a profitability index, an equivalent annual annuity) needs.
pub(crate) fn at_least_two_flows(name: &str) -> FairmarkError {
    FairmarkError::InvalidInput(format!("{name} needs at least two cash flows"))
        .at("/cash_flows", Reason::Length)
        .expected(["at least two cash flows"])
}

/// A sum written with its terms, the numbers substituted: a negative term after the first is a
/// subtraction, `-100 − 40 + 25`, never `-100 + -40` (SPEC-0016 R31, review N11 of #496).
pub(crate) fn sum_formula(terms: &[Decimal]) -> String {
    let mut formula = String::new();
    for (i, t) in terms.iter().enumerate() {
        match i {
            0 => formula.push_str(&text(t).to_string()),
            _ if t.is_sign_negative() && !t.is_zero() => {
                formula.push_str(&format!(" − {}", text(-*t)));
            }
            _ => formula.push_str(&format!(" + {}", text(t))),
        }
    }
    formula
}

/// The explain step of a sum shown, its terms written out ([`sum_formula`]): the sums of
/// `tvm.profitability_index`, `tvm.equivalent_annual_annuity` and `tvm.xmirr` (SPEC-0016 R31),
/// and the net present value of `tvm.npv` (R39) and `tvm.xnpv` (R41).
/// An empty sum is written `0`.
pub(crate) fn sum_step(
    ex: &mut Explain,
    label: impl Into<String>,
    terms: &[Decimal],
    sum: Decimal,
) {
    let formula = if terms.is_empty() {
        "0".to_owned()
    } else {
        sum_formula(terms)
    };
    ex.step(label, formula, sum);
}

// ---------------------------------------------------------------- IRR

/// Input of `tvm.irr`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IrrInput {
    /// Cash flows in currency units; the first one occurs at t = 0. Needs at least one sign
    /// change.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub cash_flows: Vec<Decimal>,
    /// Starting point for Newton's method, decimal fraction per period, greater than -1
    /// (-100%). Default: 0.10.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guess: Option<Decimal>,
}

/// Output of `tvm.irr`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct IrrOutput {
    /// Internal rate of return per period as a decimal fraction.
    pub irr: Decimal,
    /// True when no other rate can solve the equation (see `explain.conventions`).
    pub uniqueness_verified: bool,
    /// NPV evaluated at the returned IRR (should be ~0).
    pub npv_at_irr: Decimal,
    /// The solver that produced the rate: `newton`, `bisection` or `grid_exact_root`.
    pub solver: IrrSolver,
    /// Iterations of the solver that produced the rate (0 for an exact grid root).
    pub iterations: u32,
    /// Stopping tolerance on the rate step, decimal fraction (1e-18).
    pub tolerance: Decimal,
}

/// Starting point of Newton's method when no guess is given: 10% per period (ADR 0008).
pub(crate) const DEFAULT_GUESS: Decimal = Decimal::from_parts(10, 0, 0, false, 2);

/// The growth of the payment of an annuity or a perpetuity when none is given: 0, level
/// payments.
const DEFAULT_GROWTH: Decimal = Decimal::ZERO;

/// The present value and the payment of `tvm.future_value` when not given: 0, none.
const DEFAULT_AMOUNT: Decimal = Decimal::ZERO;

/// The growth of the payment not given, reported and not written into the input (issue #604).
fn growth_default(growth: &Option<Decimal>) -> Option<DefaultApplied> {
    DefaultApplied::decimal_when_absent(
        growth,
        "/growth",
        DEFAULT_GROWTH,
        "level payments: the payment does not grow unless a growth is given",
    )
}

/// Every input error of `irr`, without computing (ADR 0014 G5); the guess it checked.
fn check_irr(input: &IrrInput) -> Result<Decimal> {
    let cfs = &input.cash_flows;
    // Every input error is reported (ADR 0014 G5), in the order of the checks.
    let mut found = Found::new();
    if cfs.is_empty() {
        found.push(FairmarkError::EmptyCashFlows);
    } else {
        found.check(require_sign_change(cfs.iter(), false));
    }
    let start = input.guess.unwrap_or(DEFAULT_GUESS);
    found.check(check_guess(start, Compounding::Annual));
    found.finish().map(|()| start)
}

pub fn irr(input: &IrrInput) -> Result<(IrrOutput, Explain)> {
    let cfs = &input.cash_flows;
    let checked_guess = check_irr(input)?;

    let mut ex = Explain::new("find r such that Σ CF_t / (1 + r)^t = 0");
    ex.convention("cash_flows[0] occurs at t = 0");
    ex.convention(SOLVED_NPV);
    solver_conventions(
        &mut ex,
        "rates per period (the period of the cash flows)",
        Compounding::Annual,
    );
    // The guess was checked with the inputs (issue #190: Newton cannot start outside the
    // domain of the rate); the convention reports it.
    guess_convention(&mut ex, input.guess);
    let (sol, npv_at) = solve_irr(cfs, checked_guess)?;
    ex.convention(sol.uniqueness.clone());
    sol.location_steps(&mut ex, "NPV");
    ex.step(
        "Internal rate of return",
        format!("{}, {} iterations", sol.solver.name(), sol.iterations),
        sol.rate,
    );
    ex.step(
        "NPV at IRR (check)",
        format!("NPV({})", text(sol.rate)),
        npv_at,
    );

    Ok((
        IrrOutput {
            irr: sol.rate,
            uniqueness_verified: sol.unique,
            npv_at_irr: npv_at,
            solver: sol.solver,
            iterations: sol.iterations,
            tolerance: IRR_TOLERANCE,
        },
        ex,
    ))
}

/// The IRR of periodic flows, the first at t = 0, from `guess`, and the NPV at the rate found:
/// the one solution of `tvm.irr`, which the IRR of an acquisition in `dcf.fcff` and `dcf.fcfe`
/// takes at end-of-period timing (SPEC-0016 R15), so that both give the same digits.
pub(crate) fn solve_irr(cfs: &[Decimal], guess: Decimal) -> Result<(Solution, Decimal)> {
    let sol = solve_rate(
        "IRR",
        |r| irr_npv(r, cfs),
        |r| npv_and_slope(r, cfs),
        guess,
        Compounding::Annual,
        sign_changes(cfs.iter()),
        &solver_grid(),
    )?;
    let npv_at = irr_npv(sol.rate, cfs)?;
    Ok((sol, npv_at))
}

// ---------------------------------------------------------------- rate solver

/// Rates scanned before solving (ADR 0008): -0.99, -0.95, -0.90 to 1.00 step 0.05,
/// 1.25 to 10 step 0.25.
pub fn solver_grid() -> Vec<Decimal> {
    let mut g = vec![Decimal::new(-99, 2), Decimal::new(-95, 2)];
    g.extend((-18..=20).map(|k| Decimal::new(k * 5, 2)));
    g.extend((5..=40).map(|k| Decimal::new(k * 25, 2)));
    g
}

/// The solver conventions. `rates_scanned` says what the grid points are: rates per period
/// for IRR, effective annual rates for XIRR; `compounding` is that of the rate solved, whose
/// domain bounds every Newton iterate (SPEC-0015 R3).
pub(crate) fn solver_conventions(ex: &mut Explain, rates_scanned: &str, compounding: Compounding) {
    ex.convention(format!(
        "roots located on a fixed grid of {rates_scanned}: -0.99, -0.95, -0.9 to 1 step 0.05, \
         1.25 to 10 step 0.25; an ambiguous rate is an error, never a choice"
    ));
    let domain = match compounding.per_year() {
        Some(m) => format!("an iterate at or below -{m} is outside it and stops Newton's method"),
        None => "no bound with continuous compounding".to_owned(),
    };
    ex.convention(format!(
        "Newton's method from the guess inside the root interval; bisection as fallback; every \
         iterate is compared directly with the domain of the rate ({domain})"
    ));
    ex.convention(format!(
        "stopping rule: step on the rate at most {IRR_TOLERANCE}, at most {IRR_MAX_ITERATIONS} \
         iterations (a step, not an error bound: accuracy is lower near a double root)",
        IRR_TOLERANCE = text(IRR_TOLERANCE)
    ));
}

/// `FM-E003` when the guess lies outside the domain of a rate with the given compounding
/// (issue #190): guess > -m, compared directly by the one domain helper
/// ([`rates::in_domain`], SPEC-0015 R1), so that no arithmetic can overflow or round.
/// Continuous compounding has no bound; annual compounding is the domain of a rate per
/// period (`tvm.irr`).
pub(crate) fn check_guess(guess: Decimal, compounding: Compounding) -> Result<()> {
    match compounding.per_year() {
        Some(m) if !rates::in_domain(guess, compounding) => Err(FairmarkError::GuessOutOfRange {
            guess,
            periods_per_year: m,
        }),
        _ => Ok(()),
    }
}

/// The starting point of Newton's method, reported with whether it is the default.
pub(crate) fn guess_convention(ex: &mut Explain, guess: Option<Decimal>) {
    match guess {
        Some(g) => ex.convention(format!("Newton starting point: {g} (given)", g = text(g))),
        None => ex.convention(format!(
            "Newton starting point: {DEFAULT_GUESS} (default)",
            DEFAULT_GUESS = text(DEFAULT_GUESS)
        )),
    }
}

/// The starting point of Newton's method of a solver that takes no guess (the IRR of an
/// acquisition, SPEC-0016 R15): fixed, not a default (audit D3).
pub(crate) fn fixed_guess_convention(ex: &mut Explain) {
    ex.convention(format!(
        "Newton starting point: {DEFAULT_GUESS} (fixed)",
        DEFAULT_GUESS = text(DEFAULT_GUESS)
    ));
}

/// [`solver_grid`] of effective annual rates expressed in the given compounding (audit D4),
/// so that the scanned range of economic rates does not depend on the quotation.
pub(crate) fn solver_grid_for(c: Compounding) -> Result<Vec<Decimal>> {
    solver_grid()
        .into_iter()
        .map(|r| rates::equivalent_rate(r, Compounding::Annual, c))
        .collect()
}

/// Number of sign changes in a sequence of flows, ignoring zeros (Descartes' rule of signs:
/// an upper bound on the number of positive roots in 1 + r).
pub(crate) fn sign_changes<'a>(flows: impl Iterator<Item = &'a Decimal>) -> usize {
    let mut last: Option<bool> = None;
    let mut n = 0;
    for c in flows.filter(|c| !c.is_zero()) {
        let neg = c.is_sign_negative();
        if last.is_some_and(|l| l != neg) {
            n += 1;
        }
        last = Some(neg);
    }
    n
}

/// `FM-E006` unless the flows have a positive and a negative amount; `netted` states in the
/// message that the flows at the same time were netted first (XIRR).
pub(crate) fn require_sign_change<'a>(
    flows: impl Iterator<Item = &'a Decimal>,
    netted: bool,
) -> Result<()> {
    let (mut pos, mut neg) = (false, false);
    for c in flows {
        pos |= *c > Decimal::ZERO;
        neg |= *c < Decimal::ZERO;
    }
    if pos && neg {
        Ok(())
    } else {
        Err(FairmarkError::NoSignChange { netted })
    }
}

/// The solver that produced the rate, with the same values in `tvm.irr`, `tvm.xirr`, `dcf.fcff`
/// and `dcf.fcfe` (SPEC-0002 R14, SPEC-0001 R48). Values may be added later, never renamed
/// (ADR 0014 G8): a client accepts a value it does not know.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IrrSolver {
    /// Newton's method from the starting point stated in `explain.conventions`.
    Newton,
    /// Bisection on a grid interval where the value of the flows changes sign.
    Bisection,
    /// A point of the grid of rates where the value of the flows is exactly zero.
    GridExactRoot,
}

impl IrrSolver {
    /// The value as it is serialised, for the explain step of the rate: one name in the output
    /// and in `explain`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Newton => "newton",
            Self::Bisection => "bisection",
            Self::GridExactRoot => "grid_exact_root",
        }
    }
}

pub(crate) struct Solution {
    pub rate: Decimal,
    pub solver: IrrSolver,
    pub iterations: u32,
    /// True when the root is proven unique on (-1, +inf): roots found = sign changes.
    pub unique: bool,
    /// Explanation of the uniqueness verdict, for `explain.conventions`.
    pub uniqueness: String,
    /// Where the grid located the root, for the audit trail: an exact grid point, or the grid
    /// interval with the value of the function at both ends; `None` when Newton's method ran
    /// from the guess without an interval.
    pub located: Option<Located>,
}

/// Where the grid scan located the root.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Located {
    Exact(Decimal),
    Between {
        lo: Decimal,
        f_lo: Decimal,
        hi: Decimal,
        f_hi: Decimal,
    },
}

impl Solution {
    /// The explain steps that show where the grid located the root (`value_name` is `NPV` or
    /// `XNPV`).
    pub(crate) fn location_steps(&self, ex: &mut Explain, value_name: &str) {
        match self.located {
            Some(Located::Exact(r)) => {
                ex.step(
                    "Root located on the grid (exact grid point)",
                    format!("{value_name}({r}) = 0", r = text(r)),
                    r,
                );
            }
            Some(Located::Between { lo, f_lo, hi, f_hi }) => {
                ex.step(
                    "Root interval on the grid, lower rate",
                    format!(
                        "{value_name}({lo}) = {f_lo}",
                        lo = text(lo),
                        f_lo = text(f_lo)
                    ),
                    lo,
                );
                ex.step(
                    "Root interval on the grid, upper rate",
                    format!(
                        "{value_name}({hi}) = {f_hi}",
                        hi = text(hi),
                        f_hi = text(f_hi)
                    ),
                    hi,
                );
            }
            None => {}
        }
    }
}

enum Root {
    Exact(Decimal),
    Between(Decimal, Decimal, Decimal, Decimal),
}

/// Deterministic root finder for a present-value function of the rate.
///
/// 1. Evaluate `f` on `grid`; points where `f` overflows are skipped.
/// 2. Count the roots found (exact grid points and sign changes) and compare them with the
///    number of sign changes `s` of the flows. By Descartes' rule of signs the number of
///    rates in (-1, +inf) is `s` minus an even number. Hence:
///    * more than one root found: `FM-E011`;
///    * `s - found` odd: at least one more rate exists, `FM-E011`;
///    * no root found and `s > 1`: zero or several rates, `FM-E011`;
///    * one root found and `s - found` even and positive: the result is returned with
///      `unique = false` (further rates cannot be excluded) and the reason is reported;
///    * one root found and `s = 1`: the rate is unique.
/// 3. One interval: Newton from `guess`, accepted only inside the interval; otherwise
///    bisection inside the interval. No interval and `s = 1`: Newton from `guess`, accepted
///    only if it converges, else `FM-E005` naming `solver` (`IRR` or `XIRR`).
///
/// `f_and_slope` gives the value of `f` and its slope at one rate, from one evaluation of
/// the present values (Newton's method). `compounding` is that of the rate solved (annual
/// for a rate per period): Newton's method stops at the first iterate outside its domain
/// (SPEC-0015 R3).
pub(crate) fn solve_rate(
    solver: &'static str,
    f: impl Fn(Decimal) -> Result<Decimal>,
    f_and_slope: impl Fn(Decimal) -> Result<(Decimal, Decimal)>,
    guess: Decimal,
    compounding: Compounding,
    sign_changes: usize,
    grid: &[Decimal],
) -> Result<Solution> {
    let mut roots = Vec::new();
    let mut prev: Option<(Decimal, Decimal)> = None;
    for &r in grid {
        let Ok(v) = f(r) else { continue };
        if v.is_zero() {
            roots.push(Root::Exact(r));
            prev = None;
            continue;
        }
        if let Some((pr, pv)) = prev {
            if pv.is_sign_negative() != v.is_sign_negative() {
                roots.push(Root::Between(pr, pv, r, v));
            }
        }
        prev = Some((r, v));
    }
    let describe = |rs: &[Root]| {
        rs.iter()
            .map(|r| match r {
                Root::Exact(x) => format!("{{{x}}}", x = text(x)),
                Root::Between(a, _, b, _) => format!("[{a}, {b}]", a = text(a), b = text(b)),
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let found = roots.len();
    if found > 1 {
        return Err(FairmarkError::MultipleRates(format!(
            "the grid finds roots in {}, so several rates set the present value to zero and \
             any one of them would be arbitrary",
            describe(&roots)
        )));
    }
    let gap = sign_changes.saturating_sub(found);
    if found == 1 && gap % 2 == 1 {
        return Err(FairmarkError::MultipleRates(format!(
            "the grid finds a root in {} and at least one more exists outside the grid or in a \
             pair inside one grid interval (the flows change sign {sign_changes} times)",
            describe(&roots)
        )));
    }
    if found == 0 && sign_changes > 1 {
        return Err(FairmarkError::MultipleRates(format!(
            "the grid isolates no root while the flows change sign {sign_changes} times, so \
             there are no rate, several rates, or a repeated root where the present value \
             touches zero without crossing it"
        )));
    }
    let (unique, uniqueness) = if sign_changes == 1 {
        (
            true,
            "uniqueness proven: one sign change in the flows (Descartes' rule of signs)".to_owned(),
        )
    } else {
        (
            false,
            format!(
                "uniqueness not verified: the flows change sign {sign_changes} times; one rate \
                 found on the grid, further rates in pairs cannot be excluded"
            ),
        )
    };
    let located = match roots.as_slice() {
        [Root::Exact(r)] => Some(Located::Exact(*r)),
        [Root::Between(lo, f_lo, hi, f_hi)] => Some(Located::Between {
            lo: *lo,
            f_lo: *f_lo,
            hi: *hi,
            f_hi: *f_hi,
        }),
        _ => None,
    };
    let solution = |rate, method, iterations| Solution {
        rate,
        solver: method,
        iterations,
        unique,
        uniqueness: uniqueness.clone(),
        located,
    };
    match roots.as_slice() {
        [] => newton(&f_and_slope, guess, compounding, None)
            .map(|(rate, it)| solution(rate, IrrSolver::Newton, it))
            .ok_or(FairmarkError::NoConvergence {
                solver,
                iterations: IRR_MAX_ITERATIONS,
                cause: None,
            }),
        [Root::Exact(r)] => Ok(solution(*r, IrrSolver::GridExactRoot, 0)),
        [Root::Between(lo, _, hi, _)] => {
            if let Some((rate, it)) = newton(&f_and_slope, guess, compounding, Some((*lo, *hi))) {
                return Ok(solution(rate, IrrSolver::Newton, it));
            }
            let (rate, it) = bisection(solver, &f, *lo, *hi)?;
            Ok(solution(rate, IrrSolver::Bisection, it))
        }
        _ => unreachable!("more than one root returned above"),
    }
}

/// Newton's method from `guess` on the function whose value and slope `f_and_slope` gives,
/// for a rate with the given compounding. An iterate is accepted if and only if it lies in the domain of that rate,
/// compared directly by [`rates::in_domain`] (SPEC-0015 R3): `r > -1` for a rate per period,
/// `r > -m` with `m` periods a year, no bound with continuous compounding. `None` when an
/// iterate leaves the domain, the slope is zero, a value cannot be evaluated, the iterates
/// do not settle within [`IRR_MAX_ITERATIONS`], or the root leaves `bracket`.
fn newton(
    f_and_slope: &impl Fn(Decimal) -> Result<(Decimal, Decimal)>,
    guess: Decimal,
    compounding: Compounding,
    bracket: Option<(Decimal, Decimal)>,
) -> Option<(Decimal, u32)> {
    let mut r = guess;
    for it in 1..=IRR_MAX_ITERATIONS {
        let (v, d) = f_and_slope(r).ok()?;
        if d.is_zero() {
            return None;
        }
        let next = r.checked_sub(v.checked_div(d)?)?;
        if !rates::in_domain(next, compounding) {
            return None;
        }
        if num::sub(next, r).ok()?.abs() <= IRR_TOLERANCE {
            return match bracket {
                Some((lo, hi)) if next < lo || next > hi => None,
                _ => Some((next, it)),
            };
        }
        r = next;
    }
    None
}

fn bisection(
    solver: &'static str,
    f: &impl Fn(Decimal) -> Result<Decimal>,
    mut lo: Decimal,
    mut hi: Decimal,
) -> Result<(Decimal, u32)> {
    let mut f_lo = f(lo)?;
    for it in 1..=IRR_MAX_ITERATIONS {
        let mid = num::div(num::add(lo, hi)?, Decimal::TWO)?;
        let f_mid = f(mid)?;
        if num::sub(hi, lo)? <= IRR_TOLERANCE || f_mid.is_zero() {
            return Ok((mid, it));
        }
        if f_mid.is_sign_negative() == f_lo.is_sign_negative() {
            lo = mid;
            f_lo = f_mid;
        } else {
            hi = mid;
        }
    }
    Err(FairmarkError::NoConvergence {
        solver,
        iterations: IRR_MAX_ITERATIONS,
        cause: None,
    })
}

// ---------------------------------------------------------------- present value

/// When each periodic flow occurs within its period.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PeriodTiming {
    /// At the end of the period: flow k at t = k.
    EndOfPeriod,
    /// Spread evenly: flow k at t = k − 0.5.
    MidPeriod,
    /// At the beginning of the period: flow k at t = k − 1.
    BeginningOfPeriod,
}

impl PeriodTiming {
    fn label(self) -> &'static str {
        match self {
            Self::EndOfPeriod => "end of period (flow k at t = k)",
            Self::MidPeriod => "mid period (flow k at t = k − 0.5, half a period at rate r_k)",
            Self::BeginningOfPeriod => "beginning of period (flow k at t = k − 1)",
        }
    }
}

/// Input of `tvm.present_value`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PresentValueInput {
    /// Cash flows of periods 1, 2, ..., n, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub cash_flows: Vec<Decimal>,
    /// One discount rate for every period, decimal fraction per period. Give exactly one of
    /// `rate` and `period_rates`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<Decimal>,
    /// One discount rate per period (forward period rates, decimal fractions), exactly one per
    /// cash flow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period_rates: Option<Vec<Decimal>>,
    /// When flows occur within each period.
    pub timing: PeriodTiming,
}

/// Output of `tvm.present_value`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct PresentValueOutput {
    /// Sum of the present values, in currency units: the exact sum of `present_values`, rounded
    /// once.
    pub present_value: Decimal,
    /// Discount factor applied to each flow, a multiple of the flow, one per flow. An entry
    /// is `null` when the factor exceeds the decimal range, about 7.9 × 10^28 (a cumulative
    /// growth below about 1.26 × 10^-29), while the present value of its flow fits: it is
    /// then listed in `diagnostics.not_computed` with the reason code `out_of_range`
    /// (SPEC-0015 decision D26).
    pub discount_factors: Vec<Option<Decimal>>,
    /// Present value of each flow, in currency units, computed from the exact factor.
    pub present_values: Vec<Decimal>,
}

/// The curve of the shared function for a sequence of period rates (SPEC-0002 R5): the
/// compounding factor of the flow of each period 1..n, `Π_{i ≤ k} (1 + r_i)` at the end of
/// period k, the product up to k − 1 at its beginning, and that product times
/// `(1 + r_k)^0.5` at mid period (SPEC-0015 R5, rule 3), with the factor at the end of the
/// last period and the explain of decision D24. `FM-E003` for a rate at or below -1. The DCF
/// engine discounts its flows on it and its terminal value with [`shared::Curve::end`].
pub(crate) fn period_curve(rates: &[Decimal], timing: PeriodTiming) -> Result<shared::Curve> {
    shared::Curve::new(
        rates,
        match timing {
            PeriodTiming::EndOfPeriod => FlowTime::End,
            PeriodTiming::BeginningOfPeriod => FlowTime::Beginning,
            PeriodTiming::MidPeriod => FlowTime::Mid,
        },
    )
}

/// Discount factors of periods 1..n for a sequence of period rates (SPEC-0002 R5): each the
/// present value of 1 of the shared function, `1 / Π_{i ≤ k} (1 + r_i)` adjusted for the
/// timing, rounded once from its exact value, the correctly rounded value (SPEC-0015 R8).
pub fn period_discount_factors(rates: &[Decimal], timing: PeriodTiming) -> Result<Vec<Decimal>> {
    period_curve(rates, timing)?
        .factors()
        .iter()
        .map(|factor| shared::discount_factor(factor).map(|df| df.value))
        .collect()
}

/// Every input error of `present_value`, without computing (ADR 0014 G5): the rate of each
/// period, one per cash flow, when nothing is refused.
fn check_present_value(input: &PresentValueInput) -> Result<Vec<Decimal>> {
    let n = input.cash_flows.len();
    if n == 0 {
        return Err(FairmarkError::EmptyCashFlows);
    }
    let rates: Vec<Decimal> = match (&input.rate, &input.period_rates) {
        (Some(r), None) => vec![*r; n],
        (None, Some(curve)) if curve.len() == n => curve.clone(),
        (None, Some(curve)) => {
            return Err(FairmarkError::InvalidInput(format!(
                "period_rates has {} rates for {n} cash flows; give exactly one rate per period",
                curve.len()
            ))
            .at("/period_rates", Reason::Length)
            .expected([format!("{n} rates, one per cash flow")]))
        }
        _ => {
            return Err(FairmarkError::InvalidInput(
                "give exactly one of `rate` and `period_rates`".to_owned(),
            )
            .at(
                "/rate",
                if input.rate.is_some() {
                    Reason::Conflict
                } else {
                    Reason::Missing
                },
            )
            .between(["/rate", "/period_rates"]))
        }
    };
    // Every rate out of range is reported (ADR 0014 G5); one rate given is checked once.
    let mut found = Found::new();
    for (k, r) in rates.iter().enumerate() {
        match input.rate {
            Some(_) if k > 0 => {}
            Some(_) => {
                found.check(check_compounded_rate(*r, "/rate"));
            }
            None => {
                found.check(check_compounded_rate(*r, &format!("/period_rates/{k}")));
            }
        }
    }
    found.finish()?;
    Ok(rates)
}

pub fn present_value(input: &PresentValueInput) -> Result<(PresentValueOutput, Explain)> {
    let rates = check_present_value(input)?;
    let n = rates.len();
    let mut ex = Explain::new(
        "PV = Σ CF_k / G_k, G_k = Π_{i ≤ k} (1 + r_i) (adjusted for timing); DF_k = 1 / G_k",
    );
    ex.convention(format!("timing: {}", input.timing.label()));
    ex.convention(if input.rate.is_some() {
        "one rate for every period"
    } else {
        "one rate per period (forward period rates)"
    });
    let mut curve = period_curve(&rates, input.timing)?;
    curve.convention(&mut ex);
    // The rate field a value beyond the range depends on (SPEC-0015 decision D26): the one
    // rate, or the list of period rates, every rate up to the flow setting its factor.
    let rate_field = if input.rate.is_some() {
        "/rate"
    } else {
        "/period_rates"
    };
    let (mut dfs, mut pvs) = (Vec::with_capacity(n), Vec::with_capacity(n));
    let mut not_computed = Vec::new();
    let mut used = BuildingBlocks::default();
    for (k, cf) in input.cash_flows.iter().enumerate() {
        // The discount factor and the present value are two values of one exact factor,
        // each rounded once (SPEC-0015 R8, R9): the present value is never the flow times
        // the rounded discount factor. A curve writes them as a chain (decision D24).
        let (df, pv) = curve.discount(&mut ex, k, *cf).map_err(|e| match e {
            FairmarkError::Overflow(_) => {
                error::beyond_range(&format!("/cash_flows/{k}"), &[rate_field])
            }
            other => other,
        })?;
        used = used.and(shared::blocks(&curve.factors()[k]));
        // A factor beyond the range while its present value fits: the partial result of
        // decision D1, the factor `null` and listed with the inputs to change (D26).
        if df.is_none() {
            not_computed.push(NotComputed::out_of_range(
                format!("/value/discount_factors/{k}"),
                error::discount_factor_not_computed_reason(&format!("period {}", k + 1)),
                &[rate_field],
            ));
        }
        dfs.push(df.map(|df| df.value));
        pvs.push(pv.value);
    }
    // The totals rule (SPEC-0016 R42, version 4): the exact sum of the present values shown in
    // the steps above, rounded once; only the total can exceed the range. The step keeps the
    // formula `Σ present values`, as the DCF writes its present value of the explicit flows, so
    // that every step of a curve stays bounded (SPEC-0015 decision D24).
    let total = num::total(pvs.iter().copied())
        .map_err(|_| error::beyond_range("/cash_flows", &[rate_field]))?;
    ex.convention(num::total_convention(
        "the present value",
        PRESENT_VALUES_SHOWN,
    ));
    ex.step("Present value", "Σ present values", total);
    if !not_computed.is_empty() {
        ex.convention(error::discount_factors_not_computed_convention(
            not_computed.len(),
        ));
        ex.not_computed(not_computed);
    }
    used.report(&mut ex);
    Ok((
        PresentValueOutput {
            present_value: total,
            discount_factors: dfs,
            present_values: pvs,
        },
        ex,
    ))
}

// ---------------------------------------------------------------- dated flows

/// An amount paid or received on a date.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DatedCashFlow {
    /// Date of the flow (ISO 8601).
    pub date: Date,
    /// Amount in currency units; negative for payments, positive for receipts.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub amount: Decimal,
}

/// Input of `tvm.xnpv`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct XnpvInput {
    /// Annual discount rate, decimal fraction (0.09 = 9%), quoted with `compounding`.
    pub rate: Decimal,
    /// Dated cash flows, in any order.
    pub cash_flows: Vec<DatedCashFlow>,
    /// Date at which the value is computed. Default: the earliest flow date (ECMA-376 XNPV).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valuation_date: Option<Date>,
    /// Day count for the time between dates. Default: `act_365_fixed` (ECMA-376 XNPV).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day_count: Option<DayCount>,
    /// Compounding of `rate`. Default: `annual` (ECMA-376 XNPV).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compounding: Option<Compounding>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DatedFlowValue {
    /// Date of the flow (ISO 8601).
    pub date: Date,
    /// Time from the valuation date in years: the exact ratio of the day count rounded once to
    /// a decimal (at most 28 decimal places and a 96-bit mantissa, so fewer decimal places above
    /// about 7.92 years). The discount factor and the present value use the exact ratio, which
    /// `explain` writes (SPEC-0015 decision D23).
    pub year_fraction: Decimal,
    /// Discount factor from the date of the flow to the valuation date. `null` when the factor
    /// exceeds the decimal range, about 7.9 × 10^28, while the present value of the flow fits:
    /// it is then listed in `diagnostics.not_computed` with the reason code `out_of_range`
    /// (SPEC-0015 decision D27).
    pub discount_factor: Option<Decimal>,
    /// Value of the flow at the valuation date, in currency units, computed from the exact
    /// factor.
    pub present_value: Decimal,
}

/// Output of `tvm.xnpv`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct XnpvOutput {
    /// Net present value at the valuation date, in currency units: the exact sum of the
    /// `present_value` of each flow, rounded once.
    pub xnpv: Decimal,
    /// Valuation date used: the given one, or the earliest flow date (ISO 8601).
    pub valuation_date: Date,
    /// Year fraction, discount factor and present value of each flow, in input order.
    pub flows: Vec<DatedFlowValue>,
}

/// Year fractions of each flow from the valuation date (SPEC-0002 R6, R7), with the day-count
/// calculation of each one for the audit trail.
pub(crate) struct TimeAxis {
    pub valuation_date: Date,
    /// The year fractions rounded once, as reported.
    pub times: Vec<Decimal>,
    /// The exact ratios of the day count, which the compounding factors take (SPEC-0015
    /// decision D23).
    pub ratios: Vec<YearRatio>,
    pub formulas: Vec<String>,
}

pub(crate) fn time_axis(
    flows: &[DatedCashFlow],
    valuation_date: Option<Date>,
    day_count: DayCount,
) -> Result<TimeAxis> {
    let earliest = flows
        .iter()
        .map(|f| f.date)
        .min()
        .ok_or(FairmarkError::EmptyCashFlows)?;
    let v = valuation_date.unwrap_or(earliest);
    let mut times = Vec::with_capacity(flows.len());
    let mut ratios = Vec::with_capacity(flows.len());
    let mut formulas = Vec::with_capacity(flows.len());
    // Every flow dated before the valuation date is reported (ADR 0014 G5).
    let mut found = Found::new();
    for (i, f) in flows.iter().enumerate() {
        if f.date < v {
            let at = format!("/cash_flows/{i}/date");
            found.push(
                FairmarkError::FlowBeforeValuationDate {
                    date: f.date.to_string(),
                    valuation_date: v.to_string(),
                }
                .at(at.clone(), Reason::Range)
                .between([at, "/valuation_date".to_owned()]),
            );
            continue;
        }
        let (t, formula, ratio) = day_count.year_fraction_exact(v, f.date)?;
        times.push(t);
        ratios.push(ratio);
        formulas.push(formula);
    }
    found.finish()?;
    Ok(TimeAxis {
        valuation_date: v,
        times,
        ratios,
        formulas,
    })
}

/// The compounding factor of each dated flow at `rate` with compounding `c`: one basis for
/// the rate, so the base and its logarithm are formed once, then the factor of the exact
/// year fraction of each flow (SPEC-0015 R5, rules 5 and 6, decision D23). `each` receives
/// the flow, its year fraction as reported, its exact ratio and its factor, in the order of
/// the flows. `tvm.xnpv` and the function of the solver of `tvm.xirr` both walk the flows
/// this way (R10).
fn for_each_dated_flow(
    rate: Decimal,
    c: Compounding,
    flows: &[DatedCashFlow],
    axis: &TimeAxis,
    mut each: impl FnMut(&DatedCashFlow, Decimal, &YearRatio, &CompoundingFactor) -> Result<()>,
) -> Result<()> {
    let basis = Basis::new(rate, c.per_year())?;
    for ((f, t), ratio) in flows.iter().zip(&axis.times).zip(&axis.ratios) {
        each(f, *t, ratio, &basis.factor_of_ratio(ratio)?)?;
    }
    Ok(())
}

/// XNPV at `rate` from the shared function, and `Σ t · PV_t` when `slope` is asked for, with
/// the reported year fractions `t`: the slope only steers Newton's method.
fn dated_sum(
    rate: Decimal,
    c: Compounding,
    flows: &[DatedCashFlow],
    axis: &TimeAxis,
    slope: bool,
) -> Result<PresentValueSum> {
    let mut sum = PresentValueSum::default();
    for_each_dated_flow(rate, c, flows, axis, |f, t, _, factor| {
        sum.add(shared::value(f.amount, factor)?, t, slope)
    })?;
    Ok(sum)
}

/// The function the solver of `tvm.xirr` sets to zero: the XNPV of `tvm.xnpv`, the same
/// number.
fn dated_npv(
    rate: Decimal,
    c: Compounding,
    flows: &[DatedCashFlow],
    axis: &TimeAxis,
) -> Result<Decimal> {
    dated_sum(rate, c, flows, axis, false)?.total()
}

/// The XNPV that `tvm.xirr` sets to zero and checks at the rate found, located
/// (`search_value`).
fn xirr_npv(
    rate: Decimal,
    c: Compounding,
    flows: &[DatedCashFlow],
    axis: &TimeAxis,
) -> Result<Decimal> {
    search_value(dated_npv(rate, c, flows, axis))
}

/// The XNPV and its slope in the rate: `−Σ t · PV_t / (1 + r / m)`, or `−Σ t · PV_t` with
/// continuous compounding, for Newton's method.
fn dated_npv_and_slope(
    rate: Decimal,
    c: Compounding,
    flows: &[DatedCashFlow],
    axis: &TimeAxis,
) -> Result<(Decimal, Decimal)> {
    let sum = dated_sum(rate, c, flows, axis, true)?;
    let base = match c.per_year() {
        Some(m) => shared::period_base(rate, m)?,
        None => Decimal::ONE,
    };
    Ok((sum.total()?, sum.slope(base)?))
}

/// The flows of one instant: the flows whose year fractions from the valuation date are equal,
/// exactly, under the day count (SPEC-0016 R23).
pub(crate) struct Instant {
    /// The indices in `/cash_flows` of the flows of the instant, in input order.
    pub members: Vec<usize>,
    /// The net of their amounts: their exact sum rounded once ([`num::total`], SPEC-0016 R43).
    /// The amounts have at most 28 decimal places, so a net that is not zero never rounds to 0
    /// and keeps the sign of the exact net.
    pub amount: Decimal,
}

/// The flows netted by instant, in time order: the one netting of `tvm.xirr` and `tvm.xmirr`
/// (SPEC-0016 R23, A-D1). Under 30/360 two different dates can be one instant (the 30th and
/// the 31st of a month), so netting is on the exact year fraction, not on the date; the
/// sign-change count of `tvm.xirr` must describe the function that is solved. Each net is the
/// exact sum of the amounts rounded once (SPEC-0016 R43): only the net can exceed the decimal
/// range, never a partial sum; it is then a bare `FM-E008`, which the method locates.
pub(crate) fn net_by_instant(flows: &[DatedCashFlow], axis: &TimeAxis) -> Result<Vec<Instant>> {
    let times: Vec<Exact> = axis
        .ratios
        .iter()
        .map(|r| {
            r.exact()
                .ok_or(FairmarkError::Internal("a year fraction over zero days"))
        })
        .collect::<Result<_>>()?;
    let mut order: Vec<usize> = (0..flows.len()).collect();
    // A stable sort: the flows of one instant stay in input order.
    order.sort_by(|a, b| times[*a].compare(&times[*b]));
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for i in order {
        match groups.last_mut() {
            Some(last) if times[last[0]].compare(&times[i]).is_eq() => last.push(i),
            _ => groups.push(vec![i]),
        }
    }
    groups
        .into_iter()
        .map(|members| {
            let amount = num::total(members.iter().map(|&i| flows[i].amount))?;
            Ok(Instant { members, amount })
        })
        .collect()
}

/// `FM-E006` of dated flows that have both signs as given and lose one when the flows of one
/// instant are netted (SPEC-0016 R47), the one report of `tvm.xirr` and `tvm.xmirr`. `groups`
/// are the indices of the flows of each instant. Only an instant whose flows have both signs can
/// have lost a sign by the netting, so only those are named (second review S1): the pointers are
/// the dates of their flows, then the day count when it was given; the fix names the dates and,
/// when such an instant holds two dates, the day count that makes them one instant.
pub(crate) fn netted_sign_change<'a>(
    flows: &[DatedCashFlow],
    groups: impl IntoIterator<Item = &'a [usize]>,
    day_count_given: bool,
) -> FairmarkError {
    let mut pointers = Vec::new();
    let (mut instants, mut spans_dates) = (Vec::new(), false);
    let both_signs = |members: &&[usize]| {
        members.iter().any(|&i| flows[i].amount > Decimal::ZERO)
            && members.iter().any(|&i| flows[i].amount < Decimal::ZERO)
    };
    for members in groups.into_iter().filter(both_signs) {
        pointers.extend(members.iter().map(|i| format!("/cash_flows/{i}/date")));
        let mut dates: Vec<Date> = members.iter().map(|&i| flows[i].date).collect();
        dates.sort();
        dates.dedup();
        spans_dates |= dates.len() > 1;
        instants.push(
            dates
                .iter()
                .map(Date::to_string)
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    if day_count_given {
        pointers.push("/day_count".to_owned());
    }
    let mut fix = format!(
        "the flows of {} are one instant under the day count and are netted: give flows of both \
         signs at different instants",
        instants.join("; ")
    );
    if spans_dates {
        fix.push_str(
            ", or a day count (`/day_count`) under which these dates are different instants",
        );
    }
    FairmarkError::NoSignChange { netted: true }
        .between(pointers)
        .fix(fix)
}

/// `FM-E005` of `tvm.xirr` located at a flow (SPEC-0016 R49, second audit A2 of #557): the first
/// flow of an instant of several flows whose present value leaves the decimal range at a rate
/// the solver tries (the grid, in its order), so that the solver could not evaluate the XNPV
/// there although the net of the instant could be. `None` when no such flow exists.
fn member_beyond_range(
    flows: &[DatedCashFlow],
    instants: &[Vec<usize>],
    nets: &[Decimal],
    axis: &TimeAxis,
    c: Compounding,
    grid: &[Decimal],
) -> Option<FairmarkError> {
    let netted: Vec<(&Vec<usize>, Decimal)> = instants
        .iter()
        .zip(nets)
        .filter(|(members, _)| members.len() > 1)
        .map(|(members, net)| (members, *net))
        .collect();
    for rate in grid {
        let Ok(basis) = Basis::new(*rate, c.per_year()) else {
            continue;
        };
        for (members, net) in &netted {
            let mut sorted = (*members).clone();
            sorted.sort_unstable();
            let beyond = sorted.iter().find(|&&i| {
                basis
                    .factor_of_ratio(&axis.ratios[i])
                    .map_or(true, |factor| {
                        shared::value(flows[i].amount, &factor).is_err()
                    })
            });
            if let Some(&i) = beyond {
                let mut dates: Vec<Date> = members.iter().map(|&j| flows[j].date).collect();
                dates.sort();
                dates.dedup();
                let dates = dates
                    .iter()
                    .map(Date::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                let pointer = format!("/cash_flows/{i}/amount");
                return Some(
                    FairmarkError::NoConvergence {
                        solver: "XIRR",
                        iterations: IRR_MAX_ITERATIONS,
                        cause: Some(format!(
                            "the present value of the flow at `{pointer}`, one of the {} flows \
                             of {dates}, leaves the decimal range at the trial rates, so the \
                             solver cannot evaluate the XNPV there",
                            members.len()
                        )),
                    }
                    .between([pointer])
                    .fix(format!(
                        "give the flows of {dates} netted in one amount ({}) in `/cash_flows`: \
                         their net keeps the value of the instant and lets the solver evaluate \
                         the XNPV at those rates",
                        text(*net)
                    )),
                );
            }
        }
    }
    None
}

/// The compounding factor of a time `t` as the formula of a method writes it, with the
/// numbers substituted: `(1 + r)^t`, `(1 + r / m)^(m × t)` or `e^(r × t)`. The divisor of a
/// present value of `tvm.npv` and `tvm.xnpv` (SPEC-0015 R9); a dated flow writes its exact
/// year fraction, `177 / 365` (decision D23).
fn dated_divisor(rate: Decimal, c: Compounding, t: &Time) -> String {
    let in_product = shared::time_text(t, true);
    match c.per_year() {
        Some(1) => shared::power_of_time(&format!("(1 + {})", text(rate)), t),
        Some(m) => format!("(1 + {rate} / {m})^({m} × {in_product})", rate = text(rate)),
        None => format!("e^({rate} × {in_product})", rate = text(rate)),
    }
}

/// The discount factor written out with the numbers substituted: `1 / ` the divisor, or
/// `e^(−r × t)` with continuous compounding.
fn discount_formula(rate: Decimal, c: Compounding, t: &Time) -> String {
    match c.per_year() {
        Some(_) => format!("1 / {}", dated_divisor(rate, c, t)),
        None => format!(
            "e^(−{rate} × {t})",
            rate = text(rate),
            t = shared::time_text(t, true)
        ),
    }
}

/// The day count of the dated methods when none is given: Actual/365 (Fixed), the ECMA-376
/// default of XNPV and XIRR. One definition for `tvm.xnpv`, `tvm.xirr` and `tvm.xmirr`
/// (SPEC-0016 R36).
pub(crate) const DEFAULT_DAY_COUNT: DayCount = DayCount::Act365Fixed;

/// The compounding of the dated methods when none is given: annual, the ECMA-376 default.
pub(crate) const DEFAULT_COMPOUNDING: Compounding = Compounding::Annual;

/// Why the dated methods default to [`DEFAULT_DAY_COUNT`].
pub(crate) const DAY_COUNT_REASON: &str = "the day count of ECMA-376 XNPV and XIRR";

/// Why the dated methods default to [`DEFAULT_COMPOUNDING`].
pub(crate) const COMPOUNDING_REASON: &str = "effective annual rates, as ECMA-376 XNPV and XIRR";

/// The day count and the compounding of a dated method not given, reported and not written
/// into the input (issue #604).
fn dated_defaults(dc: &Option<DayCount>, c: &Option<Compounding>) -> [Option<DefaultApplied>; 2] {
    [
        DefaultApplied::when_absent(dc, "/day_count", &DEFAULT_DAY_COUNT, DAY_COUNT_REASON),
        DefaultApplied::when_absent(c, "/compounding", &DEFAULT_COMPOUNDING, COMPOUNDING_REASON),
    ]
}

/// The starting point of Newton's method not given, reported and not written into the input
/// (issue #604).
fn guess_default(guess: &Option<Decimal>, reason: &str) -> Option<DefaultApplied> {
    DefaultApplied::decimal_when_absent(guess, "/guess", DEFAULT_GUESS, reason)
}

/// Reports day count and compounding, marking ECMA-376 defaults, and returns them.
fn dated_conventions(
    ex: &mut Explain,
    dc: Option<DayCount>,
    c: Option<Compounding>,
) -> (DayCount, Compounding) {
    let mark = |given: bool| if given { "given" } else { "default, ECMA-376" };
    let day_count = dc.unwrap_or(DEFAULT_DAY_COUNT);
    let compounding = c.unwrap_or(DEFAULT_COMPOUNDING);
    ex.convention(format!(
        "day count: {} ({})",
        day_count.label(),
        mark(dc.is_some())
    ));
    ex.convention(format!(
        "rate quoted with {} ({})",
        compounding.label(),
        mark(c.is_some())
    ));
    (day_count, compounding)
}

/// An error on `field` whose domain depends on the compounding: a given compounding is the
/// other side of the rule (`pointers`); the default (annual) is read, never named, since the
/// input holds no such field (ADR 0014 G5, review round 6).
fn with_compounding(e: FairmarkError, field: &str, given: Option<Compounding>) -> FairmarkError {
    match given {
        Some(_) => e.between([field, "/compounding"]),
        None => e.reads(["/compounding"]),
    }
}

/// Every input error of `xnpv`, without computing (ADR 0014 G5): the dates, then the rate.
fn check_xnpv(input: &XnpvInput) -> Result<()> {
    let mut ex = Explain::new("");
    let (dc, c) = dated_conventions(&mut ex, input.day_count, input.compounding);
    let mut found = Found::new();
    found.check(time_axis(&input.cash_flows, input.valuation_date, dc).map(|_| ()));
    found.check(rates::check_rate(input.rate, c).map_err(|e| {
        // The domain of the rate depends on its compounding (a continuous rate may be
        // -2), given or annual by default; a default is read, never named.
        with_compounding(
            rate_field("/rate", c.per_year())(e),
            "/rate",
            input.compounding,
        )
    }));
    found.finish()
}

pub fn xnpv(input: &XnpvInput) -> Result<(XnpvOutput, Explain)> {
    let mut ex = Explain::new(
        "XNPV = Σ CF_j / (1 + r/m)^(m t_j), or Σ CF_j / e^(r t_j) with continuous compounding, \
         t_j = year fraction(valuation date, d_j); DF_j = 1 / (1 + r/m)^(m t_j)",
    );
    let (dc, c) = dated_conventions(&mut ex, input.day_count, input.compounding);
    check_xnpv(input)?;
    let axis = Some(time_axis(&input.cash_flows, input.valuation_date, dc)?);
    let axis = axis.ok_or(FairmarkError::Internal("time axis not checked"))?;
    let v = axis.valuation_date;
    ex.convention(match input.valuation_date {
        Some(_) => format!("valuation date {v} (given)"),
        None => format!(
            "valuation date {v}: earliest flow date (default; ECMA-376 uses the first listed \
             flow and rejects earlier ones, which gives the same value whenever it is valid)"
        ),
    });
    let mut flows = Vec::with_capacity(axis.times.len());
    let mut formulas = axis.formulas.iter();
    let mut sum = PresentValueSum::default();
    let mut used = BuildingBlocks::default();
    let mut not_computed = Vec::new();
    for_each_dated_flow(
        input.rate,
        c,
        &input.cash_flows,
        &axis,
        |f, t, ratio, factor| {
            let j = flows.len();
            let exact = Time::Ratio(*ratio);
            let yf_formula = formulas.next().ok_or(FairmarkError::Internal(
                "a year fraction without its formula",
            ))?;
            ex.step(format!("Year fraction, {}", f.date), yf_formula.clone(), t);
            // The discount factor and the present value are two values of one factor, each
            // rounded once (SPEC-0015 R8, R9): the present value is never the amount times the
            // rounded discount factor. A factor beyond the decimal range while the present
            // value fits is `null` and listed (decision D27); a present value or the sum
            // beyond it names the flows, then the rate.
            let df = shared::representable(shared::discount_factor(factor))?.map(|df| {
                shared::Reported {
                    formula: discount_formula(input.rate, c, &exact),
                    ..df
                }
            });
            match &df {
                Some(df) => shared::step(&mut ex, format!("Discount factor, {}", f.date), df),
                None => not_computed.push(NotComputed::out_of_range(
                    format!("/value/flows/{j}/discount_factor"),
                    error::discount_factor_not_computed_reason(&format!("the flow of {}", f.date)),
                    &["/rate"],
                )),
            }
            let pv =
                shared::present_value_over(f.amount, factor, dated_divisor(input.rate, c, &exact))
                    .map_err(error::locate_overflow(
                        &format!("/cash_flows/{j}/amount"),
                        &["/rate"],
                    ))?;
            shared::step(&mut ex, format!("Present value, {}", f.date), &pv);
            used = used.and(shared::blocks(factor));
            sum.add(pv.value, t, false)?;
            flows.push(DatedFlowValue {
                date: f.date,
                year_fraction: t,
                discount_factor: df.map(|df| df.value),
                present_value: pv.value,
            });
            Ok(())
        },
    )
    .map_err(rate_field("/rate", c.per_year()))?;
    // The totals rule (SPEC-0016 R42): the exact sum of the present values shown, rounded once;
    // only the total can exceed the range. Written with its terms (R41), as in `tvm.npv`.
    let total = sum
        .total()
        .map_err(error::locate_overflow("/cash_flows", &["/rate"]))?;
    ex.convention(num::total_convention("the XNPV", PRESENT_VALUES_SHOWN));
    let present_values: Vec<Decimal> = flows.iter().map(|f| f.present_value).collect();
    sum_step(&mut ex, "Net present value", &present_values, total);
    if !not_computed.is_empty() {
        ex.convention(error::discount_factors_not_computed_convention(
            not_computed.len(),
        ));
        ex.not_computed(not_computed);
    }
    used.report(&mut ex);
    Ok((
        XnpvOutput {
            xnpv: total,
            valuation_date: v,
            flows,
        },
        ex,
    ))
}

/// Input of `tvm.xirr`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct XirrInput {
    /// Dated cash flows, in any order; at least one positive and one negative amount.
    pub cash_flows: Vec<DatedCashFlow>,
    /// Day count for the time between dates. Default: `act_365_fixed` (ECMA-376 XIRR).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day_count: Option<DayCount>,
    /// Compounding of the returned rate. Default: `annual` (ECMA-376 XIRR).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compounding: Option<Compounding>,
    /// Starting point for Newton's method, annual decimal fraction in the compounding of the
    /// result, greater than -m, with m the compounding periods a year (-1 annual, -2
    /// semi-annual, -3 four-monthly, -4 quarterly, -6 bimonthly, -12 monthly; no bound for
    /// continuous). Default: 0.10 (ECMA-376 XIRR).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guess: Option<Decimal>,
}

/// Output of `tvm.xirr`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct XirrOutput {
    /// Annual rate at which XNPV is zero, decimal fraction, with the chosen compounding.
    pub xirr: Decimal,
    /// True when no other rate can solve the equation (see `explain.conventions`).
    pub uniqueness_verified: bool,
    /// XNPV at the returned rate (should be about zero).
    pub xnpv_at_xirr: Decimal,
    /// The solver that produced the rate: `newton`, `bisection` or `grid_exact_root`.
    pub solver: IrrSolver,
    /// Iterations of the solver that produced the rate (0 for an exact grid root).
    pub iterations: u32,
    /// Stopping tolerance on the rate step, decimal fraction (1e-18).
    pub tolerance: Decimal,
}

/// What `check_xirr` resolved: the time axis, the flows netted by time and the guess.
struct XirrChecked {
    axis: TimeAxis,
    netted: Vec<Decimal>,
    /// The indices in `/cash_flows` of the flows of each instant, in time order.
    instants: Vec<Vec<usize>>,
    guess: Decimal,
}

/// Every input error of `xirr`, without computing the rate (ADR 0014 G5): the dates, the
/// signs (as given and after netting the flows of one date), then the guess. On success, what
/// it resolved, so that the calculation does not resolve it again (#404).
fn check_xirr(input: &XirrInput) -> Result<XirrChecked> {
    let flows = &input.cash_flows;
    if flows.is_empty() {
        return Err(FairmarkError::EmptyCashFlows);
    }
    let mut ex = Explain::new("");
    let (dc, c) = dated_conventions(&mut ex, input.day_count, input.compounding);
    let axis = time_axis(flows, None, dc)?;
    // The flows of one time netted beyond the decimal range name the flows and the day count
    // given, which puts dates at one time (SPEC-0015 decision D27).
    let instants = net_by_instant(flows, &axis).map_err(|e| match e {
        FairmarkError::Overflow(_) => error::net_amount_beyond_range(
            "/cash_flows",
            if input.day_count.is_some() {
                &["/day_count"]
            } else {
                &[]
            },
        ),
        other => other,
    })?;
    let netted: Vec<Decimal> = instants.iter().map(|i| i.amount).collect();
    let mut found = Found::new();
    if require_sign_change(netted.iter(), true).is_err() {
        // Say whether the flows lacked a sign change as given or only after netting.
        let as_given = require_sign_change(flows.iter().map(|f| &f.amount), false);
        if found.check(as_given) {
            // Netting puts together the flows of one instant, which the day count decides.
            found.push(
                netted_sign_change(
                    flows,
                    instants.iter().map(|i| i.members.as_slice()),
                    input.day_count.is_some(),
                )
                .reads(["/day_count"]),
            );
        }
    }
    let start = input.guess.unwrap_or(DEFAULT_GUESS);
    // The domain of the guess depends on the compounding of the result.
    found
        .check(check_guess(start, c).map_err(|e| with_compounding(e, "/guess", input.compounding)));
    found.finish().map(|()| XirrChecked {
        axis,
        netted,
        instants: instants.into_iter().map(|i| i.members).collect(),
        guess: start,
    })
}

pub fn xirr(input: &XirrInput) -> Result<(XirrOutput, Explain)> {
    let flows = &input.cash_flows;
    let XirrChecked {
        axis,
        netted,
        instants,
        guess: checked_guess,
    } = check_xirr(input)?;
    let mut ex = Explain::new(
        "find r such that Σ CF_j / (1 + r/m)^(m t_j) = 0, or Σ CF_j / e^(r t_j) = 0 with \
         continuous compounding",
    );
    let (_, c) = dated_conventions(&mut ex, input.day_count, input.compounding);
    let v = axis.valuation_date;
    for ((f, t), formula) in flows.iter().zip(&axis.times).zip(&axis.formulas) {
        ex.step(format!("Year fraction, {}", f.date), formula.clone(), *t);
    }
    ex.convention(format!("times measured from the earliest flow date {v}"));
    ex.convention(SOLVED_XNPV);
    solver_conventions(
        &mut ex,
        "effective annual rates, each expressed in the compounding of the result",
        c,
    );
    // The guess was checked with the inputs (issue #190); the convention reports it.
    guess_convention(&mut ex, input.guess);
    let guess = checked_guess;
    let grid = solver_grid_for(c)?;
    let sol = solve_rate(
        "XIRR",
        |r| xirr_npv(r, c, flows, &axis),
        |r| dated_npv_and_slope(r, c, flows, &axis),
        guess,
        c,
        sign_changes(netted.iter()),
        &grid,
    )
    .map_err(|e| match e {
        // The function solved is the XNPV of the flows as given (SPEC-0015 R10): a flow of an
        // instant whose present value leaves the decimal range at the trial rates is named,
        // with the way out (SPEC-0016 R49).
        FairmarkError::NoConvergence { .. } => {
            member_beyond_range(flows, &instants, &netted, &axis, c, &grid).unwrap_or(e)
        }
        other => other,
    })?;
    ex.convention(sol.uniqueness.clone());
    let check = xirr_npv(sol.rate, c, flows, &axis)?;
    sol.location_steps(&mut ex, "XNPV");
    ex.step(
        "Internal rate of return (dated flows)",
        format!("{}, {} iterations", sol.solver.name(), sol.iterations),
        sol.rate,
    );
    ex.step(
        "XNPV at XIRR (check)",
        format!("XNPV({})", text(sol.rate)),
        check,
    );
    Ok((
        XirrOutput {
            xirr: sol.rate,
            uniqueness_verified: sol.unique,
            xnpv_at_xirr: check,
            solver: sol.solver,
            iterations: sol.iterations,
            tolerance: IRR_TOLERANCE,
        },
        ex,
    ))
}

// ---------------------------------------------------------------- MIRR

/// Input of `tvm.mirr`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MirrInput {
    /// Periodic cash flows in currency units; the first one occurs at t = 0. At least one
    /// positive and one negative.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub cash_flows: Vec<Decimal>,
    /// Rate paid on the money invested (applied to negative flows), decimal fraction per period.
    pub finance_rate: Decimal,
    /// Rate earned on reinvested positive flows, decimal fraction per period.
    pub reinvest_rate: Decimal,
}

/// Output of `tvm.mirr`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct MirrOutput {
    /// Modified internal rate of return per period.
    pub mirr: Decimal,
    /// Present value at t = 0 of the negative flows, at the finance rate.
    pub pv_negative_flows: Decimal,
    /// Value at t = n of the positive flows, at the reinvestment rate.
    pub fv_positive_flows: Decimal,
}

/// Every input error of `mirr`, without computing (ADR 0014 G5).
fn check_mirr(input: &MirrInput) -> Result<()> {
    let cfs = &input.cash_flows;
    // Every input error is reported (ADR 0014 G5); the signs are checked on two flows or more.
    let mut found = Found::new();
    if cfs.len() < 2 {
        found.push(at_least_two_flows("MIRR"));
    } else {
        found.check(require_sign_change(cfs.iter(), false));
    }
    found.check(check_compounded_rate(input.finance_rate, "/finance_rate"));
    found.check(check_compounded_rate(input.reinvest_rate, "/reinvest_rate"));
    found.finish()
}

pub fn mirr(input: &MirrInput) -> Result<(MirrOutput, Explain)> {
    let cfs = &input.cash_flows;
    check_mirr(input)?;
    let n = (cfs.len() - 1) as i64;
    let mut ex = Explain::new("MIRR = (FV of positive flows / −PV of negative flows)^(1/n) − 1");
    ex.convention("cash_flows[0] occurs at t = 0");
    ex.convention("negative flows discounted to t = 0 at the finance rate");
    ex.convention("positive flows compounded to t = n at the reinvestment rate (ECMA-376 MIRR)");
    ex.convention(SUMS_ROUNDED_ONCE);
    ex.convention(GROWTH_BEFORE_ROUNDING);
    let (mut held_neg, mut held_pos) = (ValueSum::default(), ValueSum::default());
    let (mut neg_terms, mut pos_terms) = (Vec::new(), Vec::new());
    // Each flow is divided or multiplied by its exact compounding factor and rounded once,
    // by the shared function (SPEC-0015 R5, decision D13).
    // A value beyond the decimal range names the flow, or the flows for a sum, then the rate
    // that moves it (SPEC-0015 decision D27).
    let finance = ["/finance_rate"];
    let reinvest = ["/reinvest_rate"];
    for (t, cf) in cfs.iter().enumerate() {
        let at = format!("/cash_flows/{t}");
        let t = t as i64;
        if *cf < Decimal::ZERO {
            let factor = CompoundingFactor::periodic(input.finance_rate, Decimal::from(t))?;
            let v = shared::present_value(*cf, &factor)
                .map_err(|_| error::beyond_range(&at, &finance))?;
            held_neg.add(*cf, &factor, true);
            shared::step(
                &mut ex,
                format!("PV at t = 0 of the flow at t = {t} (finance rate)"),
                &v,
            );
            neg_terms.push(v.value);
        } else if *cf > Decimal::ZERO {
            let factor = CompoundingFactor::periodic(input.reinvest_rate, Decimal::from(n - t))?;
            let v = shared::compounded(*cf, &factor)
                .map_err(|_| error::beyond_range(&at, &reinvest))?;
            held_pos.add(*cf, &factor, false);
            shared::step(
                &mut ex,
                format!("FV at t = {n} of the flow at t = {t} (reinvestment rate)"),
                &v,
            );
            pos_terms.push(v.value);
        }
    }
    // Each sum shown is the exact sum rounded once (class 1, SPEC-0015 R20).
    let (pv_neg, pv_below) = shared::sum_shown(&held_neg, "sum")
        .map_err(|_| error::beyond_range("/cash_flows", &finance))?;
    let (fv_pos, fv_below) = shared::sum_shown(&held_pos, "sum")
        .map_err(|_| error::beyond_range("/cash_flows", &reinvest))?;
    // The sums written with their terms through the shared helper, as `tvm.xmirr` writes them
    // (SPEC-0016 R31, review 5 of #557).
    sum_step(
        &mut ex,
        sum_label("PV of negative flows at the finance rate", pv_below),
        &neg_terms,
        pv_neg,
    );
    sum_step(
        &mut ex,
        sum_label("FV of positive flows at the reinvestment rate", fv_below),
        &pos_terms,
        fv_pos,
    );
    // (FV / −PV)^(1/n) − 1 from the sums before their rounding, rounded once (class 3,
    // SPEC-0015 R20): the root of `rates`, never the quotient of the sums shown.
    let periods = Exact::of(Decimal::from(n));
    let rate =
        modified_rate(&held_pos, &held_neg, &periods, Compounding::Annual).map_err(|_| {
            error::named_beyond_range(
                error::exceeds!("the modified internal rate of return"),
                "the modified internal rate of return",
                "/cash_flows",
                &["/finance_rate", "/reinvest_rate"],
            )
        })?;
    BuildingBlocks {
        exact: true,
        series: true,
    }
    .report(&mut ex);
    let root = RootOperands::new(
        (fv_pos, fv_below),
        (pv_neg, pv_below),
        &rate,
        &periods,
        Compounding::Annual,
    );
    let label = rate.label("Modified internal rate of return", &mut ex);
    ex.step(
        format!("{label}{}", root.note),
        format!("({} / {})^(1/{n}) − 1", root.fv, root.pv),
        rate.value,
    );
    Ok((
        MirrOutput {
            mirr: rate.value,
            pv_negative_flows: pv_neg,
            fv_positive_flows: fv_pos,
        },
        ex,
    ))
}

/// The two sums of the root of a MIRR as its step writes them (SPEC-0016 R46; review 2 and
/// second audit A1 of #557): every step is recomputable from what it writes (constitution II).
/// The sums shown are written with their numbers when the root of their quotient gives the rate
/// within one unit of its last digit. Otherwise the step writes symbols and its label says that
/// it takes the exact sums, as a step that divides by a growth kept exact says so (SPEC-0015
/// decision D24): a sum below the precision, shown as 0, is written `FV+` or `−PV−`; when
/// neither is, both are. The step never divides by a 0 shown, nor takes `ln(0 / x)`.
pub(crate) struct RootOperands {
    /// `FV+` as written: its value, or `FV+`.
    pub fv: String,
    /// `−PV−` as written: its value, or `−PV−`.
    pub pv: String,
    /// What the label adds, empty when both sums are written with their values.
    pub note: String,
}

impl RootOperands {
    /// The operands of the sums shown `fv` and `pv` (`pv` negative), each marked when it is
    /// below the precision, for the rate `rate` over `years` with the compounding `c`.
    pub(crate) fn new(
        (fv, fv_below): (Decimal, bool),
        (pv, pv_below): (Decimal, bool),
        rate: &ModifiedRate,
        years: &Exact,
        c: Compounding,
    ) -> Self {
        let written = |below: bool, value: Decimal, symbol: &str| {
            if below {
                symbol.to_owned()
            } else {
                text(value).to_string()
            }
        };
        if fv_below || pv_below {
            let notes: Vec<&str> = [
                (fv_below, "computed from the exact FV+"),
                (pv_below, "divided by the exact −PV−"),
            ]
            .into_iter()
            .filter_map(|(below, note)| below.then_some(note))
            .collect();
            return Self {
                fv: written(fv_below, fv, "FV+"),
                pv: written(pv_below, -pv, "−PV−"),
                note: format!(" ({})", notes.join("; ")),
            };
        }
        let recomputes = shown_sums_give(fv, pv, rate, years, c);
        Self {
            fv: written(!recomputes, fv, "FV+"),
            pv: written(!recomputes, -pv, "−PV−"),
            note: if recomputes {
                String::new()
            } else {
                " (computed from the exact FV+ and −PV−: the sums shown do not give the rate \
                 within one unit of its last digit)"
                    .to_owned()
            },
        }
    }
}

/// Whether the root of the quotient of the sums shown, computed as the rate is and rounded
/// once, is within one unit of the last digit of `rate` (second audit A1 of #557).
fn shown_sums_give(
    fv: Decimal,
    pv: Decimal,
    rate: &ModifiedRate,
    years: &Exact,
    c: Compounding,
) -> bool {
    let Some(growth) = Exact::of(fv).div(&Exact::of(-pv)) else {
        return false;
    };
    let recomputed = match rates::rate_of_growth(&growth, years, c) {
        Some(Rounded::Value(v)) => v,
        Some(Rounded::BelowPrecision) => Decimal::ZERO,
        _ => return false,
    };
    recomputed
        .checked_sub(rate.value)
        .is_some_and(|d| d.abs() <= num::unit_in_the_last_place(rate.value))
}

/// The convention of the sums shown by `tvm.mirr`, `tvm.xmirr` and `tvm.profitability_index`
/// (SPEC-0015 R20, SPEC-0016 R38).
pub(crate) const SUMS_ROUNDED_ONCE: &str = "each sum shown is the exact sum of the exact values, \
     rounded once: the correctly rounded value when every term is a whole number of compounding \
     periods (class 1), within one unit of the last digit otherwise (class 3); it can differ in \
     its last digit from the sum of the rounded terms written in its step";

/// The convention of SPEC-0015 R20, shared by `tvm.mirr` and `tvm.xmirr` (SPEC-0016 R24).
pub(crate) const GROWTH_BEFORE_ROUNDING: &str = "the growth FV+ / −PV− is the quotient of the two \
     sums before their rounding, never of the sums shown, held at 256 bits within 2^-196 of the \
     exact quotient; the rate is a root computed at 256 bits and rounded once (class 3): within \
     one unit of its last digit";

/// The rate of a modified internal rate of return, rounded once (SPEC-0015 R20, R21).
pub(crate) struct ModifiedRate {
    /// The rate; 0 when it is below the precision.
    pub value: Decimal,
    /// The rate is not zero and its magnitude is below half of 10^-28 (R21).
    pub below_precision: bool,
}

impl ModifiedRate {
    /// The label of the step of the rate, marked when the rate is below the precision, with
    /// the convention that says so (R21).
    pub(crate) fn label(&self, label: &str, ex: &mut Explain) -> String {
        if !self.below_precision {
            return label.to_owned();
        }
        ex.convention(format!(
            "the rate is not zero and is {BELOW_PRECISION_STEP}: shown as 0, never as beyond the \
             decimal range"
        ));
        format!("{label} ({BELOW_PRECISION_STEP})")
    }
}

/// Φ(q, T) of `tvm.mirr` (T the number of periods, annual) and `tvm.xmirr` (SPEC-0016 R24):
/// `q` the quotient of the sums before their rounding, the rate rounded once. Below the
/// precision it is 0 and says so; beyond the range, or with no growth to take a root of, it is a
/// bare `FM-E008`, which the method locates (SPEC-0015 R21, SPEC-0016 R27).
pub(crate) fn modified_rate(
    positive: &ValueSum,
    negative: &ValueSum,
    years: &Exact,
    c: Compounding,
) -> Result<ModifiedRate> {
    let overflow = FairmarkError::Overflow("modified internal rate of return");
    let growth = shared::growth_of(positive, negative).ok_or(overflow.clone())?;
    match rates::rate_of_growth(&growth, years, c).ok_or(overflow.clone())? {
        Rounded::Value(value) => Ok(ModifiedRate {
            value,
            below_precision: false,
        }),
        Rounded::BelowPrecision => Ok(ModifiedRate {
            value: Decimal::ZERO,
            below_precision: true,
        }),
        Rounded::BeyondRange => Err(overflow),
    }
}

/// The label of the step of a sum shown, marked when its exact value is not zero and below the
/// precision (SPEC-0015 R21).
pub(crate) fn sum_label(label: &str, below_precision: bool) -> String {
    if below_precision {
        format!("{label} ({BELOW_PRECISION_STEP})")
    } else {
        label.to_owned()
    }
}

// ---------------------------------------------------------------- annuities

/// Largest number of annuity payments accepted; defined once with the shared input checks.
pub use crate::input_checks::MAX_PERIODS;

fn growth_convention(growth: Option<Decimal>) -> String {
    match growth {
        Some(g) => format!("payment grows by {g} per period (given)", g = text(g)),
        None => "payment grows by 0 per period (default: level payments)".to_owned(),
    }
}

/// When the payments of an annuity or perpetuity occur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AnnuityTiming {
    /// Payments at the end of each period (first payment at t = 1).
    Ordinary,
    /// Payments at the beginning of each period (first payment at t = 0).
    Due,
}

/// Input of `tvm.annuity`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnnuityInput {
    /// First payment, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub payment: Decimal,
    /// Discount rate per period, decimal fraction.
    pub rate: Decimal,
    /// Number of payments, from 1 to 10000.
    pub periods: u32,
    /// Growth of the payment per period, decimal fraction. Default: 0 (level annuity).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth: Option<Decimal>,
    /// `ordinary` (end of period) or `due` (beginning of period).
    pub timing: AnnuityTiming,
}

/// Output of `tvm.annuity`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct AnnuityOutput {
    /// Present value at t = 0, in the currency units of the payment.
    pub present_value: Decimal,
    /// Value at t = n of the same payments, in the currency units of the payment: the
    /// present value carried forward by (1 + r)^n. Always present; `null` when it exceeds the
    /// decimal range, about 7.9 × 10^28, while the present value and the factor fit: it is
    /// then listed in `diagnostics.not_computed` with the reason code `out_of_range`
    /// (SPEC-0015 R14, decision D1).
    pub future_value: Option<Decimal>,
    /// Present value of a first payment of 1, a multiple of the payment.
    pub factor: Decimal,
}

/// Label of the annuity factor step, ordinary payments.
const ANNUITY_FACTOR_STEP: &str = "Annuity factor";
/// Label of the annuity factor step, payments due.
const ANNUITY_DUE_FACTOR_STEP: &str = "Annuity due factor";

/// The annuity of the shared function (`present_value.rs`): every value of an annuity, the
/// factor, the present value and the value at n, is one rational expression of the inputs,
/// computed exactly and rounded once (SPEC-0015 R11, R12, decision D16).
fn annuity_of(r: Decimal, g: Decimal, n: u32, timing: AnnuityTiming) -> shared::Annuity {
    shared::Annuity {
        rate: r,
        growth: g,
        periods: n,
        due: timing == AnnuityTiming::Due,
    }
}

/// The decimal of an annuity value and whether its exact value is below the precision (then
/// it is 0, its limit, SPEC-0015 R7); `None` beyond the decimal range. The refusals of the
/// shared function are the errors of the engine.
fn annuity_value(
    outcome: std::result::Result<shared::Outcome, shared::Refused>,
) -> Result<Option<(Decimal, bool)>> {
    Ok(match outcome?.rounded {
        Rounded::Value(value) => Some((value, false)),
        Rounded::BelowPrecision => Some((Decimal::ZERO, true)),
        Rounded::BeyondRange => None,
    })
}

/// `× (1 + r)` when the payments are due, nothing otherwise: the text that ends a formula.
fn due_text(r: Decimal, timing: AnnuityTiming) -> String {
    match timing {
        AnnuityTiming::Ordinary => String::new(),
        AnnuityTiming::Due => format!(" × (1 + {})", text(r)),
    }
}

/// The formula of the annuity factor with the numbers substituted: `n / (1 + r)` when
/// `r = g`, the closed form otherwise, `× (1 + r)` when due.
fn annuity_factor_text(r: Decimal, g: Decimal, n: u32, timing: AnnuityTiming) -> String {
    let ordinary = if r == g {
        format!("{n} / (1 + {r})", r = text(r))
    } else {
        format!(
            "[1 − ((1 + {g}) / (1 + {r}))^{n}] / ({r} − {g})",
            g = text(g),
            r = text(r)
        )
    };
    format!("{ordinary}{}", due_text(r, timing))
}

/// The formula of the value at n of a first payment of 1 with the numbers substituted:
/// `n × (1 + r)^(n − 1)` when `r = g`, `[(1 + r)^n − (1 + g)^n] / (r − g)` otherwise, `× (1 + r)`
/// when due.
fn accumulation_text(r: Decimal, g: Decimal, n: u32, timing: AnnuityTiming) -> String {
    let ordinary = if r == g {
        format!("{n} × (1 + {r})^{}", n.saturating_sub(1), r = text(r))
    } else {
        format!(
            "[(1 + {r})^{n} − (1 + {g})^{n}] / ({r} − {g})",
            g = text(g),
            r = text(r)
        )
    };
    format!("{ordinary}{}", due_text(r, timing))
}

/// Present value at t = 0 of a first payment of 1 growing at `g` for `n` periods at rate `r`
/// (the annuity factor), with the explain steps that compute it. Validates `n` (1 to
/// [`MAX_PERIODS`], `FM-E001`), `r` (`FM-E003`) and `g` (`FM-E001`). Shared by `tvm.annuity`,
/// `tv.limited_horizon` and the loans.
///
/// The whole factor is one rational expression, `[1 − ((1 + g)/(1 + r))^n] / (r − g)`
/// (`n / (1 + r)` when `r = g`, times `1 + r` when due), computed exactly and rounded once:
/// the correctly rounded value at every rate and growth, with no direct sum and no threshold
/// (SPEC-0015 R12, decision D16). When `((1 + g)/(1 + r))^n` is below the decimal precision
/// (about 10^−28) a step says so: the factor is then the perpetuity factor to within that
/// precision. A factor beyond the decimal range is `FM-E008`.
pub(crate) fn annuity_factor(
    r: Decimal,
    g: Decimal,
    n: u32,
    timing: AnnuityTiming,
) -> Result<(Decimal, Vec<Step>)> {
    check_periods(n, "/periods")?;
    let annuity = annuity_of(r, g, n, timing);
    let (factor, below_precision) =
        annuity_value(annuity.factor())?.ok_or(FairmarkError::Overflow("annuity factor"))?;
    let mut ex = Explain::new("");
    if r != g && annuity.ratio_power()?.rounded == Rounded::BelowPrecision {
        ex.step(
            UNDERFLOW_STEP,
            format!("((1 + {g}) / (1 + {r}))^{n}", g = text(g), r = text(r)),
            Decimal::ZERO,
        );
    }
    let label = match (timing, r == g) {
        (AnnuityTiming::Ordinary, false) => ANNUITY_FACTOR_STEP.to_owned(),
        (AnnuityTiming::Due, false) => ANNUITY_DUE_FACTOR_STEP.to_owned(),
        (AnnuityTiming::Ordinary, true) => format!("{ANNUITY_FACTOR_STEP} (r = g)"),
        (AnnuityTiming::Due, true) => format!("{ANNUITY_DUE_FACTOR_STEP} (r = g)"),
    };
    shared::step(
        &mut ex,
        label,
        &shared::Reported {
            value: factor,
            formula: annuity_factor_text(r, g, n, timing),
            below_precision,
        },
    );
    Ok((factor, ex.steps))
}

/// The present value of a first payment `payment` growing at `g` for `n` periods at `r`,
/// `payment × [1 − ((1 + g)/(1 + r))^n] / (r − g)` (`× (1 + r)` when due): one expression of
/// the inputs, computed exactly and rounded once (SPEC-0015 R12, decision D16), with the text
/// of the formula. `None` beyond the decimal range: the method reports it with its own
/// inputs (R13). Shared by `tvm.annuity` and `tv.limited_horizon`.
pub(crate) fn annuity_present_value(
    payment: Decimal,
    r: Decimal,
    g: Decimal,
    n: u32,
    timing: AnnuityTiming,
) -> Result<Option<shared::Reported>> {
    Ok(
        annuity_value(annuity_of(r, g, n, timing).present_value(payment))?.map(
            |(value, below_precision)| shared::Reported {
                value,
                formula: format!(
                    "{} × {}",
                    text(payment),
                    annuity_factor_text(r, g, n, timing)
                ),
                below_precision,
            },
        ),
    )
}

/// Every input error of `annuity`, without computing (ADR 0014 G5).
fn check_annuity(input: &AnnuityInput) -> Result<()> {
    let (r, g, n) = (
        input.rate,
        input.growth.unwrap_or(DEFAULT_GROWTH),
        input.periods,
    );
    // Every input error is reported (ADR 0014 G5), in the order of the checks.
    let mut found = Found::new();
    found.check(check_periods(n, "/periods"));
    found.check(check_rate(r, "/rate"));
    found.check(check_growth(g, "/growth"));
    found.finish()
}

/// The inputs given that set the size of a value of `tvm.annuity`, for the report of a
/// result beyond the range (SPEC-0015 R13) and the entry of a future value not computed
/// (R14): the rate, the growth when given (a default is never named, ADR 0014 G5) and the
/// payment.
fn annuity_size_inputs(input: &AnnuityInput) -> Vec<&'static str> {
    let mut inputs = vec!["/rate"];
    if input.growth.is_some() {
        inputs.push("/growth");
    }
    inputs.push("/payment");
    inputs
}

pub fn annuity(input: &AnnuityInput) -> Result<(AnnuityOutput, Explain)> {
    let (r, g, n) = (
        input.rate,
        input.growth.unwrap_or(DEFAULT_GROWTH),
        input.periods,
    );
    check_annuity(input)?;
    let size = annuity_size_inputs(input);
    // A value beyond the decimal range is refused for its own size (R13).
    let beyond = || error::beyond_range("/periods", &size);
    let (factor, steps) = annuity_factor(r, g, n, input.timing).map_err(|e| match e {
        FairmarkError::Overflow(_) => beyond(),
        other => rate_field("/rate", None)(other),
    })?;
    let mut ex = Explain::new(
        "PV = P × [1 − ((1 + g)/(1 + r))^n] / (r − g); P × n / (1 + r) when r = g; × (1 + r) if \
         due; FV = P × [(1 + r)^n − (1 + g)^n] / (r − g); P × n × (1 + r)^(n − 1) when r = g; \
         × (1 + r) if due",
    );
    ex.convention(match input.timing {
        AnnuityTiming::Ordinary => "ordinary annuity: payments at the end of each period",
        AnnuityTiming::Due => "annuity due: payments at the beginning of each period",
    });
    ex.convention(growth_convention(input.growth));
    ex.convention("future value at t = n for both timings");
    ex.steps.extend(steps);
    let annuity = annuity_of(r, g, n, input.timing);
    let payment = text(input.payment);
    let pv = annuity_present_value(input.payment, r, g, n, input.timing)?.ok_or_else(beyond)?;
    shared::step(&mut ex, "Present value", &pv);
    let pv = pv.value;
    let fv = match annuity_value(annuity.accumulation(input.payment))? {
        Some((fv, below_precision)) => {
            shared::step(
                &mut ex,
                "Future value at t = n",
                &shared::Reported {
                    value: fv,
                    formula: format!("{payment} × {}", accumulation_text(r, g, n, input.timing)),
                    below_precision,
                },
            );
            Some(fv)
        }
        // The present value and the factor fit: they are returned, and the future value is
        // reported as not computed, with the inputs to change (R14, decisions D1, D2, D6).
        None => {
            let mut inputs = vec!["/periods"];
            inputs.extend(&size);
            ex.not_computed([NotComputed::out_of_range(
                "/value/future_value",
                error::future_value_not_computed_reason(),
                &inputs,
            )]);
            ex.convention(error::future_value_not_computed_convention(
                input.growth.is_some(),
            ));
            None
        }
    };
    BuildingBlocks {
        exact: true,
        series: false,
    }
    .report(&mut ex);
    Ok((
        AnnuityOutput {
            present_value: pv,
            future_value: fv,
            factor,
        },
        ex,
    ))
}

/// Input of `tvm.perpetuity`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PerpetuityInput {
    /// First payment, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub payment: Decimal,
    /// Discount rate per period, decimal fraction; must exceed `growth`.
    pub rate: Decimal,
    /// Growth of the payment per period, decimal fraction, greater than -1. Default: 0 (level
    /// perpetuity).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth: Option<Decimal>,
    /// `ordinary` (first payment at t = 1) or `due` (first payment at t = 0).
    pub timing: AnnuityTiming,
}

/// Output of `tvm.perpetuity`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct PerpetuityOutput {
    /// Present value at t = 0.
    pub present_value: Decimal,
}

/// Every input error of `perpetuity`, without computing (ADR 0014 G5).
fn check_perpetuity(input: &PerpetuityInput) -> Result<()> {
    let (r, g) = (input.rate, input.growth.unwrap_or(DEFAULT_GROWTH));
    // Every input error is reported (ADR 0014 G5); the growth is compared with the rate only
    // when both are valid.
    let mut found = Found::new();
    found.check(check_compounded_rate(r, "/rate"));
    // With g ≤ -1 the payments alternate or vanish and the series diverges or is meaningless
    // (audit D6); the rule of `tvm.annuity`.
    found.check(check_growth(g, "/growth"));
    found.finish()?;
    if g >= r {
        let error = FairmarkError::GrowthNotBelowTerminalRate {
            growth_field: "/growth".to_owned(),
            growth: g,
            rate_field: "/rate".to_owned(),
            rate: r,
            converted_with: None,
        };
        // A growth left out is the default 0: the rate given is the field to correct.
        return Err(match input.growth {
            Some(_) => error,
            None => error
                .reads(["/growth"])
                .at("/rate", Reason::Range)
                .between(["/rate"])
                .expected(["a rate greater than the growth, 0 by default"])
                .fix("raise `rate` above 0, or give the `growth` of the payments"),
        });
    }
    Ok(())
}

pub fn perpetuity(input: &PerpetuityInput) -> Result<(PerpetuityOutput, Explain)> {
    let (r, g) = (input.rate, input.growth.unwrap_or(DEFAULT_GROWTH));
    check_perpetuity(input)?;
    let mut ex = Explain::new("PV = P / (r − g); × (1 + r) if due");
    ex.convention(match input.timing {
        AnnuityTiming::Ordinary => "first payment at the end of the first period",
        AnnuityTiming::Due => "first payment immediately (perpetuity due)",
    });
    ex.convention(growth_convention(input.growth));
    // A value beyond the decimal range names the payment, the rate and the growth given
    // (SPEC-0015 decision D27).
    let size: &[&str] = if input.growth.is_some() {
        &["/rate", "/growth"]
    } else {
        &["/rate"]
    };
    let beyond = || error::beyond_range("/payment", size);
    let located = |e: FairmarkError| match e {
        FairmarkError::Overflow(_) => beyond(),
        other => other,
    };
    ex.convention(num::formulas_convention(
        "the present value, ordinary and due",
    ));
    // P / (r − g) and PV × (1 + r), each computed exactly from the values its step writes and
    // rounded once: neither r − g nor 1 + r is rounded first (ADR 0019 decision 8).
    let mut pv = num::quotient(
        &Exact::of(input.payment),
        &Exact::of(r).sub(&Exact::of(g)),
        "division",
    )
    .map_err(located)?;
    ex.step(
        "Present value, ordinary",
        format!(
            "{} / ({r} − {g})",
            text(input.payment),
            r = text(r),
            g = operand(g)
        ),
        pv,
    );
    if input.timing == AnnuityTiming::Due {
        let due = num::grown(pv, r).map_err(located)?;
        ex.step(
            "Present value, due",
            format!("{pv} × (1 + {r})", pv = text(pv), r = operand(r)),
            due,
        );
        pv = due;
    }
    Ok((PerpetuityOutput { present_value: pv }, ex))
}

// ---------------------------------------------------------------- future value

/// Label of the step that reports ((1 + g)/(1 + r))^n below the decimal precision, taken as 0
/// (SPEC-0015 R7), with the one wording of that condition.
const UNDERFLOW_STEP: &str = concat!(
    "Growth-to-discount ratio to the power n (",
    crate::present_value::below_precision!(),
    ")"
);

/// The steps of [`annuity_factor`] for level payments (growth 0), relabelled with the level
/// formulas: same values, no `(1 + 0)` in the text. Used by the loan methods; `tvm.annuity`
/// keeps its own labels.
pub(crate) fn level_factor_steps(steps: Vec<Step>, r: Decimal, n: u32) -> Vec<Step> {
    let level = format!("[1 − (1 + {r})^−{n}] / {r}", r = text(r));
    steps
        .into_iter()
        .map(|step| {
            let (label, formula) = match step.label.as_str() {
                ANNUITY_FACTOR_STEP => {
                    ("Annuity factor (level payments)".to_owned(), level.clone())
                }
                ANNUITY_DUE_FACTOR_STEP => (
                    "Annuity due factor (level payments)".to_owned(),
                    format!("{level} × (1 + {r})", r = text(r)),
                ),
                UNDERFLOW_STEP => (
                    concat!(
                        "Discount factor of period n (",
                        crate::present_value::below_precision!(),
                        ")"
                    )
                    .to_owned(),
                    format!("(1 + {r})^−{n}", r = text(r)),
                ),
                _ => (step.label, step.formula),
            };
            Step {
                label,
                formula,
                value: step.value,
            }
        })
        .collect()
}

/// Input of `tvm.future_value`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FutureValueInput {
    /// Amount at t = 0, in currency units, accumulated to t = n. Default: 0. Give at least one
    /// of `present_value` and `payment`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub present_value: Option<Decimal>,
    /// Level payment of every period, in currency units. Default: 0. An amount of the same sign
    /// as the present value accumulates in the same direction; a negative amount is a
    /// withdrawal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub payment: Option<Decimal>,
    /// Rate per period, decimal fraction (0.01 = 1% per period). No annual-rate conversion: for
    /// an annual rate, convert it first (`rates.convert`) and divide by the periods per year.
    pub rate: Decimal,
    /// Number of periods, from 1 to 10000.
    pub periods: u32,
    /// `ordinary` (payments at the end of each period) or `due` (at the beginning).
    pub timing: AnnuityTiming,
}

/// Output of `tvm.future_value`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct FutureValueOutput {
    /// Value at t = n of the present amount and of the payments, in currency units.
    pub future_value: Decimal,
}

/// Every input error of `future_value`, without computing (ADR 0014 G5).
fn check_future_value(input: &FutureValueInput) -> Result<()> {
    let (r, n) = (input.rate, input.periods);
    // Every input error is reported (ADR 0014 G5), in the order of the checks.
    let mut found = Found::new();
    if input.present_value.is_none() && input.payment.is_none() {
        found.push(
            FairmarkError::InvalidInput(
                "give `present_value`, `payment` or both (each defaults to 0, but not both)"
                    .to_owned(),
            )
            .at("/present_value", Reason::Missing)
            .between(["/present_value", "/payment"]),
        );
    }
    found.check(check_periods(n, "/periods"));
    found.check(check_compounded_rate(r, "/rate"));
    found.finish()
}

/// The inputs given that set the size of the future value, for the report of a result
/// beyond the range (SPEC-0015 R13): the rate, then the payment and the present value when
/// given (a default is never named, ADR 0014 G5).
fn future_value_size_inputs(input: &FutureValueInput) -> Vec<&'static str> {
    let mut inputs = vec!["/rate"];
    if input.payment.is_some() {
        inputs.push("/payment");
    }
    if input.present_value.is_some() {
        inputs.push("/present_value");
    }
    inputs
}

/// The formula of the future value with the numbers substituted, one term for each amount
/// given: `PV × (1 + r)^n` and `A × [(1 + r)^n − 1] / r` (`× (1 + r)` if due); with the rate
/// zero, the limit form `PV + n × A`.
fn future_value_text(input: &FutureValueInput) -> String {
    let (r, n) = (input.rate, input.periods);
    let (pv, pmt) = (input.present_value, input.payment);
    if r.is_zero() {
        return format!(
            "{} + {n} × {}",
            text(pv.unwrap_or(DEFAULT_AMOUNT)),
            text(pmt.unwrap_or(DEFAULT_AMOUNT))
        );
    }
    let mut terms = Vec::with_capacity(2);
    if let Some(pv) = pv {
        terms.push(format!("{pv} × (1 + {r})^{n}", pv = text(pv), r = text(r)));
    }
    if let Some(pmt) = pmt {
        terms.push(format!(
            "{pmt} × [(1 + {r})^{n} − 1] / {r}{due}",
            pmt = text(pmt),
            r = text(r),
            due = due_text(r, input.timing)
        ));
    }
    terms.join(" + ")
}

pub fn future_value(input: &FutureValueInput) -> Result<(FutureValueOutput, Explain)> {
    let (r, n) = (input.rate, input.periods);
    check_future_value(input)?;
    let mut ex = Explain::new(
        "FV = PV (1 + r)^n + A ((1 + r)^n − 1) / r, A the level payment, the payment term \
         × (1 + r) if due; PV + n A when r = 0",
    );
    ex.convention(match input.timing {
        AnnuityTiming::Ordinary => "ordinary: payments at the end of each period",
        AnnuityTiming::Due => "due: payments at the beginning of each period",
    });
    ex.convention(
        "sign convention: amounts of the same sign accumulate in the same direction, a negative \
         amount is a withdrawal (not the cash-flow sign convention of spreadsheets)",
    );
    ex.convention("rate per period, no annual-rate conversion; value at t = n for both timings");
    ex.convention(match input.present_value {
        Some(v) => format!("present value: {v} (given)", v = text(v)),
        None => "present value: 0 (default)".to_owned(),
    });
    ex.convention(match input.payment {
        Some(v) => format!("payment: {v} (given)", v = text(v)),
        None => "payment: 0 (default)".to_owned(),
    });
    // The whole future value is one rational expression of the inputs, computed exactly and
    // rounded once: no term or power is rounded first, so a value is refused for its own
    // size only (SPEC-0015 R11, R13) and nothing cancels at a negative rate (R12).
    let size = future_value_size_inputs(input);
    let (fv, below_precision) =
        annuity_value(annuity_of(r, Decimal::ZERO, n, input.timing).future_value(
            input.present_value.unwrap_or(DEFAULT_AMOUNT),
            input.payment.unwrap_or(DEFAULT_AMOUNT),
        ))
        .map_err(rate_field("/rate", None))?
        .ok_or_else(|| error::beyond_range("/periods", &size))?;
    shared::step(
        &mut ex,
        if r.is_zero() {
            "Future value (rate zero, limit form)"
        } else {
            "Future value"
        },
        &shared::Reported {
            value: fv,
            formula: future_value_text(input),
            below_precision,
        },
    );
    BuildingBlocks {
        exact: true,
        series: false,
    }
    .report(&mut ex);
    Ok((FutureValueOutput { future_value: fv }, ex))
}

// ---------------------------------------------------------------- method registrations

/// `tvm.npv`: see the methodology page.
pub struct Npv;

impl Method for Npv {
    const ID: &'static str = "tvm.npv";
    const TITLE: &'static str = "Net present value";
    const DESCRIPTION: &'static str =
        "Net present value of a cash flow series; the first flow is at t = 0.";
    const VERSION: &'static str = "5";
    type Input = NpvInput;
    type Output = NpvOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check_npv(input)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        npv(input)
    }
}

/// `tvm.irr`: see the methodology page.
pub struct Irr;

impl Method for Irr {
    const ID: &'static str = "tvm.irr";
    const TITLE: &'static str = "Internal rate of return";
    const DESCRIPTION: &'static str =
        "Rate at which the NPV of a periodic cash flow series is zero, solved deterministically; \
        refuses inputs with more than one IRR.";
    // Version 3 (SPEC-0002 Decision of 2026-11-08, issue #190): a guess outside the rate
    // domain is refused with `FM-E003` instead of being ignored. Version 6 (SPEC-0002 R14,
    // issue #553): `solver` is the enumeration `IrrSolver`, "grid (exact root)" renamed
    // `grid_exact_root`. Version 7 (SPEC-0016 R42, issue #556): the solver sets to zero the NPV
    // of the totals rule, the one of `tvm.npv` version 5 (SPEC-0015 R10).
    const VERSION: &'static str = "7";
    type Input = IrrInput;
    type Output = IrrOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check_irr(input).map(|_| ())
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        irr(input)
    }

    /// The guess not given: reported, not written into the input (issue #604).
    fn apply_defaults(input: &mut Self::Input) -> Vec<DefaultApplied> {
        guess_default(
            &input.guess,
            "the starting point of Newton's method of ECMA-376 IRR",
        )
        .into_iter()
        .collect()
    }
}

/// `tvm.present_value`: see the methodology page.
pub struct PresentValue;

impl Method for PresentValue {
    const ID: &'static str = "tvm.present_value";
    const TITLE: &'static str = "Present value with a constant or time-varying rate";
    const DESCRIPTION: &'static str =
        "Present value of periodic flows for periods 1..n with one rate or one rate per period, \
        at end, mid or beginning of period. Returns every discount factor.";
    const VERSION: &'static str = "4";
    type Input = PresentValueInput;
    type Output = PresentValueOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check_present_value(input).map(|_| ())
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        present_value(input)
    }
}

/// `tvm.xnpv`: see the methodology page.
pub struct Xnpv;

impl Method for Xnpv {
    const ID: &'static str = "tvm.xnpv";
    const TITLE: &'static str = "Net present value of dated cash flows (XNPV)";
    const DESCRIPTION: &'static str =
        "Present value of dated flows at a valuation date, with explicit day count and \
        compounding (defaults as in ECMA-376 XNPV).";
    const VERSION: &'static str = "4";
    type Input = XnpvInput;
    type Output = XnpvOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check_xnpv(input)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        xnpv(input)
    }

    /// The valuation date, the day count and the compounding not given: reported, not written
    /// into the input (issue #604). The valuation date is the earliest flow date.
    fn apply_defaults(input: &mut Self::Input) -> Vec<DefaultApplied> {
        let earliest = input.cash_flows.iter().map(|f| f.date).min();
        let valuation = earliest.and_then(|date| {
            DefaultApplied::when_absent(
                &input.valuation_date,
                "/valuation_date",
                &date,
                "the earliest flow date: ECMA-376 XNPV values at the first flow, which gives \
                 the same value whenever that flow is the earliest",
            )
        });
        let [day_count, compounding] = dated_defaults(&input.day_count, &input.compounding);
        [valuation, day_count, compounding]
            .into_iter()
            .flatten()
            .collect()
    }
}

/// `tvm.xirr`: see the methodology page.
pub struct Xirr;

impl Method for Xirr {
    const ID: &'static str = "tvm.xirr";
    const TITLE: &'static str = "Internal rate of return of dated cash flows (XIRR)";
    const DESCRIPTION: &'static str =
        "Annual rate at which the XNPV of dated flows is zero, solved deterministically; refuses \
        inputs with more than one rate.";
    // Version 2 (SPEC-0002 Decision of 2026-11-08, issue #190): a guess outside the rate
    // domain is refused with `FM-E003` instead of being ignored. Version 5 (SPEC-0002 R14,
    // issue #553): `solver` is the enumeration `IrrSolver`, as in `tvm.irr`. Version 6
    // (SPEC-0016 R42, R43, issue #556): the solver sets to zero the XNPV of the totals rule, the
    // one of `tvm.xnpv` version 4 (SPEC-0015 R10), and the signs are counted on the exact nets.
    const VERSION: &'static str = "6";
    type Input = XirrInput;
    type Output = XirrOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check_xirr(input).map(|_| ())
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        xirr(input)
    }

    /// The day count, the compounding and the guess not given: reported, not written into the
    /// input (issue #604).
    fn apply_defaults(input: &mut Self::Input) -> Vec<DefaultApplied> {
        let [day_count, compounding] = dated_defaults(&input.day_count, &input.compounding);
        let guess = guess_default(
            &input.guess,
            "the starting point of Newton's method of ECMA-376 XIRR",
        );
        [day_count, compounding, guess]
            .into_iter()
            .flatten()
            .collect()
    }
}

/// `tvm.mirr`: see the methodology page.
pub struct Mirr;

impl Method for Mirr {
    const ID: &'static str = "tvm.mirr";
    const TITLE: &'static str = "Modified internal rate of return (MIRR)";
    const DESCRIPTION: &'static str =
        "Rate of return with negative flows financed at a finance rate and positive flows \
        reinvested at a reinvestment rate (ECMA-376 MIRR).";
    const VERSION: &'static str = "4";
    type Input = MirrInput;
    type Output = MirrOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check_mirr(input)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        mirr(input)
    }
}

/// `tvm.annuity`: see the methodology page.
pub struct Annuity;

impl Method for Annuity {
    const ID: &'static str = "tvm.annuity";
    const TITLE: &'static str = "Annuity (level or growing, ordinary or due)";
    const DESCRIPTION: &'static str =
        "Present and future value of a finite series of level or growing payments.";
    const VERSION: &'static str = "3";
    type Input = AnnuityInput;
    type Output = AnnuityOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check_annuity(input)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        annuity(input)
    }

    /// The growth not given: reported, not written into the input (issue #604).
    fn apply_defaults(input: &mut Self::Input) -> Vec<DefaultApplied> {
        growth_default(&input.growth).into_iter().collect()
    }
}

/// `tvm.future_value`: see the methodology page.
pub struct FutureValue;

impl Method for FutureValue {
    const ID: &'static str = "tvm.future_value";
    const TITLE: &'static str = "Future value of a present amount and level payments";
    const DESCRIPTION: &'static str =
        "Value at the end of n periods of a present amount and a level series of payments, \
        ordinary or due, at a rate per period.";
    const VERSION: &'static str = "3";
    type Input = FutureValueInput;
    type Output = FutureValueOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check_future_value(input)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        future_value(input)
    }

    /// The present value or the payment not given: reported, not written into the input
    /// (issue #604). With neither given the input is refused.
    fn apply_defaults(input: &mut Self::Input) -> Vec<DefaultApplied> {
        if input.present_value.is_none() && input.payment.is_none() {
            return Vec::new();
        }
        let amount = |given: &Option<Decimal>, pointer: &str, reason: &str| {
            DefaultApplied::decimal_when_absent(given, pointer, DEFAULT_AMOUNT, reason)
        };
        [
            amount(
                &input.present_value,
                "/present_value",
                "no amount at t = 0: only the payments accumulate",
            ),
            amount(
                &input.payment,
                "/payment",
                "no periodic payment: only the present value accumulates",
            ),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

/// `tvm.perpetuity`: see the methodology page.
pub struct Perpetuity;

impl Method for Perpetuity {
    const ID: &'static str = "tvm.perpetuity";
    const TITLE: &'static str = "Perpetuity (level or growing)";
    const DESCRIPTION: &'static str =
        "Present value of a level or growing perpetuity (Gordon), ordinary or due.";
    const VERSION: &'static str = "3";
    type Input = PerpetuityInput;
    type Output = PerpetuityOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check_perpetuity(input)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        perpetuity(input)
    }

    /// The growth not given: reported, not written into the input (issue #604).
    fn apply_defaults(input: &mut Self::Input) -> Vec<DefaultApplied> {
        growth_default(&input.growth).into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::prelude::FromStr;
    // The references of the tests below are written with the library powers.
    use rust_decimal::MathematicalOps;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    #[test]
    fn npv_at_zero_rate_is_sum_of_flows() {
        let input = NpvInput {
            rate: Decimal::ZERO,
            cash_flows: vec![d("-100"), d("30"), d("40"), d("50.5")],
        };
        assert_eq!(npv(&input).unwrap().0.npv, d("20.5"));
    }

    #[test]
    fn integer_discount_factor_is_exact() {
        assert_eq!(discount_factor(d("0.25"), d("2")).unwrap(), d("0.64"));
    }

    #[test]
    fn npv_at_irr_is_zero() {
        let cfs = vec![d("-1000"), d("300"), d("400"), d("500")];
        let (out, _) = irr(&IrrInput {
            cash_flows: cfs.clone(),
            guess: None,
        })
        .unwrap();
        assert!(npv_raw(out.irr, &cfs).unwrap().abs() < d("0.000000001"));
    }

    /// SPEC-0015 decision D27: the two paths of `tvm.irr` that propagate an `FM-E008` (a
    /// trial rate of the bisection, and the check at the rate found) report it at
    /// `/cash_flows`, `reason` `range`, with the limit and a fix. No input found reaches them
    /// through the method (the grid and Newton's method skip a rate they cannot evaluate), so
    /// the inner functions are called with values that force them. With the flows
    /// [-1, 7.9 × 10^28] the NPV at 0 fits, and at -0.49 the flow divided by 0.51 exceeds the
    /// largest decimal, about 7.92 × 10^28.
    /// The located `FM-E008` of SPEC-0015 decision D27 for a value of a rate search, shared
    /// by the tests of `tvm.irr` and `tvm.xirr`.
    fn assert_search_value_located(e: FairmarkError) {
        let r = serde_json::to_value(e.to_report()).unwrap();
        assert_eq!(r["code"], "FM-E008", "{r:#}");
        assert_eq!(r["reason"], "range", "{r:#}");
        assert_eq!(r["pointer"], "/cash_flows", "{r:#}");
        assert_eq!(r["pointers"], serde_json::json!(["/cash_flows"]), "{r:#}");
        assert!(
            r["message"].as_str().unwrap().contains("7.9 × 10^28"),
            "{r:#}"
        );
        assert!(
            r["fix"].as_str().unwrap().contains("`/cash_flows`"),
            "{r:#}"
        );
    }

    #[test]
    fn irr_locates_a_value_beyond_the_range() {
        let cfs = [d("-1"), d("79000000000000000000000000000")];
        let assert_located = assert_search_value_located;
        // The check at the rate found.
        assert!(irr_npv(Decimal::ZERO, &cfs).is_ok());
        assert_located(irr_npv(d("-0.49"), &cfs).unwrap_err());
        // A trial rate of the bisection: lo = 0 fits, the midpoint -0.49 does not.
        let e = bisection("IRR", &|r| irr_npv(r, &cfs), Decimal::ZERO, d("-0.98")).unwrap_err();
        assert_located(e);
    }

    /// SPEC-0015 decision D27, as for `tvm.irr` above: the two paths of `tvm.xirr` that
    /// propagate an `FM-E008` (a trial rate of the bisection, and the check at the rate found)
    /// report it at `/cash_flows`, `reason` `range`, with the limit and a fix; the guess is not
    /// named. The inner functions are called with values that force them: the flows
    /// -1 on 2021-01-01 and 7.9 × 10^28 one year of 365 days later (`act_365_fixed`, so
    /// t = 1), whose XNPV fits at 0 and exceeds the largest decimal at -0.49, with every
    /// compounding that has a period.
    #[test]
    fn xirr_locates_a_value_beyond_the_range() {
        let flows = dated(&[
            ("2021-01-01", "-1"),
            ("2022-01-01", "79000000000000000000000000000"),
        ]);
        let axis = time_axis(&flows, None, DayCount::Act365Fixed).unwrap();
        for c in [Compounding::Annual, Compounding::Monthly] {
            let npv = |r: Decimal| xirr_npv(r, c, &flows, &axis);
            // The check at the rate found.
            assert!(npv(Decimal::ZERO).is_ok());
            assert_search_value_located(npv(d("-0.49")).unwrap_err());
            // A trial rate of the bisection: lo = 0 fits, the midpoint -0.49 does not.
            let e = bisection("XIRR", &npv, Decimal::ZERO, d("-0.98")).unwrap_err();
            assert_search_value_located(e);
        }
    }

    #[test]
    fn irr_requires_sign_change() {
        let r = irr(&IrrInput {
            cash_flows: vec![d("1"), d("2")],
            guess: None,
        });
        assert_eq!(
            r.unwrap_err(),
            FairmarkError::NoSignChange { netted: false }
        );
    }

    #[test]
    fn rate_must_exceed_minus_one() {
        assert!(matches!(
            discount_factor(d("-1"), d("1")),
            Err(FairmarkError::RateOutOfRange(_))
        ));
    }
    fn dated(pairs: &[(&str, &str)]) -> Vec<DatedCashFlow> {
        pairs
            .iter()
            .map(|(dt, a)| DatedCashFlow {
                date: dt.parse().unwrap(),
                amount: d(a),
            })
            .collect()
    }

    #[test]
    fn present_value_with_flat_rate_equals_npv_shifted() {
        let flows = vec![d("120"), d("-35"), d("410.5"), d("0"), d("77")];
        let (pv, _) = present_value(&PresentValueInput {
            cash_flows: flows.clone(),
            rate: Some(d("0.083")),
            period_rates: None,
            timing: PeriodTiming::EndOfPeriod,
        })
        .unwrap();
        let mut shifted = vec![Decimal::ZERO];
        shifted.extend(flows);
        let (n, _) = npv(&NpvInput {
            rate: d("0.083"),
            cash_flows: shifted,
        })
        .unwrap();
        assert!((pv.present_value - n.npv).abs() < d("1e-20"));
    }

    #[test]
    fn present_value_needs_exactly_one_rate_source() {
        let base = PresentValueInput {
            cash_flows: vec![d("1")],
            rate: None,
            period_rates: None,
            timing: PeriodTiming::EndOfPeriod,
        };
        assert!(present_value(&base).is_err());
        let both = PresentValueInput {
            rate: Some(d("0.1")),
            period_rates: Some(vec![d("0.1")]),
            ..base.clone()
        };
        assert!(present_value(&both).is_err());
        let short = PresentValueInput {
            cash_flows: vec![d("1"), d("2")],
            period_rates: Some(vec![d("0.1")]),
            ..base
        };
        assert!(present_value(&short).is_err());
    }

    #[test]
    fn xirr_on_whole_365_day_years_equals_irr() {
        let flows = dated(&[
            ("2021-01-01", "-1000"),
            ("2022-01-01", "300"),
            ("2023-01-01", "400"),
            ("2024-01-01", "500"),
        ]);
        // 2023 to 2024 is 365 days; 2024 is a leap year but the flows end on 1 January.
        let (x, _) = xirr(&XirrInput {
            cash_flows: flows,
            day_count: Some(DayCount::Act365Fixed),
            compounding: Some(Compounding::Annual),
            guess: None,
        })
        .unwrap();
        let (i, _) = irr(&IrrInput {
            cash_flows: vec![d("-1000"), d("300"), d("400"), d("500")],
            guess: None,
        })
        .unwrap();
        assert!(
            (x.xirr - i.irr).abs() < d("1e-17"),
            "{} vs {}",
            x.xirr,
            i.irr
        );
    }

    #[test]
    fn mirr_equals_irr_when_both_rates_equal_the_irr() {
        let cfs = vec![d("-1000"), d("300"), d("400"), d("500")];
        let (i, _) = irr(&IrrInput {
            cash_flows: cfs.clone(),
            guess: None,
        })
        .unwrap();
        let (m, _) = mirr(&MirrInput {
            cash_flows: cfs,
            finance_rate: i.irr,
            reinvest_rate: i.irr,
        })
        .unwrap();
        assert!((m.mirr - i.irr).abs() < d("1e-15"));
    }

    #[test]
    fn several_irrs_are_refused_with_their_intervals() {
        let err = irr(&IrrInput {
            cash_flows: vec![d("-100"), d("230"), d("-132")],
            guess: None,
        })
        .unwrap_err();
        assert_eq!(err.code(), "FM-E011");
        assert!(err.to_string().contains("0.1") && err.to_string().contains("0.2"));
    }

    #[test]
    fn long_series_do_not_fail_on_grid_overflow() {
        let mut cfs = vec![d("-1000")];
        cfs.extend(std::iter::repeat_n(d("80"), 60));
        let (out, _) = irr(&IrrInput {
            cash_flows: cfs.clone(),
            guess: None,
        })
        .unwrap();
        assert!(npv_raw(out.irr, &cfs).unwrap().abs() < d("1e-9"));
    }

    /// SPEC-0009 R10: the payment term of the future value equals the future value of
    /// `tvm.annuity`, and the present amount grows by (1 + r)^n.
    #[test]
    fn future_value_agrees_with_the_annuity() {
        for timing in [AnnuityTiming::Ordinary, AnnuityTiming::Due] {
            let (fv, _) = future_value(&FutureValueInput {
                present_value: Some(d("-300")),
                payment: Some(d("125")),
                rate: d("0.0125"),
                periods: 40,
                timing,
            })
            .unwrap();
            let (a, _) = annuity(&AnnuityInput {
                payment: d("125"),
                rate: d("0.0125"),
                periods: 40,
                growth: None,
                timing,
            })
            .unwrap();
            let expected =
                a.future_value.expect("the future value fits") - d("300") * d("1.0125").powi(40);
            assert!(
                (fv.future_value - expected).abs() < d("1e-20"),
                "{timing:?}"
            );
        }
    }

    /// SPEC-0009 R4, R11: rate zero is a separate step; no amount at all is refused.
    #[test]
    fn future_value_limit_and_missing_amounts() {
        let (fv, ex) = future_value(&FutureValueInput {
            present_value: None,
            payment: Some(d("10")),
            rate: Decimal::ZERO,
            periods: 7,
            timing: AnnuityTiming::Due,
        })
        .unwrap();
        assert_eq!(fv.future_value, d("70"));
        assert_eq!(ex.steps.len(), 1);
        assert!(ex.steps[0].label.contains("rate zero"));
        let err = future_value(&FutureValueInput {
            present_value: None,
            payment: None,
            rate: d("0.01"),
            periods: 7,
            timing: AnnuityTiming::Due,
        })
        .unwrap_err();
        assert_eq!(err.code(), "FM-E001");
    }

    #[test]
    fn annuity_matches_explicit_sum() {
        let (a, _) = annuity(&AnnuityInput {
            payment: d("250"),
            rate: d("0.045"),
            periods: 12,
            growth: Some(d("0.02")),
            timing: AnnuityTiming::Ordinary,
        })
        .unwrap();
        let mut total = Decimal::ZERO;
        for k in 1..=12i64 {
            total += d("250") * d("1.02").powi(k - 1) / d("1.045").powi(k);
        }
        assert!((a.present_value - total).abs() < d("1e-18"));
    }

    #[test]
    fn two_roots_inside_one_grid_interval_are_refused() {
        // Roots at 11% and 12%: both inside the grid interval [0.10, 0.15], NPV keeps its sign
        // at every grid point, so only the sign-change count reveals the ambiguity.
        let cfs = vec![d("-100"), d("223"), d("-124.32")];
        assert_eq!(sign_changes(cfs.iter()), 2);
        let err = irr(&IrrInput {
            cash_flows: cfs,
            guess: None,
        })
        .unwrap_err();
        assert_eq!(err.code(), "FM-E011");
    }

    #[test]
    fn negative_rates_keep_relative_precision() {
        // Audit D1: 1 / 1.01^-n computed via the reciprocal keeps all digits.
        let df = discount_factor(d("-0.99"), d("13")).unwrap();
        assert_eq!(df, d("100").powi(13));
    }

    #[test]
    fn very_long_series_still_find_the_rate() {
        // Audit D2: 700 periods overflowed every grid point above 0.10.
        let mut cfs = vec![d("-1000")];
        cfs.extend(std::iter::repeat_n(d("80"), 700));
        let (out, _) = irr(&IrrInput {
            cash_flows: cfs,
            guess: None,
        })
        .unwrap();
        assert!((out.irr - d("0.08")).abs() < d("1e-15"), "{}", out.irr);
        assert!(out.uniqueness_verified);
    }

    #[test]
    fn odd_parity_reveals_a_second_rate_outside_the_grid() {
        // Audit D3: roots 0.10 and 20; the grid sees only 0.10.
        let err = irr(&IrrInput {
            cash_flows: vec![d("-1"), d("22.1"), d("-23.1")],
            guess: None,
        })
        .unwrap_err();
        assert_eq!(err.code(), "FM-E011");
    }

    #[test]
    fn even_parity_returns_the_rate_flagged_as_not_unique() {
        // Roots 0.11, 0.12 and 0.50: the grid isolates only 0.50.
        let (out, ex) = irr(&IrrInput {
            cash_flows: vec![d("-1"), d("3.73"), d("-4.5882"), d("1.8648")],
            guess: None,
        })
        .unwrap();
        assert!(!out.uniqueness_verified);
        assert!(ex.conventions.iter().any(|c| c.contains("not verified")));
    }

    #[test]
    fn annuity_is_stable_when_rate_and_growth_almost_coincide() {
        // Audit D5.
        let (a, _) = annuity(&AnnuityInput {
            payment: d("1000"),
            rate: d("0.05"),
            periods: 50,
            growth: Some(d("0.0500000000000000000000000001")),
            timing: AnnuityTiming::Ordinary,
        })
        .unwrap();
        let exact = d("50000") / d("1.05");
        assert!(
            (a.present_value - exact).abs() < d("1e-15"),
            "{}",
            a.present_value
        );
    }

    #[test]
    fn perpetuity_rejects_growth_at_or_below_minus_one() {
        // Audit D6.
        let r = perpetuity(&PerpetuityInput {
            payment: d("100"),
            rate: d("0.05"),
            growth: Some(d("-3")),
            timing: AnnuityTiming::Ordinary,
        });
        assert_eq!(r.unwrap_err().code(), "FM-E001");
    }

    #[test]
    fn mirr_validates_rates_before_computing() {
        // Audit D7.
        let r = mirr(&MirrInput {
            cash_flows: vec![d("-1"), d("2")],
            finance_rate: d("-1"),
            reinvest_rate: d("0.1"),
        });
        assert_eq!(r.unwrap_err().code(), "FM-E003");
    }

    #[test]
    fn xirr_grid_does_not_depend_on_the_quotation() {
        // Audit D4: same flows, verdict identical for every compounding.
        let flows = dated(&[
            ("2021-01-01", "-1"),
            ("2022-01-01", "2.23"),
            ("2023-01-01", "-1.2432"),
        ]);
        for c in [
            Compounding::Annual,
            Compounding::Monthly,
            Compounding::Continuous,
        ] {
            let r = xirr(&XirrInput {
                cash_flows: flows.clone(),
                day_count: Some(DayCount::Act365Fixed),
                compounding: Some(c),
                guess: None,
            });
            assert_eq!(r.unwrap_err().code(), "FM-E011", "{c:?}");
        }
    }

    // Issue #176: error messages name the field and the fix; codes are unchanged.

    fn message(r: Result<impl std::fmt::Debug>) -> (String, &'static str) {
        let e = r.unwrap_err();
        (e.to_string(), e.code())
    }

    #[test]
    fn rate_errors_name_the_field() {
        let (m, code) = message(npv(&NpvInput {
            rate: d("-1"),
            cash_flows: vec![d("1")],
        }));
        assert_eq!(code, "FM-E003");
        assert!(m.starts_with("`/rate` is -1"), "{m}");
        let (m, code) = message(present_value(&PresentValueInput {
            cash_flows: vec![d("1"), d("2"), d("3")],
            rate: None,
            period_rates: Some(vec![d("0.1"), d("0.1"), d("-1.5")]),
            timing: PeriodTiming::EndOfPeriod,
        }));
        assert_eq!(code, "FM-E003");
        assert!(m.starts_with("`/period_rates/2` is -1.5"), "{m}");
        for (fin, re, field) in [
            ("-1", "0.1", "`/finance_rate`"),
            ("0.1", "-2", "`/reinvest_rate`"),
        ] {
            let (m, code) = message(mirr(&MirrInput {
                cash_flows: vec![d("-1"), d("2")],
                finance_rate: d(fin),
                reinvest_rate: d(re),
            }));
            assert_eq!(code, "FM-E003");
            assert!(m.starts_with(field) && m.contains("10% is 0.1"), "{m}");
        }
        let (m, code) = message(annuity(&AnnuityInput {
            payment: d("1"),
            rate: d("-1"),
            periods: 3,
            growth: None,
            timing: AnnuityTiming::Ordinary,
        }));
        assert_eq!(code, "FM-E003");
        assert!(m.starts_with("`/rate`"), "{m}");
        let (m, code) = message(perpetuity(&PerpetuityInput {
            payment: d("1"),
            rate: d("-1"),
            growth: None,
            timing: AnnuityTiming::Ordinary,
        }));
        assert_eq!(code, "FM-E003");
        assert!(m.starts_with("`/rate`"), "{m}");
    }

    #[test]
    fn annuity_keeps_the_periods_error_first() {
        // The field is named without changing which error comes first.
        let r = annuity(&AnnuityInput {
            payment: d("1"),
            rate: d("-1"),
            periods: 0,
            growth: None,
            timing: AnnuityTiming::Ordinary,
        });
        assert_eq!(r.unwrap_err().code(), "FM-E001");
    }

    #[test]
    fn perpetuity_growth_error_names_growth_and_rate() {
        let (m, code) = message(perpetuity(&PerpetuityInput {
            payment: d("100"),
            rate: d("0.05"),
            growth: Some(d("0.06")),
            timing: AnnuityTiming::Ordinary,
        }));
        assert_eq!(code, "FM-E004");
        assert!(m.starts_with("`/growth` (0.06)"), "{m}");
        assert!(
            m.contains("`/rate` (0.05)") && !m.contains("terminal"),
            "{m}"
        );
    }

    /// Mutants of the advisory run of #557 (SPEC-0016 R49): a flow alone at its instant is
    /// never named, whatever its size: only a flow of an instant of several flows can be
    /// netted in the input. 7 × 10^28 one day after −1 overflows at the grid rate −0.99.
    #[test]
    fn a_flow_alone_at_its_instant_is_never_named() {
        let flows: Vec<DatedCashFlow> = [
            ("2024-01-01", "-1"),
            ("2034-01-01", "70000000000000000000000000000"),
        ]
        .iter()
        .map(|(date, amount)| DatedCashFlow {
            date: date.parse().unwrap(),
            amount: d(amount),
        })
        .collect();
        let axis = time_axis(&flows, None, DayCount::Act365Fixed).unwrap();
        let instants = vec![vec![0], vec![1]];
        let nets: Vec<Decimal> = flows.iter().map(|f| f.amount).collect();
        let grid = solver_grid_for(Compounding::Annual).unwrap();
        assert!(
            member_beyond_range(&flows, &instants, &nets, &axis, Compounding::Annual, &grid)
                .is_none()
        );
        // The same flow split in two at its instant is named.
        let split: Vec<DatedCashFlow> = [
            ("2024-01-01", "-1"),
            ("2034-01-01", "35000000000000000000000000000"),
            ("2034-01-01", "35000000000000000000000000000"),
        ]
        .iter()
        .map(|(date, amount)| DatedCashFlow {
            date: date.parse().unwrap(),
            amount: d(amount),
        })
        .collect();
        let axis = time_axis(&split, None, DayCount::Act365Fixed).unwrap();
        let nets = vec![d("-1"), d("70000000000000000000000000000")];
        let e = member_beyond_range(
            &split,
            &[vec![0], vec![1, 2]],
            &nets,
            &axis,
            Compounding::Annual,
            &grid,
        );
        assert_eq!(e.map(|e| e.code()), Some("FM-E005"));
    }

    #[test]
    fn solver_errors_say_what_to_do() {
        let e = FairmarkError::NoConvergence {
            solver: "XIRR",
            iterations: IRR_MAX_ITERATIONS,
            cause: None,
        };
        assert_eq!(e.code(), "FM-E005");
        let m = e.to_string();
        assert!(m.starts_with("the XIRR solver"), "{m}");
        assert!(m.contains("give a `guess` near the expected rate"), "{m}");
        let (m, code) = message(irr(&IrrInput {
            cash_flows: vec![d("1"), d("2")],
            guess: None,
        }));
        assert_eq!(code, "FM-E006");
        assert_eq!(
            m,
            "`cash_flows` needs at least one positive and one negative amount"
        );
        let (m, code) = message(irr(&IrrInput {
            cash_flows: vec![d("-100"), d("230"), d("-132")],
            guess: None,
        }));
        assert_eq!(code, "FM-E011");
        assert!(
            m.contains("several rates set the present value to zero"),
            "{m}"
        );
        assert!(
            m.ends_with("use `tvm.npv` at the cost of capital or `tvm.mirr` with explicit rates"),
            "{m}"
        );
        // A double root at 12%, between grid points: no sign change on the grid.
        let (m, code) = message(irr(&IrrInput {
            cash_flows: vec![d("-1"), d("2.24"), d("-1.2544")],
            guess: None,
        }));
        assert_eq!(code, "FM-E011");
        assert!(m.contains("a repeated root"), "{m}");
        // XIRR: amounts of both signs that net to one sign on the same date.
        let (m, code) = message(xirr(&XirrInput {
            cash_flows: dated(&[
                ("2024-01-01", "-10"),
                ("2024-01-01", "5"),
                ("2025-01-01", "-1"),
            ]),
            day_count: None,
            compounding: None,
            guess: None,
        }));
        assert_eq!(code, "FM-E006");
        assert!(
            m.ends_with("after the flows of one instant under the day count are netted"),
            "{m}"
        );
        let (m, _) = message(xirr(&XirrInput {
            cash_flows: dated(&[("2024-01-01", "-10"), ("2025-01-01", "-1")]),
            day_count: None,
            compounding: None,
            guess: None,
        }));
        assert!(m.ends_with("one negative amount"), "{m}");
    }

    // Issue #176: explain detail.

    #[test]
    fn mirr_explain_lists_every_flow() {
        let (_, ex) = mirr(&MirrInput {
            cash_flows: vec![d("-100"), d("0"), d("-50"), d("80"), d("120")],
            finance_rate: d("0.10"),
            reinvest_rate: d("0.12"),
        })
        .unwrap();
        let labels: Vec<&str> = ex.steps.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(
            labels[..4],
            [
                "PV at t = 0 of the flow at t = 0 (finance rate)",
                "PV at t = 0 of the flow at t = 2 (finance rate)",
                "FV at t = 4 of the flow at t = 3 (reinvestment rate)",
                "FV at t = 4 of the flow at t = 4 (reinvestment rate)",
            ]
        );
        assert_eq!(ex.steps[1].formula, "-50 / (1 + 0.1)^2");
        let pv = &ex.steps[4];
        assert_eq!(pv.value, ex.steps[0].value + ex.steps[1].value);
        // Written through the shared helper, a negative term as a subtraction (R45).
        assert_eq!(
            pv.formula,
            sum_formula(&[ex.steps[0].value, ex.steps[1].value])
        );
        assert!(pv.formula.starts_with("-100 − "), "{}", pv.formula);
        let fv = &ex.steps[5];
        assert_eq!(fv.value, ex.steps[2].value + ex.steps[3].value);
    }

    #[test]
    fn irr_explain_shows_where_the_grid_located_the_root() {
        let (out, ex) = irr(&IrrInput {
            cash_flows: vec![d("-1000"), d("300"), d("400"), d("500")],
            guess: None,
        })
        .unwrap();
        let lo = ex
            .steps
            .iter()
            .find(|s| s.label == "Root interval on the grid, lower rate")
            .unwrap();
        let hi = ex
            .steps
            .iter()
            .find(|s| s.label == "Root interval on the grid, upper rate")
            .unwrap();
        assert_eq!((lo.value, hi.value), (d("0.05"), d("0.10")));
        assert!(lo.value < out.irr && out.irr < hi.value);
        assert!(lo.formula.starts_with("NPV(0.05) = "), "{}", lo.formula);
        assert!(ex
            .conventions
            .iter()
            .any(|c| c.contains("grid of rates per period")));
        let (out, ex) = irr(&IrrInput {
            cash_flows: vec![d("-1"), d("2")],
            guess: None,
        })
        .unwrap();
        assert_eq!(out.solver, IrrSolver::GridExactRoot);
        assert!(
            ex.steps
                .iter()
                .any(|s| s.label == "Root located on the grid (exact grid point)"
                    && s.value == d("1"))
        );
    }

    #[test]
    fn annuity_reports_the_future_value_date() {
        for timing in [AnnuityTiming::Ordinary, AnnuityTiming::Due] {
            let (_, ex) = annuity(&AnnuityInput {
                payment: d("100"),
                rate: d("0.05"),
                periods: 10,
                growth: None,
                timing,
            })
            .unwrap();
            assert!(ex
                .conventions
                .iter()
                .any(|c| c == "future value at t = n for both timings"));
        }
    }

    /// The guess check is a contract change: new method versions (ADR 0009), 4 and 3; the
    /// present values of SPEC-0015 (R3, R10) moved them again, to 5 and 4 (task T10), and the
    /// solver enumeration of SPEC-0002 R14 to 6 and 5 (issue #553).
    /// SPEC-0002 R14: the name the explain step writes is the serialised value of every
    /// variant, so the output and `explain` never name one solver two ways.
    #[test]
    fn irr_solver_name_is_its_serialised_value() {
        for solver in [
            IrrSolver::Newton,
            IrrSolver::Bisection,
            IrrSolver::GridExactRoot,
        ] {
            assert_eq!(
                serde_json::to_value(solver).unwrap(),
                serde_json::Value::from(solver.name())
            );
        }
    }

    /// The guess check moved both versions once; later changes moved them again (SPEC-0002
    /// R14; SPEC-0016 R42, the solver zeroes the NPV of the totals rule).
    #[test]
    fn the_guess_check_is_a_new_method_version() {
        assert_eq!((Irr::VERSION, Xirr::VERSION), ("7", "6"));
    }

    /// Issue #190: a guess outside the domain of the rate is refused before iterating, with
    /// the pointer `/guess`; a guess inside the domain gives the same rate as before.
    #[test]
    fn a_guess_outside_the_rate_domain_is_refused() {
        let flows = vec![d("-100"), d("60"), d("60")];
        let irr_with = |guess: &str| {
            irr(&IrrInput {
                cash_flows: flows.clone(),
                guess: Some(d(guess)),
            })
        };
        for guess in ["-1", "-2.5"] {
            let (m, code) = message(irr_with(guess));
            assert_eq!(code, "FM-E003", "{m}");
            assert!(m.starts_with(&format!("`/guess` is {guess}")), "{m}");
            assert!(m.contains("greater than -1 (-100%)"), "{m}");
        }
        let default = irr(&IrrInput {
            cash_flows: flows.clone(),
            guess: None,
        })
        .unwrap()
        .0
        .irr;
        for guess in ["-0.99", "0", "0.5", "3"] {
            let rate = irr_with(guess).unwrap().0.irr;
            assert!((rate - default).abs() < d("1e-18"), "{guess}: {rate}");
        }

        let xirr_with = |guess: &str, compounding: Compounding| {
            xirr(&XirrInput {
                cash_flows: dated(&[("2024-01-01", "-100"), ("2025-01-01", "110")]),
                day_count: None,
                compounding: Some(compounding),
                guess: Some(d(guess)),
            })
        };
        let (m, code) = message(xirr_with("-1", Compounding::Annual));
        assert_eq!(code, "FM-E003", "{m}");
        assert!(m.starts_with("`/guess` is -1"), "{m}");
        // With monthly compounding the bound is -12: -12 is refused, -1.5 is a valid start.
        let (m, code) = message(xirr_with("-12", Compounding::Monthly));
        assert_eq!(code, "FM-E003", "{m}");
        assert!(m.starts_with("`/guess` is -12"), "{m}");
        assert!(m.contains("12 compounding periods a year"), "{m}");
        xirr_with("-1.5", Compounding::Monthly).unwrap();
        // Continuous compounding has no lower bound.
        xirr_with("-5", Compounding::Continuous).unwrap();
        let annual = xirr_with("0.1", Compounding::Annual).unwrap().0.xirr;
        assert!(
            (xirr_with("-0.5", Compounding::Annual).unwrap().0.xirr - annual).abs() < d("1e-18")
        );
    }

    /// Review of PR #203: the rule is compared directly (guess <= -m), so a guess far inside
    /// the domain never overflows and a guess just above -m is never refused by rounding.
    #[test]
    fn the_guess_rule_is_a_direct_comparison() {
        let xirr_with = |guess: Decimal, compounding: Compounding| {
            xirr(&XirrInput {
                cash_flows: dated(&[("2024-01-01", "-100"), ("2025-01-01", "110")]),
                day_count: None,
                compounding: Some(compounding),
                guess: Some(guess),
            })
        };
        // Version 1 returned this rate for a guess of Decimal::MAX.
        let (out, _) = xirr_with(Decimal::MAX, Compounding::Annual).unwrap();
        assert_eq!(out.xirr, d("0.0997135859341412415096650434"));
        xirr_with(
            d("-1.9999999999999999999999999999"),
            Compounding::SemiAnnual,
        )
        .unwrap();
        for (bound, c) in [
            ("-1", Compounding::Annual),
            ("-2", Compounding::SemiAnnual),
            ("-4", Compounding::Quarterly),
            ("-12", Compounding::Monthly),
            ("-6", Compounding::Bimonthly),
            ("-3", Compounding::FourMonthly),
        ] {
            let (m, code) = message(xirr_with(d(bound), c));
            assert_eq!(code, "FM-E003", "{m}");
            assert!(m.starts_with(&format!("`/guess` is {bound}")), "{m}");
            assert!(
                m.ends_with("or leave out `guess` to use the default 0.1"),
                "{m}"
            );
        }
        let (m, _) = message(irr(&IrrInput {
            cash_flows: vec![d("-100"), d("110")],
            guess: Some(d("-1")),
        }));
        assert!(
            m.ends_with("or leave out `guess` to use the default 0.1"),
            "{m}"
        );
    }

    // ------------------------------------------------ SPEC-0015 R3, AC3: domain of the solver
    //
    // AC3 on the solver itself (moved there by task T9): a function defined at every rate,
    // `f(r) = r − root` with slope 1, so that Newton's method reaches `root` in one step and
    // only the domain can refuse it. Without the domain check every call below returns the
    // root. The tests of `tvm.xirr` and `tvm.irr` that follow show the same rule through the
    // methods.

    /// Newton's method on `f(r) = r − root` from 0, for a rate with `compounding`.
    fn newton_to(root: &str, compounding: Compounding) -> Option<(Decimal, u32)> {
        let root = d(root);
        newton(
            &|r: Decimal| Ok((r - root, Decimal::ONE)),
            Decimal::ZERO,
            compounding,
            None,
        )
    }

    /// AC3: with m = 12 an iterate of -1.5 is accepted.
    #[test]
    fn ac3_newton_accepts_an_iterate_of_minus_1_5_with_monthly_compounding() {
        assert_eq!(
            newton_to("-1.5", Compounding::Monthly),
            Some((d("-1.5"), 2))
        );
    }

    /// AC3: with m = 12 an iterate of -12 is rejected, and so is one below it.
    #[test]
    fn ac3_newton_rejects_an_iterate_of_minus_12_with_monthly_compounding() {
        assert_eq!(newton_to("-12", Compounding::Monthly), None);
        assert_eq!(newton_to("-12.5", Compounding::Monthly), None);
        // Just inside the domain: accepted.
        let inside = "-11.999999999999999999999999999";
        assert_eq!(
            newton_to(inside, Compounding::Monthly),
            Some((d(inside), 2))
        );
    }

    /// AC3: with continuous compounding -20 is accepted: the domain has no bound.
    #[test]
    fn ac3_newton_accepts_an_iterate_of_minus_20_with_continuous_compounding() {
        assert_eq!(
            newton_to("-20", Compounding::Continuous),
            Some((d("-20"), 2))
        );
    }

    /// AC3: with m = 1, -1 is rejected; just above it is accepted.
    #[test]
    fn ac3_newton_rejects_an_iterate_of_minus_1_for_a_rate_per_period() {
        assert_eq!(newton_to("-1", Compounding::Annual), None);
        let inside = "-0.9999999999999999999999999999";
        assert_eq!(newton_to(inside, Compounding::Annual), Some((d(inside), 2)));
    }

    /// SPEC-0015 R3: the guess and every iterate are checked by the same helper.
    #[test]
    fn r3_the_guess_follows_the_domain_helper() {
        for (guess, compounding, accepted) in [
            ("-1", Compounding::Annual, false),
            ("-0.99", Compounding::Annual, true),
            ("-12", Compounding::Monthly, false),
            ("-11.99", Compounding::Monthly, true),
            ("-1000", Compounding::Continuous, true),
        ] {
            assert_eq!(
                check_guess(d(guess), compounding).is_ok(),
                accepted,
                "{guess} {compounding:?}"
            );
            assert_eq!(rates::in_domain(d(guess), compounding), accepted);
        }
    }

    /// The dated flows of SPEC-0015 AC4: -100, then +31 after 365 days (Actual/365 Fixed).
    /// With monthly compounding XNPV(r) = -100 + 31 / (1 + r/12)^12 is zero at
    /// r = 12 × (0.31^(1/12) − 1), about -1.1158: below -1 and inside the domain r > -12.
    fn solve_dated(
        amounts: (&str, &str),
        compounding: Compounding,
        guess: Option<&str>,
    ) -> Result<(XirrOutput, Explain)> {
        xirr(&XirrInput {
            cash_flows: dated(&[("2023-01-01", amounts.0), ("2024-01-01", amounts.1)]),
            day_count: None,
            compounding: Some(compounding),
            guess: guess.map(d),
        })
    }

    /// 12 × (0.31^(1/12) − 1) at 50 digits (`scripts/reference_time.py`, `convert`), rounded
    /// to 28 decimal places.
    const MONTHLY_ROOT: &str = "-1.1158449337301205651637043860";

    /// AC3: with m = 12 an iterate of -1.5 is accepted. From a guess of -1.5 the function is
    /// positive, decreasing and convex, so every Newton iterate lies between -1.5 and the
    /// root: all of them are in (-12, -1], inside the domain of a monthly rate. Newton's
    /// method converges there and returns the rate; no fallback to bisection.
    #[test]
    fn r3_xirr_accepts_iterates_between_minus_m_and_minus_one_with_monthly_compounding() {
        for guess in [Some("-1.5"), None] {
            let (out, _) = solve_dated(("-100", "31"), Compounding::Monthly, guess).unwrap();
            assert_eq!(out.solver, IrrSolver::Newton, "guess {guess:?}");
            assert!(
                (out.xirr - d(MONTHLY_ROOT)).abs() <= d("1e-17"),
                "guess {guess:?}: {}",
                out.xirr
            );
        }
    }

    /// AC3: with m = 12 an iterate of -12 or below is rejected. From a guess of 5 the first
    /// Newton step is 5 − f(5)/f'(5), about -292 (f(5) = -100 + 31 / (1 + 5/12)^12, about
    /// -99.5; f'(5) = -31 / (1 + 5/12)^13, about -0.335): outside the domain, so Newton's
    /// method is abandoned and bisection inside the root interval returns the rate.
    #[test]
    fn r3_xirr_rejects_an_iterate_at_or_below_minus_m_with_monthly_compounding() {
        let (out, _) = solve_dated(("-100", "31"), Compounding::Monthly, Some("5")).unwrap();
        assert_eq!(out.solver, IrrSolver::Bisection);
        assert!(
            (out.xirr - d(MONTHLY_ROOT)).abs() <= d("1e-17"),
            "{}",
            out.xirr
        );
    }

    /// AC3: with continuous compounding -20 is accepted, because the domain has no bound.
    /// XNPV(r) = -100 + P e^(-r) with P = 100 e^(-20) rounded to 28 decimal places
    /// (e^(-20) = 2.0611536224385578279659403801558...e-9, Python `decimal` at 50 digits), so
    /// the root is -20 up to the rounding of P, about 10^-20. From a guess of -19 the first
    /// step is -19 − (e − 1), about -20.72, and the next ones rise to -20: every iterate is
    /// below -1. No grid interval holds the root (the grid ends at ln 0.01, about -4.6), so
    /// the rate can come from Newton's method only.
    #[test]
    fn r3_xirr_accepts_any_iterate_with_continuous_compounding() {
        let (out, _) = solve_dated(
            ("-100", "0.0000002061153622438557827966"),
            Compounding::Continuous,
            Some("-19"),
        )
        .unwrap();
        assert_eq!(out.solver, IrrSolver::Newton);
        assert!((out.xirr - d("-20")).abs() <= d("1e-15"), "{}", out.xirr);
    }

    /// AC3: with m = 1, -1 is rejected. NPV(r) = -100 + 0.5 / (1 + r) has its root at
    /// -0.995, below the grid (which starts at -0.99), so only Newton's method can find it.
    /// From the default guess 0.10 the first step is 0.1 − (-99.545...)/(-0.4132...), about
    /// -240.8: at or below -1, outside the domain of a rate per period. The solver reports
    /// that it did not converge; it never follows an iterate outside the domain.
    #[test]
    fn r3_irr_rejects_an_iterate_at_or_below_minus_one_for_a_rate_per_period() {
        let e = irr(&IrrInput {
            cash_flows: vec![d("-100"), d("0.5")],
            guess: None,
        })
        .unwrap_err();
        assert_eq!(e.code(), "FM-E005", "{e}");
        // Inside the domain the same root is found: -0.9952 is an accepted iterate.
        let (out, _) = irr(&IrrInput {
            cash_flows: vec![d("-100"), d("0.5")],
            guess: Some(d("-0.994")),
        })
        .unwrap();
        assert_eq!(out.solver, IrrSolver::Newton);
        assert!((out.irr - d("-0.995")).abs() <= d("1e-17"), "{}", out.irr);
    }
}
