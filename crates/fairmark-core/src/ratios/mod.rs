//! Financial ratios organised by the question the analyst asks (SPEC-0007).
//!
//! Each group is one method: `ratios.profitability`, `ratios.capital_structure`,
//! `ratios.liquidity`, `ratios.working_capital` and `ratios.debt_service`. They share the
//! pieces of this module. `ratios.covenants` tests covenants on the definitions of the loan
//! agreement and uses only [`RatioValue`]:
//!
//! - [`Balances`]: closing balances, or the average of opening and closing (R2);
//! - [`DayBasis`]: 360 or 365 days for day-based ratios (R2);
//! - [`RatioValue`]: a ratio, or the reason it is not defined (R3), or not computed (R7);
//! - the [`Ratio`] trait (ADR 0009, point 5) with its two implementors [`Quotient`] and
//!   [`DayRatio`]: formula, numerator, denominator and not-defined handling in one place;
//! - `Given`: a term, or the input pointers it lacks, and `NotComputedList`, the
//!   `not_computed` list of every output (R7, R10);
//! - [`NfpComposition`]: the net financial position with its composition, every amount
//!   optional (R6, R7); [`NetFinancialPosition`], with required amounts, stays the type of the
//!   `dcf.*` inputs.
//!
//! A missing input is never taken as zero (R7): an output that lacks an input is null and
//! listed in `not_computed` with the input pointers it lacks.
//!
//! Arithmetic (amendment of 2026-12-24, R17): every ratio is one exact fraction of the wide
//! arithmetic of the core (`wide::Exact`), rounded once, and a ratio built from other ratios is
//! computed from their exact values; a denominator positive by nature that is zero or negative
//! makes its ratio not defined (R15); a ratio beyond the decimal range is null and listed
//! `out_of_range` with its inputs (R18).

pub mod capital_structure;
pub mod covenants;
pub mod debt_service;
pub mod liquidity;
pub mod profitability;
pub mod working_capital;

use crate::num::{operand, text};
use std::collections::BTreeSet;

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::diagnostics::NotComputed;
use crate::diagnostics::WarningCode;
use crate::error::{self, FairmarkError, MinimumInput, Result};
use crate::explain::{DefaultApplied, Explain};
use crate::wide::{Exact, Rounded};

/// Which balance-sheet amounts the ratios use (SPEC-0007 R2). No default: the analyst chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Balances {
    /// Balances at the end of the period (`closing`).
    Closing,
    /// Average of the opening and closing balances: (opening + closing) / 2. Needs `opening`.
    Average,
}

/// Days in the year for day-based ratios (SPEC-0007 R2). No default: the analyst chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum DayBasis {
    /// A 360-day year.
    #[serde(rename = "360")]
    Days360,
    /// A 365-day year.
    #[serde(rename = "365")]
    Days365,
}

impl DayBasis {
    pub(crate) fn days(self) -> Decimal {
        match self {
            Self::Days360 => Decimal::from(360),
            Self::Days365 => Decimal::from(365),
        }
    }
}

/// A ratio (SPEC-0007 R3, R7). When it is not defined or not computed, its value is null and
/// the reason is an entry of `diagnostics.not_computed` at the ratio's pointer (SPEC-0012 R6).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct RatioValue {
    /// The ratio, in the unit stated by the field that holds it (decimal fraction, multiple or
    /// days); null when the ratio is not defined or not computed (see
    /// `diagnostics.not_computed`).
    pub value: Option<Decimal>,
    /// Why the ratio is not defined, for example "equity is negative (-100)"; `None` when it is
    /// defined or not computed. Reported in `diagnostics.not_computed`, not in the ratio.
    #[serde(skip)]
    #[schemars(skip)]
    pub(crate) not_defined: Option<String>,
    /// Input pointers the ratio lacks; empty when it is computed or not defined. Reported in
    /// `diagnostics.not_computed`, not in the ratio.
    #[serde(skip)]
    #[schemars(skip)]
    pub(crate) missing: BTreeSet<String>,
    /// Every input pointer the ratio lacks, also when a given term already makes it not defined
    /// (R10); empty when the ratio has every input it needs. Used by the floor (R12).
    #[serde(skip)]
    #[schemars(skip)]
    pub(crate) lacking: BTreeSet<String>,
    /// The exact value of a ratio computed, from which a ratio built on it is computed (R17).
    #[serde(skip)]
    #[schemars(skip)]
    pub(crate) exact: Option<Exact>,
    /// The inputs the ratio is computed from, numerator first: those to change when it
    /// exceeds the decimal range (R18).
    #[serde(skip)]
    #[schemars(skip)]
    pub(crate) inputs: Vec<String>,
    /// Why the ratio exceeds the decimal range, when it does (R18); listed `out_of_range`.
    #[serde(skip)]
    #[schemars(skip)]
    pub(crate) beyond: Option<String>,
    /// The expression of the exact value with the amounts substituted, written where the ratio
    /// is an operand of another and its rounded value is not exact ([`written`]).
    #[serde(skip)]
    #[schemars(skip)]
    pub(crate) expression: Option<String>,
}

impl RatioValue {
    fn empty() -> Self {
        Self {
            value: None,
            not_defined: None,
            missing: BTreeSet::new(),
            lacking: BTreeSet::new(),
            exact: None,
            inputs: Vec::new(),
            beyond: None,
            expression: None,
        }
    }

    /// The ratio with the expression of its exact value.
    pub(crate) fn expressed(self, expression: String) -> Self {
        Self {
            expression: Some(expression),
            ..self
        }
    }

    /// The ratio as an operand of a formula ([`written`]); `None` when it is not computed.
    pub(crate) fn operand(&self) -> Option<String> {
        self.exact
            .as_ref()
            .map(|e| written(self.value, e, self.expression.as_deref()))
    }

    /// A value given as is, with no exact value to build on (a test, a covenant headroom).
    pub(crate) fn defined(value: Decimal) -> Self {
        Self {
            value: Some(value),
            ..Self::empty()
        }
    }

    /// The exact value `exact` of the ratio `label` on `inputs`, rounded once (R17): `value`
    /// and the exact value, or beyond the decimal range (R18). A value nearer to zero than
    /// half of 10^-28 is 0, as the division of `Decimal` gives it.
    pub(crate) fn rounded(
        exact: Exact,
        inputs: Vec<String>,
        beyond: impl FnOnce() -> String,
    ) -> Self {
        match exact.round() {
            Rounded::Value(value) => Self {
                value: Some(value),
                exact: Some(exact),
                inputs,
                ..Self::empty()
            },
            Rounded::BelowPrecision => Self {
                value: Some(Decimal::ZERO),
                exact: Some(exact),
                inputs,
                ..Self::empty()
            },
            // Beyond the range the exact value is kept: a ratio built on this one is computed
            // from it, and is null only when its own value is beyond the range (R17, R18).
            Rounded::BeyondRange => Self {
                exact: Some(exact),
                inputs,
                beyond: Some(beyond()),
                ..Self::empty()
            },
        }
    }

    /// Records the reason in the conventions, so the audit trail says why a ratio is missing.
    pub(crate) fn not_defined(ex: &mut Explain, label: &str, reason: String) -> Self {
        ex.convention(format!("{label} not defined: {reason}"));
        Self::undefined(reason)
    }

    /// Not defined, without a convention (the caller records one for a group of ratios).
    pub(crate) fn undefined(reason: String) -> Self {
        Self {
            not_defined: Some(reason),
            ..Self::empty()
        }
    }

    /// Not defined by a given term although `lacking` inputs are also missing (R10): the ratio
    /// is not listed, but it does not count as complete for the floor (R12).
    pub(crate) fn lacking(self, lacking: BTreeSet<String>) -> Self {
        Self { lacking, ..self }
    }

    /// Not defined because the block `pointer` is not given (the leverage inputs, the debt
    /// schedule): the version 1 reason, and the block listed in `not_computed` (R7).
    pub(crate) fn block_not_given(reason: &str, pointer: &str) -> Self {
        let block = BTreeSet::from([pointer.to_owned()]);
        Self {
            missing: block.clone(),
            lacking: block,
            ..Self::undefined(reason.to_owned())
        }
    }

