//! Rate conventions: compounding, growth and discount factors, rate conversion
//! (ADR 0008, SPEC-0002 R3, R4).
//!
//! Every power, root, exponential and logarithm of a rate is computed by the one
//! implementation of `wide.rs` (SPEC-0015 decision D13, ADR 0019 part 2) and rounded once to
//! a decimal. A whole power is exact before that rounding, so the result is the correctly
//! rounded value (class 1); a fractional power, a root, `exp` and `ln` are series at a fixed
//! working width with a fixed number of terms, within one unit of the last representable
//! digit (class 3). The methods state the arithmetic they use in `explain.conventions`
//! ([`BuildingBlocks`]).

use crate::num::{operand, text};
use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::diagnostics::NotComputed;
use crate::error::{
    self, growth_below_precision, growth_beyond_range, growth_not_computed_convention,
    growth_not_computed_reason, rate_field, FairmarkError, Result,
};
use crate::explain::Explain;
use crate::frequency::Frequency;
use crate::method::Method;
use crate::num;
use crate::present_value::{self, Basis, CompoundingFactor, Reported};
use crate::wide::{self, Exact, Expression, Rational, Rounded, Series};

// The periodic values take their periods a year from the named frequencies of the engine
// (`frequency::Frequency`, SPEC-0010 R20).
/// How often interest is compounded within a year.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Compounding {
    /// Once a year: the rate is an effective annual rate.
    #[default]
    Annual,
    /// Twice a year (nominal rate / 2 per half year).
    SemiAnnual,
    /// Four times a year.
    Quarterly,
    /// Twelve times a year.
    Monthly,
    /// Continuously: growth factor e^(r t).
    Continuous,
    /// Six times a year, every two months (not twice a month): nominal rate / 6 per period.
    Bimonthly,
    /// Three times a year, every four months: nominal rate / 3 per period.
    FourMonthly,
}

impl Compounding {
    /// The named frequency of a periodic compounding, `None` for continuous compounding.
    pub fn frequency(self) -> Option<Frequency> {
        match self {
            Self::Annual => Some(Frequency::Annual),
            Self::SemiAnnual => Some(Frequency::SemiAnnual),
            Self::Quarterly => Some(Frequency::Quarterly),
            Self::Monthly => Some(Frequency::Monthly),
            Self::Bimonthly => Some(Frequency::Bimonthly),
            Self::FourMonthly => Some(Frequency::FourMonthly),
            Self::Continuous => None,
        }
    }

    /// The periodic compounding of a named frequency. The match is exhaustive, so a new
    /// `Frequency` fails to compile until it is mapped; a test checks that it is the inverse
    /// of [`Compounding::frequency`].
    pub fn of(frequency: Frequency) -> Compounding {
        match frequency {
            Frequency::Annual => Self::Annual,
            Frequency::SemiAnnual => Self::SemiAnnual,
            Frequency::FourMonthly => Self::FourMonthly,
            Frequency::Quarterly => Self::Quarterly,
            Frequency::Bimonthly => Self::Bimonthly,
            Frequency::Monthly => Self::Monthly,
        }
    }

    /// Compounding periods per year, `None` for continuous compounding.
    pub fn per_year(self) -> Option<u32> {
        self.frequency().map(Frequency::per_year)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Annual => "annual compounding (effective annual rate)",
            Self::SemiAnnual => "semi-annual compounding",
            Self::Quarterly => "quarterly compounding",
            Self::Monthly => "monthly compounding",
            Self::Continuous => "continuous compounding",
            Self::Bimonthly => "bimonthly compounding (every two months, 6 periods a year)",
            Self::FourMonthly => "four-monthly compounding (every four months, 3 periods a year)",
        }
    }
}

/// Whether `rate` lies in the domain of a rate with the given compounding: `rate > -m` for
/// `m` compounding periods a year, compared on the decimal as read and never on a rounded
/// `1 + rate / m`; no bound for continuous compounding (SPEC-0015 R1). The one statement of
/// the rule, shared with the present value function.
pub(crate) fn in_domain(rate: Decimal, compounding: Compounding) -> bool {
    crate::present_value::in_domain(rate, compounding)
}

/// The input check of a rate with its compounding, without computing a factor: `FM-E003`
/// outside its domain (SPEC-0015 R1, decided by [`in_domain`] inside the base), `FM-E008` at
/// the rate when its base `1 + rate / m` is below the precision of a decimal (R2). A
/// continuous rate has no bound. The caller names the field (`error::rate_field`).
pub(crate) fn check_rate(rate: Decimal, compounding: Compounding) -> Result<()> {
    match compounding.per_year() {
        Some(m) => period_base(rate, m).map(|_| ()),
        None => Ok(()),
    }
}

/// The building blocks of `wide.rs` that a result used, for its conventions (constitution
/// II): each kind of arithmetic that changes a number is stated once, in the words of
/// `wide.rs`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct BuildingBlocks {
    /// A whole power or another rational value, exact and rounded once (class 1).
    pub exact: bool,
    /// A fractional power, a root, an exponential or a logarithm (class 3).
    pub series: bool,
}

impl BuildingBlocks {
    /// Both kinds of `self` and of `other`.
    pub(crate) fn and(self, other: Self) -> Self {
        Self {
            exact: self.exact || other.exact,
            series: self.series || other.series,
        }
    }

    /// Writes one line of `explain.conventions` for each kind used.
    pub(crate) fn report(self, ex: &mut Explain) {
        if self.exact {
            ex.convention(wide::ROUNDING_CONVENTION);
        }
        if self.series {
            ex.convention(wide::series_convention());
        }
    }
}

/// `(1 + rate)^n` for a whole `n`, or its reciprocal, less 1 when `minus_one`: one rational
/// expression, rounded once.
struct WholePower {
    rate: Decimal,
    n: u32,
    reciprocal: bool,
    minus_one: bool,
}

impl Expression for WholePower {
    fn value<T: Rational>(&self) -> Option<T> {
        // The power of the rational arithmetic of `wide.rs`, named by its trait.
        let one = T::of(Decimal::ONE);
        let power = Rational::powi(&one.add(&T::of(self.rate)), self.n);
        let power = if self.reciprocal {
            one.div(&power)?
        } else {
            power
        };
        Some(if self.minus_one {
            power.sub(&one)
        } else {
            power
        })
    }
}

/// `(1 + rate)^exp`, less 1 when `minus_one`, rounded once (SPEC-0015 decision D13; ADR 0019
/// decision 8): the one entry of the core for a power of a rate. The base `1 + rate` is held
/// exactly, never rounded first, and so is the power before the subtraction: a growth over
/// `n` periods, `(1 + g)^n − 1`, is `pow(g, n, true)`.
///
/// A whole exponent is class 1: the exact power, or its reciprocal for an exponent below
/// zero, less 1 when asked, rounded once to the nearest decimal, a tie to the even last digit.
/// It is computed at the fixed working width with a proven error bound and again in exact
/// arithmetic only when that bound cannot decide the rounding (`wide::round_once`), so the
/// result is the one of the exact value at every size. An exponent beyond 2^32 − 1 in
/// absolute value is `FM-E008`.
///
/// Any other exponent is class 3: `exp(exp × ln(1 + rate))` of `wide::pow`, within one unit
/// of the last representable digit; the base must be above zero. No caller subtracts 1 from a
/// fractional power, and the bound of class 3 is stated for the power alone: `minus_one` with
/// an exponent that is not whole is an internal error.
///
/// A result below the decimal precision is 0, its limit; one beyond the range is `FM-E008`.
pub(crate) fn pow(rate: Decimal, exp: Decimal, minus_one: bool) -> Result<Decimal> {
    let exponent = Exact::of(exp);
    let rounded = match exponent.to_whole() {
        Some(whole) => {
            let n = u32::try_from(whole.unsigned_abs())
                .map_err(|_| FairmarkError::Overflow("exponent"))?;
            let power = WholePower {
                rate,
                n,
                reciprocal: whole < 0,
                minus_one,
            };
            wide::round_once(&power).map(|(rounded, _)| rounded)
        }
        None if !minus_one => {
            let base = Exact::one().add(&Exact::of(rate));
            wide::pow(&base, &exponent).map(|power| power.round())
        }
        None => {
            return Err(FairmarkError::Internal(
                "a fractional power less 1 is not a building block",
            ))
        }
    };
    rounded
        .and_then(|rounded| rounded.value())
        .ok_or(FairmarkError::Overflow("power"))
}

