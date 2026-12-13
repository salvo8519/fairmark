//! The present value of an amount: the amount divided by its compounding factor (SPEC-0015
//! R5 to R8). Spike of task T1: the arithmetic only, no explain text and no error report.
//!
//! A compounding factor is held as parts whose product is the factor. One part is enough while
//! the factor fits a decimal with all its significant digits; a factor beyond the decimal
//! range, or a power of a base below 1 that would keep few significant digits, is held as
//! several parts and the amount is divided by each in turn.

use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, MathematicalOps};

use crate::error::{FairmarkError, Result};
use crate::num;
use crate::rates::{self, Compounding};

/// A part below this value has fewer than 28 significant digits when it is not exact.
const SMALLEST_ROUNDED_PART: Decimal = Decimal::from_parts(1, 0, 0, false, 1); // 0.1
/// Largest exponent of e computed as one part: e^60 is about 1.1 × 10^26.
const EXP_PART: Decimal = Decimal::from_parts(60, 0, 0, false, 0);
/// Decimal places a decimal can hold.
const MAX_SCALE: u64 = 28;

/// The compounding factor of an amount: (1 + r)^t, Π (1 + r_i) (× (1 + r_k)^0.5 at mid
/// period), (1 + r/m)^(m t) or e^(r t).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CompoundingFactor {
    /// Each part with the number of times it occurs; the factor is their product.
    parts: Vec<(Decimal, u64)>,
    /// A time before the valuation date, or a negative exponent of e: the factor is the
    /// reciprocal of the product, so the amount is multiplied by the parts.
    reciprocal: bool,
}

impl CompoundingFactor {
    /// The factor 1: the start of a curve.
    pub(crate) fn one() -> Self {
        Self {
            parts: Vec::new(),
            reciprocal: false,
        }
    }

    /// (1 + rate)^t for a rate per period greater than -1 (`FM-E003` otherwise).
    pub(crate) fn periodic(rate: Decimal, t: Decimal) -> Result<Self> {
        if rate <= -Decimal::ONE {
            return Err(FairmarkError::RateOutOfRange(rate));
        }
        Self::power(num::one_plus(rate)?, t)
    }

    /// (1 + rate/m)^(m t), or e^(rate t) with continuous compounding.
    pub(crate) fn dated(rate: Decimal, compounding: Compounding, t: Decimal) -> Result<Self> {
        match compounding.per_year() {
            Some(m) => {
                let m = Decimal::from(m);
                Self::power(rates::period_base(rate, m)?, num::mul(m, t)?)
            }
            None => {
                let x = rate
                    .checked_mul(t)
                    .ok_or(FairmarkError::Overflow("exponential"))?;
                let magnitude = x.abs();
                let mut parts = Vec::new();
                match magnitude.checked_exp() {
                    Some(whole) => push(&mut parts, whole),
                    None => {
                        let count = num::div(magnitude, EXP_PART)?.trunc();
                        let rest = num::sub(magnitude, num::mul(count, EXP_PART)?)?;
                        let part = EXP_PART
                            .checked_exp()
                            .ok_or(FairmarkError::Overflow("exponential"))?;
                        let count = count.to_u64().ok_or(FairmarkError::Overflow("exponent"))?;
                        parts.push((part, count));
                        parts.push((
                            rest.checked_exp()
                                .ok_or(FairmarkError::Overflow("exponential"))?,
                            1,
                        ));
                    }
                }
                Ok(Self {
                    parts,
                    reciprocal: x.is_sign_negative() && !x.is_zero(),
                })
            }
        }
    }

    /// The factor one period later: this factor × (1 + rate).
    pub(crate) fn then(&self, rate: Decimal) -> Result<Self> {
        if rate <= -Decimal::ONE {
            return Err(FairmarkError::RateOutOfRange(rate));
        }
        let mut next = self.clone();
        push(&mut next.parts, num::one_plus(rate)?);
        Ok(next)
    }

    /// The factor half a period later: this factor × (1 + rate)^0.5.
    pub(crate) fn half_period(&self, rate: Decimal) -> Result<Self> {
        if rate <= -Decimal::ONE {
            return Err(FairmarkError::RateOutOfRange(rate));
        }
        let root = num::one_plus(rate)?
            .sqrt()
            .ok_or(FairmarkError::Overflow("square root"))?;
        let mut next = self.clone();
        push(&mut next.parts, root);
        Ok(next)
    }

    /// The factor as one decimal, when one part holds it.
    pub(crate) fn single(&self) -> Option<Decimal> {
        match (self.reciprocal, self.parts.as_slice()) {
            (false, []) => Some(Decimal::ONE),
            (false, [(part, 1)]) => Some(*part),
            _ => None,
        }
    }

