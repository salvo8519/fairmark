//! The input rules shared by the methods, each written once (issue #402, maintainer rule of
//! 2026-11-20): one condition has one code, one text, one list of accepted values and one fix in
//! every method (maintainer decision of 2026-12-21). The message states what is wrong and the
//! rule; the `fix` of the report states what to give, without naming the field.
//!
//! Every check names the field it refuses by `field`. A field that starts with `/` is a JSON
//! pointer from the root of the input: the error is located there. Any other name is a field of
//! a technique of terminal value (`growth`, `periods`), which its caller locates and names by
//! its pointer (`tv::with_pointer`), because the same technique runs alone, inside `tv.compare`
//! and inside a DCF.

use rust_decimal::Decimal;

use crate::error::{rate_field, FairmarkError, Reason, Result};
use crate::num::text;
use crate::rates::Compounding;

/// Largest number of periods of a schedule, a series, an annuity or an explicit horizon (it
/// bounds every loop over periods). The one definition: the schemas that bound a number of
/// periods state this maximum, and the checks refuse above it.
pub const MAX_PERIODS: u32 = 10_000;

/// The accepted values of a growth, in `expected`.
pub(crate) const GROWTH_EXPECTED: &str = "a growth greater than -1 (-100%)";

/// The error `error`, located at `field` when it is a JSON pointer.
fn named(error: FairmarkError, field: &str) -> FairmarkError {
    if field.starts_with('/') {
        error.located(field)
    } else {
        error
    }
}

/// Whether `n` is a number of periods the engine accepts: from 1 to [`MAX_PERIODS`].
pub(crate) fn periods_in_range(n: u32) -> bool {
    (1..=MAX_PERIODS).contains(&n)
}

/// The message of a number of periods out of range, as every method states it: the value, the
/// range and what its upper limit is. Also the text of the `FM-E018` of `tv.limited_horizon`,
/// whose code is its own (SPEC-0006 R10).
pub(crate) fn periods_message(field: &str, n: u32) -> String {
    format!(
        "`{field}` is {n}: a number of periods must be from 1 to {MAX_PERIODS}, the largest \
         number of periods the engine accepts"
    )
}

/// The accepted values and the fix of a number of periods out of range, added to `error`.
pub(crate) fn periods_guidance(error: FairmarkError) -> FairmarkError {
    error
        .expected([format!("a whole number from 1 to {MAX_PERIODS}")])
        .fix(format!("give a whole number from 1 to {MAX_PERIODS}"))
}

/// `FM-E001` (`range`) unless `1 ≤ n ≤ MAX_PERIODS`.
pub(crate) fn check_periods(n: u32, field: &str) -> Result<()> {
    if periods_in_range(n) {
        return Ok(());
    }
    Err(named(
        periods_guidance(FairmarkError::invalid(periods_message(field, n)).because(Reason::Range)),
        field,
    ))
}

/// `FM-E003` for a rate per period of −100% or lower, decided by the one domain helper
/// (SPEC-0015 R1). A pointer gives the variant that names it; a technique's field gives the
/// bare `RateOutOfRange`, which its caller names (`error::rate_field`).
pub(crate) fn check_rate(rate: Decimal, field: &str) -> Result<()> {
    check_converted_rate(rate, field, None)
}

/// [`check_rate`] for a rate converted with the expected inflation at `converted_with`
/// (SPEC-0001 R16): the message names both.
pub(crate) fn check_converted_rate(
    rate: Decimal,
    field: &str,
    converted_with: Option<&str>,
) -> Result<()> {
    if crate::rates::in_domain(rate, Compounding::Annual) {
        return Ok(());
    }
    if !field.starts_with('/') {
        return Err(FairmarkError::RateOutOfRange(rate));
    }
    Err(FairmarkError::DiscountRateOutOfRange {
        field: field.to_owned(),
        rate,
        converted_with: converted_with.map(Box::from),
    })
}

/// [`check_rate`] and, inside the domain, the base `1 + rate` within a decimal (`FM-E008` at
/// the rate, SPEC-0015 R2): the check of a rate the method then compounds.
pub(crate) fn check_compounded_rate(rate: Decimal, pointer: &str) -> Result<()> {
    crate::rates::check_rate(rate, Compounding::Annual).map_err(rate_field(pointer, None))
}

/// `FM-E001` (`range`) for a growth of −100% or lower: the flows would vanish or alternate in
/// sign.
pub(crate) fn check_growth(g: Decimal, field: &str) -> Result<()> {
    if g > -Decimal::ONE {
        return Ok(());
    }
    Err(growth_out_of_range(g, field))
}

/// The error of [`check_growth`], for a growth already known to be −100% or lower: also the
/// refusal of the shared present value function (`present_value::Refused`).
pub(crate) fn growth_out_of_range(g: Decimal, field: &str) -> FairmarkError {
    named(
        FairmarkError::invalid(format!(
            "`{field}` is {g}: a growth must be greater than -1 (-100%); growth rates are \
             decimal fractions, 5% is 0.05",
            g = text(g)
        ))
        .because(Reason::Range)
        .expected([GROWTH_EXPECTED])
        .fix("give a growth greater than -1 (-100%) as a decimal fraction (5% is 0.05)"),
        field,
    )
}