/// The rate with `per_year` periods a year whose growth over `periods` periods is `growth`:
/// `per_year × (growth^(1 / periods) − 1)`, for a growth above zero: [`root_rate`] with the
/// exponent `1 / periods`, exact.
pub(crate) fn rate_from_growth(growth: &Exact, periods: u32, per_year: u32) -> Result<Decimal> {
    let exponent = Exact::one()
        .div(&Exact::of(Decimal::from(periods)))
        .ok_or(FairmarkError::Overflow("rate from a growth"))?;
    root_rate(growth, &exponent, per_year)
}

/// Φ(q, T) of SPEC-0016 R8 and the root of `tvm.mirr` (SPEC-0015 R20): the rate of
/// `compounding` that grows 1 into `growth` over `years`, an exact time above zero (a whole
/// number of periods, or a ratio of a day count), rounded once, with the outcome of the
/// rounding: a value, below the precision, or beyond the range (SPEC-0015 R21). `None` for a
/// growth of zero or below, or an exponent whose powers `wide.rs` cannot form.
/// `m (q^(1 / (m T)) − 1)` with `m` periods a year, by [`root_rate`] with the exact exponent
/// `1 / (m T)`; `ln(q) / T` under continuous compounding, a series of `wide.rs` rounded once.
/// A whole `m T` gives the digits of [`rate_from_growth`] over `m T` periods: the exponent is
/// the same rational, and the series reads only its value.
///
/// `growth` is the quotient of two sums before their rounding, held at the working width of
/// `wide.rs` (SPEC-0015 R20): within `2^-196` of the exact quotient in relative terms
/// (`present_value::growth_of`).
///
/// Guarantee: within one unit of the last representable digit, for every growth above zero
/// and every time above zero. With `m` periods a year, see [`root_rate`]: a relative error
/// `δ ≤ 2^-196` of the growth moves `ln q` by at most `2 δ` in absolute terms and the root by at
/// most `732 δ < 2^-186` of itself, which the proof of [`root_rate`] admits in place of its
/// `2^-200`. Under continuous compounding `ln q` is held within `2^-242 |ln q|` of the
/// logarithm of the growth held, which is within `2 δ` of `ln` of the exact growth; with `T` at
/// least 1/366 of a year, the quotient by `T` (exact before its truncation of `u = 2^-254`) is
/// within `2 δ / T + 2^-242 |ln q| / T + u |rate| ≤ 732 × 2^-196 + 2^-241 |rate|`, that is within
/// `2^-186` in absolute terms plus `2^-241` of the rate: below a quarter of a unit of the last
/// representable digit, which is at least `10^-28 > 2^-94` and at least `2^-96` of the value.
pub(crate) fn rate_of_growth(
    growth: &Exact,
    years: &Exact,
    compounding: Compounding,
) -> Option<Rounded> {
    match compounding.per_year() {
        Some(m) => {
            let exponent = Exact::one().div(&years.mul(&Exact::of(Decimal::from(m))))?;
            root_rounded(growth, &exponent, m)
        }
        None => {
            if growth.compare(&Exact::one()).is_eq() {
                return Some(Rounded::Value(Decimal::ZERO));
            }
            wide::ln(growth)
                .and_then(|ln| ln.div(&Series::of(years)))
                .map(|rate| rate.round())
        }
    }
}

/// `per_year × (growth^exponent − 1)` for a growth above zero and an exact exponent above
/// zero: the one implementation of the root of a growth (ADR 0019 P2, SPEC-0015 decision D13).
/// The root, the subtraction and the product are carried at the working width of `wide.rs` and
/// rounded once (class 3). A growth of exactly 1 is the rate 0. A value below the precision or
/// beyond the range is `FM-E008` here; [`root_rounded`] reports which.
///
/// Guarantee: within one unit of the last representable digit of the exact value, for every
/// growth above zero, an exponent `1 / (per_year × T)` with `T` at least one day of a day count
/// (1/366 of a year) or one period, and `per_year` from 1 to 12. Proof. Write `R` for the
/// exact root and `x = per_year × (R − 1)` for the exact result. `wide::pow` holds `R` within
/// `2^-200` of itself; the subtraction and the product are truncations of `u = 2^-254` each.
/// - If `|x| < 7.9`, the last representable digit of `x` is the 28th decimal place and
///   `R < 1 + 7.9`, so the error before the rounding is at most
///   `12 × 8.9 × 2^-200 + 2 u × 7.9 < 2^-192`, far below a quarter of `10^-28`.
/// - If `|x| ≥ 7.9`, `|R − 1| ≥ 7.9 / 12 > 0.65`, so `R / |R − 1| < 2.6` and the relative
///   error of `R − 1` is below `2.6 × 2^-200 + u`; with the product it is below `2^-198`,
///   while one unit of the last representable digit is at least `2^-96` of the value.
///
/// In both cases the value before the rounding is within a quarter unit of `x`, and the one
/// rounding adds at most half a unit: the result is one of the two decimals next to `x`. The
/// same holds with `R` within `2^-186` of itself (a growth held within `2^-196`,
/// [`rate_of_growth`]): the bounds become `2^-178` and `2^-184`. The callers pass a decimal, the
/// quotient of two decimals or the quotient of two sums held at the working width, whose
/// logarithm is below `2^16` in absolute value, and an exponent of at most 366 (one day under
/// Actual/365 or Actual/360 at annual compounding is 1/365 or 1/360; `per_year × T` is never
/// smaller): the argument of the exponential stays below `2^25`, within the `2^32` that
/// `wide::pow` requires.
fn root_rate(growth: &Exact, exponent: &Exact, per_year: u32) -> Result<Decimal> {
    root_rounded(growth, exponent, per_year)
        .and_then(Rounded::value)
        .ok_or(FairmarkError::Overflow("rate from a growth"))
}

/// [`root_rate`] with the outcome of its one rounding; `None` for a growth of zero or below.
fn root_rounded(growth: &Exact, exponent: &Exact, per_year: u32) -> Option<Rounded> {
    if growth.compare(&Exact::one()).is_eq() {
        return Some(Rounded::Value(Decimal::ZERO));
    }
    let root = wide::pow(growth, exponent)?;
    let one = Series::of(&Exact::one());
    let times = Series::of(&Exact::of(Decimal::from(per_year)));
    Some(root.sub(&one).mul(&times).round())
}

/// `1 + rate / m`, rounded once, for a rate in its domain: `FM-E003` when `rate <= -m`
/// (SPEC-0015 R1, decided on the rate as read), `FM-E008` at the rate when the base is below
/// the precision of a decimal (R2).
fn period_base(rate: Decimal, m: u32) -> Result<Decimal> {
    present_value::period_base(rate, m)
}

/// The growth of one unit over `t` years at `rate` with the given compounding, rounded once
/// by the shared function (`present_value`), and whether its exact value is below the
/// precision (then it is 0, its limit). The domain of the rate is checked first (R1, R2).
fn growth(rate: Decimal, compounding: Compounding, t: Decimal) -> Result<(Decimal, bool)> {
    let factor = CompoundingFactor::dated(rate, compounding.per_year(), t)?;
    present_value::growth(&factor)
}

/// Growth factor of one unit over `t` years at `rate` with the given compounding:
/// `(1 + rate / m)^(m t)` or `e^(rate t)`, rounded once. A whole exponent `m t` is the
/// correctly rounded value (class 1); any other exponent, and continuous compounding, is
/// within one unit of the last representable digit (class 3). A growth below the precision
/// is 0, its limit.
pub fn growth_factor(rate: Decimal, compounding: Compounding, t: Decimal) -> Result<Decimal> {
    growth(rate, compounding, t).map(|(value, _)| value)
}

/// Discount factor `1 / growth_factor`, the present value of 1 by the shared function
/// (`present_value::discount_factor`, ADR 0019 P2): the exact quotient rounded once. A whole
/// exponent `m t` gives the correctly rounded value (class 1); any other exponent, and
/// continuous compounding, is within one unit of the last representable digit (class 3). A
/// value below the precision is 0, its limit; a negative `t` (a time before the valuation
/// date) gives the compounding factor, `FM-E008` beyond the decimal range. The domain of the
/// rate is checked first (SPEC-0015 R1, R2).
pub fn discount_factor(rate: Decimal, compounding: Compounding, t: Decimal) -> Result<Decimal> {
    let factor = CompoundingFactor::dated(rate, compounding.per_year(), t)?;
    present_value::discount_factor(&factor).map(|df| df.value)
}

/// d(discount factor) / d(rate), the slope of [`discount_factor`]:
/// `−t (1 + rate / m)^(−m t − 1)`, or `−t e^(−rate t)` under continuous compounding, each
/// the present value of `−t` by the shared function, rounded once (decision D29).
pub fn discount_factor_derivative(
    rate: Decimal,
    compounding: Compounding,
    t: Decimal,
) -> Result<Decimal> {
    let basis = Basis::new(rate, compounding.per_year())?;
    let factor = match basis.factor_one_period_after(t) {
        Some(later) => later?,
        None => basis.factor(t)?,
    };
    present_value::present_value(-t, &factor).map(|pv| pv.value)
}

