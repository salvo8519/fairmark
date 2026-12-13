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

/// An unsigned integer of any size, exact.
///
/// Stub of the test commit of task T8a: the type and the signatures the tests compile against.
/// No operation is implemented yet, so every test of `tests/wide.rs` on a result fails.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Wide {
    limbs: Vec<u64>,
}

impl Wide {
    pub(crate) fn zero() -> Self {
        Self::default()
    }

    pub(crate) fn from_limbs(limbs: Vec<u64>) -> Self {
        Self { limbs }
    }

    pub(crate) fn limbs(&self) -> &[u64] {
        &self.limbs
    }

    pub(crate) fn from_u64(_value: u64) -> Self {
        Self::default()
    }

    pub(crate) fn from_u128(_value: u128) -> Self {
        Self::default()
    }

    pub(crate) fn is_zero(&self) -> bool {
        false
    }

    pub(crate) fn is_odd(&self) -> bool {
        false
    }

    pub(crate) fn to_u128(&self) -> Option<u128> {
        None
    }

    pub(crate) fn bit_len(&self) -> u64 {
        0
    }

    pub(crate) fn add(&self, _other: &Wide) -> Wide {
        Wide::zero()
    }

    pub(crate) fn checked_sub(&self, _other: &Wide) -> Option<Wide> {
        None
    }

    pub(crate) fn mul(&self, _other: &Wide) -> Wide {
        Wide::zero()
    }

    pub(crate) fn shl(&self, _bits: u64) -> Wide {
        Wide::zero()
    }

    pub(crate) fn shr(&self, _bits: u64) -> Wide {
        Wide::zero()
    }

    pub(crate) fn div_rem(&self, _divisor: &Wide) -> Option<(Wide, Wide)> {
        None
    }

    pub(crate) fn from_decimal(_value: Decimal) -> (bool, Wide, u32) {
        (false, Wide::zero(), 0)
    }

    pub(crate) fn to_decimal(&self, _negative: bool, _scale: u32) -> Option<Decimal> {
        None
    }
}

impl Ord for Wide {
    fn cmp(&self, _other: &Self) -> Ordering {
        Ordering::Equal
    }
}

impl PartialOrd for Wide {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
