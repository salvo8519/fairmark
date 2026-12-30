//! The method registry: the single source of truth for every adapter.
//!
//! Python, the CLI, the MCP server, function-calling tool definitions and the
//! documentation are all generated from this catalogue and its JSON Schemas.

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::diagnostics::WarningCode;
use crate::error::{FairmarkError, Result};
use crate::explain::{Meta, Valuation, ENVELOPE_VERSION};
use crate::method::Method;
use crate::number_format::NumberFormat;
pub(crate) use crate::reading::{nested_error, nested_error_text};
use crate::reading::{SchemaKind, Source};
use crate::{
    analysis, coc, dates, dcf, loans, rates, ratios, series, statements, tv, tvm, ENGINE_VERSION,
};

/// Public description of a method, used to build agent tools.
#[derive(Debug, Clone, Serialize)]
pub struct MethodInfo {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub version: &'static str,
    /// `available` or `preview`; see [`Status`].
    pub status: Status,
}

/// How far a method has been verified (ADR 0012). Defined, with the promotion rule, in
/// `docs/en/project/releases.md`; both statuses follow the versioning rules of ADR 0009.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Meets the promotion rule: approved spec, independent audit and review recorded.
    Available,
    /// Implemented, tested and documented, not yet promoted: tell users so.
    Preview,
}

/// Methods promoted to available (ADR 0012). Every other method is preview, so a new method
/// is preview until it is listed here; `scripts/method_status.py` checks each entry against
/// the evidence in `specs/method-evidence.yaml`.
const AVAILABLE: &[&str] = &[
    "dates.year_fraction",
    "dates.schedule",
    "series.project",
    "rates.convert",
    "rates.real_nominal",
    "tvm.npv",
    "tvm.present_value",
    "tvm.xnpv",
    "tvm.irr",
    "tvm.xirr",
    "tvm.mirr",
    "tvm.annuity",
    "tvm.perpetuity",
    "tvm.future_value",
    "loans.instalment",
    "loans.number_of_instalments",
    "loans.amortisation_schedule",
    "coc.cost_of_equity",
    "coc.beta_relever",
    "coc.beta_peers",
    "coc.cost_of_debt",
    "coc.wacc",
    "tv.gordon",
    "tv.value_driver",
    "tv.h_model",
    "tv.exit_multiple",
    "tv.limited_horizon",
    "tv.normalised_income",
    "tv.liquidation",
    "tv.compare",
    "dcf.fcff",
    "dcf.fcfe",
    "dcf.free_cash_flows",
    "statements.reorganise",
    "ratios.profitability",
    "ratios.capital_structure",
    "ratios.liquidity",
    "ratios.working_capital",
    "ratios.debt_service",
    "ratios.covenants",
    "analysis.goal_seek",
    "analysis.sensitivity",
    "analysis.scenarios",
    "analysis.tornado",
];

/// Byte-wise string equality usable in constant evaluation.
const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn is_listed(id: &str, list: &[&str]) -> bool {
    let mut i = 0;
    while i < list.len() {
        if same(id, list[i]) {
            return true;
        }
        i += 1;
    }
    false
}

const fn status_of(id: &str) -> Status {
    if is_listed(id, AVAILABLE) {
        Status::Available
    } else {
        Status::Preview
    }
}

/// Builds the catalogue, the schema lookup and the dispatch from one list of [`Method`] types.
/// Adding a method to the engine means implementing [`Method`] in its theme module and adding
/// one line to the list below; nothing else can drift.
macro_rules! registry {
    ($($m:ty),+ $(,)?) => {
        $(const _: () = assert!(
            crate::method::is_valid_version(<$m as Method>::VERSION),
            "method VERSION must be a positive integer such as \"1\""
        );)+

        /// Every method exposed by the engine, in catalogue order.
        pub const METHODS: &[MethodInfo] = &[$(
            MethodInfo {
                id: <$m as Method>::ID,
                title: <$m as Method>::TITLE,
                description: <$m as Method>::DESCRIPTION,
                version: <$m as Method>::VERSION,
                status: status_of(<$m as Method>::ID),
            },
        )+];

        /// Every id promoted in `AVAILABLE` is a registered method (ADR 0012).
        const _: () = {
            let ids: &[&str] = &[$(<$m as Method>::ID),+];
            let mut i = 0;
            while i < AVAILABLE.len() {
                assert!(is_listed(AVAILABLE[i], ids), "AVAILABLE names an unregistered method");
                i += 1;
            }
        };

        /// `(id, Rust type path)` of every method, to check that each lives in its theme module.
        /// `type_name` is best-effort by documentation but stable in practice for plain paths;
        /// it is used only in this test, never at run time.
        #[cfg(test)]
        fn type_paths() -> Vec<(&'static str, &'static str)> {
            vec![$((<$m as Method>::ID, std::any::type_name::<$m>())),+]
        }

        /// The input schema of method `id`, read through [`internal_schema`], which builds it
        /// once.
        fn schema_of(id: &str) -> Option<Value> {
            $(if id == <$m as Method>::ID {
                return Some(crate::schema::input::<<$m as Method>::Input>());
            })+
            None
        }

        /// The fix [`Method::reading_fix`] of method `id` gives for its field at `pointer`, on
        /// `input` read with its defaults; `None` when `serde` does not read it (an analysis
        /// asks the method it evaluates for a field of its `base_input`).
        fn reading_fix_of(id: &str, input: &Value, pointer: &str) -> Option<String> {
            $(if id == <$m as Method>::ID {
                let mut typed: <$m as Method>::Input =
                    serde_json::from_value(input.clone()).ok()?;
                <$m as Method>::apply_defaults(&mut typed);
                return <$m as Method>::reading_fix(&typed, pointer);
            })+
            None
        }

        fn output_schema_of(id: &str) -> Option<Value> {
            $(if id == <$m as Method>::ID {
                return Some(crate::schema::output::<<$m as Method>::Output>());
            })+
            None
        }

        fn result_schema_of(id: &str) -> Option<Value> {
            $(if id == <$m as Method>::ID {
                return Some(crate::schema::result::<Valuation<<$m as Method>::Output>>());
            })+
            None
        }

        fn validate_to(id: &str, input_json: &str) -> Option<Result<()>> {
            $(if id == <$m as Method>::ID {
                return Some(validate_only::<$m>(input_json));
            })+
            None
        }

        /// True when `serde` reads `input_json` as the input of method `id`.
        #[cfg(test)]
        fn reads(id: &str, input_json: &str) -> bool {
            $(if id == <$m as Method>::ID {
                return serde_json::from_str::<<$m as Method>::Input>(input_json).is_ok();
            })+
            false
        }

        /// The defaults method `id` applies on `input_json`, the fields filled in and the
        /// default destinations alike; none when `serde` does not read it.
        #[cfg(test)]
        fn defaults_of(id: &str, input_json: &str) -> Vec<crate::explain::DefaultApplied> {
            $(if id == <$m as Method>::ID {
                return match serde_json::from_str::<<$m as Method>::Input>(input_json) {
                    Ok(mut input) => <$m as Method>::apply_defaults(&mut input),
                    Err(_) => Vec::new(),
                };
            })+
            Vec::new()
        }

        /// The pointers of the fields method `id` fills in with their defaults on `input_json`.
        #[cfg(test)]
        fn defaulted(id: &str, input_json: &str) -> Vec<String> {
            defaults_of(id, input_json).into_iter().map(|d| d.pointer).collect()
        }

        /// The input of method `id` as the method reads it, with its defaults filled in, in the
        /// canonical form [`canonical_input`] hashes; `None` when `serde` does not read it.
        fn read_canonically(id: &str, input: &Value) -> Option<Value> {
            $(if id == <$m as Method>::ID {
                let mut typed: <$m as Method>::Input =
                    serde_json::from_str(&input.to_string()).ok()?;
                <$m as Method>::apply_defaults(&mut typed);
                return canonical_input(id, &typed).ok();
            })+
            None
        }

        fn dispatch_to(
            id: &str,
            input_json: &str,
            source: Source,
            options: &RunOptions,
        ) -> Option<Result<Value>> {
            $(if id == <$m as Method>::ID {
                return Some(execute::<$m>(input_json, source, options));
            })+
            None
        }
    };
}

registry! {
    // Grouped by theme, in the order of the documentation: dates, series, rates, time value of
    // money, loans, cost of capital, terminal value, discounted cash flow, financial statements,
    // ratios, analysis.
    dates::YearFraction,
    dates::Schedule,
    series::Project,
    rates::Convert,
    rates::RealNominal,
    tvm::Npv,
    tvm::PresentValue,
    tvm::Xnpv,
    tvm::Irr,
    tvm::Xirr,
    tvm::Mirr,
    tvm::Annuity,
    tvm::Perpetuity,
    tvm::FutureValue,
    tvm::Payback,
    tvm::ProfitabilityIndex,
    tvm::EquivalentAnnualAnnuity,
    tvm::Xmirr,
    loans::Instalment,
    loans::NumberOfInstalments,
    loans::AmortisationSchedule,
    coc::CostOfEquity,
    coc::BetaRelever,
    coc::BetaPeers,
    coc::CostOfDebt,
    coc::Wacc,
    tv::Gordon,
    tv::ValueDriver,
    tv::HModel,
    tv::ExitMultiple,
    tv::LimitedHorizon,
    tv::NormalisedIncome,
    tv::Liquidation,
    tv::Compare,
    dcf::Fcff,
    dcf::Fcfe,
    dcf::FreeCashFlows,
    statements::Reorganise,
    ratios::profitability::Profitability,
    ratios::capital_structure::CapitalStructure,
    ratios::liquidity::Liquidity,
    ratios::working_capital::WorkingCapital,
    ratios::debt_service::DebtService,
    ratios::covenants::Covenants,
    analysis::goal_seek::GoalSeek,
    analysis::sensitivity::Sensitivity,
    analysis::scenarios::Scenarios,
    analysis::tornado::Tornado,
}

/// Evaluates a method on a JSON value from inside the core: the same path as [`run`] (parsing,
/// validation, computation, envelope), without a second panic guard, because it is only
/// called from within a `run` (ADR 0010). The value is built by the engine from an input the
/// method already checked ([`validate`]), so `serde` alone reads it (review of #279, S2).
pub(crate) fn evaluate(id: &str, input: &Value) -> Result<Value> {
    dispatch(
        id,
        &input.to_string(),
        Source::Engine,
        &RunOptions::default(),
    )
}

/// Every input error of method `id` on `input`, without computing anything (ADR 0014 G5): the
/// input is read, its defaults filled in and [`Method::validate`] run. Used for the
/// `base_input` of an analysis, which is checked in the same pass as the analysis's own fields
/// without a hidden evaluation.
pub(crate) fn validate(id: &str, input: &Value) -> Result<()> {
    validate_to(id, &input.to_string())
        .unwrap_or_else(|| Err(FairmarkError::UnknownMethod(id.to_owned())))
        .map_err(FairmarkError::canonical)
}

fn validate_only<M: Method>(input_json: &str) -> Result<()> {
    // A `base_input` is read from the text the analysis prepared, in the standard grammar: a
    // string the declared format refused there carries its refusal (`reading::normalise`).
    let mut input: M::Input =
        crate::reading::parse::<M>(input_json, Source::Caller, NumberFormat::Standard)?;
    let defaults = M::apply_defaults(&mut input);
    M::validate(&input, &defaults)
}

#[cfg(test)]
thread_local! {
    /// Computations of the methods other than analyses on this thread, for the tests that
    /// check that a validation computes nothing.
    pub(crate) static COMPUTED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

pub fn method(id: &str) -> Result<&'static MethodInfo> {
    METHODS
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| FairmarkError::UnknownMethod(id.to_owned()))
}

/// True when `pointer` names, in the input `input` of method `id`, a field that takes a whole
/// number (an integer of the schema), not a decimal.
pub(crate) fn takes_whole_number(id: &str, input: &Value, pointer: &str) -> bool {
    internal_schema(id)
        .is_some_and(|schema| crate::reading::takes_whole_number(&schema, input, pointer))
}

/// The input schema of method `id` as the engine reads and publishes it ([`input_schema`]),
/// built once per method by the one generator, [`crate::schema::input`], in the one cache the
/// reading shares (SPEC-0014 R7); `None` for an unknown method.
pub(crate) fn internal_schema(id: &str) -> Option<std::sync::Arc<Value>> {
    let info = method(id).ok()?;
    Some(crate::reading::cached_schema(
        SchemaKind::Input,
        info.id,
        || schema_of(info.id).unwrap_or(Value::Null),
    ))
}

/// The output schema of method `id` ([`output_schema`]), built once per method; `None` for an
/// unknown method. The canonical text of a result reads it for the value of a method that an
/// analysis returns (ADR 0019 C6).
pub(crate) fn internal_output_schema(id: &str) -> Option<std::sync::Arc<Value>> {
    let info = method(id).ok()?;
    Some(crate::reading::cached_schema(
        SchemaKind::Output,
        info.id,
        || output_schema_of(info.id).unwrap_or(Value::Null),
    ))
}

/// For an analysis `id`, the input schema of the method its input names and the value of
/// `base_input`, which that method reads; `None` for any other method, or when the input names
/// no known method or holds no `base_input`.
pub(crate) fn base_input<'a>(
    id: &str,
    input: &'a Value,
) -> Option<(std::sync::Arc<Value>, &'a Value)> {
    if !id.starts_with("analysis.") {
        return None;
    }
    let schema = internal_schema(input.get("method")?.as_str()?)?;
    Some((schema, input.get(crate::reading::BASE_INPUT)?))
}

/// JSON Schema (2020-12) of a method's input, the schema the engine reads it with (ADR 0014,
/// SPEC-0014 R6, R7 and R29): every decimal has the pattern of the reader,
/// [`crate::DECIMAL_PATTERN`]; every property that is not required admits `null`, which reads
/// as the key left out; a `default` keyword states the real default of its field, never `null`;
/// every amount field is marked `x-fairmark-unit: "amount"`.
pub fn input_schema(id: &str) -> Result<Value> {
    internal_schema(id)
        .map(|schema| (*schema).clone())
        .ok_or_else(|| FairmarkError::UnknownMethod(id.to_owned()))
}

/// JSON Schema (2020-12) of a method's output: the `value` of its result envelope, as the
/// engine serialises it (ADR 0014 G8). Decimals are strings matching `^-?\d+(\.\d+)?$`;
/// a field that may be absent is not `required`; a field that may be `null` says so. A field
/// holding the input or the output of another method carries `x-fairmark-input-of` or
/// `x-fairmark-output-of`: an RFC 6901 pointer to that method's id, relative to the object
/// that holds the field (for `analysis.goal_seek`, `/inner_method/id` in the same object).
/// Clients accept enumeration values they do not know: a value added to an output enumeration
/// is additive (ADR 0014 G8).
pub fn output_schema(id: &str) -> Result<Value> {
    output_schema_of(id).ok_or_else(|| FairmarkError::UnknownMethod(id.to_owned()))
}

/// The definitions of the error report added to those of a result schema. A name the result
/// already defines is shared only when both define the same schema (the reason of an error
/// recorded in a cell of an analysis is the reason of the error report, SPEC-0008 R27); two
/// different schemas under one name are a defect.
fn merge_definitions(
    defs: &mut serde_json::Map<String, Value>,
    extra: &serde_json::Map<String, Value>,
) -> Result<()> {
    for (name, def) in extra {
        if defs
            .insert(name.clone(), def.clone())
            .is_some_and(|old| old != *def)
        {
            return Err(FairmarkError::Internal("error report schema name collides"));
        }
    }
    Ok(())
}

/// JSON Schema (2020-12) of a method's whole result envelope (`method`, `value`, `explain`,
/// `meta`), with `value` described by [`output_schema`]. The envelope follows its own
/// version (ADR 0014 G4), not the method version.
///
/// The schema also describes what the method returns when it fails (ADR 0014 G5):
/// `$defs/FairmarkErrorResponse`, the `{"error": <report>}` document of every adapter, named at
/// the root by `x-fairmark-error` (an RFC 6901 fragment of this schema). A client validates an
/// error against `<this schema>#/$defs/FairmarkErrorResponse`. The root states the envelope
/// version, `x-fairmark-envelope-version` (SPEC-0012), snapshotted as `schemas/envelope/v<N>.json`.
pub fn result_schema(id: &str) -> Result<Value> {
    let mut result =
        result_schema_of(id).ok_or_else(|| FairmarkError::UnknownMethod(id.to_owned()))?;
    let mut error = error_schema();
    let error_defs = error
        .as_object_mut()
        .and_then(|e| e.remove("$defs"))
        .unwrap_or_default();
    if let Some(e) = error.as_object_mut() {
        e.remove("$schema");
    }
    let root = result
        .as_object_mut()
        .ok_or(FairmarkError::Internal("result schema is not an object"))?;
    let defs = root
        .entry("$defs")
        .or_insert_with(|| Value::Object(serde_json::Map::new()))
        .as_object_mut()
        .ok_or(FairmarkError::Internal(
            "result schema $defs is not an object",
        ))?;
    if let Some(error_defs) = error_defs.as_object() {
        merge_definitions(defs, error_defs)?;
    }
    if defs.insert(ERROR_RESPONSE.to_owned(), error).is_some() {
        return Err(FairmarkError::Internal("error report schema name collides"));
    }
    root.insert(
        "x-fairmark-error".to_owned(),
        Value::from(format!("#/$defs/{ERROR_RESPONSE}")),
    );
    // The envelope follows its own version (SPEC-0012 R4, R17).
    root.insert(
        "x-fairmark-envelope-version".to_owned(),
        Value::from(ENVELOPE_VERSION),
    );
    Ok(result)
}

/// Rewrites every decimal of `value`, the `value` of a result of method `id`, in its canonical
/// text (ADR 0019 C1), walking it against the output schema of the method: the numbers are the
/// same, and a string the schema does not type as a decimal (a label, an id) is left as it is.
/// A client that compares a stored result with a new one calls it on the stored value first,
/// so that a result written before the canonical text, with the scale its last operation
/// left, compares equal when its numbers are equal (`fairmark verify`). `FM-E002` for an
/// unknown method.
pub fn canonical_value(id: &str, value: &mut Value) -> Result<()> {
    let schema =
        internal_output_schema(id).ok_or_else(|| FairmarkError::UnknownMethod(id.to_owned()))?;
    crate::decimal_text::canonicalise(&schema, value);
    Ok(())
}

/// Name, in the `$defs` of a result schema, of the schema of an error document.
const ERROR_RESPONSE: &str = "FairmarkErrorResponse";

/// JSON Schema (2020-12) of what every adapter returns when a method fails (ADR 0014 G5):
/// `{"error": {code, message, pointer, pointers, reason, expected, fix, missing_any_of,
/// errors}}`. The same for every method; also embedded in each [`result_schema`].
pub fn error_schema() -> Value {
    crate::schema::output::<crate::error::ErrorResponse>()
}

/// Run a method on a JSON input and return the JSON result envelope.
///
/// Numbers in the input may be JSON numbers or strings; both are parsed
/// exactly into decimals (no binary floating point is ever involved).
pub fn run(id: &str, input_json: &str) -> Result<Value> {
    run_with(id, input_json, &RunOptions::default())
}

/// What an adapter knows about the transport of an input and the engine reports (SPEC-0012,
/// decision 15 of 2026-11-17). Not part of the input: it changes neither the method's schema
/// nor `meta.input_hash`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunOptions {
    /// RFC 6901 JSON pointers, from the root of the input, of the values that reached the
    /// adapter as binary floating-point numbers (a client library read a JSON number as a
    /// float): each is reported as warning FM-W017. A pointer that names no value of the input
    /// is ignored.
    pub binary_floats: Vec<String>,
    /// How the decimal strings of the input are written (SPEC-0014 R34): the standard grammar
    /// by default, or the Italian one. JSON numbers are read the same way in every format.
    pub number_format: NumberFormat,
}

impl RunOptions {
    /// The options of a run as an adapter receives them: the pointers of the values that
    /// arrived as binary floats, and the run option `number_format` as text, `None` when it is
    /// not given. The only reader of the option: an unknown value is `FM-E001` `enum` with
    /// `pointer` `null` and the accepted values in `expected` (SPEC-0014 R34, decision 18).
    pub fn new(binary_floats: Vec<String>, number_format: Option<&str>) -> Result<Self> {
        Ok(Self {
            binary_floats,
            number_format: NumberFormat::from_option(number_format)?,
        })
    }
}

/// Puts `defaults` in the input order of method `id` (SPEC-0013 R9): a depth-first walk of
/// the input taken with its defaults, objects in the property order of the input schema,
/// arrays by index; a name the schema does not declare sorts after every declared one. The
/// sort is stable and changes no entry.
pub(crate) fn in_input_order(id: &str, defaults: &mut [crate::explain::DefaultApplied]) {
    if defaults.len() < 2 {
        return;
    }
    let Some(schema) = internal_schema(id) else {
        return;
    };
    defaults.sort_by_cached_key(|d| input_order_key(&schema, &d.pointer));
}