/// Rate with compounding `to` that gives the same growth over one year as `rate` with `from`.
///
/// The growth over one year is checked first ([`conversion_growth`]): a growth that is 0 as a
/// decimal is `FM-E008` at the rate, for every target (SPEC-0015 R4), and so is one beyond
/// the range. The rate is then computed from the rate given, never from that rounded growth
/// (issue #561, defect D-R): when the source frequency is a whole multiple of the target, the
/// rational expression `m' × ((1 + r / m)^k − 1)`, rounded once (class 1, [`WholeRatio`],
/// SPEC-0015 decision D32); otherwise the exact expression of [`Direct`], rounded once, within
/// one unit of the last representable digit (class 3).
pub fn equivalent_rate(rate: Decimal, from: Compounding, to: Compounding) -> Result<Decimal> {
    if from == to {
        return Ok(rate);
    }
    conversion_growth(rate, from, to)?;
    converted_rate(rate, from, to)
}

/// The rate with `to` compounding equivalent to `rate` with `from`, a rate whose growth over
/// one year was checked by [`conversion_growth`]: the one implementation of the target rate
/// for [`equivalent_rate`] and `rates.convert`.
fn converted_rate(rate: Decimal, from: Compounding, to: Compounding) -> Result<Decimal> {
    match WholeRatio::of(from, to) {
        Some(ratio) => ratio.rate(rate, Quote::Nominal),
        None => Direct::of(rate, from, to)?.rate(Quote::Nominal),
    }
}

/// The formula of [`converted_rate`] with the numbers substituted.
fn converted_formula(rate: Decimal, from: Compounding, to: Compounding) -> Result<String> {
    Ok(match WholeRatio::of(from, to) {
        Some(ratio) => ratio.formula(rate, Quote::Nominal),
        None => Direct::of(rate, from, to)?.formula(Quote::Nominal),
    })
}

/// A conversion that no whole ratio of the frequencies gives ([`WholeRatio`]), computed from
/// the exact quantities of the rate given and rounded once (issue #561, defect D-R of the
/// final audit of ade1d08): never from the growth over one year as rounded, which for a tiny
/// growth is far from the exact one (−64.5 continuous to monthly gave −11.9443009…, the exact
/// rate is −11.9444289…). With `m` the source frequency and `m'` the target one:
/// - periodic to periodic, `m / m'` not a whole number above 1: the rate per target period
///   `(1 + r / m)^(m/m') − 1`, the power of the exact base;
/// - periodic to continuous: `m × ln(1 + r / m)`, the logarithm of the exact base;
/// - continuous to periodic: the rate per target period `e^(r / m') − 1`, the exponential of
///   the exact quotient.
///
/// A nominal rate is `m'` times the rate per period, multiplied before the one rounding.
///
/// Guarantee: within one unit of the last representable digit of the exact value, for every
/// rate whose growth over one year a decimal holds as a value (the caller checks it). Proof.
/// For a periodic target, write `R` for the exact power or exponential and `x = t (R − 1)` for
/// the exact result, `t` = `m'` or 1. `wide::pow` holds `R` within `2^-200` of itself
/// (`|(m / m') ln(1 + r / m)| < 12 × 67`, far within its `2^32`); `wide::exp` holds it within
/// `2^-220`, and the reading of `r / m'` at the working width adds `|r / m'| u ≤ 67 u` of it,
/// `u = 2^-254`. The subtraction and the product are truncations of `u` each. This is the
/// error of [`root_rate`], whose proof holds unchanged: if `|x| < 7.9` the error before the
/// rounding is below `12 × 8.9 × 2^-200 + 2 u × 7.9 < 2^-192`, far below a quarter of
/// `10^-28`; otherwise `|R − 1| > 0.65` and the relative error is below `2^-198`, against a
/// unit of at least `2^-96` of the value. For a continuous target `ln` is within `2^-242` of
/// itself in relative terms and the product adds `u`: below `2^-240` of the value. The one
/// rounding adds at most half a unit, so the result is one of the two decimals next to `x`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Direct {
    rate: Decimal,
    /// Source periods a year, `m`; `None` for continuous compounding.
    source: Option<u32>,
    /// Target periods a year, `m'`; `None` for continuous compounding.
    target: Option<u32>,
}

impl Direct {
    /// The conversion of `rate` from `from` to `to`; an internal error for a whole ratio or
    /// the same compounding, which have their own rule.
    pub(crate) fn of(rate: Decimal, from: Compounding, to: Compounding) -> Result<Self> {
        if from == to || WholeRatio::of(from, to).is_some() {
            return Err(FairmarkError::Internal(
                "a whole ratio or the same compounding is not a direct conversion",
            ));
        }
        Ok(Self {
            rate,
            source: from.per_year(),
            target: to.per_year(),
        })
    }

    /// `1 + r / m`, exact.
    fn base(rate: Decimal, m: u32) -> Option<Exact> {
        Some(Exact::one().add(&Exact::of(rate).div(&Exact::of(Decimal::from(m)))?))
    }

    /// The value before its rounding, at the working width of `wide.rs`.
    fn held(self, quote: Quote) -> Option<Series> {
        let one = Series::of(&Exact::one());
        let times = |m: u32| match quote {
            Quote::Nominal => Series::of(&Exact::of(Decimal::from(m))),
            Quote::PerPeriod => one.clone(),
        };
        match (self.source, self.target) {
            (Some(m), Some(target)) => {
                let exponent =
                    Exact::of(Decimal::from(m)).div(&Exact::of(Decimal::from(target)))?;
                let power = wide::pow(&Self::base(self.rate, m)?, &exponent)?;
                Some(power.sub(&one).mul(&times(target)))
            }
            (Some(m), None) => {
                let ln = wide::ln(&Self::base(self.rate, m)?)?;
                Some(ln.mul(&Series::of(&Exact::of(Decimal::from(m)))))
            }
            (None, Some(target)) => {
                let share = Exact::of(self.rate).div(&Exact::of(Decimal::from(target)))?;
                let growth = wide::exp(&Series::of(&share));
                Some(growth.sub(&one).mul(&times(target)))
            }
            (None, None) => None,
        }
    }

    /// A lower bound above zero of the exact gross rate per target period, the power
    /// `(1 + r / m)^(m/m')` or the exponential `e^(r / m')` before 1 is subtracted, for a
    /// periodic target; `None` for a continuous target or a value `wide.rs` cannot hold.
    ///
    /// Proof. `wide::pow` holds the power within `2^-200` of itself in relative terms, so the
    /// exact power is at least `held / (1 + 2^-200) > held (1 − 2^-199)`. `wide::exp` holds the
    /// exponential within `2^-220` of the exponential of the argument it holds, which is within
    /// `|r / m'| u ≤ 67 u < 2^-247` of `r / m'` (`u = 2^-254`; `|r| ≤ 67` for a growth a
    /// decimal holds), so within `2^-219` of the exact exponential: the exact value is at least
    /// `held (1 − 2^-218)`. Both held values are above zero, and so are the bounds.
    pub(crate) fn gross_lower_bound(self) -> Option<Exact> {
        let one = Exact::one();
        let target = self.target?;
        let (held, margin_bits) = match self.source {
            Some(m) => {
                let exponent =
                    Exact::of(Decimal::from(m)).div(&Exact::of(Decimal::from(target)))?;
                (wide::pow(&Self::base(self.rate, m)?, &exponent)?, 199)
            }
            None => {
                let share = Exact::of(self.rate).div(&Exact::of(Decimal::from(target)))?;
                (wide::exp(&Series::of(&share)), 218)
            }
        };
        let margin = one.div(&Rational::powi(&Exact::of(Decimal::TWO), margin_bits))?;
        let bound = held.to_exact()?.mul(&one.sub(&margin));
        (!bound.is_negative() && !bound.is_zero()).then_some(bound)
    }

    /// The converted rate, the nominal rate or the rate per target period, rounded once. A
    /// value below the precision is 0, its limit, reported by the caller ([`converted`],
    /// decision D33); one beyond the range is `FM-E008`.
    pub(crate) fn rate(self, quote: Quote) -> Result<Decimal> {
        match self.held(quote).map(|held| held.round()) {
            Some(Rounded::Value(value)) => Ok(value),
            Some(Rounded::BelowPrecision) => Ok(Decimal::ZERO),
            _ => Err(FairmarkError::Overflow("rate conversion")),
        }
    }

