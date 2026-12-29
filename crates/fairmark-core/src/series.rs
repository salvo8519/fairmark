//! Value series projected period by period on a timeline (SPEC-0010 R9 to R19).
//!
//! `series.project` grows a base value by a growth rule, V_k = V_(k−1) × (1 + g_k), period by
//! period, on a timeline that is either a number of periods (with an optional period length)
//! or a schedule built by `dates.schedule` (the same function, so the dates are identical by
//! construction). Annual growth rates are converted to the period length by a stated basis.

use crate::num::{operand, text};
use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::dates::{self, BuiltSchedule, Date, ScheduleInput};
use crate::diagnostics::{NotComputed, WarningCode};
use crate::error::{self, FairmarkError, Reason, Result};
use crate::explain::Explain;
use crate::frequency::{self, Frequency, PeriodLength};
use crate::input_checks::{check_growth, check_periods, GROWTH_EXPECTED, MAX_PERIODS};
use crate::method::Method;
use crate::num;
use crate::present_value::{self, Reported, BELOW_PRECISION_STEP};
use crate::rates::{self, Compounding};
use crate::tvm::DatedCashFlow;

// ---------------------------------------------------------------- input

/// Which period the base value belongs to (R10). Required: the two readings differ by a full
/// period of growth on every value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum BasePeriod {
    /// The base value is the value before the first period (for example the last actual
    /// year): V_1 = V_0 × (1 + g_1), n growth steps.
    #[serde(rename = "period_0")]
    Period0,
    /// The base value is the value of period 1: V_1 = V_0, growth steps into periods 2 to n
    /// only (n − 1 steps).
    #[serde(rename = "period_1")]
    Period1,
}

/// A constant growth rate.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConstantGrowth {
    /// Growth rate applied to every growth step, decimal fraction (0.05 = 5%), greater than
    /// -1, read according to `growth_basis`.
    pub growth: Decimal,
}

/// A growth rate that moves in equal steps between two rates.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LinearGrowth {
    /// The growth before the first step, decimal fraction, greater than -1, read according to
    /// `growth_basis`: step j of s applies from_growth + (to_growth − from_growth) × j / s.
    pub from_growth: Decimal,
    /// The growth of the last step, decimal fraction, greater than -1, read according to
    /// `growth_basis`.
    pub to_growth: Decimal,
}

/// One growth rate per growth step.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PerPeriodGrowth {
    /// One growth rate per growth step, in order, decimal fractions, each greater than -1, read
    /// according to `growth_basis`: n rates under `period_0`, n − 1 under `period_1`.
    pub growth_rates: Vec<Decimal>,
}

/// The growth rule (R11, R12).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GrowthRule {
    /// The same rate for every growth step: `{"constant": {"growth": 0.05}}`.
    Constant(ConstantGrowth),
    /// From `from_growth` to `to_growth` in equal steps, reaching `to_growth` in the last step:
    /// `{"linear": {"from_growth": 0.10, "to_growth": 0.03}}`.
    Linear(LinearGrowth),
    /// One rate per growth step: `{"per_period": {"growth_rates": [0.10, 0.08]}}`.
    PerPeriod(PerPeriodGrowth),
}

/// How the rates of the growth rule are read (R13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GrowthBasis {
    /// Rates per period of the timeline, used as given.
    PerPeriod,
    /// Annual growth rates, converted to the rate per period that compounds exactly to the
    /// annual rate: (1 + g)^(1/m) − 1 with m periods a year (the equivalent rate of
    /// `rates.convert`), or (1 + g)^k − 1 with periods of k years.
    AnnualCompound,
    /// Annual growth rates, converted in proportion to the period length: g / m with m periods
    /// a year (m periods then compound to more than g), or g × k with periods of k years.
    AnnualSimple,
}

/// A timeline given as a number of periods, without dates.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PeriodsTimeline {
    /// Number of periods, from 1 to 10000.
    #[schemars(range(min = 1, max = MAX_PERIODS))]
    pub number_of_periods: u32,
    /// Optional period length as a named frequency: `monthly` (1 month), `bimonthly` (2 months,
    /// every two months), `quarterly` (3), `four_monthly` (4), `semi_annual` (6) or `annual`
    /// (12). At most one of `frequency` and `period_months`; without either the rates are per
    /// period and no annual basis applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frequency: Option<Frequency>,
    /// Optional period length as a positive whole number of months per period (1 = `monthly`,
    /// 3 = `quarterly`, 12 = `annual`, or any other such as 5 or 18). At most one of
    /// `frequency` and `period_months`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub period_months: Option<u32>,
}

/// The periods the values are projected on (R14).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Timeline {
    /// A number of periods with an optional period length, no dates:
    /// `{"periods": {"number_of_periods": 5, "frequency": "annual"}}`.
    Periods(PeriodsTimeline),
    /// A schedule defined as the input of `dates.schedule`; each period runs from and including
    /// its start date to but excluding its end date: `{"schedule": {"start_date":
    /// "2025-12-31", "frequency": "quarterly", "number_of_periods": 4}}`.
    Schedule(ScheduleInput),
}

/// Which date of its period a value is dated at, with a `schedule` timeline (R15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ValueTiming {
    /// At the end date of the period, which is the first day of the next period.
    EndOfPeriod,
    /// At the start date of the period.
    BeginningOfPeriod,
}

/// Input of `series.project`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectInput {
    /// Base value V_0, in the units of the series (currency units for revenues or flows); may
    /// be negative.
    pub base_value: Decimal,
    /// `period_0` (the base value is before period 1, V_1 = V_0 × (1 + g_1)) or `period_1` (the
    /// base value is the value of period 1, V_1 = V_0). Required, no default.
    pub base_period: BasePeriod,
    /// Growth rule, externally tagged: `constant`, `linear` or `per_period`.
    pub growth: GrowthRule,
    /// How the growth rates are read: `per_period`, `annual_compound` or `annual_simple`.
    /// Required when the timeline has a period length other than 12 months; may be omitted with
    /// 12-month periods (the three bases coincide) or without a period length (rates per
    /// period). The annual bases need a period length that divides 12 or is a multiple of 12.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth_basis: Option<GrowthBasis>,
    /// The periods: `periods` (a number of periods) or `schedule` (dated periods, built as by
    /// `dates.schedule`).
    pub timeline: Timeline,
    /// With a `schedule` timeline only, and then required: `end_of_period` (each value dated at
    /// the end date of its period, the first day of the next period) or `beginning_of_period`
    /// (at its start date).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timing: Option<ValueTiming>,
}

// ---------------------------------------------------------------- output

/// One projected period (R16).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ProjectedPeriod {
    /// Period number, from 1.
    pub period: u32,
    /// Start date of the period, included in it (`schedule` timeline only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_date: Option<Date>,
    /// End date of the period, the first day of the next period, excluded from it (`schedule`
    /// timeline only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_date: Option<Date>,
    /// Year fraction of the period under the schedule's day count (`schedule` timeline with a
    /// day count only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year_fraction: Option<Decimal>,
    /// The growth rate of the rule for the step into this period, as stated (before
    /// conversion); absent for period 1 under `period_1`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stated_growth: Option<Decimal>,
    /// The growth per period applied into this period, after conversion; absent for period 1
    /// under `period_1`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub growth_per_period: Option<Decimal>,
    /// The annual growth implied by `growth_per_period`, (1 + g)^m − 1 with m periods a year;
    /// only when the months per period divide 12. `null` when it exceeds the decimal range,
    /// about 7.9 × 10^28, while the value of the period fits: it is then listed in
    /// `diagnostics.not_computed` with the reason code `out_of_range` (SPEC-0015 decision D27).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effective_annual_growth: Option<Option<Decimal>>,
    /// The value of the period, in the units of the base value.
    pub value: Decimal,
}

