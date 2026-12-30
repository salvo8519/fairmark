//! `analysis.goal_seek`: the value of one input that makes one output equal a target
//! (SPEC-0008 R10 to R14).

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{
    base_value, check_output, check_variable, checked, output, report_warnings, sorted, BaseInput,
    Inner, InnerMethod, Written,
};
use crate::diagnostics::Diagnostics;
use crate::error::{FairmarkError, Found, Result};
use crate::explain::{DefaultApplied, Explain};
use crate::method::Method;
use crate::num::{sub, text};
use crate::solver::{brent, Point};

/// Where the inner value is in the result, the root of the pointers of the solved evaluation.
const INNER_VALUE: &str = "/value/inner_value";

/// Default absolute tolerance on the output.
pub const DEFAULT_TOLERANCE: &str = "0.000000001";
/// Default and largest number of iterations after the two bracket ends.
pub const DEFAULT_MAX_ITERATIONS: u32 = 100;
pub const MAX_ITERATIONS_LIMIT: u32 = 1_000;

fn default_tolerance() -> Decimal {
    DEFAULT_TOLERANCE.parse().expect("valid constant")
}

/// The default tolerance, for the schema: [`DEFAULT_TOLERANCE`].
fn schema_tolerance() -> Option<Decimal> {
    Some(default_tolerance())
}

/// The default number of iterations, for the schema: [`DEFAULT_MAX_ITERATIONS`].
fn schema_max_iterations() -> Option<u32> {
    Some(DEFAULT_MAX_ITERATIONS)
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GoalSeekInput {
    /// Id of the method to evaluate, for example `dcf.fcff`. Analysis methods are not accepted.
    pub method: String,
    /// Input of that method, complete, including the variable at any starting value.
    pub base_input: BaseInput,
    /// RFC 6901 JSON Pointer to the decimal input to solve for, for example `/discount_rate`.
    /// An error or a warning of the method at this input names the bracket field that gave the
    /// value evaluated: `/bracket/0` or `/bracket/1` at an end, `/bracket` at a point inside.
    #[serde(rename = "variable_pointer")]
    pub variable: String,
    /// RFC 6901 JSON Pointer to the decimal output of the method, in its `value`, for example
    /// `/enterprise_value`.
    #[serde(rename = "output_pointer")]
    pub output: String,
    /// Value the output must reach, in the output's units.
    pub target: Decimal,
    /// `[low, high]`, low < high: the variable is searched in this interval, and the output
    /// minus the target must change sign between its ends (or meet the tolerance at one end).
    /// An error or a warning of the method at the variable points here: at `/bracket/0` or
    /// `/bracket/1` when the value evaluated is that end, at `/bracket` otherwise.
    pub bracket: [Decimal; 2],
    /// Absolute tolerance on the output, in the output's units, greater than 0. Default:
    /// 0.000000001.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Decimal", default = "schema_tolerance")]
    pub tolerance: Option<Decimal>,
    /// Largest number of evaluations after the two bracket ends, from 1 to 1000. Default: 100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "u32", default = "schema_max_iterations")]
    pub max_iterations: Option<u32>,
}

impl GoalSeekInput {
    /// The tolerance, given or [`DEFAULT_TOLERANCE`].
    fn tolerance(&self) -> Decimal {
        self.tolerance.unwrap_or_else(default_tolerance)
    }

    /// The largest number of iterations, given or [`DEFAULT_MAX_ITERATIONS`].
    fn max_iterations(&self) -> u32 {
        self.max_iterations.unwrap_or(DEFAULT_MAX_ITERATIONS)
    }
}

/// Output of `analysis.goal_seek`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct GoalSeekOutput {
    /// The method evaluated, at the version run.
    pub inner_method: InnerMethod,
    /// Value of the variable at which the output meets the target, in the variable's units.
    pub solution: Decimal,
    /// Output of the method at the solution, in the output's units.
    pub achieved: Decimal,
    /// `achieved − target`; its absolute value is at most the tolerance.
    pub residual: Decimal,
    /// Evaluations after the two bracket ends.
    pub iterations: u32,
    /// Tolerance applied, in the output's units.
    pub tolerance: Decimal,
    /// Input of the inner method at the solution, every decimal written as a decimal string
    /// (the variable included), whether the base input wrote it as a JSON number or a string.
    /// Running the inner method on it reproduces `inner_value` and its full explain. Its schema
    /// is the input schema of the method whose id is at `/inner_method/id`, relative to
    /// this object (`x-fairmark-input-of`).
    #[schemars(extend("x-fairmark-input-of" = "/inner_method/id"))]
    pub solved_input: Value,
    /// `value` of the inner method's result at the solution. Its schema is the output schema
    /// of the method whose id is at `/inner_method/id`, relative to this object
    /// (`x-fairmark-output-of`).
    #[schemars(extend("x-fairmark-output-of" = "/inner_method/id"))]
    pub inner_value: Value,
}

