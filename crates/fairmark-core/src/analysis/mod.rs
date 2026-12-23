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

    /// Runs the inner method; returns the `value` of its result.
    pub(crate) fn evaluate(&mut self, input: &Value) -> Result<Value> {
        self.evaluations += 1;
        if self.evaluations > self.reserved {
            return Err(FairmarkError::Internal(
                "an analysis exceeded its reserved evaluations",
            ));
        }
        // The inner input is `base_input` (or a variant of it): its errors are located under
        // `/base_input`, from the root of the analysis input (ADR 0014 G5).
        let mut envelope =
            registry::evaluate(self.id, input).map_err(|e| e.under("/base_input"))?;
        Ok(envelope["value"].take())
    }

    /// Runs the inner method; returns the `value` of its result and its diagnostics, for the
    /// evaluations an analysis reports (SPEC-0012 R14): the base case, the solved input.
    pub(crate) fn evaluate_reported(&mut self, input: &Value) -> Result<(Value, Diagnostics)> {
        self.evaluations += 1;
        if self.evaluations > self.reserved {
            return Err(FairmarkError::Internal(
                "an analysis exceeded its reserved evaluations",
            ));
        }
        let mut envelope =
            registry::evaluate(self.id, input).map_err(|e| e.under("/base_input"))?;
        let diagnostics = serde_json::from_value(envelope["diagnostics"].take()).map_err(|_| {
            FairmarkError::Internal("the diagnostics of an evaluation are unreadable")
        })?;
        Ok((envelope["value"].take(), diagnostics))
    }

    pub(crate) fn evaluations(&self) -> u64 {
        self.evaluations
    }

    /// The input errors of the method on `input` (the base input, or the first input the
    /// analysis evaluates), located under `/base_input`, so that they are reported with the
    /// analysis's own errors in one pass (ADR 0014 G5). Only the method's validation runs
    /// ([`registry::validate`]): nothing is computed, and no evaluation is counted.
    ///
    /// The request's size is checked first (`needed` evaluations, `FM-E016`): a request over the
    /// limits is refused without evaluating anything.
    pub(crate) fn check_input(&self, input: &Value, needed: u64, found: &mut Found) {
        if !found.check(Self::check_limit(needed, input)) {
            return;
        }
        if let Err(e) = registry::validate(self.id, input) {
            for e in e.under("/base_input").into_errors() {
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

/// `base` with each `(pointer, value)` written as a decimal string (R4).
pub(crate) fn with_values(base: &Value, values: &[(&str, Decimal)]) -> Result<Value> {
    let mut input = base.clone();
    for (pointer, value) in values {
        pointer::write_decimal(&mut input, pointer, *value)?;
    }
    Ok(input)
}

/// R9: the base case, `base_input` unchanged, the selected outputs of its result and its
/// diagnostics (SPEC-0012 R14). Any error is returned unchanged; an output pointer that does not
/// resolve is `FM-E015`.
///
/// `fields` gives the JSON pointer, in the analysis input, of each output pointer:
/// `/output_pointer`, or `/output_pointers/k`.
pub(crate) fn base_case(
    inner: &mut Inner,
    base: &Value,
    outputs: &[&str],
    fields: impl Fn(usize) -> String,
) -> Result<(Vec<Decimal>, Diagnostics)> {
    let (value, diagnostics) = inner.evaluate_reported(base)?;
    let outputs = outputs
        .iter()
        .enumerate()
        .map(|(k, o)| output(&value, o).map_err(|e| e.located(fields(k))))
        .collect::<Result<Vec<Decimal>>>()?;
    Ok((outputs, diagnostics))
}

/// SPEC-0012 R14, decision 9: the warnings of the evaluation of `base_input`, reported once by
/// the analysis, input pointers under `/base_input`; a pointer into the inner result is null,
/// since the analysis does not return that result (catalogue, FM-W007 and FM-W011). The cells
/// of a table keep their compact errors and report no diagnostics.
pub(crate) fn report_base_warnings(ex: &mut Explain, base: &Diagnostics) {
    for w in &base.warnings {
        let w = w.nested("/base_input", None);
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
        /// Code and message of the inner method's error.
        error: CompactErrorReport,
    },
}

/// R16: an error of the inner method is recorded and the request goes on, except `FM-E012`
/// (a defect in Fairmark), which aborts the request.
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
