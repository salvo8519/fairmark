//! `tv.compare`: several terminal value techniques on one consistent set of inputs
//! (SPEC-0006 R9).
//!
//! Consistency is by construction: the rate of the terminal phase and the growth cap are given
//! once and passed to every technique that uses them, and the basis is declared once; an exit
//! multiple of the other basis is refused (`FM-E019`). The techniques are called through typed
//! functions (ADR 0009), not through the registry.
//!
//! Every row records the version of the technique that produced it. A numerical change in any
//! `tv.*` method therefore requires a new version of `tv.compare` too; a test pins the versions
//! together.

use crate::num::text;
use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::exit_multiple::{ExitMultipleOutput, ExitMultipleTerms};
use super::gordon::GordonTerms;
use super::h_model::HModelTerms;
use super::limited_horizon::{LimitedHorizonOutput, LimitedHorizonTerms};
use super::normalised_income::{NormalisedIncomeOutput, NormalisedIncomeTerms};
use super::value_driver::ValueDriverTerms;
use super::{
    exit_multiple, gordon, h_model, limited_horizon, liquidation, normalised_income, value_driver,
    ExitMultiple, Gordon, GordonOutput, HModel, HModelOutput, LimitedHorizon, Liquidation,
    LiquidationInput, LiquidationOutput, NormalisedIncome, TerminalBasis, ValueDriver,
    ValueDriverOutput, NOT_DISCOUNTED,
};
use crate::error::{FairmarkError, Reason, Result};
use crate::explain::{DefaultApplied, Explain};
use crate::input_checks::check_not_empty;
use crate::method::Method;

/// A technique entry as written in the input: an object with exactly one key, the method id.
///
/// The keys of the entry are read first: a key repeated within the entry, an empty entry and
/// an entry with two distinct keys are refused before any terms are read (version 2, SPEC-0006
/// Decision of 2026-11-08, issue #199; version 1 accepted a repeated key with its last value).
/// Then the terms of the single key are read, with their JSON pointer kept in any error
/// (`/techniques/0/tv.gordon/next_flow`, issue #174).
#[derive(Debug, Clone)]
pub struct TechniqueEntry(pub Technique);

impl Serialize for TechniqueEntry {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}

/// What a technique entry is, for the messages of the entry.
const ONE_KEY: &str = crate::error::CustomRefusal::TechniqueKeys.text();

/// The method ids a technique entry accepts, in the order of [`Technique`].
pub(crate) const TECHNIQUE_IDS: [&str; 7] = [
    Gordon::ID,
    ValueDriver::ID,
    HModel::ID,
    ExitMultiple::ID,
    LimitedHorizon::ID,
    NormalisedIncome::ID,
    Liquidation::ID,
];

impl<'de> Deserialize<'de> for TechniqueEntry {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        d.deserialize_map(EntryVisitor)
    }
}

struct EntryVisitor;

impl<'de> serde::de::Visitor<'de> for EntryVisitor {
    type Value = TechniqueEntry;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("an object with exactly one key, the method id")
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(
        self,
        mut map: A,
    ) -> std::result::Result<TechniqueEntry, A::Error> {
        use serde::de::Error;
        // Numbers keep their exact text in a `Value` (`serde_json` is built with
        // `arbitrary_precision`).
        let mut entries: Vec<(String, serde_json::Value)> = Vec::new();
        while let Some(key) = map.next_key::<String>()? {
            let value = map.next_value()?;
            if entries.iter().any(|(k, _)| *k == key) {
                return Err(A::Error::custom(format!(
                    "{} `{key}`; keep one",
                    crate::error::CustomRefusal::DuplicateKey.text()
                )));
            }
            entries.push((key, value));
        }
        let (id, terms) = match entries.len() {
            0 => return Err(A::Error::custom(format!("{ONE_KEY} (got an empty object)"))),
            1 => entries.remove(0),
            n => {
                // In alphabetical order, never in the order of the input (maintainer decision of
                // 2026-11-17, ADR 0014).
                let mut keys: Vec<&str> = entries.iter().map(|(k, _)| k.as_str()).collect();
                keys.sort_unstable();
                return Err(A::Error::custom(format!(
                    "{ONE_KEY} (got {n} keys: {})",
                    keys.join(", ")
                )));
            }
        };
        let mut entry = serde_json::Map::new();
        entry.insert(id.clone(), terms);
        serde_path_to_error::deserialize(serde_json::Value::Object(entry))
            .map(TechniqueEntry)
            .map_err(|e| {
                // An unknown method id is reported at its key, as `dcf.fcff` reports
                // `/terminal/tv.gordo`.
                let unknown_id = e.path().iter().next().is_none()
                    && e.inner().to_string().starts_with("unknown variant");
                let relative = if unknown_id { vec![id] } else { Vec::new() };
                A::Error::custom(crate::registry::nested_error(&relative, e))
            })
    }
}

