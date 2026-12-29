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

/// The 128-bit integer `high × 2^64 + low` of two limbs.
fn join(high: u64, low: u64) -> u128 {
    (u128::from(high) << LIMB_BITS) + u128::from(low)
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
            [l, h] => Some(join(*h, *l)),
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
        // A zero operand needs no shortcut: it has no limb, so no product is formed and the
        // result is zero.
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
            return Wide::default();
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
            return Wide::default();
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

    /// `self mod 2^bits`: the bits below position `bits`.
    fn low_bits(&self, bits: u64) -> Wide {
        let whole = usize::try_from(bits / LIMB_BITS).unwrap_or(usize::MAX);
        let part = bits % LIMB_BITS;
        let Some(kept) = self.limbs.get(..whole) else {
            return self.clone();
        };
        let mut out = kept.to_vec();
        if part != 0 {
            if let Some(&l) = self.limbs.get(whole) {
                out.push(l & ((1u64 << part) - 1));
            }
        }
        Wide::from_limbs(out)
    }

    /// Quotient and remainder of the division by one limb. `divisor` is not zero.
    fn div_rem_limb(&self, divisor: u64) -> (Wide, u64) {
        let mut out = vec![0u64; self.limbs.len()];
        let mut rem = 0u64;
        for (i, &l) in self.limbs.iter().enumerate().rev() {
            // `rem < divisor`, so the quotient of this step fits one limb.
            let cur = join(rem, l);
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
            return Some((Wide::default(), self.clone()));
        }
        if n == 1 {
            let (q, r) = self.div_rem_limb(v_top_raw);
            return Some((q, Wide::from_u64(r)));
        }
        if v_top_raw.is_power_of_two() && divisor.limbs[..n - 1].iter().all(|&l| l == 0) {
            // A power of two, the denominator of every fixed-width value: the quotient is
            // a shift and the remainder the bits below it. The result is the one of the
            // long division.
            let bits = divisor.bit_len() - 1;
            return Some((self.shr(bits), self.low_bits(bits)));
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
            let top = join(u[j + n], u[j + n - 1]);
            let mut q_hat = if u[j + n] >= v_top {
                u128::from(u64::MAX)
            } else {
                top / u128::from(v_top)
            };
            let mut r_hat = top - q_hat * u128::from(v_top);
            for _ in 0..2 {
                // Reached only when `r_hat` fits one limb, so `low(r_hat)` is all of it.
                if high(r_hat) != 0 || q_hat * u128::from(v_next) <= join(low(r_hat), u[j + n - 2])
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

/// `units` × 10^-places, with its sign, as canonical decimal text: no trailing zero, no sign
/// for zero, never an exponent.
fn units_text(mut units: Wide, places: u32, negative: bool) -> String {
    // The decimal digits, 19 at a time.
    const CHUNK: u64 = 10_000_000_000_000_000_000;
    let mut chunks = Vec::new();
    while !units.is_zero() {
        let (rest, chunk) = units.div_rem_limb(CHUNK);
        chunks.push(chunk);
        units = rest;
    }
    let mut digits = String::new();
    for (k, chunk) in chunks.iter().rev().enumerate() {
        if k == 0 {
            digits.push_str(&chunk.to_string());
        } else {
            digits.push_str(&format!("{chunk:019}"));
        }
    }
    let places = places as usize;
    if digits.len() <= places {
        digits = format!("{digits:0>width$}", width = places + 1);
    }
    let (whole, fraction) = digits.split_at(digits.len() - places);
    let fraction = fraction.trim_end_matches('0');
    let unsigned = if fraction.is_empty() {
        whole.to_owned()
    } else {
        format!("{whole}.{fraction}")
    };
    if negative && unsigned != "0" {
        format!("-{unsigned}")
    } else {
        unsigned
    }
}

/// The largest mantissa of a `Decimal`: 2^96 − 1.
const MAX_MANTISSA: u128 = (1 << 96) - 1;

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

/// Two exact values are equal when they are the same number, whatever their representation.
impl PartialEq for Exact {
    fn eq(&self, other: &Self) -> bool {
        self.compare(other) == Ordering::Equal
    }
}

/// An exact sum of decimals kept as it grows, one term at a time, each with its sign: the
/// integer of the sum at one scale, so that adding a term costs one pass over a few limbs and
/// the sum is never rounded ([`Exact::sum`]; the outstanding balance of a loan, SPEC-0009 R35).
/// The value is read with [`RunningSum::exact`] and rounded once by [`Exact::round`].
#[derive(Debug, Clone)]
pub(crate) struct RunningSum {
    scale: u32,
    positive: Wide,
    negative: Wide,
}

impl RunningSum {
    /// An empty sum (zero) whose terms have at most `scale` decimal places; a term with more
    /// places is not exact at it ([`RunningSum::add`]).
    pub(crate) fn at_scale(scale: u32) -> Self {
        Self {
            scale,
            positive: Wide::default(),
            negative: Wide::default(),
        }
    }

    /// An empty sum for any decimal: at the largest scale of a decimal, 28.
    pub(crate) fn new() -> Self {
        Self::at_scale(Decimal::MAX_SCALE)
    }

    /// Adds `term` exactly. Its scale is at most the scale of the sum (any decimal for
    /// [`RunningSum::new`]).
    pub(crate) fn add(&mut self, term: Decimal) {
        let (is_negative, mantissa, own) = Wide::from_decimal(term);
        debug_assert!(
            own <= self.scale,
            "a term of scale {own} added to a sum of scale {}",
            self.scale
        );
        let aligned = mantissa.mul(&pow10(self.scale.saturating_sub(own)));
        if is_negative {
            self.negative = self.negative.add(&aligned);
        } else {
            self.positive = self.positive.add(&aligned);
        }
    }

    /// The exact value of the sum.
    pub(crate) fn exact(&self) -> Exact {
        match self.positive.checked_sub(&self.negative) {
            Some(difference) => Exact::new(false, difference, pow10(self.scale)),
            None => Exact::new(
                true,
                self.negative
                    .checked_sub(&self.positive)
                    .unwrap_or_default(),
                pow10(self.scale),
            ),
        }
    }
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

    /// The exact sum of decimals, each with its sign: the one implementation of a total shown
    /// line by line (the totals rule, SPEC-0001 Decision 34; SPEC-0007 R17). Rounded once by
    /// [`Exact::round`], it gives the digits a reader gets by adding the lines exactly and
    /// rounding once.
    ///
    /// Every term is brought to the largest scale among them, at most 28, so the denominator is
    /// one power of ten whatever the number of terms: the cost is one pass over the terms, with
    /// integers of a few limbs. A sum of no term is zero.
    pub(crate) fn sum(terms: impl IntoIterator<Item = Decimal>) -> Self {
        let terms: Vec<Decimal> = terms.into_iter().collect();
        let scale = terms.iter().map(|t| t.scale()).max().unwrap_or(0);
        let mut sum = RunningSum::at_scale(scale);
        for t in terms {
            sum.add(t);
        }
        sum.exact()
    }

    /// The number 0.
    pub(crate) fn zero() -> Self {
        Self::new(false, Wide::default(), Wide::from_u64(1))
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

    /// The value as a whole number, when it is one and fits an `i64`; `None` otherwise.
    /// Decided on the exact remainder of an integer division.
    pub(crate) fn to_whole(&self) -> Option<i64> {
        let (quotient, remainder) = self.numerator.div_rem(&self.denominator)?;
        if !remainder.is_zero() {
            return None;
        }
        let magnitude = i64::try_from(quotient.to_u128()?).ok()?;
        Some(if self.negative { -magnitude } else { magnitude })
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

    /// The value in the arithmetic `T`, for a value with at most 112 decimal places (a sum or
    /// a product of a few decimals): built from its whole number of units of 10^-(28 q), the
    /// fewest q from 2 to 4 that hold it, in limbs of 28 digits added from the top, so the fixed
    /// width forms it without a cancellation and keeps a tight bound, whatever cancellation
    /// produced the exact value. `None` for a value with more decimal places.
    pub(crate) fn in_arithmetic<T: Rational>(&self) -> Option<T> {
        const LIMB_DIGITS: u32 = 28;
        let (places, mut units) = (2..=4).find_map(|q| {
            let (units, remainder) = self
                .numerator
                .mul(&pow10(q * LIMB_DIGITS))
                .div_rem(&self.denominator)?;
            remainder.is_zero().then_some((q, units))
        })?;
        let limb = pow10(LIMB_DIGITS);
        let limb_value = T::of(Decimal::from_i128_with_scale(10_i128.pow(LIMB_DIGITS), 0));
        let mut limbs = Vec::new();
        while !units.is_zero() {
            let (rest, digits) = units.div_rem(&limb)?;
            // Below 10^28, so within 96 bits.
            let digits = i128::try_from(digits.to_u128()?).ok()?;
            limbs.push(Decimal::from_i128_with_scale(digits, 0));
            units = rest;
        }
        let mut value = T::of(Decimal::ZERO);
        for digits in limbs.iter().rev() {
            value = value.mul(&limb_value).add(&T::of(*digits));
        }
        for _ in 0..places {
            value = value.div(&limb_value)?;
        }
        Some(if self.negative {
            T::of(Decimal::ZERO).sub(&value)
        } else {
            value
        })
    }

    /// One unit of the decimal place `places`, 10^-places, exactly.
    pub(crate) fn unit_of_place(places: u32) -> Self {
        Self::new(false, Wide::from_u64(1), pow10(places))
    }

    /// The value rounded to `places` decimal places in one direction: up (towards +∞) or down
    /// (towards −∞), exactly. A directed bound stays a bound after this rounding.
    pub(crate) fn rounded_to(&self, places: u32, up: bool) -> Option<Self> {
        let (quotient, remainder) = self
            .numerator
            .mul(&pow10(places))
            .div_rem(&self.denominator)?;
        // A value that has no more places is kept as it is: its digits are not lengthened.
        if remainder.is_zero() {
            return Some(self.clone());
        }
        // The value is not exact at `places`: its magnitude grows by one unit when the direction
        // moves it away from zero, up for a positive value, down for a negative one.
        let away = up != self.negative;
        let magnitude = if away {
            quotient.add(&Wide::from_u64(1))
        } else {
            quotient
        };
        Some(Self::new(self.negative, magnitude, pow10(places)))
    }

    /// The exact value as canonical decimal text (ADR 0019 C1), with every digit, whatever
    /// its size: for a sum or a difference of decimals, which has at most 28 decimal places,
    /// the text is the number itself, also beyond the range of a decimal. A value with more
    /// decimal places than 28 (a quotient) is written to 28 places, rounded once, half to
    /// even. No trailing zero, no sign for zero, never an exponent.
    pub(crate) fn decimal_text(&self) -> String {
        // The whole number of units of 10^-28, rounded once when the value has more places.
        let scaled = self.numerator.mul(&pow10(Decimal::MAX_SCALE));
        let Some((quotient, remainder)) = scaled.div_rem(&self.denominator) else {
            return "0".to_owned();
        };
        let order = remainder.shl(1).cmp(&self.denominator);
        let units = nearest(quotient, order, Tie::HalfEven);
        units_text(units, Decimal::MAX_SCALE, self.negative)
    }

    /// The exact value as canonical decimal text with every digit, for a value with at most
    /// `places` decimal places (an end of an interval of `loans.number_of_instalments`); `None`
    /// for a value with more places. No trailing zero, no sign for zero, never an exponent.
    pub(crate) fn exact_text(&self, places: u32) -> Option<String> {
        let (units, remainder) = self
            .numerator
            .mul(&pow10(places))
            .div_rem(&self.denominator)?;
        remainder
            .is_zero()
            .then(|| units_text(units, places, self.negative))
    }

    /// The value rounded once to `places` decimal places, a tie decided by `tie`: a rounding
    /// that a method states as an input (the covenants of SPEC-0007), not the one rounding of
    /// a building block ([`Exact::round`]). The decision is taken on the exact remainder of an
    /// integer division, so no earlier rounding enters it.
    ///
    /// The result has `places` decimal places, less the trailing zeros dropped to fit the 96
    /// bits of a mantissa; zero has no sign. `None` when the rounded value does not fit a
    /// decimal (at most 28 decimal places, a mantissa of 96 bits).
    pub(crate) fn round_to(&self, places: u32, tie: Tie) -> Option<Decimal> {
        // floor(|value| × 10^places) and the exact remainder of that division.
        let (quotient, remainder) = self
            .numerator
            .mul(&pow10(places))
            .div_rem(&self.denominator)?;
        let order = remainder.shl(1).cmp(&self.denominator);
        let mut mantissa = nearest(quotient, order, tie);
        let mut scale = places;
        // Trailing zeros carry no value: they are dropped, lowering the scale, until the
        // mantissa fits. A rounded value that still does not fit exceeds the decimal range.
        let ten = Wide::from_u64(10);
        while mantissa.to_u128().is_none_or(|m| m > MAX_MANTISSA) && scale > 0 {
            let (kept, dropped) = mantissa.div_rem(&ten)?;
            if !dropped.is_zero() {
                return None;
            }
            mantissa = kept;
            scale -= 1;
        }
        if mantissa.to_u128().is_none_or(|m| m > MAX_MANTISSA) {
            return None;
        }
        mantissa.to_decimal(self.negative, scale)
    }
}

/// The rule that decides a tie, a value exactly halfway between two decimals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tie {
    /// To the decimal whose last digit is even: the rule of the building blocks
    /// ([`Exact::round`], SPEC-0015 decision D12).
    HalfEven,
    /// Away from zero: the commercial rounding a covenant may state (SPEC-0007).
    HalfUp,
}

/// `value` rounded to an integer, given `floor(value)` of its magnitude, the order of the part
/// of the magnitude below it against one half, and the rule of a tie. Ties go to the even
/// integer, or away from zero, by `tie`.
fn nearest(floor: Wide, part_against_half: Ordering, tie: Tie) -> Wide {
    let up = match part_against_half {
        Ordering::Greater => true,
        Ordering::Less => false,
        Ordering::Equal => match tie {
            Tie::HalfEven => floor.is_odd(),
            Tie::HalfUp => true,
        },
    };
    if up {
        floor.add(&Wide::from_u64(1))
    } else {
        floor
    }
}

/// `value` rounded half to even to an integer: [`nearest`] with the rule of the building
/// blocks.
fn nearest_even(floor: Wide, part_against_half: Ordering) -> Wide {
    nearest(floor, part_against_half, Tie::HalfEven)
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
    for dropped_digits in first..=Decimal::MAX_SCALE {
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
            return match mantissa.to_decimal(negative, Decimal::MAX_SCALE - dropped_digits) {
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
    let Some((quotient, remainder)) = numerator
        .mul(&pow10(Decimal::MAX_SCALE))
        .div_rem(denominator)
    else {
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
            return Wide::default();
        }
        let bits = self.bit_len();
        let mut x = Wide::from_u64(1).shl(bits.div_ceil(2));
        // The smallest K with 2^K > L / 2 + 1 (integer division), hence 2^K − 1 ≥ L / 2.
        let steps = u64::BITS - (bits / 2 + 1).leading_zeros();
        for _ in 0..steps {
            // Every iterate is at least s ≥ 1: the division has a result.
            let Some((quotient, _)) = self.div_rem(&x) else {
                return Wide::default();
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
            let scale = Decimal::MAX_SCALE - dropped_digits;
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

/// Working width of the series, in bits: every value of class 3 is held with a mantissa of
/// exactly this many bits (ADR 0019 P1). Reported in `meta.arithmetic`.
pub(crate) const WORKING_BITS: u64 = 256;

/// Number of terms of the series of the logarithm, fixed. Reported in `meta.arithmetic`.
pub(crate) const LN_TERMS: u32 = 60;

/// Number of terms of the series of the exponential after the first, fixed. Reported in
/// `meta.arithmetic`.
pub(crate) const EXP_TERMS: u32 = 50;

/// `floor(ln 2 × 2^256)`, least significant limb first: ln 2 with a relative error below
/// 2^-255. `tests/wide.rs` compares it with the value of the reference script.
pub(crate) const LN2_MANTISSA: [u64; 4] = [
    0x8a0d_175b_8baa_fa2b,
    0x40f3_4326_7298_b62d,
    0xc9e3_b398_03f2_f6af,
    0xb172_17f7_d1cf_79ab,
];

/// The exponential is evaluated for arguments below 2^32 in absolute value. From there on
/// the result is so far outside the decimal range that it is held as a marker (see [`exp`]).
const EXP_ARGUMENT_BITS: i64 = 32;

/// Binary exponent of the marker of [`exp`] for an argument of 2^32 or more.
const FAR_EXPONENT: i64 = 1 << 40;

/// A series value has an exact form only while its binary exponent is within this bound, so
/// that the form fits a few kilobytes.
const EXACT_EXPONENT_LIMIT: u64 = 1 << 16;

/// The convention of the series, as a method states it in `explain.conventions` where it
/// uses one.
pub(crate) fn series_convention() -> String {
    format!(
        "logarithms, exponentials and fractional powers are computed at {WORKING_BITS} bits \
         with {LN_TERMS} terms (logarithm) and {EXP_TERMS} terms (exponential), and are within \
         one unit of the last digit"
    )
}

/// The text of `meta.arithmetic`: the type of every value, the one rounding with its tie
/// rule, the working width and the numbers of terms of the series (constitution I and IX).
pub(crate) fn arithmetic() -> String {
    format!(
        "decimal, 96-bit mantissa (28-29 significant digits); wide building blocks: \
         {ROUNDING_CONVENTION}; {}",
        series_convention()
    )
}

/// A value of class 3 (ADR 0019 P1): `± mantissa × 2^exponent`, the mantissa zero or of
/// exactly [`WORKING_BITS`] bits.
///
/// The intermediate value of a logarithm, an exponential or a fractional power, and of what
/// is multiplied or divided with them before the one rounding. It is not exact. Each
/// operation below returns its exact result truncated towards zero to the working width:
/// with `u = 2^-254`, the returned value `v'` and the exact result `v` of the operation on
/// the operands as held satisfy `|v' − v| ≤ u |v|`. Only integer operations are used, so the
/// value is the same on every platform.
#[derive(Debug, Clone)]
pub(crate) struct Series {
    negative: bool,
    mantissa: Wide,
    exponent: i64,
}

/// A bit count as a signed exponent.
fn signed(bits: u64) -> i64 {
    i64::try_from(bits).unwrap_or(i64::MAX)
}

impl Series {
    pub(crate) fn zero() -> Self {
        Self {
            negative: false,
            mantissa: Wide::default(),
            exponent: 0,
        }
    }

    /// `± mantissa × 2^exponent` with the mantissa brought to the working width: shifted up
    /// exactly, or truncated towards zero, a relative error below 2^-255.
    fn normalized(negative: bool, mantissa: Wide, exponent: i64) -> Self {
        let bits = mantissa.bit_len();
        if bits == 0 {
            return Self::zero();
        }
        let (mantissa, exponent) = if bits > WORKING_BITS {
            let drop = bits - WORKING_BITS;
            (mantissa.shr(drop), exponent.saturating_add(signed(drop)))
        } else {
            let lift = WORKING_BITS - bits;
            (mantissa.shl(lift), exponent.saturating_sub(signed(lift)))
        };
        Self {
            negative,
            mantissa,
            exponent,
        }
    }

    /// A whole number, exact.
    fn integer(value: i64) -> Self {
        Self::normalized(value < 0, Wide::from_u64(value.unsigned_abs()), 0)
    }

    /// `± numerator / denominator` truncated once to the working width; `None` for a zero
    /// denominator.
    ///
    /// With `W` the working width, `b(x)` the bit length and `s = W + b(d) − b(n)`, the
    /// quotient `floor(n × 2^s / d)` lies in `[2^(W−1), 2^(W+1))`: `W` or `W + 1` bits, never
    /// fewer than `W`. [`Series::normalized`] then only shifts it down, and
    /// `floor(floor(x) / 2^j) = floor(x / 2^j)`, so the mantissa is `floor(v × 2^k)` for the
    /// exact value `v` at the `k` that gives `W` bits: one truncation, below `u`.
    fn from_ratio(negative: bool, numerator: &Wide, denominator: &Wide) -> Option<Self> {
        if numerator.is_zero() {
            return (!denominator.is_zero()).then(Self::zero);
        }
        let shift = signed(WORKING_BITS)
            .saturating_add(signed(denominator.bit_len()))
            .saturating_sub(signed(numerator.bit_len()));
        let (quotient, _) = if shift >= 0 {
            numerator.shl(shift.unsigned_abs()).div_rem(denominator)?
        } else {
            numerator.div_rem(&denominator.shl(shift.unsigned_abs()))?
        };
        Some(Self::normalized(negative, quotient, shift.saturating_neg()))
    }

    /// The value of an exact rational at the working width: a relative error of at most `u`,
    /// none when the value is a whole number of at most 256 bits times a power of two.
    pub(crate) fn of(value: &Exact) -> Self {
        Self::from_ratio(value.negative, &value.numerator, &value.denominator)
            .unwrap_or_else(Self::zero)
    }

    /// The value held, as an exact rational; `None` when its binary exponent is so large that
    /// the value is far outside the decimal range (beyond 2^65536 either way).
    pub(crate) fn to_exact(&self) -> Option<Exact> {
        let shift = self.exponent.unsigned_abs();
        if shift > EXACT_EXPONENT_LIMIT {
            return None;
        }
        let one = Wide::from_u64(1);
        Some(if self.exponent >= 0 {
            Exact::new(self.negative, self.mantissa.shl(shift), one)
        } else {
            Exact::new(self.negative, self.mantissa.clone(), one.shl(shift))
        })
    }

    /// Whether the value held is below zero.
    pub(crate) fn is_negative(&self) -> bool {
        self.negative && !self.mantissa.is_zero()
    }

    /// `−self`, exact.
    pub(crate) fn neg(&self) -> Self {
        Self {
            negative: !self.negative && !self.mantissa.is_zero(),
            mantissa: self.mantissa.clone(),
            exponent: self.exponent,
        }
    }

    fn abs(&self) -> Self {
        Self {
            negative: false,
            mantissa: self.mantissa.clone(),
            exponent: self.exponent,
        }
    }

    /// `self × 2^bits`, exact.
    fn scaled(&self, bits: i64) -> Self {
        Self {
            negative: self.negative,
            mantissa: self.mantissa.clone(),
            exponent: self.exponent.saturating_add(bits),
        }
    }

    /// `self + other`. The sum is formed exactly and truncated once, so the error is at most
    /// `u` of the sum itself, also when the two terms cancel. A term more than 258 binary
    /// places below the other cannot reach the working width and is left out, which is
    /// within the same bound.
    pub(crate) fn add(&self, other: &Self) -> Self {
        if self.mantissa.is_zero() {
            return other.clone();
        }
        if other.mantissa.is_zero() {
            return self.clone();
        }
        let (high, low) = if self.exponent >= other.exponent {
            (self, other)
        } else {
            (other, self)
        };
        let gap = high.exponent.saturating_sub(low.exponent).unsigned_abs();
        if gap > WORKING_BITS + 2 {
            return high.clone();
        }
        let aligned = high.mantissa.shl(gap);
        if high.negative == low.negative {
            return Self::normalized(high.negative, aligned.add(&low.mantissa), low.exponent);
        }
        match aligned.checked_sub(&low.mantissa) {
            Some(difference) => Self::normalized(high.negative, difference, low.exponent),
            None => Self::normalized(
                low.negative,
                low.mantissa.checked_sub(&aligned).unwrap_or_default(),
                low.exponent,
            ),
        }
    }

    /// `self − other`, with the bound of [`Series::add`].
    pub(crate) fn sub(&self, other: &Self) -> Self {
        self.add(&other.neg())
    }

    /// `self × other`, a relative error of at most `u`.
    pub(crate) fn mul(&self, other: &Self) -> Self {
        Self::normalized(
            self.negative != other.negative,
            self.mantissa.mul(&other.mantissa),
            self.exponent.saturating_add(other.exponent),
        )
    }

    /// `self / other`, a relative error of at most `u`; `None` when `other` is zero.
    pub(crate) fn div(&self, other: &Self) -> Option<Self> {
        let quotient = Self::from_ratio(
            self.negative != other.negative,
            &self.mantissa,
            &other.mantissa,
        )?;
        Some(quotient.scaled(self.exponent.saturating_sub(other.exponent)))
    }

    /// `self / divisor` for a divisor of one limb, not zero: a relative error of at most `u`.
    fn div_limb(&self, divisor: u64) -> Self {
        let (quotient, _) = self.mantissa.shl(LIMB_BITS).div_rem_limb(divisor);
        Self::normalized(
            self.negative,
            quotient,
            self.exponent.saturating_sub(signed(LIMB_BITS)),
        )
    }

    /// `floor(|self|)` as a whole number, for a value below 2^64; 0 otherwise.
    fn floor_magnitude(&self) -> u64 {
        let whole = if self.exponent >= 0 {
            self.mantissa.shl(self.exponent.unsigned_abs())
        } else {
            self.mantissa.shr(self.exponent.unsigned_abs())
        };
        whole
            .to_u128()
            .and_then(|w| u64::try_from(w).ok())
            .unwrap_or(0)
    }

    /// The one rounding of a series value: the decimal nearest to the value held, by
    /// [`Exact::round`], with its tie rule.
    ///
    /// Guarantee: when the value held is within `2^-200` of the exact value in relative terms,
    /// which [`ln`], [`exp`] and [`pow`] prove for their results, the returned decimal is
    /// within one unit of the last representable digit of the exact value: one of the two
    /// decimals next to it. A decimal holds at most 96 bits, so `2^-200` of the value is at
    /// most `2^-104` of a unit; the rounding adds at most half a unit. The result is the
    /// correctly rounded value unless the exact value lies within that `2^-104` of a unit of
    /// a halfway point, which no computation of a fixed size can exclude.
    pub(crate) fn round(&self) -> Rounded {
        match self.to_exact() {
            Some(exact) => exact.round(),
            // No exact form: the value is beyond 2^65536 or below its reciprocal.
            None if self.exponent > 0 => Rounded::BeyondRange,
            None => Rounded::BelowPrecision,
        }
    }
}

/// ln 2 at the working width.
fn ln2() -> Series {
    Series {
        negative: false,
        mantissa: Wide::from_limbs(LN2_MANTISSA.to_vec()),
        exponent: -signed(WORKING_BITS),
    }
}

/// The natural logarithm of an exact value above zero; `None` at zero and below.
///
/// Method, fixed. The argument is written `x = 2^k × m` with `m` from 2/3 (included) to 4/3
/// (excluded), by comparisons of integers. Then `ln x = k ln 2 + 2 atanh(z)` with
/// `z = (m − 1) / (m + 1)`, whose numerator and denominator are exact integers, and
/// `atanh(z) = z (1 + z²/3 + z⁴/5 + …)` summed over exactly [`LN_TERMS`] terms from the
/// last to the first.
///
/// Error bound, with `u = 2^-254` the bound of one operation of [`Series`]:
/// - `z` lies between −1/5 and 1/7, so `w = z²` is at most 1/25. `z` carries `u`, `w` 3 `u`.
/// - The terms left out sum to less than `w^60 / (1 − w) < 2^-278` of the sum, which is at
///   least 1.
/// - Every term is positive, so no step cancels: each step adds at most 6 `u` to the relative
///   error of the partial sum (one division, one product with `w`, one addition), 360 `u` in
///   all. `2 z ×` the sum is then within `2^-245` of `ln m`.
/// - `k ln 2` is within 2 `u` of its value. The two parts may have opposite signs, but
///   `|k ln 2| + |ln m| < 4 |ln x|` for every `k` other than 0 (the worst case is `x` at
///   4/3), so the sum is within `4 × 2^-245 + u < 2^-242` of `ln x`.
///
/// Guarantee: the value returned is within `2^-242` of `ln x` in relative terms, for every
/// positive `x`, also next to 1 where the logarithm is small. Rounded by [`Series::round`]
/// it is within one unit of the last representable digit.
pub(crate) fn ln(x: &Exact) -> Option<Series> {
    if x.negative || x.is_zero() {
        return None;
    }
    // m = top / bottom = x / 2^k, first between 1/2 and 2.
    let mut k = signed(x.numerator.bit_len()).saturating_sub(signed(x.denominator.bit_len()));
    let (mut top, mut bottom) = if k >= 0 {
        (x.numerator.clone(), x.denominator.shl(k.unsigned_abs()))
    } else {
        (x.numerator.shl(k.unsigned_abs()), x.denominator.clone())
    };
    let thrice = top.mul(&Wide::from_u64(3));
    if thrice >= bottom.shl(2) {
        // m ≥ 4/3: halve it.
        k = k.saturating_add(1);
        bottom = bottom.shl(1);
    } else if thrice < bottom.shl(1) {
        // m < 2/3: double it.
        k = k.saturating_sub(1);
        top = top.shl(1);
    }
    let (negative, difference) = match top.checked_sub(&bottom) {
        Some(difference) => (false, difference),
        None => (true, bottom.checked_sub(&top).unwrap_or_default()),
    };
    let z = Series::from_ratio(negative, &difference, &top.add(&bottom))?;
    let w = z.mul(&z);
    let one = Series::integer(1);
    // 1 + w/3 + w²/5 + …, from the last term to the first. The sum starts at zero, so the
    // first step gives the last term exactly (w × 0 is 0, and 0 + x is x).
    let mut sum = Series::zero();
    for j in (0..LN_TERMS).rev() {
        sum = one.div_limb(u64::from(2 * j + 1)).add(&w.mul(&sum));
    }
    let ln_m = z.mul(&sum).scaled(1);
    Some(Series::integer(k).mul(&ln2()).add(&ln_m))
}

/// The exponential of a series value.
///
/// Method, fixed. The argument is written `x = k ln 2 + r` with `k` the whole number nearest
/// to `x / ln 2`, so that `|r|` is below 0.35. Then `e^x = 2^k × e^r`, with
/// `e^|r| = 1 + |r| + |r|²/2! + …` summed over the terms up to `|r|^50 / 50!`
/// ([`EXP_TERMS`]) from the last to the first, and `e^r = 1 / e^|r|` when `r` is negative.
///
/// Error bound, for `|x| < 2^32` and with `u = 2^-254`:
/// - `k ln 2` is within `2^32 × 2 u` of its value in absolute terms, and the subtraction is
///   exact before its truncation: `r` is within `2^-221` of `x − k ln 2`, which moves `e^r`
///   by `2^-221` of itself.
/// - The terms left out sum to less than `0.35^51 / 51! × 1.01 < 2^-296`.
/// - Every term is positive: each step adds at most 3 `u` (one product, one division, one
///   addition), 150 `u` in all; the reciprocal adds `u`.
///
/// Guarantee: the value returned is within `2^-220` of `e^x` in relative terms, `x` being the
/// value held by the argument. Rounded by [`Series::round`] it is within one unit of the
/// last representable digit; a result below the decimal precision or beyond the range is
/// reported there, never as an error here.
///
/// From `|x| = 2^32` up the result is beyond `2^(6 × 10^9)` or below its reciprocal: no
/// factor that fits in memory brings it back into the decimal range. It is returned as the
/// marker `2^(±2^40)`, which [`Series::round`] reports as beyond the range or below the
/// precision, also after a product or a quotient with another value.
pub(crate) fn exp(x: &Series) -> Series {
    let one = Series::integer(1);
    if x.mantissa.is_zero() {
        return one;
    }
    // |x| ≥ 2^(exponent + 255).
    if x.exponent.saturating_add(signed(WORKING_BITS) - 1) >= EXP_ARGUMENT_BITS {
        return one.scaled(if x.negative {
            -FAR_EXPONENT
        } else {
            FAR_EXPONENT
        });
    }
    let ln2 = ln2();
    // k = ± floor(|x| / ln 2 + 1/2), below 2^33.
    let count = match x.abs().div(&ln2) {
        Some(ratio) => ratio.add(&one.scaled(-1)).floor_magnitude(),
        None => 0,
    };
    let k = signed(count);
    let k = if x.negative { -k } else { k };
    let r = x.sub(&Series::integer(k).mul(&ln2));
    let magnitude = r.abs();
    // 1 + |r| (1 + |r|/2 (1 + |r|/3 (…))), from the last term to the first.
    let mut sum = one.clone();
    for j in (1..=EXP_TERMS).rev() {
        sum = one.add(&magnitude.mul(&sum).div_limb(u64::from(j)));
    }
    if r.negative {
        sum = one.div(&sum).unwrap_or(sum);
    }
    sum.scaled(k)
}

/// `base^exponent` for a base above zero and any exponent, as `exp(exponent × ln base)`;
/// `None` for a base of zero or below.
///
/// It is the power of class 3: a fractional time of a dated flow, a root of a conversion. A
/// whole exponent is class 1 and goes through [`Exact::powi`], which is exact.
///
/// Guarantee: for `|exponent × ln base| < 2^32` the value returned is within `2^-200` of the
/// exact power in relative terms. `ln base` carries `2^-242`, the exponent and the product
/// `u = 2^-254` each, so the argument of the exponential is within `2^32 × 2^-241 = 2^-209`
/// of its value in absolute terms, which moves the result by `2^-209` of itself, and [`exp`]
/// adds `2^-220`. Rounded by [`Series::round`] the power is within one unit of the last
/// representable digit. Beyond that size the result is the marker of [`exp`].
pub(crate) fn pow(base: &Exact, exponent: &Exact) -> Option<Series> {
    Some(pow_from_ln(&ln(base)?, exponent))
}

/// `base^exponent` from `ln_base`, the value of [`ln`] for that base: the same operations and
/// the same result as [`pow`], bit for bit, with the logarithm computed once for the many
/// exponents of one base (the dated flows of one evaluation).
pub(crate) fn pow_from_ln(ln_base: &Series, exponent: &Exact) -> Series {
    exp(&Series::of(exponent).mul(ln_base))
}

// ---------------------------------------------------------------- fixed width with a bound

impl Series {
    /// The square root of the value held, truncated to the working width: a relative error
    /// of at most `u`. `None` below zero.
    ///
    /// The mantissa is shifted up by 256 or 257 bits, whichever leaves an even binary
    /// exponent, and its integer square root is taken ([`Wide::isqrt`], exact). The root has
    /// 256 or 257 bits: the floor loses less than `2^-255` of it, and the truncation to the
    /// working width as much again.
    pub(crate) fn sqrt(&self) -> Option<Self> {
        if self.negative {
            return None;
        }
        if self.mantissa.is_zero() {
            return Some(Self::zero());
        }
        let lift = signed(WORKING_BITS) + (self.exponent - signed(WORKING_BITS)).rem_euclid(2);
        let root = self.mantissa.shl(lift.unsigned_abs()).isqrt();
        Some(Self::normalized(false, root, (self.exponent - lift) / 2))
    }

    /// The one rounding of every real number within `2^-bits` of the value held, in
    /// relative terms, when it is the same decimal for all of them; `None` when it is not.
    ///
    /// The two ends of an interval that contains all those numbers are rounded by
    /// [`Exact::round`]: the mantissa less, and plus, `floor(mantissa / 2^bits) + 1`. The
    /// one rounding never decreases when its argument grows (proof below), so two equal
    /// ends give that same result for every number between them. `None` therefore means
    /// that a rounding boundary may lie inside the interval, and nothing else.
    ///
    /// Why the one rounding never decreases. Take `0 < x ≤ y`; negative values mirror them.
    /// Write `m_k(x)` for `x × 10^(28 − k)` rounded half to even to an integer, which never
    /// decreases in `x`. [`Exact::round`] returns `m_k(x) / 10^(28 − k)` for the smallest
    /// `k` from 0 to 28 with `m_k(x) ≤ 2^96 − 1`, and "beyond the range" when there is none.
    /// That `k` never decreases in `x`, because `m_k(x) ≤ m_k(y)`. With the same `k` for both
    /// the claim is the one of `m_k`. With `k(x) < k(y) = K`: `m_(K−1)(y)` exceeds `2^96 − 1`,
    /// so `y × 10^(29 − K) ≥ 2^96 − 1/2`, and `m_K(y)`, that value over ten and rounded, is
    /// at least 7922816251426433759354395034; the result for `y` is then above
    /// `(2^96 − 1) / 10^(29 − K)`, which no result with a smaller `k` exceeds. "Below the
    /// precision" stands for a result of 0 and "beyond the range" for one above every
    /// decimal, so they take the two ends of the order.
    pub(crate) fn round_within(&self, bits: u64) -> Option<Rounded> {
        if self.mantissa.is_zero() {
            return Some(Rounded::Value(Decimal::ZERO));
        }
        let margin = self.mantissa.shr(bits).add(&Wide::from_u64(1));
        let at = |mantissa: Wide| {
            Series {
                negative: self.negative,
                mantissa,
                exponent: self.exponent,
            }
            .round()
        };
        let low = at(self.mantissa.checked_sub(&margin)?);
        let high = at(self.mantissa.add(&margin));
        (low == high).then_some(low)
    }

    /// [`Exact::round_to`] of every real number within `2^-bits` of the value held, in
    /// relative terms, when it is the same decimal for all of them; `None` when it is not, or
    /// when an end does not fit a decimal.
    ///
    /// As in [`Series::round_within`], the two ends of an interval that contains all those
    /// numbers are rounded. The rounding to `places` decimal places never decreases when its
    /// argument grows: it is the nearest integer of `x × 10^places`, a tie decided by `tie`,
    /// divided by `10^places`, and the trailing zeros it drops to fit a mantissa do not change
    /// its value. Two equal ends therefore give that same decimal for every number between
    /// them.
    pub(crate) fn round_to_within(&self, bits: u64, places: u32, tie: Tie) -> Option<Decimal> {
        if self.mantissa.is_zero() {
            return Some(Decimal::ZERO);
        }
        let margin = self.mantissa.shr(bits).add(&Wide::from_u64(1));
        let at = |mantissa: Wide| {
            Series {
                negative: self.negative,
                mantissa,
                exponent: self.exponent,
            }
            .to_exact()?
            .round_to(places, tie)
        };
        let low = at(self.mantissa.checked_sub(&margin)?)?;
        let high = at(self.mantissa.add(&margin))?;
        (low == high).then_some(low)
    }
}

/// The operations of a rational expression: sums, differences, products, quotients and
/// integer powers of decimals.
///
/// A formula of class 1 is written once, over this trait, and evaluated by two
/// arithmetics: [`Bounded`], at the fixed working width with a proven error bound, and
/// [`Exact`], whatever the size ([`round_once`]). Nothing of a formula is written twice.
pub(crate) trait Rational: Sized {
    /// The value of a decimal.
    fn of(value: Decimal) -> Self;
    /// `self + other`.
    fn add(&self, other: &Self) -> Self;
    /// `self − other`.
    fn sub(&self, other: &Self) -> Self;
    /// `self × other`.
    fn mul(&self, other: &Self) -> Self;
    /// `self / other`; `None` when the divisor is zero or, at the fixed width, not known to
    /// differ from zero.
    fn div(&self, other: &Self) -> Option<Self>;
    /// `self^n`; `x^0` is 1.
    fn powi(&self, n: u32) -> Self;
}

impl Rational for Exact {
    fn of(value: Decimal) -> Self {
        Exact::of(value)
    }
    fn add(&self, other: &Self) -> Self {
        Exact::add(self, other)
    }
    fn sub(&self, other: &Self) -> Self {
        Exact::sub(self, other)
    }
    fn mul(&self, other: &Self) -> Self {
        Exact::mul(self, other)
    }
    fn div(&self, other: &Self) -> Option<Self> {
        Exact::div(self, other)
    }
    fn powi(&self, n: u32) -> Self {
        Exact::powi(self, n)
    }
}

/// The unit of the error bound of [`Bounded`], as a power of two: `w = 2^-253 = 2 u`.
const BOUND_UNIT_BITS: u64 = 253;

/// A bound of this many units or more is not tracked: the value is held as not bounded.
const BOUND_LIMIT_BITS: u32 = 120;

/// The count of a value whose error is not bounded.
const NOT_BOUNDED: u128 = u128::MAX;

/// A value at the fixed working width together with a proven bound of its error: the fast
/// path of classes 1 and 2 (ADR 0019 P2, "a fixed-width path with a proven error bound").
///
/// Invariant. With `x` the real number the operations performed so far define in exact
/// arithmetic and `x'` the value held, `x'` and `x` have the same sign and
/// `|ln(x' / x)| ≤ steps × w`, with `w = 2^-253`; a value of zero is held only when `x` is
/// exactly zero; and `steps` is below `2^120` or the value is marked as not bounded. The
/// bound is kept on the logarithm so that it adds exactly under products and quotients.
///
/// How each operation keeps it, with `u = 2^-254` the bound of one operation of [`Series`]
/// (a truncation, so the factor it applies lies between `1 − u` and 1, and
/// `|ln(1 − u)| ≤ w`):
/// - a decimal, a product, a quotient: the logarithms of the operands add, and the
///   operation adds one unit: `steps = a + b + 1` (1 for a decimal).
/// - a square root: the logarithm halves, plus one unit: `steps = a + 1` is enough.
/// - a sum of two values of the same sign: each term is within the larger of the two
///   bounds, so the sum is too: `steps = max(a, b) + 1`.
/// - a difference `t = x − y` (a sum of opposite signs), which can cancel. With `λ ≤ 1`,
///   `|x' − x| ≤ |x'| (e^λ − 1) ≤ 2 λ |x'|`, so the exact difference `t'` of the values
///   held is within `Δ = 2 (a |x'| + b |y'|) w` of `t`. A value with binary exponent `e`
///   lies from `2^(e + 255)` to `2^(e + 256)`; with `E` the larger exponent of the operands
///   and `r` the exponent of the result, which is `t'` truncated,
///   `Δ / |t'| < 2^(E − r + 2) (a + b) w =: ρ`. For `ρ ≤ 1/2`, `t` has the sign of `t'` and
///   `|ln(t' / t)| ≤ −ln(1 − ρ) ≤ 2 ρ`. With the unit of the truncation:
///   `steps = (a + b) × 2^(E − r + 4) + 1`, which leaves a factor of two unused. A result
///   of zero is marked as not bounded.
/// - every count of `2^120` or more is replaced by the mark, so `λ ≤ 2^-133` and `ρ ≤ 1/2`
///   hold wherever a count is used.
///
/// Binary exponents are `i64` and saturate; the expressions of the engine stay far from
/// that (a base lies between `10^-28` and `2^96`, an exponent is at most `2^32`), and a
/// saturated value is so far outside the decimal range that its rounding does not depend
/// on its exponent.
#[derive(Debug, Clone)]
pub(crate) struct Bounded {
    value: Series,
    steps: u128,
}

impl Bounded {
    fn new(value: Series, steps: u128) -> Self {
        let steps = if steps >> BOUND_LIMIT_BITS != 0 || value.mantissa.is_zero() && steps != 0 {
            NOT_BOUNDED
        } else {
            steps
        };
        Self { value, steps }
    }

    fn is_bounded(&self) -> bool {
        self.steps != NOT_BOUNDED
    }

    /// Whether the value is exactly zero, and known to be.
    fn is_exact_zero(&self) -> bool {
        self.steps == 0 && self.value.mantissa.is_zero()
    }

    pub(crate) fn not_bounded() -> Self {
        Self {
            value: Series::zero(),
            steps: NOT_BOUNDED,
        }
    }

    /// The whole number `± magnitude`, of at most 256 bits: exact, no unit.
    pub(crate) fn whole(negative: bool, magnitude: &Wide) -> Self {
        if magnitude.bit_len() > WORKING_BITS {
            return Self::not_bounded();
        }
        Self::new(Series::normalized(negative, magnitude.clone(), 0), 0)
    }

    /// `10^scale` for a scale of at most 28: exact, no unit.
    pub(crate) fn power_of_ten(scale: u32) -> Self {
        Self::whole(false, &pow10(scale.min(Decimal::MAX_SCALE)))
    }

    /// The square root; not bounded below zero.
    pub(crate) fn sqrt(&self) -> Self {
        match self.value.sqrt() {
            Some(root) if self.is_bounded() => Self::new(root, self.steps.saturating_add(1)),
            _ => Self::not_bounded(),
        }
    }

    /// The value held, at the working width.
    pub(crate) fn held(&self) -> &Series {
        &self.value
    }

    /// The bound of the error as a power of two: the exact value is within `2^-bits` of the
    /// value held, in relative terms. `None` when the value is not bounded.
    ///
    /// With `B` the bit length of `steps`, the invariant gives `|ln(x' / x)| < 2^(B − 253)`,
    /// hence `|x' − x| < 2^(B − 252) |x|` and, since `B` is at most 120,
    /// `|x' − x| < 2^(B − 251) |x'|`: the bound is `251 − B` bits.
    pub(crate) fn error_bits(&self) -> Option<u64> {
        self.is_bounded()
            .then(|| BOUND_UNIT_BITS - 2 - u64::from(u128::BITS - self.steps.leading_zeros()))
    }

    /// The one rounding of the exact value, when the bound decides it; `None` when a
    /// rounding boundary may lie within the bound of the value held, or the value is not
    /// bounded.
    ///
    /// Guarantee: a result of `Some` is the result of [`Exact::round`] on the exact value,
    /// in every case. Proof. The exact value is one of the numbers within `2^-bits` of the
    /// value held ([`Bounded::error_bits`]), and [`Series::round_within`] returns a decimal
    /// only when the one rounding gives that decimal for all of them.
    pub(crate) fn round(&self) -> Option<Rounded> {
        self.value.round_within(self.error_bits()?)
    }

    /// [`Exact::round_to`] of the exact value to `places` decimal places, a tie decided by
    /// `tie`, when the bound decides it; `None` otherwise.
    ///
    /// Guarantee: a result of `Some` is the result of [`Exact::round_to`] on the exact value,
    /// by the argument of [`Bounded::round`] with [`Series::round_to_within`].
    pub(crate) fn round_to(&self, places: u32, tie: Tie) -> Option<Decimal> {
        self.value.round_to_within(self.error_bits()?, places, tie)
    }

    fn sum(&self, other: &Self) -> Self {
        if !self.is_bounded() || !other.is_bounded() {
            return Self::not_bounded();
        }
        if self.is_exact_zero() {
            return other.clone();
        }
        if other.is_exact_zero() {
            return self.clone();
        }
        let value = self.value.add(&other.value);
        if self.value.negative == other.value.negative {
            return Self::new(value, self.steps.max(other.steps).saturating_add(1));
        }
        if value.mantissa.is_zero() {
            return Self::not_bounded();
        }
        // E − r + 4, from 3 up: the result is never above twice the larger operand.
        let lost = self
            .value
            .exponent
            .max(other.value.exponent)
            .saturating_sub(value.exponent)
            .saturating_add(4);
        let Ok(lost) = u32::try_from(lost) else {
            return Self::not_bounded();
        };
        let both = self.steps.saturating_add(other.steps);
        if lost >= BOUND_LIMIT_BITS || both >> (BOUND_LIMIT_BITS - lost) != 0 {
            return Self::not_bounded();
        }
        Self::new(value, (both << lost).saturating_add(1))
    }
}

impl Rational for Bounded {
    fn of(value: Decimal) -> Self {
        if value.is_zero() {
            return Self::new(Series::zero(), 0);
        }
        Self::new(Series::of(&Exact::of(value)), 1)
    }

    fn add(&self, other: &Self) -> Self {
        self.sum(other)
    }

    fn sub(&self, other: &Self) -> Self {
        self.sum(&Self {
            value: other.value.neg(),
            steps: other.steps,
        })
    }

    fn mul(&self, other: &Self) -> Self {
        if self.is_exact_zero() || other.is_exact_zero() {
            return Self::new(Series::zero(), 0);
        }
        if !self.is_bounded() || !other.is_bounded() {
            return Self::not_bounded();
        }
        Self::new(
            self.value.mul(&other.value),
            self.steps.saturating_add(other.steps).saturating_add(1),
        )
    }

    fn div(&self, other: &Self) -> Option<Self> {
        if !other.is_bounded() || other.value.mantissa.is_zero() {
            return None;
        }
        if self.is_exact_zero() {
            return Some(Self::new(Series::zero(), 0));
        }
        if !self.is_bounded() {
            return Some(Self::not_bounded());
        }
        Some(Self::new(
            self.value.div(&other.value)?,
            self.steps.saturating_add(other.steps).saturating_add(1),
        ))
    }

    /// Binary powering, as [`Wide::pow`]: the count follows from the products performed.
    fn powi(&self, n: u32) -> Self {
        let mut out = Self::whole(false, &Wide::from_u64(1));
        for bit in (0..u32::BITS - n.leading_zeros()).rev() {
            out = out.mul(&out);
            if (n >> bit) & 1 == 1 {
                out = out.mul(self);
            }
        }
        out
    }
}

/// Which arithmetic gave a result of the one rounding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Route {
    /// The fixed working width: its error bound decided the rounding.
    FixedWidth,
    /// The exact arithmetic, after the bound of the fixed width could not decide.
    Exact,
    /// A series of class 3, rounded from its value at the working width: no exact form
    /// exists to fall back on.
    Series,
}

/// The one rounding of a value of class 1 or 2 by the fast path with its fallback: the
/// decimal that `fast` decides, otherwise the result of `exact`, computed once.
///
/// Guarantee: the result is the one of the exact path in every case, when `fast` holds the
/// value that `exact` rounds. A decided rounding is the exact one ([`Bounded::round`]); an
/// undecided one is replaced by the exact one. There is one fallback and no loop: the
/// width is never raised to try again (constitution I).
pub(crate) fn round_with_fallback(
    fast: &Bounded,
    exact: impl FnOnce() -> Rounded,
) -> (Rounded, Route) {
    match fast.round() {
        Some(rounded) => (rounded, Route::FixedWidth),
        None => (exact(), Route::Exact),
    }
}

/// A rational expression, written once over [`Rational`]. `None` when it divides by zero.
pub(crate) trait Expression {
    fn value<T: Rational>(&self) -> Option<T>;
}

/// The one rounding of a rational expression: the fixed width where its bound decides,
/// the exact arithmetic otherwise ([`round_with_fallback`]). `None` when the expression
/// divides by zero in exact arithmetic.
pub(crate) fn round_once(expression: &impl Expression) -> Option<(Rounded, Route)> {
    if let Some(rounded) = expression.value::<Bounded>().and_then(|fast| fast.round()) {
        return Some((rounded, Route::FixedWidth));
    }
    Some((expression.value::<Exact>()?.round(), Route::Exact))
}
