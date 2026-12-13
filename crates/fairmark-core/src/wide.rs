//! Wide exact integer arithmetic for the building blocks of the engine (ADR 0019 part 2,
//! SPEC-0015 decisions D11 to D13).
//!
//! A `Decimal` holds 96 bits. The intermediate values of a present value need more: the product
//! of two mantissas has 192 bits and an integer power grows with the horizon. This module holds
//! them exactly, as unsigned integers of 64-bit limbs, and the result is rounded once to a
//! `Decimal`. Every value that enters or leaves a building block is a `Decimal`.
//!
//! Determinism (constitution I). The module uses integer operations only: no `f32`, no `f64`,
//! no `unsafe`, no dependency beyond `rust_decimal` for the conversions. A limb is a `u64` and
//! an intermediate product a `u128`, so no result depends on the width of `usize`, which is
//! used to index limbs and for nothing else. Every carry and borrow is taken from a widened or
//! an `overflowing_` operation, whose result is defined on every platform. Every loop runs a
//! number of times fixed by the sizes of its operands, never by the value of a remainder.
//!
//! The module depends on nothing else in the crate, so that its tests
//! (`crates/fairmark-core/tests/wide.rs`) compile it on its own against the reference
//! `scripts/reference_wide.py`.

use std::cmp::Ordering;

use rust_decimal::Decimal;

/// Bits of one limb.
const LIMB_BITS: u64 = 64;

/// The low 64 bits of a 128-bit intermediate.
fn low(x: u128) -> u64 {
    (x & u128::from(u64::MAX)) as u64
}

/// The high 64 bits of a 128-bit intermediate.
fn high(x: u128) -> u64 {
    (x >> LIMB_BITS) as u64
}

/// `a − b − borrow` on one limb: the difference modulo 2^64 and the borrow out (0 or 1).
fn sub_limb(a: u64, b: u64, borrow: u64) -> (u64, u64) {
    let (d, under_b) = a.overflowing_sub(b);
    let (d, under_borrow) = d.overflowing_sub(borrow);
    (d, u64::from(under_b || under_borrow))
}

/// An unsigned integer of any size, exact.
///
/// Limbs of 64 bits, least significant first, with no zero limb at the top: zero has no limb,
/// so two equal values have equal limbs. Every operation is exact; the cost is stated on each.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Wide {
    limbs: Vec<u64>,
}

impl Wide {
    /// Zero.
    pub(crate) fn zero() -> Self {
        Self::default()
    }

    /// The integer `value`.
    pub(crate) fn from_u64(value: u64) -> Self {
        Self::from_limbs(vec![value])
    }

    /// The integer `value`.
    pub(crate) fn from_u128(value: u128) -> Self {
        Self::from_limbs(vec![low(value), high(value)])
    }

    /// The integer with the given limbs, least significant first. Zero limbs at the top are
    /// dropped.
    pub(crate) fn from_limbs(mut limbs: Vec<u64>) -> Self {
        while limbs.last() == Some(&0) {
            limbs.pop();
        }
        Self { limbs }
    }

