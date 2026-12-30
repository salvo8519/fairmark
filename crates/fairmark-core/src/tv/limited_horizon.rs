//! `tv.limited_horizon`: a flow lasting n more periods, then a residual value
//! (SPEC-0006 R5; Italian practice for limited competitive advantage, concessions, licences).

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    check_growth_cap, checked, domain, on, rate_convention, Checked, GrowthCapCheck, NOT_DISCOUNTED,
};
use crate::error::{self, FairmarkError, Result};
use crate::explain::{DefaultApplied, Explain};
use crate::input_checks::{
    check_growth, check_rate, periods_guidance, periods_in_range, periods_message, MAX_PERIODS,
};
use crate::method::Method;
use crate::num::{add, text};
use crate::present_value::{self as shared, CompoundingFactor};
use crate::rates::BuildingBlocks;
use crate::tvm::{annuity_factor, annuity_present_value, AnnuityTiming};

/// Input of `tv.limited_horizon`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LimitedHorizonInput {
    /// First flow after the horizon, at the end of period N + 1, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub flow: Decimal,
    /// Discount rate of the terminal phase, decimal fraction per period, greater than -1.
    pub rate: Decimal,
    /// Number of further periods n during which the flow lasts, from 1 to 10000.
    #[schemars(range(min = 1, max = MAX_PERIODS))]
    pub periods: u32,
    /// Growth of the flow per period, decimal fraction, greater than -1. Default: 0 (constant
    /// flow).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth: Option<Decimal>,
    /// Residual value at the end of period N + n, in currency units. Default: 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub residual_value: Option<Decimal>,
    /// Upper bound for the growth, decimal fraction per period. Default: none, reported as
    /// absent. A growth above the cap is reported, not refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth_cap: Option<Decimal>,
}

/// The growth of the flow when none is given: 0, a constant flow.
const DEFAULT_GROWTH: Decimal = Decimal::ZERO;
/// The residual value at N + n when none is given: 0, nothing is left at the end.
const DEFAULT_RESIDUAL_VALUE: Decimal = Decimal::ZERO;

/// The growth and the residual value not given, below `at` (the root of the terms), reported
/// and not written into the input (issue #604). Shared with `tv.compare`.
pub(crate) fn defaults(
    growth: &Option<Decimal>,
    residual_value: &Option<Decimal>,
    at: &str,
) -> Vec<DefaultApplied> {
    [
        DefaultApplied::decimal_when_absent(
            growth,
            &format!("{at}/growth"),
            DEFAULT_GROWTH,
            "constant flow: the flow does not grow unless a growth is given",
        ),
        DefaultApplied::decimal_when_absent(
            residual_value,
            &format!("{at}/residual_value"),
            DEFAULT_RESIDUAL_VALUE,
            "no residual value: nothing is left at the end of the horizon unless a value is given",
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The terms of `tv.limited_horizon` inside `tv.compare`: the rate and the growth cap are
/// shared.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LimitedHorizonTerms {
    /// First flow, at the end of period N + 1, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub flow: Decimal,
    /// Number of further periods n, from 1 to 10000.
    #[schemars(range(min = 1, max = MAX_PERIODS))]
    pub periods: u32,
    /// Growth of the flow per period, decimal fraction. Default: 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth: Option<Decimal>,
    /// Residual value at N + n, in currency units. Default: 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub residual_value: Option<Decimal>,
}

impl LimitedHorizonTerms {
    pub(crate) fn with(&self, rate: Decimal, growth_cap: Option<Decimal>) -> LimitedHorizonInput {
        LimitedHorizonInput {
            flow: self.flow,
            rate,
            periods: self.periods,
            growth: self.growth,
            residual_value: self.residual_value,
            growth_cap,
        }
    }
}

/// Output of `tv.limited_horizon`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct LimitedHorizonOutput {
    /// Terminal value at N, not discounted to the valuation date, in currency units: the value
    /// of the n flows plus the discounted residual value.
    pub terminal_value: Decimal,
    /// Value at N of the flows of periods N + 1 to N + n, in currency units.
    pub flows_value: Decimal,
    /// Value at N of a first flow of 1 (the annuity factor shared with `tvm.annuity`).
    pub annuity_factor: Decimal,
    /// (1 + r)^−n, the factor that brings the residual value from N + n to N: the present
    /// value of 1, rounded once from the exact power.
    pub discount_factor: Decimal,
    /// Residual value brought to N, in currency units.
    pub residual_value_discounted: Decimal,
    /// Growth compared with the cap; `null` when no cap is given.
    pub growth_cap: Option<GrowthCapCheck>,
}

/// Validates the input; each error names its field. The rate and the growth are checked as
/// the annuity factor of `tvm.annuity` checks them, with the same errors.
pub(crate) fn check(input: &LimitedHorizonInput) -> Checked {
    let (r, n) = (input.rate, input.periods);
    let mut errors = Vec::new();
    // The rule of every number of periods, under the code of a terminal value outside its
    // domain (SPEC-0006 R10).
    if !periods_in_range(n) {
        errors.push(on("periods")(periods_guidance(domain(periods_message(
            "periods", n,
        )))));
    }
    if let Err(e) = check_rate(r, "rate") {
        errors.push(on("rate")(e));
    }
    if let Err(e) = check_growth(input.growth.unwrap_or(DEFAULT_GROWTH), "growth") {
        errors.push(on("growth")(e));
    }
    checked(errors)
}

/// The inputs given that set the size of an output of `tv.limited_horizon`, for the report
/// of a value beyond the decimal range (SPEC-0015 R13): the rate, the growth when given (a
/// default is never named, ADR 0014 G5), the flow for the value of the flows, the residual
/// value when given for the residual value brought to N; the terminal value depends on all of
/// them.
fn size_inputs(input: &LimitedHorizonInput, flows: bool, residual: bool) -> Vec<&'static str> {
    let mut inputs = vec!["/rate"];
    if flows {
        if input.growth.is_some() {
            inputs.push("/growth");
        }
        inputs.push("/flow");
    }
    if residual && input.residual_value.is_some() {
        inputs.push("/residual_value");
    }
    inputs
}

