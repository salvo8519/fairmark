//! Analysis methods: generic tools that evaluate another method repeatedly (SPEC-0008).
//!
//! The inner method is chosen at run time and evaluated through the registry on JSON values,
//! one level deep, with a bounded number of evaluations (ADR 0010).

pub mod goal_seek;
pub mod pointer;
pub mod scenarios;
pub mod sensitivity;
pub mod tornado;

use std::borrow::Cow;

use rust_decimal::Decimal;
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::diagnostics::{Diagnostics, WarningCode};
use crate::error::{CompactErrorReport, FairmarkError, Found, Reason, Result};
use crate::explain::Explain;
use crate::num::text;
use crate::registry;

/// Most inner evaluations one analysis request may perform (ADR 0010).
pub const EVALUATION_LIMIT: u64 = 10_000;

/// Most work one analysis request may perform: evaluations × values in the base input. Each
/// evaluation parses, validates and computes the whole inner input, so the cost grows with
/// both; this bound keeps the cost of a request predictable whatever the input size.
pub const WORK_LIMIT: u64 = 1_000_000;

/// Size of a JSON document: every value counts one, containers included, so that empty
/// arrays and objects are not free.
pub(crate) fn size_of(value: &Value) -> u64 {
    match value {
        Value::Array(items) => 1 + items.iter().map(size_of).sum::<u64>(),
        Value::Object(map) => 1 + map.values().map(size_of).sum::<u64>(),
        _ => 1,
    }
}

/// Theme prefix of analysis method ids.
const THEME: &str = "analysis.";

/// Input of the inner method, validated by that method at run time.
///
/// Serialised with keys sorted recursively, so that `meta.input_hash` does not depend on the
/// order in which a caller wrote the keys.
#[derive(Debug, Clone, Deserialize)]
pub struct BaseInput(pub Map<String, Value>);

/// `value` with object keys sorted recursively: the canonical form of inputs in results.
pub(crate) fn sorted(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            Value::Object(
                keys.into_iter()
                    .map(|k| (k.clone(), sorted(&map[k])))
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(items.iter().map(sorted).collect()),
        other => other.clone(),
    }
}

impl Serialize for BaseInput {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        sorted(&Value::Object(self.0.clone())).serialize(serializer)
    }
}

impl JsonSchema for BaseInput {
    fn schema_name() -> Cow<'static, str> {
        "BaseInput".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        schemars::json_schema!({
            "type": "object",
            "description": "Input of the inner method, exactly as that method accepts it. It is \
                validated by the inner method at run time against its own schema; this schema \
                does not describe it."
        })
    }
}

/// The method an analysis evaluated, at the version actually run.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct InnerMethod {
    /// Method id, for example `dcf.fcff`.
    pub id: String,
    /// Method version run by this engine.
    pub version: String,
}

/// The values an analysis wrote into `base_input` for one evaluation of the method it names,
/// each with the field of the request that gave it (SPEC-0008 R24): the pairs that locate what
/// the evaluated method reports, and the clause that names the input its text refers to (R26).
///
/// The input evaluated is built from the same pairs ([`Written::input`]), so a location can never
/// drift from the value written.
#[derive(Debug, Clone, Default)]
pub(crate) struct Written {
    pairs: Vec<WrittenValue>,
}

/// One value an analysis wrote: at `inner`, a pointer within `base_input`, the decimal `value`
/// given by `field`, a pointer from the root of the request.
#[derive(Debug, Clone)]
struct WrittenValue {
    inner: String,
    field: String,
    value: Decimal,
}

impl Written {
    /// An evaluation that writes nothing: the base case, and the validation of the base input.
    /// A constant rather than a function, so that no mutation of a constructor body can leave it
    /// equal to itself (mutation run of #532).
    pub(crate) const NONE: Self = Self { pairs: Vec::new() };

    /// These values and `value`, written at `inner` and given by the field `field` of the
    /// request. The analyses keep the inner pointers of one evaluation distinct (R15, R18, one
    /// variable per tornado or goal seek evaluation), so each pair is a function.
    pub(crate) fn and(mut self, inner: &str, field: impl Into<String>, value: Decimal) -> Self {
        debug_assert!(
            self.pairs.iter().all(|pair| pair.inner != inner),
            "{inner} written twice in one evaluation"
        );
        self.pairs.push(WrittenValue {
            inner: inner.to_owned(),
            field: field.into(),
            value,
        });
        self
    }