    /// The limbs, least significant first; none for zero.
    pub(crate) fn limbs(&self) -> &[u64] {
        &self.limbs
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    /// Whether the integer is odd. Zero is even.
    pub(crate) fn is_odd(&self) -> bool {
        self.limbs.first().is_some_and(|l| l & 1 == 1)
    }

    /// Number of bits of the integer: 0 for zero, otherwise the position of its highest set
    /// bit plus one, so that `2^(bit_len − 1) ≤ self < 2^bit_len`.
    pub(crate) fn bit_len(&self) -> u64 {
        match self.limbs.last() {
            None => 0,
            Some(top) => {
                let below = (self.limbs.len() as u64 - 1) * LIMB_BITS;
                below + (LIMB_BITS - u64::from(top.leading_zeros()))
            }
        }
    }

    /// The integer as a `u128`, `None` when it has more than 128 bits.
    pub(crate) fn to_u128(&self) -> Option<u128> {
        match self.limbs.as_slice() {
            [] => Some(0),
            [l] => Some(u128::from(*l)),
            [l, h] => Some(u128::from(*l) | (u128::from(*h) << LIMB_BITS)),
            _ => None,
        }
    }

    /// `self + other`, exact. Cost: one pass over the longer operand.
    pub(crate) fn add(&self, other: &Wide) -> Wide {
        let (long, short) = if self.limbs.len() >= other.limbs.len() {
            (self, other)
        } else {
            (other, self)
        };
        let mut out = Vec::with_capacity(long.limbs.len() + 1);
        let mut carry = 0u64;
        for (i, &a) in long.limbs.iter().enumerate() {
            let b = short.limbs.get(i).copied().unwrap_or(0);
            // At most 2 (2^64 − 1) + 1: it fits 128 bits.
            let sum = u128::from(a) + u128::from(b) + u128::from(carry);
            out.push(low(sum));
            carry = high(sum);
        }
        out.push(carry);
        Wide::from_limbs(out)
    }

    /// `self − other`, exact; `None` when `other` is greater than `self`, since the type holds
    /// no negative value. Cost: one pass over `self`.
    pub(crate) fn checked_sub(&self, other: &Wide) -> Option<Wide> {
        if *self < *other {
            return None;
        }
        let mut out = Vec::with_capacity(self.limbs.len());
        let mut borrow = 0u64;
        for (i, &a) in self.limbs.iter().enumerate() {
            let b = other.limbs.get(i).copied().unwrap_or(0);
            let (d, b_out) = sub_limb(a, b, borrow);
            out.push(d);
            borrow = b_out;
        }
        // `self ≥ other`, so the last borrow is 0.
        Some(Wide::from_limbs(out))
    }

    /// `self × other`, exact. Schoolbook multiplication: the cost is the product of the two
    /// numbers of limbs.
    pub(crate) fn mul(&self, other: &Wide) -> Wide {
        if self.is_zero() || other.is_zero() {
            return Wide::zero();
        }
        let width = other.limbs.len();
        let mut out = vec![0u64; self.limbs.len() + width];
        for (i, &a) in self.limbs.iter().enumerate() {
            let mut carry = 0u64;
            for (j, &b) in other.limbs.iter().enumerate() {
                // At most (2^64 − 1)^2 + 2 (2^64 − 1) = 2^128 − 1: it fits 128 bits.
                let t = u128::from(a) * u128::from(b) + u128::from(out[i + j]) + u128::from(carry);
                out[i + j] = low(t);
                carry = high(t);
            }
            out[i + width] = carry;
        }
        Wide::from_limbs(out)
    }

    /// `self × 2^bits`, exact.
    pub(crate) fn shl(&self, bits: u64) -> Wide {
        if self.is_zero() {
            return Wide::zero();
        }
        // The count of whole limbs indexes memory: a shift that does not fit `usize` could not
        // be held at all.
        let whole = usize::try_from(bits / LIMB_BITS).unwrap_or(usize::MAX);
        let part = bits % LIMB_BITS;
        let mut out = vec![0u64; whole];
        if part == 0 {
            out.extend_from_slice(&self.limbs);
        } else {
            let mut carry = 0u64;
            for &l in &self.limbs {
                out.push((l << part) | carry);
                carry = l >> (LIMB_BITS - part);
            }
            out.push(carry);
        }
        Wide::from_limbs(out)
    }

    /// `floor(self / 2^bits)`, exact.
    pub(crate) fn shr(&self, bits: u64) -> Wide {
        let whole = usize::try_from(bits / LIMB_BITS).unwrap_or(usize::MAX);
        let part = bits % LIMB_BITS;
        let Some(kept) = self.limbs.get(whole..) else {
            return Wide::zero();
        };
        if part == 0 {
            return Wide::from_limbs(kept.to_vec());
        }
        let mut out = Vec::with_capacity(kept.len());
        for (i, &l) in kept.iter().enumerate() {
            let above = kept.get(i + 1).copied().unwrap_or(0);
            out.push((l >> part) | (above << (LIMB_BITS - part)));
        }
        Wide::from_limbs(out)
    }

    /// Quotient and remainder of the division by one limb. `divisor` is not zero.
    fn div_rem_limb(&self, divisor: u64) -> (Wide, u64) {
        let mut out = vec![0u64; self.limbs.len()];
        let mut rem = 0u64;
        for (i, &l) in self.limbs.iter().enumerate().rev() {
            // `rem < divisor`, so the quotient of this step fits one limb.
            let cur = (u128::from(rem) << LIMB_BITS) | u128::from(l);
            out[i] = low(cur / u128::from(divisor));
            rem = low(cur % u128::from(divisor));
        }
        (Wide::from_limbs(out), rem)
    }

    /// Quotient and remainder: `self = q × divisor + r` with `0 ≤ r < divisor`, exact. `None`
    /// when `divisor` is zero.
    ///
    /// Long division in base 2^64 (Knuth, The Art of Computer Programming, volume 2, section
    /// 4.3.1, algorithm D). The cost is the number of limbs of the quotient times the number
    /// of limbs of the divisor. Each quotient limb is estimated from the top limbs, corrected
    /// at most twice (step D3) and once more after the subtraction (step D6): the number of
    /// steps is fixed by the sizes of the operands. One correction in D3 is enough for the
    /// result, since D6 removes an excess of one; the second saves most of the additions of
    /// D6.
    pub(crate) fn div_rem(&self, divisor: &Wide) -> Option<(Wide, Wide)> {
        let (&v_top_raw, n) = (divisor.limbs.last()?, divisor.limbs.len());
        if *self < *divisor {
            return Some((Wide::zero(), self.clone()));
        }
        if n == 1 {
            let (q, r) = self.div_rem_limb(v_top_raw);
            return Some((q, Wide::from_u64(r)));
        }
        // D1: shift both so that the top limb of the divisor has its high bit set.
        let shift = u64::from(v_top_raw.leading_zeros());
        let v = divisor.shl(shift).limbs;
        let mut u = self.shl(shift).limbs;
        u.resize(self.limbs.len() + 1, 0);
        let (v_top, v_next) = (v[n - 1], v[n - 2]);
        let steps = u.len() - n;
        let mut q = vec![0u64; steps];
        for j in (0..steps).rev() {
            // D3: estimate the quotient limb from the two top limbs of the remainder.
            let top = (u128::from(u[j + n]) << LIMB_BITS) | u128::from(u[j + n - 1]);
            let mut q_hat = if u[j + n] >= v_top {
                u128::from(u64::MAX)
            } else {
                top / u128::from(v_top)
            };
            let mut r_hat = top - q_hat * u128::from(v_top);
            for _ in 0..2 {
                if high(r_hat) != 0
                    || q_hat * u128::from(v_next)
                        <= ((r_hat << LIMB_BITS) | u128::from(u[j + n - 2]))
                {
                    break;
                }
                q_hat -= 1;
                r_hat += u128::from(v_top);
            }
            let mut q_limb = low(q_hat);
            // D4: subtract q_hat × divisor from the remainder.
            let (mut carry, mut borrow) = (0u64, 0u64);
            for (i, &v_limb) in v.iter().enumerate() {
                let p = u128::from(q_limb) * u128::from(v_limb) + u128::from(carry);
                carry = high(p);
                let (d, b_out) = sub_limb(u[j + i], low(p), borrow);
                u[j + i] = d;
                borrow = b_out;
            }
            let (d, b_out) = sub_limb(u[j + n], carry, borrow);
            u[j + n] = d;
            // D6: the estimate was one too large; add the divisor back.
            if b_out != 0 {
                q_limb = q_limb.wrapping_sub(1);
                let mut carry = 0u64;
                for (i, &v_limb) in v.iter().enumerate() {
                    let sum = u128::from(u[j + i]) + u128::from(v_limb) + u128::from(carry);
                    u[j + i] = low(sum);
                    carry = high(sum);
                }
                u[j + n] = u[j + n].wrapping_add(carry);
            }
            q[j] = q_limb;
        }
        // D8: the remainder is the low limbs, shifted back.
        u.truncate(n);
        Some((Wide::from_limbs(q), Wide::from_limbs(u).shr(shift)))
    }

    /// `self^n`, exact (`0^0` is 1). Binary powering from the top bit of `n` down: one squaring
    /// a bit of `n` and one multiplication a set bit, so the number of steps is fixed by `n`.
    /// The result has `n` times the bits of `self`: the cost grows with the square of that
    /// length.
    pub(crate) fn pow(&self, n: u32) -> Wide {
        let mut out = Wide::from_u64(1);
        for bit in (0..u32::BITS - n.leading_zeros()).rev() {
            out = out.mul(&out);
            if (n >> bit) & 1 == 1 {
                out = out.mul(self);
            }
        }
        out
    }

    /// Sign, absolute value of the mantissa and scale of a `Decimal`: the value is
    /// `± mantissa / 10^scale`. Zero is never negative.
    pub(crate) fn from_decimal(value: Decimal) -> (bool, Wide, u32) {
        let mantissa = value.mantissa();
        (
            mantissa < 0,
            Wide::from_u128(mantissa.unsigned_abs()),
            value.scale(),
        )
    }

    /// The `Decimal` `± self / 10^scale`, with exactly that scale. `None` when the integer
    /// does not fit the 96 bits of a mantissa or the scale exceeds 28.
    pub(crate) fn to_decimal(&self, negative: bool, scale: u32) -> Option<Decimal> {
        let magnitude = i128::try_from(self.to_u128()?).ok()?;
        let mantissa = if negative { -magnitude } else { magnitude };
        Decimal::try_from_i128_with_scale(mantissa, scale).ok()
    }
}

impl Ord for Wide {
    /// Order of the values: a longer integer is greater, equal lengths compare from the top
    /// limb down.
    fn cmp(&self, other: &Self) -> Ordering {
        self.limbs
            .len()
            .cmp(&other.limbs.len())
            .then_with(|| self.limbs.iter().rev().cmp(other.limbs.iter().rev()))
    }
}

impl PartialOrd for Wide {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// `10^n`, exact.
fn pow10(n: u32) -> Wide {
    match 10u128.checked_pow(n) {
        Some(power) => Wide::from_u128(power),
        None => Wide::from_u64(10).pow(n),
    }
}

// ---------------------------------------------------------------- rational values

/// The largest mantissa of a `Decimal`: 2^96 − 1.
const MAX_MANTISSA: u128 = (1 << 96) - 1;

/// The largest scale of a `Decimal`: 28 decimal places.
const MAX_SCALE: u32 = 28;

/// The convention of the one rounding, as a method states it in `explain.conventions`
/// (SPEC-0015 decision D12).
pub(crate) const ROUNDING_CONVENTION: &str = "each result is computed exactly and rounded once \
     to a decimal (at most 28 decimal places, 96-bit mantissa), a tie to the even last digit";

/// An exact rational number, `± numerator / denominator`.
///
/// The intermediate value of a building block of class 1 (ADR 0019 P1): `1 + r/m`, a product
/// of period bases, an integer power, an amount divided by a factor. Sums, differences,
/// products, quotients and integer powers are exact, whatever their size, so the order of the
/// operations does not matter and one quantity has one value. The fraction is not reduced:
/// a reduction would cost more than the operations it saves. The denominator is never zero
/// and zero is never negative.
///
/// Cost. The numerator and the denominator of `x^n` have `n` times the bits of those of
/// `x`, and a multiplication costs the product of the two lengths: a power at 10,000 periods
/// of a rate of 28 decimal places holds about 930,000 bits. The cost measured is in
/// `specs/0015-tvm-rates-precision/golden-impact.md`.
#[derive(Debug, Clone)]
pub(crate) struct Exact {
    negative: bool,
    numerator: Wide,
    denominator: Wide,
}

/// The result of the one rounding of an exact value to a `Decimal` ([`Exact::round`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rounded {
    /// The decimal nearest to the exact value, without trailing zeros.
    Value(Decimal),
    /// The exact value is not zero and is nearer to zero than to any other decimal: at most
    /// half of 10^-28 in absolute value. The decimal value is 0, its limit (SPEC-0015 R7).
    BelowPrecision,
    /// No decimal holds the value: rounded to a whole number it exceeds 2^96 − 1, about
    /// 7.9 × 10^28 (SPEC-0015 R13).
    BeyondRange,
}

impl Rounded {
    /// The decimal value: 0 below the precision, none beyond the range.
    pub(crate) fn value(self) -> Option<Decimal> {
        match self {
            Rounded::Value(value) => Some(value),
            Rounded::BelowPrecision => Some(Decimal::ZERO),
            Rounded::BeyondRange => None,
        }
    }
}

impl Exact {
    fn new(negative: bool, numerator: Wide, denominator: Wide) -> Self {
        Self {
            negative: negative && !numerator.is_zero(),
            numerator,
            denominator,
        }
    }

