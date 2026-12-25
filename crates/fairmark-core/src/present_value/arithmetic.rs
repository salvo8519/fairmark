//! The arithmetic of present values: compounding factors, the division of an amount by a
//! factor, the annuity factor and the accumulation (SPEC-0015 R5 to R12, decisions D7, D11
//! and D16; ADR 0019 part 2).
//!
//! Every number of this file is one of three classes (ADR 0019 P1):
//!
//! | Class | Quantities | Guarantee |
//! | --- | --- | --- |
//! | 1 | whole periods, a curve, the annuity factor, the accumulation | the correctly rounded value, a tie to the even digit |
//! | 2 | mid period: a factor of class 1 times the square root of a period base | the correctly rounded value |
//! | 3 | a fractional time, continuous compounding | within one unit of the last digit |
//!
//! Classes 1 and 2 have an exact value, a rational number or the root of one. It is rounded
//! once. The result is defined by that exact value alone and never by the way it is
//! computed, which is what makes one quantity have one value in every method (rule 2).
//!
//! Cost (gate G6). The exact integers grow with the horizon: at 10,000 periods one exact
//! power costs more than the whole of a rate solver may. Each value of class 1 or 2 is
//! therefore computed first at the fixed working width of `wide.rs` with a proven error
//! bound ([`Bounded`]). When the bound shows that no rounding boundary lies within it, the
//! rounding is the exact one and is returned. Otherwise that one value is computed again
//! in exact arithmetic, once: one fallback, never a loop, and no width that depends on a
//! test of convergence (constitution I).
//!
//! The result equals the exact path in every case. Proof: [`Bounded`] keeps a bound of the
//! error of the value it holds through every operation; [`Bounded::round`] returns a
//! decimal only when the one rounding gives that decimal for every real number within the
//! bound, the exact value being one of them ([`Series::round_within`] shows that the one
//! rounding never decreases, so the two ends of the interval decide); and every other case
//! takes the exact path ([`wide::round_with_fallback`], [`wide::round_once`]). The test
//! `crates/fairmark-core/tests/present_value.rs` compares the two paths value by value and
//! counts the fallbacks.
//!
//! Class 3 has no exact form to fall back on. Its value is defined as the result of the
//! fixed operations of `wide.rs` on the base, the exponent and the amount, rounded once.
//!
//! The file depends on `wide.rs` and on nothing else in the crate, so that the tests and
//! the cost guard (`tests/analysis_budget.rs`) compile it on its own. The errors, the
//! explain steps and the text of a formula are in the parent module.

use std::cell::OnceCell;
use std::cmp::Ordering;
use std::rc::Rc;

use rust_decimal::Decimal;

use crate::wide::{self, Bounded, Exact, Expression, Rational, Rounded, Route, Series, Wide};

/// Whether `rate` lies in the domain of a rate with `periods_per_year` compounding periods
/// a year: `rate > -m`, compared on the decimal as read and never on a rounded
/// `1 + rate / m` (SPEC-0015 R1). `None` is continuous compounding, which has no bound.
pub(crate) fn in_domain(rate: Decimal, periods_per_year: Option<u32>) -> bool {
    match periods_per_year {
        Some(m) => rate > -Decimal::from(m),
        None => true,
    }
}

/// Why a factor or an annuity is not computed. The parent module turns each case into the
/// error of the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refused {
    /// The rate is at or below `-m` (SPEC-0015 R1).
    RateOutOfDomain {
        /// The rate as read, a decimal fraction.
        rate: Decimal,
        /// Compounding periods a year of that rate.
        periods_per_year: u32,
    },
    /// The rate is in its domain, but `1 + rate / m` is below half of 10^-28: no positive
    /// decimal holds it (SPEC-0015 R2).
    BaseBelowPrecision {
        /// The rate as read, a decimal fraction.
        rate: Decimal,
        /// Compounding periods a year of that rate.
        periods_per_year: u32,
    },
    /// The growth of an annuity is at or below -1.
    GrowthOutOfDomain {
        /// The growth as read, a decimal fraction per period.
        growth: Decimal,
    },
    /// A whole number of periods beyond 2^32 − 1 in absolute value.
    PeriodsBeyondRange,
    /// A period was added to a factor that is not a product of period bases (a factor at
    /// mid period, at a fractional time or under continuous compounding): a defect of the
    /// caller, not an input error.
    NotAProductOfPeriods,
    /// A year fraction whose year basis is zero days, which no day count gives: a defect of
    /// the caller, not an input error.
    NoYearBasis,
}

/// The result of the one rounding and the arithmetic that gave it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Outcome {
    /// The rounded value, or that it is below the precision or beyond the range.
    pub rounded: Rounded,
    /// Fixed width, exact fallback, or series. It does not change the value: classes 1
    /// and 2 give the same decimal by either route.
    pub route: Route,
}

/// `a + b` as a decimal, when the decimal holds the sum exactly; `None` when the sum had to
/// be rounded or does not fit. Decided on exact integers.
fn exact_sum(a: Decimal, b: Decimal) -> Option<Decimal> {
    let sum = a.checked_add(b)?;
    let exact = Exact::of(a).add(&Exact::of(b));
    (Exact::of(sum).compare(&exact) == Ordering::Equal).then_some(sum)
}

/// `a + b` in the arithmetic `T`: from the exact decimal sum when there is one, so that
/// the fixed width starts from a value without cancellation; from the two terms otherwise.
fn sum<T: Rational>(a: Decimal, b: Decimal) -> T {
    match exact_sum(a, b) {
        Some(sum) => T::of(sum),
        None => T::of(a).add(&T::of(b)),
    }
}