/// The place of `pointer` in the input order of `root` (see [`in_input_order`]).
fn input_order_key(root: &Value, pointer: &str) -> Vec<(u8, u64, String)> {
    fn branches<'a>(root: &'a Value, node: &'a Value, out: &mut Vec<&'a Value>) {
        let mut node = node;
        for _ in 0..20 {
            match node
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|r| r.strip_prefix("#/$defs/"))
            {
                Some(name) => match root.get("$defs").and_then(|d| d.get(name)) {
                    Some(target) => node = target,
                    None => return,
                },
                None => break,
            }
        }
        out.push(node);
        for key in ["anyOf", "oneOf", "allOf"] {
            for b in node
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                branches(root, b, out);
            }
        }
    }
    let mut nodes = Vec::new();
    branches(root, root, &mut nodes);
    let mut key = Vec::new();
    let tokens = pointer
        .strip_prefix('/')
        .map(|p| {
            p.split('/')
                .map(|t| t.replace("~1", "/").replace("~0", "~"))
                .collect::<Vec<String>>()
        })
        .unwrap_or_default();
    for t in tokens {
        let index = t == "0"
            || (!t.is_empty() && !t.starts_with('0') && t.bytes().all(|b| b.is_ascii_digit()));
        let arrays: Vec<&Value> = nodes.iter().filter_map(|n| n.get("items")).collect();
        if index && !arrays.is_empty() {
            key.push((0, t.parse().unwrap_or(u64::MAX), String::new()));
            let mut next = Vec::new();
            for items in arrays {
                branches(root, items, &mut next);
            }
            nodes = next;
            continue;
        }
        let position = nodes.iter().find_map(|n| {
            n.get("properties")
                .and_then(Value::as_object)
                .and_then(|p| p.keys().position(|k| *k == t))
        });
        let mut next = Vec::new();
        for n in &nodes {
            if let Some(sub) = n.get("properties").and_then(|p| p.get(&t)) {
                branches(root, sub, &mut next);
            }
        }
        key.push((1, position.map_or(u64::MAX, |p| p as u64), t));
        nodes = next;
    }
    key
}

/// [`run`] with the transport facts of [`RunOptions`].
pub fn run_with(id: &str, input_json: &str, options: &RunOptions) -> Result<Value> {
    // Last line of defence: all arithmetic is checked, so a panic is a defect. It must never
    // cross an adapter boundary (Python, CLI, MCP): it becomes `FM-E012` instead. This guard
    // has no effect where panics abort (for example WebAssembly targets); checked arithmetic
    // and the extreme-input contract cases (`tests/contracts/`) remain the primary defence there. Panic messages in
    // the core never contain input values.
    std::panic::catch_unwind(|| dispatch(id, input_json, Source::Caller, options)).unwrap_or(Err(
        FairmarkError::Internal("unexpected panic in the engine"),
    ))
}

/// Runs method `id`; an error leaves in the canonical order of a report (maintainer decision of
/// 2026-11-17, ADR 0014), so that the order of the keys of the input changes nothing a caller
/// receives.
fn dispatch(id: &str, input_json: &str, source: Source, options: &RunOptions) -> Result<Value> {
    dispatch_to(id, input_json, source, options)
        .unwrap_or_else(|| Err(FairmarkError::UnknownMethod(id.to_owned())))
        .map_err(FairmarkError::canonical)
}

fn execute<M: Method>(input_json: &str, source: Source, options: &RunOptions) -> Result<Value> {
    let format = options.number_format;
    let mut input: M::Input = crate::reading::parse::<M>(input_json, source, format)?;
    #[cfg(test)]
    if !M::ID.starts_with("analysis.") {
        COMPUTED.with(|c| c.set(c.get() + 1));
    }
    // SPEC-0001 R31: the defaults are filled in once, in `run_typed`; the hash covers the input
    // with its defaults, so that a minimal input and its explicit equivalent hash identically.
    let (value, mut explain, defaults) = match M::run_typed(&mut input) {
        Ok(computed) => computed,
        // A refusal says which of the fields it names were rounded as they were read, as a
        // result does below with warning FM-W001: the amounts it shows are those read.
        Err(error) if source == Source::Caller => {
            let rounded = rounded_on_reading::<M>(&input, input_json, format);
            return Err(error.rounded_on_reading(&rounded));
        }
        Err(error) => return Err(error),
    };
    // A decimal with more digits than a `Decimal` holds is rounded as it is read; the caller is
    // told, once, here for every method and adapter (ADR 0014 G7), with warning FM-W001.
    // Values an analysis builds (`Source::Engine`) come from an input already reported.
    // An amount written as one Italian thousands group is read as written and the caller is
    // told, with warning FM-W018 (SPEC-0014 R29). The order is that of decision P9: the
    // method's warnings, then FM-W001, FM-W018 and FM-W017, each by pointer.
    if source == Source::Caller {
        // The declared number format is a convention of the reading (SPEC-0014 R35): reported
        // once, before the warnings of the reading.
        if let Some(convention) = format.convention() {
            explain.convention(convention);
        }
        let findings = read_findings(M::ID, input_json, format);
        for (pointer, message) in with_reading_fix::<M>(&input, input_json, findings.rounded) {
            explain.warn(WarningCode::RoundedOnReading, Some(pointer), message);
        }
        for (pointer, message) in findings.thousands_groups {
            explain.warn(WarningCode::ItalianThousandsGroup, Some(pointer), message);
        }
        for (pointer, message) in binary_floats(M::ID, input_json, &options.binary_floats) {
            explain.warn(WarningCode::ArrivedAsBinaryFloat, Some(pointer), message);
        }
    }
    let hashed = hash_input_text(M::ID, &input)?;
    let diagnostics = explain.take_diagnostics();
    let envelope = Valuation {
        method: M::ID.to_owned(),
        value,
        explain,
        diagnostics,
        meta: Meta {
            engine_version: ENGINE_VERSION.to_owned(),
            envelope_version: ENVELOPE_VERSION,
            method_version: M::VERSION.to_owned(),
            method_status: status_of(M::ID),
            evaluated_method_status: M::evaluated_method(&input).map(status_of),
            input_hash: sha256_hex(hashed.as_bytes()),
            number_format: format,
            arithmetic: crate::wide::arithmetic(),
            defaults_applied: defaults,
        },
    };
    let mut result =
        serde_json::to_value(envelope).map_err(|e| FairmarkError::InvalidInput(e.to_string()))?;
    // ADR 0019 C6: the one place where the decimal fields of a result take their canonical
    // text, as the result leaves the engine. A result an analysis evaluates (`Source::Engine`)
    // is read again as numbers by that analysis, so it keeps the scale its operations left: a
    // rescaled operand could change how a later operation rounds. Its value reaches the caller
    // inside the result of the analysis, which is walked here.
    if source == Source::Caller {
        let schema = crate::reading::cached_schema(
            SchemaKind::Result,
            M::ID,
            crate::schema::result::<Valuation<M::Output>>,
        );
        crate::decimal_text::canonicalise(&schema, &mut result);
    }
    Ok(result)
}

/// The decimals of `input_json` rounded as they were read, each with its pointer and the text
/// of its warning FM-W001, in the order of the pointers.
fn rounded_on_reading<M: Method>(
    input: &M::Input,
    input_json: &str,
    format: NumberFormat,
) -> Vec<(String, String)> {
    let rounded = read_findings(M::ID, input_json, format).rounded;
    with_reading_fix::<M>(input, input_json, rounded)
}

/// The texts of warning FM-W001 of `rounded`, each with the fix of its field when the method
/// has one.
fn with_reading_fix<M: Method>(
    input: &M::Input,
    input_json: &str,
    rounded: Vec<(String, String)>,
) -> Vec<(String, String)> {
    rounded
        .into_iter()
        .map(|(pointer, message)| {
            let fix = M::reading_fix(input, &pointer).or_else(|| {
                base_input_reading_fix(M::evaluated_method(input), input_json, &pointer)
            });
            let message = match fix {
                Some(fix) => format!("{message}; {fix}"),
                None => message,
            };
            (pointer, message)
        })
        .collect()
}

/// The fix of a field of the `base_input` of an analysis rounded as it was read (warning FM-W001):
/// the one the evaluated method `method` gives for that field, its pointer taken from under
/// `/base_input` (review of #516, G-S1), after the clause `<method> on base_input: `, since it
/// names the field in the terms of that method (SPEC-0008 R28). `None` outside an analysis or
/// without a fix.
fn base_input_reading_fix(method: Option<&str>, input_json: &str, pointer: &str) -> Option<String> {
    let inner = pointer.strip_prefix("/base_input")?;
    if !inner.starts_with('/') {
        return None;
    }
    let method = method?;
    let input: Value = serde_json::from_str(input_json).ok()?;
    let fix = reading_fix_of(method, input.get("base_input")?, inner)?;
    Some(format!(
        "{}{fix}",
        crate::analysis::Written::NONE.clause(method)
    ))
}

/// The canonical input of method `id` that `meta.input_hash` covers, as text: the typed
/// `input`, with its defaults, serialised (SPEC-0001 R31). For an analysis, `base_input` is
/// replaced by the input of the method it names as that method reads it, with its defaults
/// (SPEC-0014 R37, decision P20): the same values written as JSON numbers or strings, in either
/// number format, give one hash, as for every other method. A `base_input` that method does not
/// read is kept as given.
fn hash_input_text<T: Serialize>(id: &str, input: &T) -> Result<String> {
    let text =
        |r: serde_json::Result<String>| r.map_err(|e| FairmarkError::InvalidInput(e.to_string()));
    if id.starts_with("analysis.") {
        text(serde_json::to_string(&canonical_input(id, input)?))
    } else {
        text(serde_json::to_string(input))
    }
}

/// The canonical input of [`hash_input_text`] as a JSON value. The `base_input` of an analysis
/// that names another analysis is read the same way, through `read_canonically`.
fn canonical_input<T: Serialize>(id: &str, input: &T) -> Result<Value> {
    let mut value =
        serde_json::to_value(input).map_err(|e| FairmarkError::InvalidInput(e.to_string()))?;
    if id.starts_with("analysis.") {
        let read = value
            .get("method")
            .and_then(Value::as_str)
            .zip(value.get(crate::reading::BASE_INPUT))
            .and_then(|(inner, base)| read_canonically(inner, base));
        if let Some(read) = read {
            value[crate::reading::BASE_INPUT] = read;
        }
    }
    Ok(value)
}

/// What reading reports about the decimals of `input_json` for method `id`
/// ([`crate::reading::ReadFindings`]: warnings FM-W001 and FM-W018), each list ordered by
/// pointer so that the order of the keys of the input changes nothing (SPEC-0012 R13); for an
/// analysis, also those of its `base_input`, read by the method it names and located under
/// `/base_input`. Goal seek replaces the value of its variable in `base_input`: that value is
/// never used, so nothing is reported for it (final review of #279). Decimal strings are read
/// in the declared `format`.
fn read_findings(id: &str, input_json: &str, format: NumberFormat) -> crate::reading::ReadFindings {
    let mut found = crate::reading::ReadFindings::default();
    let Ok(input) = serde_json::from_str::<Value>(input_json) else {
        return found;
    };
    if let Some(schema) = internal_schema(id) {
        found = crate::reading::read_findings(&schema, &input, "", format);
    }
    if let Some((schema, base)) = base_input(id, &input) {
        let replaced = replaced_value(id, &input);
        let used = |(pointer, _): &(String, String)| replaced.as_deref() != Some(pointer.as_str());
        let inner = crate::reading::read_findings(&schema, base, "/base_input", format);
        found.rounded.extend(inner.rounded.into_iter().filter(used));
        found
            .thousands_groups
            .extend(inner.thousands_groups.into_iter().filter(used));
    }
    for list in [&mut found.rounded, &mut found.thousands_groups] {
        list.sort_by(|a, b| crate::diagnostics::pointer_cmp(&a.0, &b.0));
    }
    found
}

/// The pointer of the value of `base_input` that goal seek replaces with its variable: that
/// value is never used, so no reading warning names it (final review of #279).
fn replaced_value(id: &str, input: &Value) -> Option<String> {
    (id == "analysis.goal_seek")
        .then(|| input["variable_pointer"].as_str())
        .flatten()
        .map(|v| format!("/base_input{v}"))
}

