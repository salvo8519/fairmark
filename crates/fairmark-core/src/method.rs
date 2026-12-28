//! The contract every valuation method fulfils (ADR 0009).
//!
//! A method is a unit type in the module of its theme (`tvm`, `coc`, `dcf`, ...) that declares,
//! in one place, its identity (id, version, title, description), its input and output types and
//! its computation. The registry is built from the list of these types, so metadata, JSON
//! Schema and dispatch can never drift apart.

use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::Result;
use crate::explain::{DefaultApplied, Explain};

/// A deterministic valuation method.
pub trait Method {
    /// Stable identifier `<theme>.<name>`, for example `tvm.npv`. Never reused.
    const ID: &'static str;
    /// Short human title.
    const TITLE: &'static str;
    /// One or two sentences for catalogues and agent tool descriptions.
    const DESCRIPTION: &'static str;
    /// Method version: a positive integer written as a string (checked at compile time by the
    /// registry). Bumped on any numerical change or breaking schema change; each version keeps
    /// its schema snapshot in `schemas/<id>/v<version>.json`.
    const VERSION: &'static str;

    /// Input: `deny_unknown_fields`, units on every field. `Serialize` is required because the
    /// registry re-serialises the parsed input to compute `meta.input_hash` on a canonical form
    /// (defaults applied, field order fixed), so equivalent requests hash identically.
    type Input: DeserializeOwned + Serialize + JsonSchema;
    /// Output: the `value` of the result envelope.
    type Output: Serialize + JsonSchema;

    /// The calculation, with its audit trail.
    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)>;

    /// Fills in the documented defaults of the fields not given, in place, and returns one
    /// entry per default, in input order (SPEC-0001 R31). The registry calls it once, before
    /// `meta.input_hash` and [`Method::compute`]: the hash covers the input with its defaults,
    /// the defaults are reported first in `explain.conventions` and listed in
    /// `meta.defaults_applied`. A field given explicitly is never changed. Methods without
    /// defaults keep this implementation, which changes nothing.
    fn apply_defaults(_input: &mut Self::Input) -> Vec<DefaultApplied> {
        Vec::new()
    }

    /// Every input check of the method, on an input whose defaults were filled in, without
    /// computing anything (ADR 0014 G5): the checks [`Method::compute`] makes before it
    /// computes, collected in one pass. The registry calls it to check an input that it does
    /// not evaluate (the `base_input` of an analysis). A condition that only the computation can
    /// find (totals that do not reconcile, an output set below the minimum, an instalment that
    /// never repays the loan) is reported when the method runs. The default checks nothing
    /// beyond the reading of the input, for a method without checks of its own.
    fn validate(_input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        Ok(())
    }

    /// [`Method::compute`] on an input whose defaults were filled in by
    /// [`Method::apply_defaults`], with the list of those defaults, for a method whose messages
    /// say when a value came from a default (SPEC-0001 Decision 24). The registry calls this
    /// one; the default implementation ignores the list.
    fn compute_with_defaults(
        input: &Self::Input,
        _defaults: &[DefaultApplied],
    ) -> Result<(Self::Output, Explain)> {
        Self::compute(input)
    }

    /// [`Method::compute_with_defaults`] with the decimals of the input as the caller wrote
    /// them ([`Written`]), for a method whose result depends on the last digit written
    /// (SPEC-0009 R36: the uncertainty of an instalment). The registry calls this one; the
    /// default implementation ignores the text.
    fn compute_as_written(
        input: &Self::Input,
        defaults: &[DefaultApplied],
        _written: &Written,
    ) -> Result<(Self::Output, Explain)> {
        Self::compute_with_defaults(input, defaults)
    }

    /// The one path from an input to a result (SPEC-0001 R31): fills in the documented
    /// defaults of `input` in place, computes with them, and reports them first in
    /// `explain.conventions`. Returns the defaults for `meta.defaults_applied`. Used by the
    /// registry and by the typed Rust calls, so a result reports its defaults the same way
    /// whichever way it was obtained; after the call `input` is the input with its defaults,
    /// the one `meta.input_hash` covers.
    fn run_typed(input: &mut Self::Input) -> Result<(Self::Output, Explain, Vec<DefaultApplied>)> {
        Self::run_written(input, &Written::default())
    }

    /// [`Method::run_typed`] with the caller's text of the input ([`Written`]): the registry's
    /// path for a caller's input.
    fn run_written(
        input: &mut Self::Input,
        written: &Written,
    ) -> Result<(Self::Output, Explain, Vec<DefaultApplied>)> {
        let mut defaults = Self::apply_defaults(input);
        // ADR 0014 G4 and SPEC-0013 R9: `meta.defaults_applied`, and their echoes, follow the
        // input order, whatever order the method fills them in.
        crate::registry::in_input_order(Self::ID, &mut defaults);
        let (output, mut explain) = Self::compute_as_written(input, &defaults, written)?;
        explain
            .conventions
            .splice(0..0, defaults.iter().map(DefaultApplied::convention));
        Ok((output, explain, defaults))
    }

    /// What the caller can do about a value of the field at `pointer` that was rounded as it was
    /// read (warning FM-W001), when the method needs that field to hold fewer places than a
    /// decimal does: appended to the message of the warning, so that the result says what was
    /// used and how to give it (maintainer principle of 2026-12-22: a check is never a dead
    /// end). `input` is the input as read, with its defaults. `None` for most methods.
    fn reading_fix(_input: &Self::Input, _pointer: &str) -> Option<String> {
        None
    }

    /// Id of the method this one evaluates through the registry (analysis methods, ADR 0010),
    /// so that the result reports its status in `meta.evaluated_method_status` (ADR 0012).
    /// `None` for every method that evaluates no other method.
    fn evaluated_method(_input: &Self::Input) -> Option<&str> {
        None
    }
}

