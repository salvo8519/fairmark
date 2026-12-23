//! `analysis.tornado`: which inputs move one output of any method the most, each varied alone
//! between a low and a high value, ranked by swing (SPEC-0008 R20, R21).

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    base_case, base_value, check_output, check_variable, checked, output, report_base_warnings,
    unique, BaseInput, Inner, InnerMethod, Written,
};
use crate::error::{FairmarkError, Found, Result};
use crate::explain::Explain;
use crate::input_checks::check_not_empty;
use crate::method::Method;
use crate::num::{sub, text};

/// One input to vary, with its low and high values.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TornadoVariable {
    /// RFC 6901 JSON Pointer to a decimal input of the inner method, for example
    /// `/discount_rate`. Variables do not repeat.
    #[serde(rename = "variable_pointer")]
    pub variable: String,
    /// Low value of the input, in its units; lower than `high`. An error of the method at the
    /// input set to this value points here (`/variables/k/low`).
    pub low: Decimal,
    /// High value of the input, in its units. An error of the method at the input set to this
    /// value points here (`/variables/k/high`).
    pub high: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TornadoInput {
    /// Id of the method to evaluate, for example `dcf.fcff`. Analysis methods are not accepted.
    pub method: String,
    /// Input of that method, complete: the base case. Each variable is changed alone, the
    /// others keep their base values.
    pub base_input: BaseInput,
    /// RFC 6901 JSON Pointer to the decimal output to rank, in the `value` of the inner
    /// result, for example `/equity_value`.
    #[serde(rename = "output_pointer")]
    pub output: String,
    /// The inputs to vary; at least one.
    pub variables: Vec<TornadoVariable>,
}

/// One bar of the tornado.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct TornadoBar {
    /// RFC 6901 JSON Pointer to the input varied, in the base input.
    #[serde(rename = "variable_pointer")]
    pub variable: String,
    /// Low value of the input.
    pub low: Decimal,
    /// High value of the input.
    pub high: Decimal,
    /// The output with the input at `low`, in the output's units.
    pub output_low: Decimal,
    /// The output with the input at `high`, in the output's units.
    pub output_high: Decimal,
    /// `output_high − output_low`: negative when the output falls as the input rises.
    pub swing: Decimal,
    /// `|swing|`, the length of the bar and the ranking key.
    pub abs_swing: Decimal,
}

/// Output of `analysis.tornado`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct TornadoOutput {
    /// The method evaluated, at the version run.
    pub inner_method: InnerMethod,
    /// RFC 6901 JSON Pointer to the output ranked, in the `value` of the inner result.
    #[serde(rename = "output_pointer")]
    pub output: String,
    /// The output for `base_input` unchanged, in the output's units.
    pub base: Decimal,
    /// The bars by decreasing `abs_swing`; equal swings keep the order of `variables`.
    pub ranking: Vec<TornadoBar>,
}

/// Every check of the request and of its base input, before any evaluation (ADR 0014 G5):
/// the inner method, ready to evaluate, when nothing is refused.
fn check(input: &TornadoInput) -> Result<Inner> {
    // Every input error of the request and of its base input is reported (ADR 0014 G5).
    let mut found = Found::new();
    let inner = found.take(Inner::new(&input.method));
    let base = base_value(&input.base_input);
    found.check(check_not_empty(
        input.variables.is_empty(),
        "/variables",
        "variable",
    ));
    found.check(unique(
        "variable",
        input.variables.iter().map(|v| v.variable.as_str()),
        |k| format!("/variables/{k}/variable_pointer"),
    ));
    for (k, v) in input.variables.iter().enumerate() {
        let at = format!("/variables/{k}/variable_pointer");
        check_variable(inner.as_ref(), &base, &v.variable, &at, &mut found);
        if v.low >= v.high {
            found.push(
                FairmarkError::InvalidInput(format!(
                    "{}: low ({}) must be lower than high ({})",
                    v.variable,
                    text(v.low),
                    text(v.high)
                ))
                .at(format!("/variables/{k}/low"), crate::error::Reason::Range)
                .between([
                    format!("/variables/{k}/low"),
                    format!("/variables/{k}/high"),
                ]),
            );
        }
    }
    found.check(check_output(&input.output, "/output_pointer"));
    if let Some(inner) = &inner {
        inner.check_input(
            &base,
            &Written::NONE,
            2 * input.variables.len() as u64 + 1,
            &mut found,
        );
    }
    checked(found, inner)
}

