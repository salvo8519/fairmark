//! Capital budgeting indicators (SPEC-0016): payback and discounted payback, profitability
//! index and equivalent annual annuity of a periodic series, the first flow at t = 0, and the
//! XMIRR of dated flows.
//!
//! Every present value is that of `tvm.npv` ([`super::discount_series`], the shared present
//! value function), the annuity factor that of `tvm.annuity` ([`super::annuity_factor`]), the
//! discounted and compounded dated flows those of the shared function at the exact year
//! fraction of the day count, the flows of one instant netted by the netting of `tvm.xirr`
//! ([`super::net_by_instant`]), the growth of the XMIRR the quotient of the sums before their
//! rounding and its root that of `tvm.mirr` ([`super::modified_rate`]); this module adds only
//! exact sums rounded once (the NPV of the values shown, R42; the sums of the exact values of
//! R38), differences and quotients of the values it shows, each rounded once, and the
//! cumulative values of the payback, each the exact cumulative value rounded once
//! ([`ExactCumulative`], R20, R25).

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    annuity_factor, at_least_two_flows, dated_divisor, discount_series_named, level_factor_steps,
    modified_rate, net_by_instant, netted_sign_change, require_sign_change, sum_formula, sum_label,
    sum_step, time_axis, with_compounding, AnnuityTiming, DatedCashFlow, RootOperands,
    DEFAULT_COMPOUNDING, DEFAULT_DAY_COUNT, GROWTH_BEFORE_ROUNDING, PRESENT_VALUES_SHOWN,
    SUMS_ROUNDED_ONCE,
};
use crate::dates::{Date, DayCount};
use crate::diagnostics::{NotComputed, WarningCode};
use crate::error::{self, rate_field, FairmarkError, Found, Reason, Result};
use crate::explain::{DefaultApplied, Explain};
use crate::input_checks::{check_compounded_rate, MAX_PERIODS};
use crate::method::Method;
use crate::num::{self, text};
use crate::present_value::{
    self as shared, Basis, ExactCumulative, Time, ValueSum, YearRatio, BELOW_PRECISION_STEP,
};
use crate::rates::{self, BuildingBlocks, Compounding};
use crate::wide::Rounded;

/// The line of `explain.conventions` of the cumulative values of `tvm.payback` (R25).
const CUMULATIVE_ROUNDED_ONCE: &str = "each cumulative value is the exact sum rounded once, \
     never the sum of the rounded values: it can differ in its last digit from the sum written in \
     its step";

/// The line of `explain.conventions` that every method of this module shares.
const TIME_ORIGIN: &str = "cash_flows[0] occurs at t = 0 and is not discounted";

// ---------------------------------------------------------------- payback

/// How the payback counts the period in which the cumulative value turns non-negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PaybackInterpolation {
    /// The flow of the period of recovery is spread evenly over the period:
    /// `(k − 1) + (−C_(k−1)) / CF_k`.
    Linear,
    /// The recovery is counted at the end of the period: `k`.
    WholePeriod,
}

impl PaybackInterpolation {
    fn label(self) -> &'static str {
        match self {
            Self::Linear => {
                "interpolation: linear (given): the flow of the period of recovery is spread \
                 evenly over the period, payback = (k − 1) + (−C_(k−1)) / CF_k"
            }
            Self::WholePeriod => {
                "interpolation: whole_period (given): the recovery is counted at the end of the \
                 period k in which the cumulative value is first at least zero"
            }
        }
    }
}

/// Input of `tvm.payback`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PaybackInput {
    /// Cash flows of periods 0, 1, ..., n in currency units, from 1 to 10001 of them; the first
    /// one occurs at t = 0. The first non-zero flow is the investment, a negative amount.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub cash_flows: Vec<Decimal>,
    /// How the period of recovery is counted: `linear` (the flow of the period spread evenly)
    /// or `whole_period` (the recovery at the end of the period). Required, no default.
    pub interpolation: PaybackInterpolation,
    /// Discount rate per period as a decimal fraction (0.10 = 10%), greater than -1, for the
    /// discounted payback. Optional: without it the discounted outputs are not computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<Decimal>,
}

/// Output of `tvm.payback`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct PaybackOutput {
    /// Cumulative cash flow `C_k = Σ_(t ≤ k) CF_t` of each period, in currency units: the exact
    /// sum rounded once.
    pub cumulative_cash_flows: Vec<Decimal>,
    /// Payback period, in periods of the flows from t = 0; `null` when the cumulative cash flow,
    /// after it first fell below zero, is never at least zero again within the horizon
    /// (`not_defined`), or when a linear period is below the decimal precision (`out_of_range`);
    /// each listed in `diagnostics.not_computed`.
    pub payback_period: Option<Decimal>,
    /// True when the cumulative cash flow, after it first fell below zero, is at least zero again
    /// within the horizon (false for `[0, -100]`).
    pub recovered: bool,
    /// True when the cumulative cash flow falls below zero again after the recovery; `null`
    /// when the payback is not recovered.
    pub cumulative_negative_again: Option<bool>,
    /// The first period after the recovery whose cumulative cash flow is below zero; `null`
    /// when there is none or when the payback is not recovered.
    pub cumulative_negative_again_period: Option<u32>,
    /// Present value `CF_t / (1 + r)^t` of each flow at `rate`, in currency units; `null`
    /// without `rate`.
    pub present_values: Option<Vec<Decimal>>,
    /// Cumulative present value of each period, in currency units: the exact sum of the exact
    /// present values, rounded once; `null` without `rate`.
    pub cumulative_present_values: Option<Vec<Decimal>>,
    /// Discounted payback period, in periods of the flows; `null` without `rate`
    /// (`missing_input`), when the cumulative present value, after it first fell below zero, is
    /// never at least zero again within the horizon (`not_defined`), or when a linear period is
    /// below the decimal precision (`out_of_range`); each listed in `diagnostics.not_computed`.
    pub discounted_payback_period: Option<Decimal>,
    /// True when the cumulative present value, after it first fell below zero, is at least zero
    /// again within the horizon; `null` without `rate`.
    pub discounted_recovered: Option<bool>,
    /// True when the cumulative present value falls below zero again after the recovery;
    /// `null` without `rate` or when the discounted payback is not recovered.
    pub discounted_cumulative_negative_again: Option<bool>,
    /// The first period after the discounted recovery whose cumulative present value is below
    /// zero; `null` when there is none, without `rate`, or when not recovered.
    pub discounted_cumulative_negative_again_period: Option<u32>,
}

/// What the payback is measured on: the flows, or their present values.
#[derive(Clone, Copy)]
struct Measure {
    /// `cash flow` or `present value`, for the labels.
    what: &'static str,
    /// `payback` or `discounted payback`.
    name: &'static str,
    /// The prefix of the output fields, empty or `discounted_`.
    prefix: &'static str,
    /// The input fields that set the size of a cumulative value, after the flows.
    size: &'static [&'static str],
}

const UNDISCOUNTED: Measure = Measure {
    what: "cash flow",
    name: "payback",
    prefix: "",
    size: &[],
};

const DISCOUNTED: Measure = Measure {
    what: "present value",
    name: "discounted payback",
    prefix: "discounted_",
    size: &["/rate"],
};