    /// `base` with every value written at its pointer as a decimal string (R4).
    pub(crate) fn input(&self, base: &Value) -> Result<Value> {
        let mut input = base.clone();
        for pair in &self.pairs {
            pointer::write_decimal(&mut input, &pair.inner, pair.value)?;
        }
        Ok(input)
    }

    /// R24: an input pointer `inner` of what the evaluated method reports, from the root of the
    /// request. The field that gave the value when `inner` is the pointer of a value written
    /// (RFC 6901 gives each location one text, so equality is equality of the strings);
    /// otherwise `inner` under `/base_input`, where the empty pointer, the inner input as a
    /// whole, is `/base_input` itself.
    pub(crate) fn locate(&self, inner: &str) -> String {
        self.pairs
            .iter()
            .find(|pair| pair.inner == inner)
            .map_or_else(
                || format!("/{}{inner}", crate::reading::BASE_INPUT),
                |pair| pair.field.clone(),
            )
    }

    /// R26: the clause put before a text the evaluated method `method` wrote, which names the
    /// input that text refers to: `<method> on base_input: `, or, when values were written,
    /// `<method> on base_input with <p1> = <v1>, <p2> = <v2>: `, in the order the values were
    /// written, each in canonical decimal text (ADR 0019 C6).
    pub(crate) fn clause(&self, method: &str) -> String {
        if self.pairs.is_empty() {
            return format!("{method} on base_input: ");
        }
        format!("{method} on base_input with {}: ", self.values())
    }

    /// The values written, `<p1> = <v1>, <p2> = <v2>`, in the order written, each in canonical
    /// decimal text: the clause of R26 and the labels of the explain steps.
    pub(crate) fn values(&self) -> String {
        self.pairs
            .iter()
            .map(|pair| format!("{} = {}", pair.inner, text(pair.value)))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// An error of the evaluated method `method` as the analysis reports it: every pointer
    /// located by R24, the message and the fix scoped by R26, an `expected` that quotes a field
    /// by its pointer written in words (R26; the pointer would not resolve in the request), the
    /// entries in the canonical order of their new pointers with equal entries merged (R25).
    /// Code and reason are unchanged.
    pub(crate) fn error(&self, method: &str, e: FairmarkError) -> FairmarkError {
        e.map_pointers(&|p| self.locate(p))
            .scoped(&self.clause(method))
            .with_expected_in_words()
            .canonical()
    }
}

/// Evaluates one inner method and counts the evaluations against the limit.
pub(crate) struct Inner {
    id: &'static str,
    version: &'static str,
    status: registry::Status,
    evaluations: u64,
    /// Evaluations reserved by `reserve` before the first one; exceeding it is a defect.
    reserved: u64,
}

impl Inner {
    /// `FM-E007` for an unknown id, `FM-E017` for an analysis method.
    pub(crate) fn new(id: &str) -> Result<Self> {
        let info = registry::method(id).map_err(|e| {
            e.at("/method", Reason::Enum).expected(
                registry::METHODS
                    .iter()
                    .filter(|m| !m.id.starts_with(THEME))
                    .map(|m| m.id),
            )
        })?;
        if info.id.starts_with(THEME) {
            return Err(FairmarkError::NestedAnalysis(info.id.to_owned())
                .at("/method", Reason::Conflict)
                .fix("run the inner analysis directly; analyses do not nest"));
        }
        Ok(Self {
            id: info.id,
            version: info.version,
            status: info.status,
            evaluations: 0,
            reserved: 0,
        })
    }

    pub(crate) fn info(&self) -> InnerMethod {
        InnerMethod {
            id: self.id.to_owned(),
            version: self.version.to_owned(),
        }
    }

    pub(crate) fn id(&self) -> &str {
        self.id
    }

    /// Warning FM-W016 when the inner method is preview (ADR 0012), at `/method`.
    pub(crate) fn warn_if_preview(&self, ex: &mut Explain) {
        if self.status == registry::Status::Preview {
            ex.warn(
                WarningCode::EvaluatedMethodPreview,
                Some("/method".to_owned()),
                format!(
                    "Evaluated method {} is preview: its results have not been independently \
                     verified (docs/en/project/releases.md, Method status)",
                    self.id
                ),
            );
        }
    }