/// The base of one compounding period, `1 + rate / m`, written as `(rate + m) / m`.
fn period_base<T: Rational>(rate: Decimal, periods_per_year: u32) -> Option<T> {
    let m = Decimal::from(periods_per_year);
    let numerator = sum::<T>(rate, m);
    if periods_per_year == 1 {
        Some(numerator)
    } else {
        numerator.div(&T::of(m))
    }
}

/// The base of a compounding period, `1 + rate / m`, rounded once from its exact value
/// (class 1); refused outside the domain of the rate (R1) and below the precision (R2), as
/// every factor built on it is.
pub(crate) fn rounded_period_base(
    rate: Decimal,
    periods_per_year: u32,
) -> Result<Rounded, Refused> {
    Ok(Base::new(rate, periods_per_year)?.exact.round())
}

/// The base of a compounding period in both arithmetics, with its logarithm computed at
/// most once.
struct Base {
    rate: Decimal,
    periods_per_year: u32,
    exact: Exact,
    fast: Bounded,
    ln: OnceCell<Option<Series>>,
}

impl Base {
    fn new(rate: Decimal, periods_per_year: u32) -> Result<Self, Refused> {
        let out_of_domain = Refused::RateOutOfDomain {
            rate,
            periods_per_year,
        };
        if periods_per_year == 0 || !in_domain(rate, Some(periods_per_year)) {
            return Err(out_of_domain);
        }
        let exact: Exact = period_base(rate, periods_per_year).ok_or(out_of_domain)?;
        // With one period a year the base is at least 10^-28 whenever the rate is in its
        // domain; with more it can be a fraction of that.
        if periods_per_year > 1 && exact.round() == Rounded::BelowPrecision {
            return Err(Refused::BaseBelowPrecision {
                rate,
                periods_per_year,
            });
        }
        let fast: Bounded = period_base(rate, periods_per_year).ok_or(out_of_domain)?;
        Ok(Self {
            rate,
            periods_per_year,
            exact,
            fast,
            ln: OnceCell::new(),
        })
    }

    /// `ln(1 + rate / m)` at the working width, computed on the first call.
    fn ln(&self) -> Option<&Series> {
        self.ln.get_or_init(|| wide::ln(&self.exact)).as_ref()
    }
}

/// One power of a period base in a product, and the product before it. Equal bases that
/// follow each other share one term, so a curve of one rate is one term.
struct Term {
    base: Rc<Base>,
    /// Whole, not zero, at most 2^32 − 1 in absolute value; below zero for a time before
    /// the valuation date.
    exponent: i64,
    before: Option<Rc<Term>>,
}

impl Drop for Term {
    /// Releases the terms before this one in a loop: a curve of 10,000 different rates is a
    /// chain of 10,000 terms, which the default, recursive release would walk on the stack.
    fn drop(&mut self) {
        let mut next = self.before.take();
        while let Some(term) = next {
            match Rc::try_unwrap(term) {
                Ok(mut alone) => next = alone.before.take(),
                Err(_) => break,
            }
        }
    }
}

/// The largest whole exponent, in absolute value.
const MAX_PERIODS: u64 = u32::MAX as u64;

fn exponent_of(periods: i64) -> Result<u32, Refused> {
    u32::try_from(periods.unsigned_abs()).map_err(|_| Refused::PeriodsBeyondRange)
}

/// The exact product of a chain of terms.
fn exact_product(terms: &Option<Rc<Term>>) -> Exact {
    let mut product = Exact::one();
    let mut next = terms.as_deref();
    while let Some(term) = next {
        let power = term
            .base
            .exact
            .powi(u32::try_from(term.exponent.unsigned_abs()).unwrap_or(u32::MAX));
        product = if term.exponent >= 0 {
            product.mul(&power)
        } else {
            // A base is above zero, so is its power.
            product.div(&power).unwrap_or(product)
        };
        next = term.before.as_deref();
    }
    product
}

/// One power of a period base, as the explain shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PowerOfBase {
    /// The rate as read, a decimal fraction.
    pub rate: Decimal,
    /// Compounding periods a year of that rate.
    pub periods_per_year: u32,
    /// Whole number of compounding periods, not zero.
    pub periods: i64,
}

/// A fraction of whole numbers, `numerator / denominator`, with a denominator above zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fraction {
    /// Whole number of days (or of 30/360 days), at least zero.
    pub numerator: i64,
    /// Days of the year basis of the day count: 360, 365 or 366.
    pub denominator: i64,
}

/// A time in years exactly as a day count defines it (SPEC-0015 decision D23): one fraction
/// of days over the days of a year basis, or, under Actual/Actual (ISDA) across years, the
/// fraction of the first year, the whole years between and the fraction of the last year.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct YearRatio {
    /// The days of the first (or only) year over its basis.
    pub first: Fraction,
    /// The whole years between the first and the last, and the fraction of the last year;
    /// `None` for one fraction.
    pub across: Option<(i64, Fraction)>,
}

impl YearRatio {
    /// One fraction of days over a year basis.
    pub(crate) fn of(numerator: i64, denominator: i64) -> Self {
        Self {
            first: Fraction {
                numerator,
                denominator,
            },
            across: None,
        }
    }

