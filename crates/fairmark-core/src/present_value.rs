//! One present value function for the whole core (SPEC-0015 R5 to R13, ADR 0019 part 2).
//!
//! This module is the single source of:
//!
//! - the compounding factor of a period, of a curve, at mid period, at a fractional time and
//!   under continuous compounding ([`CompoundingFactor`], [`Basis`]);
//! - the present value of an amount, the amount divided by its factor and rounded once
//!   ([`present_value`], [`value`]);
//! - the discount factor a method outputs or shows, which is the present value of 1 and
//!   therefore the same number in every place ([`discount_factor`]);
//! - the annuity factor and the accumulation, each one rational expression rounded once
//!   ([`Annuity`], decision D16).
//!
//! The numbers are computed in [`arithmetic`], which holds the rules, the guarantees by
//! class and the proof that the fixed-width path with its exact fallback returns the exact
//! result. This file gives them the errors of the engine, the text of a formula and the
//! explain steps.
//!
//! The eight rules of the plan (section B):
//!
//! 1. The factor is exact: held as what defines it, never as a rounded decimal.
//! 2. One quantity, one value: a result depends on its exact value alone.
//! 3. Mid period: the factor at the start of the period times the square root of the base.
//! 4. A reported discount factor is [`discount_factor`], computed once.
//! 5. A fractional time is `exp(m t ln(1 + r/m))` at the fixed working width; a whole
//!    exponent is exact.
//! 6. Continuous compounding is `exp(r t)` at the fixed working width; a value below the
//!    precision is 0 with its flag, a value beyond the range is an error.
//! 7. One rounding: never from a rounded factor.
//! 8. The function returns the value; nothing is padded. Its text in a result is the
//!    canonical form of ADR 0019, applied where the result becomes JSON (issue #475).

mod arithmetic;

use rust_decimal::Decimal;

use crate::error::{base_below_precision, base_beyond_range, FairmarkError, Result};
use crate::explain::Explain;
use crate::num::text;
use crate::rates::{BuildingBlocks, Compounding};
use crate::wide::{Bounded, Exact, Rational, Rounded, Series};

pub(crate) use arithmetic::{
    Annuity, Basis, CompoundingFactor, Description, HalfPeriod, Outcome, PowerOfBase, Refused,
    Time, YearRatio,
};

/// The note of an explain step that reports a value below the decimal precision (SPEC-0015
/// R7), a literal for `concat!`. The wording is written once, here: every label of that
/// condition carries it ([`BELOW_PRECISION_STEP`], the steps of `tvm::annuity_factor`).
macro_rules! below_precision {
    () => {
        "below the decimal precision (10^-28), taken as 0, its limit"
    };
}

pub(crate) use below_precision;

/// Label of the explain step that reports a value below the decimal precision (SPEC-0015
/// R7), for `format!`.
pub(crate) const BELOW_PRECISION_STEP: &str = below_precision!();

/// Whether `rate` lies in the domain of a rate with the given compounding: `rate > -m` on
/// the decimal as read, no bound for continuous compounding (SPEC-0015 R1). The rule is
/// written once, in [`arithmetic::in_domain`]; `rates::in_domain` is this function.
pub(crate) fn in_domain(rate: Decimal, compounding: Compounding) -> bool {
    arithmetic::in_domain(rate, compounding.per_year())
}

impl From<Refused> for FairmarkError {
    /// The error of the engine for each refusal. The method that knows the field names it:
    /// `error::rate_field` for `FM-E003`, `rename_pointers` and `between` for the pointers
    /// of `FM-E008`.
    fn from(refused: Refused) -> Self {
        match refused {
            Refused::RateOutOfDomain { rate, .. } => FairmarkError::RateOutOfRange(rate),
            Refused::BaseBelowPrecision {
                rate,
                periods_per_year,
            } => base_below_precision(rate, periods_per_year),
            Refused::GrowthOutOfDomain { growth } => {
                crate::input_checks::growth_out_of_range(growth, "/growth")
            }
            Refused::PeriodsBeyondRange => FairmarkError::Overflow("exponent"),
            Refused::NotAProductOfPeriods => {
                FairmarkError::Internal("a period was added to a factor that ends a curve")
            }
            Refused::NoYearBasis => FairmarkError::Internal("a year fraction over zero days"),
        }
    }
}