    /// Not computed because inputs are missing (R7); the conventions name them.
    pub(crate) fn not_computed(ex: &mut Explain, label: &str, missing: BTreeSet<String>) -> Self {
        ex.convention(format!(
            "{label} not computed: {} not given",
            ordered(&missing).join(", ")
        ));
        Self {
            lacking: missing.clone(),
            missing,
            ..Self::empty()
        }
    }

    /// Missing the inputs `missing`, with no convention: the caller states them (a covenant).
    pub(crate) fn missing(missing: Missing) -> Self {
        Self {
            lacking: missing.clone(),
            missing,
            ..Self::empty()
        }
    }

    /// Beyond the decimal range (SPEC-0015 decision D27, R18): `null`, every input given, for
    /// `reason`. The caller lists it `out_of_range` with the inputs to change (a covenant
    /// headroom, whose entry names the amounts and the threshold).
    pub(crate) fn beyond_range(reason: String) -> Self {
        Self {
            beyond: Some(reason),
            ..Self::empty()
        }
    }

    fn is_not_defined(&self) -> bool {
        self.not_defined.is_some() && self.missing.is_empty()
    }
}

/// The input pointers an output lacks (R7), without duplicates.
pub(crate) type Missing = BTreeSet<String>;

pub(crate) use crate::diagnostics::pointer_cmp;

/// The pointers of `set` in the order of [`pointer_cmp`].
pub(crate) fn ordered(set: &Missing) -> Vec<String> {
    let mut v: Vec<String> = set.iter().cloned().collect();
    v.sort_by(|a, b| pointer_cmp(a, b));
    v
}

/// A named amount entering a ratio, already resolved under the balance convention, with the
/// inputs it is computed from (R18). An amount computed from others (an average, a sum, a
/// margin) keeps its exact value, from which every later result is computed and rounded once
/// (R17); `value` is that exact value rounded, `None` when it exceeds the decimal range.
#[derive(Debug, Clone)]
pub(crate) struct Term {
    pub name: &'static str,
    pub exact: Exact,
    pub value: Option<Decimal>,
    pub inputs: Vec<String>,
    /// The message of the `FM-E008` of this amount when it is an output beyond the decimal
    /// range (R18), naming it.
    pub overflow: &'static str,
    /// The expression of the exact value with the amounts substituted, for example
    /// "(1E-28 + 0) / 2", written where the term is an operand and its rounded value is not its
    /// exact value ([`Term::operand`]); `None` for an amount given.
    pub expression: Option<String>,
}

/// A term, or the input pointers it lacks (R7).
pub(crate) type Given = std::result::Result<Term, Missing>;

impl Term {
    /// The value as the audit trail writes it: the decimal, or the words of a value beyond the
    /// decimal range.
    pub(crate) fn shown(&self) -> String {
        shown(self.value)
    }

    fn is_negative(&self) -> bool {
        self.exact.is_negative()
    }

    /// The term as an operand of a formula (audit finding D3 of issue #552): its value when
    /// the value is exact, so that a reader who recomputes the step gets the value it shows;
    /// otherwise its expression with the amounts substituted, between parentheses.
    pub(crate) fn operand(&self) -> String {
        written(self.value, &self.exact, self.expression.as_deref())
    }

    /// The term with the expression of its exact value.
    pub(crate) fn expressed(self, expression: String) -> Self {
        Self {
            expression: Some(expression),
            ..self
        }
    }
}

/// An operand of a formula whose exact value is `exact` and rounded value `value`: the value
/// when it is exact (negative between parentheses), otherwise `expression` between parentheses;
/// the words of a value beyond the decimal range when there is no expression.
pub(crate) fn written(value: Option<Decimal>, exact: &Exact, expression: Option<&str>) -> String {
    match (value, expression) {
        (Some(v), _) if Exact::of(v) == *exact => operand(v),
        (_, Some(e)) => format!("({e})"),
        (v, None) => shown(v),
    }
}

/// Convention of every `ratios.*` method (audit finding D3 of issue #552).
pub(crate) const OPERAND_CONVENTION: &str = "an operand written in a step is its value when \
     that value is exact, otherwise its expression with the amounts substituted, between \
     parentheses: recomputing a step from what it writes gives the value it shows";

/// A rounded value as the audit trail writes it; `None` is a value beyond the decimal range.
pub(crate) fn shown(value: Option<Decimal>) -> String {
    value.map_or_else(
        || format!("(beyond the decimal range, {})", error::DECIMAL_RANGE),
        |v| text(v).to_string(),
    )
}

/// A term of exact value `exact`, rounded once for the audit trail (R17).
pub(crate) fn exact_term(
    name: &'static str,
    exact: Exact,
    inputs: Vec<String>,
    overflow: &'static str,
) -> Term {
    let value = exact.round().value();
    Term {
        name,
        exact,
        value,
        inputs,
        overflow,
        expression: None,
    }
}

/// The input at `pointer`, or the pointer as missing.
pub(crate) fn given(name: &'static str, value: Option<Decimal>, pointer: &str) -> Given {
    value
        .map(|value| Term {
            name,
            exact: Exact::of(value),
            value: Some(value),
            inputs: vec![pointer.to_owned()],
            overflow: "an amount given",
            expression: None,
        })
        .ok_or_else(|| BTreeSet::from([pointer.to_owned()]))
}

/// The pointers of `parts`, in order and without repetition.
fn joined<'a>(parts: impl IntoIterator<Item = &'a [String]>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in parts.into_iter().flatten() {
        if !out.contains(p) {
            out.push(p.clone());
        }
    }
    out
}

/// Every pointer missing among `parts`.
pub(crate) fn union<'a>(parts: impl IntoIterator<Item = &'a Given>) -> Missing {
    parts
        .into_iter()
        .filter_map(|p| p.as_ref().err())
        .flatten()
        .cloned()
        .collect()
}

