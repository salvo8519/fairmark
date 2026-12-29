//! Checked decimal arithmetic. Every operation on user-supplied values goes through these
//! helpers, so extreme inputs return `FM-E008` instead of panicking (constitution III).

use rust_decimal::Decimal;

use crate::error::{FairmarkError, Result};

pub(crate) fn add(a: Decimal, b: Decimal) -> Result<Decimal> {
    a.checked_add(b).ok_or(FairmarkError::Overflow("addition"))
}

pub(crate) fn sub(a: Decimal, b: Decimal) -> Result<Decimal> {
    a.checked_sub(b)
        .ok_or(FairmarkError::Overflow("subtraction"))
}

pub(crate) fn mul(a: Decimal, b: Decimal) -> Result<Decimal> {
    a.checked_mul(b)
        .ok_or(FairmarkError::Overflow("multiplication"))
}

pub(crate) fn div(a: Decimal, b: Decimal) -> Result<Decimal> {
    a.checked_div(b).ok_or(FairmarkError::Overflow("division"))
}

/// A total shown line by line (the totals rule, SPEC-0001 Decision 34): the exact sum of the
/// values on its lines, each with its sign, rounded once ([`crate::wide::Exact::sum`],
/// [`crate::wide::ROUNDING_CONVENTION`]). A reader who adds the lines exactly and rounds once
/// gets the same digits. Only the total can exceed the decimal range, never a partial sum:
/// `FM-E008` when it does.
pub(crate) fn total(terms: impl IntoIterator<Item = Decimal>) -> Result<Decimal> {
    crate::wide::Exact::sum(terms)
        .round()
        .value()
        .ok_or(FairmarkError::Overflow("addition"))
}

/// The one rounding of a closed formula (ADR 0019 decision 8, maintainer decision of
/// 2026-12-25): `value`, held exactly by the exact fraction, rounded once, half to even
/// ([`crate::wide::Exact::round`], [`crate::wide::ROUNDING_CONVENTION`]). A step that writes
/// its operands and shows this value can be recomputed from what it writes: no operand of the
/// formula is rounded first. `FM-E008` naming `what` when no decimal holds the value; a value
/// below the precision is 0, its limit.
pub(crate) fn once(value: &crate::wide::Exact, what: &'static str) -> Result<Decimal> {
    value.round().value().ok_or(FairmarkError::Overflow(what))
}

/// `numerator / denominator` of two exact values, rounded once ([`once`]). The callers check
/// that the denominator is not zero before they compute: a zero is an internal error.
pub(crate) fn quotient(
    numerator: &crate::wide::Exact,
    denominator: &crate::wide::Exact,
    what: &'static str,
) -> Result<Decimal> {
    let value = numerator.div(denominator).ok_or(FairmarkError::Internal(
        "a denominator is zero after the checks",
    ))?;
    once(&value, what)
}

/// `value × (1 + g)`, the value grown by `g` for one period, computed exactly and rounded once
/// ([`once`]): `1 + g` is not rounded first.
pub(crate) fn grown(value: Decimal, g: Decimal) -> Result<Decimal> {
    use crate::wide::Exact;
    once(
        &Exact::of(value).mul(&Exact::one().add(&Exact::of(g))),
        "multiplication",
    )
}

/// `from + (to − from) × j / m`, the growth of step `j` of `m` of a linear path from `from` to
/// `to`, computed exactly and rounded once ([`once`]): the one implementation of the
/// `linear_decline` stage of the DCF and of the linear rule of `series.project`, so that the
/// two agree to the last digit. `m` is not zero. The exact value lies between `from` and `to`,
/// and it is never beyond the decimal range: this relies on the rounding of [`once`] being to
/// the nearest decimal ([`crate::wide::Exact::round`], half to even). `from` and `to` are
/// decimals themselves, so no decimal outside them is nearer to a value between them than the
/// nearer end: the rounded step stays between them, and no `FM-E008` comes from a linear step.
/// A directed rounding (up, or away from zero) would not keep this.
pub(crate) fn linear_step(from: Decimal, to: Decimal, j: u32, m: u32) -> Result<Decimal> {
    use crate::wide::Exact;
    let (from_exact, to_exact) = (Exact::of(from), Exact::of(to));
    let share = Exact::of(Decimal::from(j))
        .div(&Exact::of(Decimal::from(m)))
        .ok_or(FairmarkError::Internal("a linear path of no step"))?;
    once(
        &from_exact.add(&to_exact.sub(&from_exact).mul(&share)),
        "addition",
    )
}