/// Output of `series.project`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ProjectOutput {
    /// One row per period.
    pub periods: Vec<ProjectedPeriod>,
    /// The values of periods 1 to n, the shape of `cash_flows` in `tvm.present_value`.
    pub values: Vec<Decimal>,
    /// With a `schedule` timeline: one `{date, amount}` per period, dated by `timing`, the shape
    /// of `cash_flows` in `tvm.xnpv` and `tvm.xirr`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dated_values: Option<Vec<DatedCashFlow>>,
    /// Months per period, when the timeline has a period length.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub months_per_period: Option<u32>,
    /// Periods a year, when the months per period divide 12.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub periods_per_year: Option<u32>,
}

// ---------------------------------------------------------------- calculation

/// How each stated rate becomes a rate per period (R13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Conversion {
    /// The rates are per period: used as given.
    None,
    /// Periods of the frequency of `compounding`, m a year: the rate per period
    /// (1 + g)^(1/m) − 1, the power of the exact base rounded once.
    CompoundRoot { compounding: Compounding },
    /// m periods a year: g / m.
    SimpleShare { m: u32 },
    /// Periods of k years: (1 + g)^k − 1.
    CompoundPower { k: u32 },
    /// Periods of k years: g × k.
    SimpleMultiple { k: u32 },
}

const BASIS_FIX: &str = "give `per_period` with the rates per period of the timeline, or \
                         `annual_compound` (the rate per period that compounds to the annual rate) \
                         or `annual_simple` (the annual rate in proportion to the period length)";

/// The conversion of the rates, and the convention that states it (R13).
fn resolve_basis(
    basis: Option<GrowthBasis>,
    length: Option<PeriodLength>,
) -> Result<(Conversion, String)> {
    // Every error carries its fix, the text its message ends with (R24, ADR 0014 G5).
    let at = |detail: String, fix: String| {
        FairmarkError::InvalidInputAt {
            pointer: "/growth_basis".to_owned(),
            detail: format!("{detail}; {fix}"),
        }
        .because(Reason::Requires)
        .fix(fix)
    };
    let Some(length) = length else {
        return match basis {
            None | Some(GrowthBasis::PerPeriod) => Ok((
                Conversion::None,
                format!(
                    "growth basis: {}; the timeline has no period length, so the rates are per \
                     period and used as given",
                    given_or_absent(basis)
                ),
            )),
            Some(b) => Err(at(
                format!("`{}` needs a period length", basis_name(b)),
                "give `frequency` or `period_months` in `/timeline/periods`, or use \
                 `per_period` with rates per period"
                    .to_owned(),
            )),
        };
    };
    let p = length.months();
    if p == 12 {
        return Ok((
            Conversion::None,
            format!(
                "growth basis: {}; with 12-month periods the three bases coincide, so the \
                 rates are used as given",
                given_or_absent(basis)
            ),
        ));
    }
    let Some(basis) = basis else {
        // Not given: a missing field, not a field given without another (final review).
        return Err(at(
            format!(
                "required: the timeline has {p}-month periods, so the growth rates must be read \
                 either per period or as annual rates"
            ),
            BASIS_FIX.to_owned(),
        )
        .because(Reason::Missing));
    };
    if basis == GrowthBasis::PerPeriod {
        return Ok((
            Conversion::None,
            format!(
                "growth basis: `per_period` (given); the rates are per {p}-month period and \
                 used as given"
            ),
        ));
    }
    let compound = basis == GrowthBasis::AnnualCompound;
    if let Some(m) = length.per_year() {
        let compounding = Compounding::of(
            Frequency::from_months(p).ok_or(FairmarkError::Internal("no frequency of tenor"))?,
        );
        return Ok(if compound {
            (
                Conversion::CompoundRoot { compounding },
                // What is computed, and nothing that reads as the equivalent rate of
                // `rates.convert` divided by m (audit of 2026-12-29, finding 6).
                format!(
                    "growth basis: `annual_compound` (given); each annual rate g becomes the rate \
                     per {p}-month period that compounds to g over a year, (1 + g)^(1/{m}) − 1, \
                     the root of the exact base 1 + g computed directly and rounded once"
                ),
            )
        } else {
            (
                Conversion::SimpleShare { m },
                format!(
                    "growth basis: `annual_simple` (given); each annual rate g becomes g / {m} \
                     per {p}-month period, so {m} periods compound to (1 + g/{m})^{m} − 1, \
                     more than g for a positive g"
                ),
            )
        });
    }
    if let Some(k) = length.years() {
        return Ok(if compound {
            (
                Conversion::CompoundPower { k },
                format!(
                    "growth basis: `annual_compound` (given); each annual rate g becomes \
                     (1 + g)^{k} − 1 per {p}-month period ({k} years, exact integer power)"
                ),
            )
        } else {
            (
                Conversion::SimpleMultiple { k },
                format!(
                    "growth basis: `annual_simple` (given); each annual rate g becomes g × {k} \
                     per {p}-month period ({k} years)"
                ),
            )
        });
    }
    Err(at(
        format!(
            "`{}` is not defined for {p}-month periods: an annual rate converts only when the \
             months per period divide 12 or are a multiple of 12",
            basis_name(basis)
        ),
        format!(
            "use `per_period` with rates per {p}-month period, or a period length that divides \
             12 or is a multiple of 12"
        ),
    ))
}

fn basis_name(b: GrowthBasis) -> &'static str {
    match b {
        GrowthBasis::PerPeriod => "per_period",
        GrowthBasis::AnnualCompound => "annual_compound",
        GrowthBasis::AnnualSimple => "annual_simple",
    }
}

fn given_or_absent(b: Option<GrowthBasis>) -> String {
    match b {
        Some(b) => format!("`{}` (given)", basis_name(b)),
        None => "not given".to_owned(),
    }
}

/// The rate per period of a stated rate, with the formula substituted. A nonzero growth whose
/// rate per period is below the decimal precision is 0, its limit, and reported as such by the
/// one rule of `rates` ([`rates::converted`], SPEC-0015 decision D33): the root of
/// `annual_compound` and the division g / m of `annual_simple` can give it, within about
/// `m × 10^-28 / 2` of zero; a rate used as given, a power and a multiple cannot.
fn convert(g: Decimal, c: Conversion) -> Result<Reported> {
    let (value, formula) = match c {
        Conversion::None => (g, format!("{g}", g = text(g))),
        Conversion::CompoundRoot { compounding } => {
            // The rate per period by the one function of `rates`: from annual compounding the
            // ratio is never whole, so it is (1 + g)^(1/m) − 1, the power of the exact base
            // rounded once (issue #561, defect D-R); its report below the precision is the one
            // of `converted`, applied below to every branch.
            let per_period = rates::periodic_equivalent_rate(g, Compounding::Annual, compounding)?;
            (per_period.value, per_period.formula)
        }
        Conversion::SimpleShare { m } => (
            num::div(g, Decimal::from(m))?,
            format!("{g} / {m}", g = text(g)),
        ),
        Conversion::CompoundPower { k } => (
            power_minus_one(g, k)?,
            format!("(1 + {g})^{k} − 1", g = operand(g)),
        ),
        Conversion::SimpleMultiple { k } => (
            num::mul(g, Decimal::from(k))?,
            format!("{g} × {k}", g = text(g)),
        ),
    };
    Ok(rates::converted(g, value, formula))
}

/// The convention that names the growth steps whose growth per period is below the decimal
/// precision, with the one wording of that condition (SPEC-0015 decision D33): the explain
/// shows only the first growth step, so a later one is reported here; bounded to a count and
/// the first such step (R19). `offset` is the number of periods before the first growth step.
fn below_precision_convention(
    applied: &[Reported],
    stated: &[Stated],
    offset: u32,
) -> Option<String> {
    let mut below = applied
        .iter()
        .enumerate()
        .filter(|(_, r)| r.below_precision);
    let (first, _) = below.next()?;
    let count = 1 + below.count();
    Some(format!(
        "growth per period {BELOW_PRECISION_STEP}: {count} of {steps} growth steps, the first \
         into period {period} (stated growth {g}); their rows report 0",
        steps = applied.len(),
        period = first as u32 + offset + 1,
        g = text(stated[first].rate)
    ))
}