    /// The exact rational value; `None` for a denominator of zero, which no day count has.
    pub(crate) fn exact(&self) -> Option<Exact> {
        let fraction = |f: Fraction| {
            Exact::of(Decimal::from(f.numerator)).div(&Exact::of(Decimal::from(f.denominator)))
        };
        let first = fraction(self.first)?;
        match self.across {
            None => Some(first),
            Some((years, last)) => Some(
                first
                    .add(&Exact::of(Decimal::from(years)))
                    .add(&fraction(last)?),
            ),
        }
    }
}

/// A time in years as it was given to a factor: a decimal, or the exact ratio of a day count
/// (decision D23). The value of the factor is computed from the exact value of either.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Time {
    /// A decimal number of years (in periods for one period a year).
    Decimal(Decimal),
    /// The exact year fraction of a day count.
    Ratio(YearRatio),
}

/// Half a period that ends a product of period bases (rule 3, class 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HalfPeriod {
    /// Times `(1 + rate)^0.5`: the middle of the period that follows (mid-period timing).
    Later(Decimal),
    /// Times `(1 + rate)^-0.5`: half a period before the end of the product (a terminal
    /// value of a DCF discounted at N − 0.5 with its own rate).
    Earlier(Decimal),
}

/// What a compounding factor is made of, for the text of a formula (SPEC-0015 R9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Description {
    /// A product of powers of period bases, in the order of time, and the half period that
    /// ends it, if any. No power at all is the factor 1.
    Product {
        powers: Vec<PowerOfBase>,
        half_period: Option<HalfPeriod>,
    },
    /// `(1 + rate / m)^(m × time)` with an exponent that is not whole.
    FractionalPower {
        rate: Decimal,
        periods_per_year: u32,
        time: Time,
    },
    /// `e^(rate × time)`.
    Continuous { rate: Decimal, time: Time },
}

#[derive(Clone)]
enum Kind {
    /// Class 1: a product of powers of period bases.
    Rational {
        terms: Option<Rc<Term>>,
        fast: Bounded,
    },
    /// Class 2: the product `start` times the square root of `base`, or divided by it when
    /// `earlier`. `fast` holds the whole factor.
    Rooted {
        start: Option<Rc<Term>>,
        base: Rc<Base>,
        earlier: bool,
        fast: Bounded,
    },
    /// Class 3: the value at the working width.
    Series {
        value: Series,
        description: Description,
    },
}

/// The compounding factor of an amount: `(1 + r)^t`, `Π (1 + r_i)` (times `(1 + r_k)^0.5`
/// at mid period), `(1 + r/m)^(m t)` or `e^(r t)`.
///
/// It is never held as a rounded decimal, so a factor beyond the decimal range can still be
/// divided by (rule 1). A factor of class 1 or 2 holds what defines its exact value (the
/// rates and the numbers of periods) and its value at the fixed working width with the
/// error bound; a factor of class 3 holds its value at the working width.
#[derive(Clone)]
pub(crate) struct CompoundingFactor(Kind);

impl std::fmt::Debug for CompoundingFactor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CompoundingFactor({:?})", self.description())
    }
}

/// A rate with its compounding, ready to give the factor of any time: the base
/// `1 + rate / m` is formed once and its logarithm is computed once, on the first
/// fractional time, for all the dated flows of one evaluation.
pub(crate) struct Basis(BasisKind);

enum BasisKind {
    Periodic(Rc<Base>),
    Continuous(Decimal),
}

impl Basis {
    /// The basis of `rate` with `periods_per_year` compounding periods a year, `None` for
    /// continuous compounding. Refused outside the domain of the rate (R1) and when the
    /// base is below the decimal precision (R2).
    pub(crate) fn new(rate: Decimal, periods_per_year: Option<u32>) -> Result<Self, Refused> {
        Ok(Self(match periods_per_year {
            Some(m) => BasisKind::Periodic(Rc::new(Base::new(rate, m)?)),
            None => BasisKind::Continuous(rate),
        }))
    }

    /// The compounding factor at `time`, in years (in periods for one period a year):
    /// `(1 + rate / m)^(m × time)` or `e^(rate × time)`. A whole exponent `m × time` is
    /// class 1 and exact; any other is class 3 (rule 5), as is continuous compounding
    /// (rule 6). A time below zero is a time before the valuation date.
    pub(crate) fn factor(&self, time: Decimal) -> Result<CompoundingFactor, Refused> {
        self.factor_at(&Exact::of(time), Time::Decimal(time))
    }

    /// The compounding factor at the exact year fraction of a day count (SPEC-0015 decision
    /// D23): the same factor as [`Basis::factor`] at the exact value of `ratio`, never at its
    /// rounded decimal, so the guarantee of the class holds against the dates themselves.
    pub(crate) fn factor_of_ratio(&self, ratio: &YearRatio) -> Result<CompoundingFactor, Refused> {
        let exact = ratio.exact().ok_or(Refused::NoYearBasis)?;
        self.factor_at(&exact, Time::Ratio(*ratio))
    }

    /// The compounding factor one compounding period after `time` years,
    /// `(1 + rate / m)^(m × time + 1)`, at the exact time `time + 1/m`: the factor of the
    /// slope `d/d rate (1 + rate / m)^(−m × time) = −time × (1 + rate / m)^(−m × time − 1)`.
    /// It is described at that time rounded to a decimal; its value is computed from the
    /// exact time. `None` under continuous compounding, which has no period.
    pub(crate) fn factor_one_period_after(
        &self,
        time: Decimal,
    ) -> Option<Result<CompoundingFactor, Refused>> {
        let BasisKind::Periodic(base) = &self.0 else {
            return None;
        };
        let period =
            Exact::of(Decimal::ONE).div(&Exact::of(Decimal::from(base.periods_per_year)))?;
        let later = Exact::of(time).add(&period);
        let shown = match later.round() {
            Rounded::Value(t) => t,
            _ => time,
        };
        Some(self.factor_at(&later, Time::Decimal(shown)))
    }

