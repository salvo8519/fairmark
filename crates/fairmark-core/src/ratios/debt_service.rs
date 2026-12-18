//! `ratios.debt_service`: can the company service its debt? (SPEC-0007)

use crate::num::text;
use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    both_positive, defined_amount, given, nfp_totals, other_items_defaults, over_positive,
    require_definition, term, union, warn_defaults, BalanceBasis, Balances, Given, Missing,
    NfpComposition, NotComputedList, Ratio, RatioValue, MISSING_CONVENTION, NFP_CONVENTION,
};
use crate::diagnostics::{NotComputed, WarningCode};
use crate::error::{self, locate_overflow, rate_field, FairmarkError, Found, Reason, Result};
use crate::explain::{DefaultApplied, Explain};
use crate::method::Method;
use crate::num;
use crate::present_value::{self as shared, CompoundingFactor};
use crate::rates::{self, Compounding};

/// Flows of the period, in currency units. Every amount is optional: absent or null means not
/// given, and the ratios that need it are not computed (never taken as zero).
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DebtServiceIncome {
    /// EBITDA of the period, in currency units, as defined in `ebitda_definition` (the ratios
    /// on EBITDA need both).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub ebitda: Option<Decimal>,
    /// EBIT (operating result) of the period, in currency units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub ebit: Option<Decimal>,
    /// Interest expense of the period, in currency units, as defined in `interest_definition`
    /// (gross, or net of interest income); the interest covers need both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub interest: Option<Decimal>,
}

/// Balance-sheet amounts at one date.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DebtServiceBalances {
    /// Net financial position with its composition, in currency units. Absent or null: not
    /// given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub net_financial_position: Option<NfpComposition>,
}

/// One period of the loan schedule.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DebtPeriod {
    /// Cash flow available for debt service in the period, in currency units. Absent or null:
    /// not given; the DSCR of the period, the present value of CFADS and the LLCR are not
    /// computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub cfads: Option<Decimal>,
    /// Debt service (principal and interest) due in the period, in currency units. Absent or
    /// null: not given; the DSCR of the period is not computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub debt_service: Option<Decimal>,
}

/// The loan schedule from the calculation date to the final maturity.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DebtSchedule {
    /// Discount rate for the LLCR: the cost of debt per period of the schedule chosen by the
    /// analyst, as a decimal fraction (0.06 = 6% per period). Absent or null: not given; the
    /// present value of CFADS and the LLCR are not computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discount_rate: Option<Decimal>,
    /// Debt outstanding at the start of the first period, in currency units. Absent or null:
    /// not given; the LLCR is not computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub debt_outstanding: Option<Decimal>,
    /// Balance of the debt service reserve account at the valuation date, in currency units,
    /// added undiscounted to the LLCR numerator. Default: zero, no reserve account, reported
    /// when the LLCR has every other input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"), default = "no_reserve")]
    pub reserve_balance: Option<Decimal>,
    /// Periods 1..n, in order, up to the final maturity of the loan. At least one.
    pub periods: Vec<DebtPeriod>,
}

/// Input of `ratios.debt_service` (version 2). Only `balances` is required; each ratio is
/// computed when its own amounts are given (SPEC-0007 R7).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DebtServiceInput {
    /// Balances used by the ratios: `closing`, or `average` of opening and closing.
    pub balances: Balances,
    /// How EBITDA was measured, in words (for example "reported EBITDA, no adjustments");
    /// echoed in the conventions. Absent or null: the ratios on EBITDA are not computed; given
    /// blank: refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ebitda_definition: Option<String>,
    /// How interest was measured, in words (for example "gross interest expense" or "interest
    /// expense net of interest income"); echoed in the conventions. Absent or null: the interest
    /// covers are not computed; given blank: refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interest_definition: Option<String>,
    /// Flows of the period. Absent or null: no flow given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub income_statement: Option<DebtServiceIncome>,
    /// Balance sheet at the end of the period. Absent or null: no amount given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closing: Option<DebtServiceBalances>,
    /// Balance sheet at the start of the period, used with average balances; not used with
    /// closing balances. Absent with average balances: the net financial position is not
    /// computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening: Option<DebtServiceBalances>,
    /// Loan schedule for DSCR and LLCR. Absent: DSCR and LLCR are not defined and the other
    /// ratios are computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debt_schedule: Option<DebtSchedule>,
}