pub fn tornado(input: &TornadoInput) -> Result<(TornadoOutput, Explain)> {
    let mut inner = check(input)?;
    let base = base_value(&input.base_input);
    inner.reserve(2 * input.variables.len() as u64 + 1, &base)?;

    let (base_outputs, base_diagnostics) =
        base_case(&mut inner, &base, &[input.output.as_str()], |_| {
            "/output_pointer".to_owned()
        })?;
    let base_output = base_outputs[0];
    let mut ex = Explain::new(
        "swing = output(variable at high) − output(variable at low), other inputs at base; \
        bars ranked by |swing|",
    );
    ex.step(
        "Base case",
        format!("{} with base_input unchanged", input.output),
        base_output,
    );

    let mut bars = Vec::with_capacity(input.variables.len());
    for (k, v) in input.variables.iter().enumerate() {
        // R21: a failed evaluation leaves the ranking undefined, so its error is returned.
        let mut at = |side: &str, x: Decimal| -> Result<Decimal> {
            // R24: the variable at this value, given by its low or high field.
            let written = Written::NONE.and(&v.variable, format!("/variables/{k}/{side}"), x);
            let value = inner.evaluate(&written.input(&base)?, &written)?;
            output(&value, &input.output).map_err(|e| e.located("/output_pointer"))
        };
        let output_low = at("low", v.low)?;
        let output_high = at("high", v.high)?;
        let swing = sub(output_high, output_low)?;
        ex.step(
            format!("{} at low", v.variable),
            format!(
                "{} = {} → {} = {output_low}",
                v.variable,
                text(v.low),
                input.output,
                output_low = text(output_low)
            ),
            output_low,
        );
        ex.step(
            format!("{} at high", v.variable),
            format!(
                "{} = {} → {} = {output_high}",
                v.variable,
                text(v.high),
                input.output,
                output_high = text(output_high)
            ),
            output_high,
        );
        ex.step(
            format!("Swing of {}", v.variable),
            format!(
                "{output_high} − {output_low} = {swing}; |swing| = {}",
                text(swing.abs()),
                output_high = text(output_high),
                output_low = text(output_low),
                swing = text(swing)
            ),
            swing,
        );
        bars.push(TornadoBar {
            variable: v.variable.clone(),
            low: v.low,
            high: v.high,
            output_low,
            output_high,
            swing,
            abs_swing: swing.abs(),
        });
    }
    // Stable sort: equal swings keep the declaration order (R20).
    bars.sort_by_key(|bar| std::cmp::Reverse(bar.abs_swing));

    ex.convention(format!(
        "inner method {} version {}, evaluated through the registry",
        inner.id(),
        inner.info().version
    ));
    inner.warn_if_preview(&mut ex);
    report_base_warnings(&mut ex, &inner, &base_diagnostics);
    ex.convention(format!("the bars measure {}", input.output));
    ex.convention("each variable is varied alone; the other inputs keep their base values");
    ex.convention("low and high values are given explicitly; no percentage shocks");
    ex.convention(
        "evaluation order: base case, then each variable in the order given, low before high",
    );
    ex.convention("ranking by |swing|, largest first; equal swings keep the order given");
    ex.convention(
        "any evaluation the inner method refuses ends the request with its error: a ranking \
        with a missing bar is not defined",
    );
    ex.convention("the variables are written into the inner input as decimal strings");
    ex.convention(format!(
        "{} evaluations of the inner method",
        inner.evaluations()
    ));

    Ok((
        TornadoOutput {
            inner_method: inner.info(),
            output: input.output.clone(),
            base: base_output,
            ranking: bars,
        },
        ex,
    ))
}

// ---- method registrations

/// `analysis.tornado`.
pub struct Tornado;

impl Method for Tornado {
    const ID: &'static str = "analysis.tornado";
    const TITLE: &'static str = "Tornado";
    const DESCRIPTION: &'static str =
        "Which inputs move one output of any method the most: each input varied alone between \
        explicit low and high values, ranked by the absolute swing of the output.";
    const VERSION: &'static str = "4";
    type Input = TornadoInput;
    type Output = TornadoOutput;