/// An amount computed from given terms (a margin, a sum), or the pointers it lacks. `f`
/// gives its exact value from the exact terms, rounded once (R17); its step writes `words`
/// and the numbers of the terms in `operators`, for example `["−"]` for `a − b`. An amount
/// beyond the decimal range keeps its exact value; as an output it is `FM-E008` with the
/// message `overflow` (R18, [`NotComputedList::amount`]).
pub(crate) fn combine<const N: usize>(
    ex: &mut Explain,
    (name, label, words): (&'static str, &str, &str),
    parts: [&Given; N],
    operators: [&str; N],
    f: impl FnOnce(&[Exact]) -> Exact,
    overflow: &'static str,
) -> Result<Given> {
    let missing = union(parts);
    if !missing.is_empty() {
        return Ok(Err(missing));
    }
    let mut terms = Vec::with_capacity(N);
    for part in parts {
        terms.push(known(part)?);
    }
    let exact: Vec<Exact> = terms.iter().map(|t| t.exact.clone()).collect();
    let inputs = joined(terms.iter().map(|t| t.inputs.as_slice()));
    let mut substituted = String::new();
    for (op, t) in operators.iter().zip(&terms) {
        if !op.is_empty() {
            substituted.push_str(&format!(" {op} "));
        }
        substituted.push_str(&t.operand());
    }
    let amount = exact_term(name, f(&exact), inputs, overflow).expressed(substituted.clone());
    if let Some(value) = amount.value {
        ex.step(label, format!("{words} = {substituted}"), value);
    }
    Ok(Ok(amount))
}

/// The `FM-E008` of an amount beyond the decimal range (R18), located at its inputs: the
/// first is the field to correct, the others are in `pointers`.
pub(crate) fn amount_beyond(term: &Term) -> FairmarkError {
    let others: Vec<&str> = term.inputs.iter().skip(1).map(String::as_str).collect();
    let first = term.inputs.first().map_or("", String::as_str);
    error::amount_beyond_range(term.overflow, first, &others)
}

/// The `Term` of a given value; only called after the missing ones were handled.
fn known(g: &Given) -> Result<&Term> {
    g.as_ref()
        .map_err(|_| FairmarkError::Internal("a missing term was used"))
}

/// One ratio: its formula, numerator, denominator and not-defined handling (ADR 0009, point 5).
/// The balance convention is applied before, when the terms are resolved.
pub(crate) trait Ratio {
    /// Label in the audit trail, for example "ROE".
    fn label(&self) -> &str;
    /// Formula in words, for example "net income / equity".
    fn formula(&self) -> &str;
    fn numerator(&self) -> &Given;
    fn denominator(&self) -> &Given;
    /// Days multiplying the quotient, for day-based ratios.
    fn days(&self) -> Option<Decimal> {
        None
    }
    /// Whether a negative denominator makes the ratio not meaningful (for example ratios over
    /// equity, NFP / EBITDA, DSCR).
    fn needs_positive_denominator(&self) -> bool {
        false
    }
    /// Whether a numerator at or below zero makes the ratio not meaningful (interest covers).
    fn needs_positive_numerator(&self) -> bool {
        false
    }

    /// The ratio with its explain step; not defined with the reason when a given term makes
    /// it so (R3, R10, R15); otherwise not computed when a term is missing (R7). The value is
    /// one exact fraction rounded once (R17), or beyond the decimal range (R18).
    fn evaluate(&self, ex: &mut Explain) -> Result<RatioValue> {
        let (n, d) = (self.numerator(), self.denominator());
        let lacking = union([n, d]);
        // A zero denominator, then a sign rule on the denominator, then on the numerator (R15).
        let rules = [
            (d, true, self.needs_positive_denominator()),
            (n, false, self.needs_positive_numerator()),
        ];
        for (term, zero_rule, sign_rule) in rules {
            let Ok(t) = term else { continue };
            let reason = if (zero_rule || sign_rule) && t.exact.is_zero() {
                format!("{} is zero", t.name)
            } else if sign_rule && t.is_negative() {
                format!("{} is negative ({})", t.name, t.shown())
            } else {
                continue;
            };
            return Ok(RatioValue::not_defined(ex, self.label(), reason).lacking(lacking));
        }
        if !lacking.is_empty() {
            return Ok(RatioValue::not_computed(ex, self.label(), lacking));
        }
        let (n, d) = (known(n)?, known(d)?);
        let (top, substituted) = match self.days() {
            None => (
                n.exact.clone(),
                format!("{} / {}", n.operand(), d.operand()),
            ),
            Some(days) => (
                n.exact.mul(&Exact::of(days)),
                format!(
                    "{} × {days} / {}",
                    n.operand(),
                    d.operand(),
                    days = text(days)
                ),
            ),
        };
        let exact = top
            .div(&d.exact)
            .ok_or(FairmarkError::Internal("a zero denominator was used"))?;
        let inputs = joined([n.inputs.as_slice(), d.inputs.as_slice()]);
        let ratio = RatioValue::rounded(exact, inputs, || {
            error::ratio_not_computed_reason(self.label())
        })
        .expressed(substituted.clone());
        if let Some(value) = ratio.value {
            ex.step(
                self.label(),
                format!("{} = {substituted}", self.formula()),
                value,
            );
        }
        Ok(ratio)
    }
}

/// numerator / denominator.
pub(crate) struct Quotient {
    pub label: &'static str,
    pub formula: &'static str,
    pub numerator: Given,
    pub denominator: Given,
    /// Not defined when the denominator is negative (zero is never defined).
    pub positive_denominator: bool,
    /// Not defined when the numerator is zero or negative.
    pub positive_numerator: bool,
}

impl Ratio for Quotient {
    fn label(&self) -> &str {
        self.label
    }
    fn formula(&self) -> &str {
        self.formula
    }
    fn numerator(&self) -> &Given {
        &self.numerator
    }
    fn denominator(&self) -> &Given {
        &self.denominator
    }
    fn needs_positive_denominator(&self) -> bool {
        self.positive_denominator
    }
    fn needs_positive_numerator(&self) -> bool {
        self.positive_numerator
    }
}

/// numerator × days / denominator, one exact fraction (R17); not defined when the denominator
/// is zero or negative (R15).
pub(crate) struct DayRatio {
    pub label: &'static str,
    pub formula: &'static str,
    pub numerator: Given,
    pub denominator: Given,
    pub basis: DayBasis,
}

impl Ratio for DayRatio {
    fn label(&self) -> &str {
        self.label
    }
    fn formula(&self) -> &str {
        self.formula
    }
    fn numerator(&self) -> &Given {
        &self.numerator
    }
    fn denominator(&self) -> &Given {
        &self.denominator
    }
    fn days(&self) -> Option<Decimal> {
        Some(self.basis.days())
    }
    /// The flow of a day ratio (revenue, cost of sales, purchases) is positive by nature (R15).
    fn needs_positive_denominator(&self) -> bool {
        true
    }
}

/// `numerator / denominator`, the denominator signed (zero is never defined): the tax rate on a
/// profit before taxes, which may be a loss (R15).
pub(crate) fn quotient(
    label: &'static str,
    formula: &'static str,
    numerator: &Given,
    denominator: &Given,
) -> Quotient {
    Quotient {
        label,
        formula,
        numerator: numerator.clone(),
        denominator: denominator.clone(),
        positive_denominator: false,
        positive_numerator: false,
    }
}

/// `numerator / denominator`, not defined when the denominator, positive by nature, is zero or
/// negative (R15).
pub(crate) fn over_positive(
    label: &'static str,
    formula: &'static str,
    numerator: &Given,
    denominator: &Given,
) -> Quotient {
    Quotient {
        positive_denominator: true,
        ..quotient(label, formula, numerator, denominator)
    }
}

/// `numerator / denominator`, not defined when either is zero or negative (interest covers).
pub(crate) fn both_positive(
    label: &'static str,
    formula: &'static str,
    numerator: &Given,
    denominator: &Given,
) -> Quotient {
    Quotient {
        positive_numerator: true,
        ..over_positive(label, formula, numerator, denominator)
    }
}

/// A ratio under a label built at run time ("DSCR, period 3").
pub(crate) struct Labelled<'a, R: Ratio>(pub &'a str, pub &'a R);

impl<R: Ratio> Ratio for Labelled<'_, R> {
    fn label(&self) -> &str {
        self.0
    }
    fn formula(&self) -> &str {
        self.1.formula()
    }
    fn numerator(&self) -> &Given {
        self.1.numerator()
    }
    fn denominator(&self) -> &Given {
        self.1.denominator()
    }
    fn days(&self) -> Option<Decimal> {
        self.1.days()
    }
    fn needs_positive_denominator(&self) -> bool {
        self.1.needs_positive_denominator()
    }
    fn needs_positive_numerator(&self) -> bool {
        self.1.needs_positive_numerator()
    }
}

/// The conventions of every ratio group (R3, R15, R17), stated once: zero denominators;
/// `denominators` and `numerators` positive by nature, a ratio not defined when one of them is
/// zero or negative; every other numerator used with its sign, a zero giving a ratio of 0 (R15,
/// decision (c)); and the one rounding of the exact arithmetic, with its tie rule.
pub(crate) fn ratio_conventions(ex: &mut Explain, denominators: &[&str], numerators: &[&str]) {
    ex.convention("a ratio with a zero denominator is not defined");
    if !denominators.is_empty() {
        ex.convention(format!(
            "a ratio is not defined when its denominator, positive by nature, is zero or \
             negative; denominators positive by nature: {}",
            in_words(denominators)
        ));
    }
    if !numerators.is_empty() {
        ex.convention(format!(
            "a ratio is not defined when its numerator, positive by nature, is zero or \
             negative; numerators positive by nature: {}",
            in_words(numerators)
        ));
    }
    ex.convention(
        "every other numerator, a balance item or an income amount, is used with its sign: a \
         zero numerator gives a ratio of 0",
    );
    ex.convention(format!(
        "every ratio, average, sum and margin is one exact fraction of the amounts given: {}",
        crate::wide::ROUNDING_CONVENTION
    ));
    ex.convention(OPERAND_CONVENTION);
}