/// The convention of [`total`] in `explain.conventions` (constitution II): `totals` names the
/// totals of the method that follow the rule.
pub(crate) fn totals_convention(totals: &str) -> String {
    format!(
        "totals rule: {totals}, each the exact sum of the values shown on its lines, rounded \
         once: {}",
        crate::wide::ROUNDING_CONVENTION
    )
}

/// The convention of [`once`] in `explain.conventions` (constitution II): `formulas` names the
/// values of the method computed as one closed formula of the values its step writes.
pub(crate) fn formulas_convention(formulas: &str) -> String {
    format!(
        "closed formulas: {formulas}, each computed exactly from the values its step writes and \
         rounded once: {}",
        crate::wide::ROUNDING_CONVENTION
    )
}

/// The convention of one [`total`] in a method whose other conventions already state the
/// rounding of every result ([`crate::wide::ROUNDING_CONVENTION`], reported with the building
/// blocks): `total` is the exact sum of `lines`, in one sentence, without that rounding repeated
/// (SPEC-0016 R44).
pub(crate) fn total_convention(total: &str, lines: &str) -> String {
    format!(
        "totals rule: {total} is the exact sum of {lines}, rounded once, a tie to the even last \
         digit"
    )
}

/// A decimal written as the operand of a formula, after an operator: its canonical text,
/// between parentheses when it is negative, so that a sign never follows an operator
/// ("100 − (-5)", not "100 − -5").
pub(crate) fn operand(value: impl std::borrow::Borrow<Decimal>) -> String {
    let value = *value.borrow();
    if value.is_sign_negative() && !value.is_zero() {
        format!("({})", text(value))
    } else {
        text(value).to_string()
    }
}

/// `1 + r`.
pub(crate) fn one_plus(r: Decimal) -> Result<Decimal> {
    add(Decimal::ONE, r)
}

/// One unit of the last representable digit of `value`: `10^-s` for the largest number of
/// decimal places `s`, at most 28, at which the digits of `value` still fit the 96 bits of a
/// decimal. For example 66.542129333754749704054283659 (29 digits) has the unit 10^-27 and
/// 3060 the unit 10^-25. Integer arithmetic only; at most 28 steps.
pub(crate) fn unit_in_the_last_place(value: Decimal) -> Decimal {
    let mantissa = value.mantissa().unsigned_abs();
    let largest = Decimal::MAX.mantissa().unsigned_abs();
    let mut scale = Decimal::MAX_SCALE;
    while scale > value.scale() {
        let widened = 10_u128
            .checked_pow(scale - value.scale())
            .and_then(|power| mantissa.checked_mul(power));
        if widened.is_some_and(|digits| digits <= largest) {
            break;
        }
        scale -= 1;
    }
    Decimal::new(1, scale)
}

/// The one definition of the canonical form of a decimal the engine writes (ADR 0019 C1): the
/// same number with no trailing zero in its fraction, and zero as an unsigned zero of scale 0.
/// The text of the returned value follows `^-?(0|[1-9]\d*)(\.\d*[1-9])?$` and is never `-0`:
/// no decimal point for a whole number, never an exponent. Two equal numbers have one text.
///
/// It is applied where a number becomes text (a result that becomes JSON, [`text`]), never to
/// an operand of a calculation: the number is the same, but a rescaled operand could change how
/// a later operation rounds (ADR 0019 C6).
pub(crate) fn canonical(value: Decimal) -> Decimal {
    // `Decimal::normalize` strips the trailing zeros and turns a zero of any sign and scale
    // into the unsigned zero of scale 0; `canonical_form` below holds it to that.
    value.normalize()
}

/// The one formatter of a decimal written inside a text (a formula, a step, a convention, a
/// message, an expected value, a fix): its canonical form, [`canonical`]. Every decimal enters
/// a text through this function, so that one number has one text in the whole result (ADR 0019
/// C6); only a quotation of the caller's own text, between double quotes, is written as given.
pub(crate) fn text(value: impl std::borrow::Borrow<Decimal>) -> CanonicalText {
    CanonicalText(canonical(*value.borrow()))
}

/// A decimal that displays as its canonical text; built by [`text`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CanonicalText(Decimal);

