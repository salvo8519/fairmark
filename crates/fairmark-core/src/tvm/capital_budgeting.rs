//! Capital budgeting indicators (SPEC-0016): payback and discounted payback, profitability
//! index and equivalent annual annuity of a periodic series, the first flow at t = 0.
//!
//! Every present value is that of `tvm.npv` ([`super::discount_series`], the shared present
//! value function), the annuity factor that of `tvm.annuity` ([`super::annuity_factor`]); this
//! module adds only cumulative sums, differences and quotients of the values it shows, each
//! rounded once (R20).

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    annuity_factor, at_least_two_flows, check_rate, discount_series, level_factor_steps,
    AnnuityTiming, MAX_PERIODS,
};
use crate::diagnostics::NotComputed;
use crate::error::{self, FairmarkError, Found, Reason, Result};
use crate::explain::Explain;
use crate::method::Method;
use crate::num::{self, text};
use crate::wide::{Exact, Rounded};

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
    /// Cash flows of periods 0, 1, ..., n in currency units; the first one occurs at t = 0. The
    /// first non-zero flow is the investment, a negative amount.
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
    /// Cumulative cash flow `C_k = Σ_(t ≤ k) CF_t` of each period, in currency units.
    pub cumulative_cash_flows: Vec<Decimal>,
    /// Payback period, in periods of the flows from t = 0; `null` when the cumulative cash flow
    /// never reaches zero within the horizon (listed in `diagnostics.not_computed`).
    pub payback_period: Option<Decimal>,
    /// True when the cumulative cash flow reaches zero within the horizon.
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
    /// Cumulative present value of each period, in currency units; `null` without `rate`.
    pub cumulative_present_values: Option<Vec<Decimal>>,
    /// Discounted payback period, in periods of the flows; `null` without `rate` or when the
    /// cumulative present value never reaches zero within the horizon.
    pub discounted_payback_period: Option<Decimal>,
    /// True when the cumulative present value reaches zero within the horizon; `null` without
    /// `rate`.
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

/// The payback of one series (R1, R3, R5).
struct Recovery {
    cumulative: Vec<Decimal>,
    period: Option<Decimal>,
    /// The first period after the recovery with a cumulative value below zero; `None` when not
    /// recovered or when there is none.
    negative_again: Option<u32>,
}

impl Recovery {
    fn recovered(&self) -> bool {
        self.period.is_some()
    }
}

/// The cumulative sums of `values`, with their steps; a sum beyond the decimal range is
/// `FM-E008` at the flow that makes it overflow.
fn cumulative(ex: &mut Explain, values: &[Decimal], m: Measure) -> Result<Vec<Decimal>> {
    let mut out: Vec<Decimal> = Vec::with_capacity(values.len());
    for (k, v) in values.iter().enumerate() {
        let (c, formula) = match out.last() {
            None => (*v, text(v).to_string()),
            Some(previous) => (
                num::add(*previous, *v)
                    .map_err(|_| error::beyond_range(&format!("/cash_flows/{k}"), m.size))?,
                format!("{} + {}", text(previous), text(v)),
            ),
        };
        let label = format!("Cumulative {}, t = {k}", m.what);
        ex.step(label, formula, c);
        out.push(c);
    }
    Ok(out)
}

/// The payback of `values` (R1): the first period `k` after the first negative cumulative value
/// at which the cumulative value is at least zero, interpolated as chosen; then the first later
/// period with a cumulative value below zero (R5). Writes its steps.
fn recovery(
    ex: &mut Explain,
    values: &[Decimal],
    interpolation: PaybackInterpolation,
    m: Measure,
) -> Result<Recovery> {
    let cumulative = cumulative(ex, values, m)?;
    let first_negative = cumulative
        .iter()
        .position(|c| c.is_sign_negative() && !c.is_zero());
    let k = first_negative.and_then(|first| {
        (first + 1..cumulative.len())
            .find(|&k| !cumulative[k].is_sign_negative() || cumulative[k].is_zero())
    });
    let Some(k) = k else {
        return Ok(Recovery {
            cumulative,
            period: None,
            negative_again: None,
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
                    text(cumulative[k])
                ),
                period,
            );
            period
        }
        PaybackInterpolation::Linear => {
            // (k − 1) + (−C_(k−1)) / V_k: one exact rational, rounded once (R20).
            let (before, value) = (cumulative[k - 1], values[k]);
            let exact = Exact::of(Decimal::from(k as u64 - 1)).add(
                &Exact::of(-before)
                    .div(&Exact::of(value))
                    .ok_or(FairmarkError::Internal(
                        "the flow of the period of recovery is zero",
                    ))?,
            );
            let period = match exact.round() {
                Rounded::Value(p) => p,
                Rounded::BelowPrecision => Decimal::ZERO,
                Rounded::BeyondRange => {
                    return Err(error::beyond_range("/cash_flows", m.size));
                }
            };
            ex.step(
                label,
                format!("{} + {} / {}", k - 1, text(-before), text(value)),
                period,
            );
            period
        }
    };
    let negative_again = (k + 1..cumulative.len())
        .find(|&j| cumulative[j].is_sign_negative() && !cumulative[j].is_zero())
        .map(|j| j as u32);
    Ok(Recovery {
        cumulative,
        period: Some(period),
        negative_again,
    })
}