    /// The formula of [`Direct::rate`] with the numbers substituted.
    pub(crate) fn formula(self, quote: Quote) -> String {
        let r = operand(self.rate);
        let base = |m: u32| match m {
            1 => format!("1 + {r}"),
            m => format!("1 + {r} / {m}"),
        };
        // A periodic target here has at least 2 periods a year: a periodic source to an annual
        // target is a whole ratio, and continuous to annual is written below without m'.
        let times = |m: u32, per_period: String| match quote {
            Quote::Nominal => format!("{m} × ({per_period})"),
            Quote::PerPeriod => per_period,
        };
        match (self.source, self.target) {
            (Some(m), Some(target)) => times(target, format!("({})^({m}/{target}) − 1", base(m))),
            (Some(1), None) => format!("ln({})", base(1)),
            (Some(m), None) => format!("{m} × ln({})", base(m)),
            (None, Some(1)) => format!("e^{r} − 1"),
            (None, Some(target)) => times(target, format!("e^({r} / {target}) − 1")),
            (None, None) => r,
        }
    }
}

/// How a converted rate is quoted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Quote {
    /// The nominal annual rate with the target compounding: `m'` times the rate per period.
    Nominal,
    /// The rate per period of the target compounding.
    PerPeriod,
}

/// A conversion between periodic compoundings whose source frequency `m` is a whole multiple
/// `k = m / m'` of the target frequency `m'`, with `k` above 1 (monthly to quarterly,
/// bimonthly to four-monthly, any frequency to annual). One target period holds exactly `k`
/// source periods, so the rate per target period is `(1 + r / m)^k − 1`: a rational
/// expression of the input, rounded once (SPEC-0015 decision D32).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WholeRatio {
    /// Source periods a year, `m`.
    source: u32,
    /// Source periods in one target period, `k = m / m'`.
    k: u32,
    /// Target periods a year, `m'`.
    target: u32,
}

impl WholeRatio {
    /// The whole ratio of a conversion from `from` to `to`, `None` when the ratio is not a
    /// whole number above 1 or either compounding is continuous.
    pub(crate) fn of(from: Compounding, to: Compounding) -> Option<Self> {
        let (source, target) = (from.per_year()?, to.per_year()?);
        (source > target && source % target == 0).then_some(Self {
            source,
            k: source / target,
            target,
        })
    }

    /// How many periods of the target compounding a quote counts: `m'` for the nominal rate,
    /// 1 for the rate per period.
    fn times(self, quote: Quote) -> u32 {
        match quote {
            Quote::Nominal => self.target,
            Quote::PerPeriod => 1,
        }
    }

    /// The converted rate, `times × ((1 + rate / m)^k − 1)`, the exact value rounded once,
    /// half to even, to the nearest decimal (`wide::round_once`, ADR 0019 P2): the correctly
    /// rounded value (class 1). The rate must be in its domain (checked by the caller with
    /// the growth over one year). A value below the precision is 0, its limit, as the
    /// division `nominal / m'` it replaces gives it, and its step says so ([`converted`],
    /// decision D33): only a rate per period can be, for a
    /// given rate within about `m' × 10^-28` of zero; the nominal rate has the sign of the
    /// given rate and at least its size when the rate is positive.
    pub(crate) fn rate(self, rate: Decimal, quote: Quote) -> Result<Decimal> {
        let expression = WholeRatioRate {
            rate,
            ratio: self,
            times: self.times(quote),
        };
        match wide::round_once(&expression).map(|(rounded, _)| rounded) {
            Some(Rounded::Value(value)) => Ok(value),
            Some(Rounded::BelowPrecision) => Ok(Decimal::ZERO),
            _ => Err(FairmarkError::Overflow("rate conversion")),
        }
    }

    /// The formula of [`WholeRatio::rate`] with the numbers substituted.
    pub(crate) fn formula(self, rate: Decimal, quote: Quote) -> String {
        let power = format!(
            "(1 + {rate} / {m})^{k} − 1",
            rate = operand(rate),
            m = self.source,
            k = self.k
        );
        match self.times(quote) {
            1 => power,
            times => format!("{times} × ({power})"),
        }
    }
}

/// `times × ((1 + rate / m)^k − 1)`, one rational expression of [`WholeRatio::rate`].
struct WholeRatioRate {
    rate: Decimal,
    ratio: WholeRatio,
    times: u32,
}

impl Expression for WholeRatioRate {
    fn value<T: Rational>(&self) -> Option<T> {
        let one = T::of(Decimal::ONE);
        let share = T::of(self.rate).div(&T::of(Decimal::from(self.ratio.source)))?;
        let growth = Rational::powi(&one.add(&share), self.ratio.k);
        Some(T::of(Decimal::from(self.times)).mul(&growth.sub(&one)))
    }
}

/// The rate per period of `to` compounding equivalent to `rate` with `from`, with the formula
/// of the step that gives it: the one implementation for the rate per period of `loans.*` in
/// rate form (a) and of `series.project`. With another compounding the growth over one year
/// is checked first, as by [`equivalent_rate`] ([`conversion_growth`]: `FM-E008` at the rate
/// when it is 0 as a decimal or beyond the range).
///
/// For a whole ratio ([`WholeRatio`]) it is `(1 + r / m)^k − 1`, rounded once (class 1,
/// decision D32); otherwise the exact expression of [`Direct`], `(1 + r / m)^(m/m') − 1` or
/// `e^(r / m') − 1`, rounded once (class 3), never the nominal rate divided by `m'` (issue
/// #561, defect D-R); for the same compounding the rate given divided by `m'`, one division
/// rounded once. A value below the precision is 0 and reported as such ([`converted`],
/// decision D33). An internal error when `to` is continuous, which has no period.
pub(crate) fn periodic_equivalent_rate(
    rate: Decimal,
    from: Compounding,
    to: Compounding,
) -> Result<Reported> {
    let per_year = to
        .per_year()
        .ok_or(FairmarkError::Internal("a continuous rate has no period"))?;
    if from == to {
        return Ok(converted(
            rate,
            num::div(rate, Decimal::from(per_year))?,
            format!("{} / {per_year}", text(rate)),
        ));
    }
    conversion_growth(rate, from, to)?;
    if let Some(ratio) = WholeRatio::of(from, to) {
        return Ok(converted(
            rate,
            ratio.rate(rate, Quote::PerPeriod)?,
            ratio.formula(rate, Quote::PerPeriod),
        ));
    }
    let direct = Direct::of(rate, from, to)?;
    Ok(converted(
        rate,
        direct.rate(Quote::PerPeriod)?,
        direct.formula(Quote::PerPeriod),
    ))
}

/// A rate converted from `rate`, as its explain step reports it (SPEC-0015 decision D33). A
/// conversion maps 0 to 0 and keeps the sign, so the exact value of a nonzero rate is not
/// zero: a result of 0 is a value below the decimal precision taken as 0, its limit, and the
/// step says so ([`present_value::step`], R7). The one rule of that condition for every rate
/// or growth converted to a period: `periodic_equivalent_rate`, `rates.convert` and the growth
/// per period of `series.project`.
pub(crate) fn converted(rate: Decimal, value: Decimal, formula: String) -> Reported {
    Reported {
        value,
        formula,
        below_precision: !rate.is_zero() && value.is_zero(),
    }
}

/// The growth over one year of `rate` with `from` compounding, as the one rounding gives it.
/// A growth beyond the decimal range is `FM-E008` at the rate, naming the largest rate with
/// `from` compounding whose growth a decimal holds (SPEC-0015 decision D19); a growth below
/// the precision is left to the caller.
fn growth_over_one_year(rate: Decimal, from: Compounding) -> Result<Rounded> {
    match growth_rounded(rate, from)? {
        Rounded::BeyondRange => Err(growth_beyond_range(
            rate,
            from,
            largest_convertible_rate(from)?,
        )),
        rounded => Ok(rounded),
    }
}

/// The one rounding of the growth over one year of `rate` with `from` compounding, beyond
/// the range included.
fn growth_rounded(rate: Decimal, from: Compounding) -> Result<Rounded> {
    let factor = CompoundingFactor::dated(rate, from.per_year(), Decimal::ONE)?;
    Ok(present_value::growth_rounded(&factor))
}

/// How many decimals next to each other [`largest_convertible_rate`] tries, from one unit of
/// the last place above its candidate down to two units below it.
const LARGEST_RATE_CANDIDATES: i64 = 4;

