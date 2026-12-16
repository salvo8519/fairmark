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

use crate::error::{base_below_precision, FairmarkError, Reason, Result};
use crate::explain::Explain;
use crate::num::text;
use crate::rates::{BuildingBlocks, Compounding};
use crate::wide::Rounded;

// `Annuity` is the entry of tasks T12 and T13; nothing here names it yet.
#[allow(unused_imports)]
pub(crate) use arithmetic::{
    Annuity, Basis, CompoundingFactor, Description, HalfPeriod, Outcome, PowerOfBase, Refused,
    Time, YearRatio,
};

/// Label of the explain step that reports a value below the decimal precision (SPEC-0015
/// R7). The wording is written once, here.
pub(crate) const BELOW_PRECISION_STEP: &str =
    "below the decimal precision (10^-28), taken as 0, its limit";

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
            Refused::GrowthOutOfDomain { growth } => FairmarkError::InvalidInput(format!(
                "`/growth` must be greater than -1 (got {growth})",
                growth = text(growth)
            ))
            .at("/growth", Reason::Range)
            .expected(["a growth greater than -1 (-100%)"]),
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
/// domain of the rate it is `FM-E003` (R1); inside it, with a base below the precision,
/// `FM-E008` at the rate (R2).
pub(crate) fn period_base(rate: Decimal, periods_per_year: u32) -> Result<Decimal> {
    match arithmetic::rounded_period_base(rate, periods_per_year)? {
        Rounded::Value(base) => Ok(base),
        // `rounded_period_base` refuses a base below the precision.
        Rounded::BelowPrecision => Err(FairmarkError::Internal(
            "a base below the precision was not refused",
        )),
        Rounded::BeyondRange => Err(FairmarkError::Overflow("the base of the rate")),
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