    /// The factor at the exact time `time`, described as `shown`.
    fn factor_at(&self, time: &Exact, shown: Time) -> Result<CompoundingFactor, Refused> {
        let base = match &self.0 {
            BasisKind::Periodic(base) => base,
            BasisKind::Continuous(rate) => {
                let argument = Exact::of(*rate).mul(time);
                return Ok(CompoundingFactor(Kind::Series {
                    value: wide::exp(&Series::of(&argument)),
                    description: Description::Continuous {
                        rate: *rate,
                        time: shown,
                    },
                }));
            }
        };
        let exponent = time.mul(&Exact::of(Decimal::from(base.periods_per_year)));
        if let Some(periods) = exponent.to_whole() {
            let power = base.fast.powi(exponent_of(periods)?);
            let (terms, fast) = match periods.cmp(&0) {
                Ordering::Equal => return Ok(CompoundingFactor::one()),
                Ordering::Greater => (periods, power),
                Ordering::Less => (
                    periods,
                    // A power of a bounded value above zero is not zero.
                    Bounded::whole(false, &Wide::from_u64(1))
                        .div(&power)
                        .unwrap_or(power),
                ),
            };
            return Ok(CompoundingFactor(Kind::Rational {
                terms: Some(Rc::new(Term {
                    base: Rc::clone(base),
                    exponent: terms,
                    before: None,
                })),
                fast,
            }));
        }
        let out_of_domain = Refused::RateOutOfDomain {
            rate: base.rate,
            periods_per_year: base.periods_per_year,
        };
        // The base is above zero, so it has a logarithm.
        let ln = base.ln().ok_or(out_of_domain)?;
        Ok(CompoundingFactor(Kind::Series {
            value: wide::pow_from_ln(ln, &exponent),
            description: Description::FractionalPower {
                rate: base.rate,
                periods_per_year: base.periods_per_year,
                time: shown,
            },
        }))
    }
}

impl CompoundingFactor {
    /// The factor 1: the start of a curve, the valuation date.
    pub(crate) fn one() -> Self {
        Self(Kind::Rational {
            terms: None,
            fast: Bounded::whole(false, &Wide::from_u64(1)),
        })
    }

    /// `(1 + rate)^time` for a rate per period and a time in periods: class 1 for a whole
    /// time, class 3 otherwise.
    pub(crate) fn periodic(rate: Decimal, time: Decimal) -> Result<Self, Refused> {
        Basis::new(rate, Some(1))?.factor(time)
    }

    /// `(1 + rate / m)^(m × time)`, or `e^(rate × time)` when `periods_per_year` is `None`,
    /// for a time in years. Many times of one rate: build one [`Basis`] and ask it.
    pub(crate) fn dated(
        rate: Decimal,
        periods_per_year: Option<u32>,
        time: Decimal,
    ) -> Result<Self, Refused> {
        Basis::new(rate, periods_per_year)?.factor(time)
    }

    /// This factor times `1 + rate`: one more period of a curve.
    pub(crate) fn then(&self, rate: Decimal) -> Result<Self, Refused> {
        let Kind::Rational { terms, fast } = &self.0 else {
            return Err(Refused::NotAProductOfPeriods);
        };
        let term = match terms.as_deref() {
            // The same base again: one more period of the same term.
            Some(last)
                if last.exponent > 0
                    && last.base.periods_per_year == 1
                    && last.base.rate == rate =>
            {
                if last.exponent.unsigned_abs() >= MAX_PERIODS {
                    return Err(Refused::PeriodsBeyondRange);
                }
                Term {
                    base: Rc::clone(&last.base),
                    exponent: last.exponent + 1,
                    before: last.before.clone(),
                }
            }
            _ => Term {
                base: Rc::new(Base::new(rate, 1)?),
                exponent: 1,
                before: terms.clone(),
            },
        };
        let fast = fast.mul(&term.base.fast);
        Ok(Self(Kind::Rational {
            terms: Some(Rc::new(term)),
            fast,
        }))
    }

    /// This factor times `(1 + rate)^0.5`: the middle of the period that follows (rule 3,
    /// class 2). The result ends a curve: no period can be added to it.
    pub(crate) fn half_period(&self, rate: Decimal) -> Result<Self, Refused> {
        self.rooted(rate, false)
    }

    /// This factor divided by `(1 + rate)^0.5`: half a period earlier, at the rate of that
    /// half period (rule 3, class 2), for a value at the end of a curve discounted at
    /// N − 0.5. The result ends a curve.
    pub(crate) fn half_period_earlier(&self, rate: Decimal) -> Result<Self, Refused> {
        self.rooted(rate, true)
    }

    /// This product times, or divided by when `earlier`, the square root of `1 + rate`.
    fn rooted(&self, rate: Decimal, earlier: bool) -> Result<Self, Refused> {
        let Kind::Rational { terms, fast } = &self.0 else {
            return Err(Refused::NotAProductOfPeriods);
        };
        let base = match terms.as_deref() {
            Some(last) if last.base.periods_per_year == 1 && last.base.rate == rate => {
                Rc::clone(&last.base)
            }
            _ => Rc::new(Base::new(rate, 1)?),
        };
        let root = base.fast.sqrt();
        let fast = if earlier {
            // The base is above zero (R1), so its root is not zero.
            fast.div(&root).ok_or(Refused::RateOutOfDomain {
                rate,
                periods_per_year: 1,
            })?
        } else {
            fast.mul(&root)
        };
        Ok(Self(Kind::Rooted {
            start: terms.clone(),
            base,
            earlier,
            fast,
        }))
    }