/// One technique to compare, named by its method id, with its own terms. The shared rate and
/// growth cap are not repeated here.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub enum Technique {
    /// Stable growth: `growth` and one of `next_flow`, `last_flow`.
    #[serde(rename = "tv.gordon")]
    Gordon(GordonTerms),
    /// Growth from reinvestment: `nopat_next`, `growth`, `ronic`.
    #[serde(rename = "tv.value_driver")]
    ValueDriver(ValueDriverTerms),
    /// Declining growth: `last_flow`, `short_term_growth`, `long_term_growth`, `half_life`.
    #[serde(rename = "tv.h_model")]
    HModel(HModelTerms),
    /// Exit multiple on the basis of the comparison; `next_flow` optional.
    #[serde(rename = "tv.exit_multiple")]
    ExitMultiple(ExitMultipleTerms),
    /// Finite horizon: `flow`, `periods`, optional `growth` and `residual_value`.
    #[serde(rename = "tv.limited_horizon")]
    LimitedHorizon(LimitedHorizonTerms),
    /// Normalised income with its own capitalisation rate and basis (checked).
    #[serde(rename = "tv.normalised_income")]
    NormalisedIncome(NormalisedIncomeTerms),
    /// Liquidation with its declared basis (checked).
    #[serde(rename = "tv.liquidation")]
    Liquidation(LiquidationInput),
}

/// Input of `tv.compare`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CompareInput {
    /// Discount rate of the terminal phase, decimal fraction per period, shared by every
    /// technique that uses a discount rate.
    pub rate: Decimal,
    /// `enterprise` or `equity`: the basis of every terminal value compared. An exit multiple
    /// of the other basis is refused.
    pub basis: TerminalBasis,
    /// Upper bound for the perpetual growth, decimal fraction per period, shared by every
    /// growth-based technique. Default: none, reported as absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth_cap: Option<Decimal>,
    /// Techniques to run, at least one, each an object with exactly one key, the method id:
    /// `{"tv.<name>": {terms}}`. The same technique may appear in more than one entry; a key
    /// repeated within one entry is refused.
    #[schemars(with = "Vec<Technique>", length(min = 1))]
    pub techniques: Vec<TechniqueEntry>,
}

/// The full output of one technique, as its own method returns it.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum TechniqueOutput {
    Gordon(GordonOutput),
    ValueDriver(ValueDriverOutput),
    HModel(HModelOutput),
    ExitMultiple(ExitMultipleOutput),
    LimitedHorizon(LimitedHorizonOutput),
    NormalisedIncome(NormalisedIncomeOutput),
    Liquidation(LiquidationOutput),
}

/// One row of the comparison.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ComparedTechnique {
    /// Method id of the technique, for example `tv.gordon`.
    pub method: String,
    /// Version of the technique's method that produced this row.
    pub method_version: String,
    /// Terminal value at N, not discounted, in currency units.
    pub terminal_value: Decimal,
    /// The technique's own output, with its implied assumptions.
    pub output: TechniqueOutput,
}

/// Output of `tv.compare`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct CompareOutput {
    /// The basis of every terminal value in `results`.
    pub basis: TerminalBasis,
    /// One row per technique, in the order requested.
    pub results: Vec<ComparedTechnique>,
}