/// Output of `ratios.debt_service`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DebtServiceOutput {
    /// Net financial position used by the ratios, in currency units (positive for net debt);
    /// null when not computed.
    pub net_financial_position: Option<Decimal>,
    /// EBIT / interest, multiple.
    pub interest_cover_ebit: RatioValue,
    /// EBITDA / interest, multiple.
    pub interest_cover_ebitda: RatioValue,
    /// Net financial position / EBITDA, multiple.
    pub nfp_to_ebitda: RatioValue,
    /// CFADS / debt service of each period, multiple, in the order of the schedule; empty when
    /// no debt schedule is given.
    pub dscr: Vec<RatioValue>,
    /// Present value of the CFADS of every period at the calculation date, in currency units;
    /// null when no debt schedule is given or when it is not computed.
    pub pv_cfads: Option<Decimal>,
    /// (Present value of CFADS + reserve balance) / debt outstanding, multiple.
    pub llcr: RatioValue,
}

pub(crate) const NO_SCHEDULE: &str = "no debt schedule given";

/// Zero, the default `reserve_balance` when the LLCR has every other input (R13), declared as
/// the schema `default` of the field (ADR 0014 G3).
fn no_reserve() -> Option<Decimal> {
    Some(Decimal::ZERO)
}

const RATE_POINTER: &str = "/debt_schedule/discount_rate";
const RESERVE_POINTER: &str = "/debt_schedule/reserve_balance";
const PERIODS_POINTER: &str = "/debt_schedule/periods";

/// The ratios beyond the decimal range: their entries and one convention line (decision D27).
fn report_beyond(ex: &mut Explain, beyond: Vec<NotComputed>) {
    if !beyond.is_empty() {
        ex.convention(error::ratios_not_computed_convention(beyond.len()));
        ex.not_computed(beyond);
    }
}

/// A ratio whose quotient exceeds the decimal range (SPEC-0015 decision D27): `null`, with one
/// `out_of_range` entry at `output` naming `inputs`, added to `beyond`; every other result is
/// returned unchanged.
fn in_range(
    value: Result<RatioValue>,
    output: &str,
    label: &str,
    inputs: &[&str],
    beyond: &mut Vec<NotComputed>,
) -> Result<RatioValue> {
    match value {
        Err(FairmarkError::Overflow(_)) => {
            beyond.push(NotComputed::out_of_range(
                format!("/value{output}"),
                error::ratio_not_computed_reason(label),
                inputs,
            ));
            Ok(RatioValue::beyond_range())
        }
        other => other,
    }
}

/// The documented defaults of an input (R13): `other_items` of each net financial position read,
/// and `reserve_balance` when the LLCR has every other input (rate, every CFADS, debt
/// outstanding). The reserve default is reported, not written into the input, so the hash is
/// unchanged and a reserve given as zero stays distinct (SPEC-0001 Decision 25).
fn defaults(input: &DebtServiceInput) -> Vec<DefaultApplied> {
    fn nfp(b: &Option<DebtServiceBalances>) -> Option<&NfpComposition> {
        b.as_ref().and_then(|b| b.net_financial_position.as_ref())
    }
    let opening = match input.balances {
        Balances::Average => nfp(&input.opening),
        Balances::Closing => None,
    };
    let mut out = other_items_defaults([("closing", nfp(&input.closing)), ("opening", opening)]);
    if let Some(s) = &input.debt_schedule {
        if s.reserve_balance.is_none()
            && s.discount_rate.is_some()
            && s.debt_outstanding.is_some()
            && s.periods.iter().all(|p| p.cfads.is_some())
        {
            out.push(DefaultApplied::new(
                RESERVE_POINTER,
                serde_json::json!("0"),
                "no reserve balance given: no debt service reserve account, nothing is added to \
                 the LLCR numerator",
            ));
        }
    }
    out
}

