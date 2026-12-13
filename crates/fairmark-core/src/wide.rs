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

/// An exact rational number.
///
/// Stub of the test commit of task T8b: the type and the signatures the tests compile against.
/// No operation is implemented yet, so every test of `tests/wide.rs` on a result fails.
#[derive(Debug, Clone)]
pub(crate) struct Exact {
    negative: bool,
    numerator: Wide,
    denominator: Wide,
}

/// The result of the one rounding of an exact value to a `Decimal`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rounded {
    Value(Decimal),
    BelowPrecision,
    BeyondRange,
}

impl Rounded {
    pub(crate) fn value(self) -> Option<Decimal> {
        None
    }
}

impl Exact {
    pub(crate) fn of(_value: Decimal) -> Self {
        Self::one()
    }

    pub(crate) fn one() -> Self {
        Self {
            negative: false,
            numerator: Wide::zero(),
            denominator: Wide::zero(),
        }
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.numerator.is_zero() && !self.denominator.is_zero()
    }

    pub(crate) fn is_negative(&self) -> bool {
        self.negative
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

    pub(crate) fn powi(&self, _n: u32) -> Self {
        self.clone()
    }

    pub(crate) fn compare(&self, _other: &Self) -> Ordering {
        Ordering::Equal
    }

    pub(crate) fn round(&self) -> Rounded {
        Rounded::BeyondRange
    }
}