/// (1 + g)^m − 1, the annual growth implied by a rate per period with m periods a year, the
/// one implementation of [`power_minus_one`].
fn effective_annual(g: Decimal, m: u32) -> Result<Decimal> {
    power_minus_one(g, m)
}

/// (1 + g)^k − 1 by the one power of a rate of the core, `rates::pow`, rounded once (ADR 0019
/// decision 8): neither 1 + g nor the power is rounded before the subtraction.
fn power_minus_one(g: Decimal, k: u32) -> Result<Decimal> {
    rates::pow(g, Decimal::from(k), true)
}

/// The building blocks of `wide.rs` a projection uses: the root of a compound conversion to a
/// shorter period (series), the power of one to a longer period and of the effective annual
/// growth (exact).
fn projection_blocks(conversion: Conversion, per_year: Option<u32>) -> rates::BuildingBlocks {
    rates::BuildingBlocks {
        exact: matches!(conversion, Conversion::CompoundPower { .. })
            || per_year.is_some_and(|m| m > 1),
        series: matches!(conversion, Conversion::CompoundRoot { .. }),
    }
}

/// A stated rate of the rule: its value, the JSON pointer of the input it comes from, and how
/// it was obtained.
struct Stated {
    rate: Decimal,
    pointer: String,
    formula: String,
}

/// The stated rates of the rule, one per growth step (R11, R12).
fn stated_rates(rule: &GrowthRule, steps: u32, n: u32, base: BasePeriod) -> Result<Vec<Stated>> {
    match rule {
        GrowthRule::Constant(c) => Ok((0..steps)
            .map(|_| Stated {
                rate: c.growth,
                pointer: "/growth/constant/growth".to_owned(),
                formula: "as given".to_owned(),
            })
            .collect()),
        GrowthRule::Linear(l) => {
            let (from, to) = (l.from_growth, l.to_growth);
            (1..=steps)
                .map(|j| {
                    // The arithmetic of the `linear_decline` stage of `dcf.fcff` (SPEC-0001
                    // Decision 4), so that the two agree bit for bit.
                    Ok(Stated {
                        rate: num::linear_step(from, to, j, steps)?,
                        pointer: "/growth/linear".to_owned(),
                        formula: format!(
                            "{from} + ({to} − {taken}) × {j} / {steps}",
                            from = text(from),
                            taken = operand(from),
                            to = text(to)
                        ),
                    })
                })
                .collect()
        }
        GrowthRule::PerPeriod(p) => {
            if p.growth_rates.len() != steps as usize {
                let why = match base {
                    BasePeriod::Period0 => format!(
                        "under `period_0` the base value precedes period 1, so each of the {n} \
                         periods has a growth step"
                    ),
                    BasePeriod::Period1 => format!(
                        "under `period_1` the base value is the value of period 1, so the {n} \
                         periods have {steps} growth steps, into periods 2 to {n}"
                    ),
                };
                let fix = format!("give {steps} rates");
                return Err(FairmarkError::InvalidInputAt {
                    pointer: "/growth/per_period/growth_rates".to_owned(),
                    detail: format!(
                        "expected {steps} rates, one per growth step, got {}: {why}; {fix}",
                        p.growth_rates.len()
                    ),
                }
                .because(Reason::Length)
                .expected([format!("{steps} rates")])
                .fix(fix));
            }
            Ok(p.growth_rates
                .iter()
                .enumerate()
                .map(|(i, g)| Stated {
                    rate: *g,
                    pointer: format!("/growth/per_period/growth_rates/{i}"),
                    formula: "as given".to_owned(),
                })
                .collect())
        }
    }
}

/// The growth rule with its parameters, for `explain.conventions`.
fn rule_convention(rule: &GrowthRule, steps: u32) -> String {
    match rule {
        GrowthRule::Constant(c) => {
            format!(
                "growth rule: constant, {} for every growth step",
                text(c.growth)
            )
        }
        GrowthRule::Linear(l) => {
            format!(
                "growth rule: linear from {from} to {to} over {steps} growth steps, g_j = {from} + \
                 ({to} − {taken}) × j / {steps}, j = 1..{steps}: {from} is the growth before the \
                 first step, {to} is reached in the last step",
                from = text(l.from_growth),
                to = text(l.to_growth),
                taken = operand(l.from_growth)
            )
        }
        GrowthRule::PerPeriod(p) => format!(
            "growth rule: per period, {} rates applied in order, one per growth step",
            p.growth_rates.len()
        ),
    }
}

/// A growth per period of −1 or lower after the conversion of `basis` (R17); a growth as given
/// is checked by the shared rule (`input_checks::check_growth`). The fix is one that applies
/// (audit of 2026-12-29, finding 2): `annual_compound` keeps every growth above −1 above −1 per
/// period, except where the rate per period rounds to −1, so it is suggested only under
/// `annual_simple`, whose g / m or g × k can reach −1 for any growth.
fn check_converted_growth(g: Decimal, pointer: &str, basis: Option<GrowthBasis>) -> Result<()> {
    if g > -Decimal::ONE {
        return Ok(());
    }
    let basis = basis.unwrap_or(GrowthBasis::PerPeriod);
    let fix = match basis {
        GrowthBasis::AnnualSimple => {
            "give a higher growth, or `annual_compound`, whose rate per period stays above -1 \
             (-100%)"
        }
        // Reached only where (1 + g)^k rounds to 0: the stated growth is within the decimal
        // precision of -1.
        GrowthBasis::AnnualCompound | GrowthBasis::PerPeriod => {
            "give a higher growth, further above -1 (-100%)"
        }
    };
    Err(FairmarkError::InvalidInputAt {
        pointer: pointer.to_owned(),
        detail: format!(
            "converted with `{how}` to {g} per period, which is -100% or lower; a growth rate per \
             period must be greater than -1 (-100%): {fix}",
            how = basis_name(basis),
            g = text(g)
        ),
    }
    .because(Reason::Range)
    .expected([GROWTH_EXPECTED])
    .fix(fix))
}

/// What the projection needs, once every input check has passed.
struct Prepared {
    n: u32,
    length: Option<PeriodLength>,
    schedule: Option<BuiltSchedule>,
    steps: u32,
    stated: Vec<Stated>,
    conversion: Conversion,
    basis_convention: String,
}