    /// What the factor is made of, for the text of a formula.
    pub(crate) fn description(&self) -> Description {
        let (terms, half_period) = match &self.0 {
            Kind::Series { description, .. } => return description.clone(),
            Kind::Rational { terms, .. } => (terms, None),
            Kind::Rooted {
                start,
                base,
                earlier: false,
                ..
            } => (start, Some(HalfPeriod::Later(base.rate))),
            Kind::Rooted {
                start,
                base,
                earlier: true,
                ..
            } => (start, Some(HalfPeriod::Earlier(base.rate))),
        };
        let mut powers = Vec::new();
        let mut next = terms.as_deref();
        while let Some(term) = next {
            powers.push(PowerOfBase {
                rate: term.base.rate,
                periods_per_year: term.base.periods_per_year,
                periods: term.exponent,
            });
            next = term.before.as_deref();
        }
        powers.reverse();
        Description::Product {
            powers,
            half_period,
        }
    }
}

/// Sign, mantissa and scale of a decimal without trailing zeros.
fn parts(value: Decimal) -> (bool, Wide, u32) {
    Wide::from_decimal(value.normalize())
}

/// `amount / factor` when `divide`, `amount × factor` otherwise, rounded once.
fn combine(amount: Decimal, factor: &CompoundingFactor, divide: bool) -> Outcome {
    let series = matches!(factor.0, Kind::Series { .. });
    if amount.is_zero() {
        return Outcome {
            rounded: Rounded::Value(Decimal::ZERO),
            route: if series {
                Route::Series
            } else {
                Route::FixedWidth
            },
        };
    }
    // The amount is `± mantissa / 10^scale`: two whole numbers, exact at the fixed width.
    let (negative, mantissa, scale) = parts(amount);
    let fast_of = |fast: &Bounded| {
        let numerator = Bounded::whole(negative, &mantissa);
        let ten = Bounded::power_of_ten(scale);
        if divide {
            numerator.div(&fast.mul(&ten))
        } else {
            numerator.mul(fast).div(&ten)
        }
    };
    let beyond = Rounded::BeyondRange;
    let (rounded, route) = match &factor.0 {
        Kind::Rational { terms, fast } => {
            let exact = || {
                let product = exact_product(terms);
                let amount = Exact::of(amount);
                if divide {
                    amount.div(&product).map_or(beyond, |v| v.round())
                } else {
                    amount.mul(&product).round()
                }
            };
            match fast_of(fast) {
                Some(fast) => wide::round_with_fallback(&fast, exact),
                None => (exact(), Route::Exact),
            }
        }
        Kind::Rooted {
            start,
            base,
            earlier,
            fast,
        } => {
            // amount / (start × √base) = (amount / start) × √(1 / base), and
            // amount × start × √base: the root of one exact rational, rounded once. Half a
            // period earlier the root is √base in the division and √(1 / base) in the
            // product.
            let exact = || {
                let product = exact_product(start);
                let amount = Exact::of(amount);
                let rational = if divide {
                    amount.div(&product)
                } else {
                    Some(amount.mul(&product))
                };
                let root = if divide != *earlier {
                    Exact::one().div(&base.exact).and_then(|b| b.sqrt())
                } else {
                    base.exact.sqrt()
                };
                root.zip(rational)
                    .map_or(beyond, |(root, rational)| root.mul(&rational).round())
            };
            match fast_of(fast) {
                Some(fast) => wide::round_with_fallback(&fast, exact),
                None => (exact(), Route::Exact),
            }
        }
        Kind::Series { value, .. } => {
            let amount = Series::of(&Exact::of(amount));
            let rounded = if divide {
                // The marker of a factor of zero does not occur: an exponential is above zero.
                amount.div(value).map_or(beyond, |v| v.round())
            } else {
                amount.mul(value).round()
            };
            (rounded, Route::Series)
        }
    };
    Outcome { rounded, route }
}

/// The relative error, as a power of two, that a sum held at the fixed width must meet before
/// it enters a growth ([`ValueSum::held`]); a sum whose bound is larger is computed from its
/// exact form.
const HELD_BITS: u64 = 200;

/// A sum of values of the shared function of one sign: the present values of the negative flows,
/// or the compounded values of the positive flows, of `tvm.mirr` and `tvm.xmirr`, and the present
/// value of the future flows of `tvm.profitability_index` (SPEC-0015 R20, SPEC-0016 R24, R38).
///
/// Its exact value is the sum of the exact values of its terms. Its classes, and how each
/// guarantee is met (ADR 0019 P1, P2):
/// - every term of class 1 (a product of period bases): the sum is a rational, class 1, and
///   [`ValueSum::rounded`] returns the correctly rounded value. The terms are added at the fixed
///   width with a proven bound ([`Bounded`]); terms of one sign keep the bound, since a sum of
///   one sign does not cancel, and a cancellation of terms of both signs widens it. When the
///   bound does not decide the rounding, the exact sum is computed once ([`exact_sum_of`]) and rounded: the fallback of P2.
/// - a term of class 2 or 3 (mid period, a fractional time, continuous compounding): the sum
///   has no exact form the engine computes; it is the sum of the values at the working width,
///   each within `2^-200` of its own exact value, and the rounding is within one unit of the last
///   digit (class 3).
///
/// `terms` keeps the amounts and the factors of class 1 for the exact path: memory linear in the
/// number of flows.
#[derive(Default)]
pub(crate) struct ValueSum {
    /// The sum of the terms of class 1 at the fixed width.
    fast: Option<Bounded>,
    /// The sum of the terms of class 2 and 3 at the working width.
    series: Option<Series>,
    /// The terms of class 1, for the exact path: amount, factor, divided or multiplied.
    terms: Vec<(Decimal, CompoundingFactor, bool)>,
}