/// The method id of a technique, its key in `techniques`.
fn technique_id(t: &Technique) -> &'static str {
    match t {
        Technique::Gordon(_) => Gordon::ID,
        Technique::ValueDriver(_) => ValueDriver::ID,
        Technique::HModel(_) => HModel::ID,
        Technique::ExitMultiple(_) => ExitMultiple::ID,
        Technique::LimitedHorizon(_) => LimitedHorizon::ID,
        Technique::NormalisedIncome(_) => NormalisedIncome::ID,
        Technique::Liquidation(_) => Liquidation::ID,
    }
}

/// Whether the technique uses the shared rate: `tv.normalised_income` has its own
/// capitalisation rate, `tv.liquidation` none, and `tv.exit_multiple` uses it only to imply a
/// growth from `next_flow`.
fn uses_rate(t: &Technique) -> bool {
    match t {
        Technique::NormalisedIncome(_) | Technique::Liquidation(_) => false,
        Technique::ExitMultiple(terms) => terms.next_flow.is_some(),
        _ => true,
    }
}

/// The report of R13 for technique `k` beyond the decimal range (SPEC-0015 decision D27 (1),
/// as in the DCF): the shared `/rate` first when the technique uses it, then the fields the
/// technique names, under `/techniques/k/<id>`, or else the technique. Every other error is
/// returned unchanged.
fn beyond_range(e: FairmarkError, k: usize, t: &Technique) -> FairmarkError {
    let at = format!("/techniques/{k}/{}", technique_id(t));
    super::technique_beyond_range(
        e,
        uses_rate(t).then_some("/rate"),
        std::slice::from_ref(&at),
        |p| match p {
            "/rate" | "/growth_cap" => p.to_owned(),
            p => format!("{at}{p}"),
        },
    )
}

/// An error of technique `k`, located in the input of the comparison: a field of the
/// technique under `/techniques/k/<id>`; the shared `rate` and `growth_cap` stay at the root;
/// an error without a field is located at the technique.
fn in_technique(e: FairmarkError, k: usize, t: &Technique) -> FairmarkError {
    if matches!(e, FairmarkError::Several(_)) {
        let mut found = crate::error::Found::new();
        for one in e.into_errors() {
            found.push(in_technique(one, k, t));
        }
        return found.into_error();
    }
    let at = format!("/techniques/{k}/{}", technique_id(t));
    match e.details().pointer.as_deref() {
        None => e.located(at),
        Some(p) if p.starts_with("/techniques/") => e,
        // The shared fields stay at the root; the technique's own move under its entry, and a
        // message that names the field names its new pointer.
        Some(field) => {
            let place = |p: &str| match p {
                "/rate" | "/growth_cap" => p.to_owned(),
                p if p.starts_with("/techniques/") => p.to_owned(),
                p => format!("{at}{p}"),
            };
            let (field, moved) = (field.to_owned(), place(field));
            e.map_pointers(&place)
                .map_message(&|m| super::with_pointer(m, &field, &moved))
        }
    }
}