    /// The exact value of a decimal: its mantissa over a power of ten.
    pub(crate) fn of(value: Decimal) -> Self {
        // Trailing zeros carry no value and would lengthen every later product.
        let (negative, mantissa, scale) = Wide::from_decimal(value.normalize());
        Self::new(negative, mantissa, pow10(scale))
    }

    /// The number 1.
    pub(crate) fn one() -> Self {
        Self::new(false, Wide::from_u64(1), Wide::from_u64(1))
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.numerator.is_zero()
    }

    /// Whether the value is below zero.
    pub(crate) fn is_negative(&self) -> bool {
        self.negative
    }

    /// `−self`, exact.
    pub(crate) fn neg(&self) -> Self {
        Self::new(
            !self.negative,
            self.numerator.clone(),
            self.denominator.clone(),
        )
    }

    /// The two numerators over the common denominator `self.denominator × other.denominator`,
    /// or over the shared denominator when the two are equal.
    fn aligned(&self, other: &Self) -> (Wide, Wide, Wide) {
        if self.denominator == other.denominator {
            (
                self.numerator.clone(),
                other.numerator.clone(),
                self.denominator.clone(),
            )
        } else {
            (
                self.numerator.mul(&other.denominator),
                other.numerator.mul(&self.denominator),
                self.denominator.mul(&other.denominator),
            )
        }
    }