/// The input as the caller wrote it, prepared in the standard grammar
/// ([`crate::reading::prepared_text`]): the decimal places of a decimal as written, which the
/// value read loses when it drops trailing zeros or rounds (warning FM-W001). Empty for an
/// input built by the engine or a typed Rust call, whose decimals are as written.
#[derive(Debug, Clone, Default)]
pub struct Written {
    value: Option<serde_json::Value>,
}

impl Written {
    /// The text of a caller's input.
    pub(crate) fn of(text: &str) -> Self {
        Self {
            value: serde_json::from_str(text).ok(),
        }
    }

    /// The text of the decimal at `pointer`, a string or a JSON number as written.
    fn text(&self, pointer: &str) -> Option<String> {
        match self.value.as_ref()?.pointer(pointer)? {
            serde_json::Value::String(text) => Some(text.trim().to_ascii_lowercase()),
            serde_json::Value::Number(number) => Some(number.to_string().to_ascii_lowercase()),
            _ => None,
        }
    }

    /// The decimal places of the decimal at `pointer` as written, its exponent taken into
    /// account ("1.50" has 2, "15E-1" has 1, "1500" has 0); `None` when the text is not known
    /// or the pointer names no decimal.
    pub(crate) fn places(&self, pointer: &str) -> Option<u32> {
        let text = self.text(pointer)?;
        let (mantissa, exponent) = match text.split_once('e') {
            Some((mantissa, exponent)) => (mantissa, exponent.parse::<i64>().ok()?),
            None => (text.as_str(), 0),
        };
        let fraction = mantissa
            .split_once('.')
            .map_or(0, |(_, digits)| digits.len());
        u32::try_from((i64::try_from(fraction).ok()? - exponent).max(0)).ok()
    }

    /// True when every digit written beyond decimal place `places` of the decimal at `pointer`
    /// is zero, so that the value read with `places` places is the value written; false for a
    /// text with an exponent, which the reading writes as its plain digits first.
    pub(crate) fn zeros_beyond(&self, pointer: &str, places: u32) -> bool {
        let Some(text) = self.text(pointer) else {
            return false;
        };
        if text.contains('e') {
            return false;
        }
        let fraction = text.split_once('.').map_or("", |(_, digits)| digits);
        fraction
            .chars()
            .skip(usize::try_from(places).unwrap_or(usize::MAX))
            .all(|c| c == '0')
    }
}

/// True when `v` is a positive integer without leading zeros ("1", "12"; not "", "0", "01",
/// "1.0"). Used in a constant assertion by the registry, so an invalid version does not compile.
pub const fn is_valid_version(v: &str) -> bool {
    let b = v.as_bytes();
    if b.is_empty() || b[0] == b'0' {
        return false;
    }
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_digit() {
            return false;
        }
        i += 1;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::is_valid_version;

    #[test]
    fn versions_are_positive_integers() {
        for ok in ["1", "2", "10", "123"] {
            assert!(is_valid_version(ok), "{ok}");
        }
        for bad in ["", "0", "01", "1.0", "v1", "-1", " 1"] {
            assert!(!is_valid_version(bad), "{bad:?}");
        }
    }
}