/// A value of the shared function as a method reports it: a present value, a discount
/// factor or an amount carried forward.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reported {
    /// The value, rounded once; 0 when the exact value is below the precision.
    pub value: Decimal,
    /// The division or the product performed, with the numbers substituted (SPEC-0015 R9).
    pub formula: String,
    /// The exact value is not zero and is below half of 10^-28: `value` is 0, its limit
    /// (SPEC-0015 R7).
    pub below_precision: bool,
}

/// The decimal of an outcome and whether it is below the precision; a value beyond the
/// range is `FM-E008` naming `what`; a method of SPEC-0015 R13 reports it with
/// `error::beyond_range`, which names the inputs that set the size.
pub(crate) fn settled(outcome: Outcome, what: &'static str) -> Result<(Decimal, bool)> {
    match outcome.rounded {
        Rounded::Value(value) => Ok((value, false)),
        Rounded::BelowPrecision => Ok((Decimal::ZERO, true)),
        Rounded::BeyondRange => Err(FairmarkError::Overflow(what)),
    }
}

/// The base of a compounding period, `1 + rate / m`, rounded once (class 1). Outside the
/// domain of the rate it is `FM-E003` (R1); inside it, with a base below the precision or
/// beyond the decimal range, `FM-E008` at the rate (R2, decision D27).
pub(crate) fn period_base(rate: Decimal, periods_per_year: u32) -> Result<Decimal> {
    match arithmetic::rounded_period_base(rate, periods_per_year)? {
        Rounded::Value(base) => Ok(base),
        // `rounded_period_base` refuses a base below the precision.
        Rounded::BelowPrecision => Err(FairmarkError::Internal(
            "a base below the precision was not refused",
        )),
        // A rate so large that its base cannot be held, at the rate (decision D27).
        Rounded::BeyondRange => Err(base_beyond_range(rate, periods_per_year)),
    }
}

/// The growth of one unit over `factor`, the factor itself rounded once, and whether its
/// exact value is below the precision (then it is 0, its limit). Beyond the range it is
/// `FM-E008`. Same guarantees as [`present_value`].
pub(crate) fn growth(factor: &CompoundingFactor) -> Result<(Decimal, bool)> {
    settled(
        arithmetic::compounded(Decimal::ONE, factor),
        "growth factor",
    )
}

/// The growth of one unit over `factor` as the one rounding gives it: a value, below the
/// precision, or beyond the range. For a caller that reports each outcome itself
/// (`rates.convert`, SPEC-0015 R4 and decision D19); same number as [`growth`].
pub(crate) fn growth_rounded(factor: &CompoundingFactor) -> Rounded {
    arithmetic::compounded(Decimal::ONE, factor).rounded
}

/// The present value of `amount` alone, without the text of its formula: for the sums a
/// solver evaluates many times. Same number as [`present_value`], by the same function.
pub(crate) fn value(amount: Decimal, factor: &CompoundingFactor) -> Result<Decimal> {
    settled(arithmetic::present_value(amount, factor), "present value").map(|(value, _)| value)
}

/// The present value of `amount`: the amount divided by its compounding factor, rounded
/// once, with the text of the division.
pub(crate) fn present_value(amount: Decimal, factor: &CompoundingFactor) -> Result<Reported> {
    present_value_over(amount, factor, factor_text(&factor.description()))
}