    /// `self + other`, exact.
    pub(crate) fn add(&self, other: &Self) -> Self {
        let (a, b, denominator) = self.aligned(other);
        if self.negative == other.negative {
            return Self::new(self.negative, a.add(&b), denominator);
        }
        // Opposite signs: the difference of the magnitudes, with the sign of the greater.
        match a.checked_sub(&b) {
            Some(difference) => Self::new(self.negative, difference, denominator),
            None => Self::new(
                other.negative,
                b.checked_sub(&a).unwrap_or_default(),
                denominator,
            ),
        }
    }

    /// `self − other`, exact.
    pub(crate) fn sub(&self, other: &Self) -> Self {
        self.add(&other.neg())
    }

    /// `self × other`, exact.
    pub(crate) fn mul(&self, other: &Self) -> Self {
        Self::new(
            self.negative != other.negative,
            self.numerator.mul(&other.numerator),
            self.denominator.mul(&other.denominator),
        )
    }

    /// `self / other`, exact; `None` when `other` is zero.
    pub(crate) fn div(&self, other: &Self) -> Option<Self> {
        if other.is_zero() {
            return None;
        }
        Some(Self::new(
            self.negative != other.negative,
            self.numerator.mul(&other.denominator),
            self.denominator.mul(&other.numerator),
        ))
    }

