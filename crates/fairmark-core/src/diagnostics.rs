//! The `diagnostics` block of the result envelope (ADR 0014 G4; SPEC-0012): what the result
//! does not contain (`not_computed`), what the reader could miss (`warnings`, with stable codes)
//! and what was verified (`checks`).
//!
//! A method writes its diagnostics through [`crate::explain::Explain`] while it computes:
//! [`Explain::warn`](crate::explain::Explain::warn) records a warning and its echo in the
//! conventions in one call, so that the two cannot diverge (R9);
//! [`Explain::not_computed`](crate::explain::Explain::not_computed) and
//! [`Explain::checks`](crate::explain::Explain::checks) hand over the lists of a method that
//! computes from partial input. The registry moves them into the envelope.
//!
//! Every warning code is declared once below, as `Variant = "FM-Wnnn"`, documented in
//! `docs/en/reference/warnings.md`, and never reused or renumbered (decision 3 of SPEC-0012); a
//! test reads this file and the catalogue and checks that they agree (R16).

use std::borrow::Cow;
use std::cmp::Ordering;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// What the result does not contain, what the reader could miss and what was verified (ADR
/// 0014 G4). Every list is always present, empty when there is nothing to report.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Diagnostics {
    /// The outputs not computed, one entry per output, ordered by `pointer` (array indices
    /// compared as numbers); empty when every output is computed.
    pub not_computed: Vec<NotComputed>,
    /// The warnings of the catalogue (`docs/en/reference/warnings.md`), in the order of their
    /// echo in `explain.conventions`; empty when nothing is warned.
    pub warnings: Vec<Warning>,
    /// Every relation the method verified or could not verify, ordered by result block, then by
    /// `id`; empty for a method without checks.
    pub checks: Vec<Check>,
}

/// Why an output is not computed. Values may be added, never renamed (ADR 0014 G8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReasonCode {
    /// An input it needs is not given; `missing_any_of` lists the inputs that make it
    /// computable.
    MissingInput,
    /// A treatment or a choice must be given; `permitted` lists the values to choose from.
    ChoiceRequired,
    /// A given term makes the output not defined, for example a ratio over a negative equity.
    NotDefined,
    /// No input could supply it in the form given, for example a statutory output of an entry
    /// given in reclassified form.
    NotApplicable,
    /// Its value exceeds the decimal range, about 7.9 × 10^28 in absolute value, while the
    /// other outputs fit (SPEC-0015 R14, decisions D1, D2, D22, D26 and D27);
    /// `inputs_to_change_pointers` lists the inputs given whose change can bring it into the
    /// range.
    OutOfRange,
    /// Its value fits the decimal range, but its rounding as requested is not exactly
    /// representable in the decimal type (28 to 29 significant digits), for example a value of
    /// 28 integer digits rounded to 4 decimal places (SPEC-0012 decision 16, R21). Nothing is
    /// missing and no input is named: the reason says what does not fit.
    NotRepresentable,
}

/// A choice the analyst must make for an output to be computed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Permitted {
    /// JSON pointer of the input to give, from the root of the input sent.
    pub pointer: String,
    /// Its permitted values.
    pub values: Vec<String>,
}

/// An output not computed, and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NotComputed {
    /// JSON pointer of the output, from the root of the result envelope (`/value/...`).
    pub pointer: String,
    /// Why it is not computed.
    pub reason_code: ReasonCode,
    /// The reason in one sentence, in English; guidance, not contract.
    pub reason: String,
    /// Alternative sets of input pointers, from the root of the input sent: any one set given
    /// makes the output computable. Empty for `not_defined`, `not_applicable`, `out_of_range`
    /// and `not_representable`.
    pub missing_any_of: Vec<Vec<String>>,
    /// The choices to make for `choice_required`; empty otherwise.
    pub permitted: Vec<Permitted>,
    /// JSON pointers, from the root of the input sent, of the inputs given whose change can
    /// bring the output into the decimal range. Written only with the reason code
    /// `out_of_range`, where it is never empty; absent with every other reason code
    /// (SPEC-0015 R14, decision D6).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs_to_change_pointers: Vec<String>,
}

/// The status of a relation. Values may be added, never renamed (ADR 0014 G8). A relation that
/// fails is an error (`FM-E026`), never a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    /// Both sides given and equal.
    Reconciled,
    /// A side is missing: the relation could not be checked.
    NotChecked,
}