/// One cumulative value shown: the exact cumulative value rounded once (R25).
#[derive(Clone, Copy)]
struct Shown {
    /// The value, 0 when the exact value is below the precision.
    value: Decimal,
    /// The exact value is not zero and its magnitude is below half of 10^-28.
    below_precision: bool,
    /// The exact value is below zero.
    negative: bool,
}

impl Shown {
    /// The value as a reason or a convention writes it: a value below the precision says its
    /// sign, never a bare 0.
    fn text(self) -> String {
        if !self.below_precision {
            return text(self.value).to_string();
        }
        let side = if self.negative { "below" } else { "above" };
        format!("0 ({side} zero, {BELOW_PRECISION_STEP})")
    }
}

/// The payback of one series (R1, R3, R5).
struct Recovery {
    cumulative: Vec<Shown>,
    /// The cumulative value reaches zero within the horizon.
    recovered: bool,
    /// The payback period; `None` when not recovered, or when the interpolated period is out of
    /// the decimal range (`out_of_range`).
    period: Option<Decimal>,
    /// The first period after the recovery with a cumulative value below zero; `None` when not
    /// recovered or when there is none.
    negative_again: Option<u32>,
    /// The period of recovery, for the report of a period out of the range.
    at: usize,
}

/// The payback of `values` (R1): the first period `k` after the first negative cumulative value
/// at which the cumulative value is at least zero, interpolated as chosen; then the first later
/// period with a cumulative value below zero (R5). Writes its steps.
///
/// Each cumulative value is the exact cumulative value of the shared function
/// ([`ExactCumulative`] at `rate`, 0 for the flows) rounded once, and the signs are read on the
/// exact values, so an exact break-even is recovered at its period and shown as 0 (R20, R25,
/// audit D1 and F1). The linear period is `(k − 1) + (−C_(k−1)) / V_k` from the same exact
/// values, rounded once; its step writes the values shown.
fn recovery(
    ex: &mut Explain,
    flows: &[Decimal],
    values: &[Decimal],
    rate: Decimal,
    interpolation: PaybackInterpolation,
    m: Measure,
) -> Result<Recovery> {
    let exact = ExactCumulative::new(rate, flows, interpolation == PaybackInterpolation::Linear);
    let mut cumulative: Vec<Shown> = Vec::with_capacity(values.len());
    for (k, (rounded, negative)) in exact.values.iter().zip(&exact.negative).enumerate() {
        let (value, below_precision) = match rounded {
            Rounded::Value(c) => (*c, false),
            Rounded::BelowPrecision => (Decimal::ZERO, true),
            Rounded::BeyondRange => {
                return Err(error::named_beyond_range(
                    error::exceeds!("a cumulative value"),
                    &format!("the cumulative {} of period {k}", m.what),
                    &format!("/cash_flows/{k}"),
                    m.size,
                ));
            }
        };
        let formula = match cumulative.last() {
            None => text(values[k]).to_string(),
            // A negative term as a subtraction (R31, audit N2 of 2026-12-26).
            Some(previous) => sum_formula(&[previous.value, values[k]]),
        };
        let label = format!("Cumulative {}, t = {k}", m.what);
        let label = if below_precision {
            format!("{label} ({BELOW_PRECISION_STEP})")
        } else {
            label
        };
        ex.step(label, formula, value);
        cumulative.push(Shown {
            value,
            below_precision,
            negative: *negative,
        });
    }
    let Some(k) = exact.recovery else {
        return Ok(Recovery {
            cumulative,
            recovered: false,
            period: None,
            negative_again: None,
            at: 0,
        });
    };
    let label = format!("{}{} period", m.name[..1].to_uppercase(), &m.name[1..]);
    let period = match interpolation {
        PaybackInterpolation::WholePeriod => {
            let period = Decimal::from(k as u64);
            ex.step(
                label,
                format!(
                    "first period with a cumulative {} at least zero: C_{k} = {}",
                    m.what,
                    cumulative[k].text()
                ),
                period,
            );
            Some(period)
        }
        PaybackInterpolation::Linear => {
            // (k − 1) + (−C_(k−1)) / V_k: one exact rational, rounded once (R20).
            let period = match exact.linear_period {
                Some(Rounded::Value(p)) => Some(p),
                // Below the precision: reported, never a silent 0 (code review of #496, nit
                // 9). The share of the period is at most 1, so the period is never beyond the
                // range; that outcome is reported the same way.
                Some(Rounded::BelowPrecision | Rounded::BeyondRange) => None,
                None => {
                    return Err(FairmarkError::Internal(
                        "the linear period of a recovery was not computed",
                    ))
                }
            };
            if let Some(p) = period {
                ex.step(
                    label,
                    format!(
                        "{} + {} / {}",
                        k - 1,
                        text(-cumulative[k - 1].value),
                        text(values[k])
                    ),
                    p,
                );
            }
            period
        }
    };
    // From the period of recovery itself, whose cumulative value is not negative.
    let negative_again = (k..cumulative.len())
        .find(|&j| exact.negative[j])
        .map(|j| j as u32);
    Ok(Recovery {
        cumulative,
        recovered: true,
        period,
        negative_again,
        at: k,
    })
}

/// The conventions and the entries of `diagnostics.not_computed` of a recovery (R3, R5, R35).
fn report_recovery(ex: &mut Explain, r: &Recovery, m: Measure) {
    let (again, again_period) = (
        format!("{}cumulative_negative_again", m.prefix),
        format!("{}cumulative_negative_again_period", m.prefix),
    );
    if !r.recovered {
        let n = r.cumulative.len() - 1;
        let last = r.cumulative[n].text();
        ex.convention(format!(
            "{} not recovered within the horizon: the cumulative {} is {last} at period {n}; \
             the {} is null, never the horizon or zero; {again} and {again_period} are null: no \
             period follows a recovery",
            m.name, m.what, m.name
        ));
        ex.not_computed([NotComputed::not_defined(
            format!("/value/{}payback_period", m.prefix),
            format!(
                "the cumulative {} never reaches zero within the horizon: it is {last} at \
                 period {n}",
                m.what
            ),
        )]);
        for field in [&again, &again_period] {
            ex.not_computed([NotComputed::not_applicable(
                format!("/value/{field}"),
                format!(
                    "the {} is not recovered, so no period follows a recovery",
                    m.name
                ),
            )]);
        }
        return;
    }
    if r.period.is_none() {
        let k = r.at;
        let mut inputs = vec![format!("/cash_flows/{}", k - 1), format!("/cash_flows/{k}")];
        inputs.extend(m.size.iter().map(|p| (*p).to_owned()));
        let inputs: Vec<&str> = inputs.iter().map(String::as_str).collect();
        ex.convention(format!(
            "{} recovered in period {k}, but its interpolated value is below the decimal precision \
             (10^-28): null, never 0",
            m.name
        ));
        ex.not_computed([NotComputed::out_of_range(
            format!("/value/{}payback_period", m.prefix),
            format!(
                "the {} is recovered in period {k}, and (k − 1) + (−C_(k−1)) / V_k is below the \
                 decimal precision (10^-28)",
                m.name
            ),
            &inputs,
        )]);
    }
    match r.negative_again {
        Some(j) => ex.convention(format!(
            "cumulative {} negative again in period {j} ({}) after the first recovery; the {} \
             is the first recovery",
            m.what,
            r.cumulative[j as usize].text(),
            m.name
        )),
        None => ex.convention(format!(
            "cumulative {} not negative again after the recovery: {again} is false and \
             {again_period} is null",
            m.what
        )),
    }
}