/// R24: the variable at the point `x` the search evaluates, with the field of the request that
/// gives it: `/bracket/0` at the low end, `/bracket/1` at the high end, `/bracket` at a point
/// inside, which the bracket as a whole decides.
fn at_point(input: &GoalSeekInput, x: Decimal) -> Written {
    let [low, high] = input.bracket;
    let field = if x == low {
        "/bracket/0"
    } else if x == high {
        "/bracket/1"
    } else {
        "/bracket"
    };
    Written::NONE.and(&input.variable, field, x)
}

/// Every check of the request and of its base input, before any evaluation (ADR 0014 G5):
/// the inner method, ready to evaluate, when nothing is refused.
fn check(input: &GoalSeekInput) -> Result<Inner> {
    // Every input error of the request and of its base input is reported (ADR 0014 G5).
    let mut found = Found::new();
    let inner = found.take(Inner::new(&input.method));
    let [low, high] = input.bracket;
    if low >= high {
        found.push(
            FairmarkError::InvalidInput(format!(
                "bracket low ({low}) must be lower than high ({high})",
                low = text(low),
                high = text(high)
            ))
            .at("/bracket", crate::error::Reason::Range),
        );
    }
    if input.tolerance() <= Decimal::ZERO {
        found.push(
            FairmarkError::InvalidInput(format!(
                "tolerance must be greater than 0 (got {})",
                text(input.tolerance())
            ))
            .at("/tolerance", crate::error::Reason::Range),
        );
    }
    if !(1..=MAX_ITERATIONS_LIMIT).contains(&input.max_iterations()) {
        found.push(
            FairmarkError::InvalidInput(format!(
                "max_iterations must be between 1 and {MAX_ITERATIONS_LIMIT} (got {})",
                input.max_iterations()
            ))
            .at("/max_iterations", crate::error::Reason::Range)
            .expected([format!("a whole number from 1 to {MAX_ITERATIONS_LIMIT}")])
            .fix(format!(
                "give a whole number from 1 to {MAX_ITERATIONS_LIMIT}"
            )),
        );
    }
    let base = base_value(&input.base_input);
    let variable = check_variable(
        inner.as_ref(),
        &base,
        &input.variable,
        "/variable_pointer",
        &mut found,
    );
    found.check(check_output(&input.output, "/output_pointer"));
    let needed = 2 + u64::from(input.max_iterations());
    match (&inner, variable) {
        // The base input as the search first evaluates it: with the variable at the low end.
        (Some(inner), Some(true)) => {
            let first = at_point(input, low);
            if let Ok(evaluated) = first.input(&base) {
                inner.check_input(&evaluated, &first, needed, &mut found);
            }
        }
        // The base input refuses the value the variable names: it is reported as given.
        (Some(inner), Some(false)) => {
            inner.check_input(&base, &Written::NONE, needed, &mut found);
        }
        _ => {}
    }
    checked(found, inner)
}