/// The conventions and the entries of `diagnostics.not_computed` of a recovery (R3, R5).
fn report_recovery(ex: &mut Explain, r: &Recovery, m: Measure) {
    match (r.period, r.negative_again) {
        (None, _) => {
            let n = r.cumulative.len() - 1;
            let last = text(r.cumulative[n]);
            ex.convention(format!(
                "{} not recovered within the horizon: the cumulative {} is {last} at period {n}; \
                 the {} is null, never the horizon or zero",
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
            for field in [
                "cumulative_negative_again",
                "cumulative_negative_again_period",
            ] {
                ex.not_computed([NotComputed::not_applicable(
                    format!("/value/{}{field}", m.prefix),
                    format!(
                        "the {} is not recovered, so no period follows a recovery",
                        m.name
                    ),
                )]);
            }
        }
        (Some(_), Some(j)) => ex.convention(format!(
            "cumulative {} negative again in period {j} ({}) after the first recovery; the {} \
             is the first recovery",
            m.what,
            text(r.cumulative[j as usize]),
            m.name
        )),
        (Some(_), None) => {}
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
                .expected(["an outflow (a negative amount): the investment precedes its returns"]),
            );
        }
    }
    if let Some(rate) = input.rate {
        found.check(check_rate("/rate", rate));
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
    let plain = recovery(
        &mut ex,
        &input.cash_flows,
        input.interpolation,
        UNDISCOUNTED,
    )?;
    report_recovery(&mut ex, &plain, UNDISCOUNTED);
    let mut output = PaybackOutput {
        cumulative_cash_flows: plain.cumulative.clone(),
        payback_period: plain.period,
        recovered: plain.recovered(),
        cumulative_negative_again: plain.recovered().then_some(plain.negative_again.is_some()),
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
                 flow at the end of its period",
                text(rate)
            ));
            let series = discount_series(&mut ex, rate, &input.cash_flows)?;
            let discounted = recovery(
                &mut ex,
                &series.present_values,
                input.interpolation,
                DISCOUNTED,
            )?;
            report_recovery(&mut ex, &discounted, DISCOUNTED);
            series.blocks.report(&mut ex);
            output.discounted_recovered = Some(discounted.recovered());
            output.discounted_cumulative_negative_again = discounted
                .recovered()
                .then_some(discounted.negative_again.is_some());
            output.discounted_cumulative_negative_again_period = discounted.negative_again;
            output.discounted_payback_period = discounted.period;
            output.cumulative_present_values = Some(discounted.cumulative);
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
    found.check(check_rate("/rate", rate));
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
    ex.convention(
        "the NPV is the sum of every present value in the order of the flows, as tvm.npv adds \
         them; the present value of the future flows is summed apart, so NPV and PV_(1..n) − I_0 \
         may differ by one unit of the last digit",
    );
    let series = discount_series(&mut ex, input.rate, &input.cash_flows)?;
    let pvs = &series.present_values;
    let future = pvs[1..]
        .iter()
        .try_fold(Decimal::ZERO, |acc, pv| num::add(acc, *pv))
        .map_err(|_| error::beyond_range("/cash_flows", &["/rate"]))?;
    ex.step(
        "Present value of the future flows",
        "Σ present values, t = 1 to n",
        future,
    );
    let investment = -input.cash_flows[0];
    ex.step(
        "Initial investment",
        format!("−({})", text(input.cash_flows[0])),
        investment,
    );
    let index =
        num::div(future, investment).map_err(|_| error::beyond_range("/cash_flows", &["/rate"]))?;
    ex.step(
        "Profitability index",
        format!("{} / {}", text(future), text(investment)),
        index,
    );
    ex.step("Net present value", "Σ present values", series.total);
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
    let longest = MAX_PERIODS as usize + 1;
    if input.cash_flows.len() > longest {
        found.push(
            FairmarkError::InvalidInput(format!(
                "`/cash_flows` has {} flows: the annuity factor covers a life of at most \
                 {MAX_PERIODS} periods",
                input.cash_flows.len()
            ))
            .at("/cash_flows", Reason::Length)
            .expected([format!(
                "at most {longest} cash flows (a life of at most {MAX_PERIODS} periods)"
            )]),
        );
    }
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
    let series = discount_series(&mut ex, r, &input.cash_flows)?;
    let npv = series.total;
    ex.step("Net present value", "Σ present values", npv);
    let beyond = || error::beyond_range("/cash_flows", &["/rate"]);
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
                FairmarkError::Overflow(_) => error::beyond_range("/rate", &["/cash_flows"]),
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