    /// `base^e` for a positive base; a negative `e` gives the reciprocal.
    fn power(base: Decimal, e: Decimal) -> Result<Self> {
        let magnitude = e.abs();
        let whole = magnitude
            .trunc()
            .to_u64()
            .ok_or(FairmarkError::Overflow("exponent"))?;
        let mut parts = integer_parts(base, whole)?;
        let fraction = magnitude.fract();
        if !fraction.is_zero() {
            let part = base
                .checked_powd(fraction)
                .ok_or(FairmarkError::Overflow("power"))?;
            push(&mut parts, part);
        }
        Ok(Self {
            parts,
            reciprocal: e.is_sign_negative() && !e.is_zero(),
        })
    }
}

/// True when `a × b` is exact as a decimal below 0.1: its decimal places fit.
fn exact_product(a: Decimal, b: Decimal) -> bool {
    u64::from(a.normalize().scale()) + u64::from(b.normalize().scale()) <= MAX_SCALE
}

/// Adds `part` to the product: multiplied into the last part while the product fits a decimal
/// with all its significant digits (exact, or at least 0.1), a new part otherwise.
fn push(parts: &mut Vec<(Decimal, u64)>, part: Decimal) {
    if let Some((last, 1)) = parts.last_mut() {
        if let Some(product) = last.checked_mul(part) {
            if product >= SMALLEST_ROUNDED_PART || exact_product(*last, part) {
                *last = product;
                return;
            }
        }
    }
    parts.push((part, 1));
}

fn powu(base: Decimal, n: u64) -> Option<Decimal> {
    base.checked_powu(n)
}

/// `base^n` for a positive base, as parts that each keep their significant digits.
fn integer_parts(base: Decimal, n: u64) -> Result<Vec<(Decimal, u64)>> {
    if n == 0 {
        return Ok(Vec::new());
    }
    if base >= Decimal::ONE {
        return match powu(base, n) {
            Some(whole) => Ok(vec![(whole, 1)]),
            // Beyond the decimal range: two halves, each split again while it does not fit.
            None if n > 1 => {
                let half = n / 2;
                let mut parts = integer_parts(base, half)?;
                for (part, count) in integer_parts(base, n - half)? {
                    match parts.last_mut() {
                        Some((last, times)) if *last == part => *times += count,
                        _ => parts.push((part, count)),
                    }
                }
                Ok(parts)
            }
            None => Err(FairmarkError::Overflow("power")),
        };
    }
    let whole = powu(base, n).ok_or(FairmarkError::Overflow("power"))?;
    let exact = u64::from(base.normalize().scale()).saturating_mul(n) <= MAX_SCALE;
    if exact || whole >= SMALLEST_ROUNDED_PART {
        return Ok(vec![(whole, 1)]);
    }
    // A small power of a base below 1 keeps few significant digits: the largest power that is
    // at least 0.1, repeated, and the rest.
    let mut k = 1u64;
    let mut power = base;
    while let Some(next) = power.checked_mul(base) {
        if next < SMALLEST_ROUNDED_PART {
            break;
        }
        power = next;
        k += 1;
    }
    let chunk = powu(base, k).ok_or(FairmarkError::Overflow("power"))?;
    let mut parts = vec![(chunk, n / k)];
    if !n.is_multiple_of(k) {
        let rest = powu(base, n % k).ok_or(FairmarkError::Overflow("power"))?;
        parts.push((rest, 1));
    }
    Ok(parts)
}

/// A present value with what the explain needs to report it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PresentValue {
    /// The amount divided by its compounding factor.
    pub value: Decimal,
    /// The exact value is not zero and is below the decimal precision: returned as 0.
    pub below_precision: bool,
}

/// `amount / factor`, dividing by each part in turn.
pub(crate) fn present_value(amount: Decimal, factor: &CompoundingFactor) -> Result<PresentValue> {
    let mut value = amount;
    for (part, count) in &factor.parts {
        for _ in 0..*count {
            if value.is_zero() {
                break;
            }
            value = if factor.reciprocal {
                num::mul(value, *part)?
            } else {
                num::div(value, *part)?
            };
        }
    }
    Ok(PresentValue {
        value,
        below_precision: value.is_zero() && !amount.is_zero(),
    })
}

/// The discount factor of a compounding factor: the present value of 1.
pub(crate) fn discount_factor(factor: &CompoundingFactor) -> Result<PresentValue> {
    present_value(Decimal::ONE, factor)
}