/// `FM-E001` `length` at `/cash_flows` for more than `MAX_PERIODS` periods after t = 0, the
/// longest horizon of the engine (`what` names the calculation that stops there): the one limit
/// of `tvm.payback` and `tvm.equivalent_annual_annuity` (second review of #496, N1).
fn check_horizon(found: &mut Found, cash_flows: &[Decimal], what: &str) {
    let longest = MAX_PERIODS as usize + 1;
    if cash_flows.len() > longest {
        found.push(
            FairmarkError::InvalidInput(format!(
                "`/cash_flows` has {} flows: {what} at most {MAX_PERIODS} periods after t = 0",
                cash_flows.len()
            ))
            .at("/cash_flows", Reason::Length)
            .expected([format!(
                "at most {longest} cash flows (at most {MAX_PERIODS} periods after t = 0)"
            )]),
        );
    }
}

/// Every input error of `payback`, without computing (ADR 0014 G5).
fn check_payback(input: &PaybackInput) -> Result<()> {
    let cfs = &input.cash_flows;
    let mut found = Found::new();
    if cfs.is_empty() {
        found.push(FairmarkError::EmptyCashFlows);
    } else if !cfs.iter().any(|c| c.is_sign_negative() && !c.is_zero()) {
        found.push(FairmarkError::NothingToRecover);
    } else if let Some(i) = cfs.iter().position(|c| !c.is_zero()) {
        if cfs[i].is_sign_positive() {
            found.push(
                FairmarkError::InvalidInput(format!(
                    "the first non-zero cash flow, `/cash_flows/{i}`, is {}: the payback needs \
                     the investment first",
                    text(cfs[i])
                ))
                .at(format!("/cash_flows/{i}"), Reason::Sign)
                // Which flow is the first non-zero one, and whether a negative amount follows,
                // is read from every flow.
                .reads(["/cash_flows"])
                .expected(["an outflow (a negative amount): the investment precedes its returns"]),
            );
        }
    }
    check_horizon(&mut found, cfs, "the payback covers");
    if let Some(rate) = input.rate {
        found.check(check_compounded_rate(rate, "/rate"));
    }
    found.finish()
}

pub fn payback(input: &PaybackInput) -> Result<(PaybackOutput, Explain)> {
    check_payback(input)?;
    let mut ex = Explain::new(
        "C_k = Σ_(t ≤ k) CF_t; payback = (k − 1) + (−C_(k−1)) / CF_k (linear) or k (whole \
         period), k the first period after the first negative C at which C_k ≥ 0; discounted: \
         the same on PV_t = CF_t / (1 + r)^t",
    );
    ex.convention(TIME_ORIGIN);
    ex.convention(input.interpolation.label());
    ex.convention(
        "payback: the first period, after the first negative cumulative value, at which the \
         cumulative value is at least zero",
    );
    ex.convention(CUMULATIVE_ROUNDED_ONCE);
    let plain = recovery(
        &mut ex,
        &input.cash_flows,
        &input.cash_flows,
        Decimal::ZERO,
        input.interpolation,
        UNDISCOUNTED,
    )?;
    report_recovery(&mut ex, &plain, UNDISCOUNTED);
    let mut output = PaybackOutput {
        cumulative_cash_flows: plain.cumulative.iter().map(|c| c.value).collect(),
        payback_period: plain.period,
        recovered: plain.recovered,
        cumulative_negative_again: plain.recovered.then_some(plain.negative_again.is_some()),
        cumulative_negative_again_period: plain.negative_again,
        present_values: None,
        cumulative_present_values: None,
        discounted_payback_period: None,
        discounted_recovered: None,
        discounted_cumulative_negative_again: None,
        discounted_cumulative_negative_again_period: None,
    };
    match input.rate {
        Some(rate) => {
            ex.convention(format!(
                "discounted payback: the same rule on the present values at {} per period, each \
                 flow at the end of its period; the recovery and a cumulative value negative again \
                 are decided on the exact cumulative present value",
                text(rate)
            ));
            let series = discount_series_named(&mut ex, rate, &input.cash_flows, true)?;
            let discounted = recovery(
                &mut ex,
                &input.cash_flows,
                &series.present_values,
                rate,
                input.interpolation,
                DISCOUNTED,
            )?;
            report_recovery(&mut ex, &discounted, DISCOUNTED);
            series.blocks.report(&mut ex);
            output.discounted_recovered = Some(discounted.recovered);
            output.discounted_cumulative_negative_again = discounted
                .recovered
                .then_some(discounted.negative_again.is_some());
            output.discounted_cumulative_negative_again_period = discounted.negative_again;
            output.discounted_payback_period = discounted.period;
            output.cumulative_present_values =
                Some(discounted.cumulative.iter().map(|c| c.value).collect());
            output.present_values = Some(series.present_values);
        }
        None => {
            ex.convention("no rate given: the discounted payback and its outputs are not computed");
            ex.not_computed(
                [
                    "present_values",
                    "cumulative_present_values",
                    "discounted_payback_period",
                    "discounted_recovered",
                    "discounted_cumulative_negative_again",
                    "discounted_cumulative_negative_again_period",
                ]
                .map(|field| {
                    NotComputed::missing_input(
                        format!("/value/{field}"),
                        vec![vec!["/rate".to_owned()]],
                    )
                }),
            );
        }
    }
    Ok((output, ex))
}

// ---------------------------------------------------------------- profitability index

/// Input of `tvm.profitability_index`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProfitabilityIndexInput {
    /// Discount rate per period as a decimal fraction (0.10 = 10%), greater than -1.
    pub rate: Decimal,
    /// Cash flows of periods 0, 1, ..., n in currency units, at least two; the first one, at
    /// t = 0, is the initial investment, a negative amount. Later flows of either sign.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub cash_flows: Vec<Decimal>,
}

/// Output of `tvm.profitability_index`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ProfitabilityIndexOutput {
    /// Present value of the flows after t = 0 divided by the initial investment, a multiple.
    pub profitability_index: Decimal,
    /// Present value at t = 0 of the flows of periods 1 to n, in currency units.
    pub pv_future_flows: Decimal,
    /// The initial investment `−CF_0`, a positive amount in currency units.
    pub initial_investment: Decimal,
    /// Net present value at t = 0, in currency units: the `npv` of `tvm.npv`.
    pub npv: Decimal,
    /// Present value of each flow at t = 0, in currency units, as `tvm.npv` returns them.
    pub present_values: Vec<Decimal>,
}

/// The checks shared by the profitability index and the equivalent annual annuity: the rate,
/// and at least two flows (`name` says who needs them).
fn check_series(found: &mut Found, rate: Decimal, cash_flows: &[Decimal], name: &str) {
    if cash_flows.is_empty() {
        found.push(FairmarkError::EmptyCashFlows);
    } else if cash_flows.len() < 2 {
        found.push(at_least_two_flows(name));
    }
    found.check(check_compounded_rate(rate, "/rate"));
}