/// TV_N = flow × annuity factor(r, g, n) + RV / (1 + r)^n.
///
/// Every output is one expression of the inputs, computed exactly and rounded once by the
/// shared function (SPEC-0015 R5, R11, R12): the value of the flows is the flow times the
/// exact annuity factor, the residual value is divided by its compounding factor, and the
/// discount factor is the present value of 1 of that factor, the same number as the power
/// inside the annuity factor at growth 0 (R8). An output beyond the decimal range is
/// `FM-E008` at `/periods` naming the inputs that set its size (R13).
pub fn limited_horizon(input: &LimitedHorizonInput) -> Result<(LimitedHorizonOutput, Explain)> {
    check(input).map_err(super::into_error)?;
    let (cf, r, n) = (input.flow, input.rate, input.periods);
    let g = input.growth.unwrap_or(DEFAULT_GROWTH);
    let beyond = |flows: bool, residual: bool| {
        move |e: FairmarkError| match e {
            FairmarkError::Overflow(_) => {
                error::beyond_range("/periods", &size_inputs(input, flows, residual))
            }
            other => other,
        }
    };
    // Rate and growth are validated by the annuity factor shared with `tvm.annuity` (R5:
    // reused). No value at N + n is computed, so long horizons do not leave the range.
    let (factor, factor_steps) =
        annuity_factor(r, g, n, AnnuityTiming::Ordinary).map_err(beyond(true, false))?;
    let mut ex =
        Explain::new("TV_N = CF_{N+1} × [1 − ((1 + g)/(1 + r))^n] / (r − g) + RV / (1 + r)^n");
    ex.convention(NOT_DISCOUNTED);
    ex.convention(format!(
        "flows at the end of periods N + 1 to N + {n} ({n} periods, explicit), then the \
        residual value"
    ));
    // A growth or a residual value not given is reported once, by the shared "default:"
    // convention (issue #604).
    if let Some(g) = input.growth {
        ex.convention(format!("flow grows by {g} per period (given)", g = text(g)));
    }
    let rv = input.residual_value.unwrap_or(DEFAULT_RESIDUAL_VALUE);
    if let Some(rv) = input.residual_value {
        ex.convention(format!(
            "residual value at N + {n}: {rv} (given)",
            rv = text(rv)
        ));
    }
    rate_convention(&mut ex, r);
    ex.steps.extend(factor_steps);
    let flows = annuity_present_value(cf, r, g, n, AnnuityTiming::Ordinary)?
        .ok_or_else(|| error::beyond_range("/periods", &size_inputs(input, true, false)))?;
    shared::step(&mut ex, "Value at N of the flows N + 1 to N + n", &flows);
    let horizon = CompoundingFactor::periodic(r, Decimal::from(n))?;
    let df = shared::discount_factor(&horizon).map_err(beyond(false, false))?;
    shared::step(&mut ex, "Discount factor from N + n to N", &df);
    let rv_n = shared::present_value(rv, &horizon).map_err(beyond(false, true))?;
    shared::step(&mut ex, "Residual value at N", &rv_n);
    let tv = add(flows.value, rv_n.value).map_err(beyond(true, true))?;
    ex.step(
        "Terminal value at N",
        format!(
            "{flows} + {rv_n}",
            flows = text(flows.value),
            rv_n = text(rv_n.value)
        ),
        tv,
    );
    BuildingBlocks {
        exact: true,
        series: false,
    }
    .report(&mut ex);
    let cap = check_growth_cap(&mut ex, "growth", g, input.growth_cap);
    Ok((
        LimitedHorizonOutput {
            terminal_value: tv,
            flows_value: flows.value,
            annuity_factor: factor,
            discount_factor: df.value,
            residual_value_discounted: rv_n.value,
            growth_cap: cap,
        },
        ex,
    ))
}