/// [`present_value`] with the divisor written as the formula of the method writes it,
/// `divisor` with the numbers substituted: `(1 + r)^t` at every `t` of `tvm.npv`, the year
/// fraction of `tvm.xnpv`. The same number as [`present_value`] and [`value`]; only the text
/// differs (SPEC-0015 R9).
pub(crate) fn present_value_over(
    amount: Decimal,
    factor: &CompoundingFactor,
    divisor: String,
) -> Result<Reported> {
    let (value, below_precision) =
        settled(arithmetic::present_value(amount, factor), "present value")?;
    Ok(Reported {
        value,
        formula: format!("{amount} / {divisor}", amount = text(amount)),
        below_precision,
    })
}

/// The building blocks a value of `factor` uses, for `explain.conventions`: a product of
/// period bases or a half period is computed exactly and rounded once (classes 1 and 2); a
/// fractional time and continuous compounding are series (class 3).
pub(crate) fn blocks(factor: &CompoundingFactor) -> BuildingBlocks {
    let series = matches!(
        factor.description(),
        Description::FractionalPower { .. } | Description::Continuous { .. }
    );
    BuildingBlocks {
        exact: !series,
        series,
    }
}

/// The discount factor of `factor`: the present value of 1 (rule 4).
pub(crate) fn discount_factor(factor: &CompoundingFactor) -> Result<Reported> {
    present_value(Decimal::ONE, factor)
}

/// `amount` carried forward: the amount times its compounding factor, rounded once, with the
/// text of the product. Same guarantees as [`present_value`]; a value beyond the range is
/// `FM-E008`.
pub(crate) fn compounded(amount: Decimal, factor: &CompoundingFactor) -> Result<Reported> {
    let (value, below_precision) =
        settled(arithmetic::compounded(amount, factor), "compounded value")?;
    Ok(Reported {
        value,
        formula: format!(
            "{amount} × {}",
            factor_text(&factor.description()),
            amount = text(amount)
        ),
        below_precision,
    })
}

/// Writes the explain step of a reported value (SPEC-0015 R9) and, when the value is below
/// the precision, says so in the label (R7).
pub(crate) fn step(ex: &mut Explain, label: impl Into<String>, pv: &Reported) {
    let label = label.into();
    let label = if pv.below_precision {
        format!("{label} ({BELOW_PRECISION_STEP})")
    } else {
        label
    };
    ex.step(label, pv.formula.clone(), pv.value);
}

/// A sum of values of the shared function of one sign, held before their one rounding
/// (SPEC-0015 R20): the present values of the negative flows, or the compounded values of the
/// positive flows, of `tvm.mirr` and `tvm.xmirr`. The sums a method shows are the decimal sums of
/// the values shown; this one is never shown, only divided by another ([`growth_of`]).
///
/// Guarantee: within `2^-199` of the exact sum in relative terms, for fewer than `2^45` terms.
/// Every term is within `2^-200` of its exact value ([`arithmetic::held`]) and has the sign of
/// the sum, so the sum of the terms held is within `2^-200` of the exact sum; each addition is a
/// truncation of at most `u = 2^-254` of the partial sum, so `n` additions add at most `n u`.
#[derive(Default)]
pub(crate) struct HeldSum(Option<Series>);

impl HeldSum {
    /// Adds `amount / factor` (`divide`) or `amount × factor`, before its rounding.
    pub(crate) fn add(&mut self, amount: Decimal, factor: &CompoundingFactor, divide: bool) {
        if let Some(term) = arithmetic::held(amount, factor, divide) {
            self.0 = Some(match self.0.take() {
                Some(sum) => sum.add(&term),
                None => term,
            });
        }
    }
}

/// The growth `FV+ / −PV−` of `tvm.mirr` and `tvm.xmirr` from the two sums before their
/// rounding (SPEC-0015 R20), as the exact value of the quotient held: within `2^-196` of the
/// exact quotient of the exact sums (each sum within `2^-199`, the division `u`). `None` when a sum is empty or the quotient lies beyond
/// `2^(±65536)`, where no decimal rate can come from it.
pub(crate) fn growth_of(positive: &HeldSum, negative: &HeldSum) -> Option<Exact> {
    let (fv, pv) = (positive.0.as_ref()?, negative.0.as_ref()?);
    fv.div(&pv.neg())?.to_exact()
}