    /// Fails with `FM-E016` before any evaluation when the request needs more than
    /// `EVALUATION_LIMIT` evaluations, or more than `WORK_LIMIT` evaluations × input values.
    pub(crate) fn reserve(&mut self, needed: u64, base: &Value) -> Result<()> {
        Self::check_limit(needed, base)?;
        self.reserved = needed;
        Ok(())
    }

    /// `FM-E016` when `needed` evaluations of `base` exceed the limits (R5).
    fn check_limit(needed: u64, base: &Value) -> Result<()> {
        if needed > EVALUATION_LIMIT {
            return Err(FairmarkError::EvaluationLimit(format!(
                "the request needs {needed} evaluations, more than {EVALUATION_LIMIT}"
            )));
        }
        let size = size_of(base).max(1);
        let work = needed.saturating_mul(size);
        if work > WORK_LIMIT {
            return Err(FairmarkError::EvaluationLimit(format!(
                "{needed} evaluations of an input of {size} values need {work} units of work, \
                more than {WORK_LIMIT}; use fewer evaluations or a shorter input"
            )));
        }
        Ok(())
    }

    /// Runs the inner method on `input`, built from `written` ([`Written::input`]); returns the
    /// `value` of its result. An error is located and scoped by `written` (SPEC-0008 R24 to R26).
    pub(crate) fn evaluate(&mut self, input: &Value, written: &Written) -> Result<Value> {
        self.evaluations += 1;
        if self.evaluations > self.reserved {
            return Err(FairmarkError::Internal(
                "an analysis exceeded its reserved evaluations",
            ));
        }
        // The inner input is `base_input` with the values written: its errors are located from
        // the root of the analysis input and name that input (ADR 0014 G5, SPEC-0008 R24, R26).
        let mut envelope =
            registry::evaluate(self.id, input).map_err(|e| written.error(self.id, e))?;
        Ok(envelope["value"].take())
    }

    /// Runs the inner method on `input`, built from `written`; returns the `value` of its result
    /// and its diagnostics, for the evaluations an analysis reports (SPEC-0012 R14): the base
    /// case, the solved input. An error is located and scoped by `written`.
    pub(crate) fn evaluate_reported(
        &mut self,
        input: &Value,
        written: &Written,
    ) -> Result<(Value, Diagnostics)> {
        self.evaluations += 1;
        if self.evaluations > self.reserved {
            return Err(FairmarkError::Internal(
                "an analysis exceeded its reserved evaluations",
            ));
        }
        let mut envelope =
            registry::evaluate(self.id, input).map_err(|e| written.error(self.id, e))?;
        let diagnostics = serde_json::from_value(envelope["diagnostics"].take()).map_err(|_| {
            FairmarkError::Internal("the diagnostics of an evaluation are unreadable")
        })?;
        Ok((envelope["value"].take(), diagnostics))
    }

    pub(crate) fn evaluations(&self) -> u64 {
        self.evaluations
    }

    /// The input errors of the method on `input` (the base input, or the first input the
    /// analysis evaluates, built from `written`), located and scoped by `written` (SPEC-0008
    /// R24), so that they are reported with the analysis's own errors in one pass (ADR 0014 G5).
    /// Only the method's validation runs ([`registry::validate`]): nothing is computed, and no
    /// evaluation is counted.
    ///
    /// The request's size is checked first (`needed` evaluations, `FM-E016`): a request over the
    /// limits is refused without evaluating anything.
    pub(crate) fn check_input(
        &self,
        input: &Value,
        written: &Written,
        needed: u64,
        found: &mut Found,
    ) {
        if !found.check(Self::check_limit(needed, input)) {
            return;
        }
        if let Err(e) = registry::validate(self.id, input) {
            for e in written.error(self.id, e).into_errors() {
                found.push(e);
            }
        }
    }

