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
use crate::rates::Compounding;
use crate::wide::Rounded;

// `Annuity` and `Basis` are the entries of tasks T10 to T13; nothing here names them yet.
#[allow(unused_imports)]
pub(crate) use arithmetic::{
    Annuity, Basis, CompoundingFactor, Description, Outcome, PowerOfBase, Refused,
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
                periods_per_year, ..
            } => base_below_precision(periods_per_year),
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
        }
    }
}

/// A present value, or a discount factor, as a method reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PresentValue {
    /// The value, rounded once; 0 when the exact value is below the precision.
    pub value: Decimal,
    /// The division performed, with the numbers substituted (SPEC-0015 R9).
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

/// The present value of `amount` alone, without the text of its formula: for the sums a
/// solver evaluates many times. Same number as [`present_value`], by the same function.
pub(crate) fn value(amount: Decimal, factor: &CompoundingFactor) -> Result<Decimal> {
    settled(arithmetic::present_value(amount, factor), "present value").map(|(value, _)| value)
}

/// The present value of `amount`: the amount divided by its compounding factor, rounded
/// once, with the text of the division.
pub(crate) fn present_value(amount: Decimal, factor: &CompoundingFactor) -> Result<PresentValue> {
    let (value, below_precision) =
        settled(arithmetic::present_value(amount, factor), "present value")?;
    Ok(PresentValue {
        value,
        formula: format!(
            "{amount} / {}",
            factor_text(&factor.description()),
            amount = text(amount)
        ),
        below_precision,
    })
}

/// Spike of T8f: `amount × factor` rounded once, the value alone.
pub(crate) fn compounded_value(amount: Decimal, factor: &CompoundingFactor) -> Result<Decimal> {
    settled(arithmetic::compounded(amount, factor), "power").map(|(value, _)| value)
}

/// Spike of T8f: the value of an annuity quantity, `what` naming it in an overflow.
pub(crate) fn annuity_value(
    outcome: std::result::Result<Outcome, Refused>,
    what: &'static str,
) -> Result<Decimal> {
    settled(outcome?, what).map(|(value, _)| value)
}

/// The discount factor of `factor`: the present value of 1 (rule 4).
pub(crate) fn discount_factor(factor: &CompoundingFactor) -> Result<PresentValue> {
    present_value(Decimal::ONE, factor)
}

/// Writes the explain step of a present value (SPEC-0015 R9) and, when the value is below
/// the precision, says so in the label (R7).
pub(crate) fn step(ex: &mut Explain, label: impl Into<String>, pv: &PresentValue) {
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

/// The text of a compounding factor, as the divisor of a present value.
fn factor_text(description: &Description) -> String {
    match description {
        Description::Product {
            powers,
            half_period_rate,
        } => {
            let mut parts: Vec<String> = powers.iter().map(power_text).collect();
            if let Some(rate) = half_period_rate {
                parts.push(format!("(1 + {})^0.5", text(rate)));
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
        } => format!("(1 + {})^{}", text(rate), text(time)),
        Description::FractionalPower {
            rate,
            periods_per_year,
            time,
        } => format!(
            "(1 + {} / {periods_per_year})^({periods_per_year} × {})",
            text(rate),
            text(time)
        ),
        Description::Continuous { rate, time } => {
            format!("e^({} × {})", text(rate), text(time))
        }
    }
}

#[cfg(test)]
mod tests;