/// Every input check of `ratios.debt_service`, before any ratio is computed.
fn check_debt_service(input: &DebtServiceInput) -> Result<()> {
    // Every input error is reported (ADR 0014 G5), in the order of the checks.
    let mut found = Found::new();
    if input
        .debt_schedule
        .as_ref()
        .is_some_and(|s| s.periods.is_empty())
    {
        found.push(
            FairmarkError::EmptyCashFlows
                .at(PERIODS_POINTER, Reason::Length)
                .fix("give at least one period, or leave out `debt_schedule`"),
        );
    }
    // A rate given is checked whatever else is given (ADR 0014 G10.3): present and invalid is
    // an error, also when the present value of CFADS is not computed.
    if let Some(r) = input.debt_schedule.as_ref().and_then(|s| s.discount_rate) {
        found.check(
            rates::check_rate(r, Compounding::Annual).map_err(rate_field(RATE_POINTER, None)),
        );
    }
    found.check(require_definition(
        "ebitda_definition",
        input.ebitda_definition.as_deref(),
    ));
    found.check(require_definition(
        "interest_definition",
        input.interest_definition.as_deref(),
    ));
    found.finish()
}

pub fn debt_service(input: &DebtServiceInput) -> Result<(DebtServiceOutput, Explain)> {
    check_debt_service(input)?;
    let defaults = defaults(input);
    let mut ex = Explain::new(
        "interest cover = EBIT (or EBITDA) / interest; NFP / EBITDA; DSCR_t = CFADS_t / debt \
         service_t; LLCR = (Σ CFADS_t / (1 + r)^t + reserve balance) / debt outstanding",
    );
    let ebitda_definition = input.ebitda_definition.as_deref();
    let interest_definition = input.interest_definition.as_deref();
    let basis = BalanceBasis::new(input.balances, input.opening.is_some(), &mut ex);
    let is = input.income_statement.clone().unwrap_or_default();
    for (what, definition, amount) in [
        ("EBITDA", ebitda_definition, is.ebitda),
        ("interest", interest_definition, is.interest),
    ] {
        match definition {
            Some(d) => ex.convention(format!("{what} as given: {d}")),
            None if amount.is_some() => ex.convention(format!(
                "{what} given without {}_definition: the ratios on {what} are not computed",
                what.to_lowercase()
            )),
            None => {}
        }
    }
    ex.convention(NFP_CONVENTION);
    warn_defaults(&mut ex, &defaults, "/other_items");
    ex.convention("debt service as given");
    ex.convention("a ratio with a zero denominator is not defined");
    ex.convention(
        "not meaningful, so not defined: an interest cover when interest or its numerator (EBIT \
         or EBITDA) is zero or negative; NFP / EBITDA when EBITDA is zero or negative; DSCR \
         when debt service is zero or negative; LLCR when debt outstanding is zero or negative",
    );
    ex.convention(MISSING_CONVENTION);

    // An amount beyond the decimal range names its inputs (SPEC-0015 decision D27); a ratio
    // beyond it is `null` and listed in `beyond`.
    let nfp_fields: &[&str] = if basis.is_average() {
        &[
            "/closing/net_financial_position",
            "/opening/net_financial_position",
        ]
    } else {
        &["/closing/net_financial_position"]
    };
    let nfp_beyond = locate_overflow(nfp_fields[0], &nfp_fields[1..]);
    let mut beyond = Vec::new();
    let (closing_nfp, opening_nfp) = nfp_totals(
        &basis,
        &mut ex,
        input
            .closing
            .as_ref()
            .and_then(|c| c.net_financial_position.as_ref()),
        input
            .opening
            .as_ref()
            .and_then(|o| o.net_financial_position.as_ref()),
    )
    .map_err(&nfp_beyond)?;
    let nfp = basis
        .resolve(&mut ex, "net financial position", closing_nfp, opening_nfp)
        .map_err(&nfp_beyond)?;

    let interest = defined_amount(
        "interest",
        is.interest,
        "/income_statement/interest",
        interest_definition,
        "/interest_definition",
    );
    let ebitda = defined_amount(
        "EBITDA",
        is.ebitda,
        "/income_statement/ebitda",
        ebitda_definition,
        "/ebitda_definition",
    );
    let ebit = given("EBIT", is.ebit, "/income_statement/ebit");
    let interest_cover_ebit = in_range(
        both_positive("Interest cover, EBIT", "EBIT / interest", &ebit, &interest)
            .evaluate(&mut ex),
        "/interest_cover_ebit",
        "interest cover, EBIT",
        &["/income_statement/ebit", "/income_statement/interest"],
        &mut beyond,
    )?;
    let interest_cover_ebitda = in_range(
        both_positive(
            "Interest cover, EBITDA",
            "EBITDA / interest",
            &ebitda,
            &interest,
        )
        .evaluate(&mut ex),
        "/interest_cover_ebitda",
        "interest cover, EBITDA",
        &["/income_statement/ebitda", "/income_statement/interest"],
        &mut beyond,
    )?;
    let nfp_inputs: Vec<&str> = nfp_fields
        .iter()
        .copied()
        .chain(["/income_statement/ebitda"])
        .collect();
    let nfp_to_ebitda = in_range(
        over_positive(
            "NFP / EBITDA",
            "net financial position / EBITDA",
            &nfp,
            &ebitda,
        )
        .evaluate(&mut ex),
        "/nfp_to_ebitda",
        "NFP / EBITDA",
        &nfp_inputs,
        &mut beyond,
    )?;

    let mut nc = NotComputedList::default();
    let net_financial_position = nc.amount("/net_financial_position", &nfp);
    let interest_cover_ebit = nc.ratio("/interest_cover_ebit", interest_cover_ebit);
    let interest_cover_ebitda = nc.ratio("/interest_cover_ebitda", interest_cover_ebitda);
    let nfp_to_ebitda = nc.ratio("/nfp_to_ebitda", nfp_to_ebitda);

    let Some(schedule) = &input.debt_schedule else {
        ex.convention(format!("DSCR and LLCR not defined: {NO_SCHEDULE}"));
        let no_schedule = Missing::from(["/debt_schedule".to_owned()]);
        nc.push("/pv_cfads", &no_schedule);
        nc.observe(&no_schedule);
        let llcr = RatioValue::block_not_given(NO_SCHEDULE, "/debt_schedule");
        let llcr = nc.ratio("/llcr", llcr);
        ex.not_computed(nc.finish(DebtService::ID)?);
        report_beyond(&mut ex, beyond);
        return Ok((
            DebtServiceOutput {
                net_financial_position,
                interest_cover_ebit,
                interest_cover_ebitda,
                nfp_to_ebitda,
                dscr: Vec::new(),
                pv_cfads: None,
                llcr,
            },
            ex,
        ));
    };
    let n = schedule.periods.len();
    let rate = given(
        "discount rate",
        schedule.discount_rate,
        "/debt_schedule/discount_rate",
    );
    let cfads: Vec<Given> = schedule
        .periods
        .iter()
        .enumerate()
        .map(|(i, p)| given("CFADS", p.cfads, &format!("{PERIODS_POINTER}/{i}/cfads")))
        .collect();
    let pv_missing = union(std::iter::once(&rate).chain(&cfads));
    match schedule.discount_rate {
        Some(r) => ex.convention(format!(
            "CFADS discounted at the end of each period at {r} per period, the cost of debt \
             chosen by the analyst",
            r = text(r)
        )),
        None => ex.convention(
            "discount rate not given: the present value of CFADS and the LLCR are not computed",
        ),
    }
    ex.convention(format!(
        "LLCR over the {n} periods of the schedule, debt outstanding at the start of the first \
         period"
    ));
    match schedule.reserve_balance {
        Some(reserve) => ex.convention(format!(
            "reserve balance {reserve} added undiscounted to the LLCR numerator",
            reserve = text(reserve)
        )),
        None if defaults.iter().any(|d| d.pointer == RESERVE_POINTER) => ex.warn(
            WarningCode::NoReserveBalance,
            Some(RESERVE_POINTER.to_owned()),
            format!(
                "no reserve balance given (`{RESERVE_POINTER}`): nothing is added to the present \
                 value of CFADS, so the LLCR assumes no debt service reserve account; give the \
                 reserve balance, or 0 for none"
            ),
        ),
        None => ex.convention("no reserve balance given: LLCR on CFADS only"),
    }

    let mut dscr = Vec::with_capacity(n);
    let mut pv = Decimal::ZERO;
    let mut present_values = Vec::with_capacity(n);
    for (i, p) in schedule.periods.iter().enumerate() {
        let t = i + 1;
        let label = format!("DSCR, period {t}");
        let ratio = over_positive(
            "DSCR",
            "CFADS / debt service",
            &cfads[i],
            &given(
                "debt service",
                p.debt_service,
                &format!("{PERIODS_POINTER}/{i}/debt_service"),
            ),
        );
        let output = format!("/dscr/{i}");
        let value = in_range(
            Labelled(&label, &ratio).evaluate(&mut ex),
            &output,
            &label,
            &[
                &format!("{PERIODS_POINTER}/{i}/cfads"),
                &format!("{PERIODS_POINTER}/{i}/debt_service"),
            ],
            &mut beyond,
        )?;
        dscr.push(nc.ratio(&output, value));
        let (Some(r), Some(flow), true) = (schedule.discount_rate, p.cfads, pv_missing.is_empty())
        else {
            continue;
        };
        // The flow divided by its compounding factor (1 + r)^t, rounded once (SPEC-0015 R5).
        let factor = CompoundingFactor::periodic(r, Decimal::from(t as u64))
            .map_err(|e| rate_field(RATE_POINTER, None)(e.into()))?;
        let pv_t = shared::present_value(flow, &factor).map_err(locate_overflow(
            &format!("{PERIODS_POINTER}/{i}/cfads"),
            &[RATE_POINTER],
        ))?;
        shared::step(
            &mut ex,
            format!("Present value of CFADS, period {t}"),
            &shared::Reported {
                formula: format!("CFADS / (1 + r)^{t} = {}", pv_t.formula),
                ..pv_t.clone()
            },
        );
        let pv_t = pv_t.value;
        pv = num::add(pv, pv_t).map_err(locate_overflow(PERIODS_POINTER, &[RATE_POINTER]))?;
        present_values.push(text(pv_t).to_string());
    }
    let pv_cfads: Given = if pv_missing.is_empty() {
        ex.step(
            "Present value of CFADS",
            format!("Σ PV CFADS_t = {}", present_values.join(" + ")),
            pv,
        );
        term("present value of CFADS", pv)
    } else {
        Err(pv_missing)
    };
    let (numerator, formula) = match (schedule.reserve_balance, &pv_cfads) {
        (Some(reserve), Ok(pv)) => {
            let total = num::add(pv.value, reserve).map_err(locate_overflow(
                RESERVE_POINTER,
                &[PERIODS_POINTER, RATE_POINTER],
            ))?;
            ex.step(
                "Present value of CFADS and reserve balance",
                format!(
                    "present value of CFADS + reserve balance = {} + {reserve}",
                    text(pv.value),
                    reserve = text(reserve)
                ),
                total,
            );
            (
                term("present value of CFADS and reserve balance", total),
                "(present value of CFADS + reserve balance) / debt outstanding",
            )
        }
        (Some(_), Err(_)) => (
            pv_cfads.clone(),
            "(present value of CFADS + reserve balance) / debt outstanding",
        ),
        (None, _) => (
            pv_cfads.clone(),
            "present value of CFADS / debt outstanding",
        ),
    };
    let llcr_inputs: Vec<&str> = [PERIODS_POINTER, RATE_POINTER]
        .into_iter()
        .chain(schedule.reserve_balance.map(|_| RESERVE_POINTER))
        .chain(["/debt_schedule/debt_outstanding"])
        .collect();
    let llcr = in_range(
        over_positive(
            "LLCR",
            formula,
            &numerator,
            &given(
                "debt outstanding",
                schedule.debt_outstanding,
                "/debt_schedule/debt_outstanding",
            ),
        )
        .evaluate(&mut ex),
        "/llcr",
        "LLCR",
        &llcr_inputs,
        &mut beyond,
    )?;
    let pv_cfads = nc.amount("/pv_cfads", &pv_cfads);
    let llcr = nc.ratio("/llcr", llcr);

    ex.not_computed(nc.finish(DebtService::ID)?);
    report_beyond(&mut ex, beyond);
    Ok((
        DebtServiceOutput {
            net_financial_position,
            interest_cover_ebit,
            interest_cover_ebitda,
            nfp_to_ebitda,
            dscr,
            pv_cfads,
            llcr,
        },
        ex,
    ))
}