impl ValueSum {
    /// Adds `amount / factor` (`divide`) or `amount × factor`. A sum of class 1 may mix signs
    /// (the present value of the future flows): a cancellation loses the bound of the fixed
    /// width, and the exact path decides the rounding. A sum that enters a growth
    /// ([`ValueSum::held`]) or holds a term of class 2 or 3 has terms of one sign: `tvm.mirr`
    /// and `tvm.xmirr` add the negative and the positive flows apart.
    pub(crate) fn add(&mut self, amount: Decimal, factor: &CompoundingFactor, divide: bool) {
        if amount.is_zero() {
            return;
        }
        let (negative, mantissa, scale) = parts(amount);
        let fast_of = |fast: &Bounded| {
            let numerator = Bounded::whole(negative, &mantissa);
            let ten = Bounded::power_of_ten(scale);
            if divide {
                numerator.div(&fast.mul(&ten))
            } else {
                numerator.mul(fast).div(&ten)
            }
        };
        match &factor.0 {
            Kind::Rational { fast, .. } => {
                // A factor above zero is never zero at the fixed width; a quotient by a factor
                // that is not bounded is not bounded either, and the exact path decides.
                let term = fast_of(fast).unwrap_or_else(Bounded::not_bounded);
                self.fast = Some(match self.fast.take() {
                    Some(sum) => sum.add(&term),
                    None => term,
                });
                self.terms.push((amount, factor.clone(), divide));
            }
            Kind::Rooted {
                start,
                base,
                earlier,
                fast,
            } => {
                let term = match fast_of(fast) {
                    Some(t) => t.held().clone(),
                    None => {
                        // As in `combine`: the exact rational times the root of the base, or of
                        // its reciprocal, at the working width.
                        let product = exact_product(start);
                        let amount = Exact::of(amount);
                        let rational = if divide {
                            amount.div(&product).unwrap_or(amount)
                        } else {
                            amount.mul(&product)
                        };
                        let root_of = if divide != *earlier {
                            Exact::one()
                                .div(&base.exact)
                                .unwrap_or_else(|| base.exact.clone())
                        } else {
                            base.exact.clone()
                        };
                        let root = Series::of(&root_of)
                            .sqrt()
                            .unwrap_or_else(|| Series::of(&root_of));
                        Series::of(&rational).mul(&root)
                    }
                };
                self.add_series(term);
            }
            Kind::Series { value, .. } => {
                let amount = Series::of(&Exact::of(amount));
                let term = if divide {
                    // An exponential is above zero.
                    amount.div(value).unwrap_or(amount)
                } else {
                    amount.mul(value)
                };
                self.add_series(term);
            }
        }
    }

    fn add_series(&mut self, term: Series) {
        self.series = Some(match self.series.take() {
            Some(sum) => sum.add(&term),
            None => term,
        });
    }

    /// Whether the sum holds a term of class 2 or 3: its rounding is then within one unit of the
    /// last digit, not the correctly rounded value.
    pub(crate) fn is_series(&self) -> bool {
        self.series.is_some()
    }

    /// The exact sum of the terms of class 1.
    fn exact(&self) -> Exact {
        exact_sum_of(&self.terms)
    }

    /// The exact sum of the terms of class 1, for the tests of the exact path.
    #[cfg(test)]
    pub(crate) fn exact_value(&self) -> Exact {
        self.exact()
    }

    /// The sum rounded once, with the route that decided it: the correctly rounded value when
    /// every term is of class 1 (the fixed width when its bound decides, the exact sum
    /// otherwise), within one unit of the last digit when a term is of class 2 or 3. `None` for
    /// an empty sum.
    pub(crate) fn rounded(&self) -> Option<(Rounded, Route)> {
        if let Some(series) = &self.series {
            let total = match &self.fast {
                Some(fast) => series.add(fast.held()),
                None => series.clone(),
            };
            return Some((total.round(), Route::Series));
        }
        let fast = self.fast.as_ref()?;
        Some(wide::round_with_fallback(fast, || self.exact().round()))
    }

    /// The sum at the working width before its rounding, within `2^-199` of the exact sum in
    /// relative terms, for a quotient of two sums (the growth of SPEC-0015 R20). Class 1: the
    /// value held at the fixed width when its bound is `2^-200` or tighter, otherwise the exact
    /// sum truncated once (`u = 2^-254`). Class 2 or 3: each term within `2^-200` of its value
    /// (`present_value`), terms of one sign, and `n` truncations of `u` each. `None` for an
    /// empty sum.
    pub(crate) fn held(&self) -> Option<Series> {
        let fast = self.fast.as_ref().map(|fast| {
            if fast.error_bits().is_some_and(|bits| bits >= HELD_BITS) {
                fast.held().clone()
            } else {
                Series::of(&self.exact())
            }
        });
        match (fast, &self.series) {
            (Some(f), Some(s)) => Some(f.add(s)),
            (Some(f), None) => Some(f),
            (None, Some(s)) => Some(s.clone()),
            (None, None) => None,
        }
    }
}