/// "a, b and c".
fn in_words(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// The parts of a ratio built from other ratios (R10): their values; or the reason of the
/// first part not defined; or, when none is, the union of the pointers the parts lack.
pub(crate) enum Parts {
    /// The exact values of the parts and their rounded values (`None` beyond the range).
    Values(Vec<Exact>, Vec<Option<Decimal>>),
    NotDefined(String),
    Missing(Missing),
}

pub(crate) fn parts(parts: &[(&str, &RatioValue)]) -> Result<Parts> {
    if let Some((name, _)) = parts.iter().find(|(_, r)| r.is_not_defined()) {
        return Ok(Parts::NotDefined(format!("{name} is not defined")));
    }
    let missing: Missing = parts
        .iter()
        .flat_map(|(_, r)| r.missing.iter().cloned())
        .collect();
    if !missing.is_empty() {
        return Ok(Parts::Missing(missing));
    }
    // Every part is computed: its exact value is kept also beyond the range (R17, R18).
    let mut exact = Vec::with_capacity(parts.len());
    for (_, r) in parts {
        exact.push(r.exact.clone().ok_or(FairmarkError::Internal(
            "a computed ratio without its exact value",
        ))?);
    }
    Ok(Parts::Values(
        exact,
        parts.iter().map(|(_, r)| r.value).collect(),
    ))
}

/// A ratio built from other ratios (R10, R17): `compute` gives its exact value from the exact
/// values of the parts, and the numbers substituted in `formula` from their rounded values;
/// rounded once, with its explain step. A part beyond the decimal range still enters with its
/// exact value: the ratio is null and listed `out_of_range` only when its own value exceeds
/// the range (R18), with the inputs of every part. Or not defined, or not computed.
pub(crate) fn composite(
    ex: &mut Explain,
    label: &str,
    formula: &str,
    of: &[(&str, &RatioValue)],
    compute: impl FnOnce(&[Exact], &[String]) -> (Exact, String),
) -> Result<RatioValue> {
    let inputs = || joined(of.iter().map(|(_, r)| r.inputs.as_slice()));
    Ok(match parts(of)? {
        Parts::Values(exact, values) => {
            let operands: Vec<String> = of
                .iter()
                .zip(values.into_iter().zip(&exact))
                .map(|((_, r), (v, e))| written(v, e, r.expression.as_deref()))
                .collect();
            let (value, substituted) = compute(&exact, &operands);
            let ratio = RatioValue::rounded(value, inputs(), || {
                error::composite_not_computed_reason(label)
            })
            .expressed(substituted.clone());
            if let Some(v) = ratio.value {
                ex.step(label, format!("{formula} = {substituted}"), v);
            }
            ratio
        }
        Parts::NotDefined(reason) => RatioValue::not_defined(ex, label, reason).lacking(
            of.iter()
                .flat_map(|(_, r)| r.lacking.iter().cloned())
                .collect(),
        ),
        Parts::Missing(missing) => RatioValue::not_computed(ex, label, missing),
    })
}

/// The outputs not computed of one result (R7) and the ratios not defined (R3), as entries of
/// `diagnostics.not_computed` (SPEC-0012 R5, R6), and what every output lacks, for the floor
/// (R12).
#[derive(Default)]
pub(crate) struct NotComputedList {
    entries: Vec<NotComputed>,
    /// What each output lacks; an empty set is an output with every input it needs.
    gaps: Vec<Missing>,
    /// How many ratios exceed the decimal range (R18), for their one convention.
    beyond: usize,
}

/// Blocks whose absence is reported by their own pointer: a set that names one is not a
/// complete alternative of the floor (the block also needs its amounts).
const BLOCKS: [&str; 2] = ["/leverage", "/debt_schedule"];

/// Convention of every `ratios.*` method (R7).
pub(crate) const MISSING_CONVENTION: &str =
    "a missing input is never taken as zero: an output that lacks an input is null and listed in \
     diagnostics.not_computed with the input pointers it lacks";

impl NotComputedList {
    /// The output at `output` (a pointer into `value`) lacks the inputs `missing`.
    pub(crate) fn push(&mut self, output: impl AsRef<str>, missing: &Missing) {
        self.entries.push(NotComputed::missing_input(
            format!("/value{}", output.as_ref()),
            vec![ordered(missing)],
        ));
    }

    /// The ratio at `output` (a pointer into `value`) is not defined, for `reason`.
    pub(crate) fn not_defined(&mut self, output: impl AsRef<str>, reason: &str) {
        self.entries.push(NotComputed::not_defined(
            format!("/value{}", output.as_ref()),
            reason,
        ));
    }

    /// Records what one output lacks for the floor; empty when it has every input it needs.
    pub(crate) fn observe(&mut self, lacking: &Missing) {
        self.gaps.push(lacking.clone());
    }

    /// Lists `ratio` at `output` when it is not computed, or else when it is not defined: an
    /// output both not defined and missing an input has one entry, `missing_input` (decision 14
    /// of SPEC-0012). Returns it.
    pub(crate) fn ratio(&mut self, output: &str, ratio: RatioValue) -> RatioValue {
        if !ratio.missing.is_empty() {
            self.push(output, &ratio.missing);
        } else if let Some(reason) = &ratio.not_defined {
            self.not_defined(output, reason);
        } else if let Some(reason) = &ratio.beyond {
            self.out_of_range(output, reason, &ratio.inputs);
            self.beyond += 1;
        }
        self.observe(&ratio.lacking);
        ratio
    }

    /// The output at `output` fits the decimal range, but its rounding as requested is not
    /// exactly representable in the decimal type (R19; SPEC-0012 R21), for `reason`.
    pub(crate) fn not_representable(&mut self, output: impl AsRef<str>, reason: &str) {
        self.entries.push(NotComputed::not_representable(
            format!("/value{}", output.as_ref()),
            reason,
        ));
    }

    /// The output at `output` exceeds the decimal range (R18): `inputs` are those to change.
    pub(crate) fn out_of_range(
        &mut self,
        output: impl AsRef<str>,
        reason: &str,
        inputs: &[String],
    ) {
        let inputs: Vec<&str> = inputs.iter().map(String::as_str).collect();
        self.entries.push(NotComputed::out_of_range(
            format!("/value{}", output.as_ref()),
            reason,
            &inputs,
        ));
    }

    /// The amount, or null listed at `output` with the pointers it lacks.
    /// An amount beyond the decimal range is `FM-E008` located at its inputs (R18).
    pub(crate) fn amount(&mut self, output: &str, amount: &Given) -> Result<Option<Decimal>> {
        match amount {
            Ok(t) => {
                self.observe(&Missing::new());
                t.value.map(Some).ok_or_else(|| amount_beyond(t))
            }
            Err(missing) => {
                self.push(output, missing);
                self.observe(missing);
                Ok(None)
            }
        }
    }

    /// Writes the list into `ex`, with the convention of the ratios beyond the decimal range
    /// (R18); or `FM-E027` when no output has every input it needs (R12, ADR 0014 G10.1), with
    /// the minimal alternative sets of missing inputs, shortest first, and the ending of R21:
    /// `amounts_given` when the input gives more than the method choices.
    pub(crate) fn report(
        self,
        ex: &mut Explain,
        method: &'static str,
        amounts_given: bool,
    ) -> Result<()> {
        if self.beyond > 0 {
            ex.convention(error::ratios_not_computed_convention(self.beyond));
        }
        let entries = self.finish(method, amounts_given)?;
        ex.not_computed(entries);
        Ok(())
    }

    fn finish(self, method: &'static str, amounts_given: bool) -> Result<Vec<NotComputed>> {
        if self.gaps.iter().any(BTreeSet::is_empty) {
            return Ok(self.entries);
        }
        let mut sets: Vec<&Missing> = Vec::new();
        for gap in &self.gaps {
            if gap.iter().any(|p| BLOCKS.contains(&p.as_str())) || sets.contains(&gap) {
                continue;
            }
            sets.push(gap);
        }
        let minimal: Vec<&Missing> = sets
            .iter()
            .filter(|s| !sets.iter().any(|o| o.len() < s.len() && o.is_subset(s)))
            .copied()
            .collect();
        let mut missing_any_of: Vec<Vec<String>> = minimal.into_iter().map(ordered).collect();
        missing_any_of.sort_by(|a, b| {
            a.len().cmp(&b.len()).then_with(|| {
                a.iter()
                    .zip(b)
                    .map(|(x, y)| pointer_cmp(x, y))
                    .find(|o| o.is_ne())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        });
        Err(FairmarkError::BelowMinimumInput(Box::new(MinimumInput {
            method,
            missing_any_of,
            amounts_given,
        })))
    }
}

/// The method choices of the `ratios.*` inputs (R8) and the definitions in words: what an
/// input gives besides them are amounts (R21).
const CHOICES: [&str; 6] = [
    "balances",
    "operating_return_base",
    "day_basis",
    "debt_basis",
    "ebitda_definition",
    "interest_definition",
];

/// Whether `input` gives a value other than the method choices (R21).
pub(crate) fn amounts_given(input: &impl Serialize) -> bool {
    fn any(v: &serde_json::Value) -> bool {
        match v {
            serde_json::Value::Object(m) => m
                .iter()
                .any(|(k, v)| !CHOICES.contains(&k.as_str()) && any(v)),
            serde_json::Value::Array(a) => a.iter().any(any),
            serde_json::Value::Null => false,
            _ => true,
        }
    }
    serde_json::to_value(input).is_ok_and(|v| any(&v))
}

/// Applies the balance convention and records it.
pub(crate) struct BalanceBasis {
    pub balances: Balances,
}

impl BalanceBasis {
    /// With closing balances an opening block that is given is not used, and the conventions
    /// say so. Average balances without the opening block are not an error: the amounts that
    /// need it are not computed (R7).
    pub(crate) fn new(balances: Balances, has_opening: bool, ex: &mut Explain) -> Self {
        match balances {
            Balances::Closing => {
                ex.convention("balances at closing");
                if has_opening {
                    ex.convention("opening balances given and not used");
                }
            }
            Balances::Average => {
                ex.convention("balances as the average of opening and closing");
                if !has_opening {
                    ex.convention(
                        "opening balance sheet not given: amounts that need it are not computed",
                    );
                }
            }
        }
        Self { balances }
    }

    pub(crate) fn is_average(&self) -> bool {
        self.balances == Balances::Average
    }

    /// The two balance sheets the ratios read: the closing one (`empty` when not given) and the
    /// opening one with average balances only.
    pub(crate) fn sheets<'a, B>(
        &self,
        closing: Option<&'a B>,
        opening: Option<&'a B>,
        empty: &'a B,
    ) -> (&'a B, Option<&'a B>) {
        (
            closing.unwrap_or(empty),
            opening.filter(|_| self.is_average()),
        )
    }

    /// The amount `path` of the balance sheets (for example `equity`): closing, or
    /// (opening + closing) / 2 with its explain step; the pointers it lacks otherwise.
    pub(crate) fn amount(
        &self,
        ex: &mut Explain,
        name: &'static str,
        path: &str,
        closing: Option<Decimal>,
        opening: Option<Decimal>,
    ) -> Result<Given> {
        let closing = given(name, closing, &format!("/closing/{path}"));
        let opening = given(name, opening, &format!("/opening/{path}"));
        self.resolve(ex, name, closing, opening)
    }

    /// The amount the ratios use from its closing and opening terms.
    pub(crate) fn resolve(
        &self,
        ex: &mut Explain,
        name: &'static str,
        closing: Given,
        opening: Given,
    ) -> Result<Given> {
        if !self.is_average() {
            return Ok(closing.map(|t| Term { name, ..t }));
        }
        let (o, c) = match (&opening, &closing) {
            (Ok(o), Ok(c)) => (o, c),
            _ => return Ok(Err(union([&closing, &opening]))),
        };
        // The exact average of the exact amounts, rounded once for the audit trail (R17):
        // every result on it is computed from the exact value.
        let avg = o
            .exact
            .add(&c.exact)
            .div(&Exact::of(Decimal::TWO))
            .ok_or(FairmarkError::Internal("the average of two amounts"))?;
        let inputs = joined([c.inputs.as_slice(), o.inputs.as_slice()]);
        let substituted = format!(
            "({open} + {close}) / 2",
            open = o.operand(),
            close = c.operand()
        );
        let average = exact_term(name, avg, inputs, c.overflow).expressed(substituted.clone());
        if let Some(value) = average.value {
            ex.step(
                format!("Average {name}"),
                format!("(opening + closing) / 2 = {substituted}"),
                value,
            );
        }
        Ok(Ok(average))
    }
}

/// A definition stated in words by the analyst (`ebitda_definition`, `interest_definition`):
/// optional, but when given it must say something, so an empty or blank text is `FM-E001`.
pub(crate) fn require_definition(field: &str, text: Option<&str>) -> Result<()> {
    if text.is_some_and(|t| t.trim().is_empty()) {
        return Err(FairmarkError::InvalidInput(format!(
            "`{field}` must state the definition used; it is empty"
        ))
        .at(format!("/{field}"), crate::error::Reason::Blank)
        .fix(format!(
            "state the definition used in `{field}`, or leave it out"
        )));
    }
    Ok(())
}

/// An amount measured under a definition stated in words (EBITDA, interest): the ratios need
/// both, so a missing definition is a missing input (R9).
pub(crate) fn defined_amount(
    name: &'static str,
    value: Option<Decimal>,
    pointer: &str,
    definition: Option<&str>,
    definition_pointer: &str,
) -> Given {
    let amount = given(name, value, pointer);
    match (amount, definition) {
        (amount, Some(_)) => amount,
        (Ok(_), None) => Err(BTreeSet::from([definition_pointer.to_owned()])),
        (Err(mut missing), None) => {
            missing.insert(definition_pointer.to_owned());
            Err(missing)
        }
    }
}

/// One item of the net financial position other than gross debt and cash.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NfpItem {
    /// What the item is, for example "lease liabilities" or "derivative assets".
    pub name: String,
    /// Amount in currency units, added to the net financial position: positive for debt-like
    /// items, negative for financial assets.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub amount: Decimal,
}

/// The net financial position with its composition (SPEC-0007 R6). Fairmark adds what is
/// given and does not choose which items are included.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NetFinancialPosition {
    /// Gross financial debt (bank loans, bonds and other borrowings), in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub gross_debt: Decimal,
    /// Cash and cash equivalents, in currency units, subtracted from the gross debt.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub cash: Decimal,
    /// Other items included by the analyst, each added with its sign; `[]` means none. Absent
    /// or null: none, the documented default `[]` (SPEC-0007 R13), listed in
    /// `meta.defaults_applied` by the method that reads the position, with no warning.
    #[serde(default, serialize_with = "crate::types::list_or_empty")]
    #[schemars(with = "Vec<NfpItem>", extend("default" = []))]
    pub other_items: Option<Vec<NfpItem>>,
}