/// Every input check of `series.project`, every error reported (ADR 0014 G5), in the order
/// of the checks: the timeline and the timing (R14, R15), the growth steps and stated rates
/// (R10 to R12), their domain (R17) and the basis (R13). A check that needs a refused input is
/// skipped.
fn prepare(input: &ProjectInput) -> Result<Prepared> {
    let mut found = crate::error::Found::new();
    let (n, length, schedule) = match &input.timeline {
        Timeline::Periods(t) => {
            let length = found.take(frequency::period_length(
                t.frequency,
                t.period_months,
                "/timeline/periods",
                false,
            ));
            let n = t.number_of_periods;
            let n_valid = found.check(check_periods(n, "/timeline/periods/number_of_periods"));
            if input.timing.is_some() {
                found.push(
                    FairmarkError::InvalidInputAt {
                        pointer: "/timing".to_owned(),
                        detail: "applies only to a `schedule` timeline, whose periods have \
                                 dates; remove it, or give the timeline as `schedule`"
                            .to_owned(),
                    }
                    .because(Reason::Requires)
                    .between(["/timing", "/timeline"]),
                );
            }
            (n_valid.then_some(n), length, None)
        }
        Timeline::Schedule(s) => {
            let built = found.take(dates::build_schedule(s, "/timeline/schedule"));
            if input.timing.is_none() {
                found.push(
                    FairmarkError::InvalidInputAt {
                        pointer: "/timing".to_owned(),
                        detail: "required with a `schedule` timeline: give `end_of_period` \
                                 (each value dated at the end date of its period, the first \
                                 day of the next period) or `beginning_of_period` (at its \
                                 start date)"
                            .to_owned(),
                    }
                    .because(Reason::Missing)
                    .expected(["end_of_period", "beginning_of_period"]),
                );
            }
            let n = built.as_ref().map(|_| s.number_of_periods);
            let length = built.as_ref().map(|b| Some(b.length));
            (n, length, built)
        }
    };
    if let GrowthRule::Linear(l) = &input.growth {
        // The ends are checked by name, even when no step reaches them (s = 0), and whatever
        // the timeline; every step lies between them, so the steps add nothing.
        found.check(check_growth(l.from_growth, "/growth/linear/from_growth"));
        found.check(check_growth(l.to_growth, "/growth/linear/to_growth"));
    }
    let (Some(n), Some(length)) = (n, length) else {
        return Err(found.into_error());
    };
    // Growth steps (R10), stated rates (R11, R12), their domain (R17), the basis (R13).
    let steps = match input.base_period {
        BasePeriod::Period0 => n,
        BasePeriod::Period1 => n - 1,
    };
    // The number of growth steps comes from the timeline and the base period: the rates stated
    // per step read both.
    let steps_read = ["/timeline", "/base_period"];
    // A linear step is never beyond the decimal range: it lies between its two ends, both
    // decimals (`num::linear_step`), so no error of the range names the linear rule (audit of
    // 2026-12-29, finding 7).
    let stated = found.take(
        stated_rates(&input.growth, steps, n, input.base_period).map_err(|e| e.reads(steps_read)),
    );
    if !matches!(input.growth, GrowthRule::Linear(_)) {
        for s in stated.iter().flatten() {
            found.check(check_growth(s.rate, &s.pointer).map_err(|e| e.reads(steps_read)));
        }
    }
    // The basis needs the period length, which the timeline gives.
    let basis =
        found.take(resolve_basis(input.growth_basis, length).map_err(|e| e.reads(["/timeline"])));
    found.finish()?;
    let (Some(stated), Some((conversion, basis_convention))) = (stated, basis) else {
        return Err(FairmarkError::Internal(
            "series checks passed without their values",
        ));
    };
    Ok(Prepared {
        n,
        length,
        schedule,
        steps,
        stated,
        conversion,
        basis_convention,
    })
}

/// The effective annual growth of `g`, `None` when it exceeds the decimal range (SPEC-0015
/// decision D27); every other error is returned.
fn effective_in_range(g: Decimal, m: u32) -> Result<Option<Decimal>> {
    match effective_annual(g, m) {
        Ok(value) => Ok(Some(value)),
        Err(FairmarkError::Overflow(_)) => Ok(None),
        Err(other) => Err(other),
    }
}

/// The effective annual growth of `g` as the convention writes it.
fn effective_text(g: Decimal, m: u32) -> Result<String> {
    Ok(match effective_in_range(g, m)? {
        Some(value) => text(value).to_string(),
        None => concat!(
            "beyond the decimal range (",
            crate::error::decimal_range!(),
            ")"
        )
        .to_owned(),
    })
}

pub fn project(input: &ProjectInput) -> Result<(ProjectOutput, Explain)> {
    let Prepared {
        n,
        length,
        schedule,
        steps,
        stated,
        conversion,
        basis_convention,
    } = prepare(input)?;
    // A value beyond the decimal range names the stated growth and the inputs that convert or
    // apply it (SPEC-0015 decision D27): the basis when given, the timeline.
    let basis: &[&str] = if input.growth_basis.is_some() {
        &["/growth_basis"]
    } else {
        &[]
    };
    let mut applied = Vec::with_capacity(stated.len());
    for s in &stated {
        let converted_with: Vec<&str> = basis.iter().copied().chain(["/timeline"]).collect();
        // The conversion of `annual_compound` is the one of `rates.convert`, which reports a
        // growth whose base 1 + g exceeds the range at its own field, `/rate`: here the field is
        // the stated growth, with the basis and the timeline (audit S3 of pull request #570).
        let rate = convert(s.rate, conversion)
            .map_err(|e| match e {
                FairmarkError::RateNotRepresentable {
                    limit:
                        error::RateLimit::BaseBeyondRange { .. }
                        | error::RateLimit::GrowthBeyondRange { .. },
                    ..
                } => FairmarkError::Overflow("growth per period"),
                other => other,
            })
            .map_err(error::locate_overflow(&s.pointer, &converted_with))
            // Any other limit of the conversion names the stated growth too.
            .map_err(error::rate_field(&s.pointer, None))?;
        check_converted_growth(rate.value, &s.pointer, input.growth_basis)?;
        applied.push(rate);
    }
    let per_year = length.and_then(PeriodLength::per_year);

    // The recurrence, period by period (R9).
    let mut values = Vec::with_capacity(n as usize);
    let mut rows = Vec::with_capacity(n as usize);
    let mut v = input.base_value;
    let mut not_computed = Vec::new();
    let mut first_value_formula = None;
    // Under `period_1` the formula of the first grown value, of period 2; under `period_0` it is
    // that of period 1, `first_value_formula` (R19 as amended on 2026-12-29).
    let mut first_grown_formula = None;
    let mut last_value_formula = String::new();
    let offset = n - steps; // 0 under period_0, 1 under period_1
    for k in 1..=n {
        let step = (k - 1).checked_sub(offset).map(|i| i as usize);
        let (stated_growth, growth_per_period, effective) = match step {
            Some(i) => {
                let g = applied[i].value;
                let previous = v;
                let pointer = stated[i].pointer.as_str();
                v = num::grown(v, g).map_err(error::locate_overflow(
                    "/base_value",
                    &[pointer, "/timeline"],
                ))?;
                last_value_formula = format!(
                    "{previous} × (1 + {g})",
                    previous = text(previous),
                    g = operand(g)
                );
                if first_value_formula.is_none() {
                    first_value_formula = Some(last_value_formula.clone());
                } else if k == 2 && offset == 1 {
                    first_grown_formula = Some(last_value_formula.clone());
                }
                // Beyond the decimal range the effective growth is `null` and listed with the
                // inputs that set it, while the value fits (decision D27).
                let effective = match per_year {
                    Some(m) => {
                        let effective = effective_in_range(g, m)?;
                        if effective.is_none() {
                            let inputs: Vec<&str> = std::iter::once(pointer)
                                .chain(basis.iter().copied())
                                .collect();
                            not_computed.push(NotComputed::out_of_range(
                                format!("/value/periods/{}/effective_annual_growth", k - 1),
                                error::effective_growth_not_computed_reason(k),
                                &inputs,
                            ));
                        }
                        Some(effective)
                    }
                    None => None,
                };
                (Some(stated[i].rate), Some(g), effective)
            }
            None => {
                first_value_formula =
                    Some(format!("{v}, the base value (`period_1`)", v = text(v)));
                (None, None, None)
            }
        };
        let idx = (k - 1) as usize;
        rows.push(ProjectedPeriod {
            period: k,
            start_date: schedule.as_ref().map(|s| s.start_dates[idx]),
            end_date: schedule.as_ref().map(|s| s.end_dates[idx]),
            year_fraction: schedule
                .as_ref()
                .and_then(|s| s.year_fractions.as_ref().map(|y| y[idx])),
            stated_growth,
            growth_per_period,
            effective_annual_growth: effective,
            value: v,
        });
        values.push(v);
    }
    let dated_values = match (&schedule, input.timing) {
        (Some(s), Some(timing)) => Some(
            values
                .iter()
                .enumerate()
                .map(|(i, amount)| DatedCashFlow {
                    date: match timing {
                        ValueTiming::EndOfPeriod => s.end_dates[i],
                        ValueTiming::BeginningOfPeriod => s.start_dates[i],
                    },
                    amount: *amount,
                })
                .collect(),
        ),
        _ => None,
    };

    // The audit trail (R19), bounded: the per-period numbers are in the rows.
    let mut ex = Explain::new(
        "V_k = V_(k−1) × (1 + g_k), period by period, k = 1..n; g_k = growth per period into \
         period k",
    );
    ex.convention(match input.base_period {
        BasePeriod::Period0 => format!(
            "base period: `period_0`, the base value {} is the value before period 1; V_1 = V_0 \
             × (1 + g_1); {steps} growth steps",
            text(input.base_value)
        ),
        BasePeriod::Period1 => format!(
            "base period: `period_1`, the base value {} is the value of period 1; V_1 = V_0; \
             {steps} growth steps, into periods 2 to {n}",
            text(input.base_value)
        ),
    });
    ex.convention(rule_convention(&input.growth, steps));
    ex.convention(basis_convention);
    match (length, per_year) {
        (None, _) => ex.convention(format!(
            "timeline: {n} periods without a period length or dates"
        )),
        (Some(l), _) if schedule.is_none() => ex.convention(format!(
            "timeline: {n} periods without dates; {}",
            l.describe()
        )),
        _ => {}
    }
    if let Some(m) = per_year {
        let first_last = match (applied.first(), applied.last()) {
            // With one step the first and the last are the same row, so their values are equal.
            (Some(a), Some(b)) if a.value != b.value => format!(
                "{} for the first growth step, {} for the last; every row reports its own",
                effective_text(a.value, m)?,
                effective_text(b.value, m)?
            ),
            (Some(a), _) => effective_text(a.value, m)?,
            _ => "none (no growth step)".to_owned(),
        };
        ex.convention(format!(
            "effective annual growth implied by the rate per period, (1 + g)^{m} − 1: {first_last}"
        ));
    }
    if let Some(convention) = below_precision_convention(&applied, &stated, offset) {
        ex.convention(convention);
    }
    if !not_computed.is_empty() {
        ex.convention(error::effective_growths_not_computed_convention(
            not_computed.len(),
        ));
        ex.not_computed(not_computed);
    }
    projection_blocks(conversion, per_year).report(&mut ex);
    if input.base_value.is_sign_negative() && !input.base_value.is_zero() {
        ex.warn(
            WarningCode::NegativeBaseValue,
            Some("/base_value".to_owned()),
            format!(
                "the base value {} is negative, so a positive growth makes the values more \
                 negative; check the sign of the series",
                text(input.base_value)
            ),
        );
    }
    ex.convention(num::formulas_convention(
        "the value of each period (the value before it × (1 + growth)), the stated growth of a \
         linear rule, a growth converted to a longer period and the effective annual growth",
    ));
    if let Some(s) = &schedule {
        dates::schedule_explain(s, &mut ex)?;
        ex.convention(match input.timing {
            Some(ValueTiming::EndOfPeriod) => {
                "value timing: end of period, each value dated at the end date of its period, \
                 which is the first day of the next period"
            }
            _ => {
                "value timing: beginning of period, each value dated at the start date of its \
                  period"
            }
        });
    }
    ex.step("Base value V_0", "as given", input.base_value);
    if let Some(s) = stated.first() {
        ex.step(
            format!("Stated growth, first growth step (`{}`)", s.pointer),
            s.formula.clone(),
            s.rate,
        );
        if conversion != Conversion::None {
            present_value::step(&mut ex, "Growth per period, first step", &applied[0]);
        }
    }
    ex.step(
        "Value of period 1",
        first_value_formula.unwrap_or_default(),
        values[0],
    );
    // Under `period_1` period 1 is the base value: the first grown value, of period 2, is shown
    // too, unless it is the last value, shown below (R19).
    if offset == 1 && n > 2 {
        ex.step(
            "Value of period 2",
            first_grown_formula.unwrap_or_default(),
            values[1],
        );
    }
    if n > 1 {
        ex.step(
            format!("Value of period {n}"),
            last_value_formula,
            values[(n - 1) as usize],
        );
    }

    Ok((
        ProjectOutput {
            periods: rows,
            values,
            dated_values,
            months_per_period: length.map(PeriodLength::months),
            periods_per_year: per_year,
        },
        ex,
    ))
}