/// The exact sum of terms of class 1, `Σ amount × factor^(±1)`. When every factor is a power of
/// one period base `B` (every flow of `tvm.mirr`, `tvm.profitability_index`, and of `tvm.xmirr`
/// at whole periods), the sum is `B^e_min Σ a_i B^(e_i − e_min)`, evaluated by Horner's rule
/// from the largest exponent down: one multiplication by a power of `B` and one addition a term,
/// with integers that grow by the bits of `B` a period, as the exact recurrence of the payback.
/// Any other product (a curve) is summed term by term.
fn exact_sum_of(terms: &[(Decimal, CompoundingFactor, bool)]) -> Exact {
    // (amount, signed exponent) over one base, when every factor is one power of it.
    let mut base: Option<Rc<Base>> = None;
    let mut powers: Vec<(Decimal, i64)> = Vec::with_capacity(terms.len());
    let mut one_base = true;
    for (amount, factor, divide) in terms {
        let Kind::Rational { terms: t, .. } = &factor.0 else {
            one_base = false;
            break;
        };
        let exponent = match t.as_deref() {
            None => 0,
            Some(term) if term.before.is_none() => {
                match &base {
                    Some(b)
                        if !Rc::ptr_eq(b, &term.base)
                            && (b.rate != term.base.rate
                                || b.periods_per_year != term.base.periods_per_year) =>
                    {
                        one_base = false;
                        break;
                    }
                    Some(_) => {}
                    None => base = Some(Rc::clone(&term.base)),
                }
                term.exponent
            }
            Some(_) => {
                one_base = false;
                break;
            }
        };
        powers.push((*amount, if *divide { -exponent } else { exponent }));
    }
    if !one_base {
        return terms
            .iter()
            .fold(Exact::of(Decimal::ZERO), |sum, (amount, factor, divide)| {
                let Kind::Rational { terms: t, .. } = &factor.0 else {
                    return sum;
                };
                let product = exact_product(t);
                let amount = Exact::of(*amount);
                let term = if *divide {
                    // A product of bases above zero is above zero.
                    amount.div(&product).unwrap_or(amount)
                } else {
                    amount.mul(&product)
                };
                sum.add(&term)
            });
    }
    let Some(base) = base else {
        // Every factor is 1: the sum of the amounts.
        return powers.iter().fold(Exact::of(Decimal::ZERO), |sum, (a, _)| {
            sum.add(&Exact::of(*a))
        });
    };
    let power = |d: i64| {
        base.exact
            .powi(u32::try_from(d.unsigned_abs()).unwrap_or(u32::MAX))
    };
    // A stable sort, the largest exponent first.
    powers.sort_by_key(|p| std::cmp::Reverse(p.1));
    let mut sum = Exact::of(Decimal::ZERO);
    let mut previous = powers[0].1;
    for (amount, exponent) in &powers {
        if previous != *exponent {
            sum = sum.mul(&power(previous - exponent));
        }
        sum = sum.add(&Exact::of(*amount));
        previous = *exponent;
    }
    // Σ a_i B^(e_i − e_min) times B^e_min.
    let scale = power(previous);
    if previous >= 0 {
        sum.mul(&scale)
    } else {
        // The base is above zero, so is its power.
        sum.div(&scale).unwrap_or(sum)
    }
}

/// The present value of `amount`: the amount divided by its compounding factor, rounded
/// once (rule 7). The one place of the core where an amount and a factor become a present
/// value (SPEC-0015 R5).
///
/// Guarantee by class of the factor: the correctly rounded value for classes 1 and 2, a tie
/// to the even digit; within one unit of the last representable digit for class 3, where
/// the factor is within `2^-208` of its value in relative terms (`wide::pow`, `wide::exp`),
/// the amount is exact at the working width and the division adds `2^-254`.
pub(crate) fn present_value(amount: Decimal, factor: &CompoundingFactor) -> Outcome {
    combine(amount, factor, true)
}

/// The discount factor: the present value of 1 (rule 4). A method that outputs a discount
/// factor or shows one in the explain takes it here, so it is the same number in every
/// place that shows it (SPEC-0015 R8).
pub(crate) fn discount_factor(factor: &CompoundingFactor) -> Outcome {
    present_value(Decimal::ONE, factor)
}

/// `amount × factor`, rounded once: an amount carried forward, and the growth factor
/// itself for an amount of 1. Same guarantees as [`present_value`].
pub(crate) fn compounded(amount: Decimal, factor: &CompoundingFactor) -> Outcome {
    combine(amount, factor, false)
}

/// The inputs of an annuity, checked: a rate and a growth per period above -1.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Annuity {
    /// Discount rate per period, a decimal fraction.
    pub rate: Decimal,
    /// Growth of the payment per period, a decimal fraction; 0 for level payments.
    pub growth: Decimal,
    /// Number of payments.
    pub periods: u32,
    /// Payments at the beginning of each period (an annuity due) instead of the end.
    pub due: bool,
}

/// Which quantity of an annuity an expression computes.
#[derive(Clone, Copy)]
enum Quantity {
    /// `((1 + g) / (1 + r))^n`.
    RatioPower,
    /// The present value at 0 of a first payment of 1.
    Factor,
    /// The present value at 0 of the payments, for a first payment of `payment`.
    PresentValue { payment: Decimal },
    /// The value at `n` of the payments, for a first payment of `payment`.
    Accumulation { payment: Decimal },
    /// The value at `n` of an amount at 0 and of the payments.
    FutureValue {
        present_value: Decimal,
        payment: Decimal,
    },
}