/// The cumulative values of a periodic series at one rate per period, the first flow at
/// t = 0, each the exact cumulative value rounded once, their signs decided exactly, and the
/// recovery they give (SPEC-0016 R1, R5, R20, R25; audit D1 and F1).
///
/// The exact cumulative value of period k is `C_k = Σ_(t ≤ k) CF_t / (1 + r)^t`, a rational
/// number; with a rate of zero it is the exact cumulative cash flow. A value shown is `C_k`
/// rounded once, never the decimal sum of the rounded values, so the value shown and the
/// decision taken on its sign never disagree: a value below the precision is shown as 0 and
/// its sign is the sign of `C_k`.
///
/// Cost (second review of #496, N1; ADR 0019 P2). Each `C_k` is first held at the fixed working
/// width with a proven error bound ([`Bounded`]): the present values of the positive flows and
/// those of the negative flows are summed apart (sums of one sign keep their bound), and `C_k`
/// is their difference, formed afresh at each period. When the bound decides the rounding
/// ([`Bounded::round`]), the rounding is the exact one, and so is the sign: a bounded value has
/// the sign of the exact value. Otherwise, at an exact zero or next to a halfway point, `C_k`
/// is computed exactly from the recurrence `N_k = N_(k−1) (1 + r) + CF_k`, `C_k = N_k /
/// (1 + r)^k`, advanced from where it stopped and keeping only `N_(k−1)` and `N_k`. The memory
/// is linear in the horizon; the time is linear unless an exact value is needed late in a long
/// series. The result is the one of the exact values in every case.
pub(crate) struct ExactCumulative {
    /// Each cumulative value rounded once: a value, below the precision (shown as 0), or
    /// beyond the range.
    pub values: Vec<Rounded>,
    /// Whether the exact cumulative value of each period is below zero.
    pub negative: Vec<bool>,
    /// The period of recovery: the first period, after the first negative cumulative value, at
    /// which the cumulative value is at least zero.
    pub recovery: Option<usize>,
    /// `(k − 1) + (−C_(k−1)) / PV_k` at the period of recovery `k`, rounded once, when asked for:
    /// the linear payback period.
    pub linear_period: Option<Rounded>,
}

/// The exact recurrence, advanced on demand.
struct Carried<'a> {
    base: Exact,
    flows: &'a [Decimal],
    /// The number of periods incorporated, `N_(done−1)` in `current`.
    done: usize,
    previous: Option<Exact>,
    current: Option<Exact>,
}

impl Carried<'_> {
    /// `N_(k−1)`, for a period `k` from 1 that the recurrence has not passed by more than one:
    /// `previous` when `N_k` is already incorporated, otherwise the recurrence advanced to
    /// `k − 1` (which returns `current` unchanged when it is there already).
    fn before(&mut self, k: usize) -> Option<&Exact> {
        if self.done == k + 1 {
            self.previous.as_ref()
        } else {
            Some(self.at(k - 1))
        }
    }

    /// `N_k`, after `N_(k−1)` in `previous`; `k` is never below a period already reached.
    fn at(&mut self, k: usize) -> &Exact {
        while self.done <= k {
            let cf = Exact::of(self.flows[self.done]);
            let next = match &self.current {
                Some(c) => c.mul(&self.base).add(&cf),
                None => cf,
            };
            self.previous = self.current.replace(next);
            self.done += 1;
        }
        self.current
            .as_ref()
            .unwrap_or_else(|| unreachable!("a period was incorporated"))
    }

    /// `C_k = N_k / (1 + r)^k`, exact.
    fn cumulative(&mut self, k: usize) -> Exact {
        let power = self.base.powi(u32::try_from(k).unwrap_or(u32::MAX));
        let n = self.at(k).clone();
        // The base is above zero (a rate above −1), so is its power.
        n.div(&power).unwrap_or(n)
    }
}