/// The largest rate with `from` compounding whose growth over one year a decimal holds
/// (SPEC-0015 decision D19), computed by the engine and never written by hand.
///
/// The candidate is the rate whose growth is the largest decimal, `M = 2^96 − 1`:
/// `M − 1`, `m × (M^(1/m) − 1)` or `ln M` ([`rate_with_growth`]), within one unit of the last
/// representable digit of the exact bound. The growth itself is within one unit of its
/// exact value. The boundary between the rates whose growth is a decimal and those whose
/// growth is beyond the range therefore lies within the four decimals next to each other
/// from one unit above the candidate down to two units below it; they are tried from the
/// top, and the first whose growth is not beyond the range is returned. A fixed number of
/// trials, no loop on a remainder (constitution I).
pub(crate) fn largest_convertible_rate(from: Compounding) -> Result<Decimal> {
    let candidate = rate_with_growth(Decimal::MAX, from)?;
    let unit = num::unit_in_the_last_place(candidate);
    for units in (2 - LARGEST_RATE_CANDIDATES..=1).rev() {
        let rate = num::add(candidate, num::mul(unit, Decimal::from(units))?)?;
        if growth_rounded(rate, from)? != Rounded::BeyondRange {
            return Ok(rate);
        }
    }
    Err(FairmarkError::Internal(
        "no rate next to the bound of the growth is convertible",
    ))
}

/// The growth over one year of `rate`, given with `from` compounding to a conversion to `to`
/// (SPEC-0015 R4, decision D3). A growth that is 0 as a decimal, whether its exact value
/// rounds to 0 or is too small for the exponential, is refused before any target rate is
/// computed: no target rate could stand for it, and `g − 1` would return the bound of the
/// target domain only through the finite precision. A growth of 10^-28 or more is converted;
/// a growth beyond the decimal range is refused with the largest convertible rate (D19).
fn conversion_growth(rate: Decimal, from: Compounding, to: Compounding) -> Result<Decimal> {
    match growth_over_one_year(rate, from)? {
        // A value is never 0 here: the exact growth is a power of a base above zero or an
        // exponential, never zero, and one that rounds to 0 is `BelowPrecision`.
        Rounded::Value(g) => Ok(g),
        _ => Err(growth_below_precision(rate, from, to)),
    }
}

/// The rate with compounding `to` whose growth over one year is `g`, a growth above zero.
fn rate_with_growth(g: Decimal, to: Compounding) -> Result<Decimal> {
    match to.per_year() {
        Some(1) => num::sub(g, Decimal::ONE),
        Some(m) => rate_from_growth(&Exact::of(g), m, m)
            .map_err(|_| FairmarkError::Overflow("rate conversion")),
        None => wide::ln(&Exact::of(g))
            .and_then(|ln| ln.round().value())
            .ok_or(FairmarkError::Overflow("logarithm")),
    }
}

/// The building blocks a conversion from `from` to `to` uses: the growth over one year, a
/// whole power of a period base (exact) or an exponential (series), which is reported even
/// when the compounding is the same; then, for another compounding, a whole power of the
/// source period base when the ratio of the frequencies is whole ([`WholeRatio`], exact), a
/// root or a logarithm otherwise (series).
pub(crate) fn conversion_blocks(from: Compounding, to: Compounding) -> BuildingBlocks {
    let growth = BuildingBlocks {
        exact: from.per_year().is_some(),
        series: from.per_year().is_none(),
    };
    if from == to {
        return growth;
    }
    let whole = WholeRatio::of(from, to).is_some();
    growth.and(BuildingBlocks {
        exact: whole,
        series: !whole,
    })
}

// ---------------------------------------------------------------- rates.convert

/// Input of `rates.convert`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConvertInput {
    /// Annual rate as a decimal fraction (0.12 = 12% a year), quoted with `from` compounding.
    pub rate: Decimal,
    /// Compounding of the given rate.
    pub from: Compounding,
    /// Compounding of the equivalent rate to return.
    pub to: Compounding,
}

/// Output of `rates.convert`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ConvertOutput {
    /// Equivalent annual rate with the target compounding.
    pub rate: Decimal,
    /// Growth of one unit over one year, identical for both rates, a multiple (1.12 = 12%
    /// growth). `null` only when `from` and `to` are the same compounding and the growth
    /// exceeds the decimal range, about 7.9 × 10^28: the rate is then returned as given and
    /// the field is listed in `diagnostics.not_computed` with `out_of_range` (SPEC-0015
    /// decision D22). With another compounding such a growth is an error (`FM-E008`).
    pub annual_growth_factor: Option<Decimal>,
}

/// The input check of `convert`, without computing: the rate within the domain of its
/// compounding, with a base a decimal holds ([`check_rate`]).
fn check_convert(input: &ConvertInput) -> Result<()> {
    check_rate(input.rate, input.from).map_err(at_rate(input))
}

/// An error on the rate of `rates.convert`, at `/rate`; the domain of the rate depends on its
/// compounding (a continuous rate may be -2), so `/from` is the other side of the rule.
fn at_rate(input: &ConvertInput) -> impl Fn(FairmarkError) -> FairmarkError {
    let per_year = input.from.per_year();
    move |e| rate_field("/rate", per_year)(e).between(["/rate", "/from"])
}

pub fn convert(input: &ConvertInput) -> Result<(ConvertOutput, Explain)> {
    let mut ex =
        Explain::new("find r_to such that growth over one year is equal: (1 + r/m)^m or e^r");
    ex.convention(format!("from: {}", input.from.label()));
    ex.convention(format!("to: {}", input.to.label()));
    // The domain of the rate, reported as the validation reports it (with `/from`).
    check_convert(input)?;
    if input.from == input.to {
        return same_compounding(input, ex);
    }
    let g = conversion_growth(input.rate, input.from, input.to).map_err(at_rate(input))?;
    ex.step(
        "Growth over one year",
        growth_formula(input.rate, input.from),
        g,
    );
    let rate = converted(
        input.rate,
        converted_rate(input.rate, input.from, input.to)?,
        converted_formula(input.rate, input.from, input.to)?,
    );
    present_value::step(&mut ex, "Equivalent rate", &rate);
    conversion_blocks(input.from, input.to).report(&mut ex);
    Ok((
        ConvertOutput {
            rate: rate.value,
            annual_growth_factor: Some(g),
        },
        ex,
    ))
}

/// `rates.convert` with the same compounding on both sides (SPEC-0015 decisions D20 and D22):
/// the rate is returned exactly as given. Its growth over one year is computed for the
/// output only, as a conversion computes it: below the precision it is 0 with the step of
/// R7; beyond the decimal range it is `null`, listed in `diagnostics.not_computed` with
/// `out_of_range`, the largest rate whose growth a decimal holds and the inputs to change,
/// and one convention line; the rate is still returned.
fn same_compounding(input: &ConvertInput, mut ex: Explain) -> Result<(ConvertOutput, Explain)> {
    let growth = match growth_rounded(input.rate, input.from).map_err(at_rate(input))? {
        Rounded::Value(g) => Some((g, "Growth over one year".to_owned())),
        Rounded::BelowPrecision => Some((
            Decimal::ZERO,
            format!(
                "Growth over one year ({})",
                present_value::BELOW_PRECISION_STEP
            ),
        )),
        Rounded::BeyondRange => None,
    };
    match &growth {
        Some((g, label)) => ex.step(label.clone(), growth_formula(input.rate, input.from), *g),
        None => {
            let largest = largest_convertible_rate(input.from)?;
            ex.not_computed([NotComputed::out_of_range(
                "/value/annual_growth_factor",
                growth_not_computed_reason(input.rate, input.from, largest),
                &["/rate", "/from"],
            )]);
            ex.convention(growth_not_computed_convention(largest));
        }
    }
    ex.step(
        "Equivalent rate (same compounding: the rate as given)",
        text(input.rate).to_string(),
        input.rate,
    );
    conversion_blocks(input.from, input.to).report(&mut ex);
    Ok((
        ConvertOutput {
            rate: input.rate,
            annual_growth_factor: growth.map(|(g, _)| g),
        },
        ex,
    ))
}

fn growth_formula(rate: Decimal, c: Compounding) -> String {
    match c.per_year() {
        Some(1) => format!("1 + {rate}", rate = operand(rate)),
        Some(m) => format!("(1 + {rate} / {m})^{m}", rate = operand(rate)),
        None => format!("e^{rate}", rate = operand(rate)),
    }
}

// ---------------------------------------------------------------- rates.real_nominal

/// Direction of the Fisher conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FisherDirection {
    /// The given rate is nominal; return the real rate.
    ToReal,
    /// The given rate is real; return the nominal rate.
    ToNominal,
}

/// Input of `rates.real_nominal`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RealNominalInput {
    /// Rate to convert, decimal fraction per period (0.08 = 8%).
    pub rate: Decimal,
    /// Inflation over the same period, decimal fraction (0.03 = 3%).
    pub inflation: Decimal,
    /// `to_real` or `to_nominal`.
    pub direction: FisherDirection,
}