pub fn goal_seek(input: &GoalSeekInput) -> Result<(GoalSeekOutput, Explain)> {
    let mut inner = check(input)?;
    let base = base_value(&input.base_input);
    let [low, high] = input.bracket;
    // R5: the most evaluations this request can need, checked before the first one.
    inner.reserve(2 + u64::from(input.max_iterations()), &base)?;

    // One entry per evaluation, in the order of the solver's trace: (output, inner value).
    let mut values: Vec<(Decimal, Value)> = Vec::new();
    // The diagnostics of the last evaluation, the solved one (SPEC-0012 R14), and the value it
    // wrote (SPEC-0008 R24, R28).
    let mut solved = (Diagnostics::default(), Written::NONE);
    let root = brent(
        |x| {
            let written = at_point(input, x);
            let candidate = written
                .input(&base)
                .map_err(|e| e.located("/variable_pointer"))?;
            let (value, diagnostics) = inner.evaluate_reported(&candidate, &written)?;
            let y = output(&value, &input.output).map_err(|e| e.located("/output_pointer"))?;
            values.push((y, value));
            solved = (diagnostics, written);
            sub(y, input.target)
        },
        low,
        high,
        input.tolerance(),
        input.max_iterations(),
    )?;

    if values.len() != root.trace.len() {
        return Err(FairmarkError::Internal(
            "goal seek trace and evaluations differ",
        ));
    }
    let solved_input = at_point(input, root.x)
        .input(&base)
        .map_err(|e| e.located("/variable_pointer"))?;
    // Keys sorted, so the result does not depend on the order in which the caller wrote them;
    // every decimal a decimal string, as in every output (audit N5 of SPEC-0014).
    let solved_input = match crate::registry::internal_schema(&input.method) {
        Some(schema) => crate::reading::decimals_as_strings(&schema, &sorted(&solved_input)),
        None => sorted(&solved_input),
    };
    let outputs: Vec<Decimal> = values.iter().map(|(y, _)| *y).collect();
    let (achieved, inner_value) = values
        .pop()
        .ok_or(FairmarkError::Internal("goal seek has no evaluation"))?;

    let mut ex =
        Explain::new("find x in [low, high] such that output(x) − target = 0 (Brent's method)");
    for (i, (Point { x, fx, kind }, y)) in root.trace.iter().zip(&outputs).enumerate() {
        ex.step(
            format!("Evaluation {} ({})", i + 1, kind.label()),
            format!(
                "{} = {x} → {} = {y}; {y} − {} = {fx}",
                input.variable,
                input.output,
                text(input.target),
                x = text(x),
                y = text(y),
                fx = text(fx)
            ),
            *x,
        );
    }
    ex.step(
        "Solution",
        format!(
            "{} = {}; {} = {achieved}; residual {} within tolerance {}",
            input.variable,
            text(root.x),
            input.output,
            text(root.fx),
            text(input.tolerance()),
            achieved = text(achieved)
        ),
        root.x,
    );
    ex.convention(format!(
        "inner method {} version {}, evaluated through the registry",
        inner.id(),
        inner.info().version
    ));
    inner.warn_if_preview(&mut ex);
    // SPEC-0012 R14, decision 9: the diagnostics of the solved evaluation, reported once, input
    // pointers under `/base_input`, result pointers under `/value/inner_value`. The solved
    // evaluation wrote the variable: an input pointer at the variable is located at the bracket
    // field that gave it (SPEC-0008 R24, R28), never at `/base_input/<variable>`, whose value
    // goal seek does not use.
    let (solved, written) = solved;
    report_warnings(&mut ex, &inner, &solved, &written, Some(INNER_VALUE));
    let locate = |p: &str| written.locate(p);
    ex.not_computed(
        solved
            .not_computed
            .iter()
            .map(|e| e.nested(&locate, INNER_VALUE)),
    );
    ex.checks(solved.checks.iter().map(|c| c.nested(&locate, INNER_VALUE)));
    ex.convention(
        "root finding: Brent's method (inverse quadratic interpolation, secant, bisection)",
    );
    ex.convention(format!(
        "bracket [{low}, {high}] given by the caller; no automatic search",
        low = text(low),
        high = text(high)
    ));
    ex.convention("evaluation order: low end, high end, then one evaluation per iteration");
    ex.convention("if the output meets the tolerance at both bracket ends, low is returned");
    ex.convention(
        "with several solutions in the bracket, one is returned, determined by the iteration \
        path; narrow the bracket to select another",
    );
    ex.convention(format!(
        "stop when |output − target| ≤ {} (absolute, in output units){}",
        text(input.tolerance()),
        if input.tolerance() == default_tolerance() {
            ", the default"
        } else {
            ""
        }
    ));
    ex.convention(format!(
        "at most {} iterations after the two bracket ends{}",
        input.max_iterations(),
        if input.max_iterations() == DEFAULT_MAX_ITERATIONS {
            ", the default"
        } else {
            ""
        }
    ));
    ex.convention("minimum step on the variable 10^-24 × max(1, |x|) at the current point x");
    ex.convention("the variable is written into the inner input as a decimal string");
    ex.convention(format!(
        "{} evaluations of the inner method",
        inner.evaluations()
    ));

    Ok((
        GoalSeekOutput {
            inner_method: inner.info(),
            solution: root.x,
            achieved,
            residual: root.fx,
            iterations: root.iterations,
            tolerance: input.tolerance(),
            solved_input,
            inner_value,
        },
        ex,
    ))
}

// ---- method registrations

/// `analysis.goal_seek`.
pub struct GoalSeek;