/// A ratio under a label built at run time ("DSCR, period 3").
struct Labelled<'a, R: Ratio>(&'a str, &'a R);

impl<R: Ratio> Ratio for Labelled<'_, R> {
    fn label(&self) -> &str {
        self.0
    }
    fn formula(&self) -> &str {
        self.1.formula()
    }
    fn numerator(&self) -> &Given {
        self.1.numerator()
    }
    fn denominator(&self) -> &Given {
        self.1.denominator()
    }
    fn days(&self) -> Option<Decimal> {
        self.1.days()
    }
    fn needs_positive_denominator(&self) -> bool {
        self.1.needs_positive_denominator()
    }
    fn needs_positive_numerator(&self) -> bool {
        self.1.needs_positive_numerator()
    }
}

/// `ratios.debt_service`: see the methodology page.
pub struct DebtService;

impl Method for DebtService {
    const ID: &'static str = "ratios.debt_service";
    const TITLE: &'static str = "Ratios — debt service";
    const DESCRIPTION: &'static str =
        "Interest cover on EBIT and EBITDA, net financial position to EBITDA, DSCR per period \
        and LLCR on a loan schedule with an explicit discount rate. Every amount is optional: a \
        ratio whose amounts are not all given is null and listed in diagnostics.not_computed \
        with the inputs it lacks; a ratio that is not meaningful is null, with the reason in \
        diagnostics.not_computed (not_defined).";
    const VERSION: &'static str = "5";
    type Input = DebtServiceInput;
    type Output = DebtServiceOutput;