/// `FM-E001` (`range`) unless `0 ≤ x < 1`: a tax rate or a weight, a decimal fraction.
pub(crate) fn check_fraction_below_one(x: Decimal, field: &str) -> Result<()> {
    if x >= Decimal::ZERO && x < Decimal::ONE {
        return Ok(());
    }
    Err(named(
        FairmarkError::invalid(format!(
            "`{field}` is {x}: it must be a decimal fraction at least 0 and below 1",
            x = text(x)
        ))
        .because(Reason::Range)
        .expected(["a decimal fraction at least 0 and below 1"])
        .fix("give a decimal fraction at least 0 and below 1 (24% is 0.24)"),
        field,
    ))
}

/// `FM-E001` (`length`) for an empty list, with its fix; `item` names one entry ("scenario").
pub(crate) fn check_not_empty(is_empty: bool, field: &str, item: &str) -> Result<()> {
    if !is_empty {
        return Ok(());
    }
    let error = FairmarkError::invalid(format!("`{field}` is empty: give at least one {item}"))
        .because(Reason::Length)
        .fix(format!("give at least one {item}"));
    Err(named(error, field))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    #[test]
    fn periods_accept_one_to_the_maximum_only() {
        assert_eq!(check_periods(1, "/n"), Ok(()));
        assert_eq!(check_periods(MAX_PERIODS, "/n"), Ok(()));
        for n in [0, MAX_PERIODS + 1] {
            let e = check_periods(n, "/n").unwrap_err();
            assert_eq!(e.code(), "FM-E001");
            let details = e.details();
            assert_eq!(details.pointer.as_deref(), Some("/n"));
            assert_eq!(details.reason, Some(Reason::Range));
            assert_eq!(
                e.to_string(),
                format!(
                    "invalid input: `/n` is {n}: a number of periods must be from 1 to 10000, \
                     the largest number of periods the engine accepts"
                )
            );
            assert_eq!(
                details.fix.as_deref(),
                Some("give a whole number from 1 to 10000")
            );
        }
        // A technique's field is named, never located.
        let bare = check_periods(0, "periods").unwrap_err();
        assert_eq!(bare.details().pointer, None);
    }

    #[test]
    fn a_rate_is_refused_at_minus_one_and_below() {
        assert_eq!(check_rate(d("-0.9999"), "/r"), Ok(()));
        for r in ["-1", "-1.5"] {
            assert_eq!(
                check_rate(d(r), "/r"),
                Err(FairmarkError::DiscountRateOutOfRange {
                    field: "/r".to_owned(),
                    rate: d(r),
                    converted_with: None,
                })
            );
            assert_eq!(
                check_rate(d(r), "rate"),
                Err(FairmarkError::RateOutOfRange(d(r)))
            );
        }
        assert_eq!(
            check_converted_rate(d("-1"), "/r", Some("/inflation")),
            Err(FairmarkError::DiscountRateOutOfRange {
                field: "/r".to_owned(),
                rate: d("-1"),
                converted_with: Some("/inflation".into()),
            })
        );
    }

    #[test]
    fn a_compounded_rate_is_also_held_by_a_decimal() {
        assert_eq!(check_compounded_rate(d("0.05"), "/r"), Ok(()));
        assert_eq!(
            check_compounded_rate(d("-1"), "/r").unwrap_err().code(),
            "FM-E003"
        );
        let max = Decimal::MAX;
        let e = check_compounded_rate(max, "/r").unwrap_err();
        assert_eq!(e.code(), "FM-E008");
        assert_eq!(e.details().pointer.as_deref(), Some("/r"));
    }

    #[test]
    fn a_growth_is_refused_at_minus_one_and_below() {
        assert_eq!(check_growth(d("-0.99"), "/g"), Ok(()));
        let e = check_growth(d("-1"), "/g").unwrap_err();
        assert_eq!(e.code(), "FM-E001");
        assert_eq!(e.details().pointer.as_deref(), Some("/g"));
        assert_eq!(e.details().expected, ["a growth greater than -1 (-100%)"]);
        assert!(check_growth(d("-3"), "/g").is_err());
    }

    #[test]
    fn a_fraction_is_at_least_zero_and_below_one() {
        assert_eq!(check_fraction_below_one(Decimal::ZERO, "/t"), Ok(()));
        assert_eq!(check_fraction_below_one(d("0.9999"), "/t"), Ok(()));
        for x in ["1", "-0.01"] {
            let e = check_fraction_below_one(d(x), "/t").unwrap_err();
            assert_eq!(e.code(), "FM-E001");
            assert_eq!(e.details().reason, Some(Reason::Range));
            assert_eq!(e.details().pointer.as_deref(), Some("/t"));
        }
    }

    #[test]
    fn an_empty_list_is_refused_with_its_item() {
        assert_eq!(check_not_empty(false, "/xs", "x"), Ok(()));
        let e = check_not_empty(true, "/xs", "x").unwrap_err();
        assert_eq!(
            e.to_string(),
            "invalid input: `/xs` is empty: give at least one x"
        );
        assert_eq!(e.details().reason, Some(Reason::Length));
        assert_eq!(e.details().pointer.as_deref(), Some("/xs"));
        assert_eq!(e.details().fix.as_deref(), Some("give at least one x"));
    }
}