/// Every input error of `profitability_index`, without computing (ADR 0014 G5).
fn check_profitability_index(input: &ProfitabilityIndexInput) -> Result<()> {
    let mut found = Found::new();
    check_series(
        &mut found,
        input.rate,
        &input.cash_flows,
        "a profitability index",
    );
    if let Some(first) = input.cash_flows.first() {
        if !first.is_sign_negative() || first.is_zero() {
            found.push(
                FairmarkError::InvalidInput(format!(
                    "`/cash_flows/0` is {}: the profitability index divides by the initial \
                     investment, an outflow at t = 0",
                    text(first)
                ))
                .at("/cash_flows/0", Reason::Sign)
                .expected(["an amount less than 0 (the initial investment, an outflow)"]),
            );
        }
    }
    found.finish()
}

/// The bound of SPEC-0016 R29 under the totals rule (R42): the NPV rounds the exact sum of the
/// present values shown, PV_(1..n) the exact sum of the exact ones, and `I_0 = −CF_0` is exact.
const NPV_AND_FUTURE_FLOWS: &str = "|NPV − (PV_(1..n) − I_0)| is at most half a unit in the last \
     digit of the NPV, plus half a unit in the last digit of each present value shown after \
     t = 0, plus half a unit in the last digit of PV_(1..n): at most (n + 2)/2 units in the last \
     digit of the largest of those values";

pub fn profitability_index(
    input: &ProfitabilityIndexInput,
) -> Result<(ProfitabilityIndexOutput, Explain)> {
    check_profitability_index(input)?;
    let mut ex = Explain::new(
        "PI = PV_(1..n) / I_0, PV_(1..n) = Σ_(t=1..n) CF_t / (1 + r)^t, I_0 = −CF_0; NPV = Σ \
         CF_t / (1 + r)^t",
    );
    ex.convention(TIME_ORIGIN);
    ex.convention(
        "cash_flows[0] is the initial investment I_0 = −CF_0; PI = present value of the flows \
         after t = 0 / I_0; later outflows enter the numerator with their sign",
    );
    // Two sums, two rules (SPEC-0016 R38, R42): PV_(1..n) from the exact present values, the
    // NPV from the present values shown; R29 bounds their distance.
    ex.convention(
        "PV_(1..n) is the exact sum of the exact present values after t = 0, rounded once: the \
         correctly rounded value (class 1); it can differ in its last digit from the sum of the \
         rounded terms written in its step",
    );
    ex.convention(num::total_convention("the NPV", PRESENT_VALUES_SHOWN));
    ex.convention(NPV_AND_FUTURE_FLOWS);
    let series = discount_series_named(&mut ex, input.rate, &input.cash_flows, true)?;
    let pvs = &series.present_values;
    // The exact sum of the exact present values after t = 0, rounded once (class 1, R38).
    let (future, below) = shared::sum_shown(&series.future, "sum").map_err(|_| {
        error::named_beyond_range(
            error::exceeds!("the present value of the future flows"),
            "the present value of the future flows",
            "/cash_flows",
            &["/rate"],
        )
    })?;
    sum_step(
        &mut ex,
        sum_label("Present value of the future flows", below),
        &pvs[1..],
        future,
    );
    let investment = -input.cash_flows[0];
    ex.step(
        "Initial investment",
        format!("−({})", text(input.cash_flows[0])),
        investment,
    );
    let index = num::div(future, investment).map_err(|_| {
        error::named_beyond_range(
            error::exceeds!("the profitability index"),
            "the profitability index",
            "/cash_flows",
            &["/rate"],
        )
    })?;
    ex.step(
        "Profitability index",
        format!("{} / {}", text(future), text(investment)),
        index,
    );
    sum_step(&mut ex, "Net present value", pvs, series.total);
    series.blocks.report(&mut ex);
    Ok((
        ProfitabilityIndexOutput {
            profitability_index: index,
            pv_future_flows: future,
            initial_investment: investment,
            npv: series.total,
            present_values: series.present_values,
        },
        ex,
    ))
}

// ---------------------------------------------------------------- equivalent annual annuity

/// Input of `tvm.equivalent_annual_annuity`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EquivalentAnnualAnnuityInput {
    /// Discount rate per period as a decimal fraction (0.10 = 10%), greater than -1.
    pub rate: Decimal,
    /// Cash flows of periods 0, 1, ..., n in currency units, from 2 to 10001 of them; the first
    /// one occurs at t = 0. The life n is the number of flows after t = 0.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub cash_flows: Vec<Decimal>,
}

/// Output of `tvm.equivalent_annual_annuity`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct EquivalentAnnualAnnuityOutput {
    /// Level payment at the end of each period whose present value is the NPV, in currency
    /// units per period of the flows.
    pub equivalent_annual_annuity: Decimal,
    /// Net present value at t = 0, in currency units: the `npv` of `tvm.npv`.
    pub npv: Decimal,
    /// Ordinary annuity factor over the life, `[1 − (1 + r)^−n] / r` (n at r = 0), a multiple
    /// of the payment: the `factor` of `tvm.annuity`.
    pub annuity_factor: Decimal,
    /// Life n of the series, in periods: the number of flows after t = 0.
    pub life_periods: u32,
}

/// Every input error of `equivalent_annual_annuity`, without computing (ADR 0014 G5).
fn check_equivalent_annual_annuity(input: &EquivalentAnnualAnnuityInput) -> Result<()> {
    let mut found = Found::new();
    check_series(
        &mut found,
        input.rate,
        &input.cash_flows,
        "an equivalent annual annuity",
    );
    check_horizon(&mut found, &input.cash_flows, "the annuity factor covers");
    found.finish()
}

pub fn equivalent_annual_annuity(
    input: &EquivalentAnnualAnnuityInput,
) -> Result<(EquivalentAnnualAnnuityOutput, Explain)> {
    check_equivalent_annual_annuity(input)?;
    let (r, n) = (input.rate, (input.cash_flows.len() - 1) as u32);
    let mut ex = Explain::new(
        "EAA = NPV / AF, AF = [1 − (1 + r)^−n] / r (n when r = 0), NPV = Σ CF_t / (1 + r)^t",
    );
    ex.convention(TIME_ORIGIN);
    ex.convention("ordinary annuity: payments at the end of each period");
    ex.convention(
        "\"annual\" names the period of the flows (a year when the periods are years): the \
         annuity is paid once a period",
    );
    ex.convention(format!(
        "life: n = {n} periods, the number of flows after t = 0 given, trailing zero flows \
         included"
    ));
    ex.convention(num::total_convention("the NPV", PRESENT_VALUES_SHOWN));
    let series = discount_series_named(&mut ex, r, &input.cash_flows, true)?;
    let npv = series.total;
    sum_step(&mut ex, "Net present value", &series.present_values, npv);
    let beyond = || {
        error::named_beyond_range(
            error::exceeds!("the equivalent annual annuity"),
            "the equivalent annual annuity",
            "/cash_flows",
            &["/rate"],
        )
    };
    let (factor, eaa) = if r.is_zero() {
        let factor = Decimal::from(n);
        ex.step(
            "Annuity factor (rate zero, limit form)",
            n.to_string(),
            factor,
        );
        let eaa = num::div(npv, factor).map_err(|_| beyond())?;
        ex.step(
            "Equivalent annual annuity (rate zero, NPV / n)",
            format!("{} / {n}", text(npv)),
            eaa,
        );
        (factor, eaa)
    } else {
        let (factor, steps) = annuity_factor(r, Decimal::ZERO, n, AnnuityTiming::Ordinary)
            .map_err(|e| match e {
                FairmarkError::Overflow(_) => error::named_beyond_range(
                    error::exceeds!("the annuity factor"),
                    "the annuity factor",
                    "/rate",
                    &["/cash_flows"],
                ),
                other => other,
            })?;
        ex.steps.extend(level_factor_steps(steps, r, n));
        let eaa = num::div(npv, factor).map_err(|_| beyond())?;
        ex.step(
            "Equivalent annual annuity",
            format!("{} / {}", text(npv), text(factor)),
            eaa,
        );
        (factor, eaa)
    };
    series.blocks.report(&mut ex);
    Ok((
        EquivalentAnnualAnnuityOutput {
            equivalent_annual_annuity: eaa,
            npv,
            annuity_factor: factor,
            life_periods: n,
        },
        ex,
    ))
}