impl std::fmt::Display for CanonicalText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Written without the options of the formatter: a precision or a width would pad the
        // text with zeros or spaces, which the canonical form never holds.
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use proptest::prelude::*;
    use proptest::test_runner::{Config, RngAlgorithm, RngSeed, TestRunner};

    use super::*;

    /// A linear step lies between its two ends, both decimals, even at the limits of the range:
    /// it is never beyond the range (audit of 2026-12-29, finding 7, issue #600).
    #[test]
    fn a_linear_step_stays_between_its_ends() {
        let ends = [
            (Decimal::MIN, Decimal::MAX),
            (Decimal::MAX, Decimal::MIN),
            (
                Decimal::from_str("-0.9999999999999999999999999999").unwrap(),
                Decimal::MAX,
            ),
            (
                Decimal::MAX,
                Decimal::from_str("0.0000000000000000000000000001").unwrap(),
            ),
        ];
        for (from, to) in ends {
            for (j, m) in [
                (1, 1),
                (1, 3),
                (2, 3),
                (1, 7),
                (6, 7),
                (9_999, 10_000),
                (1, 10_000),
            ] {
                let g = linear_step(from, to, j, m).unwrap();
                assert!(
                    g >= from.min(to) && g <= from.max(to),
                    "{from} {to} {j}/{m}: {g}"
                );
            }
        }
    }

    /// A linear step between any two decimals, for any step of any path, lies between them and
    /// is never beyond the range (code review of pull request #601). Fixed seed, no failure
    /// persistence.
    #[test]
    fn any_linear_step_stays_between_its_ends() {
        let config = Config {
            cases: 4096,
            rng_algorithm: RngAlgorithm::ChaCha,
            rng_seed: RngSeed::Fixed(601),
            failure_persistence: None,
            ..Config::default()
        };
        let decimals = (
            any::<u32>(),
            any::<u32>(),
            any::<u32>(),
            any::<bool>(),
            0u32..=28,
        )
            .prop_map(|(lo, mid, hi, negative, scale)| {
                Decimal::from_parts(lo, mid, hi, negative, scale)
            });
        let strategy = (decimals.clone(), decimals, 1u32..=10_000, any::<u32>());
        TestRunner::new(config)
            .run(&strategy, |(from, to, m, j)| {
                let j = j % m + 1;
                let g = linear_step(from, to, j, m);
                prop_assert!(g.is_ok(), "{from} {to} {j}/{m}: {g:?}");
                let g = g.unwrap();
                prop_assert!(
                    g >= from.min(to) && g <= from.max(to),
                    "{from} {to} {j}/{m}: {g}"
                );
                if j == m {
                    prop_assert_eq!(g, to);
                }
                Ok(())
            })
            .unwrap();
    }

    /// The unit of the last representable digit: the most decimal places whose digits fit
    /// 96 bits (2^96 − 1 = 79228162514264337593543950335), at most 28.
    #[test]
    fn the_unit_in_the_last_place_is_the_finest_that_fits() {
        for (value, unit) in [
            (
                "66.542129333754749704054283659",
                "0.000000000000000000000000001",
            ),
            ("3060", "0.0000000000000000000000001"),
            ("-3060", "0.0000000000000000000000001"),
            ("0.5", "0.0000000000000000000000000001"),
            ("7.9", "0.0000000000000000000000000001"),
            ("8", "0.000000000000000000000000001"),
            ("0", "0.0000000000000000000000000001"),
            ("79228162514264337593543950335", "1"),
        ] {
            let got = unit_in_the_last_place(Decimal::from_str(value).unwrap());
            assert_eq!(got, Decimal::from_str(unit).unwrap(), "{value}");
            // One unit finer would not hold the value's digits.
            let finer = Decimal::from_str(value).unwrap() + got / Decimal::TEN;
            assert!(
                got.scale() == Decimal::MAX_SCALE || finer == Decimal::from_str(value).unwrap(),
                "{value}"
            );
        }
    }

    /// The grammar of ADR 0019 C1, written by hand: `^-?(0|[1-9]\d*)(\.\d*[1-9])?$`, never
    /// `-0`.
    fn follows_the_grammar(text: &str) -> bool {
        let unsigned = text.strip_prefix('-').unwrap_or(text);
        let (whole, fraction) = match unsigned.split_once('.') {
            Some((whole, fraction)) => (whole, Some(fraction)),
            None => (unsigned, None),
        };
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        digits(whole)
            && (whole == "0" || !whole.starts_with('0'))
            && fraction.is_none_or(|f| digits(f) && !f.ends_with('0'))
            && text != "-0"
    }

    fn decimal(text: &str) -> Decimal {
        Decimal::from_str(text).unwrap()
    }

    #[test]
    fn canonical_form() {
        for (given, expected) in [
            ("0", "0"),
            ("0.0", "0"),
            ("-0", "0"),
            ("-0.000", "0"),
            ("0.0000000000000000000000000000", "0"),
            ("96", "96"),
            ("96.0", "96"),
            ("-96.00", "-96"),
            ("100.50", "100.5"),
            ("906.250000", "906.25"),
            ("0.050", "0.05"),
            ("-0.050", "-0.05"),
            ("1000000", "1000000"),
            ("10", "10"),
            ("1200.00", "1200"),
            (
                "0.0000000000000000000000000001",
                "0.0000000000000000000000000001",
            ),
            (
                "79228162514264337593543950335",
                "79228162514264337593543950335",
            ),
            (
                "-79228162514264337593543950335",
                "-79228162514264337593543950335",
            ),
            (
                "7.9228162514264337593543950335",
                "7.9228162514264337593543950335",
            ),
        ] {
            let value = decimal(given);
            assert_eq!(canonical(value), value, "{given}: the number is the same");
            assert_eq!(canonical(value).to_string(), expected, "{given}");
            assert_eq!(text(value).to_string(), expected, "{given}");
            let by_reference: &Decimal = &value;
            assert_eq!(
                text(by_reference).to_string(),
                expected,
                "{given}, by reference"
            );
        }
    }

    /// A zero of any sign and scale becomes the unsigned zero of scale 0, also when it comes
    /// out of an operation: `Decimal::normalize` does it, and the canonical form relies on it.
    #[test]
    fn zero_has_no_sign_and_no_scale() {
        let mut negative_zero = decimal("0.00");
        negative_zero.set_sign_negative(true);
        assert!(negative_zero.is_sign_negative() && negative_zero.is_zero());
        assert_eq!(negative_zero.to_string(), "-0.00");
        let product = decimal("-1.5") * decimal("0.0");
        for zero in [negative_zero, product, -Decimal::ZERO, decimal("-0.0")] {
            let canonical = canonical(zero);
            assert!(canonical.is_sign_positive(), "{zero:?}");
            assert_eq!(canonical.scale(), 0, "{zero:?}");
            assert_eq!(text(zero).to_string(), "0", "{zero:?}");
        }
    }

    /// The options of a formatter never pad the canonical text.
    #[test]
    fn formatter_options_change_nothing() {
        let value = decimal("1.50");
        assert_eq!(format!("{:.4}", text(value)), "1.5");
        assert_eq!(format!("{:>8}", text(value)), "1.5");
        assert_eq!(format!("{:+}", text(value)), "1.5");
    }

    /// For every decimal: the canonical form is the same number, its text follows the grammar,
    /// reading the text gives the number back, the form is idempotent, and two equal numbers
    /// of different scales have one text. Fixed seed, no failure persistence.
    #[test]
    fn canonical_text_of_any_decimal() {
        let config = Config {
            cases: 4096,
            rng_algorithm: RngAlgorithm::ChaCha,
            rng_seed: RngSeed::Fixed(475),
            failure_persistence: None,
            ..Config::default()
        };
        // Any mantissa of 96 bits, any scale, either sign; then zeros appended where they fit.
        let decimals = (
            any::<u32>(),
            any::<u32>(),
            any::<u32>(),
            any::<bool>(),
            0u32..=28,
        )
            .prop_map(|(lo, mid, hi, negative, scale)| {
                Decimal::from_parts(lo, mid, hi, negative, scale)
            });
        let small = (any::<i64>(), 0u32..=28).prop_map(|(m, scale)| Decimal::new(m, scale));
        let strategy = (prop_oneof![decimals, small], 0u32..=28);
        TestRunner::new(config)
            .run(&strategy, |(value, zeros)| {
                let written = text(value).to_string();
                prop_assert!(follows_the_grammar(&written), "{written}");
                prop_assert_eq!(canonical(value), value);
                prop_assert_eq!(decimal(&written), value);
                prop_assert_eq!(canonical(canonical(value)), canonical(value));
                prop_assert_eq!(
                    canonical(canonical(value)).scale(),
                    canonical(value).scale()
                );
                // The same number with a longer scale, when it is representable.
                let mut padded = value;
                padded.rescale(value.scale().saturating_add(zeros).min(28));
                if padded == value {
                    prop_assert_eq!(text(padded).to_string(), written);
                }
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn the_grammar_check_tells_the_forms_apart() {
        for ok in ["0", "96", "-96", "0.5", "-0.05", "906.25"] {
            assert!(follows_the_grammar(ok), "{ok}");
        }
        for not in [
            "-0", "0.0", "96.0", ".5", "5.", "+5", "05", "1e2", "0.50", "", "-",
        ] {
            assert!(!follows_the_grammar(not), "{not}");
        }
    }
}