/// Output of `rates.real_nominal`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct RealNominalOutput {
    /// The converted rate, decimal fraction per period.
    pub rate: Decimal,
}

/// Every input error of `real_nominal`, without computing: both fields are checked, and both
/// errors reported (ADR 0014 G5).
fn check_real_nominal(input: &RealNominalInput) -> Result<()> {
    let mut found = crate::error::Found::new();
    for (field, value) in [("/inflation", input.inflation), ("/rate", input.rate)] {
        found.check(crate::input_checks::check_rate(value, field));
    }
    found.finish()
}

pub fn real_nominal(input: &RealNominalInput) -> Result<(RealNominalOutput, Explain)> {
    check_real_nominal(input)?;
    let mut ex = Explain::new("(1 + nominal) = (1 + real) × (1 + inflation)");
    ex.convention("exact Fisher relation (not the additive approximation)");
    // A rate beyond the decimal range names the rate, then the inflation (SPEC-0015 decision
    // D27).
    let beyond = error::locate_overflow("/rate", &["/inflation"]);
    ex.convention(num::formulas_convention("the converted rate"));
    // (1 + r) / (1 + i) − 1 and (1 + r) × (1 + i) − 1, each one rational expression of the two
    // inputs computed exactly and rounded once: no 1 + r, 1 + i or quotient is rounded first
    // (ADR 0019 decision 8).
    // 1 + r and 1 + i must each be a decimal: an inflation or a rate at the top of the decimal
    // range is refused at its field, as before (the contract of `dcf.fcff` and `dcf.fcfe`).
    num::one_plus(input.rate).map_err(&beyond)?;
    num::one_plus(input.inflation).map_err(&beyond)?;
    let (one_r, one_i) = (
        Exact::one().add(&Exact::of(input.rate)),
        Exact::one().add(&Exact::of(input.inflation)),
    );
    let (rate, formula) = match input.direction {
        FisherDirection::ToReal => (
            num::quotient(&one_r.sub(&one_i), &one_i, "division").map_err(&beyond)?,
            format!(
                "(1 + {}) / (1 + {}) − 1",
                operand(input.rate),
                operand(input.inflation)
            ),
        ),
        FisherDirection::ToNominal => (
            num::once(&one_r.mul(&one_i).sub(&Exact::one()), "multiplication").map_err(&beyond)?,
            format!(
                "(1 + {}) × (1 + {}) − 1",
                operand(input.rate),
                operand(input.inflation)
            ),
        ),
    };
    let label = match input.direction {
        FisherDirection::ToReal => "Real rate",
        FisherDirection::ToNominal => "Nominal rate",
    };
    ex.step(label, formula, rate);
    Ok((RealNominalOutput { rate }, ex))
}

// ---------------------------------------------------------------- method registrations

/// `rates.convert`: see the methodology page.
pub struct Convert;

impl Method for Convert {
    const ID: &'static str = "rates.convert";
    const TITLE: &'static str = "Rate conversion between compounding conventions";
    const DESCRIPTION: &'static str =
        "Equivalent annual rate under another compounding (annual, semi-annual, four-monthly, \
        quarterly, bimonthly, monthly, continuous).";
    const VERSION: &'static str = "4";
    type Input = ConvertInput;
    type Output = ConvertOutput;

    fn validate(input: &Self::Input, _defaults: &[crate::explain::DefaultApplied]) -> Result<()> {
        check_convert(input)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        convert(input)
    }
}

/// `rates.real_nominal`: see the methodology page.
pub struct RealNominal;

impl Method for RealNominal {
    const ID: &'static str = "rates.real_nominal";
    const TITLE: &'static str = "Real and nominal rates (Fisher)";
    const DESCRIPTION: &'static str =
        "Converts a nominal rate to a real rate, or the reverse, with the exact Fisher relation.";
    const VERSION: &'static str = "3";
    type Input = RealNominalInput;
    type Output = RealNominalOutput;

    fn validate(input: &Self::Input, _defaults: &[crate::explain::DefaultApplied]) -> Result<()> {
        check_real_nominal(input)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        real_nominal(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wide::Rounded;
    use std::str::FromStr;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    #[test]
    fn conversions_round_trip() {
        // SPEC-0010 AC14: every pair of the seven compounding values.
        let all = [
            Compounding::Annual,
            Compounding::SemiAnnual,
            Compounding::FourMonthly,
            Compounding::Quarterly,
            Compounding::Bimonthly,
            Compounding::Monthly,
            Compounding::Continuous,
        ];
        for from in all {
            for to in all {
                let r = d("0.0735");
                let there = equivalent_rate(r, from, to).unwrap();
                let back = equivalent_rate(there, to, from).unwrap();
                assert!((back - r).abs() < d("1e-20"), "{from:?} -> {to:?}: {back}");
            }
        }
    }

    #[test]
    fn annual_integer_growth_is_exact() {
        assert_eq!(
            growth_factor(d("0.1"), Compounding::Annual, d("2")).unwrap(),
            d("1.21")
        );
    }

    #[test]
    fn fisher_errors_name_the_field() {
        // Issue #176: the inflation is checked first and named.
        let e = real_nominal(&RealNominalInput {
            rate: d("-2"),
            inflation: d("-1"),
            direction: FisherDirection::ToReal,
        })
        .unwrap_err();
        assert_eq!(e.code(), "FM-E003");
        assert!(e.to_string().starts_with("`/inflation` is -1"), "{e}");
        let e = real_nominal(&RealNominalInput {
            rate: d("-1"),
            inflation: d("0.02"),
            direction: FisherDirection::ToNominal,
        })
        .unwrap_err();
        assert!(e.to_string().starts_with("`/rate` is -1"), "{e}");
    }

    /// SPEC-0010 AC14: with m = 3 the rate must exceed -3, named with the rule.
    #[test]
    fn four_monthly_rate_of_minus_three_is_rejected_with_the_rule() {
        let e = convert(&ConvertInput {
            rate: d("-3"),
            from: Compounding::FourMonthly,
            to: Compounding::Annual,
        })
        .unwrap_err();
        assert_eq!(e.code(), "FM-E003");
        let m = e.to_string();
        assert!(
            m.starts_with("`/rate` is -3: with 3 compounding periods a year"),
            "{m}"
        );
        assert!(m.contains("the rate must be greater than -3"), "{m}");
        assert!(convert(&ConvertInput {
            rate: d("-2.99"),
            from: Compounding::FourMonthly,
            to: Compounding::Bimonthly,
        })
        .is_ok());
    }

    /// SPEC-0010 R21: the new values are labelled in the conventions.
    #[test]
    fn new_compounding_values_are_labelled() {
        let (_, ex) = convert(&ConvertInput {
            rate: d("0.0735"),
            from: Compounding::Bimonthly,
            to: Compounding::FourMonthly,
        })
        .unwrap();
        assert_eq!(
            ex.conventions,
            [
                "from: bimonthly compounding (every two months, 6 periods a year)".to_owned(),
                "to: four-monthly compounding (every four months, 3 periods a year)".to_owned(),
                // Six is a whole multiple of three: one exact expression, no root (D32).
                wide::ROUNDING_CONVENTION.to_owned(),
            ]
        );
    }

    /// The compoundings with more than one period a year, and their periods.
    const PERIODIC: [(Compounding, i128); 5] = [
        (Compounding::SemiAnnual, 2),
        (Compounding::FourMonthly, 3),
        (Compounding::Quarterly, 4),
        (Compounding::Bimonthly, 6),
        (Compounding::Monthly, 12),
    ];

    /// `-m + units × 10^-scale`, built from its parts and never read from text. The finest
    /// scale that holds a number next to `-m` is 28 for m up to 6 and 27 for m = 12, because a
    /// decimal has 96 bits of digits (about 7.9 × 10^28).
    fn next_to_minus(m: i128, units: i128) -> Decimal {
        let scale = if m < 7 { 28 } else { 27 };
        Decimal::from_i128_with_scale(-m * 10_i128.pow(scale) + units, scale)
    }

    /// Whether the domain helper refuses the rate. Until T9 of SPEC-0015 the assertions of
    /// AC1 went through `growth_factor`; they are on the helper now, and
    /// `ac1_the_conversion_refuses_exactly_what_the_helper_refuses` ties the two together.
    fn refused_as_out_of_domain(rate: Decimal, compounding: Compounding) -> bool {
        !in_domain(rate, compounding)
    }

    /// Whether the check of a conversion refuses the rate as out of its domain (`FM-E003`).
    fn refused_by_the_conversion(rate: Decimal, compounding: Compounding) -> bool {
        matches!(
            growth_factor(rate, compounding, Decimal::ZERO),
            Err(e) if e.code() == "FM-E003"
        )
    }

    /// SPEC-0015 R1: the check of a rate in the conversion is the helper, so the ladder of
    /// `ac1_the_domain_verdict_equals_the_exact_comparison` gets the same verdict from both.
    /// A rate inside the domain whose base is below the precision is `FM-E008` (R2), never
    /// `FM-E003`.
    #[test]
    fn ac1_the_conversion_refuses_exactly_what_the_helper_refuses() {
        for (compounding, m) in PERIODIC {
            for exponent in 0..=27_u32 {
                for sign in [-1_i128, 1] {
                    for digit in [1_i128, 4, 5, 6, 9] {
                        let rate = next_to_minus(m, sign * digit * 10_i128.pow(exponent));
                        assert_eq!(
                            refused_by_the_conversion(rate, compounding),
                            !in_domain(rate, compounding),
                            "{compounding:?}: {rate}"
                        );
                    }
                }
            }
        }
        for rate in ["-1", "-66", "-1000000"] {
            assert!(!refused_by_the_conversion(d(rate), Compounding::Continuous));
        }
    }

    /// SPEC-0015 R1, AC1: a rate just above -m is inside the domain, whatever 1 + rate / m
    /// rounds to. It is never refused with `FM-E003`, whose message says that the rate must be
    /// greater than -m, which it is.
    #[test]
    fn ac1_a_rate_just_above_minus_m_is_never_refused_as_out_of_domain() {
        for (compounding, m) in PERIODIC {
            for units in 1..=(2 * m) {
                let rate = next_to_minus(m, units);
                assert!(rate > Decimal::from(-m), "{rate}");
                assert!(
                    !refused_as_out_of_domain(rate, compounding),
                    "{compounding:?}: {rate} is greater than -{m} and was refused with FM-E003"
                );
            }
        }
    }

    /// SPEC-0015 R1, AC1: -m and every rate below it are refused with `FM-E003`.
    #[test]
    fn ac1_minus_m_and_every_rate_below_it_are_refused_as_out_of_domain() {
        for (compounding, m) in PERIODIC {
            let mut outside = vec![
                Decimal::from(-m),
                Decimal::from(-m - 1),
                Decimal::from(-1000 * m),
            ];
            outside.extend((-(2 * m)..=0).map(|units| next_to_minus(m, units)));
            for rate in outside {
                assert!(
                    refused_as_out_of_domain(rate, compounding),
                    "{compounding:?}: {rate} is not greater than -{m} and was not refused"
                );
            }
        }
    }

    /// SPEC-0015 R1, AC1: the verdict equals the exact comparison `rate > -m` on a ladder of
    /// rates on both sides of the bound, at every distance from 10^-28 to 1.
    #[test]
    fn ac1_the_domain_verdict_equals_the_exact_comparison() {
        for (compounding, m) in PERIODIC {
            let bound = Decimal::from(-m);
            for exponent in 0..=27_u32 {
                for sign in [-1_i128, 1] {
                    for digit in [1_i128, 4, 5, 6, 9] {
                        let units = sign * digit * 10_i128.pow(exponent);
                        let rate = next_to_minus(m, units);
                        assert_eq!(
                            refused_as_out_of_domain(rate, compounding),
                            rate <= bound,
                            "{compounding:?}: {rate} against the bound {bound}"
                        );
                    }
                }
            }
        }
    }

    /// SPEC-0015 R1: continuous compounding has no bound.
    #[test]
    fn ac1_a_continuous_rate_is_never_refused_as_out_of_domain() {
        for rate in ["-1", "-12", "-66", "-100", "-1000000"] {
            assert!(!refused_as_out_of_domain(d(rate), Compounding::Continuous));
        }
    }

    #[test]
    fn rate_below_minus_m_is_rejected() {
        assert!(growth_factor(d("-1"), Compounding::Annual, d("1")).is_err());
    }

    // ------------------------------------------------------------ SPEC-0015 T8g, decision D13
    //
    // The powers, exponentials and logarithms of this module against the vectors of the
    // independent reference `scripts/reference_wide.py` (integers and `decimal` of Python,
    // 50 digits and more). Each value of `series.txt` is followed by the decimal next to it
    // towards zero, the one away from zero and the nearest; each value of `rational.txt` is
    // the one rounding of the exact value.

    const RATIONAL: &str = include_str!("../tests/fixtures/wide/rational.txt");
    const SERIES: &str = include_str!("../tests/fixtures/wide/series.txt");

    /// The lines of a fixture whose first word is `kind`, split in words.
    fn lines<'a>(text: &'a str, kind: &str) -> Vec<Vec<&'a str>> {
        text.lines()
            .map(|line| line.split_whitespace().collect::<Vec<_>>())
            .filter(|words| words.first() == Some(&kind))
            .collect()
    }