pub(crate) const NFP_CONVENTION: &str =
    "net financial position = gross debt − cash + other items, positive for net debt";

impl NetFinancialPosition {
    /// gross debt − cash + Σ other items, with every component echoed in the audit trail: the
    /// formula and the audit trail of [`NfpComposition::total`], on the same amounts.
    pub(crate) fn total(&self, ex: &mut Explain, when: &str) -> Result<Decimal> {
        let composition = NfpComposition {
            gross_debt: Some(self.gross_debt),
            cash: Some(self.cash),
            other_items: Some(
                self.other_items
                    .iter()
                    .flatten()
                    .map(|i| NfpOtherItem {
                        name: i.name.clone(),
                        amount: Some(i.amount),
                    })
                    .collect(),
            ),
        };
        known(&composition.total(ex, when, "")?)?
            .value
            .ok_or(FairmarkError::Overflow("the net financial position"))
    }

    /// The exact value of [`NetFinancialPosition::total`], gross debt − cash + Σ other items,
    /// before its one rounding: `statements.reorganise` compares it in its checks, which read
    /// exact values (SPEC-0005 R65). The total shown is this value rounded once.
    pub(crate) fn exact_total(&self) -> Exact {
        Exact::sum(
            [self.gross_debt, -self.cash]
                .into_iter()
                .chain(self.other_items.iter().flatten().map(|i| i.amount)),
        )
    }

