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

/// `1 + r`.
pub(crate) fn one_plus(r: Decimal) -> Result<Decimal> {
    add(Decimal::ONE, r)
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