struct AnnuityExpression {
    annuity: Annuity,
    quantity: Quantity,
}

impl Expression for AnnuityExpression {
    /// The closed forms, each one rational expression (decision D16): nothing cancels in
    /// exact arithmetic, so there is no direct sum and no threshold. `r = g` is the limit
    /// of the same expressions and has its own form.
    fn value<T: Rational>(&self) -> Option<T> {
        let Annuity {
            rate,
            growth,
            periods,
            due,
        } = self.annuity;
        let one_r = sum::<T>(Decimal::ONE, rate);
        let one_g = sum::<T>(Decimal::ONE, growth);
        let gap = || sum::<T>(rate, -growth);
        // × (1 + r) when the payments are due.
        let timed = |ordinary: T| if due { ordinary.mul(&one_r) } else { ordinary };
        // The present value at 0 of a first payment of 1, ordinary.
        let factor = || -> Option<T> {
            if rate == growth {
                // n / (1 + r)
                T::of(Decimal::from(periods)).div(&one_r)
            } else {
                // [1 − ((1 + g) / (1 + r))^n] / (r − g)
                T::of(Decimal::ONE)
                    .sub(&one_g.powi(periods).div(&one_r.powi(periods))?)
                    .div(&gap())
            }
        };
        // The value at n of a first payment of 1, ordinary.
        let accumulation = || -> Option<T> {
            if rate == growth {
                // n × (1 + r)^(n − 1)
                Some(T::of(Decimal::from(periods)).mul(&one_r.powi(periods.saturating_sub(1))))
            } else {
                // [(1 + r)^n − (1 + g)^n] / (r − g)
                one_r.powi(periods).sub(&one_g.powi(periods)).div(&gap())
            }
        };
        Some(match self.quantity {
            Quantity::RatioPower => return one_g.powi(periods).div(&one_r.powi(periods)),
            Quantity::Factor => timed(factor()?),
            Quantity::PresentValue { payment } => T::of(payment).mul(&timed(factor()?)),
            Quantity::Accumulation { payment } => T::of(payment).mul(&timed(accumulation()?)),
            // PV × (1 + r)^n + P × accumulation
            Quantity::FutureValue {
                present_value,
                payment,
            } => T::of(present_value)
                .mul(&one_r.powi(periods))
                .add(&T::of(payment).mul(&timed(accumulation()?))),
        })
    }
}

impl Annuity {
    fn rounded(self, quantity: Quantity) -> Result<Outcome, Refused> {
        if !in_domain(self.rate, Some(1)) {
            return Err(Refused::RateOutOfDomain {
                rate: self.rate,
                periods_per_year: 1,
            });
        }
        if !in_domain(self.growth, Some(1)) {
            return Err(Refused::GrowthOutOfDomain {
                growth: self.growth,
            });
        }
        let expression = AnnuityExpression {
            annuity: self,
            quantity,
        };
        // In its domain no expression divides by zero: 1 + r is above zero, and r − g is
        // not zero in the forms that divide by it.
        let (rounded, route) =
            wide::round_once(&expression).unwrap_or((Rounded::BeyondRange, Route::Exact));
        Ok(Outcome { rounded, route })
    }

    /// The annuity factor: the present value at 0 of a first payment of 1 growing at `g`
    /// for `n` periods, `[1 − ((1 + g) / (1 + r))^n] / (r − g)`, `n / (1 + r)` when
    /// `r = g`, times `1 + r` when due. The whole expression is rounded once: the correctly
    /// rounded value at every rate and growth (class 1, decision D16).
    pub(crate) fn factor(self) -> Result<Outcome, Refused> {
        self.rounded(Quantity::Factor)
    }

    /// `((1 + g) / (1 + r))^n`, the quotient of the two exact powers rounded once, never a
    /// rounded ratio raised to `n`. With a growth of 0 it is the discount factor of `n`
    /// periods, the same number as [`discount_factor`] gives (SPEC-0015 R8).
    pub(crate) fn ratio_power(self) -> Result<Outcome, Refused> {
        self.rounded(Quantity::RatioPower)
    }

    /// The accumulation: the value at `n` of the payments, for a first payment of
    /// `payment`, `P [(1 + r)^n − (1 + g)^n] / (r − g)`, `P n (1 + r)^(n − 1)` when
    /// `r = g`, times `1 + r` when due. Rounded once (class 1, decision D16): no
    /// intermediate can leave the range (SPEC-0015 R11) and nothing cancels (R12).
    pub(crate) fn accumulation(self, payment: Decimal) -> Result<Outcome, Refused> {
        self.rounded(Quantity::Accumulation { payment })
    }

    /// The present value at 0 of the payments, for a first payment of `payment`: the
    /// payment times the exact annuity factor, rounded once (class 1), never the payment
    /// times the rounded factor.
    pub(crate) fn present_value(self, payment: Decimal) -> Result<Outcome, Refused> {
        self.rounded(Quantity::PresentValue { payment })
    }

    /// The value at `n` of `present_value` at 0 and of the payments, for a first payment of
    /// `payment`: `PV (1 + r)^n` plus the accumulation, one rational expression rounded once
    /// (class 1). A result is refused for its own size only, never for a term (SPEC-0015
    /// R11).
    pub(crate) fn future_value(
        self,
        present_value: Decimal,
        payment: Decimal,
    ) -> Result<Outcome, Refused> {
        self.rounded(Quantity::FutureValue {
            present_value,
            payment,
        })
    }
}