impl Method for GoalSeek {
    const ID: &'static str = "analysis.goal_seek";
    const TITLE: &'static str = "Goal seek";
    const DESCRIPTION: &'static str =
        "Value of one decimal input of any method at which one of its outputs equals a target, \
        found with Brent's method in an explicit bracket; every evaluation is reported.";
    const VERSION: &'static str = "4";
    type Input = GoalSeekInput;
    type Output = GoalSeekOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check(input).map(|_| ())
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        goal_seek(input)
    }

    /// The tolerance and the largest number of iterations not given, filled in with their
    /// documented defaults (issue #604): the schema states them with the `default` keyword, so
    /// the canonical input, and `meta.input_hash`, held them already.
    fn apply_defaults(input: &mut Self::Input) -> Vec<DefaultApplied> {
        let mut defaults = Vec::new();
        if input.tolerance.is_none() {
            input.tolerance = schema_tolerance();
            defaults.push(DefaultApplied::new(
                "/tolerance",
                serde_json::json!(DEFAULT_TOLERANCE),
                "the documented absolute tolerance of the goal seek, in the output's units (SPEC-0008)",
            ));
        }
        if input.max_iterations.is_none() {
            input.max_iterations = schema_max_iterations();
            defaults.push(DefaultApplied::new(
                "/max_iterations",
                serde_json::json!(DEFAULT_MAX_ITERATIONS),
                "the documented iteration cap of the goal seek, after the two bracket ends (SPEC-0008)",
            ));
        }
        defaults
    }

    fn evaluated_method(input: &Self::Input) -> Option<&str> {
        Some(&input.method)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    fn run(input: Value) -> crate::Result<Value> {
        crate::run("analysis.goal_seek", &input.to_string())
    }

    fn npv_request() -> Value {
        json!({
            "method": "tvm.npv",
            "base_input": {"rate": "0.05", "cash_flows": [-1000, 300, 400, 500]},
            "variable_pointer": "/rate", "output_pointer": "/npv", "target": "0", "bracket": ["0", "1"]
        })
    }

    fn code(input: Value) -> &'static str {
        run(input).unwrap_err().code()
    }

    #[test]
    fn invalid_parameters_are_e001() {
        let mut r = npv_request();
        r["bracket"] = json!(["1", "1"]);
        assert_eq!(code(r), "FM-E001");
        let mut r = npv_request();
        r["tolerance"] = json!("0");
        assert_eq!(code(r), "FM-E001");
        for n in [0, 1001] {
            let mut r = npv_request();
            r["max_iterations"] = json!(n);
            assert_eq!(code(r), "FM-E001");
        }
        let mut r = npv_request();
        r["unknown"] = json!(1);
        assert_eq!(code(r), "FM-E001");
    }

    #[test]
    fn unknown_inner_method_is_e007_and_wrong_pointers_e015() {
        let mut r = npv_request();
        r["method"] = json!("x.y");
        assert_eq!(code(r), "FM-E007");
        for (field, pointer) in [
            ("variable_pointer", "/missing"),
            ("variable_pointer", "rate"),
            ("output_pointer", "/present_values"),
        ] {
            let mut r = npv_request();
            r[field] = json!(pointer);
            assert_eq!(code(r), "FM-E015", "{field} {pointer}");
        }
    }

    #[test]
    fn errors_of_the_inner_method_keep_their_code() {
        // A bracket end at rate -1 is outside the domain of tvm.npv.
        let mut r = npv_request();
        r["bracket"] = json!(["-1", "1"]);
        assert_eq!(code(r), "FM-E003");
        // A base input the inner method rejects.
        let mut r = npv_request();
        r["base_input"]["extra"] = json!(1);
        assert_eq!(code(r), "FM-E001");
    }

    #[test]
    fn key_order_and_number_spelling_do_not_change_the_result() {
        let a = run(npv_request()).unwrap();
        let reordered = json!({
            "bracket": ["0", "1"], "target": "0", "output_pointer": "/npv", "variable_pointer": "/rate",
            "base_input": {"cash_flows": [-1000, 300, 400, 500], "rate": "0.05"},
            "method": "tvm.npv"
        });
        let b = run(reordered).unwrap();
        assert_eq!(
            a["value"].to_string(),
            b["value"].to_string(),
            "byte-identical value"
        );
        assert_eq!(a["meta"]["input_hash"], b["meta"]["input_hash"]);
        let mut numeric = npv_request();
        numeric["base_input"]["rate"] = serde_json::from_str("0.05").unwrap();
        assert_eq!(run(numeric).unwrap()["value"], a["value"]);
        assert_eq!(run(npv_request()).unwrap().to_string(), a.to_string());
    }

    #[test]
    fn the_result_names_the_inner_method_and_reproduces() {
        let out = run(npv_request()).unwrap();
        let v = &out["value"];
        let info = crate::method("tvm.npv").unwrap();
        assert_eq!(
            v["inner_method"],
            json!({"id": info.id, "version": info.version})
        );
        let again = crate::run("tvm.npv", &v["solved_input"].to_string()).unwrap();
        assert_eq!(again["value"], v["inner_value"]);
        assert!(v["solved_input"]["rate"].is_string());
        let steps = out["explain"]["steps"].as_array().unwrap().len() as u64;
        assert_eq!(steps, 2 + v["iterations"].as_u64().unwrap() + 1);
    }

    /// Audit N5 of SPEC-0014: every decimal of `solved_input` is a decimal string, as every
    /// other decimal of an output, whether the base input wrote it as a JSON number or a string;
    /// the two spellings give the same result.
    #[test]
    fn every_decimal_of_the_solved_input_is_a_string() {
        let numbers = run(npv_request()).unwrap();
        let solved = &numbers["value"]["solved_input"];
        assert_eq!(solved["cash_flows"], json!(["-1000", "300", "400", "500"]));
        assert!(solved["rate"].is_string());
        let mut strings = npv_request();
        strings["base_input"]["cash_flows"] = json!(["-1000", "300", "400", "500"]);
        assert_eq!(run(strings).unwrap()["value"], numbers["value"]);
    }

    /// SPEC-0008 R24, review S2: the high end of the bracket refused is located at `/bracket/1`,
    /// with the code and reason of a direct run of the method at that value, its `expected` in
    /// words, and the rate it must stay below under `/base_input`.
    #[test]
    fn a_refused_high_end_is_located_at_bracket_1() {
        let base = json!({
            "stages": [{"periods": 2, "projection": "given", "flows": ["100", "110"]}],
            "cash_flow_terms": "nominal", "discount_rate_terms": "nominal", "wacc": "0.09",
            "timing": "end_of_period",
            "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}},
            "net_financial_position": {"gross_debt": "0", "cash": "0"}
        });
        let request = json!({
            "method": "dcf.fcff", "base_input": base,
            "variable_pointer": "/terminal/tv.gordon/growth",
            "output_pointer": "/enterprise_value", "target": "1500", "bracket": ["0", "0.12"]
        });
        let report = |id: &str, input: &Value| {
            serde_json::to_value(crate::run(id, &input.to_string()).unwrap_err().to_report())
                .unwrap()
        };
        let got = report("analysis.goal_seek", &request);
        let mut evaluated = base.clone();
        evaluated["terminal"]["tv.gordon"]["growth"] = json!("0.12");
        let direct = report("dcf.fcff", &evaluated);
        for field in ["code", "reason"] {
            assert_eq!(got[field], direct[field], "{field}");
        }
        // The direct call quotes the rate by its pointer, which resolves there; inside the
        // analysis it is written in words (SPEC-0008 R26, maintainer decision of 2026-12-23).
        assert_eq!(direct["expected"], json!(["a growth lower than `/wacc`"]));
        assert_eq!(got["code"], "FM-E004");
        assert_eq!(got["pointer"], "/bracket/1");
        assert_eq!(got["pointers"], json!(["/bracket/1", "/base_input/wacc"]));
        assert_eq!(
            got["expected"],
            json!(["a growth lower than the discount rate"])
        );
        assert!(got["message"]
            .as_str()
            .unwrap()
            .starts_with("dcf.fcff on base_input with /terminal/tv.gordon/growth = 0.12: "));
    }

    /// AC5 with the tolerance of AC1: two bracket ends, one labelled step per iteration, then
    /// the solution.
    #[test]
    fn explain_lists_every_evaluation_with_its_step_type() {
        let mut r = npv_request();
        r["tolerance"] = json!("0.000000000000000001");
        let out = run(r).unwrap();
        let steps = out["explain"]["steps"].as_array().unwrap();
        let iterations = out["value"]["iterations"].as_u64().unwrap() as usize;
        assert_eq!(steps.len(), 2 + iterations + 1);
        let label = |i: usize| steps[i]["label"].as_str().unwrap().to_owned();
        assert!(label(0).ends_with("(bracket end)") && label(1).ends_with("(bracket end)"));
        for i in 2..2 + iterations {
            let l = label(i);
            assert!(
                [
                    "(bisection)",
                    "(secant)",
                    "(inverse quadratic interpolation)"
                ]
                .iter()
                .any(|k| l.ends_with(k)),
                "{l}"
            );
        }
        assert_eq!(label(2 + iterations), "Solution");
    }
}