// ---------------------------------------------------------------- XMIRR

/// The JSON pointers of the two fields with a documented default.
const DAY_COUNT: &str = "/day_count";
const COMPOUNDING: &str = "/compounding";

/// The default day count of `tvm.xmirr`, for the schema: [`DEFAULT_DAY_COUNT`] (R36).
fn default_day_count() -> Option<DayCount> {
    Some(DEFAULT_DAY_COUNT)
}

/// The default compounding of `tvm.xmirr`, for the schema: [`DEFAULT_COMPOUNDING`] (R36).
fn default_compounding() -> Option<Compounding> {
    Some(DEFAULT_COMPOUNDING)
}

/// Input of `tvm.xmirr`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct XmirrInput {
    /// Dated cash flows `{date, amount}`, amounts in currency units (negative paid, positive
    /// received), in any order; the flows of one instant under the day count are netted first.
    /// After netting, at least one positive and one negative amount.
    pub cash_flows: Vec<DatedCashFlow>,
    /// Rate paid on the money invested, applied to the negative flows: annual decimal fraction
    /// (0.10 = 10%) quoted with `compounding`, greater than -m with m the compounding periods a
    /// year (no bound for continuous).
    pub finance_rate: Decimal,
    /// Rate earned on the positive flows reinvested to the latest date: annual decimal fraction
    /// quoted with `compounding`, greater than -m (no bound for continuous).
    pub reinvest_rate: Decimal,
    /// Day count for the time between dates. Default: `act_365_fixed` (ECMA-376, as
    /// `tvm.xnpv`), reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "DayCount", default = "default_day_count")]
    pub day_count: Option<DayCount>,
    /// Compounding of both rates and of the result. Default: `annual` (ECMA-376, as
    /// `tvm.xnpv`), reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Compounding", default = "default_compounding")]
    pub compounding: Option<Compounding>,
}

/// Which rate a netted flow takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum XmirrRateApplied {
    /// A negative net amount, discounted to the earliest date at the finance rate.
    FinanceRate,
    /// A positive net amount, compounded to the latest date at the reinvestment rate.
    ReinvestRate,
    /// A net amount of zero: no rate applies and its value is 0.
    None,
}

/// One instant of `tvm.xmirr`, with its flows netted.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct XmirrFlow {
    /// The earliest date of the instant (ISO 8601); the flows of one instant are those whose
    /// year fractions from the earliest date are equal under the day count.
    pub date: Date,
    /// Net amount of the flows of the instant, in currency units.
    pub amount: Decimal,
    /// Time from the earliest date, τ(D_0, D_j), in years of the day count: the exact ratio
    /// rounded once to a decimal (at most 28 decimal places and a 96-bit mantissa, so fewer
    /// decimal places above about 7.92 years).
    pub year_fraction: Decimal,
    /// Time from the date of the instant to the latest date, τ(D_j, D_N), in years of the day
    /// count, measured between the two dates; the exact ratio rounded once to a decimal (at most
    /// 28 decimal places and a 96-bit mantissa).
    pub years_to_horizon: Decimal,
    /// The rate applied to the net amount.
    pub rate_applied: XmirrRateApplied,
    /// Present value at the earliest date D_0 of a negative net amount, at the finance rate, in
    /// currency units, rounded once; 0 for a net amount of zero; `null` for a positive net
    /// amount, which is compounded to D_N only (listed in `diagnostics.not_computed`,
    /// `not_applicable`).
    pub present_value_at_origin: Option<Decimal>,
    /// Value at the latest date D_N of a positive net amount, at the reinvestment rate, in
    /// currency units, rounded once; 0 for a net amount of zero; `null` for a negative net
    /// amount, which is discounted to D_0 only (listed in `diagnostics.not_computed`,
    /// `not_applicable`).
    pub value_at_horizon: Option<Decimal>,
}

/// Output of `tvm.xmirr`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct XmirrOutput {
    /// Modified internal rate of return, annual decimal fraction quoted with the compounding;
    /// computed from the sums before their rounding and rounded once (0 when below the
    /// precision, stated in `explain`).
    pub xmirr: Decimal,
    /// Present value at the earliest date of the negative net amounts, at the finance rate, in
    /// currency units: the exact sum of the exact present values, rounded once (SPEC-0016 R38),
    /// so it can differ in its last digit from the sum of the present values shown.
    pub pv_negative_flows: Decimal,
    /// Value at the latest date of the positive net amounts, at the reinvestment rate, in
    /// currency units: the exact sum of the exact values, rounded once (SPEC-0016 R38), so it
    /// can differ in its last digit from the sum of the values shown.
    pub fv_positive_flows: Decimal,
    /// Time from the earliest to the latest date, τ(D_0, D_N), in years of the day count: the
    /// exact ratio rounded once to a decimal (at most 28 decimal places and a 96-bit mantissa);
    /// the root takes the exact ratio.
    pub horizon_year_fraction: Decimal,
    /// One entry per instant, in time order, with the net amount.
    pub flows: Vec<XmirrFlow>,
}

/// One instant, netted (R8a, R23).
struct NettedInstant {
    /// The earliest date of the instant.
    date: Date,
    /// Every date of the instant, in date order, without repetition.
    dates: Vec<Date>,
    /// The net amount: the exact sum of `parts` rounded once (R43).
    amount: Decimal,
    /// The indices in `/cash_flows` of the flows of the instant, in input order.
    members: Vec<usize>,
    /// The amounts given at the instant, in input order.
    parts: Vec<Decimal>,
    /// The index in `/cash_flows` of the first flow of the instant, in input order.
    first: usize,
    /// The year fraction from D_0, as reported, its formula and its exact ratio.
    time: (Decimal, String, YearRatio),
}