    /// SPEC-0001 R54: the default `[]` of `other_items` not given, for the position at `at`;
    /// `None` when the list is given, even `[]`.
    pub(crate) fn other_items_default(&self, at: &str) -> Option<DefaultApplied> {
        self.other_items.is_none().then(|| other_items_default(at))
    }
}

/// One item of the net financial position of a `ratios.*` input, other than gross debt and
/// cash.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NfpOtherItem {
    /// What the item is, for example "lease liabilities" or "derivative assets".
    pub name: String,
    /// Amount in currency units, added to the net financial position: positive for debt-like
    /// items, negative for financial assets. Absent or null: not given, and the net financial
    /// position is not computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub amount: Option<Decimal>,
}

/// The net financial position of a `ratios.*` input, with its composition (SPEC-0007 R6).
/// Fairmark adds what is given and does not choose which items are included. Every amount is
/// optional (R7): without gross debt or cash the net financial position is not computed, never
/// taken as zero.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NfpComposition {
    /// Gross financial debt (bank loans, bonds and other borrowings), in currency units. Used as
    /// given, with its sign: zero gives a D/E of 0. Absent or null: not given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub gross_debt: Option<Decimal>,
    /// Cash and cash equivalents, in currency units, subtracted from the gross debt. Used as
    /// given, with its sign. Absent or null: not given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub cash: Option<Decimal>,
    /// Other items included by the analyst, each added with its sign; `[]` means none. Absent
    /// or null: none, a documented default (SPEC-0007 R13), listed in `meta.defaults_applied`
    /// with a warning (`FM-W013`) when `gross_debt` and `cash` are given and the balance sheet
    /// is read (the opening one only with average balances).
    // The canonical form for `meta.input_hash`: an absent list and `[]` hash alike, as in
    // version 1 (SPEC-0001 R31).
    #[serde(default, serialize_with = "crate::types::list_or_empty")]
    pub other_items: Option<Vec<NfpOtherItem>>,
}

/// The reason of the `other_items` default (R13).
pub(crate) const OTHER_ITEMS_REASON: &str =
    "no other items of the net financial position given: none, the net financial position is \
     gross debt less cash";

/// The entry of the `other_items` default of the net financial position at `at` (R13), for
/// both types of the position.
fn other_items_default(at: &str) -> DefaultApplied {
    DefaultApplied::new(
        format!("{at}/other_items"),
        serde_json::json!([]),
        OTHER_ITEMS_REASON,
    )
}

/// The `other_items` defaults of the balance sheets the ratios read (R13): one per sheet whose
/// net financial position gives gross debt and cash but no `other_items`.
pub(crate) fn other_items_defaults<'a>(
    sheets: impl IntoIterator<Item = (&'a str, Option<&'a NfpComposition>)>,
) -> Vec<DefaultApplied> {
    sheets
        .into_iter()
        .filter_map(|(sheet, nfp)| {
            let nfp = nfp?;
            (nfp.gross_debt.is_some() && nfp.cash.is_some() && nfp.other_items.is_none())
                .then(|| other_items_default(&format!("/{sheet}/net_financial_position")))
        })
        .collect()
}

/// The warning of every `other_items` default applied (G3, test 4: it determines the net
/// financial position).
pub(crate) fn warn_defaults(ex: &mut Explain, defaults: &[DefaultApplied], suffix: &str) {
    for d in defaults.iter().filter(|d| d.pointer.ends_with(suffix)) {
        ex.warn(
            WarningCode::NoOtherItemsOfNetFinancialPosition,
            Some(d.pointer.clone()),
            format!(
                "no other items of the net financial position given (`{}`): the net financial \
                 position is gross debt less cash; list the other items, or give `[]` for none",
                d.pointer
            ),
        );
    }
}

impl NfpComposition {
    /// gross debt − cash + Σ other items, with every component given echoed in the audit
    /// trail; the pointers under `at` it lacks otherwise. A total beyond the decimal range is
    /// `FM-E008` at `at` (R18; unlocated when `at` is empty, the `dcf.*` type).
    pub(crate) fn total(&self, ex: &mut Explain, when: &str, at: &str) -> Result<Given> {
        let name = "net financial position";
        if let Some(g) = self.gross_debt {
            ex.step(format!("Gross debt ({when})"), "as given", g);
        }
        if let Some(c) = self.cash {
            ex.step(format!("Cash ({when})"), "as given", c);
        }
        let mut missing = Missing::new();
        if self.gross_debt.is_none() {
            missing.insert(format!("{at}/gross_debt"));
        }
        if self.cash.is_none() {
            missing.insert(format!("{at}/cash"));
        }
        let items = self.other_items.as_deref().unwrap_or(&[]);
        for (i, item) in items.iter().enumerate() {
            match item.amount {
                Some(a) => ex.step(format!("Other item: {} ({when})", item.name), "as given", a),
                None => {
                    missing.insert(format!("{at}/other_items/{i}/amount"));
                }
            }
        }
        let (Some(gross), Some(cash), true) = (self.gross_debt, self.cash, missing.is_empty())
        else {
            return Ok(Err(missing));
        };
        // The inputs a total beyond the range names (R18): every amount it adds (none for the
        // `dcf.*` type, which locates its own error).
        let mut inputs: Vec<String> = Vec::new();
        if !at.is_empty() {
            inputs.push(format!("{at}/gross_debt"));
            inputs.push(format!("{at}/cash"));
            inputs.extend((0..items.len()).map(|i| format!("{at}/other_items/{i}/amount")));
        }
        // The exact sum, rounded once (R17; the totals rule, SPEC-0001 Decision 34).
        let amounts: Vec<Decimal> = items.iter().filter_map(|i| i.amount).collect();
        let total = Exact::sum([gross, -cash].into_iter().chain(amounts.iter().copied()));
        let mut substituted = format!(
            "{gross} − {cash}",
            gross = operand(gross),
            cash = operand(cash)
        );
        for &amount in &amounts {
            if amount.is_sign_negative() && !amount.is_zero() {
                substituted.push_str(&format!(" − {}", text(amount.abs())));
            } else {
                substituted.push_str(&format!(" + {amount}", amount = text(amount)));
            }
        }
        let position = exact_term(
            name,
            total,
            inputs,
            error::amount_beyond!("net financial position"),
        )
        .expressed(substituted.clone());
        if let Some(value) = position.value {
            ex.step(
                format!("Net financial position ({when})"),
                format!("gross debt − cash + other items = {substituted}"),
                value,
            );
        }
        Ok(Ok(position))
    }
}

/// A balance sheet of a `ratios.*` input that holds a net financial position.
pub(crate) trait WithNfp {
    fn nfp(&self) -> Option<&NfpComposition>;
}

/// The net financial position of the balance sheet `b`, when both are given.
pub(crate) fn nfp_of<B: WithNfp>(b: Option<&B>) -> Option<&NfpComposition> {
    b.and_then(WithNfp::nfp)
}

/// The `other_items` defaults of an input that reads `closing` and, with average balances,
/// `opening` (R13).
pub(crate) fn nfp_defaults<B: WithNfp>(
    balances: Balances,
    closing: Option<&B>,
    opening: Option<&B>,
) -> Vec<DefaultApplied> {
    let opening = match balances {
        Balances::Average => nfp_of(opening),
        Balances::Closing => None,
    };
    other_items_defaults([("closing", nfp_of(closing)), ("opening", opening)])
}