/// `(pointer, message)` of warning FM-W017 for each pointer of `pointers` that names a value of
/// the input, once, ordered by pointer (SPEC-0012 R13, decision 15 of 2026-11-17); as for
/// FM-W001 and FM-W018, not for the value goal seek replaces.
fn binary_floats(id: &str, input_json: &str, pointers: &[String]) -> Vec<(String, String)> {
    if pointers.is_empty() {
        return Vec::new();
    }
    let Ok(input) = serde_json::from_str::<Value>(input_json) else {
        return Vec::new();
    };
    let replaced = replaced_value(id, &input);
    let mut sorted: Vec<&String> = pointers
        .iter()
        .filter(|p| replaced.as_deref() != Some(p.as_str()))
        .collect();
    sorted.sort_by(|a, b| crate::diagnostics::pointer_cmp(a, b));
    sorted.dedup();
    sorted
        .into_iter()
        .filter_map(|p| {
            input.pointer(p).map(|v| {
                (
                    p.clone(),
                    format!(
                        "`{p}` arrived as a binary floating-point number ({v}), which may have \
                         lost digits before Fairmark read it; send decimals as strings, for \
                         example \"0.095\", or in Python as `Decimal`, to keep every digit"
                    ),
                )
            })
        })
        .collect()
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::UNIT_ANNOTATION;
    use crate::test_profile::{count, pick, sample};

    /// A refusal names the fields rounded as they were read only for an input the caller gave:
    /// an input the engine builds (an analysis) comes from values already read and reported
    /// (mutation run of 4198f24). The growth 0.0212345678901234567890123456789 has 31
    /// significant digits and is rounded on reading; at a rate of 0.01 it is `FM-E004` at
    /// `/growth`.
    #[test]
    fn only_the_input_of_the_caller_carries_the_reading_note() {
        let input = r#"{"next_flow": "100", "rate": "0.01", "growth": "0.0212345678901234567890123456789"}"#;
        let note = |source| {
            dispatch("tv.gordon", input, source, &RunOptions::default())
                .unwrap_err()
                .details()
                .note
        };
        let caller = note(Source::Caller).expect("a note for the caller");
        assert!(caller.contains("warning FM-W001"), "{caller}");
        assert_eq!(note(Source::Engine), None);
    }

    /// SPEC-0008 R27: a definition shared by a result and the error report is kept once when
    /// both define the same schema; two schemas under one name are refused.
    #[test]
    fn result_and_error_definitions_merge_only_when_equal() {
        let map = |v: Value| v.as_object().unwrap().clone();
        let mut defs = map(serde_json::json!({"A": {"type": "string"}}));
        merge_definitions(
            &mut defs,
            &map(serde_json::json!({"A": {"type": "string"}, "B": {"type": "integer"}})),
        )
        .unwrap();
        assert_eq!(
            Value::Object(defs.clone()),
            serde_json::json!({"A": {"type": "string"}, "B": {"type": "integer"}})
        );
        let clash = merge_definitions(&mut defs, &map(serde_json::json!({"A": {"type": "null"}})));
        assert_eq!(clash.unwrap_err().code(), "FM-E012");
        let schema = result_schema("analysis.sensitivity").unwrap();
        assert_eq!(
            schema["$defs"]["FairmarkErrorReason"],
            error_schema()["$defs"]["FairmarkErrorReason"]
        );
    }

    /// ADR 0009: ids are unique `<theme>.<name>`, versions are integers, and every method type
    /// is defined in the module of its theme (`fairmark_core::<theme>::<Type>`).
    #[test]
    fn method_ids_are_unique_and_live_in_their_theme_module() {
        let mut seen = std::collections::BTreeSet::new();
        for m in METHODS {
            assert!(seen.insert(m.id), "duplicate method id {}", m.id);
            let (_, name) = m.id.split_once('.').expect("id is <theme>.<name>");
            assert!(
                !name.is_empty()
                    && name
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c == '_' || c.is_ascii_digit()),
                "{}: name must be snake_case",
                m.id
            );
            assert!(
                m.version.parse::<u32>().is_ok(),
                "{}: version must be an integer",
                m.id
            );
        }
        for (id, path) in type_paths() {
            let theme = id.split('.').next().unwrap();
            assert!(
                path.starts_with(&format!("fairmark_core::{theme}::")),
                "{id} is implemented by {path}, outside the module of its theme"
            );
        }
    }

    /// ADR 0012: methods not promoted in `AVAILABLE` are preview, and the status is part of
    /// the catalogue every adapter serialises.
    #[test]
    fn status_comes_from_the_promotion_list() {
        for m in METHODS {
            let expected = if AVAILABLE.contains(&m.id) {
                Status::Available
            } else {
                Status::Preview
            };
            assert_eq!(m.status, expected, "{}", m.id);
        }
        assert_eq!(
            method("tvm.profitability_index").unwrap().status,
            Status::Preview
        );
        assert_eq!(method("tvm.npv").unwrap().status, Status::Available);
        assert_eq!(method("tv.gordon").unwrap().status, Status::Available);
        // Promoted by the maintainer on 2026-12-24 (issue #548, SPEC-0001 T26 and T27).
        for id in ["dcf.fcff", "dcf.fcfe", "dcf.free_cash_flows"] {
            assert_eq!(method(id).unwrap().status, Status::Available, "{id}");
        }
        // Promoted by the maintainer on 2026-12-24 (issue #550, SPEC-0005 T41).
        assert_eq!(
            method("statements.reorganise").unwrap().status,
            Status::Available
        );
        // Promoted by the maintainer on 2026-12-26 (issue #568, SPEC-0007 T20).
        for id in [
            "ratios.profitability",
            "ratios.capital_structure",
            "ratios.liquidity",
            "ratios.working_capital",
            "ratios.debt_service",
            "ratios.covenants",
        ] {
            assert_eq!(method(id).unwrap().status, Status::Available, "{id}");
        }
        // Promoted by the maintainer on 2026-12-29 (issue #600, SPEC-0010 T22 and T23).
        for id in ["dates.schedule", "series.project"] {
            assert_eq!(method(id).unwrap().status, Status::Available, "{id}");
        }
        let json = serde_json::to_value(method("tvm.profitability_index").unwrap()).unwrap();
        assert_eq!(json["status"], "preview");
        let json = serde_json::to_value(method("tv.gordon").unwrap()).unwrap();
        assert_eq!(json["status"], "available");
    }

    /// The preview example of the integration tests (`tests/common/mod.rs`, `preview_example`):
    /// the input of `tests/golden/tvm.profitability_index/ten-percent.yaml`.
    const PI_PREVIEW: &str =
        r#"{"rate": "0.10", "cash_flows": ["-1000", "300", "400", "500", "200"]}"#;

    /// A two-period dcf.fcff version 3 input, valued with a Gordon terminal value.
    const DCF_V3: &str = r#"{"stages": [{"periods": 2, "projection": "given", "flows": [100, 110]}], "cash_flow_terms": "nominal", "discount_rate_terms": "nominal", "wacc": "0.09", "timing": "end_of_period", "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}}, "net_financial_position": {"gross_debt": 0, "cash": 0}}"#;

    /// SPEC-0013 R9: the place of a pointer in the input order follows `$ref`, choices and
    /// arrays; an index sorts by number, a name by its place in the schema, an unknown name
    /// last; `~1` and `~0` are unescaped.
    #[test]
    fn input_order_key_walks_the_schema() {
        let schema = serde_json::json!({
            "properties": {
                "b": {"type": "string"},
                "rows": {"type": "array", "items": {"$ref": "#/$defs/Row"}},
                "a/c": {"anyOf": [{"type": "null"}, {"$ref": "#/$defs/Row"}]}
            },
            "$defs": {"Row": {"properties": {"z": {}, "y": {}}}}
        });
        let key = |p: &str| input_order_key(&schema, p);
        assert_eq!(key("/b"), vec![(1, 0, "b".to_owned())]);
        assert_eq!(
            key("/rows/10/y"),
            vec![
                (1, 1, "rows".to_owned()),
                (0, 10, String::new()),
                (1, 1, "y".to_owned())
            ]
        );
        assert_eq!(
            key("/a~1c/z"),
            vec![(1, 2, "a/c".to_owned()), (1, 0, "z".to_owned())]
        );
        assert_eq!(key("/x~0"), vec![(1, u64::MAX, "x~".to_owned())]);
        // `01` is a name, not an index; an index under a node without items is a name too.
        assert_eq!(key("/rows/01")[1], (1, u64::MAX, "01".to_owned()));
        assert_eq!(key("/b/0")[1], (1, u64::MAX, "0".to_owned()));
        assert!(key("/rows/2") < key("/rows/10"));
        assert!(key("/rows/0/z") < key("/rows/0/y") && key("/rows/9") < key("/a~1c"));
        assert!(key("").is_empty());
    }

    /// SPEC-0013 R9: defaults leave in input order, whatever order a method fills them in, and
    /// their echoes in `explain.conventions` follow; a single default and an unknown method
    /// are left as they are.
    #[test]
    fn defaults_are_reported_in_input_order() {
        let default = |p: &str| crate::explain::DefaultApplied::new(p, serde_json::json!(1), "r");
        let mut defaults = vec![
            default("/timing"),
            default("/stages/0/projection"),
            default("/stages/0/periods"),
            default("/cash_flow_terms"),
        ];
        in_input_order("dcf.fcff", &mut defaults);
        let order: Vec<&str> = defaults.iter().map(|d| d.pointer.as_str()).collect();
        assert_eq!(
            order,
            [
                "/stages/0/periods",
                "/stages/0/projection",
                "/cash_flow_terms",
                "/timing"
            ]
        );
        // Two defaults are sorted too (mutants of #394: the early return is for fewer than two).
        let mut two = vec![default("/timing"), default("/cash_flow_terms")];
        in_input_order("dcf.fcff", &mut two);
        assert_eq!(two[0].pointer, "/cash_flow_terms");
        let mut one = vec![default("/timing")];
        in_input_order("dcf.fcff", &mut one);
        assert_eq!(one[0].pointer, "/timing");
        let mut unknown = vec![default("/b"), default("/a")];
        in_input_order("no.such_method", &mut unknown);
        assert_eq!(unknown[0].pointer, "/b");
        // A whole result: a stage left to its defaults lists `periods` before `projection`.
        let out = run(
            "dcf.fcff",
            r#"{"stages": [{"flows": [100, 110]}], "wacc": "0.09", "net_financial_position": {"gross_debt": 0, "cash": 0}}"#,
        )
        .unwrap();
        let pointers: Vec<&str> = out["meta"]["defaults_applied"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["pointer"].as_str().unwrap())
            .collect();
        assert_eq!(
            &pointers[..2],
            ["/stages/0/periods", "/stages/0/projection"]
        );
        let echoes: Vec<&str> = out["explain"]["conventions"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|c| c.as_str()?.strip_prefix("default: `")?.split('`').next())
            .collect();
        assert_eq!(echoes, pointers);
    }

    /// ADR 0012: every result states the status of the method that produced it.
    #[test]
    fn results_report_the_method_status() {
        let tv = run(
            "tv.gordon",
            r#"{"rate": "0.1", "growth": "0.02", "next_flow": "50"}"#,
        )
        .unwrap();
        assert_eq!(tv["meta"]["method_status"], "available");
        assert!(tv["meta"].get("evaluated_method_status").is_none());
        let npv = run("tvm.npv", r#"{"rate": 0.1, "cash_flows": [-100, 60, 60]}"#).unwrap();
        assert_eq!(npv["meta"]["method_status"], "available");
        // dcf.fcff version 3 input (SPEC-0001).
        let dcf = run("dcf.fcff", DCF_V3).unwrap();
        assert_eq!(dcf["meta"]["method_status"], "available");
        let pi = run("tvm.profitability_index", PI_PREVIEW).unwrap();
        assert_eq!(pi["meta"]["method_status"], "preview");
    }

    /// ADR 0012: an analysis reports the status of the method it evaluates, in `meta` and, when
    /// that method is preview, as warning FM-W016.
    #[test]
    fn analysis_reports_the_status_of_the_evaluated_method() {
        let table = |method: &str, base: &str, variable: &str, output: &str| {
            run(
                "analysis.sensitivity",
                &format!(
                    r#"{{"method": "{method}", "base_input": {base}, "output_pointer": "{output}",
                        "rows": {{"variable_pointer": "{variable}", "values": ["0.08", "0.09"]}}}}"#
                ),
            )
            .unwrap()
        };
        let preview = table(
            "tvm.profitability_index",
            PI_PREVIEW,
            "/rate",
            "/profitability_index",
        );
        assert_eq!(preview["meta"]["method_status"], "available");
        assert_eq!(preview["meta"]["evaluated_method_status"], "preview");
        let conventions = preview["explain"]["conventions"].as_array().unwrap();
        assert!(conventions
            .iter()
            .any(|c| c.as_str().unwrap().starts_with(
                "warning FM-W016: Evaluated method tvm.profitability_index is preview"
            )));

        let dcf = table("dcf.fcff", DCF_V3, "/wacc", "/enterprise_value");
        assert_eq!(dcf["meta"]["evaluated_method_status"], "available");

        let available = table(
            "tv.gordon",
            r#"{"rate": "0.09", "growth": "0.02", "next_flow": "50"}"#,
            "/rate",
            "/terminal_value",
        );
        assert_eq!(available["meta"]["evaluated_method_status"], "available");
        let conventions = available["explain"]["conventions"].as_array().unwrap();
        assert!(!conventions
            .iter()
            .any(|c| c.as_str().unwrap().contains("is preview")));
    }

    #[test]
    fn promotion_list_names_registered_methods_once() {
        let mut seen = std::collections::BTreeSet::new();
        for id in AVAILABLE {
            assert!(seen.insert(id), "{id} is listed twice");
            assert!(method(id).is_ok(), "{id} is not registered");
        }
        assert!(is_listed("tv.gordon", AVAILABLE));
        assert!(!is_listed("tv.gordo", AVAILABLE));
        assert!(!is_listed("tv.gordonx", AVAILABLE));
    }

    #[test]
    fn every_method_has_a_schema() {
        for m in METHODS {
            assert!(input_schema(m.id).is_ok(), "{}", m.id);
        }
    }

    /// ADR 0014 G8 (issue #265): every method publishes the schema of its output and of its
    /// result envelope, each documented at the root.
    #[test]
    fn every_method_has_output_and_result_schemas() {
        for m in METHODS {
            let output = output_schema(m.id).unwrap();
            assert_eq!(output["type"], "object", "{}", m.id);
            assert!(
                output["description"].is_string(),
                "{}: document the output type",
                m.id
            );
            let result = result_schema(m.id).unwrap();
            let required = result["required"].as_array().unwrap();
            for key in ["method", "value", "explain", "meta"] {
                assert!(required.contains(&Value::from(key)), "{}: {key}", m.id);
            }
        }
        assert_eq!(
            output_schema("tvm.nope").unwrap_err().code(),
            FairmarkError::UnknownMethod(String::new()).code()
        );
    }

    /// ADR 0014 G5 (issue #258): the result schema describes the error document too, under a
    /// name no output type uses, and every error report validates against it.
    #[test]
    fn result_schemas_describe_the_error_report() {
        for m in METHODS {
            let result = result_schema(m.id).unwrap();
            assert_eq!(result["x-fairmark-error"], "#/$defs/FairmarkErrorResponse");
            let response = &result["$defs"]["FairmarkErrorResponse"];
            assert_eq!(
                response["required"],
                serde_json::json!(["error"]),
                "{}",
                m.id
            );
            let report = &result["$defs"]["FairmarkErrorReport"];
            for key in [
                "code", "message", "pointer", "pointers", "reason", "expected", "fix",
            ] {
                assert!(
                    report["required"]
                        .as_array()
                        .unwrap()
                        .contains(&Value::from(key)),
                    "{key}"
                );
            }
            assert!(result["$defs"]["FairmarkErrorReason"]["oneOf"].is_array());
            assert_eq!(report["properties"]["errors"]["minItems"], 1, "{}", m.id);
            assert!(report["required"]
                .as_array()
                .unwrap()
                .contains(&Value::from("errors")));
        }
        // The compact report of an analysis cell keeps its name, and its shape is the top-level
        // entry without `expected`, `fix` and `missing_any_of` (SPEC-0008 R27).
        let sensitivity = result_schema("analysis.sensitivity").unwrap();
        let cell = &sensitivity["$defs"]["ErrorReport"]["properties"];
        assert_eq!(
            cell.as_object().unwrap().keys().collect::<Vec<_>>(),
            ["code", "message", "pointer", "pointers", "reason"]
        );
    }

    /// ADR 0019: `canonical_value` rewrites the decimals of a stored value in canonical text,
    /// leaves a text that is not a decimal field as it is, and refuses an unknown method.
    #[test]
    fn canonical_value_rewrites_the_decimals_of_a_stored_value() {
        let mut stored = serde_json::json!({
            "npv": "906.250000",
            "present_values": ["-100.00", "0.0", "-0.000", "60"]
        });
        canonical_value("tvm.npv", &mut stored).unwrap();
        assert_eq!(
            stored,
            serde_json::json!({"npv": "906.25", "present_values": ["-100", "0", "0", "60"]})
        );
        let fresh = run(
            "tvm.npv",
            r#"{"rate": "0.10", "cash_flows": [-100, 60, 60]}"#,
        )
        .unwrap();
        let mut again = fresh["value"].clone();
        canonical_value("tvm.npv", &mut again).unwrap();
        assert_eq!(again, fresh["value"], "a canonical value is left as it is");
        // The name of a scenario is a label: it is not rewritten; its values are.
        let mut labelled = serde_json::json!({
            "scenarios": [{"name": "1.50", "value": [{"value": "12.50", "delta": "0.0"}]}]
        });
        canonical_value("analysis.scenarios", &mut labelled).unwrap();
        assert_eq!(labelled["scenarios"][0]["name"], "1.50");
        assert_eq!(labelled["scenarios"][0]["value"][0]["value"], "12.5");
        assert_eq!(labelled["scenarios"][0]["value"][0]["delta"], "0");
        let mut untouched = serde_json::json!({"npv": "1.50"});
        let error = canonical_value("no.such_method", &mut untouched).unwrap_err();
        assert_eq!(error.code(), "FM-E007");
        assert_eq!(untouched, serde_json::json!({"npv": "1.50"}));
    }

    /// ADR 0014 G7: decimals are returned as strings, and the output schema says so; a field
    /// skipped when empty is not required.
    #[test]
    fn output_schemas_describe_what_is_serialised() {
        let npv = output_schema("tvm.npv").unwrap();
        assert_eq!(npv["properties"]["npv"]["type"], "string");
        assert_eq!(npv["properties"]["npv"]["pattern"], r"^-?\d+(\.\d+)?$");
        let result = result_schema("tv.gordon").unwrap();
        let meta = &result["$defs"]["Meta"];
        let required = meta["required"].as_array().unwrap();
        assert!(required.contains(&Value::from("method_version")));
        assert!(required.contains(&Value::from("method_status")));
        assert!(required.contains(&Value::from("defaults_applied")));
        assert!(required.contains(&Value::from("envelope_version")));
        let seek = output_schema("analysis.goal_seek").unwrap();
        assert_eq!(
            seek["properties"]["inner_value"]["x-fairmark-output-of"],
            "/inner_method/id"
        );
        assert_eq!(
            seek["properties"]["solved_input"]["x-fairmark-input-of"],
            "/inner_method/id"
        );
    }

    #[test]
    fn same_input_same_hash_and_value() {
        let input = r#"{"rate": 0.1, "cash_flows": [-100, 60, 60]}"#;
        assert_eq!(
            run("tvm.npv", input).unwrap(),
            run("tvm.npv", input).unwrap()
        );
    }

    #[test]
    fn json_numbers_are_parsed_exactly() {
        let out = run("tvm.npv", r#"{"rate": 0, "cash_flows": [0.1, 0.2]}"#).unwrap();
        assert_eq!(out["value"]["npv"], "0.3");
    }

    #[test]
    fn a_field_named_like_the_date_marker_is_not_a_date_error() {
        let err = run(
            "tvm.npv",
            r#"{"rate": 0.1, "cash_flows": [1], "invalid date": 1}"#,
        )
        .unwrap_err();
        assert_eq!(err.code(), "FM-E001");
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let err = run("tvm.npv", r#"{"rate": 0.1, "cash_flows": [1], "typo": 1}"#).unwrap_err();
        assert_eq!(err.code(), "FM-E001");
    }

    /// The input conditions that only the computation can find, as `errors.md` lists them: the
    /// reconciliation of the statements, the rounding of a schedule, an instalment that never
    /// repays the loan and the count it solves over the limit, a generated date after
    /// 2199-12-31, and the minimum input of the ratios.
    const FOUND_BY_COMPUTATION: &[(&str, &str)] = &[
        ("statements.reorganise", "FM-E026"),
        ("loans.amortisation_schedule", "FM-E023"),
        ("loans.number_of_instalments", "FM-E021"),
        ("loans.number_of_instalments", "FM-E001"),
        ("dates.schedule", "FM-E009"),
        ("ratios.liquidity", "FM-E027"),
        ("ratios.working_capital", "FM-E027"),
        ("ratios.capital_structure", "FM-E027"),
        ("ratios.profitability", "FM-E027"),
        ("ratios.debt_service", "FM-E027"),
        ("ratios.covenants", "FM-E027"),
    ];

    /// The leaves of `value` that hold a number or a decimal string, as JSON pointers.
    fn numeric_leaves(value: &Value, at: String, out: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                for (k, v) in map {
                    numeric_leaves(
                        v,
                        format!("{at}/{}", k.replace('~', "~0").replace('/', "~1")),
                        out,
                    );
                }
            }
            Value::Array(items) => {
                for (i, v) in items.iter().enumerate() {
                    numeric_leaves(v, format!("{at}/{i}"), out);
                }
            }
            Value::Number(_) => out.push(at),
            Value::String(s) if crate::reading::is_decimal_text(s) => out.push(at),
            _ => {}
        }
    }

    /// The messages of every error in `e`, in order.
    fn messages(e: FairmarkError) -> Vec<(String, String)> {
        e.into_errors()
            .into_iter()
            .map(|e| (e.code().to_owned(), e.to_string()))
            .collect()
    }

    /// The validate-only path agrees with the computation (ADR 0014 G5): on every golden input,
    /// and on each with one number changed to a value often out of range, `validate` refuses
    /// exactly the inputs whose run reports input errors, with the same errors in the same
    /// order; an input it accepts fails, if at all, only with a computation error.
    #[test]
    fn validation_agrees_with_the_computation_on_every_golden_input() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden");
        let mut checked = 0u32;
        let mut failures: Vec<String> = Vec::new();
        for dir in std::fs::read_dir(root).unwrap() {
            let dir = dir.unwrap().path();
            let mut files: Vec<_> = std::fs::read_dir(&dir)
                .unwrap()
                .map(|f| f.unwrap().path())
                .collect();
            files.sort();
            let files = sample(files, |_| ());
            for (position, file) in files.into_iter().enumerate() {
                let case: Value =
                    serde_norway::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
                let (Some(id), Some(input)) = (case["method"].as_str(), case.get("input")) else {
                    continue;
                };
                let (id, input) = if id.starts_with("analysis.") {
                    match (input["method"].as_str(), input.get("base_input")) {
                        (Some(inner), Some(base)) if method(inner).is_ok() => (inner, base),
                        _ => continue,
                    }
                } else {
                    (id, input)
                };
                if id.starts_with("analysis.") || method(id).is_err() {
                    continue;
                }
                let mut leaves = Vec::new();
                numeric_leaves(input, String::new(), &mut leaves);
                let mut variants = vec![input.clone()];
                // Every case as given; the first cases of each method also changed, one
                // number at a time, which keeps the test within seconds without optimisation.
                let sampled = if position < 12 {
                    leaves.as_slice()
                } else {
                    &[]
                };
                for leaf in sampled.iter().step_by(sampled.len().div_ceil(6).max(1)) {
                    for value in ["-2", "0", "2"] {
                        let mut changed = input.clone();
                        *changed.pointer_mut(leaf).unwrap() = Value::String(value.to_owned());
                        variants.push(changed);
                    }
                }
                for variant in variants {
                    let validated = validate(id, &variant);
                    let ran = run(id, &variant.to_string());
                    let at = format!("{} {id} {variant}", file.display());
                    match (validated, ran) {
                        (Ok(()), Ok(_)) => {}
                        (Ok(()), Err(e)) => {
                            let codes: Vec<String> = e
                                .into_errors()
                                .iter()
                                .filter(|e| e.is_input_error())
                                .filter(|e| !FOUND_BY_COMPUTATION.contains(&(id, e.code())))
                                .map(|e| e.code().to_owned())
                                .collect();
                            if !codes.is_empty() {
                                failures.push(format!("accepted {id} {codes:?}: {at}"));
                            }
                        }
                        (Err(v), Err(r)) => {
                            if messages(v.clone()) != messages(r.clone()) {
                                failures.push(format!(
                                    "differ {id}: {:?} != {:?}: {at}",
                                    messages(v),
                                    messages(r)
                                ));
                            }
                        }
                        (Err(v), Ok(_)) => failures.push(format!("refused {id} {v}: {at}")),
                    }
                    checked += 1;
                }
            }
        }
        assert!(checked > pick(1500, 800), "{checked}");
        assert!(
            failures.is_empty(),
            "{}\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// Review of #279, S2: an evaluation inside an analysis costs one reading with `serde` and
    /// one computation of the inner method; the input the engine builds from a `base_input`
    /// already checked is not walked against the schema again, and schemas are built once.
    #[test]
    fn an_analysis_evaluation_costs_about_one_computation() {
        let (request, _) = sensitivity_of_a_dcf();
        run("analysis.sensitivity", &request).unwrap();
        // Deterministic: the request and its base input are walked against their schemas,
        // the 41 inputs the analysis builds are not.
        let before = crate::reading::WALKS.with(std::cell::Cell::get);
        run("analysis.sensitivity", &request).unwrap();
        let walks = crate::reading::WALKS.with(std::cell::Cell::get) - before;
        assert!(walks <= 2, "{walks} walks for one analysis");
    }

    /// A sensitivity of 41 evaluations of a golden DCF, and the DCF input alone.
    fn sensitivity_of_a_dcf() -> (String, String) {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/golden/dcf.fcff/three-stage-given-linear-decline-gordon.yaml");
        let case: Value = serde_norway::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let base = case["input"].clone();
        let text = base.to_string();
        let values: Vec<String> = (0..40).map(|i| format!("0.0{}", 70 + i % 30)).collect();
        let request = serde_json::json!({
            "method": "dcf.fcff", "base_input": base, "output_pointer": "/value_of_operations",
            "rows": {"variable_pointer": "/wacc", "values": values}
        })
        .to_string();
        (request, text)
    }

    /// Benchmark of S2, not run by default (a timing depends on the machine): 41 evaluations
    /// inside the analysis cost less than 41 direct runs, which read and check their input
    /// fully. Run with `cargo test --release -- --ignored analysis_evaluations_are_cheaper`.
    #[test]
    #[ignore = "benchmark: timing depends on the machine"]
    fn analysis_evaluations_are_cheaper_than_direct_runs() {
        let (request, text) = sensitivity_of_a_dcf();
        let time = |f: &dyn Fn()| {
            let mut best = std::time::Duration::MAX;
            for _ in 0..5 {
                let start = std::time::Instant::now();
                f();
                best = best.min(start.elapsed());
            }
            best
        };
        run("analysis.sensitivity", &request).unwrap();
        let analysis = time(&|| {
            run("analysis.sensitivity", &request).unwrap();
        });
        let direct = time(&|| {
            for _ in 0..41 {
                run("dcf.fcff", &text).unwrap();
            }
        });
        assert!(
            analysis * 10 <= direct * 9,
            "analysis {analysis:?} for 41 evaluations, 41 direct runs {direct:?}"
        );
    }

    /// The fields every input error declares it read: its pointer, the fields of its relation
    /// and the fields it otherwise read (ADR 0014 G5, review round 6).
    fn declared(e: &FairmarkError) -> Vec<String> {
        e.details().declared()
    }

    fn related(a: &str, b: &str) -> bool {
        let within =
            |i: &str, o: &str| i == o || i.strip_prefix(o).is_some_and(|r| r.starts_with('/'));
        within(a, b) || within(b, a)
    }

    /// Every leaf of `value`, with its JSON pointer.
    fn leaves(value: &Value, at: String, out: &mut Vec<(String, Value)>) {
        match value {
            Value::Object(map) => {
                for (k, v) in map {
                    leaves(
                        v,
                        format!("{at}/{}", k.replace('~', "~0").replace('/', "~1")),
                        out,
                    );
                }
            }
            Value::Array(items) => {
                for (i, v) in items.iter().enumerate() {
                    leaves(v, format!("{at}/{i}"), out);
                }
            }
            leaf => out.push((at, leaf.clone())),
        }
    }

    /// Every string of an `enum` or `const` in `schema`.
    fn closed_values(schema: &Value, out: &mut Vec<String>) {
        match schema {
            Value::Object(map) => {
                for (k, v) in map {
                    match (k.as_str(), v) {
                        ("enum", Value::Array(values)) => {
                            out.extend(values.iter().filter_map(|v| v.as_str().map(str::to_owned)))
                        }
                        ("const", Value::String(c)) => out.push(c.clone()),
                        _ => closed_values(v, out),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|v| closed_values(v, out)),
            _ => {}
        }
    }

    /// Values of the kind of `leaf` to put in its place; `None` stands for leaving it out.
    fn candidates(leaf: &Value, closed: &[String]) -> Vec<Option<Value>> {
        let mut out: Vec<Option<Value>> = vec![None];
        match leaf {
            Value::String(s) if crate::reading::is_decimal_text(s) => {
                for v in ["-5", "-1", "-0.5", "0", "0.03", "0.5", "1", "150"] {
                    out.push(Some(Value::from(v)));
                }
            }
            Value::Number(_) => {
                for v in [0u32, 1, 2, 7, 120] {
                    out.push(Some(Value::from(v)));
                }
                for v in ["-5", "0", "0.03", "150"] {
                    out.push(Some(Value::from(v)));
                }
            }
            Value::String(s) if closed.contains(s) => {
                out.extend(closed.iter().map(|c| Some(Value::from(c.as_str()))));
            }
            Value::String(_) => {
                for v in ["2020-01-31", "2030-06-30", "label", " "] {
                    out.push(Some(Value::from(v)));
                }
            }
            Value::Bool(b) => out.push(Some(Value::Bool(!b))),
            _ => {}
        }
        out
    }

    fn with(base: &Value, at: &str, v: &Option<Value>) -> Value {
        let mut x = base.clone();
        match v {
            Some(v) => {
                if let Some(slot) = x.pointer_mut(at) {
                    *slot = v.clone();
                }
            }
            None => {
                let (parent, key) = at.rsplit_once('/').unwrap();
                match x.pointer_mut(parent) {
                    Some(Value::Object(m)) => {
                        m.shift_remove(&key.replace("~1", "/").replace("~0", "~"));
                    }
                    _ => return base.clone(),
                }
            }
        }
        x
    }

    /// The input errors of `validate` on an input `serde` reads; `None` when it does not.
    fn errors_of(id: &str, input: &Value) -> Option<Vec<FairmarkError>> {
        let text = input.to_string();
        if !reads(id, &text) {
            return None;
        }
        Some(match validate(id, input) {
            Ok(()) => Vec::new(),
            Err(e) => e.into_errors(),
        })
    }

    /// Review round 6: every check declares the fields it reads (its pointer, the fields of its
    /// relation and the fields it otherwise read), and the declaration is complete: an error
    /// that declares no field `f` is found whatever value `f` has, or whether `f` is left out,
    /// among the values `serde` reads, those the method refuses included. This is what lets the
    /// reading run the method's checks beside a refused field, with a value put in its place:
    /// an error that declares no refused field does not depend on that value, and no check
    /// stops on that value before an independent check runs.
    ///
    /// On golden inputs, a first field is given a value that raises an error; then every other
    /// field, in turn, is given every candidate value of its kind, and the errors that do not
    /// declare it must be the same for every candidate. `FAIRMARK_SOUNDNESS_FILES` (golden
    /// files per method, default 3) and `FAIRMARK_SOUNDNESS_SINGLES` (first fields per file,
    /// default 4) widen the search.
    #[test]
    fn every_error_declares_the_fields_it_reads() {
        let per_method = count("FAIRMARK_SOUNDNESS_FILES", 3, 1);
        let singles_per_file = count("FAIRMARK_SOUNDNESS_SINGLES", 4, 2);
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden");
        let key = |e: &FairmarkError| (e.code(), e.details().pointer, e.to_string());
        let mut failures: Vec<String> = Vec::new();
        let mut compared = 0u32;
        let mut dirs: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .map(|d| d.unwrap().path())
            .collect();
        dirs.sort();
        for dir in dirs {
            let mut files: Vec<_> = std::fs::read_dir(&dir)
                .unwrap()
                .map(|f| f.unwrap().path())
                .collect();
            files.sort();
            for file in files.into_iter().take(per_method) {
                let case: Value =
                    serde_norway::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
                let (Some(id), Some(input)) = (case["method"].as_str(), case.get("input")) else {
                    continue;
                };
                if id.starts_with("analysis.") || method(id).is_err() {
                    continue;
                }
                let name = file.file_name().unwrap().to_string_lossy().into_owned();
                let mut closed = Vec::new();
                closed_values(&input_schema(id).unwrap(), &mut closed);
                let mut all = Vec::new();
                leaves(input, String::new(), &mut all);
                if all.len() < 2 {
                    continue;
                }
                // First fields spread over the input, each with its first value that raises an
                // input error.
                let mut singles: Vec<(String, Value)> = Vec::new();
                let stride = (all.len() / singles_per_file.max(1)).max(1);
                for (g, gv) in all.iter().step_by(stride) {
                    if singles.len() == singles_per_file {
                        break;
                    }
                    for c in candidates(gv, &closed) {
                        let x = with(input, g, &c);
                        if errors_of(id, &x).is_some_and(|e| !e.is_empty()) {
                            singles.push((g.clone(), x));
                            break;
                        }
                    }
                }
                for (g, x) in &singles {
                    for (f, fv) in &all {
                        if related(f, g) {
                            continue;
                        }
                        let mut values = candidates(fv, &closed);
                        values.push(Some(fv.clone()));
                        let found: Vec<(Option<Value>, Vec<FairmarkError>)> = values
                            .into_iter()
                            .filter_map(|v| errors_of(id, &with(x, f, &v)).map(|e| (v, e)))
                            .collect();
                        if found.len() < 2 {
                            continue;
                        }
                        compared += 1;
                        let undeclared = |errors: &[FairmarkError]| {
                            let mut keys: Vec<_> = errors
                                .iter()
                                .filter(|e| {
                                    let named = declared(e);
                                    !named.is_empty() && !named.iter().any(|p| related(p, f))
                                })
                                .map(key)
                                .collect();
                            keys.sort();
                            keys.dedup();
                            keys
                        };
                        let (first_value, first) = (&found[0].0, undeclared(&found[0].1));
                        for (v, errors) in &found[1..] {
                            let other = undeclared(errors);
                            if other == first {
                                continue;
                            }
                            type Key = (&'static str, Option<String>, String);
                            let only = |a: &[Key], b: &[Key]| -> Vec<String> {
                                a.iter()
                                    .filter(|k| !b.contains(k))
                                    .map(|(code, _, message)| format!("{code} {message}"))
                                    .collect()
                            };
                            failures.push(format!(
                                "{name} {id} [{g} changed]: {f} = {first_value:?} gives {:?}, \
                                 {f} = {v:?} gives {:?}",
                                only(&first, &other),
                                only(&other, &first),
                            ));
                        }
                    }
                }
            }
        }
        failures.sort();
        failures.dedup();
        assert!(compared > pick(1000, 300), "{compared}");
        assert!(
            failures.is_empty(),
            "{}\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// The fields left to their default that an error still names, each with the rule that
    /// asks for it. SPEC-0003 AC13b prevails (decision of 2026-12-30, issue #604): an error about
    /// the relation between two fields names both, even when one is left at its default, so a
    /// companion field refused with `requires` names its premium, given or not.
    const NAMED_DEFAULTS: &[(&str, &str, &str)] = &[
        (
            "coc.cost_of_equity",
            "/country_risk_premium",
            "SPEC-0003 AC13b: the premium the country exposure needs",
        ),
        (
            "coc.cost_of_equity",
            "/specific_risk_premium",
            "SPEC-0003 AC13b: the premium the justification needs",
        ),
    ];

    /// Review round 6: every field an error names is one the user can act on. Its pointer and
    /// pointers are declared reads of the error (so the reading can skip it beside a refused
    /// field), and each of them either exists in the input the user sent or is a field the
    /// user must give: an entry whose reason is `missing` or `requires`, defined by the input
    /// schema, a `requires` entry located at a field given (the alternatives of
    /// `FM-E027`, in `missing_any_of`, are fields to give by definition). No error names a field that
    /// only a value put in place of a refused one, or a default, brought into the input.
    ///
    /// On golden inputs of every method (analyses included), each leaf, in turn, is given
    /// every candidate value of its kind or left out. `FAIRMARK_ACTIONABLE_FILES` (golden files per
    /// method, default 4) and `FAIRMARK_ACTIONABLE_LEAVES` (leaves per file, default 16)
    /// widen the search.
    #[test]
    fn every_pointer_an_error_names_is_declared_and_actionable() {
        let per_method = count("FAIRMARK_ACTIONABLE_FILES", 4, 1);
        let leaves_per_file = count("FAIRMARK_ACTIONABLE_LEAVES", 16, 8);
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden");
        let mut failures: Vec<String> = Vec::new();
        let mut checked = 0u32;
        let mut dirs: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .map(|d| d.unwrap().path())
            .collect();
        dirs.sort();
        for dir in dirs {
            let mut files: Vec<_> = std::fs::read_dir(&dir)
                .unwrap()
                .map(|f| f.unwrap().path())
                .collect();
            files.sort();
            for file in files.into_iter().take(per_method) {
                let case: Value =
                    serde_norway::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
                let (Some(id), Some(input)) = (case["method"].as_str(), case.get("input")) else {
                    continue;
                };
                let Ok(schema) = input_schema(id) else {
                    continue;
                };
                let name = file.file_name().unwrap().to_string_lossy().into_owned();
                let mut closed = Vec::new();
                closed_values(&schema, &mut closed);
                let mut all = Vec::new();
                leaves(input, String::new(), &mut all);
                let stride = (all.len() / leaves_per_file.max(1)).max(1);
                let mut variants = vec![input.clone()];
                for (f, fv) in all.iter().step_by(stride) {
                    for c in candidates(fv, &closed) {
                        variants.push(with(input, f, &c));
                    }
                }
                for x in variants {
                    let Err(e) = run(id, &x.to_string()) else {
                        continue;
                    };
                    checked += 1;
                    // Declared reads: the pointer and pointers of every entry.
                    for inner in e.clone().into_errors() {
                        let d = inner.details();
                        let declared = d.declared();
                        for p in d.pointer.iter().chain(&d.pointers) {
                            if !declared.contains(p) {
                                failures.push(format!("{name} {id}: {p} not declared"));
                            }
                        }
                    }
                    // Actionable: each named field exists or is one the user must give.
                    let report = serde_json::to_value(e.to_report()).unwrap();
                    let defaults = defaulted(id, &x.to_string());
                    let inner_schema = |p: &str| {
                        // A pointer under `/base_input` is defined by the method it names.
                        match (p.strip_prefix("/base_input"), x["method"].as_str()) {
                            (Some(rest), Some(m)) if id.starts_with("analysis.") => input_schema(m)
                                .ok()
                                .map(|s| (s, x["base_input"].clone(), rest.to_owned())),
                            _ => Some((schema.clone(), x.clone(), p.to_owned())),
                        }
                    };
                    for entry in report["errors"].as_array().unwrap() {
                        // Final review of #279, finding 2: every `FM-E001` has a reason.
                        if entry["code"] == "FM-E001" && entry["reason"].is_null() {
                            failures.push(format!(
                                "{name} {id}: FM-E001 without reason: {}",
                                entry["message"]
                            ));
                        }
                        let reason = entry["reason"].as_str().unwrap_or("");
                        let to_give = matches!(reason, "missing" | "requires");
                        let named = entry["pointer"].as_str().into_iter().chain(
                            entry["pointers"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .filter_map(Value::as_str),
                        );
                        let top = entry["pointer"].as_str();
                        for p in named {
                            if x.pointer(p).is_some() {
                                continue;
                            }
                            // Finding 3: a field left to its default is never named, except
                            // the premia that SPEC-0003 AC13b names as the other side of a
                            // companion field refused (`NAMED_DEFAULTS`).
                            let named_default = NAMED_DEFAULTS
                                .iter()
                                .any(|(m, f, _)| *m == id && *f == p && reason == "requires");
                            if defaults.iter().any(|d| d == p) && !named_default {
                                failures.push(format!(
                                    "{name} {id}: {} {reason} names {p}, left to its default",
                                    entry["code"]
                                ));
                                continue;
                            }
                            // Finding 4: an absent field is one the schema defines, and a
                            // `requires` entry is located at a field the input holds.
                            let defined = inner_schema(p)
                                .is_some_and(|(s, v, rest)| crate::reading::defines(&s, &v, &rest));
                            let located =
                                reason != "requires" || top.is_some_and(|t| x.pointer(t).is_some());
                            if !to_give || !defined || !located {
                                failures.push(format!(
                                    "{name} {id}: {} {reason} names {p}, absent from the input \
                                     (defined by the schema: {defined}, located: {located})",
                                    entry["code"]
                                ));
                            }
                        }
                    }
                }
            }
        }
        failures.sort();
        failures.dedup();
        assert!(checked > pick(1000, 900), "{checked}");
        assert!(
            failures.is_empty(),
            "{}\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// Golden inputs of every method other than the analyses, with the seeds of the final
    /// review of #279: a `dcf.fcff` input with two stages built up from lines.
    fn property_inputs(per_method: usize) -> Vec<(String, String, Value)> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden");
        let mut out = Vec::new();
        let mut dirs: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .map(|d| d.unwrap().path())
            .collect();
        dirs.sort();
        for dir in dirs {
            let mut files: Vec<_> = std::fs::read_dir(&dir)
                .unwrap()
                .map(|f| f.unwrap().path())
                .collect();
            files.sort();
            let seed = files
                .iter()
                .position(|f| f.ends_with("stage-with-build-up-lines.yaml"));
            for (position, file) in files.into_iter().enumerate() {
                if position >= per_method && Some(position) != seed {
                    continue;
                }
                let case: Value =
                    serde_norway::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
                let (Some(id), Some(input)) = (case["method"].as_str(), case.get("input")) else {
                    continue;
                };
                if id.starts_with("analysis.") || method(id).is_err() {
                    continue;
                }
                let name = file.file_name().unwrap().to_string_lossy().into_owned();
                if Some(position) == seed {
                    let line = serde_json::json!({"ebit": "1200",
                        "depreciation_and_amortisation": "350", "capital_expenditure": "420",
                        "change_in_net_working_capital": "65"});
                    let mut two = input.clone();
                    two["stages"] = serde_json::json!([
                        {"periods": 2, "projection": "given", "lines": [line.clone(), line.clone()]},
                        {"periods": 2, "projection": "given", "lines": [line.clone(), line]}
                    ]);
                    out.push(("seed: two line stages".to_owned(), id.to_owned(), two));
                }
                out.push((name, id.to_owned(), input.clone()));
            }
        }
        out
    }

    /// Final review of #279, finding 5: refusals do not hide one another. For two fields `a`
    /// and `b`, each given a value that raises an error alone, the errors of the input with
    /// both values contain every error raised by `a` alone that does not declare `b`, and every
    /// error raised by `b` alone that does not declare `a`. `FAIRMARK_PAIRWISE_FILES` (golden
    /// files per method, default 2) and `FAIRMARK_PAIRWISE_SINGLES` (fields per input, default
    /// 8; every value of a line field of the seed is tried) widen the search.
    #[test]
    fn no_refusal_hides_an_independent_one() {
        let per_method = count("FAIRMARK_PAIRWISE_FILES", 2, 1);
        let singles_per_input = count("FAIRMARK_PAIRWISE_SINGLES", 8, 4);
        let key = |e: &FairmarkError| (e.code(), e.details().pointer, e.to_string());
        let mut failures: Vec<String> = Vec::new();
        let mut compared = 0u32;
        for (name, id, input) in property_inputs(per_method) {
            let mut closed = Vec::new();
            closed_values(&input_schema(&id).unwrap(), &mut closed);
            let mut all = Vec::new();
            leaves(&input, String::new(), &mut all);
            // The financing fields of a line are absent from the seed: add them as leaves.
            if name.starts_with("seed:") {
                for i in 0..2 {
                    all.push((
                        format!("/stages/{i}/lines/0/net_borrowing"),
                        Value::from("10"),
                    ));
                }
            }
            let mut singles: Vec<(String, Option<Value>)> = Vec::new();
            let stride = if name.starts_with("seed:") {
                1
            } else {
                (all.len() / singles_per_input.max(1)).max(1)
            };
            for (f, fv) in all.iter().step_by(stride) {
                let mut values = candidates(fv, &closed);
                values.push(Some(fv.clone()));
                for c in values {
                    let x = set(&input, f, &c);
                    if errors_of(&id, &x).is_some_and(|e| !e.is_empty()) {
                        singles.push((f.clone(), c));
                        break;
                    }
                }
            }
            for (i, (a, va)) in singles.iter().enumerate() {
                for (b, vb) in &singles[i + 1..] {
                    if related(a, b) {
                        continue;
                    }
                    let xa = set(&input, a, va);
                    let xb = set(&input, b, vb);
                    let xab = set(&xa, b, vb);
                    let (Some(ea), Some(eb), Some(eab)) = (
                        errors_of(&id, &xa),
                        errors_of(&id, &xb),
                        errors_of(&id, &xab),
                    ) else {
                        continue;
                    };
                    compared += 1;
                    let both: Vec<_> = eab.iter().map(key).collect();
                    let kept = |errors: &[FairmarkError], other: &str| -> Vec<String> {
                        errors
                            .iter()
                            .filter(|e| !declared(e).iter().any(|p| related(p, other)))
                            .filter(|e| !both.contains(&key(e)))
                            .map(|e| format!("{} {}", e.code(), e))
                            .collect()
                    };
                    for lost in kept(&ea, b).into_iter().chain(kept(&eb, a)) {
                        failures.push(format!("{name} {id} [{a} + {b}]: lost {lost}"));
                    }
                }
            }
        }
        failures.sort();
        failures.dedup();
        assert!(compared > pick(300, 250), "{compared}");
        assert!(
            failures.is_empty(),
            "{}\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// `base` with the leaf at `at` set to `v`, or added when absent, or removed for `None`.
    fn set(base: &Value, at: &str, v: &Option<Value>) -> Value {
        let mut x = base.clone();
        let (parent, key) = at.rsplit_once('/').unwrap();
        let key = key.replace("~1", "/").replace("~0", "~");
        match (x.pointer_mut(parent), v) {
            (Some(Value::Object(m)), Some(v)) => {
                m.insert(key, v.clone());
            }
            (Some(Value::Object(m)), None) => {
                m.shift_remove(&key);
            }
            (Some(Value::Array(a)), Some(v)) => {
                if let Some(slot) = key.parse::<usize>().ok().and_then(|i| a.get_mut(i)) {
                    *slot = v.clone();
                }
            }
            _ => return base.clone(),
        }
        x
    }

    /// Every golden case that expects a result: (file name, method id, input). Analyses
    /// included.
    pub(crate) fn golden_results() -> Vec<(String, String, Value)> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden");
        let mut dirs: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .map(|d| d.unwrap().path())
            .collect();
        dirs.sort();
        let mut out = Vec::new();
        for dir in dirs {
            let mut files: Vec<_> = std::fs::read_dir(&dir)
                .unwrap()
                .map(|f| f.unwrap().path())
                .collect();
            files.sort();
            let files = sample(files, |_| ());
            for file in files {
                let case: Value =
                    serde_norway::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
                if case.get("expect_error").is_some() {
                    continue;
                }
                let (Some(id), Some(input)) = (case["method"].as_str(), case.get("input")) else {
                    continue;
                };
                let dir_name = dir.file_name().unwrap().to_string_lossy().into_owned();
                let name = file.file_name().unwrap().to_string_lossy().into_owned();
                out.push((format!("{dir_name}/{name}"), id.to_owned(), input.clone()));
            }
        }
        out
    }

    /// The keys of the object `v`, in order.
    fn keys(v: &Value) -> Vec<&str> {
        v.as_object()
            .map(|m| m.keys().map(String::as_str).collect())
            .unwrap_or_default()
    }

    /// SPEC-0012 AC1, AC2 and AC3 (R1 to R4): on every golden input, the result has exactly the
    /// keys of ADR 0014 G4 in order, `meta.envelope_version` is the integer 2, `explain` is
    /// `{formula, steps, conventions}`, and the three diagnostics arrays and
    /// `meta.defaults_applied` are always present.
    #[test]
    fn every_result_has_the_envelope_of_g4() {
        let mut failures = Vec::new();
        let mut checked = 0u32;
        for (name, id, input) in golden_results() {
            let out = match run(&id, &input.to_string()) {
                Ok(out) => out,
                Err(e) => {
                    failures.push(format!("{name}: {e}"));
                    continue;
                }
            };
            checked += 1;
            if keys(&out) != ["method", "value", "explain", "diagnostics", "meta"] {
                failures.push(format!("{name}: top-level keys {:?}", keys(&out)));
            }
            if keys(&out["explain"]) != ["formula", "steps", "conventions"] {
                failures.push(format!("{name}: explain keys {:?}", keys(&out["explain"])));
            }
            if keys(&out["diagnostics"]) != ["not_computed", "warnings", "checks"]
                || !["not_computed", "warnings", "checks"]
                    .iter()
                    .all(|k| out["diagnostics"][k].is_array())
            {
                failures.push(format!("{name}: diagnostics {}", out["diagnostics"]));
            }
            let meta = &out["meta"];
            let mut want = vec!["engine_version", "envelope_version", "method_version"];
            want.push("method_status");
            if id.starts_with("analysis.") {
                want.push("evaluated_method_status");
            }
            want.extend([
                "input_hash",
                "number_format",
                "arithmetic",
                "defaults_applied",
            ]);
            if keys(meta) != want {
                failures.push(format!("{name}: meta keys {:?}", keys(meta)));
            }
            // SPEC-0014 R36, AC28: without the option, the format recorded is `standard`.
            if meta["number_format"] != "standard" {
                failures.push(format!("{name}: number_format {}", meta["number_format"]));
            }
            if meta["envelope_version"] != 2u32 {
                failures.push(format!(
                    "{name}: envelope_version {}",
                    meta["envelope_version"]
                ));
            }
            if !meta["defaults_applied"].is_array() {
                failures.push(format!(
                    "{name}: defaults_applied {}",
                    meta["defaults_applied"]
                ));
            }
        }
        assert!(checked > pick(300, 50), "{checked}");
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// SPEC-0012 AC3 (R3): a result with nothing to report has the empty arrays, not missing
    /// keys.
    #[test]
    fn a_result_without_diagnostics_has_empty_arrays() {
        let out = run(
            "tvm.npv",
            r#"{"rate": "0.1", "cash_flows": [-100, 60, 60]}"#,
        )
        .unwrap();
        assert_eq!(
            out["diagnostics"],
            serde_json::json!({"not_computed": [], "warnings": [], "checks": []})
        );
        assert_eq!(out["meta"]["defaults_applied"], serde_json::json!([]));
        assert_eq!(out["meta"]["envelope_version"], 2);
        assert!(out["explain"].get("method").is_none());
    }

    /// SPEC-0012 AC3 (R2, R3, R4): the result schema of every method requires the diagnostics
    /// block with its three arrays, `meta.envelope_version` and `meta.defaults_applied`, and
    /// `explain` has no `method`.
    #[test]
    fn result_schemas_require_the_diagnostics() {
        let has = |schema: &Value, key: &str| {
            schema["required"]
                .as_array()
                .is_some_and(|r| r.contains(&Value::from(key)))
        };
        for m in METHODS {
            let result = result_schema(m.id).unwrap();
            let props: Vec<&str> = keys(&result["properties"]);
            assert_eq!(
                props,
                ["method", "value", "explain", "diagnostics", "meta"],
                "{}",
                m.id
            );
            for key in ["method", "value", "explain", "diagnostics", "meta"] {
                assert!(has(&result, key), "{}: {key}", m.id);
            }
            let defs = &result["$defs"];
            for key in ["not_computed", "warnings", "checks"] {
                assert!(
                    has(&defs["Diagnostics"], key),
                    "{}: diagnostics {key}",
                    m.id
                );
            }
            for key in ["envelope_version", "number_format", "defaults_applied"] {
                assert!(has(&defs["Meta"], key), "{}: meta {key}", m.id);
            }
            assert_eq!(
                keys(&defs["Explain"]["properties"]),
                ["formula", "steps", "conventions"],
                "{}",
                m.id
            );
        }
    }

    /// True when a property schema holds text: a string, or a list of strings (`null`
    /// allowed), following `$ref` into the `$defs` of `root` and the members of `anyOf` and
    /// `oneOf`. A list of objects that carry pointers is not a pointer field (SPEC-0012 AC10).
    fn holds_text(property: &Value, root: &Value) -> bool {
        fn resolve<'a>(s: &'a Value, root: &'a Value) -> &'a Value {
            match s["$ref"].as_str().and_then(|r| r.strip_prefix("#/$defs/")) {
                Some(name) => resolve(&root["$defs"][name], root),
                None => s,
            }
        }
        fn kinds(s: &Value, root: &Value, out: &mut Vec<String>) {
            let s = resolve(s, root);
            match &s["type"] {
                Value::String(t) => out.push(t.clone()),
                Value::Array(ts) => {
                    out.extend(ts.iter().filter_map(|t| t.as_str().map(str::to_owned)))
                }
                _ => {}
            }
            for key in ["anyOf", "oneOf"] {
                for member in s[key].as_array().into_iter().flatten() {
                    kinds(member, root, out);
                }
            }
        }
        let s = resolve(property, root);
        let mut own = Vec::new();
        kinds(s, root, &mut own);
        let mut items = Vec::new();
        kinds(&s["items"], root, &mut items);
        for key in ["anyOf", "oneOf"] {
            for member in s[key].as_array().into_iter().flatten() {
                kinds(&resolve(member, root)["items"], root, &mut items);
            }
        }
        own.iter().any(|t| t == "string")
            || (own.iter().any(|t| t == "array") && items.iter().any(|t| t == "string"))
    }

    /// Every property of `schema` (its `$defs` included) that holds text and whose description
    /// says it holds a JSON pointer ("JSON pointer" or "RFC 6901"), with its location.
    fn pointer_properties(schema: &Value, root: &Value, at: &str, out: &mut Vec<(String, String)>) {
        match schema {
            Value::Object(map) => {
                for (key, sub) in map {
                    match key.as_str() {
                        "properties" => {
                            for (name, property) in sub.as_object().into_iter().flatten() {
                                let description = property["description"]
                                    .as_str()
                                    .unwrap_or("")
                                    .to_ascii_lowercase();
                                let says = description.contains("json pointer")
                                    || description.contains("rfc 6901");
                                if holds_text(property, root) && says {
                                    out.push((format!("{at}/{name}"), name.clone()));
                                }
                                pointer_properties(property, root, &format!("{at}/{name}"), out);
                            }
                        }
                        "$defs" => {
                            for (name, def) in sub.as_object().into_iter().flatten() {
                                pointer_properties(def, root, &format!("$defs/{name}"), out);
                            }
                        }
                        _ => pointer_properties(sub, root, at, out),
                    }
                }
            }
            Value::Array(items) => items
                .iter()
                .for_each(|i| pointer_properties(i, root, at, out)),
            _ => {}
        }
    }

    /// A name of ADR 0014 G4 as amended (decision 7 of SPEC-0012) for a field that holds
    /// pointers.
    fn is_pointer_name(name: &str) -> bool {
        matches!(name, "pointer" | "pointers" | "missing_any_of")
            || ["_pointer", "_pointers"].iter().any(|suffix| {
                name.strip_suffix(suffix).is_some_and(|stem| {
                    !stem.is_empty()
                        && stem
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                })
            })
    }

    #[test]
    fn pointer_names_are_recognised() {
        for ok in [
            "pointer",
            "pointers",
            "missing_any_of",
            "output_pointer",
            "source_pointers",
        ] {
            assert!(is_pointer_name(ok), "{ok}");
        }
        for bad in [
            "output",
            "variable",
            "sources",
            "_pointer",
            "Pointer",
            "x_pointerz",
        ] {
            assert!(!is_pointer_name(bad), "{bad}");
        }
    }

    /// Constitution, principle I: no input has a binary floating-point field. `schemars`
    /// writes `"format": "double"` for `f64` and `"format": "float"` for `f32`; no input
    /// schema of any method holds either, so `serde` never expects `f32` or `f64` and
    /// `reading::plain` needs no words for them (issue #368).
    #[test]
    fn no_input_schema_has_a_floating_point_field() {
        fn formats(v: &Value, at: String, out: &mut Vec<String>) {
            match v {
                Value::Object(m) => {
                    if let Some(Value::String(f)) = m.get("format") {
                        if f == "double" || f == "float" {
                            out.push(format!("{at}: {f}"));
                        }
                    }
                    for (k, x) in m {
                        formats(x, format!("{at}/{k}"), out);
                    }
                }
                Value::Array(a) => {
                    for (i, x) in a.iter().enumerate() {
                        formats(x, format!("{at}/{i}"), out);
                    }
                }
                _ => {}
            }
        }
        let mut found = Vec::new();
        for m in METHODS {
            formats(&input_schema(m.id).unwrap(), m.id.to_owned(), &mut found);
        }
        assert!(METHODS.len() > 30, "{}", METHODS.len());
        assert!(found.is_empty(), "{}", found.join("\n"));
        // The walk finds the format schemars gives to a floating-point field.
        let mut probe = Vec::new();
        formats(
            &serde_json::json!({"properties": {"x": {"type": "number", "format": "double"}}}),
            String::new(),
            &mut probe,
        );
        assert_eq!(probe, ["/properties/x: double"]);
    }

    /// SPEC-0012 AC10 (R11, R12, R20): every property of every input schema and every result
    /// schema that holds a JSON pointer is named per ADR 0014 G4 as amended, with no exemption.
    #[test]
    fn every_pointer_field_follows_g4() {
        let mut misnamed = Vec::new();
        let mut seen = 0u32;
        for m in METHODS {
            for (side, schema) in [
                ("input", input_schema(m.id).unwrap()),
                ("result", result_schema(m.id).unwrap()),
            ] {
                let mut found = Vec::new();
                pointer_properties(&schema, &schema, "", &mut found);
                for (at, name) in found {
                    seen += 1;
                    if !is_pointer_name(&name) {
                        misnamed.push(format!("{} {side} {at}", m.id));
                    }
                }
            }
        }
        misnamed.sort();
        misnamed.dedup();
        assert!(seen > 100, "{seen}");
        assert!(misnamed.is_empty(), "{}", misnamed.join("\n"));
    }

    /// Every property named `name` anywhere in `schema`, with its schema.
    fn properties_named<'a>(schema: &'a Value, out: &mut Vec<(&'a str, &'a Value)>) {
        match schema {
            Value::Object(map) => {
                for (key, sub) in map {
                    if key == "properties" {
                        for (name, property) in sub.as_object().into_iter().flatten() {
                            out.push((name.as_str(), property));
                        }
                    }
                    properties_named(sub, out);
                }
            }
            Value::Array(items) => items.iter().for_each(|i| properties_named(i, out)),
            _ => {}
        }
    }

    /// SPEC-0012 AC10, the reverse check: every property named `pointer`, `pointers`,
    /// `*_pointer` or `*_pointers`, in every input schema and every result schema, says in its
    /// description that it holds a JSON pointer, so the naming walk cannot miss it.
    #[test]
    fn every_pointer_name_is_described_as_a_json_pointer() {
        let mut silent = Vec::new();
        for m in METHODS {
            for (side, schema) in [
                ("input", input_schema(m.id).unwrap()),
                ("result", result_schema(m.id).unwrap()),
            ] {
                let mut found = Vec::new();
                properties_named(&schema, &mut found);
                for (name, property) in found {
                    if !is_pointer_name(name) || name == "missing_any_of" {
                        continue;
                    }
                    let description = property["description"]
                        .as_str()
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if !(description.contains("json pointer") || description.contains("rfc 6901")) {
                        silent.push(format!("{} {side} {name}: {description:?}", m.id));
                    }
                }
            }
        }
        silent.sort();
        silent.dedup();
        assert!(silent.is_empty(), "{}", silent.join("\n"));
    }

    /// Text fields that may start with `/` without holding a pointer.
    const TEXT_FIELDS: [&str; 5] = ["formula", "label", "conventions", "message", "reason"];

    /// Every string value of `v` that starts with `/`, with the name of the property that
    /// holds it (the nearest object key; an array keeps the key of its property).
    fn slashed<'a>(v: &'a Value, key: &'a str, out: &mut Vec<(&'a str, &'a str)>) {
        match v {
            Value::String(s) if s.starts_with('/') => out.push((key, s)),
            Value::Array(items) => items.iter().for_each(|i| slashed(i, key, out)),
            Value::Object(map) => {
                for (k, x) in map {
                    if !TEXT_FIELDS.contains(&k.as_str()) {
                        slashed(x, k, out);
                    }
                }
            }
            _ => {}
        }
    }

    /// SPEC-0012 AC10, by value: on every golden input and its result, every string value that
    /// starts with `/` (a JSON pointer) sits under a name of ADR 0014 G4, the inputs and outputs
    /// of an evaluated method included (`base_input`, `solved_input`, `inner_value`).
    #[test]
    fn every_pointer_value_sits_under_a_g4_name() {
        let mut misnamed = Vec::new();
        let mut seen = 0u32;
        for (name, id, input) in golden_results() {
            let out = run(&id, &input.to_string()).unwrap();
            let mut found = Vec::new();
            slashed(&input, "", &mut found);
            slashed(&out, "", &mut found);
            for (key, value) in found {
                seen += 1;
                if !is_pointer_name(key) {
                    misnamed.push(format!("{name}: {key} = {value}"));
                }
            }
        }
        misnamed.sort();
        misnamed.dedup();
        assert!(seen > pick(1000, 350), "{seen}");
        assert!(misnamed.is_empty(), "{}", misnamed.join("\n"));
    }

    /// The input pointer `p` names a field of `input`, or a field the method filled in with its
    /// default (listed in `meta.defaults_applied`), or a field within one.
    fn resolves_in_input(input: &Value, out: &Value, p: &str) -> bool {
        let within =
            |i: &str, o: &str| i == o || i.strip_prefix(o).is_some_and(|r| r.starts_with('/'));
        input.pointer(p).is_some()
            || out["meta"]["defaults_applied"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|d| d["pointer"].as_str())
                .any(|d| within(p, d))
    }

    /// Inside an analysis, the input pointer `p` names, under `/base_input`, a field of the base
    /// input or one the evaluated method fills in with its default.
    fn resolves_in_base_input(input: &Value, p: &str) -> bool {
        let (Some(rest), Some(inner), Some(base)) = (
            p.strip_prefix("/base_input"),
            input["method"].as_str(),
            input.get("base_input"),
        ) else {
            return false;
        };
        run(inner, &base.to_string()).is_ok_and(|out| resolves_in_input(base, &out, rest))
    }

    /// SPEC-0012 AC10 (R11): on every golden result, every pointer of the diagnostics resolves
    /// where its field says: `not_computed[].pointer` and `checks[].pointer` in the result, a
    /// warning in the result when it is `/value` or starts with `/value/`, otherwise in the input
    /// sent (with its defaults); the input pointers of a reconciled check in the input sent.
    #[test]
    fn every_diagnostics_pointer_resolves() {
        let mut failures = Vec::new();
        let mut seen = 0u32;
        for (name, id, input) in golden_results() {
            let out = run(&id, &input.to_string()).unwrap();
            let d = &out["diagnostics"];
            let all = |key: &str| d[key].as_array().cloned().unwrap_or_default();
            for e in all("not_computed").iter().chain(&all("checks")) {
                seen += 1;
                let p = e["pointer"].as_str().unwrap_or("<none>");
                if !crate::diagnostics::is_result_pointer(p) || out.pointer(p).is_none() {
                    failures.push(format!("{name}: {p} does not resolve in the result"));
                }
            }
            for c in all("checks") {
                if c["status"] != "reconciled" {
                    continue;
                }
                for p in c["pointers"].as_array().into_iter().flatten() {
                    let p = p.as_str().unwrap();
                    if !resolves_in_input(&input, &out, p) {
                        failures.push(format!("{name}: check {} {p} not in the input", c["id"]));
                    }
                }
            }
            for w in all("warnings") {
                seen += 1;
                let Some(p) = w["pointer"].as_str() else {
                    continue;
                };
                let ok = if crate::diagnostics::is_result_pointer(p) {
                    out.pointer(p).is_some()
                } else {
                    resolves_in_input(&input, &out, p) || resolves_in_base_input(&input, p)
                };
                if !ok {
                    failures.push(format!(
                        "{name}: warning {} at {p} does not resolve",
                        w["code"]
                    ));
                }
            }
        }
        assert!(seen > pick(1000, 80), "{seen}");
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// `value` with the keys of every object in reverse order.
    fn reversed(value: &Value) -> Value {
        match value {
            Value::Object(map) => Value::Object(
                map.iter()
                    .rev()
                    .map(|(k, v)| (k.clone(), reversed(v)))
                    .collect(),
            ),
            Value::Array(items) => Value::Array(items.iter().map(reversed).collect()),
            other => other.clone(),
        }
    }

    /// SPEC-0012 AC11 (R13): two runs of every golden input give byte-identical diagnostics,
    /// and so does the input with the keys of every object reversed.
    #[test]
    fn diagnostics_are_deterministic() {
        let mut failures = Vec::new();
        for (name, id, input) in golden_results() {
            let text = |input: &Value| {
                let out = run(&id, &input.to_string()).unwrap();
                assert!(out["diagnostics"].is_object(), "{name}: no diagnostics");
                serde_json::to_string(&out["diagnostics"]).unwrap()
            };
            let first = text(&input);
            if text(&input) != first || text(&reversed(&input)) != first {
                failures.push(name);
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// Final review of #279, finding 2: whatever form a number takes in a decimal field (an
    /// exponent, a value too large, too many digits), no `FM-E001` is without a reason.
    #[test]
    fn no_number_form_gives_an_error_without_reason() {
        let forms = [
            "1e30",
            "\"1e30\"",
            "1E-30",
            "\"1e-30\"",
            "1e999999",
            "\"-1E+999999\"",
            "123456789012345678901234567890",
            "\"0.0000000000000000000000000000000001\"",
        ];
        let mut failures = Vec::new();
        let mut checked = 0u32;
        for (name, id, input) in property_inputs(pick(2, 1)) {
            let mut all = Vec::new();
            leaves(&input, String::new(), &mut all);
            let decimal: Vec<String> = all
                .into_iter()
                .filter(|(_, v)| match v {
                    Value::String(s) => crate::reading::is_decimal_text(s),
                    Value::Number(n) => !n.is_u64() && !n.is_i64() || n.to_string().contains('.'),
                    _ => false,
                })
                .map(|(p, _)| p)
                .take(6)
                .collect();
            for at in decimal {
                for form in forms {
                    let x = set(&input, &at, &Some(serde_json::from_str(form).unwrap()));
                    let Err(e) = run(&id, &x.to_string()) else {
                        continue;
                    };
                    checked += 1;
                    let report = serde_json::to_value(e.to_report()).unwrap();
                    for entry in report["errors"].as_array().unwrap() {
                        if entry["code"] == "FM-E001" && entry["reason"].is_null() {
                            failures
                                .push(format!("{name} {id} {at} = {form}: {}", entry["message"]));
                        }
                    }
                }
            }
        }
        assert!(checked > pick(1700, 700), "{checked}");
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// The JSON pointer of every member of every object of `value`, at any depth, and of every
    /// element of every array, in document order: `(pointer, is_member)`.
    fn positions(value: &Value, at: &str, out: &mut Vec<(String, bool)>) {
        match value {
            Value::Object(map) => {
                for (k, v) in map {
                    let p = format!("{at}/{}", k.replace('~', "~0").replace('/', "~1"));
                    out.push((p.clone(), true));
                    positions(v, &p, out);
                }
            }
            Value::Array(items) => {
                for (i, v) in items.iter().enumerate() {
                    let p = format!("{at}/{i}");
                    out.push((p.clone(), false));
                    positions(v, &p, out);
                }
            }
            _ => {}
        }
    }

    /// What a caller receives for `input`: the result envelope, or the error report.
    fn outcome(id: &str, input: &Value) -> Value {
        match run(id, &input.to_string()) {
            Ok(out) => out,
            Err(e) => serde_json::json!({"error": e.to_report()}),
        }
    }

    /// The entries of an error outcome: the report itself, or each of its `errors`.
    fn entries(outcome: &Value) -> Vec<&Value> {
        let Some(report) = outcome.get("error") else {
            return Vec::new();
        };
        match report["errors"].as_array() {
            Some(errors) if !errors.is_empty() => errors.iter().collect(),
            _ => vec![report],
        }
    }

    /// SPEC-0014 AC1, AC2 and AC4 (R1 to R3, R5): on every golden input, each member of every
    /// object, at any depth (`base_input` of an analysis included), set to `null` gives exactly
    /// what the same input without the key gives: the same envelope, `meta.defaults_applied`
    /// and `meta.input_hash` included, for a member that is not required; the same error report,
    /// `FM-E001` `missing` at the member's pointer with the fix of a missing field, for a
    /// required one.
    #[test]
    fn a_null_member_reads_as_an_absent_key() {
        let mut failures = Vec::new();
        let (mut optional, mut required) = (0u32, 0u32);
        for (name, id, input) in golden_results() {
            let mut all = Vec::new();
            positions(&input, "", &mut all);
            for (at, _) in all.into_iter().filter(|(_, member)| *member) {
                let absent = outcome(&id, &with(&input, &at, &None));
                let null = outcome(&id, &with(&input, &at, &Some(Value::Null)));
                let missing = entries(&absent)
                    .iter()
                    .any(|e| e["pointer"] == at.as_str() && e["reason"] == "missing");
                if missing {
                    required += 1;
                } else if absent.get("error").is_none() {
                    optional += 1;
                }
                if null != absent {
                    let hash = |o: &Value| o["meta"]["input_hash"].clone();
                    failures.push(format!(
                        "{name} {at}: null {} the absent key{}",
                        if missing {
                            "is not reported as"
                        } else {
                            "differs from"
                        },
                        if hash(&null) == hash(&absent) {
                            String::new()
                        } else {
                            " (input_hash differs)".to_owned()
                        }
                    ));
                }
            }
        }
        assert!(optional > pick(500, 40), "{optional}");
        assert!(required > pick(500, 40), "{required}");
        assert!(
            failures.is_empty(),
            "{} failures:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// The array elements whose `null` keeps its meaning of `statements.reorganise` v2 until
    /// v3 (decision P11): "does not apply" in `amounts`, "not given" in `interest_cost`.
    fn null_element_has_a_meaning(id: &str, at: &str) -> bool {
        let tokens: Vec<&str> = at.split('/').collect();
        id == "statements.reorganise"
            && matches!(
                tokens.as_slice(),
                ["", "adjustments", _, "amounts" | "interest_cost", _]
            )
    }

    /// SPEC-0014 AC3 (R4): on every golden input, an array element set to `null` is refused
    /// with `FM-E001` `type` at the element's pointer, in every method with an array input,
    /// except the elements of `statements.reorganise` v2 that give `null` a meaning (decision
    /// P11).
    #[test]
    fn a_null_array_element_is_refused_at_its_pointer() {
        let mut failures = Vec::new();
        let mut checked = 0u32;
        for (name, id, input) in golden_results() {
            let mut all = Vec::new();
            positions(&input, "", &mut all);
            for (at, _) in all.into_iter().filter(|(_, member)| !*member) {
                if null_element_has_a_meaning(&id, &at) {
                    continue;
                }
                let null = outcome(&id, &with(&input, &at, &Some(Value::Null)));
                checked += 1;
                let refused = entries(&null)
                    .iter()
                    .any(|e| e["pointer"] == at.as_str() && e["reason"] == "type");
                if !refused {
                    failures.push(format!("{name} {at}: {}", null.get("error").is_some()));
                }
            }
        }
        assert!(checked > pick(500, 20), "{checked}");
        assert!(
            failures.is_empty(),
            "{} failures:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// The descriptions that give a field the unit of another field or of a series (SPEC-0014
    /// inventory, "uncertain"): such a field is never classified as an amount.
    const UNIT_ELSEWHERE: [&str; 4] = [
        "in its units",
        "in the output's units",
        "in the variable's units",
        "units of the series",
    ];

    /// `node` with its `$ref` (to `#/$defs/...`) followed.
    fn resolved<'a>(root: &'a Value, node: &'a Value) -> &'a Value {
        let mut node = node;
        for _ in 0..32 {
            match node
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|r| r.strip_prefix('#'))
                .and_then(|r| root.pointer(r))
            {
                Some(target) => node = target,
                None => break,
            }
        }
        node
    }

    /// True for the schema of a decimal, of an optional decimal or of a list of them.
    fn holds_decimals(root: &Value, node: &Value) -> bool {
        let node = resolved(root, node);
        if node.get("pattern").and_then(Value::as_str)
            == Some(crate::number_format::DECIMAL_PATTERN)
        {
            return true;
        }
        if let Some(items) = node.get("items") {
            return holds_decimals(root, items);
        }
        let branches: Vec<&Value> = ["anyOf", "oneOf"]
            .iter()
            .filter_map(|k| node.get(*k).and_then(Value::as_array))
            .flatten()
            .filter(|b| resolved(root, b).get("type") != Some(&Value::from("null")))
            .collect();
        !branches.is_empty() && branches.iter().all(|b| holds_decimals(root, b))
    }

    /// Every property of `node` and of the objects within it, at every path where it can be
    /// given: `(path, property schema)`, the path written from the input root with `*` for an
    /// array element and the branches of a choice at the path of the choice. `within` holds the
    /// schema nodes being walked, so that a recursive schema is walked once.
    fn properties_of<'a>(
        root: &'a Value,
        node: &'a Value,
        at: &str,
        within: &mut Vec<*const Value>,
        out: &mut Vec<(String, &'a Value)>,
    ) {
        let node = resolved(root, node);
        if within.contains(&(node as *const Value)) {
            return;
        }
        within.push(node);
        for (key, property) in node
            .get("properties")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let path = format!("{at}/{key}");
            out.push((path.clone(), property));
            properties_of(root, property, &path, within, out);
        }
        if let Some(items) = node.get("items") {
            properties_of(root, items, &format!("{at}/*"), within, out);
        }
        if let Some(extra) = node.get("additionalProperties").filter(|a| a.is_object()) {
            properties_of(root, extra, &format!("{at}/{{}}"), within, out);
        }
        for key in ["anyOf", "oneOf", "allOf"] {
            for branch in node
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                properties_of(root, branch, at, within, out);
            }
        }
        within.pop();
    }

    /// True when the schema node carries the amount mark of SPEC-0014 R29.
    fn marked_as_amount(node: &Value) -> bool {
        node.get(UNIT_ANNOTATION).and_then(Value::as_str) == Some(crate::reading::AMOUNT_UNIT)
    }

    /// True when any node of `value` has the key `name`.
    fn has_key(value: &Value, name: &str) -> bool {
        match value {
            Value::Object(map) => map.contains_key(name) || map.values().any(|v| has_key(v, name)),
            Value::Array(items) => items.iter().any(|v| has_key(v, name)),
            _ => false,
        }
    }

    /// SPEC-0014 AC34 in part (R29, decisions P10 and P19): in the published input schema of
    /// every method, a decimal field is marked `x-fairmark-unit: "amount"` if and only if its
    /// description states currency units and does not give it the unit of another field, with
    /// no exception; the input schema the engine reads is the published one; an output schema
    /// never carries a mark.
    #[test]
    fn amount_fields_are_marked_by_their_unit() {
        let mut failures = Vec::new();
        let mut marked = 0u32;
        for info in METHODS {
            let schema = input_schema(info.id).unwrap();
            if *internal_schema(info.id).unwrap() != schema {
                failures.push(format!("{}: the engine reads another schema", info.id));
            }
            let mut all = Vec::new();
            properties_of(&schema, &schema, "", &mut Vec::new(), &mut all);
            for (path, property) in all {
                let description = property
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase();
                let amount = holds_decimals(&schema, property)
                    && description.contains("currency unit")
                    && !UNIT_ELSEWHERE.iter().any(|m| description.contains(m));
                let is_marked = marked_as_amount(property);
                marked += u32::from(is_marked);
                if is_marked != amount {
                    failures.push(format!(
                        "{} {path}: marked {is_marked}, amount by its description {amount}",
                        info.id
                    ));
                }
            }
            if has_key(&output_schema(info.id).unwrap(), UNIT_ANNOTATION)
                || has_key(&result_schema(info.id).unwrap(), UNIT_ANNOTATION)
            {
                failures.push(format!("{}: an output schema is marked", info.id));
            }
        }
        assert!(marked > 200, "{marked}");
        assert!(
            failures.is_empty(),
            "{} failures:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// The paths of the fields marked as amounts in the internal input schema of `id`, written
    /// as [`properties_of`] writes them.
    fn marked_paths(id: &str) -> std::collections::BTreeSet<String> {
        let Ok(schema) = input_schema(id) else {
            return Default::default();
        };
        let mut all = Vec::new();
        properties_of(&schema, &schema, "", &mut Vec::new(), &mut all);
        all.into_iter()
            .filter(|(_, property)| marks_an_amount(&schema, property))
            .map(|(path, _)| path)
            .collect()
    }

    /// True when the property, or a branch of its choice, is marked as an amount: a node given
    /// as one decimal (SPEC-0014 R24) is an amount through its decimal branch.
    fn marks_an_amount(root: &Value, property: &Value) -> bool {
        let node = resolved(root, property);
        marked_as_amount(node)
            || ["anyOf", "oneOf"]
                .iter()
                .filter_map(|k| node.get(*k).and_then(Value::as_array))
                .flatten()
                .any(|branch| marks_an_amount(root, branch))
    }

    /// True when the field at `at` of the input `input` of method `id` is marked as an amount:
    /// the element of a marked list included, and under `/base_input` the field of the method
    /// an analysis names.
    fn is_marked_amount(
        marks: &std::collections::BTreeMap<&str, std::collections::BTreeSet<String>>,
        id: &str,
        input: &Value,
        at: &str,
    ) -> bool {
        let (id, at) = match at.strip_prefix("/base_input") {
            Some(rest) if id.starts_with("analysis.") && rest.starts_with('/') => {
                (input["method"].as_str().unwrap_or_default(), rest)
            }
            _ => (id, at),
        };
        let path: String = at
            .split('/')
            .skip(1)
            .map(|t| {
                if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) {
                    "/*".to_owned()
                } else {
                    format!("/{}", t.replace("~1", "/").replace("~0", "~"))
                }
            })
            .collect();
        let Some(marked) = marks.get(id) else {
            return false;
        };
        marked.contains(&path)
            || path
                .strip_suffix("/*")
                .is_some_and(|list| marked.contains(list))
    }

    /// The pointers of the FM-W018 warnings of a result.
    fn thousands_group_warnings(result: &Value) -> std::collections::BTreeSet<String> {
        result["diagnostics"]["warnings"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|w| w["code"] == "FM-W018")
            .filter_map(|w| w["pointer"].as_str().map(str::to_owned))
            .collect()
    }

    /// SPEC-0014 AC34 in part (R29): over the golden inputs of every method, each decimal
    /// string set in turn to one Italian thousands group (`"1.000"`) raises `FM-W018` at its
    /// pointer exactly when the field is marked as an amount, and nowhere else; goal seek never
    /// warns for the value of its variable, which it replaces.
    #[test]
    fn a_thousands_group_is_warned_exactly_at_the_marked_fields() {
        let mut failures = Vec::new();
        let (mut warned, mut silent) = (0u32, 0u32);
        let marks = METHODS.iter().map(|m| (m.id, marked_paths(m.id))).collect();
        for (name, id, input) in golden_results() {
            let Ok(out) = run(&id, &input.to_string()) else {
                continue;
            };
            let before = thousands_group_warnings(&out);
            let replaced = (id == "analysis.goal_seek")
                .then(|| input["variable_pointer"].as_str())
                .flatten()
                .map(|v| format!("/base_input{v}"));
            let mut all = Vec::new();
            leaves(&input, String::new(), &mut all);
            for (at, leaf) in all {
                if !matches!(&leaf, Value::String(s) if crate::reading::is_decimal_text(s)) {
                    continue;
                }
                let Ok(out) = run(
                    &id,
                    &with(&input, &at, &Some(Value::from("1.000"))).to_string(),
                ) else {
                    continue;
                };
                let marked = is_marked_amount(&marks, &id, &input, &at)
                    && replaced.as_deref() != Some(at.as_str());
                let mut expected = before.clone();
                expected.remove(&at);
                if marked {
                    expected.insert(at.clone());
                    warned += 1;
                } else {
                    silent += 1;
                }
                let found = thousands_group_warnings(&out);
                if found != expected {
                    failures.push(format!("{name} {at}: {found:?}, expected {expected:?}"));
                }
            }
        }
        assert!(warned > pick(1000, 40), "{warned}");
        assert!(silent > pick(500, 20), "{silent}");
        assert!(
            failures.is_empty(),
            "{} failures:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    // ------------------------------------------------ declared number format (SPEC-0014 PR 3)

    /// The convention a run in the Italian format reports (SPEC-0014 R35).
    const ITALIAN_CONVENTION: &str = "numbers read in the Italian format (number_format it)";

    /// The marker that must never reach a caller.
    const UNIT_SEPARATOR: char = '\u{1f}';

    fn run_in(id: &str, input: &Value, number_format: NumberFormat) -> Result<Value> {
        let options = RunOptions {
            number_format,
            ..RunOptions::default()
        };
        run_with(id, &input.to_string(), &options)
    }

    fn conventions(result: &Value) -> Vec<String> {
        result["explain"]["conventions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap().to_owned())
            .collect()
    }

    /// `(code, pointer)` of every warning of a result.
    fn warning_codes(result: &Value) -> Vec<(String, Value)> {
        result["diagnostics"]["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| (w["code"].as_str().unwrap().to_owned(), w["pointer"].clone()))
            .collect()
    }

    /// The entries of a refused input: each of its `errors`, or the report itself.
    fn refused_entries(e: FairmarkError) -> Vec<Value> {
        let report = serde_json::to_value(e.to_report()).unwrap();
        assert!(
            !report.to_string().contains("\\u001f") && !report.to_string().contains(UNIT_SEPARATOR),
            "{report}"
        );
        match report["errors"].as_array() {
            Some(errors) if !errors.is_empty() => errors.clone(),
            _ => vec![report],
        }
    }

    /// The entry of a refused input at `pointer`.
    fn entry_at(e: FairmarkError, pointer: &str) -> Value {
        let found = refused_entries(e);
        found
            .iter()
            .find(|e| e["pointer"] == pointer)
            .cloned()
            .unwrap_or_else(|| panic!("{pointer}: {found:?}"))
    }

    /// SPEC-0014 AC26 (R35): under `it`, `"12.500"` is 12500, `"1.000,5"` 1000.5, `"0,10"`
    /// 0.10, `"-1.234,56"` -1234.56 and `"1000"` 1000, each without a warning (no FM-W018 at an
    /// amount), with the same `value` and `meta.input_hash` as the standard text and the
    /// Italian-format line once in the conventions.
    #[test]
    fn the_italian_corpus_is_read_without_warning() {
        let italian = serde_json::json!({
            "rate": "0,1",
            "cash_flows": ["-1.234,56", "1.000,5", "12.500", "0,10", "1000", "1.000"]
        });
        let standard = serde_json::json!({
            "rate": "0.1",
            "cash_flows": ["-1234.56", "1000.5", "12500", "0.10", "1000", "1000"]
        });
        let it = run_in("tvm.npv", &italian, NumberFormat::It).unwrap();
        let plain = run_in("tvm.npv", &standard, NumberFormat::Standard).unwrap();
        assert_eq!(it["value"], plain["value"]);
        assert_eq!(it["meta"]["input_hash"], plain["meta"]["input_hash"]);
        assert_eq!(warning_codes(&it), []);
        let lines = conventions(&it);
        assert_eq!(
            lines.iter().filter(|c| *c == ITALIAN_CONVENTION).count(),
            1,
            "{lines:?}"
        );
        let mut without = lines.clone();
        without.retain(|c| c != ITALIAN_CONVENTION);
        assert_eq!(without, conventions(&plain));
    }

    /// SPEC-0014 AC28 (R34) in part: without the option no Italian-format line is added, and
    /// JSON numbers under `it` are read as under `standard`, an exponent included.
    #[test]
    fn json_numbers_under_it_are_read_as_under_standard() {
        let text = r#"{"rate": 0.1, "cash_flows": [-100, 1000.5, 12.500, 1e2, 1.000]}"#;
        let input: Value = serde_json::from_str(text).unwrap();
        let it = run_with(
            "tvm.npv",
            text,
            &RunOptions {
                number_format: NumberFormat::It,
                ..RunOptions::default()
            },
        )
        .unwrap();
        let plain = run("tvm.npv", text).unwrap();
        assert!(!conventions(&plain).iter().any(|c| c == ITALIAN_CONVENTION));
        assert!(conventions(&it).iter().any(|c| c == ITALIAN_CONVENTION));
        assert_eq!(it["value"], plain["value"]);
        assert_eq!(it["meta"]["input_hash"], plain["meta"]["input_hash"]);
        assert_eq!(warning_codes(&it), warning_codes(&plain));
        assert_eq!(
            run_in("tvm.npv", &input, NumberFormat::Standard).unwrap(),
            plain
        );
        // R36: the option used is recorded, `standard` when it is not given.
        assert_eq!(plain["meta"]["number_format"], "standard");
        assert_eq!(it["meta"]["number_format"], "it");
    }

    /// SPEC-0014 AC26 (R35): under `it`, a decimal string outside the Italian grammar is refused
    /// with `FM-E001` `type` at its pointer, `expected` stating the Italian form and a fix; a
    /// string of the standard grammar is rewritten in the fix, at an amount and at a rate alike.
    #[test]
    fn strings_outside_the_italian_grammar_are_refused_with_a_fix() {
        for (text, rewritten) in [
            ("1,000.5", None),
            ("0.095", Some("0,095")),
            ("12.50", Some("12,5")),
            ("1e-3", Some("0,001")),
            ("-2.5", Some("-2,5")),
            ("1.000,", None),
        ] {
            let input = serde_json::json!({"rate": "0,1", "cash_flows": ["-100", text]});
            let e = run_in("tvm.npv", &input, NumberFormat::It).unwrap_err();
            let entry = entry_at(e, "/cash_flows/1");
            assert_eq!(entry["code"], "FM-E001", "{text}");
            assert_eq!(entry["reason"], "type", "{text}");
            let expected = entry["expected"][0].as_str().unwrap();
            assert!(
                expected.contains("Italian") && expected.contains("1.000,5"),
                "{expected}"
            );
            assert!(entry["message"].as_str().unwrap().contains(text), "{entry}");
            let fix = entry["fix"].as_str().unwrap();
            if let Some(rewritten) = rewritten {
                assert!(fix.contains(rewritten), "{text}: {fix}");
            }
            assert!(
                fix.contains("1.000,5") || rewritten.is_some(),
                "{text}: {fix}"
            );
        }
        // A rate is read in the declared format too.
        let input = serde_json::json!({"rate": "0.1", "cash_flows": ["-100", "60"]});
        let entry = entry_at(
            run_in("tvm.npv", &input, NumberFormat::It).unwrap_err(),
            "/rate",
        );
        assert_eq!(entry["reason"], "type");
        assert!(entry["fix"].as_str().unwrap().contains("0,1"), "{entry}");
    }

    /// SPEC-0014 R34, R35: `base_input` of an analysis is read in the declared format: the
    /// Italian text gives the result of the standard one, and a string outside the Italian
    /// grammar is refused at its pointer under `/base_input`, with the Italian form.
    #[test]
    fn base_input_is_read_in_the_declared_format() {
        let request = |rate: &str, flow: &str, values: [&str; 2]| {
            serde_json::json!({
                "method": "tvm.npv",
                "base_input": {"rate": rate, "cash_flows": ["-100", flow]},
                "output_pointer": "/npv",
                "rows": {"variable_pointer": "/rate", "values": values}
            })
        };
        let it = run_in(
            "analysis.sensitivity",
            &request("0,1", "1.000,5", ["0,05", "0,1"]),
            NumberFormat::It,
        )
        .unwrap();
        let plain = run_in(
            "analysis.sensitivity",
            &request("0.1", "1000.5", ["0.05", "0.1"]),
            NumberFormat::Standard,
        )
        .unwrap();
        assert_eq!(it["value"], plain["value"]);
        assert_eq!(it["meta"]["input_hash"], plain["meta"]["input_hash"]);
        assert_eq!(warning_codes(&it), []);
        let e = run_in(
            "analysis.sensitivity",
            &request("0,1", "0.095", ["0,05", "0,1"]),
            NumberFormat::It,
        )
        .unwrap_err();
        let entry = entry_at(e, "/base_input/cash_flows/1");
        assert_eq!(entry["reason"], "type");
        assert!(entry["expected"][0].as_str().unwrap().contains("Italian"));
        assert!(entry["fix"].as_str().unwrap().contains("0,095"), "{entry}");
    }

    /// SPEC-0014 R35: the rounding of G7 applies to the value read under `it`, and FM-W001
    /// quotes the value as given.
    #[test]
    fn rounding_under_it_applies_to_the_value_read() {
        let digits = "1234567890123456789012345678901";
        let italian =
            serde_json::json!({"rate": "0,1", "cash_flows": ["-1.000", format!("0,{digits}")]});
        let standard =
            serde_json::json!({"rate": "0.1", "cash_flows": ["-1000", format!("0.{digits}")]});
        let it = run_in("tvm.npv", &italian, NumberFormat::It).unwrap();
        let plain = run_in("tvm.npv", &standard, NumberFormat::Standard).unwrap();
        assert_eq!(it["value"], plain["value"]);
        assert_eq!(it["meta"]["input_hash"], plain["meta"]["input_hash"]);
        assert_eq!(warning_codes(&it), warning_codes(&plain));
        let w = &it["diagnostics"]["warnings"][0];
        assert_eq!(w["code"], "FM-W001");
        assert!(
            w["message"]
                .as_str()
                .unwrap()
                .contains(&format!("given \"0,{digits}\"")),
            "{w}"
        );
    }

    /// SPEC-0014 AC29 (R34) in the core: `RunOptions::new` is the only reader of the option;
    /// an unknown value is `FM-E001` `enum`, `pointer` `null`, `expected` `["standard", "it"]`.
    #[test]
    fn run_options_read_the_number_format() {
        assert_eq!(
            RunOptions::new(Vec::new(), None).unwrap(),
            RunOptions::default()
        );
        let options = RunOptions::new(vec!["/rate".to_owned()], Some("it")).unwrap();
        assert_eq!(options.number_format, NumberFormat::It);
        assert_eq!(options.binary_floats, ["/rate"]);
        assert_eq!(
            RunOptions::new(Vec::new(), Some("standard"))
                .unwrap()
                .number_format,
            NumberFormat::Standard
        );
        let report = serde_json::to_value(
            RunOptions::new(Vec::new(), Some("fr"))
                .unwrap_err()
                .to_report(),
        )
        .unwrap();
        assert_eq!(report["code"], "FM-E001");
        assert_eq!(report["reason"], "enum");
        assert_eq!(report["pointer"], Value::Null);
        assert_eq!(report["expected"], serde_json::json!(["standard", "it"]));
    }

    /// SPEC-0014 AC20 (R28): under `standard`, the fix of a decimal string with a comma or more
    /// than one point carries the value rewritten from the Italian reading, and names
    /// `number_format` `it`.
    #[test]
    fn the_fix_of_a_local_format_carries_the_rewritten_value() {
        for (text, rewritten) in [
            ("1.000,5", Some("1000.5")),
            ("1.000.000", Some("1000000")),
            ("-1.234,56", Some("-1234.56")),
            ("1,5", Some("1.5")),
            ("1,000.5", None),
        ] {
            let input = serde_json::json!({"rate": "0.1", "cash_flows": ["-100", text]});
            let entry = entry_at(
                run_in("tvm.npv", &input, NumberFormat::Standard).unwrap_err(),
                "/cash_flows/1",
            );
            let fix = entry["fix"].as_str().unwrap();
            assert!(
                fix.contains("number_format") && fix.contains("`it`"),
                "{fix}"
            );
            if let Some(rewritten) = rewritten {
                assert!(
                    fix.contains(&format!("write {rewritten} for \"{text}\"")),
                    "{text}: {fix}"
                );
            }
        }
    }

    /// `text`, a decimal string of the standard grammar, in the Italian grammar: the exponent
    /// expanded, points between groups of three digits of a whole part of four digits or more,
    /// a comma before the fraction. `None` when the plain form is too long to write.
    fn italian_text(text: &str) -> Option<String> {
        let plain = match crate::reading::plain_digits(text) {
            Some(plain) => plain,
            None if text.contains(['e', 'E']) => return None,
            None => text.to_owned(),
        };
        let (sign, body) = match plain.strip_prefix('-') {
            Some(body) => ("-", body),
            None => ("", plain.as_str()),
        };
        let (whole, fraction) = match body.split_once('.') {
            Some((w, f)) => (w, Some(f)),
            None => (body, None),
        };
        let whole = if whole.len() > 3 && !whole.starts_with('0') {
            let first = whole.len() % 3;
            let mut groups = Vec::new();
            if first > 0 {
                groups.push(&whole[..first]);
            }
            groups.extend((first..whole.len()).step_by(3).map(|i| &whole[i..i + 3]));
            groups.join(".")
        } else {
            whole.to_owned()
        };
        Some(match fraction {
            Some(f) => format!("{sign}{whole},{f}"),
            None => format!("{sign}{whole}"),
        })
    }

    /// The pointers of the string leaves of `value`.
    fn string_leaves(value: &Value, at: String, out: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                for (k, v) in map {
                    let key = k.replace('~', "~0").replace('/', "~1");
                    string_leaves(v, format!("{at}/{key}"), out);
                }
            }
            Value::Array(items) => {
                for (i, v) in items.iter().enumerate() {
                    string_leaves(v, format!("{at}/{i}"), out);
                }
            }
            Value::String(_) => out.push(at),
            _ => {}
        }
    }

    /// `input` of method `id` with every decimal string, `base_input` included, written in the
    /// Italian grammar; `None` when one cannot be written, and the number of strings changed.
    fn italian_input(id: &str, input: &Value) -> Option<(Value, usize)> {
        let schema = internal_schema(id).unwrap();
        let inner = base_input(id, input).map(|(schema, _)| schema);
        let mut leaves = Vec::new();
        string_leaves(input, String::new(), &mut leaves);
        let mut out = input.clone();
        let mut changed = 0;
        for at in leaves {
            let decimal = match (at.strip_prefix("/base_input"), &inner) {
                (Some(rest), Some(inner)) if rest.starts_with('/') => {
                    crate::reading::is_decimal_field(inner, &input["base_input"], rest)
                }
                _ => crate::reading::is_decimal_field(&schema, input, &at),
            };
            let text = input.pointer(&at).and_then(Value::as_str).unwrap();
            if !decimal || !crate::reading::is_decimal_text(text) {
                continue;
            }
            let rewritten = italian_text(text)?;
            if rewritten != text {
                changed += 1;
            }
            *out.pointer_mut(&at).unwrap() = Value::from(rewritten);
        }
        Some((out, changed))
    }

    /// SPEC-0014 AC27 (R37): every golden input with its decimal strings written in the Italian
    /// grammar, run with `it`, gives the same `value` and `meta.input_hash` as the original with
    /// `standard`. Only the conventions differ (the Italian-format line), with the warnings
    /// that depend on how a value is written: FM-W018 is never raised under `it` (R29), and
    /// FM-W001 quotes the value as given.
    #[test]
    fn italian_golden_inputs_give_the_same_values_and_hashes() {
        let reading = |code: &str| code == "FM-W001" || code == "FM-W018";
        let (mut compared, mut rewritten, mut failures) = (0, 0, Vec::new());
        for (name, id, input) in golden_results() {
            let Some((italian, changed)) = italian_input(&id, &input) else {
                continue;
            };
            let plain = run_in(&id, &input, NumberFormat::Standard)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            let it = match run_in(&id, &italian, NumberFormat::It) {
                Ok(it) => it,
                Err(e) => {
                    failures.push(format!("{name}: refused under it: {e}"));
                    continue;
                }
            };
            compared += 1;
            rewritten += changed;
            let same = |a: &Value, b: &Value| a == b;
            if !same(&it["value"], &plain["value"]) {
                failures.push(format!("{name}: value differs"));
            }
            if !same(&it["meta"]["input_hash"], &plain["meta"]["input_hash"]) {
                failures.push(format!("{name}: input_hash differs"));
            }
            if warning_codes(&it).iter().any(|(code, _)| code == "FM-W018") {
                failures.push(format!("{name}: FM-W018 under it"));
            }
            let mut expected = warning_codes(&plain);
            expected.retain(|(code, _)| code != "FM-W018");
            if warning_codes(&it) != expected {
                failures.push(format!("{name}: warnings differ"));
            }
            let lines = |result: &Value| -> Vec<String> {
                conventions(result)
                    .into_iter()
                    .filter(|c| !reading(c.trim_start_matches("warning ").get(..7).unwrap_or("")))
                    .filter(|c| c != ITALIAN_CONVENTION)
                    .collect()
            };
            if lines(&it) != lines(&plain) {
                failures.push(format!("{name}: conventions differ beyond the format line"));
            }
            if conventions(&it)
                .iter()
                .filter(|c| *c == ITALIAN_CONVENTION)
                .count()
                != 1
            {
                failures.push(format!("{name}: no single Italian-format line"));
            }
            // R36: each result records the format it was read in.
            if it["meta"]["number_format"] != "it" || plain["meta"]["number_format"] != "standard" {
                failures.push(format!("{name}: meta.number_format not recorded"));
            }
            let (mut a, mut b) = (it.clone(), plain.clone());
            for v in [&mut a, &mut b] {
                v["explain"]["conventions"] = Value::Null;
                v["diagnostics"]["warnings"] = Value::Null;
                v["meta"]["number_format"] = Value::Null;
            }
            if a != b {
                failures.push(format!("{name}: the envelopes differ elsewhere"));
            }
        }
        assert!(compared > pick(300, 40), "{compared}");
        assert!(rewritten > pick(1000, 40), "{rewritten}");
        assert!(
            failures.is_empty(),
            "{} failures:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// A text that is not JSON is refused as a syntax error under a declared format: its
    /// decimals are never read in the standard grammar instead, which would point at a value
    /// that is right in the declared format (review of SPEC-0014 PR 3).
    #[test]
    fn a_malformed_text_is_a_syntax_error_under_a_declared_format() {
        let text = r#"{"rate": "0,1", "cash_flows": ["-100", "5" "6"]}"#;
        let options = RunOptions::new(Vec::new(), Some("it")).unwrap();
        let e = run_with("tvm.npv", text, &options).unwrap_err();
        let report = serde_json::to_value(e.to_report()).unwrap();
        assert_eq!(report["reason"], "syntax", "{report}");
        assert_eq!(report["pointer"], Value::Null, "{report}");
        assert_eq!(
            report["fix"], "send one well-formed JSON object",
            "{report}"
        );
        // Under the standard format the same text keeps the report of `main`: the first error
        // the reading meets, the decimal refused at its pointer.
        let standard = run_with("tvm.npv", text, &RunOptions::default()).unwrap_err();
        let standard = serde_json::to_value(standard.to_report()).unwrap();
        assert_eq!(standard["reason"], "type", "{standard}");
        assert_eq!(standard["pointer"], "/rate", "{standard}");
        // A well-formed text under `it` is read, not refused for its syntax.
        let fine = r#"{"rate": "0,1", "cash_flows": ["-100", "60"]}"#;
        assert!(run_with("tvm.npv", fine, &options).is_ok());
    }

    /// A user string holding the character of the internal mark (U+001F) is refused as written,
    /// in both formats: the mark of a refused Italian string cannot be forged.
    #[test]
    fn a_user_string_with_the_mark_character_is_refused_as_written() {
        for format in [None, Some("it")] {
            let options = RunOptions::new(Vec::new(), format).unwrap();
            let input =
                serde_json::json!({"rate": "0,1\u{1f}it\u{1f}", "cash_flows": ["-100", "50"]});
            let e = run_with("tvm.npv", &input.to_string(), &options).unwrap_err();
            let report = serde_json::to_value(e.to_report()).unwrap();
            let entry = if report["errors"].is_array() {
                report["errors"][0].clone()
            } else {
                report.clone()
            };
            assert_eq!(entry["pointer"], "/rate", "{format:?}: {report}");
            assert_eq!(entry["reason"], "type", "{format:?}: {report}");
            let message = entry["message"].as_str().unwrap();
            assert!(
                !message.contains("fairmark-number-format"),
                "{format:?}: {message}"
            );
        }
    }

    /// SPEC-0014 R35: every golden input run as written with `it` refuses exactly its decimal
    /// strings outside the Italian grammar, each at its pointer with the Italian form, and the
    /// mark of a refused string never reaches the report.
    #[test]
    fn standard_golden_inputs_under_it_are_refused_in_the_italian_form() {
        let (mut refused, mut failures) = (0, Vec::new());
        for (name, id, input) in golden_results() {
            let schema = internal_schema(&id).unwrap();
            let inner = base_input(&id, &input).map(|(schema, _)| schema);
            let mut leaves = Vec::new();
            string_leaves(&input, String::new(), &mut leaves);
            let expected: Vec<String> = leaves
                .into_iter()
                .filter(|at| {
                    let text = input.pointer(at).and_then(Value::as_str).unwrap();
                    let decimal = match (at.strip_prefix("/base_input"), &inner) {
                        (Some(rest), Some(inner)) if rest.starts_with('/') => {
                            crate::reading::is_decimal_field(inner, &input["base_input"], rest)
                        }
                        _ => crate::reading::is_decimal_field(&schema, &input, at),
                    };
                    decimal && NumberFormat::It.to_standard(text).is_none()
                })
                .collect();
            match run_in(&id, &input, NumberFormat::It) {
                Ok(_) if expected.is_empty() => {}
                Ok(_) => failures.push(format!("{name}: accepted under it: {expected:?}")),
                Err(e) => {
                    let found = refused_entries(e);
                    for at in &expected {
                        let Some(entry) = found.iter().find(|e| e["pointer"] == at.as_str()) else {
                            failures.push(format!("{name}: {at} not refused: {found:?}"));
                            continue;
                        };
                        refused += 1;
                        let italian = NumberFormat::It.expected();
                        if entry["reason"] != "type" || entry["expected"][0] != italian {
                            failures.push(format!("{name}: {at}: {entry}"));
                        }
                    }
                }
            }
        }
        assert!(refused > pick(500, 20), "{refused}");
        assert!(
            failures.is_empty(),
            "{} failures:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    // ------------------------------------------------- published contract (SPEC-0014 PR 4)

    /// Every schema node of `node` and below, `node` included: the members of `properties` and
    /// `$defs`, `items`, `prefixItems`, an object `additionalProperties` and the branches of
    /// `anyOf`, `oneOf` and `allOf`. A property named like a keyword is never taken for one.
    fn schema_nodes<'a>(node: &'a Value, out: &mut Vec<&'a Value>) {
        let Some(map) = node.as_object() else {
            return;
        };
        out.push(node);
        for key in ["properties", "$defs"] {
            for sub in map
                .get(key)
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
            {
                schema_nodes(sub.1, out);
            }
        }
        for key in ["items", "additionalProperties", "not"] {
            if let Some(sub) = map.get(key) {
                schema_nodes(sub, out);
            }
        }
        for key in ["prefixItems", "anyOf", "oneOf", "allOf"] {
            for sub in map.get(key).and_then(Value::as_array).into_iter().flatten() {
                schema_nodes(sub, out);
            }
        }
    }

    /// True when `node` accepts `null`: its type, its enumeration, one of its branches, or a
    /// node that constrains nothing.
    fn admits_null(root: &Value, node: &Value) -> bool {
        let node = resolved(root, node);
        let constrains = ["type", "enum", "const", "anyOf", "oneOf", "allOf", "not"]
            .iter()
            .any(|k| node.get(*k).is_some());
        if !constrains {
            return true;
        }
        let null = Value::from("null");
        match node.get("type") {
            Some(Value::String(t)) if t == "null" => return true,
            Some(Value::Array(types)) if types.contains(&null) => return true,
            _ => {}
        }
        if node
            .get("enum")
            .and_then(Value::as_array)
            .is_some_and(|e| e.contains(&Value::Null))
        {
            return true;
        }
        ["anyOf", "oneOf"]
            .iter()
            .filter_map(|k| node.get(*k).and_then(Value::as_array))
            .flatten()
            .any(|b| admits_null(root, b))
    }

    /// SPEC-0014 AC5 in part (R6, ADR 0014 G3): in the published input schema of every method,
    /// every property that is not required admits `null`, and no `default` keyword holds
    /// `null`, at any depth.
    #[test]
    fn every_optional_property_admits_null_and_no_default_is_null() {
        let mut failures = Vec::new();
        let mut optional = 0u32;
        for info in METHODS {
            let schema = input_schema(info.id).unwrap();
            let mut all = Vec::new();
            schema_nodes(&schema, &mut all);
            for node in all {
                if node.get("default").is_some_and(crate::schema::holds_null) {
                    failures.push(format!("{}: default {}", info.id, node["default"]));
                }
                let required: Vec<&Value> = node
                    .get("required")
                    .and_then(Value::as_array)
                    .map(|r| r.iter().collect())
                    .unwrap_or_default();
                for (key, property) in node
                    .get("properties")
                    .and_then(Value::as_object)
                    .into_iter()
                    .flatten()
                {
                    if required.contains(&&Value::from(key.as_str())) {
                        continue;
                    }
                    optional += 1;
                    if !admits_null(&schema, property) {
                        failures.push(format!("{}: `{key}` does not admit null", info.id));
                    }
                }
            }
        }
        assert!(optional > 300, "{optional}");
        assert!(
            failures.is_empty(),
            "{} failures:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// The defaults applied without a `default` keyword, each with its reason. ADR 0014 G3: the
    /// keyword is the real default or is absent.
    const DEFAULTS_WITHOUT_KEYWORD: &[(&str, &str, &str)] = &[
        (
            "dcf.fcfe",
            "/stages/*/projection",
            "the default applies only to a stage with `flows` or `lines` (SPEC-0001 R50): a \
             schema default would state it for every stage",
        ),
        (
            "dcf.fcff",
            "/stages/*/projection",
            "the default applies only to a stage with `flows` or `lines` (SPEC-0001 R50): a \
             schema default would state it for every stage",
        ),
        (
            "dcf.fcfe",
            "/entry_price_basis",
            "the default applies only with an entry price (SPEC-0016 R17), while a basis given \
             without a price is refused: a schema default would state it unconditionally",
        ),
        (
            "dcf.fcfe",
            "/stages/*/periods",
            "the value depends on the input: the number of flows or lines of the stage",
        ),
        (
            "dcf.fcff",
            "/stages/*/periods",
            "the value depends on the input: the number of flows or lines of the stage",
        ),
        (
            "dcf.fcff",
            "/net_financial_position",
            "the default is the amount zero, reported and never written into the input, while \
             the field is an object (gross debt, cash, other items) that no amount satisfies",
        ),
        ("coc.beta_relever", "/debt_beta", STATED_IN_WORDS),
        ("coc.beta_peers", "/debt_beta", STATED_IN_WORDS),
        ("coc.cost_of_equity", "/relever/debt_beta", STATED_IN_WORDS),
        (
            "coc.cost_of_equity",
            "/country_risk_premium",
            STATED_IN_WORDS,
        ),
        ("coc.cost_of_equity", "/country_exposure", STATED_IN_WORDS),
        ("coc.cost_of_equity", "/size_premium", STATED_IN_WORDS),
        (
            "coc.cost_of_equity",
            "/specific_risk_premium",
            STATED_IN_WORDS,
        ),
        ("loans.instalment", "/balloon_amount", STATED_IN_WORDS),
        (
            "loans.amortisation_schedule",
            "/balloon_amount",
            STATED_IN_WORDS,
        ),
        (
            "loans.amortisation_schedule",
            "/principal_grace_periods",
            STATED_IN_WORDS,
        ),
        ("tv.limited_horizon", "/growth", STATED_IN_WORDS),
        ("tv.limited_horizon", "/residual_value", STATED_IN_WORDS),
        (
            "tv.compare",
            "/techniques/*/tv.limited_horizon/growth",
            STATED_IN_WORDS,
        ),
        (
            "tv.compare",
            "/techniques/*/tv.limited_horizon/residual_value",
            STATED_IN_WORDS,
        ),
        ("tvm.annuity", "/growth", STATED_IN_WORDS),
        ("tvm.perpetuity", "/growth", STATED_IN_WORDS),
        ("tvm.future_value", "/present_value", STATED_IN_WORDS),
        ("tvm.future_value", "/payment", STATED_IN_WORDS),
        ("tvm.irr", "/guess", STATED_IN_WORDS),
        ("tvm.xirr", "/day_count", STATED_IN_WORDS),
        ("tvm.xirr", "/compounding", STATED_IN_WORDS),
        ("tvm.xirr", "/guess", STATED_IN_WORDS),
        ("tvm.xnpv", "/day_count", STATED_IN_WORDS),
        ("tvm.xnpv", "/compounding", STATED_IN_WORDS),
        (
            "tvm.xnpv",
            "/valuation_date",
            "the value depends on the input: the earliest date of the cash flows",
        ),
    ];

    /// Why the defaults stated only in the description of an input schema published before
    /// issue #604 have no keyword: adding one to that version is a constraint change
    /// (`scripts/schema_snapshots.py`), which takes a new method version; SPEC-0014 R6 asks for
    /// the keyword in every new input schema, so it comes with the next version of the method.
    /// The default is reported and not written into the input, so `meta.input_hash` is
    /// unchanged.
    const STATED_IN_WORDS: &str =
        "stated in the description of a schema version published before issue #604: the \
         keyword comes with the next method version (SPEC-0014 R6)";

    /// `pointer` written as a path of [`properties_of`]: array indices as `*`.
    fn path_of(pointer: &str) -> String {
        pointer
            .split('/')
            .skip(1)
            .map(|t| {
                if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) {
                    "/*".to_owned()
                } else {
                    format!("/{t}")
                }
            })
            .collect()
    }

    /// `value` with an empty object at each object member on the way to `pointer` that it
    /// does not hold, so that the declaration of a field of an absent block can be found.
    fn with_parents(value: &Value, pointer: &str) -> Value {
        let mut out = value.clone();
        let tokens: Vec<&str> = pointer.split('/').skip(1).collect();
        let mut at = String::new();
        for t in &tokens[..tokens.len().saturating_sub(1)] {
            let parent = at.clone();
            at = format!("{at}/{t}");
            if out.pointer(&at).is_none() {
                if let Some(Value::Object(map)) = out.pointer_mut(&parent) {
                    map.insert(
                        t.replace("~1", "/").replace("~0", "~"),
                        Value::Object(serde_json::Map::new()),
                    );
                }
            }
        }
        out
    }

    /// SPEC-0014 AC5 in part (R6, ADR 0014 G3, decision P18): on every golden input, and on each
    /// golden input with one member left out, every field a method fills in with its default
    /// is declared with a `default` keyword holding that value, not `null`; the statements
    /// items taken as zero and the write-down treatments included. Default destinations are not
    /// values of a field and have no keyword; the defaults of [`DEFAULTS_WITHOUT_KEYWORD`] have
    /// none either, and their fields declare none.
    #[test]
    fn every_default_applied_is_a_default_keyword() {
        let mut failures = std::collections::BTreeSet::new();
        let mut checked = std::collections::BTreeSet::new();
        for (name, id, input) in golden_results() {
            let schema = input_schema(&id).unwrap();
            let mut variants = vec![input.clone()];
            let mut all = Vec::new();
            positions(&input, "", &mut all);
            variants.extend(
                all.into_iter()
                    .filter(|(_, member)| *member)
                    .map(|(at, _)| with(&input, &at, &None)),
            );
            for variant in variants {
                for default in defaults_of(&id, &variant.to_string()) {
                    if !default.is_field() {
                        continue;
                    }
                    let path = path_of(&default.pointer);
                    let declared = crate::reading::declaration(
                        &schema,
                        &with_parents(&variant, &default.pointer),
                        &default.pointer,
                    );
                    let keyword = declared.as_ref().and_then(|d| d.get("default"));
                    let without = DEFAULTS_WITHOUT_KEYWORD
                        .iter()
                        .any(|(m, p, _)| *m == id && *p == path);
                    if without {
                        if declared.is_none() || keyword.is_some() {
                            failures.insert(format!("{id} {path}: declares {keyword:?}"));
                        }
                        continue;
                    }
                    checked.insert(format!("{id} {path}"));
                    if keyword != Some(&default.value) {
                        failures.insert(format!(
                            "{id} {path}: applies {}, the schema declares {keyword:?} ({name})",
                            default.value
                        ));
                    }
                }
            }
        }
        assert!(checked.len() > pick(10, 3), "{checked:?}");
        // The write-down treatments of the statements are covered; the items taken as zero are
        // not defaults of the schema (SPEC-0005 R51).
        let path = "statements.reorganise /treatments/write_downs_of_receivables";
        assert!(checked.contains(path), "{path} not checked: {checked:?}");
        assert!(
            failures.is_empty(),
            "{} failures:\n{}",
            failures.len(),
            failures.into_iter().collect::<Vec<_>>().join("\n")
        );
    }

    /// SPEC-0014 R7 and T37: every decimal of every published input schema has the pattern of
    /// the grammar the reader applies, `number_format::DECIMAL_PATTERN`, and no other decimal
    /// pattern appears; the reading recognises a decimal by that constant, in every method that
    /// has one.
    #[test]
    fn every_decimal_field_publishes_the_reader_grammar() {
        let mut failures = Vec::new();
        let mut decimals = 0u32;
        let mut methods_with_decimals = std::collections::BTreeSet::new();
        for info in METHODS {
            let schema = input_schema(info.id).unwrap();
            let mut all = Vec::new();
            schema_nodes(&schema, &mut all);
            for node in all {
                let types = node.get("type").and_then(Value::as_array);
                let decimal = types.is_some_and(|t| {
                    t.contains(&Value::from("string")) && t.contains(&Value::from("number"))
                });
                if decimal {
                    decimals += 1;
                    methods_with_decimals.insert(info.id);
                    if node.get("pattern").and_then(Value::as_str)
                        != Some(crate::number_format::DECIMAL_PATTERN)
                    {
                        failures.push(format!("{}: decimal pattern {}", info.id, node["pattern"]));
                    }
                } else if node.get("pattern").and_then(Value::as_str)
                    == Some(crate::number_format::DECIMAL_PATTERN)
                {
                    failures.push(format!("{}: the decimal pattern on {node}", info.id));
                }
            }
        }
        // Each method with a decimal field has one that the reading recognises on its golden
        // inputs.
        let mut recognised = std::collections::BTreeSet::new();
        for (_, id, input) in golden_results() {
            let schema = internal_schema(&id).unwrap();
            let mut all = Vec::new();
            leaves(&input, String::new(), &mut all);
            if all
                .iter()
                .any(|(at, _)| crate::reading::is_decimal_field(&schema, &input, at))
            {
                recognised.insert(id);
            }
        }
        for id in &methods_with_decimals {
            if pick(true, false) && !recognised.contains(*id) {
                failures.push(format!("{id}: no decimal recognised on its golden inputs"));
            }
        }
        assert!(decimals > 300, "{decimals}");
        assert!(
            failures.is_empty(),
            "{} failures:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// The annotation that names the code catalogue (SPEC-0014 R18, decision P3).
    const CODES_ANNOTATION: (&str, &str) = ("x-fairmark-codes", "urn:fairmark:schema:codes");

    /// The failures of a code field `node`: the pattern of its kind and the catalogue
    /// annotation.
    fn code_failures(at: &str, node: &Value, pattern: &str) -> Vec<String> {
        let mut out = Vec::new();
        if node["pattern"] != pattern {
            out.push(format!("{at}: pattern {}", node["pattern"]));
        }
        if node[CODES_ANNOTATION.0] != CODES_ANNOTATION.1 {
            out.push(format!(
                "{at}: {} {}",
                CODES_ANNOTATION.0, node[CODES_ANNOTATION.0]
            ));
        }
        if node.get("enum").is_some() || node.get("$ref").is_some() {
            out.push(format!("{at}: constrains the code beyond its pattern (G8)"));
        }
        out
    }

    /// The failures of the code fields of a result schema, or of the envelope snapshot.
    fn envelope_code_failures(at: &str, result: &Value) -> Vec<String> {
        let defs = &result["$defs"];
        let mut out = code_failures(
            &format!("{at} WarningCode"),
            &defs["WarningCode"],
            "^FM-W[0-9]{3}$",
        );
        out.extend(code_failures(
            &format!("{at} FairmarkErrorEntry.code"),
            &defs["FairmarkErrorEntry"]["properties"]["code"],
            "^FM-E[0-9]{3}$",
        ));
        out
    }

    /// The JSON of a published snapshot, `schemas/<file>`.
    fn snapshot(file: &str) -> Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../schemas")
            .join(file);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{}: {e}; run `uv run just generate`", path.display()));
        serde_json::from_str(&text).unwrap()
    }

    /// SPEC-0014 AC12 (R18, R31, decision P3): the warning code, the code of an error report and
    /// the code of a cell of `analysis.sensitivity` and `analysis.scenarios` carry the pattern
    /// of their kind and the annotation naming the catalogue, in the schemas the engine builds
    /// and in the snapshots `envelope/v2.json` and the `v3.output.json` and `v4.output.json` of
    /// `analysis.sensitivity` and `analysis.scenarios` (version 4, SPEC-0008 R29); the error
    /// document embedded in every result schema and the error schema alike.
    #[test]
    fn code_fields_carry_their_pattern_and_the_catalogue() {
        let mut failures = Vec::new();
        for info in METHODS {
            failures.extend(envelope_code_failures(
                info.id,
                &result_schema(info.id).unwrap(),
            ));
        }
        failures.extend(code_failures(
            "error schema",
            &error_schema()["$defs"]["FairmarkErrorEntry"]["properties"]["code"],
            "^FM-E[0-9]{3}$",
        ));
        assert_eq!(ENVELOPE_VERSION, 2);
        failures.extend(envelope_code_failures(
            "envelope/v2.json",
            &snapshot("envelope/v2.json"),
        ));
        for id in ["analysis.sensitivity", "analysis.scenarios"] {
            assert_eq!(method(id).unwrap().version, "4");
            let cell =
                |schema: &Value| schema["$defs"]["ErrorReport"]["properties"]["code"].clone();
            failures.extend(code_failures(
                id,
                &cell(&output_schema(id).unwrap()),
                "^FM-E[0-9]{3}$",
            ));
            for version in ["v3", "v4"] {
                let file = format!("{id}/{version}.output.json");
                failures.extend(code_failures(
                    &file,
                    &cell(&snapshot(&file)),
                    "^FM-E[0-9]{3}$",
                ));
            }
        }
        assert!(
            failures.is_empty(),
            "{} failures:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// SPEC-0015 R15, AC17 (decisions D4, D5, D13, D15, D31): the fifteen methods of the
    /// version table move exactly one version each, `tv.compare` included, and so do the three
    /// methods of decision D13 (`tvm.mirr`, `loans.number_of_instalments`, `series.project`,
    /// whose digits task T8f saw move) and the two of decision D31 (`dates.year_fraction`,
    /// `dates.schedule`: the Actual/Actual (ISDA) year fraction rounded once); the methods the
    /// spec names as unchanged and the analyses keep theirs. The registry and the history of
    /// each method (`schemas/<id>/history.json`, ADR 0020) agree, and the history keeps the
    /// earlier version of each.
    #[test]
    fn spec_0015_moves_twenty_methods_one_version_each() {
        let moved = [
            ("rates.convert", "2", "3"),
            ("tvm.npv", "3", "4"),
            ("tvm.present_value", "2", "3"),
            ("tvm.xnpv", "2", "3"),
            ("tvm.irr", "4", "5"),
            ("tvm.xirr", "3", "4"),
            ("tvm.annuity", "2", "3"),
            ("tvm.future_value", "2", "3"),
            ("tv.limited_horizon", "2", "3"),
            ("tv.compare", "3", "4"),
            ("dcf.fcff", "4", "5"),
            ("dcf.fcfe", "2", "3"),
            ("ratios.debt_service", "4", "5"),
            ("loans.instalment", "2", "3"),
            ("loans.amortisation_schedule", "2", "3"),
            // Decision D13, the list of task T7c approved by decision D15.
            ("loans.number_of_instalments", "2", "3"),
            ("tvm.mirr", "2", "3"),
            ("series.project", "2", "3"),
            // Decision D31, the year fraction of a day count rounded once.
            ("dates.year_fraction", "1", "2"),
            ("dates.schedule", "1", "2"),
        ];
        let kept = [
            ("tvm.perpetuity", "2"),
            ("rates.real_nominal", "2"),
            ("analysis.goal_seek", "3"),
            ("analysis.scenarios", "3"),
            ("analysis.sensitivity", "3"),
            ("analysis.tornado", "3"),
        ];
        // Versions published after SPEC-0015 by a later spec: the method is current at that
        // version, and SPEC-0015's version stays in its history.
        let later = [
            // SPEC-0009 Amendment A (issue #498): `rounding.applies_to`; issue #561, the totals
            // rule, 4 → 5.
            ("loans.amortisation_schedule", "5"),
            // SPEC-0009, decision of 2026-12-22: the rounded instalment from its exact quotient;
            // issue #561, the total paid exact, 4 → 5.
            ("loans.instalment", "5"),
            // SPEC-0008 Amendment A (issue #200): the pointers of an error of the evaluated
            // method at a value the analysis wrote, and the fields of a recorded error.
            ("analysis.goal_seek", "4"),
            ("analysis.scenarios", "4"),
            ("analysis.sensitivity", "4"),
            ("analysis.tornado", "4"),
            // SPEC-0001, amendment of 2026-12-23 (issue #539): ready for promotion.
            // SPEC-0001 Decision 33 (issue #552): the exact net financial position, 6 → 7.
            // SPEC-0016 R42 (issue #556): the acquisition IRR zeroes the NPV of the totals rule,
            // 7 → 8. SPEC-0001 amendment of 2026-12-26 (issue #561): closed formulas exact, 8 → 9.
            ("dcf.fcff", "9"),
            // SPEC-0001 Decision 34 (issue #552): the totals rule, 4 → 5; SPEC-0016 R42 (issue
            // #556): the acquisition IRR, 5 → 6; issue #561, 6 → 7.
            ("dcf.fcfe", "7"),
            // Issue #561, maintainer decisions of 2026-12-25: every closed formula exact and
            // rounded once, every total shown line by line the exact sum rounded once.
            ("tv.compare", "5"),
            ("loans.number_of_instalments", "4"),
            ("series.project", "4"),
            ("tvm.perpetuity", "3"),
            ("rates.real_nominal", "3"),
            // Issue #561, defect D-R of the final audit of ade1d08: a rate converted from the
            // exact quantities of the rate given, never from the rounded growth, 3 → 4.
            ("rates.convert", "4"),
            // SPEC-0007, amendment of 2026-12-24 (issue #552): ready for promotion.
            ("ratios.debt_service", "6"),
            // SPEC-0002 R14 (issue #553): `solver` is the enumeration `IrrSolver`.
            // SPEC-0016 R42 (issue #556): the solver zeroes the NPV of the totals rule, 6 → 7
            // and 5 → 6.
            ("tvm.irr", "7"),
            ("tvm.xirr", "6"),
            // SPEC-0015, amendment of 2026-12-25 (issue #556): the growth from the sums before
            // their rounding.
            ("tvm.mirr", "4"),
            // SPEC-0016, amendment A (issue #556): the explain of the NPV with its terms, and the
            // description of the year fraction.
            ("tvm.npv", "5"),
            ("tvm.xnpv", "4"),
            // SPEC-0016 R42 (issue #556): the totals rule, the total the exact sum of the
            // present values shown, rounded once.
            ("tvm.present_value", "4"),
        ];
        assert_eq!(moved.len(), 20);
        let mut failures = Vec::new();
        let mut check = |id: &str, earlier: Option<&str>, expected: &str| {
            let current = later
                .iter()
                .find(|(m, _)| *m == id)
                .map_or(expected, |(_, v)| *v);
            let registered = method(id).unwrap().version;
            if registered != current {
                failures.push(format!(
                    "{id}: registry version {registered}, want {current}"
                ));
            }
            let entry = snapshot(&format!("{id}/history.json"));
            if entry["current"] != current {
                failures.push(format!(
                    "{id}: schemas/{id}/history.json current {}, want {current}",
                    entry["current"]
                ));
            }
            for version in earlier.into_iter().chain([expected, current]) {
                if entry["versions"].get(version).is_none() {
                    failures.push(format!(
                        "{id}: schemas/{id}/history.json has no version {version}"
                    ));
                }
            }
            // One version only: nothing above the current one.
            let next = (current.parse::<u32>().unwrap() + 1).to_string();
            if entry["versions"].get(&next).is_some() {
                failures.push(format!(
                    "{id}: schemas/{id}/history.json has a version {next}"
                ));
            }
        };
        for (id, earlier, expected) in moved {
            check(id, Some(earlier), expected);
        }
        for (id, expected) in kept {
            check(id, None, expected);
        }
        assert!(
            failures.is_empty(),
            "{} failures:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// SPEC-0015 R14, AC17 (decisions D2, D6): the envelope stays at version 2. Its reason
    /// codes gain `out_of_range`, a fifth value, and an entry not computed gains the property
    /// `inputs_to_change_pointers`, a list of pointers outside `required`: both additive
    /// (ADR 0014 G8). SPEC-0012 R21 (decision 16): `not_representable`, a sixth value, also
    /// additive. Checked on the schema the engine builds and on the snapshot.
    #[test]
    fn spec_0015_envelope_stays_at_version_two_with_additive_changes() {
        assert_eq!(ENVELOPE_VERSION, 2);
        let history = snapshot("envelope/history.json");
        // `schemas/envelope/history.json` writes the current version as text, as for every
        // method.
        assert_eq!(history["current"], "2", "{history}");
        let mut failures = Vec::new();
        let mut check = |at: &str, schema: &Value| {
            let codes: Vec<&str> = schema["$defs"]["ReasonCode"]["oneOf"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| c["const"].as_str())
                .collect();
            let mut sorted = codes.clone();
            sorted.sort_unstable();
            if sorted
                != [
                    "choice_required",
                    "missing_input",
                    "not_applicable",
                    "not_defined",
                    "not_representable",
                    "out_of_range",
                ]
            {
                failures.push(format!("{at}: reason codes {codes:?}"));
            }
            let entry = &schema["$defs"]["NotComputed"];
            if entry["required"]
                != serde_json::json!([
                    "pointer",
                    "reason_code",
                    "reason",
                    "missing_any_of",
                    "permitted"
                ])
            {
                failures.push(format!("{at}: required {}", entry["required"]));
            }
            let property = &entry["properties"]["inputs_to_change_pointers"];
            if property["type"] != "array" || property["items"]["type"] != "string" {
                failures.push(format!(
                    "{at}: inputs_to_change_pointers is not a list of strings: {property}"
                ));
            }
            if !property["description"]
                .as_str()
                .is_some_and(|d| d.contains("out_of_range"))
            {
                failures.push(format!(
                    "{at}: the description of inputs_to_change_pointers does not say that it \
                     is written only with out_of_range"
                ));
            }
        };
        check("envelope/v2.json", &snapshot("envelope/v2.json"));
        check(
            "result schema of tvm.annuity",
            &result_schema("tvm.annuity").unwrap(),
        );
        assert!(
            failures.is_empty(),
            "{} failures:\n{}",
            failures.len(),
            failures.join("\n")
        );
        // Version 1 of the envelope is not touched: it has no reason codes of this kind.
        let first = snapshot("envelope/v1.json");
        assert!(first["$defs"]["NotComputed"]["properties"]
            .get("inputs_to_change_pointers")
            .is_none());
    }

    /// SPEC-0014 R36: the result schema of every method, and the envelope snapshot, require
    /// `meta.number_format`, one of the formats of the engine.
    #[test]
    fn result_schemas_describe_the_number_format() {
        let formats: Vec<Value> = NumberFormat::ALL
            .iter()
            .map(|f| Value::from(f.id()))
            .collect();
        let check = |at: &str, schema: &Value| {
            let meta = &schema["$defs"]["Meta"];
            assert!(
                meta["required"]
                    .as_array()
                    .is_some_and(|r| r.contains(&Value::from("number_format"))),
                "{at}"
            );
            let property = resolved(schema, &meta["properties"]["number_format"]);
            let listed: Vec<Value> = match property.get("enum") {
                Some(Value::Array(values)) => values.clone(),
                _ => property["oneOf"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|b| b["const"].clone())
                    .collect(),
            };
            assert_eq!(listed, formats, "{at}: {property}");
        };
        for info in METHODS {
            check(info.id, &result_schema(info.id).unwrap());
        }
        check("envelope/v2.json", &snapshot("envelope/v2.json"));
    }

    /// `input` with every decimal string of `base_input` written as a JSON number with the same
    /// digits, and the number of strings rewritten.
    fn base_input_as_numbers(id: &str, input: &Value) -> (Value, usize) {
        let mut out = input.clone();
        let Some((schema, base)) = base_input(id, input) else {
            return (out, 0);
        };
        let mut all = Vec::new();
        leaves(base, String::new(), &mut all);
        let mut changed = 0;
        for (at, leaf) in all {
            let Value::String(text) = leaf else {
                continue;
            };
            if !crate::reading::is_decimal_field(&schema, base, &at)
                || !crate::reading::is_decimal_text(&text)
            {
                continue;
            }
            let number: Value = serde_json::from_str(&text).unwrap();
            *out.pointer_mut(&format!("/base_input{at}")).unwrap() = number;
            changed += 1;
        }
        (out, changed)
    }

    /// `value` with every JSON number written as a string of the same digits.
    fn as_text(value: &Value) -> Value {
        match value {
            Value::Number(n) => Value::from(n.to_string()),
            Value::Array(items) => Value::Array(items.iter().map(as_text).collect()),
            Value::Object(map) => {
                Value::Object(map.iter().map(|(k, v)| (k.clone(), as_text(v))).collect())
            }
            other => other.clone(),
        }
    }

    /// SPEC-0014 R37, decision P20: the hash of an analysis covers `base_input` as read by the
    /// method it names, so the same values written as JSON numbers or as strings, in either
    /// number format, give one hash; the value is the same too.
    #[test]
    fn the_hash_of_an_analysis_covers_base_input_as_read() {
        let (mut compared, mut failures) = (0u32, Vec::new());
        for (name, id, input) in golden_results() {
            let (numbers, changed) = base_input_as_numbers(&id, &input);
            if changed == 0 {
                continue;
            }
            compared += 1;
            let strings = run(&id, &input.to_string()).unwrap();
            let read = run(&id, &numbers.to_string()).unwrap();
            if read["meta"]["input_hash"] != strings["meta"]["input_hash"] {
                failures.push(format!("{name}: numbers and strings hash differently"));
            }
            // A result that echoes the input (goal seek's `solved_input`) keeps its form.
            if as_text(&read["value"]) != as_text(&strings["value"]) {
                failures.push(format!("{name}: numbers and strings give another value"));
            }
            if let Some((italian, _)) = italian_input(&id, &input) {
                let it = run_in(&id, &italian, NumberFormat::It).unwrap();
                if it["meta"]["input_hash"] != strings["meta"]["input_hash"] {
                    failures.push(format!("{name}: the Italian form hashes differently"));
                }
            }
        }
        assert!(compared > pick(5, 1), "{compared}");
        // The rows are written in the format declared; only `base_input` changes its form.
        let base = |rate: Value, format: NumberFormat| {
            let values = match format {
                NumberFormat::Standard => ["0.05", "0.1"],
                NumberFormat::It => ["0,05", "0,1"],
            };
            serde_json::json!({
                "method": "tvm.npv",
                "base_input": {"rate": rate, "cash_flows": ["-100", 60, "60"]},
                "output_pointer": "/npv",
                "rows": {"variable_pointer": "/rate", "values": values}
            })
        };
        let hash = |rate: Value, format: NumberFormat| {
            let input = base(rate, format);
            run_in("analysis.sensitivity", &input, format).unwrap()["meta"]["input_hash"].clone()
        };
        let standard = NumberFormat::Standard;
        let reference = hash(Value::from("0.1"), standard);
        let number: Value = serde_json::from_str("0.1").unwrap();
        assert_eq!(hash(number, standard), reference);
        assert_eq!(hash(Value::from("0,1"), NumberFormat::It), reference);
        assert_ne!(hash(Value::from("0.2"), standard), reference);
        assert!(
            failures.is_empty(),
            "{} failures:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }
}