    /// `FM-E015` unless `pointer` names a decimal input of the method in `base`: a field that
    /// takes a whole number (a count of periods) cannot take the decimals an analysis writes.
    ///
    /// `Ok(true)` when it does. `Ok(false)` when the check is skipped because the method refuses
    /// the value at `pointer` or a value that holds it as `base_input` is read (a value of the
    /// wrong kind, a missing field, a misspelt key that stands for it): that refusal is reported
    /// under `/base_input`, and the variable is not checked against a value the method does
    /// not read (ADR 0014 G5, review round 6).
    pub(crate) fn check_variable(&self, base: &Value, pointer: &str) -> Result<bool> {
        let checked = pointer::read_decimal(base, pointer).and_then(|_| {
            if registry::takes_whole_number(self.id, base, pointer) {
                return Err(FairmarkError::InvalidPointer {
                    pointer: pointer.to_owned(),
                    reason: "the field takes a whole number, not a decimal; give the pointer of \
                             a decimal input"
                        .to_owned(),
                });
            }
            Ok(())
        });
        match checked {
            Ok(()) => Ok(true),
            // Only on a refusal: the base input is read again to find what it refuses.
            Err(_) if self.refuses(base, pointer) => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// True when reading `base` refuses the value at `pointer` or a value that holds it.
    fn refuses(&self, base: &Value, pointer: &str) -> bool {
        let Err(e) = registry::validate(self.id, base) else {
            return false;
        };
        let holds = |p: &str| {
            pointer == p
                || pointer
                    .strip_prefix(p)
                    .is_some_and(|rest| rest.starts_with('/'))
        };
        e.into_errors().iter().any(|e| {
            let d = e.details();
            matches!(
                d.reason,
                Some(
                    Reason::Syntax
                        | Reason::Missing
                        | Reason::UnknownField
                        | Reason::Duplicate
                        | Reason::Type
                        | Reason::Enum
                        | Reason::Length
                )
            ) && d.pointer.iter().chain(&d.pointers).any(|p| holds(p))
        })
    }
}

/// The variable pointer `pointer` of a request checked against the inner method
/// ([`Inner::check_variable`]), its error located at `at` in the request: `Some(true)` when it
/// names a decimal input, `Some(false)` when the base input refuses the value it names, `None`
/// when it is refused or when the method itself is refused (a refused method is reported
/// alone: its variables are not checked against it).
pub(crate) fn check_variable(
    inner: Option<&Inner>,
    base: &Value,
    pointer: &str,
    at: &str,
    found: &mut Found,
) -> Option<bool> {
    let inner = inner?;
    found.take(
        inner
            .check_variable(base, pointer)
            .map_err(|e| e.located(at)),
    )
}

/// The syntax of an output pointer of a request, its error located at `at`.
pub(crate) fn check_output(pointer: &str, at: &str) -> Result<()> {
    pointer::check_syntax(pointer).map_err(|e| e.located(at))
}

/// The end of the checks of a request: every error found, or the inner method ready to
/// evaluate.
pub(crate) fn checked(found: Found, inner: Option<Inner>) -> Result<Inner> {
    found.finish()?;
    inner.ok_or(FairmarkError::Internal("inner method not checked"))
}

/// `base_input` as a JSON value.
pub(crate) fn base_value(base: &BaseInput) -> Value {
    Value::Object(base.0.clone())
}

/// The decimal at `pointer` in an inner result `value`.
pub(crate) fn output(value: &Value, pointer: &str) -> Result<Decimal> {
    pointer::read_decimal(value, pointer)
}

/// R9: the base case, `base_input` unchanged, the selected outputs of its result and its
/// diagnostics (SPEC-0012 R14). An error of the method is returned located under `/base_input`
/// and scoped (the base case writes no value, SPEC-0008 R24, R26); an output pointer that does
/// not resolve is `FM-E015`.
///
/// `fields` gives the JSON pointer, in the analysis input, of each output pointer:
/// `/output_pointer`, or `/output_pointers/k`.
pub(crate) fn base_case(
    inner: &mut Inner,
    base: &Value,
    outputs: &[&str],
    fields: impl Fn(usize) -> String,
) -> Result<(Vec<Decimal>, Diagnostics)> {
    let (value, diagnostics) = inner.evaluate_reported(base, &Written::NONE)?;
    let outputs = outputs
        .iter()
        .enumerate()
        .map(|(k, o)| output(&value, o).map_err(|e| e.located(fields(k))))
        .collect::<Result<Vec<Decimal>>>()?;
    Ok((outputs, diagnostics))
}

/// SPEC-0012 R14, decision 9: the warnings of the evaluation of `base_input`, reported once by
/// the analysis, input pointers under `/base_input` (the base case writes no value, SPEC-0008
/// R24), each message after the clause `<method> on base_input: ` (R26, R28); a pointer into the
/// inner result is null, since the analysis does not return that result (catalogue, FM-W007 and
/// FM-W011). The cells of a table keep their compact errors and report no diagnostics.
pub(crate) fn report_base_warnings(ex: &mut Explain, inner: &Inner, base: &Diagnostics) {
    report_warnings(ex, inner, base, &Written::NONE, None);
}

/// The warnings of the evaluation an analysis reports, written by `written` (SPEC-0008 R28):
/// input pointers located by R24, messages scoped by R26, result pointers under `result`.
pub(crate) fn report_warnings(
    ex: &mut Explain,
    inner: &Inner,
    reported: &Diagnostics,
    written: &Written,
    result: Option<&str>,
) {
    let clause = written.clause(inner.id());
    for w in &reported.warnings {
        let w = w.nested(&|p| written.locate(p), &clause, result);
        ex.warn(w.code, w.pointer, w.message);
    }
}

/// Outcome of one evaluation in a table or a scenario: a value, or the inner error (R16).
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Outcome<T: Serialize> {
    /// The evaluation succeeded.
    Value {
        /// The output read from the inner result, in its units.
        value: T,
    },
    /// The inner method returned this error; the rest of the request went on.
    Error {
        /// Code, message, pointers and reason of the inner method's error, its pointers from
        /// the root of the analysis input (SPEC-0008 R24, R27).
        error: CompactErrorReport,
    },
}

/// R16: an error of the inner method is recorded and the request goes on, except `FM-E012`
/// (a defect in Fairmark), which aborts the request. The error recorded is the top-level entry
/// of its report (R27), already located and scoped by the evaluation (R24 to R26).
pub(crate) fn recorded<T: Serialize>(result: Result<T>) -> Result<Outcome<T>> {
    match result {
        Ok(value) => Ok(Outcome::Value { value }),
        Err(e) if is_internal(&e) => Err(e),
        Err(e) => Ok(Outcome::Error {
            error: e.to_compact_report(),
        }),
    }
}

/// A defect in Fairmark (`FM-E012`), by its code, so that a defect carried with details still
/// aborts the request.
fn is_internal(e: &FairmarkError) -> bool {
    matches!(e.kind(), FairmarkError::Internal(_))
}

/// `FM-E001` when `items` repeat, naming the first repeated one, located at `at(k)` for the
/// k-th item.
pub(crate) fn unique<'a>(
    what: &str,
    items: impl IntoIterator<Item = &'a str>,
    at: impl Fn(usize) -> String,
) -> Result<()> {
    let mut seen = std::collections::BTreeSet::new();
    for (k, item) in items.into_iter().enumerate() {
        if !seen.insert(item) {
            return Err(
                FairmarkError::InvalidInput(format!("{what} '{item}' appears twice"))
                    .at(at(k), Reason::Duplicate),
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_defect_aborts_and_other_errors_are_recorded() {
        let defect: Result<Decimal> = Err(FairmarkError::Internal("injected"));
        assert_eq!(recorded(defect).unwrap_err().code(), "FM-E012");
        let domain: Result<Decimal> = Err(FairmarkError::GrowthNotBelowRate {
            growth: Decimal::ONE,
            rate: Decimal::ZERO,
        });
        let cell = serde_json::to_value(recorded(domain).unwrap()).unwrap();
        assert_eq!(cell["error"]["code"], "FM-E004");
        let ok = serde_json::to_value(recorded(Ok(Decimal::TWO)).unwrap()).unwrap();
        assert_eq!(ok, serde_json::json!({"value": "2"}));
    }

    /// Inner computations run on this thread by `f` (the methods other than analyses).
    fn computed(f: impl FnOnce()) -> u64 {
        let before = registry::COMPUTED.with(std::cell::Cell::get);
        f();
        registry::COMPUTED.with(std::cell::Cell::get) - before
    }

    fn npv() -> Value {
        serde_json::json!({"rate": "0.05", "cash_flows": [-1000, 300, 400, 500]})
    }

    fn dcf() -> Value {
        serde_json::json!({
            "stages": [{"periods": 2, "projection": "given", "flows": [100, 110]}],
            "cash_flow_terms": "nominal", "discount_rate_terms": "nominal", "wacc": "0.09",
            "timing": "end_of_period",
            "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}},
            "net_financial_position": {"gross_debt": 300, "cash": 0}
        })
    }

    /// One request of each analysis on `method` with `base`, varying `variable`.
    fn requests(
        method: &str,
        base: &Value,
        variable: &str,
        output: &str,
    ) -> Vec<(&'static str, Value)> {
        use serde_json::json;
        vec![
            (
                "analysis.sensitivity",
                json!({"method": method, "base_input": base,
                "output_pointer": output, "rows": {"variable_pointer": variable, "values": ["0.06", "0.07"]}}),
            ),
            (
                "analysis.goal_seek",
                json!({"method": method, "base_input": base,
                "variable_pointer": variable, "output_pointer": output, "target": "0",
                "bracket": ["0.01", "0.5"]}),
            ),
            (
                "analysis.tornado",
                json!({"method": method, "base_input": base, "output_pointer": output,
                "variables": [{"variable_pointer": variable, "low": "0.06", "high": "0.07"}]}),
            ),
            (
                "analysis.scenarios",
                json!({"method": method, "base_input": base,
                "output_pointers": [output],
                "scenarios": [{"name": "a", "overrides": [{"pointer": variable, "value": "0.06"}]}]}),
            ),
        ]
    }

    /// ADR 0014 G5, validate-only path: the inner input of an analysis is checked by the
    /// method's `validate`, which computes nothing. A request refused for its `base_input`
    /// runs no inner computation, whichever check refuses it.
    #[test]
    fn a_refused_base_input_runs_no_inner_computation() {
        let mut npv_bad = npv();
        npv_bad["cash_flows"] = serde_json::json!([]);
        let mut dcf_bad = dcf();
        dcf_bad["terminal"]["tv.gordon"]["growth"] = serde_json::json!("0.5");
        dcf_bad["non_operating_assets"] = serde_json::json!([{"label": "x", "amount": -1}]);
        for (method, base, variable, output) in [
            ("tvm.npv", npv_bad, "/rate", "/npv"),
            ("dcf.fcff", dcf_bad, "/wacc", "/value_of_operations"),
        ] {
            for (id, request) in requests(method, &base, variable, output) {
                let mut result = None;
                let n = computed(|| result = Some(crate::run(id, &request.to_string())));
                let error = result.unwrap().unwrap_err();
                assert!(error.is_input_error(), "{id} on {method}: {error}");
                assert!(
                    error.into_errors().iter().all(|e| e
                        .details()
                        .pointer
                        .as_deref()
                        .is_some_and(|p| p.starts_with("/base_input"))
                        || e.code() == "FM-E006"),
                    "{id} on {method}"
                );
                assert_eq!(n, 0, "{id} on {method} computed the inner method");
            }
        }
    }

    fn decimal(text: &str) -> Decimal {
        text.parse().unwrap()
    }

    /// R24: a value written is located at its field, by equality of the pointer text; any other
    /// pointer, an object above a value written included, under `/base_input`; the empty
    /// pointer, the inner input as a whole, is `/base_input`.
    #[test]
    fn a_written_value_is_located_at_its_field() {
        let written = Written::NONE
            .and("/wacc", "/rows/values/1", decimal("0.07"))
            .and(
                "/terminal/tv.gordon/growth",
                "/columns/values/4",
                decimal("0.08"),
            );
        assert_eq!(written.locate("/wacc"), "/rows/values/1");
        assert_eq!(
            written.locate("/terminal/tv.gordon/growth"),
            "/columns/values/4"
        );
        assert_eq!(
            written.locate("/terminal/tv.gordon"),
            "/base_input/terminal/tv.gordon"
        );
        assert_eq!(written.locate("/wacc/0"), "/base_input/wacc/0");
        assert_eq!(written.locate("/waccx"), "/base_input/waccx");
        assert_eq!(written.locate(""), "/base_input");
        assert_eq!(Written::NONE.locate("/wacc"), "/base_input/wacc");
    }

    /// R26: the clause names the method and the values written, in the order written, each in
    /// canonical decimal text.
    #[test]
    fn the_clause_names_the_values_written_in_order() {
        assert_eq!(Written::NONE.clause("dcf.fcff"), "dcf.fcff on base_input: ");
        let written = Written::NONE
            .and("/wacc", "/rows/values/0", decimal("0.0700"))
            .and(
                "/terminal/tv.gordon/growth",
                "/columns/values/4",
                decimal("8E-2"),
            );
        assert_eq!(
            written.clause("dcf.fcff"),
            "dcf.fcff on base_input with /wacc = 0.07, /terminal/tv.gordon/growth = 0.08: "
        );
        assert_eq!(
            Written::NONE
                .and("/rate", "/bracket/0", decimal("-2"))
                .clause("tvm.npv"),
            "tvm.npv on base_input with /rate = -2: "
        );
    }

    /// R4: the input evaluated holds every value written as a decimal string, the rest of the
    /// base input unchanged; a pointer that names no decimal is refused.
    #[test]
    fn the_input_holds_the_values_written() {
        let base = npv();
        let input = Written::NONE
            .and("/rate", "/bracket/1", decimal("0.5"))
            .and("/cash_flows/0", "/x", decimal("-900"))
            .input(&base)
            .unwrap();
        assert_eq!(
            input,
            serde_json::json!({"rate": "0.5", "cash_flows": ["-900", 300, 400, 500]})
        );
        assert_eq!(Written::NONE.input(&base).unwrap(), base);
        let refused = Written::NONE
            .and("/missing", "/x", Decimal::ONE)
            .input(&base);
        assert_eq!(refused.unwrap_err().code(), "FM-E015");
    }

    /// The error report of `id` on `request`, as JSON.
    fn report(id: &str, request: &Value) -> Value {
        let error = crate::run(id, &request.to_string()).unwrap_err();
        serde_json::to_value(error.to_report()).unwrap()
    }

    /// AC22, AC28 (R24, R26): goal seek on `tvm.npv` whose low bracket end is refused. The
    /// error points at `/bracket/0`; its message is the message of a direct run of the method
    /// on the input evaluated, after the clause that names that input; the fix likewise.
    #[test]
    fn a_refused_bracket_end_is_located_and_scoped() {
        use serde_json::json;
        let base = json!({"rate": "0.1", "cash_flows": ["-100", "60", "60"]});
        let mut request = json!({"method": "tvm.npv", "base_input": base,
            "variable_pointer": "/rate", "output_pointer": "/npv", "target": "0",
            "bracket": ["-2", "0.5"]});
        let got = report("analysis.goal_seek", &request);
        let mut evaluated = base.clone();
        evaluated["rate"] = json!("-2");
        let direct = report("tvm.npv", &evaluated);
        assert_eq!(got["code"], direct["code"]);
        assert_eq!(got["reason"], direct["reason"]);
        assert_eq!(got["expected"], direct["expected"]);
        assert_eq!(got["pointer"], "/bracket/0");
        let clause = "tvm.npv on base_input with /rate = -2: ";
        assert_eq!(
            got["message"],
            format!("{clause}{}", direct["message"].as_str().unwrap())
        );
        assert_eq!(
            got["fix"],
            format!("{clause}{}", direct["fix"].as_str().unwrap())
        );
        assert!(!got.to_string().contains("/base_input/rate"), "{got}");
        // A bracket the method accepts is solved, as before.
        request["bracket"] = json!(["0.01", "0.5"]);
        crate::run("analysis.goal_seek", &request.to_string()).unwrap();
    }

    /// The validate-only path of every method computes nothing, valid input or not.
    #[test]
    fn validation_alone_computes_nothing() {
        for (id, input) in [("tvm.npv", npv()), ("dcf.fcff", dcf())] {
            let n = computed(|| registry::validate(id, &input).unwrap());
            assert_eq!(n, 0, "{id}");
        }
    }

    /// A valid one-way table evaluates the inner method once per value, and once for the base
    /// case: the checks of the base input add no evaluation.
    #[test]
    fn a_valid_table_evaluates_each_cell_and_nothing_else() {
        let (_, request) = requests("tvm.npv", &npv(), "/rate", "/npv").remove(0);
        let mut result = None;
        let n =
            computed(|| result = Some(crate::run("analysis.sensitivity", &request.to_string())));
        result.unwrap().unwrap();
        assert_eq!(n, 3);
    }
}