/// One relation the method verified.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Check {
    /// The relation id, snake_case, documented on the methodology page of the method.
    pub id: String,
    /// `reconciled` or `not_checked`.
    pub status: CheckStatus,
    /// JSON pointer of the result block the check belongs to, from the root of the result
    /// envelope, for example `/value/years/0`.
    pub pointer: String,
    /// JSON pointers of the inputs on both sides of the relation, from the root of the input
    /// sent, as read; empty when the sides are computed outputs.
    pub pointers: Vec<String>,
}

/// A condition the reader could miss (ADR 0014 G4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Warning {
    /// The code of the condition, documented in `docs/en/reference/warnings.md`.
    pub code: WarningCode,
    /// JSON pointer of the field the warning concerns, from the root its catalogue entry states:
    /// the input sent, or the result envelope when it is `/value` or starts with `/value/`; null
    /// only where the catalogue entry says so.
    pub pointer: Option<String>,
    /// The warning in one sentence, in English; guidance, not contract.
    pub message: String,
}

/// The root a warning pointer is written from (catalogue column "Pointer root").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PointerRoot {
    /// The input the client sent (inside an analysis, under `/base_input`).
    Input,
    /// The result envelope (`/value/...`).
    Envelope,
}

/// A doc comment joined into one line: each of its lines starts with the space after `///`, which
/// separates it from the line before; the first is dropped.
const fn doc_text(doc: &'static str) -> &'static str {
    match doc.as_bytes().split_first() {
        Some((b' ', rest)) => match std::str::from_utf8(rest) {
            Ok(text) => text,
            Err(_) => panic!("a doc comment is UTF-8"),
        },
        _ => doc,
    }
}

/// Declares the warning codes: one line `Variant = "FM-Wnnn",` each, read by the catalogue
/// test (R16), after the doc comment that states the meaning of the code.
macro_rules! warning_codes {
    ($($(#[doc = $doc:literal])+ $variant:ident = $code:literal,)+) => {
        /// The code of a warning of the catalogue (`docs/en/reference/warnings.md`): `FM-W`
        /// and three digits, never reused or renumbered. A new condition takes the next free
        /// code, which is additive (ADR 0014 G8).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum WarningCode {
            $($(#[doc = $doc])+ $variant,)+
        }

        impl WarningCode {
            /// Every code, in the order of the catalogue.
            pub const ALL: &'static [WarningCode] = &[$(WarningCode::$variant),+];

            /// The code as written in a result, for example `FM-W001`.
            pub const fn code(self) -> &'static str {
                match self {
                    $(WarningCode::$variant => $code,)+
                }
            }

            /// What the warning means: its doc comment, the meaning of its entry in the code
            /// catalogue (`codes.rs`), written only here.
            pub const fn meaning(self) -> &'static str {
                match self {
                    $(WarningCode::$variant => doc_text(concat!($($doc),+)),)+
                }
            }
        }
    };
}

warning_codes! {
    /// A decimal of the input has more digits than a decimal holds and is rounded as it is read
    /// (ADR 0014 G7)
    RoundedOnReading = "FM-W001",
    /// The base value is negative, so a positive growth makes the values more negative
    NegativeBaseValue = "FM-W002",
    /// A growth is applied to a negative flow, once per period
    GrowthOnNegativeFlow = "FM-W003",
    /// The nominal perpetual growth is below the expected inflation of the terminal phase
    PerpetualGrowthBelowInflation = "FM-W004",
    /// No terminal value is included, given or by default
    NoTerminalValue = "FM-W005",
    /// A given terminal value is negative
    NegativeGivenTerminalValue = "FM-W006",
    /// The terminal value is negative, or its weight falls outside 0 to 1, so the weight is not
    /// meaningful as a share of the value; inside an analysis other than goal seek the pointer
    /// is `null`, because the result it names is not returned
    TerminalValueWeightNotMeaningful = "FM-W007",
    /// The growth of a generated last stage differs from the perpetual growth
    LastGrowthDiffersFromPerpetualGrowth = "FM-W008",
    /// A price at a date (exit multiple, liquidation, residual value, given value) is discounted at
    /// N − 0.5
    PriceAtDateDiscountedAtHalfPeriod = "FM-W009",
    /// Under mid-period timing a perpetuity-growth terminal value is discounted at N
    PerpetuityDiscountedAtHorizon = "FM-W010",
    /// The equity value is negative; inside an analysis other than goal seek the pointer is
    /// `null`, because the result it names is not returned
    NegativeEquityValue = "FM-W011",
    /// No net financial position given: zero is subtracted
    NoNetFinancialPosition = "FM-W012",
    /// No other items of a net financial position given: the default `[]` is applied, so no
    /// other item enters the net financial position
    NoOtherItemsOfNetFinancialPosition = "FM-W013",
    /// No reserve balance given: the LLCR assumes no reserve account; when the LLCR is not
    /// defined (debt outstanding zero or negative) the message says that the assumption changes
    /// no number
    NoReserveBalance = "FM-W014",
    /// A non-zero B10 c or B10 d is placed below EBITDA by the default treatment `operating`
    WriteDownBelowEbitdaByDefault = "FM-W015",
    /// The method an analysis evaluates is `preview` (ADR 0012)
    EvaluatedMethodPreview = "FM-W016",
    /// A value of the input arrived at the adapter as a binary floating-point number: a Python
    /// `float` given to the SDK, or a JSON number a client library read as a float, so digits
    /// beyond about 17 may be lost; reported on every Python channel given Python values (the
    /// SDK, function calling given a mapping, and LangChain); the MCP server reads its
    /// arguments from the request text and never receives a float (ADR 0022)
    ArrivedAsBinaryFloat = "FM-W017",
    /// A decimal string of an amount field is written as one Italian thousands group (for
    /// example `12.500`): it is read with the point as the decimal separator (12.5), as the
    /// standard number format reads it, and the warning gives the value an Italian reading would
    /// give (12500); rates, betas, multiples, factors and counts never raise it
    ItalianThousandsGroup = "FM-W018",
    /// The flows of the first or the last date of `tvm.xmirr` net to zero: the date still sets
    /// the time origin or the horizon, as a leading or trailing zero period does in `tvm.mirr`,
    /// and lengthens the time over which the rate is measured, which moves the XMIRR towards the
    /// finance rate (an earlier origin) or the reinvestment rate (a later horizon)
    ZeroNetFlowAtEndDate = "FM-W019",
    /// Under the `zero` treatment the interest tax shield of a period is below t × interest
    /// expense (EBIT below the interest, or negative), while a discount rate built with a full
    /// shield (Kd × (1 − t), a beta relevered with (1 − t)) assumes it in every period
    LimitedInterestTaxShield = "FM-W020",
    /// A `linear_decline` stage has a growth that rises (`to_growth` above `from_growth`): it is
    /// computed as given
    GrowthRisesInLinearDecline = "FM-W021",
    /// The number of instalments of `loans.number_of_instalments` is the mathematical one, the
    /// first whose amount owed does not exceed the instalment, but the declaration does not
    /// determine it: the instalments within e_A of the one given (half a unit of the places
    /// declared with `rounding.decimal_places` and `rounding.mode`, or of the analytical scale)
    /// and the rates the rate given allows repay the loan in a fractional number of instalments
    /// whose interval holds more than one whole number (n_hi above n_lo), or the interval cannot
    /// decide it: its slow corner does not repay the loan, or needs more than the instalments
    /// allowed
    NumberOfInstalmentsDependsOnLastDigit = "FM-W022",
    /// The periodic rate of a loan method is below zero: the interest is negative, so the total
    /// interest is below zero and a principal portion can exceed its instalment, and a present
    /// value at that rate weighs later amounts more than earlier ones; the result is computed as
    /// given
    NegativeLoanRate = "FM-W024",
    /// The last instalment of `loans.number_of_instalments` is only the residual of the declared
    /// rounding of the instalment: with the final adjustment the contract has one instalment
    /// less, whose last instalment the message gives; the count returned is the mathematical
    /// one; see `loans.amortisation_schedule` for the plan of the contract
    LastInstalmentIsRoundingResidual = "FM-W025",
}

impl WarningCode {
    /// The root its pointer is written from (catalogue column "Pointer root").
    pub const fn root(self) -> PointerRoot {
        match self {
            WarningCode::TerminalValueWeightNotMeaningful | WarningCode::NegativeEquityValue => {
                PointerRoot::Envelope
            }
            _ => PointerRoot::Input,
        }
    }

    /// The code written as `text`, if it is one of the catalogue.
    pub fn from_code(text: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|c| c.code() == text)
    }
}

impl std::fmt::Display for WarningCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

impl Serialize for WarningCode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.code())
    }
}