/// `tv.limited_horizon`: see the methodology page.
pub struct LimitedHorizon;

impl Method for LimitedHorizon {
    const ID: &'static str = "tv.limited_horizon";
    const TITLE: &'static str = "Terminal value, finite horizon";
    const DESCRIPTION: &'static str =
        "Terminal value at the horizon N of a flow lasting n more periods, constant or growing, \
        plus a residual value at N + n (Italian practice); reuses the annuity factor of \
        tvm.annuity.";
    // Version 3 (SPEC-0015 R5, R8, R11 to R13): every output is one expression rounded once
    // by the shared function; the residual value is divided by its compounding factor.
    const VERSION: &'static str = "3";
    type Input = LimitedHorizonInput;
    type Output = LimitedHorizonOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check(input).map_err(super::into_error)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        limited_horizon(input)
    }

    /// The growth and the residual value not given: reported, not written into the input
    /// (issue #604).
    fn apply_defaults(input: &mut Self::Input) -> Vec<DefaultApplied> {
        defaults(&input.growth, &input.residual_value, "")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tv::d;

    fn input(r: &str, n: u32) -> LimitedHorizonInput {
        LimitedHorizonInput {
            flow: d("100"),
            rate: d(r),
            periods: n,
            growth: None,
            residual_value: None,
            growth_cap: None,
        }
    }

    /// AC5: with n large the finite horizon converges to the perpetuity, up to n = 10,000.
    #[test]
    fn ac5_long_horizon_converges_to_the_perpetuity() {
        for r in ["0.06", "0.1", "0.13"] {
            let (out, _) = limited_horizon(&input(r, 10000)).unwrap();
            let gap = (d("100") / d(r) - out.terminal_value).abs();
            assert!(gap <= d("0.0000000000000000000001"), "r = {r}: {gap}");
        }
    }

    #[test]
    fn residual_value_is_discounted_over_n_periods() {
        let mut i = input("0.1", 2);
        i.residual_value = Some(d("121"));
        let (out, _) = limited_horizon(&i).unwrap();
        assert_eq!(out.residual_value_discounted, d("100"));
    }

    /// One error code for the whole range of n.
    #[test]
    fn periods_outside_one_to_ten_thousand_are_refused() {
        for n in [0, 10001, u32::MAX] {
            assert_eq!(
                limited_horizon(&input("0.1", n)).unwrap_err().code(),
                "FM-E018"
            );
        }
    }
}
