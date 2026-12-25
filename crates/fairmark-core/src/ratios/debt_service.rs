//! `ratios.debt_service`: can the company service its debt? (SPEC-0007)

use crate::num::{operand, text, totals_convention};
use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    amounts_given, both_positive, defined_amount, exact_term, given, nfp_balance, nfp_defaults,
    over_positive, ratio_conventions, require_definition, union, warn_defaults, BalanceBasis,
    Balances, Given, Labelled, Missing, NfpComposition, NotComputedList, Ratio, RatioValue,
    WithNfp, MISSING_CONVENTION, NFP_CONVENTION,
};
use crate::diagnostics::WarningCode;
use crate::error::{
    amount_beyond, locate_overflow, rate_field, FairmarkError, Found, Reason, Result,
};
use crate::explain::{DefaultApplied, Explain};
use crate::method::Method;
use crate::present_value::{self as shared, CompoundingFactor};
use crate::rates::{self, Compounding};
use crate::wide::Exact;

/// Flows of the period, in currency units. Every amount is optional: absent or null means not
/// given, and the ratios that need it are not computed (never taken as zero).
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DebtServiceIncome {
    /// EBITDA of the period, in currency units, as defined in `ebitda_definition` (the ratios
    /// on EBITDA need both). Positive by nature as the denominator of NFP / EBITDA, and as the
    /// numerator of its interest cover: zero or negative leaves both not defined.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub ebitda: Option<Decimal>,
    /// EBIT (operating result) of the period, in currency units. Zero or negative leaves the
    /// EBIT interest cover not defined.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub ebit: Option<Decimal>,
    /// Interest expense of the period, in currency units, as defined in `interest_definition`
    /// (gross, or net of interest income); the interest covers need both. Positive by nature:
    /// zero or negative leaves both interest covers not defined.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub interest: Option<Decimal>,
}

/// Balance-sheet amounts at one date.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DebtServiceBalances {
    /// Net financial position with its composition, in currency units; positive for net debt,
    /// negative for net cash, used with its sign as the numerator of NFP / EBITDA. Absent or
    /// null: not given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub net_financial_position: Option<NfpComposition>,
}

/// One period of the loan schedule.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DebtPeriod {
    /// Cash flow available for debt service in the period, in currency units. An income amount,
    /// used with its sign: a negative CFADS gives a negative DSCR and lowers the LLCR. Absent or
    /// null: not given; the DSCR of the period, the present value of CFADS and the LLCR are not
    /// computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub cfads: Option<Decimal>,
    /// Debt service (principal and interest) due in the period, in currency units. Positive by
    /// nature: zero or negative leaves the DSCR of the period not defined. Absent or null: not
    /// given; the DSCR of the period is not computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub debt_service: Option<Decimal>,
}

/// The loan schedule from the valuation date, the start of its first period, to the final
/// maturity.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DebtSchedule {
    /// Discount rate for the LLCR: the cost of debt per period of the schedule chosen by the
    /// analyst, as a decimal fraction (0.06 = 6% per period). Absent or null: not given; the
    /// present value of CFADS and the LLCR are not computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discount_rate: Option<Decimal>,
    /// Debt outstanding at the valuation date, the start of the first period, in currency
    /// units. Positive by nature: zero or negative leaves the LLCR not defined. Absent or null:
    /// not given; the LLCR is not computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub debt_outstanding: Option<Decimal>,
    /// Balance of the debt service reserve account at the valuation date, the start of the
    /// first period, in currency units, added undiscounted to the LLCR numerator, with its
    /// sign. Default: zero, no reserve account, reported in `meta.defaults_applied` with a
    /// warning (`FM-W014`) when the discount rate, every CFADS and the debt outstanding are
    /// given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"), default = "no_reserve")]
    pub reserve_balance: Option<Decimal>,
    /// Periods 1..n, in order, up to the final maturity of the loan. At least one: an empty
    /// list is refused (`FM-E002`).
    pub periods: Vec<DebtPeriod>,
}

/// Input of `ratios.debt_service`. Only `balances` is required; each ratio is computed when its
/// own amounts are given (SPEC-0007 R7).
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
    /// closing balances. Absent with average balances: the net financial position and NFP /
    /// EBITDA are not computed, and the input is refused (`FM-E027`) when no other ratio can be
    /// computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening: Option<DebtServiceBalances>,
    /// Loan schedule for DSCR and LLCR. Absent or null: not given; `dscr` is empty, the present
    /// value of CFADS and the LLCR are not computed (listed with `/debt_schedule`), and the
    /// other ratios are computed.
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
    /// the debt schedule is not given.
    pub dscr: Vec<RatioValue>,
    /// Present value of the CFADS of every period at the valuation date, the start of the first
    /// period, in currency units; null when the debt schedule is not given or when it is not
    /// computed.
    pub pv_cfads: Option<Decimal>,
    /// (Present value of CFADS + reserve balance) / debt outstanding, multiple.
    pub llcr: RatioValue,
}