impl<'de> Deserialize<'de> for WarningCode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::from_code(&text)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown warning code {text}")))
    }
}

impl JsonSchema for WarningCode {
    fn schema_name() -> Cow<'static, str> {
        "WarningCode".into()
    }

    /// A pattern, not an enumeration: a code added by a later release is additive (ADR 0014
    /// G8), and clients accept codes they do not know.
    /// It names the catalogue (SPEC-0014 R18) with `x-fairmark-codes`, which constrains nothing.
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        let mut schema = crate::codes::code_schema(crate::codes::CodeKind::Warning);
        schema.insert(
            "description".to_owned(),
            "The code of a warning: FM-W and three digits, documented in \
             docs/en/reference/warnings.md, never reused or renumbered. Clients accept codes \
             they do not know."
                .into(),
        );
        schema
    }
}

/// The echo of a warning in `explain.conventions` (R9): `warning FM-Wnnn: <message>`.
pub(crate) fn echo(code: WarningCode, message: &str) -> String {
    format!("warning {code}: {message}")
}

/// True when a convention text reads as a warning, which only [`echo`] may write (R16).
pub(crate) fn is_warning_text(text: &str) -> bool {
    text.get(..7)
        .is_some_and(|head| head.eq_ignore_ascii_case("warning"))
}