impl ExactCumulative {
    /// The cumulative values of `flows` at `rate`, a rate above −1 (checked by the caller), with
    /// the linear payback period when `linear`.
    pub(crate) fn new(rate: Decimal, flows: &[Decimal], linear: bool) -> Self {
        let mut carried = Carried {
            base: Exact::one().add(&Exact::of(rate)),
            flows,
            done: 0,
            previous: None,
            current: None,
        };
        let one = <Bounded as Rational>::of(Decimal::ONE);
        let base = one.add(&<Bounded as Rational>::of(rate));
        // 1 / (1 + r)^k, at the fixed width.
        let mut discount = one.clone();
        let (mut positive, mut negative_sum) = (
            <Bounded as Rational>::of(Decimal::ZERO),
            <Bounded as Rational>::of(Decimal::ZERO),
        );
        let mut values = Vec::with_capacity(flows.len());
        let mut negative = Vec::with_capacity(flows.len());
        let (mut recovery, mut linear_period) = (None, None);
        let mut after_a_negative = false;
        let mut before: Option<Bounded> = None;
        for (k, cf) in flows.iter().enumerate() {
            if k > 0 {
                // A base above zero is not zero at the fixed width.
                discount = discount.div(&base).unwrap_or(discount);
            }
            let term = <Bounded as Rational>::of(*cf).mul(&discount);
            if cf.is_sign_negative() {
                negative_sum = negative_sum.sub(&term);
            } else {
                positive = positive.add(&term);
            }
            let fast = positive.sub(&negative_sum);
            let (rounded, below) = match fast.round() {
                Some(rounded) => {
                    let below = match rounded {
                        Rounded::Value(v) => v.is_sign_negative() && !v.is_zero(),
                        // A bounded value has the sign of the exact value.
                        _ => fast.held().is_negative(),
                    };
                    (rounded, below)
                }
                None => {
                    let exact = carried.cumulative(k);
                    (exact.round(), exact.is_negative())
                }
            };
            if recovery.is_none() && after_a_negative && !below {
                recovery = Some(k);
                if linear {
                    linear_period = Some(Self::linear(&mut carried, before.as_ref(), &term, k));
                }
            }
            after_a_negative |= below;
            values.push(rounded);
            negative.push(below);
            before = Some(fast);
        }
        Self {
            values,
            negative,
            recovery,
            linear_period,
        }
    }

    /// `(k − 1) + (−C_(k−1)) / PV_k`, rounded once: at the fixed width from the values held when
    /// the bound decides, otherwise exactly, `(k − 1) − N_(k−1) (1 + r) / CF_k`.
    fn linear(
        carried: &mut Carried<'_>,
        before: Option<&Bounded>,
        term: &Bounded,
        k: usize,
    ) -> Rounded {
        let whole = Decimal::from(k as u64 - 1);
        let fast = before.and_then(|c| {
            <Bounded as Rational>::of(Decimal::ZERO)
                .sub(c)
                .div(term)
                .map(|share| <Bounded as Rational>::of(whole).add(&share))
        });
        if let Some(rounded) = fast.and_then(|f| f.round()) {
            return rounded;
        }
        let base = carried.base.clone();
        let cf = Exact::of(carried.flows[k]);
        carried
            .before(k)
            .and_then(|n| n.neg().mul(&base).div(&cf))
            .map_or(Rounded::BeyondRange, |share| {
                Exact::of(whole).add(&share).round()
            })
    }
}

/// Where the flow of a period of a curve falls (SPEC-0002 R5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlowTime {
    /// At the end of the period: flow k divides by `G_k`.
    End,
    /// At the beginning of the period: flow k divides by `G_(k−1)`.
    Beginning,
    /// In the middle of the period: flow k divides by `G_(k−1) × (1 + r_k)^0.5` (rule 3).
    Mid,
}