/// The refusal of a technique of another basis than the comparison (decision 2), if any.
fn basis_error(t: &Technique, basis: TerminalBasis, position: usize) -> Option<FairmarkError> {
    match t {
        Technique::ExitMultiple(terms) if terms.metric.basis() != basis => Some(
            FairmarkError::MixedBasis(format!(
                "technique [{position}] tv.exit_multiple uses {} ({}, {} basis) in a \
                    comparison declared on the {} basis",
                terms.metric.name(),
                terms.metric.multiple_name(),
                terms.metric.basis().name(),
                basis.name()
            ))
            .at(
                format!("/techniques/{}/tv.exit_multiple/metric", position - 1),
                Reason::Conflict,
            )
            .between([
                format!("/techniques/{}/tv.exit_multiple/metric", position - 1),
                "/basis".to_owned(),
            ]),
        ),
        Technique::NormalisedIncome(terms) if terms.basis != basis => Some(
            FairmarkError::MixedBasis(format!(
                "technique [{position}] tv.normalised_income is declared on the {} basis in \
                    a comparison declared on the {} basis",
                terms.basis.name(),
                basis.name()
            ))
            .at(
                format!("/techniques/{}/tv.normalised_income/basis", position - 1),
                Reason::Conflict,
            )
            .between([
                format!("/techniques/{}/tv.normalised_income/basis", position - 1),
                "/basis".to_owned(),
            ]),
        ),
        Technique::Liquidation(input) if input.basis != basis => Some(
            FairmarkError::MixedBasis(format!(
                "technique [{position}] tv.liquidation is declared on the {} basis in a \
                    comparison declared on the {} basis",
                input.basis.name(),
                basis.name()
            ))
            .at(
                format!("/techniques/{}/tv.liquidation/basis", position - 1),
                Reason::Conflict,
            )
            .between([
                format!("/techniques/{}/tv.liquidation/basis", position - 1),
                "/basis".to_owned(),
            ]),
        ),
        _ => None,
    }
}

/// The checks of technique `t` with the shared inputs, without computing it: its basis, then
/// the checks of its own method (ADR 0014 G5).
fn check_technique(
    t: &Technique,
    rate: Decimal,
    cap: Option<Decimal>,
    basis: TerminalBasis,
    position: usize,
) -> Result<()> {
    // The basis and the technique's own terms are checked apart: neither hides the other.
    let mut found = crate::error::Found::new();
    if let Some(e) = basis_error(t, basis, position) {
        found.push(e);
    }
    let checked = match t {
        Technique::Gordon(terms) => super::gordon::check(&terms.with(rate, cap)),
        Technique::ValueDriver(terms) => super::value_driver::check(&terms.with(rate, cap)),
        Technique::HModel(terms) => super::h_model::check(&terms.with(rate, cap)),
        Technique::ExitMultiple(terms) => super::exit_multiple::check(&terms.with(rate, cap)),
        Technique::LimitedHorizon(terms) => super::limited_horizon::check(&terms.with(rate, cap)),
        Technique::NormalisedIncome(terms) => super::normalised_income::check(&terms.with(cap)),
        Technique::Liquidation(input) => super::liquidation::check(input),
    };
    found.check(checked.map_err(super::into_error));
    found.finish()
}

/// Every input error of a comparison, without computing any technique.
fn check_compare(input: &CompareInput) -> Result<()> {
    check_not_empty(input.techniques.is_empty(), "/techniques", "technique")?;
    let mut errors = Vec::new();
    for (k, t) in input.techniques.iter().enumerate() {
        if let Err(e) = check_technique(&t.0, input.rate, input.growth_cap, input.basis, k + 1)
            .map_err(|e| in_technique(e, k, &t.0))
        {
            errors.extend(e.into_errors());
        }
    }
    finish(errors)
}

/// The errors of the techniques, collected: the shared rate refused by a technique that checks
/// its range is refused for all, so a check that compares a term with it is skipped (ADR 0014
/// G5, a check that needs a refused input; code review of #371).
fn finish(errors: Vec<FairmarkError>) -> Result<()> {
    let rate_refused = errors
        .iter()
        .any(|e| e.is_input_error() && e.details().pointer.as_deref() == Some("/rate"));
    let mut found = crate::error::Found::new();
    for e in errors {
        let d = e.details();
        let compares =
            d.pointer.as_deref() != Some("/rate") && d.declared().iter().any(|p| p == "/rate");
        if !(rate_refused && compares) {
            found.push(e);
        }
    }
    found.finish()
}