/// The net financial position the ratios use: the closing one, or the average of the opening
/// and closing ones, each with its audit steps (the opening one is read only with average
/// balances).
pub(crate) fn nfp_balance(
    basis: &BalanceBasis,
    ex: &mut Explain,
    closing: Option<&NfpComposition>,
    opening: Option<&NfpComposition>,
) -> Result<Given> {
    let at = |sheet: &str, c: Option<&NfpComposition>, ex: &mut Explain| -> Result<Given> {
        let ptr = format!("/{sheet}/net_financial_position");
        match c {
            Some(c) => c.total(ex, sheet, &ptr),
            None => Ok(Err(BTreeSet::from([
                format!("{ptr}/cash"),
                format!("{ptr}/gross_debt"),
            ]))),
        }
    };
    let close = at("closing", closing, ex)?;
    let open = if basis.is_average() {
        at("opening", opening, ex)?
    } else {
        Err(Missing::new())
    };
    basis.resolve(ex, "net financial position", close, open)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exact total of a position is the value that its total shows rounded once: one
    /// formula in two forms. 10^28 − 0.4 + (−0.4) is 9999999999999999999999999999.2 exactly
    /// (by hand) and shows 9999999999999999999999999999.
    #[test]
    fn the_exact_total_of_a_position_rounds_to_its_total() {
        let d = |s: &str| s.parse::<Decimal>().unwrap();
        let position = NetFinancialPosition {
            gross_debt: d("10000000000000000000000000000"),
            cash: d("0.4"),
            other_items: Some(vec![NfpItem {
                name: "derivative assets".to_owned(),
                amount: d("-0.4"),
            }]),
        };
        let exact = position.exact_total();
        let by_hand = Exact::of(d("9999999999999999999999999999")).add(&Exact::of(d("0.2")));
        assert!(exact.compare(&by_hand).is_eq());
        let shown = position.total(&mut Explain::new(""), "2024").unwrap();
        assert_eq!(shown, d("9999999999999999999999999999"));
        assert_eq!(crate::num::once(&exact, "addition").unwrap(), shown);
    }

    fn ex() -> Explain {
        Explain::new("test")
    }

    fn known(name: &'static str, v: i64) -> Given {
        Ok(exact_term(
            name,
            Exact::of(Decimal::from(v)),
            vec![format!("/{name}")],
            "x",
        ))
    }

    fn lacking(pointer: &str) -> Given {
        Err(BTreeSet::from([pointer.to_owned()]))
    }

    #[test]
    fn zero_denominator_is_not_defined_with_reason() {
        let mut e = ex();
        let r = quotient("R", "a / b", &known("a", 1), &known("b", 0))
            .evaluate(&mut e)
            .unwrap();
        assert_eq!(r.value, None);
        assert_eq!(r.not_defined.as_deref(), Some("b is zero"));
        assert_eq!(e.conventions, vec!["R not defined: b is zero"]);
    }

    #[test]
    fn negative_equity_is_not_defined_only_over_a_positive_denominator() {
        let mut e = ex();
        let eq = known("equity", -100);
        let r = over_positive("ROE", "n / e", &known("n", 10), &eq)
            .evaluate(&mut e)
            .unwrap();
        assert_eq!(r.not_defined.as_deref(), Some("equity is negative (-100)"));
        let r = quotient("x", "n / e", &known("n", 10), &eq)
            .evaluate(&mut e)
            .unwrap();
        assert_eq!(r.value, Some(Decimal::new(-1, 1)));
    }

    #[test]
    fn a_missing_term_is_not_computed_and_never_zero() {
        let mut e = ex();
        let r = quotient("R", "a / b", &lacking("/a"), &known("b", 4))
            .evaluate(&mut e)
            .unwrap();
        assert_eq!((r.value, r.not_defined.as_deref()), (None, None));
        assert_eq!(r.missing, BTreeSet::from(["/a".to_owned()]));
        assert_eq!(e.conventions, vec!["R not computed: /a not given"]);
        assert!(e.steps.is_empty());
    }

    #[test]
    fn a_given_term_that_makes_the_ratio_not_defined_wins_over_a_missing_one() {
        let r = quotient("R", "a / b", &lacking("/a"), &known("b", 0))
            .evaluate(&mut ex())
            .unwrap();
        assert_eq!(r.not_defined.as_deref(), Some("b is zero"));
        assert!(r.missing.is_empty());
        let r = both_positive("C", "a / b", &known("a", -1), &lacking("/b"))
            .evaluate(&mut ex())
            .unwrap();
        assert_eq!(r.not_defined.as_deref(), Some("a is negative (-1)"));
    }

    #[test]
    fn composite_prefers_not_defined_then_missing() {
        let mut e = ex();
        let undefined = RatioValue::undefined("x".into());
        let missing = RatioValue::not_computed(&mut e, "m", BTreeSet::from(["/m".to_owned()]));
        let ok = RatioValue::defined(Decimal::ONE);
        let zero = |_: &[Exact], _: &[String]| (Exact::zero(), String::new());
        let r = composite(
            &mut e,
            "C",
            "c",
            &[("m", &missing), ("u", &undefined)],
            zero,
        )
        .unwrap();
        assert_eq!(r.not_defined.as_deref(), Some("u is not defined"));
        let r = composite(&mut e, "C", "c", &[("m", &missing), ("ok", &ok)], zero).unwrap();
        assert_eq!(r.missing, BTreeSet::from(["/m".to_owned()]));
    }

    #[test]
    fn composite_of_a_part_beyond_the_range_is_beyond_the_range_with_every_input() {
        let mut e = ex();
        let big = Decimal::MAX;
        let tiny = Decimal::new(1, 28);
        let beyond = quotient(
            "Q",
            "a / b",
            &Ok(exact_term("a", Exact::of(big), vec!["/a".into()], "x")),
            &Ok(exact_term("b", Exact::of(tiny), vec!["/b".into()], "x")),
        )
        .evaluate(&mut e)
        .unwrap();
        assert_eq!(beyond.value, None);
        assert_eq!(beyond.inputs, ["/a", "/b"]);
        let ok = quotient("P", "c / d", &known("c", 1), &known("d", 2))
            .evaluate(&mut e)
            .unwrap();
        let r = composite(
            &mut e,
            "C",
            "Q + P",
            &[("q", &beyond), ("p", &ok)],
            |x, _| (x[0].add(&x[1]), String::new()),
        )
        .unwrap();
        assert_eq!(r.value, None);
        assert!(r.beyond.is_some());
        assert_eq!(r.inputs, ["/a", "/b", "/c", "/d"]);
        // A part beyond the range enters with its exact value: (MAX / 10^-28) × 10^-28 / 2 is
        // MAX / 2, which fits (R17, R18).
        let tiny_ratio = quotient(
            "T",
            "e / f",
            &Ok(exact_term("e", Exact::of(tiny), vec!["/e".into()], "x")),
            &known("f", 2),
        )
        .evaluate(&mut e)
        .unwrap();
        let r = composite(
            &mut e,
            "P",
            "Q × T",
            &[("q", &beyond), ("t", &tiny_ratio)],
            |x, _| (x[0].mul(&x[1]), String::new()),
        )
        .unwrap();
        assert_eq!(r.value, Some(Decimal::MAX / Decimal::TWO));
        assert!(r.beyond.is_none());
    }

    #[test]
    fn a_composite_is_computed_from_the_exact_parts() {
        // 1/3 + 2/3 is exactly 1; the rounded parts would add to 0.9999999999999999999999999999.
        let mut e = ex();
        let third = quotient("A", "a / b", &known("a", 1), &known("b", 3))
            .evaluate(&mut e)
            .unwrap();
        let two = quotient("B", "c / d", &known("c", 2), &known("d", 3))
            .evaluate(&mut e)
            .unwrap();
        let r = composite(
            &mut e,
            "S",
            "A + B",
            &[("a", &third), ("b", &two)],
            |x, v| (x[0].add(&x[1]), format!("{} + {}", v[0], v[1])),
        )
        .unwrap();
        assert_eq!(r.value, Some(Decimal::ONE));
    }

    /// Mutation run of PR #555 (issue #552, R17, D3): a part whose rounded value is not exact
    /// enters a composite as its expression. By hand: 1/3 and 2/3 have no exact 28-place
    /// decimal, so both are written as their fractions.
    #[test]
    fn a_composite_writes_a_part_not_exact_as_its_expression() {
        let mut e = ex();
        let third = quotient("A", "a / b", &known("a", 1), &known("b", 3))
            .evaluate(&mut e)
            .unwrap();
        let two = quotient("B", "c / d", &known("c", 2), &known("d", 3))
            .evaluate(&mut e)
            .unwrap();
        assert_eq!(third.operand().as_deref(), Some("(1 / 3)"));
        composite(
            &mut e,
            "S",
            "A + B",
            &[("a", &third), ("b", &two)],
            |x, v| (x[0].add(&x[1]), format!("{} + {}", v[0], v[1])),
        )
        .unwrap();
        assert_eq!(e.steps.last().unwrap().formula, "A + B = (1 / 3) + (2 / 3)");
    }

    /// Mutation run of PR #555 (R17, R18): a part rounded to 0 keeps its inputs, so a composite
    /// beyond the range built on it names them. By hand: T = 10^-28 / 4 = 2.5 × 10^-29, below
    /// half of 10^-28, so its value is 0; Q / T = 10 / (2.5 × 10^-29) = 4 × 10^29, above the
    /// largest decimal (about 7.9 × 10^28).
    #[test]
    fn a_part_rounded_to_zero_keeps_its_inputs() {
        let mut e = ex();
        let tiny = Exact::of(Decimal::new(1, 28));
        let t = quotient(
            "T",
            "e / f",
            &Ok(exact_term("e", tiny, vec!["/e".into()], "x")),
            &known("f", 4),
        )
        .evaluate(&mut e)
        .unwrap();
        assert_eq!(t.value, Some(Decimal::ZERO));
        assert_eq!(t.inputs, ["/e", "/f"]);
        let q = quotient("Q", "a / b", &known("a", 10), &known("b", 1))
            .evaluate(&mut e)
            .unwrap();
        let r = composite(&mut e, "C", "Q / T", &[("q", &q), ("t", &t)], |x, _| {
            (x[0].div(&x[1]).unwrap(), String::new())
        })
        .unwrap();
        assert_eq!(r.value, None);
        assert!(r.beyond.is_some());
        assert_eq!(r.inputs, ["/a", "/b", "/e", "/f"]);
    }

    /// Mutation run of PR #555 (debt service, R15): a ratio under a run-time label keeps the
    /// formula, the days and the sign rules of the ratio it labels. By hand: 550 × 360 / 3000
    /// = 66; -1 / 2 = -0.5.
    #[test]
    fn a_labelled_ratio_keeps_the_rules_of_its_ratio() {
        let mut e = ex();
        let dio = DayRatio {
            label: "DIO",
            formula: "inventories × days / cost of sales",
            numerator: known("inventories", 550),
            denominator: known("cost of sales", 3000),
            basis: DayBasis::Days360,
        };
        let r = Labelled("DIO, period 1", &dio).evaluate(&mut e).unwrap();
        assert_eq!(r.value, Some(Decimal::from(66)));
        assert_eq!(e.steps[0].label, "DIO, period 1");
        assert_eq!(
            e.steps[0].formula,
            "inventories × days / cost of sales = 550 × 360 / 3000"
        );
        let cover = both_positive("C", "a / b", &known("a", -1), &known("b", 2));
        let r = Labelled("C, period 1", &cover).evaluate(&mut e).unwrap();
        assert_eq!(r.not_defined.as_deref(), Some("a is negative (-1)"));
        let signed = over_positive("D", "a / b", &known("a", -1), &known("b", 2));
        let r = Labelled("D, period 1", &signed).evaluate(&mut e).unwrap();
        assert_eq!(r.value, Some(Decimal::new(-5, 1)));
    }

    /// Mutation run of PR #555: with closing balances the amount carries the name the ratios
    /// use, whatever the name of the closing term.
    #[test]
    fn a_closing_amount_takes_the_name_of_the_balance() {
        let mut e = ex();
        let b = BalanceBasis::new(Balances::Closing, false, &mut e);
        let t = b
            .resolve(&mut e, "equity", known("closing equity", 5), lacking("/o"))
            .unwrap()
            .unwrap();
        assert_eq!(t.name, "equity");
    }

    #[test]
    fn day_ratio_multiplies_before_dividing() {
        let mut e = ex();
        let r = DayRatio {
            label: "DIO",
            formula: "inventories × days / cost of sales",
            numerator: known("inventories", 550),
            denominator: known("cost of sales", 3000),
            basis: DayBasis::Days360,
        }
        .evaluate(&mut e)
        .unwrap();
        assert_eq!(r.value, Some(Decimal::from(66)));
        assert_eq!(
            e.steps[0].formula,
            "inventories × days / cost of sales = 550 × 360 / 3000"
        );
    }

    #[test]
    fn average_without_opening_lacks_the_opening_amount() {
        let mut e = ex();
        let b = BalanceBasis::new(Balances::Average, false, &mut e);
        let t = b
            .amount(&mut e, "equity", "equity", Some(Decimal::from(2000)), None)
            .unwrap();
        assert_eq!(
            t.unwrap_err(),
            BTreeSet::from(["/opening/equity".to_owned()])
        );
    }

    #[test]
    fn average_is_half_the_sum() {
        let mut e = ex();
        let b = BalanceBasis::new(Balances::Average, true, &mut e);
        let t = b
            .amount(
                &mut e,
                "equity",
                "equity",
                Some(Decimal::from(2000)),
                Some(Decimal::from(1801)),
            )
            .unwrap()
            .unwrap();
        assert_eq!(t.value, Some(Decimal::new(19005, 1)));
    }

    #[test]
    fn nfp_adds_signed_items() {
        let nfp = NfpComposition {
            gross_debt: Some(Decimal::from(2200)),
            cash: Some(Decimal::from(300)),
            other_items: Some(vec![
                NfpOtherItem {
                    name: "leases".into(),
                    amount: Some(Decimal::from(150)),
                },
                NfpOtherItem {
                    name: "derivative assets".into(),
                    amount: Some(Decimal::from(-50)),
                },
            ]),
        };
        let mut e = ex();
        let total = nfp
            .total(&mut e, "closing", "/closing/nfp")
            .unwrap()
            .unwrap();
        assert_eq!(total.value, Some(Decimal::from(2000)));
        assert_eq!(
            e.steps.last().unwrap().formula,
            "gross debt − cash + other items = 2200 − 300 + 150 − 50"
        );
    }

    #[test]
    fn nfp_without_cash_or_an_item_amount_is_not_computed() {
        let nfp = NfpComposition {
            gross_debt: Some(Decimal::from(2200)),
            cash: None,
            other_items: Some(vec![NfpOtherItem {
                name: "leases".into(),
                amount: None,
            }]),
        };
        let missing = nfp.total(&mut ex(), "closing", "/c").unwrap().unwrap_err();
        assert_eq!(
            missing,
            BTreeSet::from(["/c/cash".to_owned(), "/c/other_items/0/amount".to_owned()])
        );
    }

    #[test]
    fn blank_definitions_are_refused_and_absent_ones_are_not() {
        let err = require_definition("ebitda_definition", Some("  \t ")).unwrap_err();
        assert_eq!(err.code(), "FM-E001");
        assert!(require_definition("ebitda_definition", Some("reported")).is_ok());
        assert!(require_definition("ebitda_definition", None).is_ok());
    }

    #[test]
    fn an_amount_without_its_definition_lacks_the_definition() {
        let g = defined_amount("EBITDA", Some(Decimal::TEN), "/e", None, "/d");
        assert_eq!(g.unwrap_err(), BTreeSet::from(["/d".to_owned()]));
        let g = defined_amount("EBITDA", None, "/e", None, "/d");
        assert_eq!(
            g.unwrap_err(),
            BTreeSet::from(["/d".to_owned(), "/e".to_owned()])
        );
    }
}