/// The note of a cumulative growth below the precision (SPEC-0015 decision D24): the value
/// shown is 0, its limit (R7), and nothing divides by it.
const GROWTH_BELOW_PRECISION: &str =
    "below the decimal precision (10^-28): kept exact, the value shown is 0, its limit";

/// The note of a cumulative growth beyond the decimal range (decision D24): the value shown
/// is the largest decimal, a lower bound, and nothing divides by it.
const GROWTH_BEYOND_RANGE: &str = concat!(
    "beyond the decimal range, ",
    crate::error::decimal_range!(),
    ": kept exact, the value shown is the largest decimal"
);

/// The line of `explain.conventions` of a curve in chain form (SPEC-0015 R9, decision D24):
/// what the steps are and what recomputing them gives.
const CHAIN_CONVENTION: &str = "explain of the curve in chain form: G_k = G_(k−1) × (1 + r_k) is \
     the cumulative growth to the end of period k, shown rounded once from its exact value; \
     every discount factor and present value divides by the exact G, so recomputing the \
     formulas exactly gives every value shown, and recomputing a step from the rounded values \
     it refers to gives its value within 0.5 + max(5, 4 / G) units of its last digit, G being \
     the value shown that it divides or multiplies by (5.5 units when G is at least 0.8); a G \
     beyond the decimal range or below the precision is kept exact and its step says so";

/// A curve of period rates: the compounding factor of the flow of each period and its
/// explain (SPEC-0015 R5, R9, rule 3, decision D24).
///
/// The factor of period k is `G_k = Π_{i ≤ k} (1 + r_i)` at the end of the period,
/// `G_(k−1)` at its beginning and `G_(k−1) × (1 + r_k)^0.5` at mid period, each held exactly
/// (rule 1). When the rates are not all equal the explain is a chain, linear in the horizon:
/// one step for each cumulative growth `G_k = G_(k−1) × (1 + r_k)`, its value rounded once
/// from the exact product, and the discount factor and the present value of each flow divided
/// by a `G`. Every value is computed from the exact factor and rounded once (rule 7), so the
/// rounded `G` shown never enters a value. With one rate for every period the explain keeps
/// the power of the base, `(1 + r)^k`, which is short at every horizon.
pub(crate) struct Curve {
    rates: Vec<Decimal>,
    time: FlowTime,
    /// `G_k` for k = 1 to n.
    growths: Vec<CompoundingFactor>,
    /// The compounding factor of the flow of each period.
    flows: Vec<CompoundingFactor>,
    /// `G_n`, or 1 for a curve without periods.
    end: CompoundingFactor,
    /// The rates are not all equal: the explain is a chain.
    chained: bool,
    /// For each `G_k` written so far, whether its step shows its value (`false`: kept exact).
    shown: Vec<bool>,
}

impl Curve {
    /// The curve of `rates` with the flows at `time`. `FM-E003` for a rate at or below -1.
    pub(crate) fn new(rates: &[Decimal], time: FlowTime) -> Result<Self> {
        let mut end = CompoundingFactor::one();
        let mut growths = Vec::with_capacity(rates.len());
        let mut flows = Vec::with_capacity(rates.len());
        for r in rates {
            let start = end;
            end = start.then(*r)?;
            flows.push(match time {
                FlowTime::End => end.clone(),
                FlowTime::Beginning => start,
                FlowTime::Mid => start.half_period(*r)?,
            });
            growths.push(end.clone());
        }
        Ok(Self {
            rates: rates.to_vec(),
            time,
            growths,
            flows,
            end,
            chained: rates.windows(2).any(|pair| pair[0] != pair[1]),
            shown: Vec::with_capacity(rates.len()),
        })
    }