/// The reason of every output not computed because an input it needs is not given, the same
/// for every method (SPEC-0012 R5).
pub(crate) const MISSING_INPUT_REASON: &str =
    "an input it needs is not given; a missing input is never taken as zero";

/// Order of JSON pointers in every list of the result (R13): token by token, array indices
/// compared as numbers and before names (`/periods/2` before `/periods/10`). A token is an
/// array index only as RFC 6901 writes one: `0`, or digits without a leading zero; `01` is a
/// name.
pub(crate) fn pointer_cmp(a: &str, b: &str) -> Ordering {
    fn key(t: &str) -> (u8, u64, &str) {
        let index = t == "0" || (t.bytes().all(|c| c.is_ascii_digit()) && !t.starts_with('0'));
        match t.parse::<u64>() {
            Ok(n) if index && !t.is_empty() => (0, n, ""),
            _ => (1, 0, t),
        }
    }
    a.split('/').map(key).cmp(b.split('/').map(key))
}

/// True when `pointer` is from the root of the result envelope: `/value` or a pointer starting
/// with `/value/` (not `/values`).
pub(crate) fn is_result_pointer(pointer: &str) -> bool {
    pointer
        .strip_prefix("/value")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// A result pointer of an evaluated method (`/value` or `/value/...`), rebased under `inner`
/// (`/value/inner_value`); `None` when it is not a result pointer.
fn rebased(pointer: &str, inner: &str) -> Option<String> {
    is_result_pointer(pointer).then(|| format!("{inner}{}", &pointer["/value".len()..]))
}

impl Warning {
    /// The warning of an evaluated method as reported by the analysis that evaluated it (R14):
    /// an input pointer located by `input` (SPEC-0008 R24: the field of the analysis that gave
    /// the value, otherwise under `/base_input`); a result pointer under `result`
    /// (`/value/inner_value`) when the analysis returns the inner value, otherwise null, as the
    /// catalogue states for the codes whose root is the result. The message gains `clause`, which
    /// names the input it refers to (SPEC-0008 R26, R28).
    pub(crate) fn nested(
        &self,
        input: &dyn Fn(&str) -> String,
        clause: &str,
        result: Option<&str>,
    ) -> Self {
        let pointer = self
            .pointer
            .as_deref()
            .and_then(|p| match self.code.root() {
                PointerRoot::Input => Some(input(p)),
                PointerRoot::Envelope => result.and_then(|r| rebased(p, r)),
            });
        Self {
            code: self.code,
            pointer,
            message: format!("{clause}{}", self.message),
        }
    }
}

impl NotComputed {
    /// The entry of an output whose inputs are not all given (SPEC-0012 R5): `pointer` from
    /// the root of the result envelope, `missing_any_of` the alternative sets of input
    /// pointers, any one of which makes it computable.
    pub(crate) fn missing_input(
        pointer: impl Into<String>,
        missing_any_of: Vec<Vec<String>>,
    ) -> Self {
        Self {
            pointer: pointer.into(),
            reason_code: ReasonCode::MissingInput,
            reason: MISSING_INPUT_REASON.to_owned(),
            missing_any_of,
            permitted: Vec::new(),
            inputs_to_change_pointers: Vec::new(),
        }
    }

    /// The entry of an output that a given term makes not defined, for `reason`.
    pub(crate) fn not_defined(pointer: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::without_inputs(pointer, ReasonCode::NotDefined, reason)
    }

    /// The entry of an output whose value fits the decimal range but whose rounding as
    /// requested is not exactly representable in the decimal type, for `reason` (SPEC-0012
    /// decision 16, R21).
    pub(crate) fn not_representable(pointer: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::without_inputs(pointer, ReasonCode::NotRepresentable, reason)
    }

    /// The entry of an output that no input supplies in the case given, for `reason`.
    pub(crate) fn not_applicable(pointer: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::without_inputs(pointer, ReasonCode::NotApplicable, reason)
    }

    /// The entry of an output that waits for a choice: `permitted` lists the inputs to give
    /// and their values.
    pub(crate) fn choice_required(
        pointer: impl Into<String>,
        reason: impl Into<String>,
        permitted: Vec<Permitted>,
    ) -> Self {
        Self {
            permitted,
            ..Self::without_inputs(pointer, ReasonCode::ChoiceRequired, reason)
        }
    }

    /// An entry that names no input: `not_defined`, `not_applicable`, `not_representable` and
    /// the base of `choice_required`.
    fn without_inputs(
        pointer: impl Into<String>,
        reason_code: ReasonCode,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            pointer: pointer.into(),
            reason_code,
            reason: reason.into(),
            missing_any_of: Vec::new(),
            permitted: Vec::new(),
            inputs_to_change_pointers: Vec::new(),
        }
    }

    /// The entry of an output whose value exceeds the decimal range (SPEC-0015 R14, decisions
    /// D1, D2, D6 and D22): `pointer` from the root of the result envelope, `reason` naming
    /// the limit, and the inputs given whose change can bring the value into the range, from
    /// the root of the input sent. Nothing is missing and no choice is asked.
    pub(crate) fn out_of_range(
        pointer: impl Into<String>,
        reason: impl Into<String>,
        inputs_to_change: &[&str],
    ) -> Self {
        Self {
            pointer: pointer.into(),
            reason_code: ReasonCode::OutOfRange,
            reason: reason.into(),
            missing_any_of: Vec::new(),
            permitted: Vec::new(),
            inputs_to_change_pointers: inputs_to_change.iter().map(|p| (*p).to_owned()).collect(),
        }
    }

    /// The entry of an evaluated method, result pointer under `result`, input pointers located
    /// by `input` (R14; SPEC-0008 R24).
    pub(crate) fn nested(&self, input: &dyn Fn(&str) -> String, result: &str) -> Self {
        Self {
            pointer: rebased(&self.pointer, result).unwrap_or_else(|| self.pointer.clone()),
            reason_code: self.reason_code,
            reason: self.reason.clone(),
            missing_any_of: self
                .missing_any_of
                .iter()
                .map(|set| set.iter().map(|p| input(p)).collect())
                .collect(),
            permitted: self
                .permitted
                .iter()
                .map(|p| Permitted {
                    pointer: input(&p.pointer),
                    values: p.values.clone(),
                })
                .collect(),
            inputs_to_change_pointers: self
                .inputs_to_change_pointers
                .iter()
                .map(|p| input(p))
                .collect(),
        }
    }
}