/// Runs one technique with the shared inputs; returns its id, value, output and explain.
fn run_one(
    t: &Technique,
    rate: Decimal,
    cap: Option<Decimal>,
    basis: TerminalBasis,
    position: usize,
) -> Result<(
    &'static str,
    &'static str,
    Decimal,
    TechniqueOutput,
    Explain,
)> {
    if basis_error(t, basis, position).is_some() {
        // A technique of another basis is not computed; its own terms are reported with the
        // basis, as the validation reports them.
        return Err(check_technique(t, rate, cap, basis, position)
            .err()
            .unwrap_or(FairmarkError::Internal("basis refusal recorded no error")));
    }
    Ok(match t {
        Technique::Gordon(terms) => {
            let (o, ex) = gordon(&terms.with(rate, cap))?;
            (
                Gordon::ID,
                Gordon::VERSION,
                o.terminal_value,
                TechniqueOutput::Gordon(o),
                ex,
            )
        }
        Technique::ValueDriver(terms) => {
            let (o, ex) = value_driver(&terms.with(rate, cap))?;
            let tv = o.terminal_value;
            (
                ValueDriver::ID,
                ValueDriver::VERSION,
                tv,
                TechniqueOutput::ValueDriver(o),
                ex,
            )
        }
        Technique::HModel(terms) => {
            let (o, ex) = h_model(&terms.with(rate, cap))?;
            (
                HModel::ID,
                HModel::VERSION,
                o.terminal_value,
                TechniqueOutput::HModel(o),
                ex,
            )
        }
        Technique::ExitMultiple(terms) => {
            let (o, ex) = exit_multiple(&terms.with(rate, cap))?;
            let tv = o.terminal_value;
            (
                ExitMultiple::ID,
                ExitMultiple::VERSION,
                tv,
                TechniqueOutput::ExitMultiple(o),
                ex,
            )
        }
        Technique::LimitedHorizon(terms) => {
            let (o, ex) = limited_horizon(&terms.with(rate, cap))?;
            let tv = o.terminal_value;
            (
                LimitedHorizon::ID,
                LimitedHorizon::VERSION,
                tv,
                TechniqueOutput::LimitedHorizon(o),
                ex,
            )
        }
        Technique::NormalisedIncome(terms) => {
            let (o, ex) = normalised_income(&terms.with(cap))?;
            let tv = o.terminal_value;
            (
                NormalisedIncome::ID,
                NormalisedIncome::VERSION,
                tv,
                TechniqueOutput::NormalisedIncome(o),
                ex,
            )
        }
        Technique::Liquidation(input) => {
            let (o, ex) = liquidation(input)?;
            let tv = o.terminal_value;
            (
                Liquidation::ID,
                Liquidation::VERSION,
                tv,
                TechniqueOutput::Liquidation(o),
                ex,
            )
        }
    })
}

/// Runs every technique on the shared inputs and returns the terminal values side by side.
pub fn compare(input: &CompareInput) -> Result<(CompareOutput, Explain)> {
    check_not_empty(input.techniques.is_empty(), "/techniques", "technique")?;
    let (r, cap, basis) = (input.rate, input.growth_cap, input.basis);
    let mut ex = Explain::new(
        "each technique computed by its own method on the shared rate, growth cap and basis",
    );
    ex.convention(NOT_DISCOUNTED);
    ex.convention(format!(
        "basis: {} (declared; every terminal value compared is on this basis)",
        basis.name()
    ));
    ex.convention(format!(
        "shared rate {r} per period for every technique that uses a discount rate; \
        tv.normalised_income keeps its own capitalisation rate, which is not the shared \
        discount rate",
        r = text(r)
    ));
    ex.convention(match cap {
        Some(c) => format!(
            "shared growth cap {c} for every growth-based technique",
            c = text(c)
        ),
        None => "growth cap: none given (not checked)".to_owned(),
    });
    let has = |f: fn(&Technique) -> bool| input.techniques.iter().any(|t| f(&t.0));
    if cap.is_some() && has(|t| matches!(t, Technique::ExitMultiple(e) if e.next_flow.is_none())) {
        ex.convention(
            "tv.exit_multiple without next_flow: no implied growth, so not checked against the \
            growth cap",
        );
    }
    // Every technique is run before any is reported: the errors of all of them are reported
    // together (ADR 0014 G5), each located at its technique.
    let mut errors = Vec::new();
    let mut runs = Vec::with_capacity(input.techniques.len());
    for (k, t) in input.techniques.iter().enumerate() {
        let run = run_one(&t.0, r, cap, basis, k + 1)
            .map_err(|e| in_technique(beyond_range(e, k, &t.0), k, &t.0));
        match run {
            Ok(run) => runs.push(run),
            Err(e) => errors.extend(e.into_errors()),
        }
    }
    finish(errors)?;
    let mut results = Vec::with_capacity(input.techniques.len());
    for (k, (id, version, tv, output, inner)) in runs.into_iter().enumerate() {
        let position = k + 1;
        for c in inner.conventions {
            if c != NOT_DISCOUNTED {
                ex.convention(format!("[{position}] {id}: {c}"));
            }
        }
        for s in inner.steps {
            ex.step(
                format!("[{position}] {id}: {}", s.label),
                s.formula,
                s.value,
            );
        }
        results.push(ComparedTechnique {
            method: id.to_owned(),
            method_version: version.to_owned(),
            terminal_value: tv,
            output,
        });
    }
    Ok((CompareOutput { basis, results }, ex))
}

