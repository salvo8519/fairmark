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

    /// The one path from an input to a result (SPEC-0001 R31): fills in the documented
    /// defaults of `input` in place, computes with them, and reports them first in
    /// `explain.conventions`. Returns the defaults for `meta.defaults_applied`. Used by the
    /// registry and by the typed Rust calls, so a result reports its defaults the same way
    /// whichever way it was obtained; after the call `input` is the input with its defaults,
    /// the one `meta.input_hash` covers.
    fn run_typed(input: &mut Self::Input) -> Result<(Self::Output, Explain, Vec<DefaultApplied>)> {
        let mut defaults = Self::apply_defaults(input);
        // ADR 0014 G4 and SPEC-0013 R9: `meta.defaults_applied`, and their echoes, follow the
        // input order, whatever order the method fills them in.
        crate::registry::in_input_order(Self::ID, &mut defaults);
        let (output, mut explain) = Self::compute_with_defaults(input, &defaults)?;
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