impl NettedInstant {
    /// The dates of the instant, for a label or a message: `2020-01-30, 2020-01-31`.
    fn dates_text(&self) -> String {
        self.dates
            .iter()
            .map(Date::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// The flows netted by instant, in time order, by the netting function of `tvm.xirr` (R23); a
/// net amount beyond the decimal range is `FM-E008` at `/cash_flows`, with the day count when
/// given, as `tvm.xirr` reports it.
fn net_flows(
    flows: &[DatedCashFlow],
    day_count: DayCount,
    day_count_given: bool,
) -> Result<Vec<NettedInstant>> {
    let axis = time_axis(flows, None, day_count)?;
    let instants = net_by_instant(flows, &axis).map_err(|e| match e {
        FairmarkError::Overflow(_) => error::net_amount_beyond_range(
            "/cash_flows",
            if day_count_given { &[DAY_COUNT] } else { &[] },
        ),
        other => other,
    })?;
    Ok(instants
        .into_iter()
        .map(|instant| {
            let mut dates: Vec<Date> = instant.members.iter().map(|&i| flows[i].date).collect();
            dates.sort();
            dates.dedup();
            let first = instant.members.iter().copied().min().unwrap_or_default();
            let at = instant.members[0];
            NettedInstant {
                date: dates[0],
                dates,
                amount: instant.amount,
                parts: instant.members.iter().map(|&i| flows[i].amount).collect(),
                members: instant.members.clone(),
                first,
                time: (axis.times[at], axis.formulas[at].clone(), axis.ratios[at]),
            }
        })
        .collect())
}

/// What [`check_xmirr`] resolved, so that the calculation does not resolve it again.
struct XmirrChecked {
    instants: Vec<NettedInstant>,
    day_count: DayCount,
    compounding: Compounding,
}

/// Every input error of `xmirr`, without computing (ADR 0014 G5): the flows and their signs
/// after netting, the horizon (whatever the signs, R26), then both rates. `defaults` tells
/// whether the day count and the compounding were given, for the pointers.
fn check_xmirr(input: &XmirrInput, defaults: &[DefaultApplied]) -> Result<XmirrChecked> {
    let flows = &input.cash_flows;
    let day_count = input.day_count.unwrap_or(DEFAULT_DAY_COUNT);
    let compounding = input.compounding.unwrap_or(DEFAULT_COMPOUNDING);
    let defaulted = |pointer: &str| defaults.iter().any(|d| d.pointer == pointer);
    let given = (!defaulted(COMPOUNDING)).then_some(compounding);
    // Every input error is reported (ADR 0014 G5): the flows, then both rates.
    let mut found = Found::new();
    let mut resolved = None;
    if flows.is_empty() {
        found.push(FairmarkError::EmptyCashFlows);
    } else if let Some(instants) = found.take(net_flows(flows, day_count, !defaulted(DAY_COUNT))) {
        let nets: Vec<Decimal> = instants.iter().map(|d| d.amount).collect();
        if require_sign_change(nets.iter(), true).is_err() {
            // Say whether the flows lacked a sign as given or only after netting (R11).
            if found.check(require_sign_change(flows.iter().map(|f| &f.amount), false)) {
                // The day count decides which flows are one instant (review 1 of #557).
                found.push(
                    netted_sign_change(
                        flows,
                        instants.iter().map(|d| d.members.as_slice()),
                        !defaulted(DAY_COUNT),
                    )
                    .reads([DAY_COUNT]),
                );
            }
        }
        // One instant: the dates span no period, whatever the signs (R26).
        if instants.len() == 1 {
            let (first, last) = (
                flows
                    .iter()
                    .map(|f| f.date)
                    .min()
                    .unwrap_or(instants[0].date),
                flows
                    .iter()
                    .map(|f| f.date)
                    .max()
                    .unwrap_or(instants[0].date),
            );
            found.push(
                FairmarkError::InvalidInput(format!(
                    "the dates of `/cash_flows` span no period under the day count: from \
                     {first} to {last} is 0 years, so no rate grows the investment over the \
                     horizon"
                ))
                .at("/cash_flows", Reason::Range)
                .between(["/cash_flows", DAY_COUNT])
                .expected([
                    "dates whose earliest and latest are separated by a year fraction above \
                     zero under the day count",
                ])
                .fix(
                    "give dates whose year fraction under the day count is above zero, or a day \
                     count (`/day_count`) that counts the days between them",
                ),
            );
        }
        resolved = Some(instants);
    }
    for (field, rate) in [
        ("/finance_rate", input.finance_rate),
        ("/reinvest_rate", input.reinvest_rate),
    ] {
        found.check(rates::check_rate(rate, compounding).map_err(|e| {
            with_compounding(rate_field(field, compounding.per_year())(e), field, given)
        }));
    }
    found.finish()?;
    let instants = resolved.ok_or(FairmarkError::Internal(
        "the flows of XMIRR were not resolved",
    ))?;
    Ok(XmirrChecked {
        instants,
        day_count,
        compounding,
    })
}

/// The root of R8 with the numbers substituted; a sum below the precision is written by its
/// symbol ([`RootOperands`], R46).
fn root_formula(root: &RootOperands, years: &Time, c: Compounding) -> String {
    let (fv, pv) = (&root.fv, &root.pv);
    let t = shared::time_text(years, false);
    match c.per_year() {
        Some(1) => format!("({fv} / {pv})^(1 / ({t})) − 1"),
        Some(m) => format!("{m} × [({fv} / {pv})^(1 / ({m} × ({t}))) − 1]"),
        None => format!("ln({fv} / {pv}) / ({t})"),
    }
}

/// The index in `/cash_flows` of the first flow dated `date`.
fn index_of(flows: &[DatedCashFlow], date: Date) -> usize {
    flows
        .iter()
        .position(|f| f.date == date)
        .unwrap_or_default()
}

/// The `FM-E008` of a discounted or compounded value of an instant (R27): at its first flow,
/// with the rate applied, the message naming the value and the fix the amount, the rate and the
/// two dates that set the time.
fn value_beyond_range(
    d: &NettedInstant,
    negative: bool,
    years: Decimal,
    (origin, horizon): (Date, Date),
) -> FairmarkError {
    let at = format!("/cash_flows/{}", d.first);
    let (message, quantity, rate, from, to) = if negative {
        (
            error::exceeds!("the present value at the earliest date of a negative net amount"),
            "the present value at the earliest date",
            "/finance_rate",
            origin,
            d.date,
        )
    } else {
        (
            error::exceeds!("the value at the latest date of a positive net amount"),
            "the value at the latest date",
            "/reinvest_rate",
            d.date,
            horizon,
        )
    };
    error::named_beyond_range(message, quantity, &at, &[rate]).fix(format!(
        "the net amount of {} is {} and {} years lie between {from} and {to}: reduce the amount \
         (`{at}/amount`), change `{rate}`, or bring the dates {from} and {to} closer",
        d.dates_text(),
        text(d.amount),
        text(years)
    ))
}

/// The `FM-E008` of a sum of R8 beyond the range (R27), at `/cash_flows` with the rate.
fn sum_beyond_range(negative: bool) -> FairmarkError {
    if negative {
        error::named_beyond_range(
            error::exceeds!("the sum of the present values of the negative net amounts"),
            "the sum of the present values of the negative net amounts",
            "/cash_flows",
            &["/finance_rate"],
        )
    } else {
        error::named_beyond_range(
            error::exceeds!("the sum of the values at the latest date of the positive net amounts"),
            "the sum of the values at the latest date of the positive net amounts",
            "/cash_flows",
            &["/reinvest_rate"],
        )
    }
}

fn xmirr_with_defaults(
    input: &XmirrInput,
    defaults: &[DefaultApplied],
) -> Result<(XmirrOutput, Explain)> {
    let XmirrChecked {
        instants,
        day_count,
        compounding: c,
    } = check_xmirr(input, defaults)?;
    let mark = |pointer: &str| {
        if defaults.iter().any(|d| d.pointer == pointer) {
            "default, ECMA-376"
        } else {
            "given"
        }
    };
    let mut ex = Explain::new(
        "XMIRR = Φ(FV+ / −PV−, T), PV− = Σ_(CF_j < 0) CF_j / G_fin(τ(D_0, D_j)), FV+ = \
         Σ_(CF_j > 0) CF_j × G_re(τ(D_j, D_N)), T = τ(D_0, D_N); Φ(q, T) = q^(1/T) − 1 annual, \
         m (q^(1/(m T)) − 1) with m periods a year, ln(q) / T continuous",
    );
    ex.convention(format!(
        "day count: {} ({})",
        day_count.label(),
        mark(DAY_COUNT)
    ));
    ex.convention(format!(
        "finance rate, reinvestment rate and result quoted with {} ({})",
        c.label(),
        mark(COMPOUNDING)
    ));
    let netted = instants.iter().filter(|d| d.parts.len() > 1).count();
    ex.convention(format!(
        "flows of the same instant (equal year fractions from D_0 under the day count) are netted \
         ({netted} {} netted) before their signs are read, as tvm.xirr does; an instant takes its \
         earliest date and its year fraction to the horizon",
        if netted == 1 { "instant" } else { "instants" }
    ));
    let flows_given = &input.cash_flows;
    let origin = instants[0].date;
    let horizon_date = flows_given
        .iter()
        .map(|f| f.date)
        .max()
        .unwrap_or(instants[instants.len() - 1].date);
    ex.convention(format!(
        "time origin: the earliest date D_0 = {origin}; horizon: the latest date D_N = \
         {horizon_date}; every date given counts, an instant whose flows net to zero included, as \
         a leading or trailing zero period counts in tvm.mirr"
    ));
    // A zero net flow at an end instant still sets the origin or the horizon (decision of
    // 2026-12-19, code review of #496 S5): it changes the rate, so it is warned.
    // An earlier origin discounts every negative amount for longer at the finance rate, a
    // later horizon compounds every positive amount for longer at the reinvestment rate: the
    // XMIRR becomes a time-weighted mean of its value without the date and of that rate.
    let ends = [
        (
            &instants[0],
            "the time origin D_0",
            "from",
            "first",
            "finance rate",
        ),
        (
            &instants[instants.len() - 1],
            "the horizon D_N",
            "to",
            "last",
            "reinvestment rate",
        ),
    ];
    for (d, role, direction, which, rate) in ends {
        if d.amount.is_zero() {
            ex.warn(
                WarningCode::ZeroNetFlowAtEndDate,
                Some(format!("/cash_flows/{}", d.first)),
                format!(
                    "the flows of {} net to zero, but the date is {role}: the rate is measured \
                     {direction} it, over a longer time than the non-zero flows span, which \
                     moves the XMIRR towards the {rate}; remove the date to measure \
                     {direction} the {which} non-zero flow",
                    d.dates_text()
                ),
            );
        }
    }
    ex.convention("negative net amounts discounted to D_0 at the finance rate");
    ex.convention(
        "positive net amounts compounded to D_N at the reinvestment rate over τ(D_j, D_N), the \
         year fraction between the two dates, never as the difference τ(D_0, D_N) − τ(D_0, D_j)",
    );
    ex.convention(SUMS_ROUNDED_ONCE);
    ex.convention(GROWTH_BEFORE_ROUNDING);
    for d in instants.iter().filter(|d| d.parts.len() > 1) {
        ex.step(
            format!("Netted flows, {}", d.dates_text()),
            sum_formula(&d.parts),
            d.amount,
        );
    }
    let finance = Basis::new(input.finance_rate, c.per_year())?;
    let reinvest = Basis::new(input.reinvest_rate, c.per_year())?;
    let (mut held_negative, mut held_positive) = (ValueSum::default(), ValueSum::default());
    let (mut negative_terms, mut positive_terms) = (Vec::new(), Vec::new());
    let mut blocks = BuildingBlocks {
        exact: false,
        series: true,
    };
    let mut flows = Vec::with_capacity(instants.len());
    let mut not_applicable = Vec::new();
    for (j, d) in instants.iter().enumerate() {
        let (t, formula, ratio) = &d.time;
        ex.step(format!("Year fraction, {}", d.date), formula.clone(), *t);
        let (to_horizon, formula, ratio_to_horizon) =
            day_count.year_fraction_exact(d.date, horizon_date)?;
        ex.step(
            format!("Years to the horizon, {}", d.date),
            formula,
            to_horizon,
        );
        let (rate_applied, at_origin, at_horizon) =
            if d.amount.is_sign_negative() && !d.amount.is_zero() {
                let factor = finance.factor_of_ratio(ratio)?;
                blocks = blocks.and(shared::blocks(&factor));
                let pv = shared::present_value_over(
                    d.amount,
                    &factor,
                    dated_divisor(input.finance_rate, c, &Time::Ratio(*ratio)),
                )
                .map_err(|e| match e {
                    FairmarkError::Overflow(_) => {
                        value_beyond_range(d, true, *t, (origin, horizon_date))
                    }
                    other => other,
                })?;
                held_negative.add(d.amount, &factor, true);
                shared::step(
                    &mut ex,
                    format!("PV at {origin} of the flow of {} (finance rate)", d.date),
                    &pv,
                );
                negative_terms.push(pv.value);
                not_applicable.push(NotComputed::not_applicable(
                    format!("/value/flows/{j}/value_at_horizon"),
                    format!(
                        "the net amount of {} is negative: it is discounted to D_0 at the finance \
                         rate, never compounded to D_N",
                        d.dates_text()
                    ),
                ));
                (XmirrRateApplied::FinanceRate, Some(pv.value), None)
            } else if !d.amount.is_zero() {
                let factor = reinvest.factor_of_ratio(&ratio_to_horizon)?;
                blocks = blocks.and(shared::blocks(&factor));
                let fv = shared::compounded(d.amount, &factor).map_err(|e| match e {
                    FairmarkError::Overflow(_) => {
                        value_beyond_range(d, false, to_horizon, (origin, horizon_date))
                    }
                    other => other,
                })?;
                held_positive.add(d.amount, &factor, false);
                shared::step(
                    &mut ex,
                    format!(
                        "FV at {horizon_date} of the flow of {} (reinvestment rate)",
                        d.date
                    ),
                    &fv,
                );
                positive_terms.push(fv.value);
                not_applicable.push(NotComputed::not_applicable(
                    format!("/value/flows/{j}/present_value_at_origin"),
                    format!(
                        "the net amount of {} is positive: it is compounded to D_N at the \
                         reinvestment rate, never discounted to D_0",
                        d.dates_text()
                    ),
                ));
                (XmirrRateApplied::ReinvestRate, None, Some(fv.value))
            } else {
                (
                    XmirrRateApplied::None,
                    Some(Decimal::ZERO),
                    Some(Decimal::ZERO),
                )
            };
        flows.push(XmirrFlow {
            date: d.date,
            amount: d.amount,
            year_fraction: *t,
            years_to_horizon: to_horizon,
            rate_applied,
            present_value_at_origin: at_origin,
            value_at_horizon: at_horizon,
        });
    }
    if !not_applicable.is_empty() {
        ex.convention(
            "each flow has one value: a negative net amount its present value at D_0 \
             (present_value_at_origin), a positive one its value at D_N (value_at_horizon); the \
             other field is null and listed as not applicable",
        );
        ex.not_computed(not_applicable);
    }
    // Each sum shown is the exact sum rounded once: class 1 at whole compounding periods, class
    // 3 otherwise (R24, R38).
    let (pv_negative, pv_below) =
        shared::sum_shown(&held_negative, "sum").map_err(|_| sum_beyond_range(true))?;
    let (fv_positive, fv_below) =
        shared::sum_shown(&held_positive, "sum").map_err(|_| sum_beyond_range(false))?;
    sum_step(
        &mut ex,
        sum_label("PV of negative flows at the finance rate", pv_below),
        &negative_terms,
        pv_negative,
    );
    sum_step(
        &mut ex,
        sum_label("FV of positive flows at the reinvestment rate", fv_below),
        &positive_terms,
        fv_positive,
    );
    let last = &instants[instants.len() - 1];
    let (horizon, horizon_formula, horizon_ratio) = &last.time;
    ex.step("Horizon in years", horizon_formula.clone(), *horizon);
    // Φ(FV+ / −PV−, T) from the sums before their rounding and the exact horizon, rounded once
    // (class 3, R24): the root of `rates`, never the quotient of the sums shown.
    let years = horizon_ratio
        .exact()
        .ok_or(FairmarkError::Internal("a year fraction over zero days"))?;
    let rate = modified_rate(&held_positive, &held_negative, &years, c).map_err(|_| {
        let (from, to) = (
            format!("/cash_flows/{}/date", index_of(flows_given, origin)),
            format!("/cash_flows/{}/date", index_of(flows_given, horizon_date)),
        );
        error::named_beyond_range(
            error::exceeds!("the XMIRR"),
            "the XMIRR",
            "/cash_flows",
            &[&from, &to],
        )
        .fix(format!(
            "the growth FV+ / −PV− over the horizon of {} years from {origin} to {horizon_date} \
             gives a rate beyond the decimal range: give a first and a last date further apart \
             (`{from}`, `{to}`), or flows whose values at D_0 and D_N are closer",
            text(*horizon)
        ))
    })?;
    let root = RootOperands::new(
        (fv_positive, fv_below),
        (pv_negative, pv_below),
        &rate,
        &years,
        c,
    );
    let label = rate.label("Modified internal rate of return (dated flows)", &mut ex);
    ex.step(
        format!("{label}{}", root.note),
        root_formula(&root, &Time::Ratio(*horizon_ratio), c),
        rate.value,
    );
    blocks.report(&mut ex);
    Ok((
        XmirrOutput {
            xmirr: rate.value,
            pv_negative_flows: pv_negative,
            fv_positive_flows: fv_positive,
            horizon_year_fraction: *horizon,
            flows,
        },
        ex,
    ))
}

/// `tvm.xmirr` through a typed call: the documented defaults are filled in and reported, as
/// through the registry.
pub fn xmirr(input: &XmirrInput) -> Result<(XmirrOutput, Explain)> {
    let mut input = input.clone();
    Xmirr::run_typed(&mut input).map(|(output, explain, _)| (output, explain))
}

// ---------------------------------------------------------------- method registrations

/// `tvm.payback`: see the methodology page.
pub struct Payback;

impl Method for Payback {
    const ID: &'static str = "tvm.payback";
    const TITLE: &'static str = "Payback and discounted payback period";
    const DESCRIPTION: &'static str =
        "Periods until the cumulative cash flow, or with a rate the cumulative present value, \
        recovers the investment; linear or whole-period counting is a required choice. A series \
        not recovered within the horizon is a result, not an error.";
    const VERSION: &'static str = "1";
    type Input = PaybackInput;
    type Output = PaybackOutput;

    fn validate(input: &Self::Input, _defaults: &[crate::explain::DefaultApplied]) -> Result<()> {
        check_payback(input)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        payback(input)
    }
}

/// `tvm.profitability_index`: see the methodology page.
pub struct ProfitabilityIndex;

impl Method for ProfitabilityIndex {
    const ID: &'static str = "tvm.profitability_index";
    const TITLE: &'static str = "Profitability index";
    const DESCRIPTION: &'static str =
        "Present value of the flows after t = 0 divided by the initial investment at t = 0, at \
        one rate per period, with the NPV of tvm.npv.";
    const VERSION: &'static str = "1";
    type Input = ProfitabilityIndexInput;
    type Output = ProfitabilityIndexOutput;

    fn validate(input: &Self::Input, _defaults: &[crate::explain::DefaultApplied]) -> Result<()> {
        check_profitability_index(input)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        profitability_index(input)
    }
}

/// `tvm.equivalent_annual_annuity`: see the methodology page.
pub struct EquivalentAnnualAnnuity;

impl Method for EquivalentAnnualAnnuity {
    const ID: &'static str = "tvm.equivalent_annual_annuity";
    const TITLE: &'static str = "Equivalent annual annuity";
    const DESCRIPTION: &'static str =
        "Level payment per period, over the life of a series, whose present value equals its \
        NPV: NPV divided by the ordinary annuity factor, to compare projects of different lives.";
    const VERSION: &'static str = "1";
    type Input = EquivalentAnnualAnnuityInput;
    type Output = EquivalentAnnualAnnuityOutput;

    fn validate(input: &Self::Input, _defaults: &[crate::explain::DefaultApplied]) -> Result<()> {
        check_equivalent_annual_annuity(input)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        equivalent_annual_annuity(input)
    }
}

/// `tvm.xmirr`: see the methodology page.
pub struct Xmirr;

impl Method for Xmirr {
    const ID: &'static str = "tvm.xmirr";
    const TITLE: &'static str = "Modified internal rate of return of dated cash flows (XMIRR)";
    const DESCRIPTION: &'static str =
        "MIRR of dated flows: negative flows discounted to the earliest date at a finance rate, \
        positive flows compounded to the latest date at a reinvestment rate, with the day count \
        and compounding of tvm.xnpv; the flows of one instant \
        under the day count are netted first.";
    // Version 2 (SPEC-0016 R37, issue #556): the output field `value` of each flow is replaced
    // by `present_value_at_origin` and `value_at_horizon` (R34), a breaking output change of the
    // version 1 snapshot on `main`, which the contracts check keeps unchanged even before a
    // release; the other fixes of amendment A come with it.
    const VERSION: &'static str = "2";
    type Input = XmirrInput;
    type Output = XmirrOutput;

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        xmirr(input)
    }

    fn apply_defaults(input: &mut Self::Input) -> Vec<DefaultApplied> {
        let mut defaults = Vec::new();
        if input.day_count.is_none() {
            input.day_count = default_day_count();
            defaults.push(DefaultApplied::new(
                DAY_COUNT,
                serde_json::to_value(DEFAULT_DAY_COUNT).unwrap_or_default(),
                "the day count of ECMA-376 XNPV and XIRR, as tvm.xnpv and tvm.xirr",
            ));
        }
        if input.compounding.is_none() {
            input.compounding = default_compounding();
            defaults.push(DefaultApplied::new(
                COMPOUNDING,
                serde_json::to_value(DEFAULT_COMPOUNDING).unwrap_or_default(),
                "effective annual rates, as ECMA-376 XNPV and XIRR, tvm.xnpv and tvm.xirr",
            ));
        }
        defaults
    }

    fn compute_with_defaults(
        input: &Self::Input,
        defaults: &[DefaultApplied],
    ) -> Result<(Self::Output, Explain)> {
        xmirr_with_defaults(input, defaults)
    }

    fn validate(input: &Self::Input, defaults: &[DefaultApplied]) -> Result<()> {
        check_xmirr(input, defaults).map(|_| ())
    }
}