    /// The one rounding written by the reference: `below` is 0, `beyond` is no decimal.
    fn rounded(text: &str) -> Option<Decimal> {
        match text {
            "below" => Some(Decimal::ZERO),
            "beyond" => None,
            value => Some(d(value)),
        }
    }

    /// Class 3 (decision D11): the result is one of the two decimals next to the exact value,
    /// within one unit of the last representable digit; beyond the range it is `FM-E008`.
    fn assert_within_one_unit(what: &str, got: Result<Decimal>, toward: &str, away: &str) {
        match (rounded(toward), rounded(away)) {
            (Some(toward), Some(away)) => {
                let got = got.unwrap_or_else(|e| panic!("{what}: {e}"));
                assert!(
                    got == toward || got == away,
                    "{what}: {got}, not one of the neighbours {toward} and {away}"
                );
            }
            (Some(toward), None) => {
                // Only the neighbour towards zero is a decimal: the result is that one or
                // beyond the range.
                if let Ok(got) = got {
                    assert_eq!(got, toward, "{what}");
                }
            }
            _ => assert!(
                matches!(&got, Err(e) if e.code() == "FM-E008"),
                "{what}: {got:?}, expected FM-E008 beyond the range"
            ),
        }
    }

    /// Class 1: `rates::pow` with a whole exponent is the one rounding of the exact power.
    #[test]
    fn t8g_a_whole_power_is_the_one_rounding_of_the_exact_power() {
        let mut checked = 0;
        for words in lines(RATIONAL, "power") {
            let [_, rate, "1", n, expected] = words[..] else {
                continue;
            };
            let base = Decimal::ONE + d(rate);
            if base - Decimal::ONE != d(rate) {
                continue;
            }
            let got = pow(d(rate), d(n), false);
            match rounded(expected) {
                Some(value) => assert_eq!(got.unwrap(), value, "{base}^{n}"),
                None => assert_eq!(got.unwrap_err().code(), "FM-E008", "{base}^{n}"),
            }
            // A negative exponent is the reciprocal of the exact power, rounded once.
            let reciprocal = Exact::one().div(&Exact::of(base).powi(n.parse().unwrap()));
            if let Some(Rounded::Value(value)) = reciprocal.map(|r| r.round()) {
                assert_eq!(pow(d(rate), -d(n), false).unwrap(), value, "{base}^-{n}");
            }
            checked += 1;
        }
        assert!(checked >= 40, "only {checked} powers checked");
    }

    /// Class 3: `rates::pow` with an exponent that is not whole, `exp(e × ln b)`.
    #[test]
    fn t8g_a_fractional_power_is_within_one_unit() {
        let mut checked = 0;
        for words in lines(SERIES, "pow") {
            let [_, base, numerator, denominator, toward, away, _] = words[..] else {
                continue;
            };
            if denominator == "1" {
                continue;
            }
            // Only exponents that a decimal holds exactly (a denominator of 2s and 5s).
            let exponent = d(numerator) / d(denominator);
            if exponent * d(denominator) != d(numerator) {
                continue;
            }
            let what = format!("{base}^({numerator}/{denominator})");
            assert_within_one_unit(
                &what,
                pow(d(base) - Decimal::ONE, exponent, false),
                toward,
                away,
            );
            checked += 1;
        }
        assert!(checked >= 30, "only {checked} powers checked");
    }

    /// Missed mutant of the advisory run (the guard `!minus_one` of [`pow`]): a fractional
    /// power less 1 is not a building block, so it is the internal error `FM-E012`, never a
    /// power returned without the 1 taken off. 1.21^0.5 is exactly 1.1 (by hand), which the
    /// same call returns when the 1 is not asked for.
    #[test]
    fn a_fractional_power_less_one_is_not_a_building_block() {
        let refused = pow(d("0.21"), d("0.5"), true).unwrap_err();
        assert_eq!(refused.code(), "FM-E012");
        assert_eq!(pow(d("0.21"), d("0.5"), false).unwrap(), d("1.1"));
    }