    /// `self^n`, exact (`x^0` is 1, also for `x = 0`). See [`Wide::pow`] for the cost.
    pub(crate) fn powi(&self, n: u32) -> Self {
        Self::new(
            self.negative && n % 2 == 1,
            self.numerator.pow(n),
            self.denominator.pow(n),
        )
    }

    /// The order of the two values, decided on integers: exact.
    pub(crate) fn compare(&self, other: &Self) -> Ordering {
        let (a, b, _) = self.aligned(other);
        match (self.negative, other.negative) {
            (false, false) => a.cmp(&b),
            (true, true) => b.cmp(&a),
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
        }
    }

    /// The one rounding (SPEC-0015 decision D12): the only place where a value of class 1
    /// becomes a `Decimal`.
    ///
    /// Guarantee: the returned decimal is the correctly rounded value. Among the decimals
    /// of at most 28 decimal places whose mantissa fits 96 bits, it is the one nearest to the
    /// exact value, with as many decimal places as fit; the error is at most half a unit of
    /// the last representable digit. The decision is taken on the exact remainder of an
    /// integer division, so no earlier rounding enters it.
    ///
    /// Tie rule: half to even. When the exact value lies exactly halfway between two
    /// decimals, the one whose last digit is even is returned. It is the rule of the division
    /// of `Decimal`, read from `rust_decimal` 1.43.0, `src/ops/div.rs`: when no further digit
    /// fits, the quotient is rounded up if twice the remainder exceeds the divisor, or equals
    /// it while the quotient is odd (lines 398 to 408 for a divisor of 32 bits, 483 to 494
    /// for 64 bits, 569 to 590 for 96 bits); a quotient that overflows 96 bits by its last
    /// digit drops that digit by the same rule, with a sticky remainder
    /// (`unscale_from_overflow`, line 684). A quotient that `Decimal` returns exact or
    /// correctly rounded today is therefore returned unchanged
    /// (`t8b_wide_division_equals_the_division_of_decimal_on_a_seeded_sample`).
    ///
    /// The result has one representation: no trailing zero, and zero has no sign.
    pub(crate) fn round(&self) -> Rounded {
        round_ratio(self.negative, &self.numerator, &self.denominator)
    }
}

/// `value` rounded half to even to an integer, given `floor(value)` and the order of the
/// part of `value` below it against one half.
fn nearest_even(floor: Wide, part_against_half: Ordering) -> Wide {
    let up = match part_against_half {
        Ordering::Greater => true,
        Ordering::Less => false,
        // The tie: to the even last digit.
        Ordering::Equal => floor.is_odd(),
    };
    if up {
        floor.add(&Wide::from_u64(1))
    } else {
        floor
    }
}

/// The one rounding of `± value`, for a value above zero that is given by `mantissa_at`:
/// `mantissa_at(k)` is `value × 10^(28 − k)` rounded half to even to an integer, decided
/// exactly, or `None` when it cannot be formed.
///
/// The result keeps 28 − k decimal places, for the smallest k at which the rounded mantissa
/// fits 96 bits: as many places as fit. A mantissa of d decimal digits at k = 0 needs
/// k ≥ d − 29, and d is at least floor((bits − 1) × 1233 / 4096) + 1, since 1233 / 4096 is
/// below log10(2). The search starts there and tries at most 29 values of k.
fn round_at_the_last_digit(negative: bool, mantissa_at: impl Fn(u32) -> Option<Wide>) -> Rounded {
    let Some(at_28_places) = mantissa_at(0) else {
        return Rounded::BeyondRange;
    };
    let digits_at_least = at_28_places.bit_len().saturating_sub(1) * 1233 / 4096 + 1;
    let first = u32::try_from(digits_at_least.saturating_sub(29)).unwrap_or(u32::MAX);
    for dropped_digits in first..=MAX_SCALE {
        let mantissa = if dropped_digits == 0 {
            Some(at_28_places.clone())
        } else {
            mantissa_at(dropped_digits)
        };
        let Some(mantissa) = mantissa else {
            return Rounded::BeyondRange;
        };
        if mantissa.to_u128().is_some_and(|m| m <= MAX_MANTISSA) {
            if mantissa.is_zero() {
                return Rounded::BelowPrecision;
            }
            return match mantissa.to_decimal(negative, MAX_SCALE - dropped_digits) {
                Some(value) => Rounded::Value(value.normalize()),
                None => Rounded::BeyondRange,
            };
        }
    }
    Rounded::BeyondRange
}

/// [`Exact::round`] on `± numerator / denominator`, the denominator not zero.
fn round_ratio(negative: bool, numerator: &Wide, denominator: &Wide) -> Rounded {
    if numerator.is_zero() {
        return Rounded::Value(Decimal::ZERO);
    }
    // With `a` and `b` the bit lengths, numerator ≥ 2^(a − 1) and denominator < 2^b: the
    // value exceeds 2^(a − 1 − b). From 2^96 up no decimal holds it, and the long quotient
    // need not be computed.
    if numerator.bit_len() >= denominator.bit_len() + 97 {
        return Rounded::BeyondRange;
    }
    // floor(value × 10^28) and the exact remainder of that division.
    let Some((quotient, remainder)) = numerator.mul(&pow10(MAX_SCALE)).div_rem(denominator) else {
        // A zero denominator is not constructed; no decimal would hold such a value.
        return Rounded::BeyondRange;
    };
    round_at_the_last_digit(negative, |dropped_digits| {
        if dropped_digits == 0 {
            // Nothing is dropped: the part below the last digit is remainder / denominator.
            let order = remainder.shl(1).cmp(denominator);
            return Some(nearest_even(quotient.clone(), order));
        }
        let (kept, dropped) = quotient.div_rem(&pow10(dropped_digits))?;
        // The part below the last kept digit is (dropped + remainder / denominator) over
        // 10^k, with remainder / denominator below 1: it is compared with one half.
        let half = Wide::from_u64(5).mul(&pow10(dropped_digits - 1));
        let order = match dropped.cmp(&half) {
            Ordering::Equal if !remainder.is_zero() => Ordering::Greater,
            order => order,
        };
        Some(nearest_even(kept, order))
    })
}

// ---------------------------------------------------------------- square root

impl Wide {
    /// `floor(√self)`, exact: the integer `s` with `s² ≤ self < (s + 1)²`.
    ///
    /// Newton's iteration on integers, `x ← floor((x + floor(self / x)) / 2)`, from
    /// `x₀ = 2^ceil(L / 2)`, with `L` the bit length of `self`, for a number of steps fixed by
    /// `L`, then one correction. Why the count is enough, with `r = √self` and `s = floor(r)`:
    /// `r ≤ x₀ ≤ 2 r`; every later iterate is at least `s`; while an iterate is above `r` its
    /// error `e = x − r` becomes at most `e² / (2 r)`, so after `K` steps it is at most
    /// `r / 2^(2^K − 1)`, below 1 once `2^K − 1 ≥ L / 2`; and an iterate equal to `s` or
    /// `s + 1` is followed by `s` or `s + 1`. After `K` steps the iterate is therefore `s` or
    /// `s + 1`, and the correction subtracts 1 when its square exceeds `self`. No step
    /// depends on a test of convergence.
    pub(crate) fn isqrt(&self) -> Wide {
        if self.is_zero() {
            return Wide::zero();
        }
        let bits = self.bit_len();
        let mut x = Wide::from_u64(1).shl(bits.div_ceil(2));
        // The smallest K with 2^K > L / 2 + 1 (integer division), hence 2^K − 1 ≥ L / 2.
        let steps = u64::BITS - (bits / 2 + 1).leading_zeros();
        for _ in 0..steps {
            // Every iterate is at least s ≥ 1: the division has a result.
            let Some((quotient, _)) = self.div_rem(&x) else {
                return Wide::zero();
            };
            x = x.add(&quotient).shr(1);
        }
        if x.mul(&x) > *self {
            x = x.checked_sub(&Wide::from_u64(1)).unwrap_or_default();
        }
        x
    }
}

/// The square root of an exact value, with a sign: `± √radicand`, the radicand not negative.
///
/// The intermediate value of a building block of class 2 (ADR 0019 P1): the half period of
/// mid-period timing, alone or with factors of class 1. A factor is taken under the root
/// exactly (`f × √x = ± √(f² x)`), so the value stays the root of one exact rational and is
/// rounded once.
#[derive(Debug, Clone)]
pub(crate) struct Root {
    negative: bool,
    radicand: Exact,
}

impl Exact {
    /// The square root of the value; `None` when the value is below zero.
    pub(crate) fn sqrt(&self) -> Option<Root> {
        if self.negative {
            return None;
        }
        Some(Root {
            negative: false,
            radicand: self.clone(),
        })
    }
}

impl Root {
    /// `self × factor`, exact: the factor squared goes under the root and its sign in front.
    pub(crate) fn mul(&self, factor: &Exact) -> Root {
        // The sign of a root of zero is never read: its rounding is zero.
        Root {
            negative: self.negative != factor.negative,
            radicand: self.radicand.mul(&factor.mul(factor)),
        }
    }