    fn validate(input: &Self::Input, _defaults: &[crate::explain::DefaultApplied]) -> Result<()> {
        check(input).map(|_| ())
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        tornado(input)
    }

    fn evaluated_method(input: &Self::Input) -> Option<&str> {
        Some(&input.method)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    fn run(input: &Value) -> crate::Result<Value> {
        crate::run("analysis.tornado", &input.to_string())
    }

    fn request() -> Value {
        json!({
            "method": "dcf.fcff",
            "base_input": {"stages": [{"periods": 2, "projection": "given", "flows": [100, 110]}],
                           "cash_flow_terms": "nominal", "discount_rate_terms": "nominal",
                           "wacc": "0.09", "timing": "end_of_period",
                           "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}},
                           "net_financial_position": {"gross_debt": 50, "cash": 0}},
            "output_pointer": "/equity_value",
            "variables": [
                {"variable_pointer": "/net_financial_position/gross_debt", "low": "40", "high": "60"},
                {"variable_pointer": "/wacc", "low": "0.08", "high": "0.10"}
            ]
        })
    }

    #[test]
    fn ranked_by_absolute_swing_with_signed_swing_kept() {
        let v = run(&request()).unwrap()["value"].clone();
        assert_eq!(v["ranking"][0]["variable_pointer"], "/wacc");
        assert_eq!(
            v["ranking"][1]["variable_pointer"],
            "/net_financial_position/gross_debt"
        );
        let dec = |x: &Value| {
            x.as_str()
                .unwrap()
                .parse::<rust_decimal::Decimal>()
                .unwrap()
        };
        assert_eq!(
            dec(&v["ranking"][1]["swing"]),
            rust_decimal::Decimal::from(-20)
        );
        assert_eq!(
            dec(&v["ranking"][1]["abs_swing"]),
            rust_decimal::Decimal::from(20)
        );
    }

    /// R9, AC18: a base case the inner method refuses returns its error with its code (located
    /// and scoped by SPEC-0008 R24, R26).
    #[test]
    fn a_failing_base_case_returns_its_error() {
        let mut r = request();
        r["base_input"]["terminal"]["tv.gordon"]["growth"] = json!("0.3");
        assert_eq!(run(&r).unwrap_err().code(), "FM-E004");
    }

    /// R5 at the bound, in the validation alone (mutation run of #532): `n` variables need
    /// `2n + 1` evaluations (low and high of each, and the base case). On a `tvm.npv` input of
    /// 1000 values (the object, `rate`, the array and 997 flows), 500 variables need
    /// 1001 × 1000 = 1,001,000 units of work, over 1,000,000: `FM-E016` before any evaluation;
    /// on an input of 999 values they need 999,999 and are accepted.
    #[test]
    fn the_validation_counts_both_shocks_and_the_base_case() {
        let request = |flows: usize| {
            json!({
                "method": "tvm.npv", "base_input": {"rate": "0.05", "cash_flows": vec!["1"; flows]},
                "output_pointer": "/npv",
                "variables": (0..500).map(|k| json!({"variable_pointer": format!("/cash_flows/{k}"),
                    "low": "0", "high": "2"})).collect::<Vec<_>>()
            })
        };
        let validate =
            |flows: usize| crate::registry::validate("analysis.tornado", &request(flows));
        assert_eq!(validate(997).unwrap_err().code(), "FM-E016");
        validate(996).unwrap();
    }

    #[test]
    fn invalid_requests_and_failed_evaluations_are_errors() {
        for (path, value, code) in [
            (
                "/variables/1/variable_pointer",
                json!("/net_financial_position/gross_debt"),
                "FM-E001",
            ),
            ("/variables/0/low", json!("60"), "FM-E001"),
            ("/variables", json!([]), "FM-E001"),
            ("/variables/0/variable_pointer", json!("/timing"), "FM-E015"),
            ("/method", json!("analysis.goal_seek"), "FM-E017"),
            // R21: growth above the rate at the high end: the ranking is not defined.
            (
                "/variables/1",
                json!({"variable_pointer": "/terminal/tv.gordon/growth", "low": "0.01",
                                    "high": "0.2"}),
                "FM-E004",
            ),
        ] {
            let mut r = request();
            *r.pointer_mut(path).unwrap() = value;
            assert_eq!(run(&r).unwrap_err().code(), code, "{path}");
        }
    }
}