    /// Class 3: the continuous growth `e^(r t)` and discount factor `e^(−r t)`.
    #[test]
    fn t8g_continuous_growth_and_discount_factors_are_within_one_unit() {
        let mut checked = 0;
        for words in lines(SERIES, "exp") {
            let [_, x, toward, away, _] = words[..] else {
                continue;
            };
            let growth = growth_factor(d(x), Compounding::Continuous, Decimal::ONE);
            assert_within_one_unit(&format!("e^{x}"), growth, toward, away);
            let discount = discount_factor(-d(x), Compounding::Continuous, Decimal::ONE);
            assert_within_one_unit(&format!("e^-(-{x})"), discount, toward, away);
            checked += 1;
        }
        assert!(checked >= 200, "only {checked} exponentials checked");
    }

    /// Class 3: the conversion to a continuous rate is `ln g`.
    #[test]
    fn t8g_a_conversion_to_a_continuous_rate_is_within_one_unit_of_the_logarithm() {
        let mut checked = 0;
        for words in lines(SERIES, "ln") {
            let [_, x, toward, away, _] = words[..] else {
                continue;
            };
            let rate = d(x) - Decimal::ONE;
            if rate + Decimal::ONE != d(x) || rate <= -Decimal::ONE {
                continue;
            }
            let got = equivalent_rate(rate, Compounding::Annual, Compounding::Continuous);
            assert_within_one_unit(&format!("ln {x}"), got, toward, away);
            checked += 1;
        }
        assert!(checked >= 200, "only {checked} logarithms checked");
    }

    /// SPEC-0015 decision D32: when the source frequency is a whole multiple of the target
    /// (k = m / m'), the converted rate m' × ((1 + r / m)^k − 1) is rational and is its one
    /// rounding (class 1). The expected values are the exact rationals rounded once, half to
    /// even, by `scripts/reference_wide.py` (`fractions.Fraction`); the engine returned one
    /// unit below each before the decision (numerical audit T20, second pass).
    #[test]
    fn d32_a_whole_ratio_conversion_is_rounded_once() {
        for (rate, from, to, expected) in [
            (
                "0.177156",
                Compounding::Monthly,
                Compounding::SemiAnnual,
                "0.1838245200934048015573542019",
            ),
            (
                "-0.292385",
                Compounding::Monthly,
                Compounding::SemiAnnual,
                "-0.2751429274203682754665953938",
            ),
            (
                "0.116957",
                Compounding::Monthly,
                Compounding::Quarterly,
                "0.1181006150053979617893518519",
            ),
        ] {
            let what = format!("{rate} {from:?} -> {to:?}");
            assert_eq!(
                equivalent_rate(d(rate), from, to).unwrap(),
                d(expected),
                "{what}"
            );
            let (out, _) = convert(&ConvertInput {
                rate: d(rate),
                from,
                to,
            })
            .unwrap();
            assert_eq!(out.rate, d(expected), "{what}");
        }
    }

    /// SPEC-0015 D33: a rate per period below the decimal precision is 0, its limit, and says
    /// so, through every branch of the shared function: the whole ratio, monthly to quarterly
    /// (`(1 + 10^-28 / 12)^3 − 1`, about 2.5 × 10^-29), the division, monthly to monthly
    /// (`10^-28 / 12`), and the direct conversion, annual or continuous to monthly
    /// (`(1 + 10^-28)^(1/12) − 1` and `e^(10^-28 / 12) − 1`, about 8.3 × 10^-30). A rate of
    /// zero is 0 without the note.
    #[test]
    fn d33_a_periodic_rate_below_the_precision_is_reported() {
        let tiny = d("0.0000000000000000000000000001");
        for (rate, from, to, below) in [
            (tiny, Compounding::Monthly, Compounding::Quarterly, true),
            (tiny, Compounding::Monthly, Compounding::Monthly, true),
            (-tiny, Compounding::Monthly, Compounding::Quarterly, true),
            (tiny, Compounding::Annual, Compounding::Monthly, true),
            (-tiny, Compounding::Continuous, Compounding::Monthly, true),
            (
                Decimal::ZERO,
                Compounding::Monthly,
                Compounding::Quarterly,
                false,
            ),
            (
                Decimal::ZERO,
                Compounding::Monthly,
                Compounding::Monthly,
                false,
            ),
            (
                Decimal::ZERO,
                Compounding::Annual,
                Compounding::Monthly,
                false,
            ),
        ] {
            let periodic = periodic_equivalent_rate(rate, from, to).unwrap();
            assert_eq!(periodic.value, Decimal::ZERO, "{rate} {from:?} {to:?}");
            assert_eq!(periodic.below_precision, below, "{rate} {from:?} {to:?}");
        }
        // Above the precision nothing is reported.
        let periodic =
            periodic_equivalent_rate(d("0.12"), Compounding::Monthly, Compounding::Quarterly)
                .unwrap();
        assert!(!periodic.below_precision);
    }

    /// SPEC-0015 D33: the converted nominal rate of the smallest rates is never below the
    /// precision, for every pair of compoundings, so `rates.convert` reports it as a value.
    #[test]
    fn d33_a_converted_rate_of_the_smallest_rates_is_a_value() {
        let all = [
            Compounding::Annual,
            Compounding::SemiAnnual,
            Compounding::Quarterly,
            Compounding::Monthly,
            Compounding::Continuous,
            Compounding::Bimonthly,
            Compounding::FourMonthly,
        ];
        let tiny = d("0.0000000000000000000000000001");
        for rate in [tiny, -tiny] {
            for from in all {
                for to in all.into_iter().filter(|&to| to != from) {
                    let (out, ex) = convert(&ConvertInput { rate, from, to }).unwrap();
                    assert!(!out.rate.is_zero(), "{rate} {from:?} -> {to:?}");
                    assert!(
                        ex.steps.iter().any(|s| s.label == "Equivalent rate"),
                        "{rate} {from:?} -> {to:?}"
                    );
                }
            }
        }
    }

    /// `Direct` is only the conversion that no other rule gives: the same compounding and a
    /// whole ratio are refused, every other pair is accepted (mutation run of 4198f24).
    #[test]
    fn a_direct_conversion_is_neither_a_whole_ratio_nor_the_same_compounding() {
        let rate = d("0.05");
        for (from, to, direct) in [
            (Compounding::Monthly, Compounding::Monthly, false),
            (Compounding::Monthly, Compounding::Quarterly, false),
            (Compounding::Quarterly, Compounding::Annual, false),
            (Compounding::Continuous, Compounding::Continuous, false),
            (Compounding::Quarterly, Compounding::Monthly, true),
            (Compounding::Annual, Compounding::Continuous, true),
            (Compounding::Continuous, Compounding::Annual, true),
            (Compounding::FourMonthly, Compounding::Quarterly, true),
        ] {
            assert_eq!(
                Direct::of(rate, from, to).is_ok(),
                direct,
                "{from:?} -> {to:?}"
            );
        }
    }

    /// The arithmetic a conversion uses is stated in its conventions (constitution II).
    #[test]
    fn t8g_a_conversion_states_the_arithmetic_it_uses() {
        let conventions = |from, to| {
            convert(&ConvertInput {
                rate: d("0.0735"),
                from,
                to,
            })
            .unwrap()
            .1
            .conventions
        };
        let rounding = wide::ROUNDING_CONVENTION.to_owned();
        let series = wide::series_convention();
        // A power of the period base, then a root: the ratio 4 / 12 is not whole.
        let both = conventions(Compounding::Quarterly, Compounding::Monthly);
        assert!(
            both.contains(&rounding) && both.contains(&series),
            "{both:?}"
        );
        // A power only: the ratio of the frequencies is whole (12 / 4, 12 / 1), so the rate is
        // one exact expression and needs no root (SPEC-0015 decision D32).
        for to in [Compounding::Quarterly, Compounding::Annual] {
            let power = conventions(Compounding::Monthly, to);
            assert!(
                power.contains(&rounding) && !power.contains(&series),
                "{to:?}: {power:?}"
            );
        }
        // An exponential, then a logarithm or a root.
        let continuous = conventions(Compounding::Continuous, Compounding::Annual);
        assert!(continuous.contains(&series), "{continuous:?}");
        // The same compounding: no root or logarithm, but the growth over one year is still
        // computed and shown, so its arithmetic is stated (SPEC-0015 T9).
        let same = conventions(Compounding::Annual, Compounding::Annual);
        assert!(
            same.contains(&rounding) && !same.contains(&series),
            "{same:?}"
        );
        let same = conventions(Compounding::Continuous, Compounding::Continuous);
        assert!(
            !same.contains(&rounding) && same.contains(&series),
            "{same:?}"
        );
    }
}