/// `tv.compare`: see the methodology page.
pub struct Compare;

impl Method for Compare {
    const ID: &'static str = "tv.compare";
    const TITLE: &'static str = "Terminal value, comparison of techniques";
    const DESCRIPTION: &'static str =
        "Runs several terminal value techniques on one rate, growth cap and basis and returns \
        each terminal value at the horizon N with its implied assumptions, side by side.";
    // Version 2 (SPEC-0006 Decision of 2026-11-08, issue #199): a key repeated within one
    // technique entry is refused instead of keeping its last value. Version 4 (SPEC-0015
    // decision D5): it runs `tv.limited_horizon`, which moves to version 3.
    const VERSION: &'static str = "5";
    type Input = CompareInput;
    type Output = CompareOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check_compare(input)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        compare(input)
    }

    /// The defaults of each technique's terms not given (the growth and the residual value of
    /// `tv.limited_horizon`), at their pointers in `techniques`: reported, not written into the
    /// input (issue #604).
    fn apply_defaults(input: &mut Self::Input) -> Vec<DefaultApplied> {
        input
            .techniques
            .iter()
            .enumerate()
            .flat_map(|(i, entry)| match &entry.0 {
                Technique::LimitedHorizon(terms) => super::limited_horizon::defaults(
                    &terms.growth,
                    &terms.residual_value,
                    &format!("/techniques/{i}/{}", LimitedHorizon::ID),
                ),
                _ => Vec::new(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tv::d;
    use crate::tv::exit_multiple::MultipleMetric;

    fn gordon_terms() -> Technique {
        Technique::Gordon(GordonTerms {
            growth: d("0.02"),
            next_flow: Some(d("100")),
            last_flow: None,
        })
    }

    fn exit(metric: MultipleMetric) -> Technique {
        Technique::ExitMultiple(ExitMultipleTerms {
            multiple: d("10"),
            metric,
            metric_value: d("100"),
            next_flow: None,
        })
    }

    fn input(techniques: Vec<Technique>, basis: TerminalBasis) -> CompareInput {
        CompareInput {
            rate: d("0.1"),
            basis,
            growth_cap: Some(d("0.03")),
            techniques: techniques.into_iter().map(TechniqueEntry).collect(),
        }
    }

    /// A numerical change in any technique requires a new version of `tv.compare`: when one
    /// of these versions changes, bump `Compare::VERSION` and update this list.
    #[test]
    fn technique_versions_are_pinned_with_the_compare_version() {
        let versions = [
            (Gordon::ID, Gordon::VERSION),
            (ValueDriver::ID, ValueDriver::VERSION),
            (HModel::ID, HModel::VERSION),
            (ExitMultiple::ID, ExitMultiple::VERSION),
            (LimitedHorizon::ID, LimitedHorizon::VERSION),
            (NormalisedIncome::ID, NormalisedIncome::VERSION),
            (Liquidation::ID, Liquidation::VERSION),
            (Compare::ID, Compare::VERSION),
        ];
        assert_eq!(
            versions,
            [
                ("tv.gordon", "3"),
                ("tv.value_driver", "3"),
                ("tv.h_model", "3"),
                ("tv.exit_multiple", "2"),
                ("tv.limited_horizon", "3"),
                ("tv.normalised_income", "3"),
                ("tv.liquidation", "3"),
                ("tv.compare", "5"),
            ]
        );
    }

    #[test]
    fn an_entry_with_two_keys_gets_a_clear_message() {
        let json = r#"{"rate": "0.1", "basis": "enterprise", "techniques": [
            {"tv.gordon": {"growth": "0", "next_flow": 1}, "tv.h_model": {}}]}"#;
        let err = crate::run("tv.compare", json).unwrap_err();
        assert_eq!(err.code(), "FM-E001");
        let report = err.to_report();
        assert!(
            report
                .errors
                .iter()
                .any(|e| e.message.contains("exactly one key")),
            "{err}"
        );
    }

    #[test]
    fn rows_record_the_technique_version() {
        let (out, _) = compare(&input(vec![gordon_terms()], TerminalBasis::Enterprise)).unwrap();
        assert_eq!(out.results[0].method_version, Gordon::VERSION);
    }

    #[test]
    fn each_row_equals_its_method_run_alone() {
        let (out, ex) = compare(&input(
            vec![gordon_terms(), exit(MultipleMetric::Ebit)],
            TerminalBasis::Enterprise,
        ))
        .unwrap();
        assert_eq!(out.results[0].terminal_value, d("1250"));
        assert_eq!(out.results[1].terminal_value, d("1000"));
        assert!(ex.steps[0].label.starts_with("[1] tv.gordon: "));
        assert!(ex
            .conventions
            .iter()
            .any(|c| c == "[1] tv.gordon: growth 0.02 respects the growth cap 0.03"));
    }

    #[test]
    fn bases_are_never_mixed() {
        let err = compare(&input(
            vec![gordon_terms(), exit(MultipleMetric::Earnings)],
            TerminalBasis::Enterprise,
        ))
        .unwrap_err();
        assert_eq!(err.code(), "FM-E019");
        let err = compare(&input(
            vec![exit(MultipleMetric::Revenue)],
            TerminalBasis::Equity,
        ))
        .unwrap_err();
        assert_eq!(err.code(), "FM-E019");
    }

    /// Decision of 2026-11-08: normalised income declares its basis and is checked like the
    /// multiples.
    #[test]
    fn normalised_income_of_the_other_basis_is_refused() {
        let ni = |basis| {
            Technique::NormalisedIncome(NormalisedIncomeTerms {
                income: d("95"),
                capitalisation_rate: d("0.11"),
                basis,
                growth: None,
            })
        };
        let err = compare(&input(
            vec![gordon_terms(), ni(TerminalBasis::Equity)],
            TerminalBasis::Enterprise,
        ))
        .unwrap_err();
        assert_eq!(err.code(), "FM-E019");
        assert!(compare(&input(
            vec![ni(TerminalBasis::Equity), exit(MultipleMetric::BookValue)],
            TerminalBasis::Equity,
        ))
        .is_ok());
    }

    /// Decided under the maintainer's instruction of 2026-11-08: liquidation declares its basis.
    #[test]
    fn liquidation_of_the_other_basis_is_refused() {
        let liq = Technique::Liquidation(LiquidationInput {
            assets: vec![crate::tv::Line {
                label: "Land".to_owned(),
                value: d("800"),
            }],
            liabilities: vec![],
            liquidation_costs: vec![],
            tax_on_gains: d("0"),
            basis: TerminalBasis::Equity,
        });
        let err = compare(&input(vec![liq], TerminalBasis::Enterprise)).unwrap_err();
        assert_eq!(err.code(), "FM-E019");
    }

    #[test]
    fn an_empty_list_is_refused() {
        let err = compare(&input(vec![], TerminalBasis::Equity)).unwrap_err();
        assert_eq!(err.code(), "FM-E001");
    }
}