    /// The compounding factor of the flow of each period.
    pub(crate) fn factors(&self) -> &[CompoundingFactor] {
        &self.flows
    }

    /// `G_n`, the factor at the end of the last period.
    pub(crate) fn end(&self) -> &CompoundingFactor {
        &self.end
    }

    /// Writes the line of `explain.conventions` of a chain (decision D24); nothing with one
    /// rate for every period.
    pub(crate) fn convention(&self, ex: &mut Explain) {
        if self.chained {
            ex.convention(CHAIN_CONVENTION);
        }
    }

    /// The discount factor and the present value of `amount`, the flow of period `k + 1`,
    /// with their explain steps `Period k: discount factor` and `Period k: present value`
    /// (R8, R9), each the present value of the shared function on the exact factor. In a
    /// chain the step of the cumulative growth that the flow divides by comes first, and the
    /// step of `G_k` follows the flow of period k when the next flow divides by it.
    ///
    /// A discount factor beyond the decimal range (a factor below about 1.26 × 10^-29) is
    /// `None` and has no step, while the present value, computed from the same exact factor,
    /// may still fit (SPEC-0015 decision D26); the caller reports it. A present value beyond
    /// the range is `FM-E008`.
    pub(crate) fn discount(
        &mut self,
        ex: &mut Explain,
        k: usize,
        amount: Decimal,
    ) -> Result<(Option<Reported>, Reported)> {
        let period = k + 1;
        let factor = &self.flows[k];
        if !self.chained {
            let df = representable(discount_factor(factor))?;
            if let Some(df) = &df {
                step(ex, format!("Period {period}: discount factor"), df);
            }
            let pv = present_value(amount, factor)?;
            step(ex, format!("Period {period}: present value"), &pv);
            return Ok((df, pv));
        }
        if self.time == FlowTime::End {
            self.growth_step(ex, k);
        }
        let rate = text(self.rates[k]);
        let (divisor, growth) = match (self.time, period) {
            (FlowTime::End, _) => (format!("G_{period}"), Some(period)),
            (FlowTime::Beginning, 1) => ("1".to_owned(), None),
            (FlowTime::Beginning, _) => (format!("G_{}", period - 1), Some(period - 1)),
            (FlowTime::Mid, 1) => (format!("(1 + {rate})^0.5"), None),
            (FlowTime::Mid, _) => (
                format!("[G_{} × (1 + {rate})^0.5]", period - 1),
                Some(period - 1),
            ),
        };
        // A step that divides by a G kept exact says so: it never reads as a division by the
        // 0 or the largest decimal that the step of that G shows.
        let note = match growth {
            Some(g) if !self.shown[g - 1] => format!(" (divided by the exact G_{g})"),
            _ => String::new(),
        };
        let factor = &self.flows[k];
        let df = representable(present_value_over(Decimal::ONE, factor, divisor.clone()))?;
        if let Some(df) = &df {
            step(ex, format!("Period {period}: discount factor{note}"), df);
        }
        let pv = present_value_over(amount, factor, divisor)?;
        step(ex, format!("Period {period}: present value{note}"), &pv);
        if self.time != FlowTime::End && period < self.flows.len() {
            self.growth_step(ex, k);
        }
        Ok((df, pv))
    }

    /// The step of `G_(k+1)`: its formula refers to the step before it, its value is the exact
    /// growth rounded once; beyond the range or below the precision it is kept exact and the
    /// step says so.
    fn growth_step(&mut self, ex: &mut Explain, k: usize) {
        let g = k + 1;
        let rate = text(self.rates[k]);
        let formula = if g == 1 {
            format!("1 + {rate}")
        } else {
            format!("G_{} × (1 + {rate})", g - 1)
        };
        let label = format!("Period {g}: cumulative growth G_{g}");
        let (label, value, shown) = match growth_rounded(&self.growths[k]) {
            Rounded::Value(value) => (label, value, true),
            Rounded::BelowPrecision => (
                format!("{label} ({GROWTH_BELOW_PRECISION})"),
                Decimal::ZERO,
                false,
            ),
            Rounded::BeyondRange => (
                format!("{label} ({GROWTH_BEYOND_RANGE})"),
                Decimal::MAX,
                false,
            ),
        };
        ex.step(label, formula, value);
        self.shown.push(shown);
    }
}