    fn validate(input: &Self::Input, _defaults: &[crate::explain::DefaultApplied]) -> Result<()> {
        check_debt_service(input)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        debt_service(input)
    }

    fn apply_defaults(input: &mut Self::Input) -> Vec<DefaultApplied> {
        defaults(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(v: i64) -> Option<Decimal> {
        Some(Decimal::from(v))
    }

    fn input() -> DebtServiceInput {
        DebtServiceInput {
            balances: Balances::Closing,
            ebitda_definition: Some("reported".into()),
            interest_definition: Some("gross interest expense".into()),
            income_statement: Some(DebtServiceIncome {
                ebitda: d(800),
                ebit: d(500),
                interest: d(100),
            }),
            closing: Some(DebtServiceBalances {
                net_financial_position: Some(NfpComposition {
                    gross_debt: d(2200),
                    cash: d(300),
                    other_items: Some(vec![]),
                }),
            }),
            opening: None,
            debt_schedule: Some(DebtSchedule {
                discount_rate: Some(Decimal::ZERO),
                debt_outstanding: d(500),
                reserve_balance: None,
                periods: vec![
                    DebtPeriod {
                        cfads: d(120),
                        debt_service: d(0),
                    },
                    DebtPeriod {
                        cfads: d(150),
                        debt_service: d(100),
                    },
                ],
            }),
        }
    }

    fn schedule(i: &mut DebtServiceInput) -> &mut DebtSchedule {
        i.debt_schedule.as_mut().unwrap()
    }

    #[test]
    fn a_period_without_debt_service_is_not_defined_and_the_others_are_computed() {
        let (out, _) = debt_service(&input()).unwrap();
        assert_eq!(
            out.dscr[0].not_defined.as_deref(),
            Some("debt service is zero")
        );
        assert_eq!(out.dscr[1].value, Some(Decimal::new(15, 1)));
        // At a zero rate the present value is the plain sum of CFADS.
        assert_eq!(out.pv_cfads, d(270));
        assert_eq!(out.llcr.value, Some(Decimal::new(54, 2)));
    }

    #[test]
    fn zero_debt_outstanding_leaves_llcr_not_defined() {
        let mut i = input();
        schedule(&mut i).debt_outstanding = Some(Decimal::ZERO);
        let (out, _) = debt_service(&i).unwrap();
        assert_eq!(
            out.llcr.not_defined.as_deref(),
            Some("debt outstanding is zero")
        );
    }

    #[test]
    fn present_value_steps_show_the_numbers() {
        let mut i = input();
        schedule(&mut i).discount_rate = Some(Decimal::new(25, 2));
        let (_, ex) = debt_service(&i).unwrap();
        let step = ex
            .steps
            .iter()
            .find(|s| s.label == "Present value of CFADS, period 1")
            .unwrap();
        assert_eq!(step.formula, "CFADS / (1 + r)^1 = 120 / (1 + 0.25)");
        let sum = ex
            .steps
            .iter()
            .find(|s| s.label == "Present value of CFADS")
            .unwrap();
        assert_eq!(sum.formula, "Σ PV CFADS_t = 96 + 96");
    }

    #[test]
    fn blank_interest_definition_is_refused() {
        let mut i = input();
        i.interest_definition = Some(String::new());
        assert_eq!(debt_service(&i).unwrap_err().code(), "FM-E001");
    }

    #[test]
    fn without_a_schedule_dscr_and_llcr_are_not_defined() {
        let mut i = input();
        i.debt_schedule = None;
        let (out, ex) = debt_service(&i).unwrap();
        assert!(out.dscr.is_empty());
        assert_eq!(out.pv_cfads, None);
        assert_eq!(
            out.llcr.not_defined.as_deref(),
            Some("no debt schedule given")
        );
        assert!(out.interest_cover_ebit.value.is_some());
        let listed: Vec<_> = ex
            .diagnostics()
            .not_computed
            .iter()
            .map(|e| e.pointer.as_str())
            .collect();
        assert_eq!(listed, ["/value/pv_cfads", "/value/llcr"]);
    }

    #[test]
    fn a_missing_cfads_leaves_its_dscr_the_present_value_and_llcr_not_computed() {
        let mut i = input();
        schedule(&mut i).periods[1].cfads = None;
        let (out, ex) = debt_service(&i).unwrap();
        assert_eq!(out.pv_cfads, None);
        assert_eq!(out.llcr.value, None);
        let listed: Vec<_> = ex
            .diagnostics()
            .not_computed
            .iter()
            .filter(|e| e.reason_code == crate::diagnostics::ReasonCode::MissingInput)
            .map(|e| e.pointer.as_str())
            .collect();
        assert_eq!(listed, ["/value/dscr/1", "/value/pv_cfads", "/value/llcr"]);
        assert!(!ex
            .steps
            .iter()
            .any(|s| s.label.starts_with("Present value")));
        assert_eq!(
            out.dscr[0].not_defined.as_deref(),
            Some("debt service is zero")
        );
    }

    #[test]
    fn interest_without_its_definition_leaves_the_covers_not_computed() {
        let mut i = input();
        i.interest_definition = None;
        let (out, ex) = debt_service(&i).unwrap();
        assert_eq!(out.interest_cover_ebit.value, None);
        assert_eq!(
            ex.diagnostics().not_computed[0].missing_any_of,
            [["/interest_definition"]]
        );
        assert!(out.nfp_to_ebitda.value.is_some());
    }

    #[test]
    fn reserve_balance_is_added_undiscounted() {
        let mut i = input();
        schedule(&mut i).reserve_balance = d(30);
        let (out, _) = debt_service(&i).unwrap();
        assert_eq!(out.llcr.value, Some(Decimal::new(6, 1)));
    }

    #[test]
    fn not_meaningful_signs() {
        let mut i = input();
        let is = i.income_statement.as_mut().unwrap();
        is.ebit = d(-50);
        is.ebitda = Some(Decimal::ZERO);
        schedule(&mut i).periods[0].debt_service = d(-10);
        schedule(&mut i).debt_outstanding = d(-1);
        let (out, _) = debt_service(&i).unwrap();
        assert_eq!(
            out.interest_cover_ebit.not_defined.as_deref(),
            Some("EBIT is negative (-50)")
        );
        assert_eq!(
            out.interest_cover_ebitda.not_defined.as_deref(),
            Some("EBITDA is zero")
        );
        assert_eq!(
            out.nfp_to_ebitda.not_defined.as_deref(),
            Some("EBITDA is zero")
        );
        assert_eq!(
            out.dscr[0].not_defined.as_deref(),
            Some("debt service is negative (-10)")
        );
        assert_eq!(
            out.llcr.not_defined.as_deref(),
            Some("debt outstanding is negative (-1)")
        );
    }
}