/// `numerator / denominator` of two compounding factors of times after the valuation date, for
/// example ((1 + g)/(1 + r))^n as (1 + g)^n / (1 + r)^n. Neither power has to fit a decimal:
/// the running value takes a part that enlarges it while the result fits, and a part that
/// reduces it otherwise, so that it keeps all its significant digits.
pub(crate) fn ratio(
    numerator: &CompoundingFactor,
    denominator: &CompoundingFactor,
) -> Result<Decimal> {
    let each = |factor: &CompoundingFactor| {
        factor
            .parts
            .clone()
            .into_iter()
            .flat_map(|(part, count)| {
                std::iter::repeat_n(part, usize::try_from(count).unwrap_or(usize::MAX))
            })
            .peekable()
    };
    let (mut up, mut down) = (each(numerator), each(denominator));
    let mut value = Decimal::ONE;
    loop {
        if value.is_zero() {
            return Ok(value);
        }
        let (multiplier, divisor) = (up.peek().copied(), down.peek().copied());
        let enlarged_up = multiplier
            .filter(|m| *m >= Decimal::ONE)
            .and_then(|m| value.checked_mul(m));
        let enlarged_down = divisor
            .filter(|d| *d < Decimal::ONE)
            .and_then(|d| value.checked_div(d));
        value = match (enlarged_up, enlarged_down, divisor, multiplier) {
            (Some(v), _, _, _) => {
                up.next();
                v
            }
            (None, Some(v), _, _) => {
                down.next();
                v
            }
            (None, None, _, Some(m)) if m < Decimal::ONE => {
                up.next();
                num::mul(value, m)?
            }
            (None, None, Some(d), _) if d >= Decimal::ONE => {
                down.next();
                num::div(value, d)?
            }
            // Only parts that enlarge the value are left and none fits: beyond the range.
            (None, None, Some(_), _) | (None, None, None, Some(_)) => {
                return Err(FairmarkError::Overflow("power"))
            }
            (None, None, None, None) => return Ok(value),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Decimal {
        s.parse().unwrap()
    }

    #[test]
    fn one_part_gives_the_correctly_rounded_quotient() {
        let f = CompoundingFactor::periodic(d("0.15"), d("5")).unwrap();
        assert_eq!(f.single(), Some(d("2.0113571875")));
        assert_eq!(
            present_value(d("170"), &f).unwrap().value,
            d("170") / d("2.0113571875")
        );
    }

    #[test]
    fn a_factor_beyond_the_range_is_divided_in_parts() {
        let f = CompoundingFactor::periodic(d("0.10"), d("1000")).unwrap();
        assert_eq!(f.single(), None);
        // 1.1^-1000 is about 4.0 × 10^-42: below the precision, 0 with the flag.
        let pv = present_value(d("1000000"), &f).unwrap();
        assert!(pv.value.is_zero() && pv.below_precision);
        // 10^40 / 1.1^1000 does not exist as a decimal amount; 10^20 / 1.1^600 does.
        let f = CompoundingFactor::periodic(d("0.10"), d("600")).unwrap();
        let pv = present_value(d("100000000000000000000"), &f).unwrap();
        assert_eq!(pv.value.round_dp(9), d("0.000014601"));
    }

    #[test]
    fn a_negative_rate_keeps_exact_powers_exact() {
        let f = CompoundingFactor::periodic(d("-0.2"), d("3")).unwrap();
        assert_eq!(f.single(), Some(d("0.512")));
        assert_eq!(present_value(d("512"), &f).unwrap().value, d("1000"));
    }

    #[test]
    fn continuous_compounding_with_a_large_exponent_tends_to_zero() {
        let f = CompoundingFactor::dated(d("10"), Compounding::Continuous, d("299")).unwrap();
        let pv = present_value(d("100"), &f).unwrap();
        assert!(pv.value.is_zero() && pv.below_precision);
    }

    #[test]
    fn the_ratio_of_two_powers_needs_neither_to_fit() {
        let up = CompoundingFactor::periodic(d("1"), d("1000")).unwrap();
        let down = CompoundingFactor::periodic(d("1"), d("1000")).unwrap();
        assert_eq!(ratio(&up, &down).unwrap().round_dp(20), Decimal::ONE);
        let up = CompoundingFactor::periodic(d("-0.5"), d("1000")).unwrap();
        let down = CompoundingFactor::periodic(d("-0.5"), d("1000")).unwrap();
        assert_eq!(ratio(&up, &down).unwrap().round_dp(20), Decimal::ONE);
        // No numerator: the discount factor itself.
        let down = CompoundingFactor::periodic(d("0.25"), d("2")).unwrap();
        assert_eq!(ratio(&CompoundingFactor::one(), &down).unwrap(), d("0.64"));
    }
}