    /// `1 / self`, exact (`1 / √x = √(1 / x)`); `None` when the root is zero.
    pub(crate) fn recip(&self) -> Option<Root> {
        Some(Root {
            negative: self.negative,
            radicand: Exact::one().div(&self.radicand)?,
        })
    }

    /// The one rounding of a root: the same result as [`Exact::round`] would give for the
    /// real value, with the same tie rule.
    ///
    /// Guarantee: the correctly rounded value, at most half a unit of the last representable
    /// digit away. For each scale tried, with `X = radicand × 10^(2 scale)` and
    /// `q = floor(√X)`, an integer square root, the root lies above `q + 1/2` exactly when
    /// `4 X > (2 q + 1)²`: a comparison of integers, so no approximation of the root enters
    /// the decision. Equality is a tie (the radicand is the square of a number that ends in
    /// one half of a unit) and goes to the even digit.
    pub(crate) fn round(&self) -> Rounded {
        let (numerator, denominator) = (&self.radicand.numerator, &self.radicand.denominator);
        if numerator.is_zero() {
            return Rounded::Value(Decimal::ZERO);
        }
        // The radicand exceeds 2^(a − 1 − b), with `a` and `b` the bit lengths: from 2^192 up
        // the root is at least 2^96 and no decimal holds it.
        if numerator.bit_len() >= denominator.bit_len() + 193 {
            return Rounded::BeyondRange;
        }
        let one = Wide::from_u64(1);
        round_at_the_last_digit(self.negative, |dropped_digits| {
            let scale = MAX_SCALE - dropped_digits;
            // X = scaled / denominator.
            let scaled = numerator.mul(&pow10(2 * scale));
            let (floor, _) = scaled.div_rem(denominator)?;
            let q = floor.isqrt();
            // 4 X against (2 q + 1)², both multiplied by the denominator.
            let odd = q.shl(1).add(&one);
            let order = scaled.shl(2).cmp(&odd.mul(&odd).mul(denominator));
            Some(nearest_even(q, order))
        })
    }
}

// ---------------------------------------------------------------- series

/// Stub of the test commit of task T8d: the names the tests compile against. No series is
/// implemented yet, so every test of `tests/wide.rs` on a series fails.
pub(crate) const WORKING_BITS: u64 = 0;
pub(crate) const LN_TERMS: u32 = 0;
pub(crate) const EXP_TERMS: u32 = 0;
pub(crate) const LN2_MANTISSA: [u64; 4] = [0; 4];
pub(crate) const SERIES_CONVENTION: &str = "";

pub(crate) fn arithmetic() -> String {
    String::new()
}

#[derive(Debug, Clone)]
pub(crate) struct Series {
    value: Exact,
}

impl Series {
    pub(crate) fn of(value: &Exact) -> Self {
        Self {
            value: value.clone(),
        }
    }

    pub(crate) fn to_exact(&self) -> Exact {
        Exact::one()
    }

    pub(crate) fn neg(&self) -> Self {
        self.clone()
    }

    pub(crate) fn add(&self, _other: &Self) -> Self {
        self.clone()
    }

    pub(crate) fn sub(&self, _other: &Self) -> Self {
        self.clone()
    }

    pub(crate) fn mul(&self, _other: &Self) -> Self {
        self.clone()
    }

    pub(crate) fn div(&self, _other: &Self) -> Option<Self> {
        Some(self.clone())
    }

    pub(crate) fn round(&self) -> Rounded {
        self.value.neg().round()
    }
}

pub(crate) fn ln(x: &Exact) -> Option<Series> {
    Some(Series::of(x))
}

pub(crate) fn exp(x: &Series) -> Series {
    x.clone()
}

pub(crate) fn pow(base: &Exact, _exponent: &Exact) -> Option<Series> {
    Some(Series::of(base))
}