pub(crate) const NO_SCHEDULE: &str = "debt schedule not given";

/// Zero, the default `reserve_balance` when the LLCR has every other input (R13), declared as
/// the schema `default` of the field (ADR 0014 G3).
fn no_reserve() -> Option<Decimal> {
    Some(Decimal::ZERO)
}

const RATE_POINTER: &str = "/debt_schedule/discount_rate";
const RESERVE_POINTER: &str = "/debt_schedule/reserve_balance";
const PERIODS_POINTER: &str = "/debt_schedule/periods";

impl WithNfp for DebtServiceBalances {
    fn nfp(&self) -> Option<&NfpComposition> {
        self.net_financial_position.as_ref()
    }
}

/// The documented defaults of an input (R13): `other_items` of each net financial position read,
/// and `reserve_balance` when the LLCR has every other input (rate, every CFADS, debt
/// outstanding). The reserve default is reported, not written into the input, so the hash is
/// unchanged and a reserve given as zero stays distinct (SPEC-0001 Decision 25).
fn defaults(input: &DebtServiceInput) -> Vec<DefaultApplied> {
    let mut out = nfp_defaults(
        input.balances,
        input.closing.as_ref(),
        input.opening.as_ref(),
    );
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
            FairmarkError::EmptyPeriods(
                "`/debt_schedule/periods` is empty: the debt schedule has no period, and DSCR \
                 and LLCR need at least one",
            )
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
    ratio_conventions(
        &mut ex,
        &["interest", "EBITDA", "debt service", "debt outstanding"],
        &["EBIT and EBITDA (interest covers)"],
    );
    ex.convention(MISSING_CONVENTION);

    // An amount beyond the decimal range names its inputs (SPEC-0015 decision D27, R18); a
    // ratio beyond it is `null` and listed `out_of_range` (R18).
    let nfp = nfp_balance(
        &basis,
        &mut ex,
        super::nfp_of(input.closing.as_ref()),
        super::nfp_of(input.opening.as_ref()),
    )?;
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
    let interest_cover_ebit =
        both_positive("Interest cover, EBIT", "EBIT / interest", &ebit, &interest)
            .evaluate(&mut ex)?;
    let interest_cover_ebitda = both_positive(
        "Interest cover, EBITDA",
        "EBITDA / interest",
        &ebitda,
        &interest,
    )
    .evaluate(&mut ex)?;
    let nfp_to_ebitda = over_positive(
        "NFP / EBITDA",
        "net financial position / EBITDA",
        &nfp,
        &ebitda,
    )
    .evaluate(&mut ex)?;

    let mut nc = NotComputedList::default();
    let net_financial_position = nc.amount("/net_financial_position", &nfp)?;
    let interest_cover_ebit = nc.ratio("/interest_cover_ebit", interest_cover_ebit);
    let interest_cover_ebitda = nc.ratio("/interest_cover_ebitda", interest_cover_ebitda);
    let nfp_to_ebitda = nc.ratio("/nfp_to_ebitda", nfp_to_ebitda);

    let Some(schedule) = &input.debt_schedule else {
        ex.convention(format!("DSCR and LLCR not computed: {NO_SCHEDULE}"));
        let no_schedule = Missing::from(["/debt_schedule".to_owned()]);
        nc.push("/pv_cfads", &no_schedule);
        nc.observe(&no_schedule);
        let llcr = RatioValue::block_not_given(NO_SCHEDULE, "/debt_schedule");
        let llcr = nc.ratio("/llcr", llcr);
        nc.report(&mut ex, DebtService::ID, amounts_given(input))?;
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
            "CFADS discounted to the valuation date, the start of the first period, at the end \
             of each period at {r} per period, the cost of debt chosen by the analyst",
            r = text(r)
        )),
        None => ex.convention(
            "discount rate not given: the present value of CFADS and the LLCR are not computed",
        ),
    }
    ex.convention(format!(
        "LLCR over the {n} periods of the schedule, debt outstanding at the valuation date, the \
         start of the first period"
    ));
    let debt_outstanding = given(
        "debt outstanding",
        schedule.debt_outstanding,
        "/debt_schedule/debt_outstanding",
    );
    let llcr_not_defined =
        matches!(&debt_outstanding, Ok(t) if t.value.is_some_and(|v| v <= Decimal::ZERO));
    match schedule.reserve_balance {
        Some(reserve) => ex.convention(format!(
            "reserve balance {reserve} added undiscounted to the LLCR numerator",
            reserve = text(reserve)
        )),
        None if defaults.iter().any(|d| d.pointer == RESERVE_POINTER) => ex.warn(
            WarningCode::NoReserveBalance,
            Some(RESERVE_POINTER.to_owned()),
            reserve_warning(llcr_not_defined),
        ),
        None => ex.convention("no reserve balance given: LLCR on CFADS only"),
    }

    let mut dscr = Vec::with_capacity(n);
    // The present values shown, one a period, for their total (Decision 34 of SPEC-0001).
    let mut present_values: Vec<Decimal> = Vec::with_capacity(n);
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
        let value = Labelled(&label, &ratio).evaluate(&mut ex)?;
        dscr.push(nc.ratio(&format!("/dscr/{i}"), value));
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
        present_values.push(pv_t.value);
    }
    let pv_inputs = vec![PERIODS_POINTER.to_owned(), RATE_POINTER.to_owned()];
    let pv_cfads: Given = if pv_missing.is_empty() {
        // The totals rule (SPEC-0001 Decision 34): the exact sum of the present values shown,
        // rounded once, so that adding the lines of the step gives its value.
        ex.convention(totals_convention(
            "the present value of CFADS, the sum of the present values of the periods",
        ));
        let lines: Vec<String> = present_values.iter().map(|v| operand(*v)).collect();
        let sum = exact_term(
            "present value of CFADS",
            Exact::sum(present_values.iter().copied()),
            pv_inputs.clone(),
            amount_beyond!("present value of CFADS"),
        )
        .expressed(lines.join(" + "));
        if let Some(value) = sum.value {
            ex.step(
                "Present value of CFADS",
                format!(
                    "Σ PV CFADS_t = {} (the present values shown added exactly, rounded once)",
                    lines.join(" + ")
                ),
                value,
            );
        }
        Ok(sum)
    } else {
        Err(pv_missing)
    };
    let (numerator, formula) = match (schedule.reserve_balance, &pv_cfads) {
        (Some(reserve), Ok(pv)) => {
            let mut inputs = pv_inputs;
            inputs.push(RESERVE_POINTER.to_owned());
            let substituted = format!("{} + {}", pv.operand(), operand(reserve));
            let total = exact_term(
                "present value of CFADS and reserve balance",
                pv.exact.add(&Exact::of(reserve)),
                inputs,
                amount_beyond!("present value of CFADS and reserve balance"),
            )
            .expressed(substituted.clone());
            if let Some(value) = total.value {
                ex.step(
                    "Present value of CFADS and reserve balance",
                    format!("present value of CFADS + reserve balance = {substituted}"),
                    value,
                );
            }
            (
                Ok(total),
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
    let llcr = over_positive("LLCR", formula, &numerator, &debt_outstanding).evaluate(&mut ex)?;
    let pv_cfads = nc.amount("/pv_cfads", &pv_cfads)?;
    let llcr = nc.ratio("/llcr", llcr);

    nc.report(&mut ex, DebtService::ID, amounts_given(input))?;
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

/// The text of `FM-W014` (R13, R24): when the LLCR is not defined (debt outstanding zero or
/// negative) the assumption of no reserve account changes no number.
fn reserve_warning(llcr_not_defined: bool) -> String {
    let effect = if llcr_not_defined {
        "no debt service reserve account is assumed, but the LLCR is not defined (debt \
         outstanding is zero or negative), so the assumption changes no number"
    } else {
        "nothing is added to the present value of CFADS, so the LLCR assumes no debt service \
         reserve account"
    };
    format!(
        "no reserve balance given (`{RESERVE_POINTER}`): {effect}; give the reserve balance, or \
         0 for none"
    )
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
    const VERSION: &'static str = "6";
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
        assert_eq!(
            sum.formula,
            "Σ PV CFADS_t = 96 + 96 (the present values shown added exactly, rounded once)"
        );
    }

    #[test]
    fn blank_interest_definition_is_refused() {
        let mut i = input();
        i.interest_definition = Some(String::new());
        assert_eq!(debt_service(&i).unwrap_err().code(), "FM-E001");
    }

    #[test]
    fn without_a_schedule_dscr_and_llcr_are_not_computed() {
        let mut i = input();
        i.debt_schedule = None;
        let (out, ex) = debt_service(&i).unwrap();
        assert!(out.dscr.is_empty());
        assert_eq!(out.pv_cfads, None);
        assert_eq!(
            out.llcr.not_defined.as_deref(),
            Some("debt schedule not given")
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