impl Check {
    /// The check of an evaluated method, result pointer under `result`, input pointers located
    /// by `input` (R14; SPEC-0008 R24).
    pub(crate) fn nested(&self, input: &dyn Fn(&str) -> String, result: &str) -> Self {
        Self {
            id: self.id.clone(),
            status: self.status,
            pointer: rebased(&self.pointer, result).unwrap_or_else(|| self.pointer.clone()),
            pointers: self.pointers.iter().map(|p| input(p)).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers taken by work not yet merged, each with the issue that takes it: SPEC-0009
    /// Amendment B gave `FM-W024` the number after the one of issue #577 (decision B12). A
    /// reservation is removed when its code is declared.
    const RESERVED: [(&str, &str); 1] = [("FM-W023", "issue #577")];

    #[test]
    fn codes_are_unique_and_in_order() {
        let mut expected = 1;
        for code in WarningCode::ALL {
            while RESERVED
                .iter()
                .any(|(reserved, _)| *reserved == format!("FM-W{expected:03}"))
            {
                expected += 1;
            }
            assert_eq!(code.code(), format!("FM-W{expected:03}"));
            assert_eq!(WarningCode::from_code(code.code()), Some(*code));
            expected += 1;
        }
        for (reserved, _) in RESERVED {
            assert_eq!(
                WarningCode::from_code(reserved),
                None,
                "{reserved} is declared"
            );
        }
        assert_eq!(WarningCode::from_code("FM-W999"), None);
    }

    #[test]
    fn codes_serialise_as_text_and_the_schema_is_a_pattern() {
        let w = Warning {
            code: WarningCode::NoReserveBalance,
            pointer: None,
            message: "m".into(),
        };
        let json = serde_json::to_value(&w).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"code": "FM-W014", "pointer": null, "message": "m"})
        );
        assert_eq!(serde_json::from_value::<Warning>(json).unwrap(), w);
        let schema = serde_json::to_value(schemars::schema_for!(WarningCode)).unwrap();
        assert_eq!(schema["pattern"], "^FM-W[0-9]{3}$");
        assert!(schema.get("enum").is_none());
    }

    /// The warning code is one shared definition, `WarningCode`, referred to by every warning,
    /// in the schemas the engine generates and in the envelope snapshot (mutants of #361).
    #[test]
    fn the_warning_code_schema_is_a_shared_definition() {
        assert_eq!(WarningCode::schema_name(), "WarningCode");
        let schema = serde_json::to_value(schemars::schema_for!(Warning)).unwrap();
        assert_eq!(schema["properties"]["code"]["$ref"], "#/$defs/WarningCode");
        assert_eq!(schema["$defs"]["WarningCode"]["pattern"], "^FM-W[0-9]{3}$");
        let result = crate::registry::result_schema("tvm.npv").unwrap();
        assert_eq!(
            result["$defs"]["Warning"]["properties"]["code"]["$ref"],
            "#/$defs/WarningCode"
        );
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/envelope/v1.json");
        let snapshot: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(
            snapshot["$defs"]["Warning"]["properties"]["code"]["$ref"],
            "#/$defs/WarningCode"
        );
        assert_eq!(
            snapshot["$defs"]["WarningCode"]["pattern"],
            "^FM-W[0-9]{3}$"
        );
    }

    #[test]
    fn warning_texts_are_recognised() {
        assert!(is_warning_text("warning FM-W001: x"));
        assert!(is_warning_text("Warning: x"));
        assert!(!is_warning_text("warn"));
        assert!(!is_warning_text("default: x"));
    }

    /// Review nit N5: the guard holds in every build, not only in debug builds.
    #[test]
    #[should_panic(expected = "a warning was written as a convention")]
    fn a_warning_written_as_a_convention_is_refused() {
        let mut ex = crate::explain::Explain::new("f");
        ex.convention("warning: free text");
    }

    #[test]
    fn warnings_are_echoed_with_their_code() {
        assert_eq!(
            echo(WarningCode::RoundedOnReading, "m"),
            "warning FM-W001: m"
        );
    }

    #[test]
    fn nested_pointers_are_rebased() {
        let base = |p: &str| format!("/base_input{p}");
        let input = Warning {
            code: WarningCode::NoNetFinancialPosition,
            pointer: Some("/net_financial_position".into()),
            message: "m".into(),
        };
        let nested = input.nested(&base, "dcf.fcff on base_input: ", None);
        assert_eq!(
            nested.pointer.as_deref(),
            Some("/base_input/net_financial_position")
        );
        assert_eq!(nested.message, "dcf.fcff on base_input: m");
        let result = Warning {
            code: WarningCode::NegativeEquityValue,
            pointer: Some("/value/equity_value".into()),
            message: "m".into(),
        };
        assert_eq!(result.nested(&base, "", None).pointer, None);
        assert_eq!(
            result
                .nested(&base, "", Some("/value/inner_value"))
                .pointer
                .as_deref(),
            Some("/value/inner_value/equity_value")
        );
        assert_eq!(rebased("/values", "/x"), None);
        assert_eq!(rebased("/value", "/x").as_deref(), Some("/x"));
        assert!(is_result_pointer("/value") && is_result_pointer("/value/roe"));
        assert!(!is_result_pointer("/values") && !is_result_pointer("/net_financial_position"));
    }

    #[test]
    fn pointers_compare_indices_as_numbers() {
        assert_eq!(pointer_cmp("/periods/2", "/periods/10"), Ordering::Less);
        assert_eq!(pointer_cmp("/periods/10", "/periods/a"), Ordering::Less);
        assert_eq!(pointer_cmp("/a", "/a"), Ordering::Equal);
        // `01` is a name, not the index 1: an index sorts before it.
        assert_eq!(pointer_cmp("/a/1", "/a/01"), Ordering::Less);
        assert_ne!(pointer_cmp("/a/01", "/a/1"), Ordering::Equal);
        assert_eq!(pointer_cmp("/a/0", "/a/00"), Ordering::Less);
    }
}
