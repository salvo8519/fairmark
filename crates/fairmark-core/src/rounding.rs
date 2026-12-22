//! The rounding that an input states (`rounding` of the loan methods, of a covenant): the one
//! limit of its decimal places and the one rule that turns its mode into the tie of the exact
//! rounding of `wide.rs` (maintainer decision of 2026-12-21, review of #516).
//!
//! The public enums of the modes stay one per method family, because their descriptions are
//! part of published schemas; each states only whether a half goes away from zero.

use crate::wide::Tie;

/// The most decimal places a stated rounding accepts (SPEC-0009 R19, SPEC-0007).
pub const MAX_DECIMAL_PLACES: u32 = 6;

/// A rounding mode of an input: `half_up` (a half away from zero) or `half_even`.
pub(crate) trait HalfRule: Copy {
    /// True for `half_up`, false for `half_even`.
    fn half_away_from_zero(self) -> bool;

    /// The tie rule of the exact rounding (`wide::Exact::round_to`): the one mapping.
    fn tie(self) -> Tie {
        if self.half_away_from_zero() {
            Tie::HalfUp
        } else {
            Tie::HalfEven
        }
    }
}