/// A reported value, or `None` when it exceeds the decimal range (the `FM-E008` of
/// [`settled`]); every other error is returned.
pub(crate) fn representable(value: Result<Reported>) -> Result<Option<Reported>> {
    match value {
        Ok(value) => Ok(Some(value)),
        Err(FairmarkError::Overflow(_)) => Ok(None),
        Err(other) => Err(other),
    }
}

/// One power of a period base: `(1 + r)`, `(1 + r)^n`, `(1 + r / m)^n`.
fn power_text(power: &PowerOfBase) -> String {
    let base = match power.periods_per_year {
        1 => format!("(1 + {})", text(power.rate)),
        m => format!("(1 + {} / {m})", text(power.rate)),
    };
    match power.periods {
        1 => base,
        n if n < 0 => format!("{base}^({n})"),
        n => format!("{base}^{n}"),
    }
}

/// The text of a time in years as an exponent writes it (SPEC-0015 R9, decision D23): a
/// decimal in its canonical text; the exact ratio of a day count as its fractions, `177 / 365`
/// or `366 / 366 + 1 + 59 / 365`. `in_product` puts a sum in parentheses, for a time that
/// multiplies a rate or a number of periods.
pub(crate) fn time_text(time: &Time, in_product: bool) -> String {
    match time {
        Time::Decimal(t) => text(*t).to_string(),
        Time::Ratio(ratio) => {
            let fraction = |f: arithmetic::Fraction| format!("{} / {}", f.numerator, f.denominator);
            match ratio.across {
                None => fraction(ratio.first),
                Some((years, last)) => {
                    let sum = format!("{} + {years} + {}", fraction(ratio.first), fraction(last));
                    if in_product {
                        format!("({sum})")
                    } else {
                        sum
                    }
                }
            }
        }
    }
}

/// `base^time` with the time as an exponent: a decimal or a single fraction follows the
/// base, `^0.5` or `^(177 / 365)`; a sum is in parentheses, `^(366 / 366 + 1 + 59 / 365)`.
pub(crate) fn power_of_time(base: &str, time: &Time) -> String {
    match time {
        Time::Decimal(_) => format!("{base}^{}", time_text(time, true)),
        Time::Ratio(_) => format!("{base}^({})", time_text(time, false)),
    }
}

/// The text of a compounding factor, as the divisor of a present value.
fn factor_text(description: &Description) -> String {
    match description {
        Description::Product {
            powers,
            half_period,
        } => {
            let mut parts: Vec<String> = powers.iter().map(power_text).collect();
            match half_period {
                Some(HalfPeriod::Later(rate)) => parts.push(format!("(1 + {})^0.5", text(rate))),
                Some(HalfPeriod::Earlier(rate)) => {
                    parts.push(format!("(1 + {})^(-0.5)", text(rate)))
                }
                None => {}
            }
            match parts.len() {
                0 => "1".to_owned(),
                1 => parts.remove(0),
                _ => format!("[{}]", parts.join(" × ")),
            }
        }
        Description::FractionalPower {
            rate,
            periods_per_year: 1,
            time,
        } => power_of_time(&format!("(1 + {})", text(rate)), time),
        Description::FractionalPower {
            rate,
            periods_per_year,
            time,
        } => format!(
            "(1 + {} / {periods_per_year})^({periods_per_year} × {})",
            text(rate),
            time_text(time, true)
        ),
        Description::Continuous { rate, time } => {
            format!("e^({} × {})", text(rate), time_text(time, true))
        }
    }
}

#[cfg(test)]
mod tests;