// ---------------------------------------------------------------- method registration

/// `series.project`: see the methodology page.
pub struct Project;

impl Method for Project {
    const ID: &'static str = "series.project";
    const TITLE: &'static str = "Value series projected on a timeline";
    const DESCRIPTION: &'static str =
        "Values of periods 1 to n grown from a base value period by period, V_k = V_(k−1) × \
        (1 + g_k), with a constant, linear or per-period growth rule; annual rates converted to \
        the period length by a stated basis (compound or proportional). The timeline is a \
        number of periods or a `dates.schedule` definition, whose periods run from and \
        including the start date to but excluding the end date; dated values feed `tvm.xnpv`.";
    const VERSION: &'static str = "4";
    type Input = ProjectInput;
    type Output = ProjectOutput;

    fn validate(input: &Self::Input, _defaults: &[crate::explain::DefaultApplied]) -> Result<()> {
        prepare(input).map(|_| ())
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        project(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Independent checks of exact powers in the tests, not a calculation path.
    use rust_decimal::MathematicalOps;
    use serde_json::{json, Value};
    use std::str::FromStr;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    fn run(input: Value) -> Result<(ProjectOutput, Explain)> {
        project(&serde_json::from_value(input).unwrap())
    }

    fn input(growth: Value, basis: Option<&str>, timeline: Value) -> Value {
        let mut v = json!({"base_value": "1000", "base_period": "period_0", "growth": growth,
                           "timeline": timeline});
        if let Some(b) = basis {
            v["growth_basis"] = json!(b);
        }
        v
    }

    fn periods(n: u32, length: Option<(&str, Value)>) -> Value {
        let mut t = json!({"number_of_periods": n});
        if let Some((k, v)) = length {
            t[k] = v;
        }
        json!({"periods": t})
    }

    /// AC9 (as amended on 2026-12-29): the rate per period of `annual_compound` is
    /// (1 + g)^(1/m) − 1 by the one function of the rate per period of the core
    /// (`rates::periodic_equivalent_rate`), never `rates.convert` divided by m. For 12% a year and
    /// the five sub-annual frequencies it is the correctly rounded value: the decimal of 28
    /// places nearest to the 80-digit value of Python `decimal`, `exp(ln(1.12) / m) − 1`, none
    /// within 0.47 units of a tie. In general the root is within one unit of its last digit
    /// (`rates::root_rate`). `annual_simple` is g / m; `period_months` equals the named frequency
    /// of its tenor bit for bit.
    #[test]
    fn annual_bases_convert_as_stated_and_named_equals_months() {
        let g = d("0.12");
        for f in Frequency::ALL {
            if f == Frequency::Annual {
                continue;
            }
            let m = f.per_year();
            for basis in ["annual_compound", "annual_simple"] {
                let growth = json!({"constant": {"growth": "0.12"}});
                let (named, _) = run(input(
                    growth.clone(),
                    Some(basis),
                    periods(m, Some(("frequency", json!(f.name())))),
                ))
                .unwrap();
                let (months, _) = run(input(
                    growth,
                    Some(basis),
                    periods(m, Some(("period_months", json!(f.months())))),
                ))
                .unwrap();
                assert_eq!(
                    serde_json::to_string(&named).unwrap(),
                    serde_json::to_string(&months).unwrap(),
                    "{f:?} {basis}"
                );
                let applied = named.periods[0].growth_per_period.unwrap();
                if basis == "annual_compound" {
                    // The one function of the rate per period (issue #561, defect D-R).
                    let periodic =
                        rates::periodic_equivalent_rate(g, Compounding::Annual, Compounding::of(f))
                            .unwrap();
                    assert_eq!(applied, periodic.value, "{f:?}");
                    // Python `decimal` at 80 digits, rounded to 28 places, half to even.
                    let reference = match m {
                        12 => "0.0094887929345829741263550692",
                        6 => "0.0190676230605213400226082039",
                        4 => "0.0287373447220802804254213844",
                        3 => "0.0384988203702208052388910497",
                        2 => "0.0583005244258362362006463015",
                        _ => unreachable!("a sub-annual frequency"),
                    };
                    assert_eq!(applied, d(reference), "{f:?}");
                    let last = named.values[(m - 1) as usize];
                    let error = ((last - d("1120")) / d("1120")).abs();
                    assert!(error < d("1e-20"), "{f:?}: {last}");
                } else {
                    assert_eq!(applied, g / Decimal::from(m), "{f:?}");
                    let exact = d("1000") * (Decimal::ONE + g / Decimal::from(m)).powi(m as i64);
                    assert_eq!(named.values[(m - 1) as usize], exact, "{f:?}");
                }
            }
        }
    }

    /// AC9: the refusals and acceptances of the growth basis, each naming `/growth_basis` with
    /// the fix.
    #[test]
    fn growth_basis_rules() {
        let growth = json!({"constant": {"growth": "0.12"}});
        for months in [5, 18, 7] {
            for basis in ["annual_compound", "annual_simple"] {
                let e = run(input(
                    growth.clone(),
                    Some(basis),
                    periods(3, Some(("period_months", json!(months)))),
                ))
                .unwrap_err();
                assert_eq!(e.code(), "FM-E001");
                let m = e.to_string();
                assert!(m.starts_with("invalid input at `/growth_basis`"), "{m}");
                assert!(m.contains("use `per_period`"), "{m}");
            }
            run(input(
                growth.clone(),
                Some("per_period"),
                periods(3, Some(("period_months", json!(months)))),
            ))
            .unwrap();
        }
        let e = run(input(
            growth.clone(),
            None,
            periods(12, Some(("frequency", json!("monthly")))),
        ))
        .unwrap_err();
        let m = e.to_string();
        assert!(
            m.starts_with("invalid input at `/growth_basis`: required"),
            "{m}"
        );
        assert!(
            m.contains("`annual_compound`") && m.contains("`annual_simple`"),
            "{m}"
        );
        let e = run(input(
            growth.clone(),
            Some("annual_compound"),
            periods(3, None),
        ))
        .unwrap_err();
        let m = e.to_string();
        assert!(m.starts_with("invalid input at `/growth_basis`"), "{m}");
        assert!(m.contains("needs a period length"), "{m}");
        for length in [("frequency", json!("annual")), ("period_months", json!(12))] {
            let (out, ex) = run(input(growth.clone(), None, periods(2, Some(length)))).unwrap();
            assert_eq!(out.values, [d("1120"), d("1254.4")]);
            assert!(ex
                .conventions
                .iter()
                .any(|c| c.contains("with 12-month periods the three bases coincide")));
        }
        // 24 months: exact integer power and multiple.
        let (out, _) = run(input(
            growth.clone(),
            Some("annual_compound"),
            periods(2, Some(("period_months", json!(24)))),
        ))
        .unwrap();
        assert_eq!(out.periods[0].growth_per_period, Some(d("0.2544")));
        assert_eq!(out.values, [d("1254.4"), d("1573.51936")]);
        assert_eq!(
            (out.months_per_period, out.periods_per_year),
            (Some(24), None)
        );
        assert!(out.periods[0].effective_annual_growth.is_none());
        let (out, _) = run(input(
            growth,
            Some("annual_simple"),
            periods(2, Some(("period_months", json!(24)))),
        ))
        .unwrap();
        assert_eq!(out.periods[0].growth_per_period, Some(d("0.24")));
        assert_eq!(out.values, [d("1240"), d("1537.6")]);
    }

    /// AC8, AC10, AC12 and AC13: every error names its field by a JSON pointer and states the
    /// fix.
    #[test]
    fn every_error_names_its_field_and_the_fix() {
        let sched = json!({"start_date": "2026-01-01", "frequency": "quarterly",
                           "number_of_periods": 4});
        let cases: Vec<(Value, &str, &str, &str)> = vec![
            (
                json!({"base_value": "500", "base_period": "period_1",
                       "growth": {"per_period": {"growth_rates": ["0.1", "0.1", "0.1", "0.1"]}},
                       "timeline": periods(4, None)}),
                "FM-E001",
                "invalid input at `/growth/per_period/growth_rates`: expected 3 rates, one per \
                 growth step, got 4: under `period_1`",
                "give 3 rates",
            ),
            (
                json!({"base_value": "1", "base_period": "period_0",
                       "growth": {"constant": {"growth": "-1"}}, "timeline": periods(3, None)}),
                "FM-E001",
                "invalid input: `/growth/constant/growth` is -1: a growth must be greater than -1",
                "5% is 0.05",
            ),
            (
                json!({"base_value": "1", "base_period": "period_0",
                       "growth": {"per_period": {"growth_rates": ["0.1", "-1.5", "0.1"]}},
                       "timeline": periods(3, None)}),
                "FM-E001",
                "invalid input: `/growth/per_period/growth_rates/1` is -1.5: a growth must be greater than -1",
                "5% is 0.05",
            ),
            (
                json!({"base_value": "1", "base_period": "period_0",
                       "growth": {"constant": {"growth": "-1"}}, "growth_basis": "annual_compound",
                       "timeline": periods(12, Some(("frequency", json!("monthly"))))}),
                "FM-E001",
                "invalid input: `/growth/constant/growth` is -1: a growth must be greater than -1",
                "5% is 0.05",
            ),
            (
                json!({"base_value": "1", "base_period": "period_0",
                       "growth": {"linear": {"from_growth": "-2", "to_growth": "0.1"}},
                       "timeline": periods(3, None)}),
                "FM-E001",
                "invalid input: `/growth/linear/from_growth` is -2: a growth must be greater than -1",
                "5% is 0.05",
            ),
            (
                json!({"base_value": "1", "base_period": "period_0",
                       "growth": {"constant": {"growth": "-0.6"}}, "growth_basis": "annual_simple",
                       "timeline": periods(2, Some(("period_months", json!(24))))}),
                "FM-E001",
                "invalid input at `/growth/constant/growth`: converted with `annual_simple` to \
                 -1.2 per period",
                "give a higher growth, or `annual_compound`",
            ),
            (
                json!({"base_value": "1", "base_period": "period_0",
                       "growth": {"constant": {"growth": "0.1"}},
                       "timeline": periods(4, None), "timing": "end_of_period"}),
                "FM-E001",
                "invalid input at `/timing`: applies only to a `schedule` timeline",
                "remove it",
            ),
            (
                json!({"base_value": "1", "base_period": "period_0",
                       "growth": {"constant": {"growth": "0.1"}}, "growth_basis": "per_period",
                       "timeline": {"schedule": sched}}),
                "FM-E001",
                "invalid input at `/timing`: required with a `schedule` timeline",
                "give `end_of_period`",
            ),
            (
                json!({"base_value": "1", "base_period": "period_0",
                       "growth": {"constant": {"growth": "0.1"}},
                       "timeline": {"periods": {"number_of_periods": 4,
                                                "frequency": "quarterly", "period_months": 3}}}),
                "FM-E001",
                "invalid input: `/timeline/periods/frequency` and `/timeline/periods/period_months` \
                 are both given",
                "give exactly one",
            ),
            (
                json!({"base_value": "1", "base_period": "period_0",
                       "growth": {"constant": {"growth": "0.1"}},
                       "timeline": periods(0, None)}),
                "FM-E001",
                "invalid input: `/timeline/periods/number_of_periods` is 0: a number of periods \
                 must be from 1 to 10000",
                "give a whole number from 1 to 10000",
            ),
            (
                json!({"base_value": "1", "base_period": "period_0",
                       "growth": {"constant": {"growth": "0.1"}}, "growth_basis": "per_period",
                       "timeline": {"schedule": {"start_date": "2199-06-30",
                                                 "frequency": "annual", "number_of_periods": 2}},
                       "timing": "end_of_period"}),
                "FM-E009",
                "invalid date at `/timeline/schedule/number_of_periods`: period 1 would end on \
                 2200-06-30",
                "give a period length of at most 6 months",
            ),
        ];
        for (json, code, start, fix) in cases {
            let e = run(json).unwrap_err();
            assert_eq!(e.code(), code, "{e}");
            let m = e.to_string();
            assert!(m.starts_with(start), "{m}\n  does not start with\n{start}");
            // The fix is in the message or, for the shared input checks, in the `fix` of the
            // report.
            let report_fix = e.details().fix.unwrap_or_default();
            assert!(
                m.contains(fix) || report_fix.contains(fix),
                "{m}\n  lacks the fix: {fix}"
            );
            assert!(m.contains("`/"), "{m}: no JSON pointer");
        }
        let e = run(json!({"base_value": "79228162514264337593543950335",
                           "base_period": "period_0", "growth": {"constant": {"growth": "1"}},
                           "timeline": periods(2, None)}))
        .unwrap_err();
        assert_eq!(e.code(), "FM-E008");
    }

    /// AC10: the dates are those of `dates.schedule`; `dated_values` is the `cash_flows` of
    /// `tvm.xnpv` and `tvm.xirr`, and the chain gives the XNPV of the flows typed by hand.
    #[test]
    fn schedule_timeline_dates_and_the_xnpv_chain() {
        let sched = json!({"start_date": "2026-01-01", "frequency": "quarterly",
                           "number_of_periods": 4, "day_count": "act_360"});
        let (dates_out, _) =
            crate::dates::schedule(&serde_json::from_value(sched.clone()).unwrap()).unwrap();
        let base = |timing: &str| {
            json!({"base_value": "300", "base_period": "period_0",
                   "growth": {"constant": {"growth": "0.02"}}, "growth_basis": "per_period",
                   "timeline": {"schedule": sched}, "timing": timing})
        };
        let (end, _) = run(base("end_of_period")).unwrap();
        let (begin, _) = run(base("beginning_of_period")).unwrap();
        for (k, row) in end.periods.iter().enumerate() {
            assert_eq!(row.start_date, Some(dates_out.start_dates[k]));
            assert_eq!(row.end_date, Some(dates_out.end_dates[k]));
            assert_eq!(
                row.year_fraction,
                Some(dates_out.year_fractions.as_ref().unwrap()[k])
            );
        }
        let dated: Vec<String> = end
            .dated_values
            .as_ref()
            .unwrap()
            .iter()
            .map(|f| f.date.to_string())
            .collect();
        assert_eq!(
            dated,
            ["2026-04-01", "2026-07-01", "2026-10-01", "2027-01-01"]
        );
        let begin_dates: Vec<Date> = begin
            .dated_values
            .as_ref()
            .unwrap()
            .iter()
            .map(|f| f.date)
            .collect();
        assert_eq!(begin_dates, dates_out.start_dates);

        // Contract: the JSON of `dated_values` is accepted as `cash_flows` by both methods.
        let mut flows = serde_json::to_value(end.dated_values.as_ref().unwrap()).unwrap();
        flows
            .as_array_mut()
            .unwrap()
            .insert(0, json!({"date": "2026-01-01", "amount": "-1000"}));
        let chained = crate::run(
            "tvm.xnpv",
            &json!({"rate": "0.10", "cash_flows": flows}).to_string(),
        )
        .unwrap();
        crate::run("tvm.xirr", &json!({"cash_flows": flows}).to_string()).unwrap();
        let by_hand = crate::run(
            "tvm.xnpv",
            &json!({"rate": "0.10", "cash_flows": [
                {"date": "2026-01-01", "amount": "-1000"},
                {"date": "2026-04-01", "amount": "306"},
                {"date": "2026-07-01", "amount": "312.12"},
                {"date": "2026-10-01", "amount": "318.3624"},
                {"date": "2027-01-01", "amount": "324.729648"}]})
            .to_string(),
        )
        .unwrap();
        assert_eq!(chained["value"]["xnpv"], by_hand["value"]["xnpv"]);
    }

    /// R18, SPEC-0012: only a negative base value is warned (FM-W002); a positive base value
    /// and a zero, `-0` included, carry no warning (mutants of #361).
    #[test]
    fn only_a_negative_base_value_is_warned() {
        for base in ["200", "0", "-0"] {
            let (_, ex) = run(json!({"base_value": base, "base_period": "period_0",
                                     "growth": {"constant": {"growth": "0.10"}},
                                     "timeline": periods(3, None)}))
            .unwrap();
            assert!(ex.diagnostics().warnings.is_empty(), "{base}");
        }
        let (_, ex) = run(json!({"base_value": "-200", "base_period": "period_0",
                                 "growth": {"constant": {"growth": "0.10"}},
                                 "timeline": periods(3, None)}))
        .unwrap();
        let codes: Vec<&str> = ex
            .diagnostics()
            .warnings
            .iter()
            .map(|w| w.code.code())
            .collect();
        assert_eq!(codes, ["FM-W002"]);
    }

    /// R18: a negative base value is projected, with a warning.
    #[test]
    fn negative_base_value_is_projected_with_a_warning() {
        let (out, ex) = run(json!({"base_value": "-200", "base_period": "period_0",
                                   "growth": {"constant": {"growth": "0.10"}},
                                   "timeline": periods(3, None)}))
        .unwrap();
        assert_eq!(out.values, [d("-220"), d("-242"), d("-266.2")]);
        assert!(ex.conventions.iter().any(|c| c.starts_with(
            "warning FM-W002: the base value -200 is negative, so a positive growth makes the values \
             more negative"
        )));
    }

    /// AC13 and R19: every item of `explain`, with a number of steps independent of n.
    #[test]
    fn explain_is_complete_and_bounded() {
        let mk = |n: u32| {
            run(input(
                json!({"linear": {"from_growth": "0.12", "to_growth": "0.06"}}),
                Some("annual_compound"),
                json!({"schedule": {"start_date": "2025-12-31", "frequency": "quarterly",
                                    "number_of_periods": n, "day_count": "act_365_fixed"}}),
            ))
        };
        let with_timing = |n: u32| {
            let mut v = input(
                json!({"linear": {"from_growth": "0.12", "to_growth": "0.06"}}),
                Some("annual_compound"),
                json!({"schedule": {"start_date": "2025-12-31", "frequency": "quarterly",
                                    "number_of_periods": n, "day_count": "act_365_fixed"}}),
            );
            v["timing"] = json!("end_of_period");
            run(v).unwrap()
        };
        assert!(mk(4).is_err()); // no timing with a schedule
        let (out, ex) = with_timing(4);
        assert_eq!(
            ex.formula,
            "V_k = V_(k−1) × (1 + g_k), period by period, k = 1..n; g_k = growth per period \
             into period k"
        );
        let conventions = ex.conventions.join("\n");
        for item in [
            "base period: `period_0`, the base value 1000 is the value before period 1",
            "growth rule: linear from 0.12 to 0.06 over 4 growth steps",
            "growth basis: `annual_compound` (given); each annual rate g becomes the rate per \
             3-month period that compounds to g over a year, (1 + g)^(1/4) − 1",
            "effective annual growth implied by the rate per period, (1 + g)^4 − 1",
            "from and including its start date to but excluding its end date",
            "end-of-month rule",
            "value timing: end of period",
            "closed formulas: the value of each period (the value before it × (1 + growth))",
        ] {
            assert!(conventions.contains(item), "{item} not in\n{conventions}");
        }
        let labels: Vec<&str> = ex.steps.iter().map(|s| s.label.as_str()).collect();
        for label in [
            "Base value V_0",
            "Stated growth, first growth step (`/growth/linear`)",
            "Growth per period, first step",
            "Value of period 1",
            "Value of period 4",
            "Year fraction of period 1, 2025-12-31 to 2026-03-31",
        ] {
            assert!(labels.contains(&label), "{label} not in {labels:?}");
        }
        let first = ex
            .steps
            .iter()
            .find(|s| s.label == "Value of period 1")
            .unwrap();
        assert_eq!(first.value, out.values[0]);
        assert_eq!(
            first.formula,
            format!("1000 × (1 + {})", out.periods[0].growth_per_period.unwrap())
        );
        let stated = ex
            .steps
            .iter()
            .find(|s| s.label.starts_with("Stated growth"))
            .unwrap();
        assert_eq!(stated.formula, "0.12 + (0.06 − 0.12) × 1 / 4");
        assert_eq!(with_timing(400).1.steps.len(), ex.steps.len());

        // Without a conversion, the conversion step is absent; with period_1, period 1 is the
        // base value.
        let (out, ex) = run(json!({"base_value": "100", "base_period": "period_1",
                                   "growth": {"constant": {"growth": "0.05"}},
                                   "timeline": periods(3, None)}))
        .unwrap();
        assert_eq!(out.values, [d("100"), d("105"), d("110.25")]);
        assert!(out.periods[0].stated_growth.is_none());
        assert!(out.periods[0].growth_per_period.is_none());
        assert!(!ex
            .steps
            .iter()
            .any(|s| s.label.starts_with("Growth per period")));
        assert!(ex.conventions.iter().any(|c| c.contains(
            "the timeline has no period length, so the rates are per period and used as given"
        )));
        let json = serde_json::to_value(&out).unwrap();
        assert!(json.get("dated_values").is_none());
        assert!(json.get("months_per_period").is_none());
    }

    /// The convention of the growth steps whose growth per period is below the precision.
    fn below_precision_convention(ex: &Explain) -> Option<&String> {
        ex.conventions
            .iter()
            .find(|c| c.starts_with("growth per period below the decimal precision"))
    }

    /// SPEC-0015 D33: a nonzero growth whose growth per period is below the decimal precision
    /// is 0, its limit, and the explain says so with the one wording of that condition, for
    /// both annual bases (the root of `rates`, the division g / m) and both signs. A growth of
    /// zero and a growth above the precision carry no note. One root is not below it: −10^-28
    /// compounded half-yearly is (1 − 10^-28)^(1/2) − 1 = −5.000000000000000000000000000125
    /// × 10^-29 (Python `decimal` at 90 digits), beyond half a unit, so the one rounding of the
    /// exact value gives −10^-28; the nominal rate halved and rounded again gave 0.
    #[test]
    fn d33_a_growth_per_period_below_the_precision_is_reported() {
        let label = format!(
            "Growth per period, first step ({})",
            crate::present_value::BELOW_PRECISION_STEP
        );
        for basis in ["annual_compound", "annual_simple"] {
            for frequency in ["bimonthly", "monthly", "semi_annual"] {
                for (growth, below) in [
                    ("0.0000000000000000000000000001", true),
                    ("-0.0000000000000000000000000001", true),
                    ("0", false),
                    ("0.12", false),
                ] {
                    let case = format!("{basis} {frequency} {growth}");
                    let above_half = basis == "annual_compound"
                        && frequency == "semi_annual"
                        && growth.starts_with('-');
                    let below = below && !above_half;
                    let (out, ex) = run(input(
                        json!({"constant": {"growth": growth}}),
                        Some(basis),
                        periods(3, Some(("frequency", json!(frequency)))),
                    ))
                    .unwrap();
                    let step = ex
                        .steps
                        .iter()
                        .find(|s| s.label.starts_with("Growth per period"))
                        .expect("a growth per period step");
                    let applied = out.periods[0].growth_per_period.unwrap();
                    assert_eq!(step.value, applied, "{case}");
                    if below {
                        assert_eq!(applied, Decimal::ZERO, "{case}");
                        assert_eq!(step.label, label, "{case}");
                        let convention = below_precision_convention(&ex).expect(&case);
                        assert!(
                            convention.contains("3 of 3 growth steps, the first into period 1"),
                            "{case}: {convention}"
                        );
                    } else {
                        if above_half {
                            assert_eq!(applied, -d("0.0000000000000000000000000001"), "{case}");
                        }
                        assert_eq!(step.label, "Growth per period, first step", "{case}");
                        assert!(below_precision_convention(&ex).is_none(), "{case}");
                    }
                }
            }
        }
    }

    /// SPEC-0015 D33: a growth step after the first, whose growth per period is below the
    /// precision, is named in the conventions with the same wording; the first step, above
    /// it, carries no note.
    #[test]
    fn d33_a_later_growth_step_below_the_precision_is_reported() {
        let (out, ex) = run(input(
            json!({"per_period": {"growth_rates": ["0.12", "0.0000000000000000000000000001"]}}),
            Some("annual_simple"),
            periods(2, Some(("frequency", json!("monthly")))),
        ))
        .unwrap();
        assert_eq!(out.periods[1].growth_per_period, Some(Decimal::ZERO));
        let step = ex
            .steps
            .iter()
            .find(|s| s.label.starts_with("Growth per period"))
            .unwrap();
        assert_eq!(step.label, "Growth per period, first step");
        let convention = below_precision_convention(&ex).expect("a convention");
        assert_eq!(
            convention,
            &format!(
                "growth per period {}: 1 of 2 growth steps, the first into period 2 (stated \
                 growth 0.0000000000000000000000000001); their rows report 0",
                crate::present_value::BELOW_PRECISION_STEP
            )
        );
    }

    /// Constitution II, SPEC-0015 decisions D12 and D13: the conventions of a projection name
    /// the building blocks it used and the effective annual growth it implies. A period
    /// shorter than a year reports the one rounding (the power `(1 + g)^m` of the effective
    /// annual growth); so does a period of two years under `annual_compound` (the whole power
    /// `(1 + g)^2`), with no period a year; one period a year uses no power. A root of a
    /// compound conversion is a series. The effective growth is written once when every step
    /// has the same rate, and as first and last otherwise; 1.01^12 − 1 is
    /// 0.126825030131969720661201, exact.
    #[test]
    fn d12_projection_conventions_name_the_blocks_and_the_effective_growth() {
        let rounding = "each result is computed exactly and rounded once to a decimal (at most \
                        28 decimal places, 96-bit mantissa), a tie to the even last digit";
        let series = "logarithms, exponentials and fractional powers are computed at 256 bits \
                      with 60 terms (logarithm) and 50 terms (exponential), and are within one \
                      unit of the last digit";
        let effective = |m: u32, text: &str| {
            format!(
                "effective annual growth implied by the rate per period, (1 + g)^{m} − 1: {text}"
            )
        };
        let per_period = |rates: Value, n: u32| {
            input(
                json!({"per_period": {"growth_rates": rates}}),
                None,
                periods(n, Some(("frequency", json!("annual")))),
            )
        };
        let cases: Vec<(Value, bool, bool, Option<String>)> = vec![
            (
                input(
                    json!({"constant": {"growth": "0.12"}}),
                    Some("annual_simple"),
                    periods(3, Some(("frequency", json!("monthly")))),
                ),
                true,
                false,
                Some(effective(12, "0.126825030131969720661201")),
            ),
            (
                input(
                    json!({"constant": {"growth": "0.12"}}),
                    Some("annual_compound"),
                    periods(2, Some(("period_months", json!(24)))),
                ),
                true,
                false,
                None,
            ),
            (
                input(
                    json!({"constant": {"growth": "0.12"}}),
                    Some("annual_compound"),
                    periods(3, Some(("frequency", json!("monthly")))),
                ),
                true,
                true,
                None,
            ),
            (
                per_period(json!(["0.1", "0.2", "0.1"]), 3),
                false,
                false,
                Some(effective(1, "0.1")),
            ),
            (
                per_period(json!(["0.1", "0.2", "0.3"]), 3),
                false,
                false,
                Some(effective(
                    1,
                    "0.1 for the first growth step, 0.3 for the last; every row reports its own",
                )),
            ),
            (
                per_period(json!(["0.05"]), 1),
                false,
                false,
                Some(effective(1, "0.05")),
            ),
        ];
        for (case, exact, fractional, growth) in cases {
            let (_, ex) = run(case.clone()).unwrap();
            let has = |text: &str| ex.conventions.iter().any(|c| c == text);
            assert_eq!(has(rounding), exact, "{case}: {:#?}", ex.conventions);
            assert_eq!(has(series), fractional, "{case}: {:#?}", ex.conventions);
            if let Some(growth) = growth {
                assert!(has(&growth), "{case}: {:#?}", ex.conventions);
            }
        }
    }
}
