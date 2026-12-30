//! Loans: instalment, number of instalments and amortisation schedules (SPEC-0009).
//!
//! Conventions:
//! * the rate is given in exactly one of two forms: an annual borrowing rate with its
//!   compounding and the payment frequency (form a), or a rate per payment period (form b);
//! * amounts are in currency units, rates are decimal fractions;
//! * the periodic rate of form (a) is the equivalent rate with compounding equal to the payment
//!   frequency (`rates.convert`) divided by the payments per year;
//! * the annuity factor is the one of `tvm.annuity` (no second implementation).

use crate::num::{operand, text};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::diagnostics::WarningCode;
use crate::error::{self, rate_field, FairmarkError, Found, Reason, Result};
use crate::explain::{DefaultApplied, Explain};
use crate::frequency::Frequency;
use crate::input_checks::{check_periods, check_rate, MAX_PERIODS};
use crate::method::Method;
use crate::num;
use crate::present_value::{self, CompoundingFactor};
use crate::rates::{self, BuildingBlocks, Compounding, ConvertInput};
use crate::rounding::{HalfRule, MAX_DECIMAL_PLACES};
use crate::tvm::{self, AnnuityTiming};
use crate::wide::{self, round_once, Bounded, Exact, Expression, Rational, Rounded, Tie, Wide};

// ---------------------------------------------------------------- shared inputs

// The values take their periods a year from the named frequencies of the engine
// (`frequency::Frequency`, SPEC-0010 R20).
/// How often instalments are paid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PaymentFrequency {
    /// One instalment a year.
    Annual,
    /// Two instalments a year.
    SemiAnnual,
    /// Four instalments a year.
    Quarterly,
    /// Twelve instalments a year.
    Monthly,
    /// Six instalments a year, every two months (not twice a month).
    Bimonthly,
    /// Three instalments a year, every four months.
    FourMonthly,
}

impl PaymentFrequency {
    /// The named frequency of the payments.
    pub(crate) fn frequency(self) -> Frequency {
        match self {
            Self::Annual => Frequency::Annual,
            Self::SemiAnnual => Frequency::SemiAnnual,
            Self::Quarterly => Frequency::Quarterly,
            Self::Monthly => Frequency::Monthly,
            Self::Bimonthly => Frequency::Bimonthly,
            Self::FourMonthly => Frequency::FourMonthly,
        }
    }

    fn per_year(self) -> u32 {
        self.frequency().per_year()
    }

    /// The compounding whose period is the payment period.
    pub(crate) fn compounding(self) -> Compounding {
        Compounding::of(self.frequency())
    }

    fn name(self) -> &'static str {
        self.frequency().name()
    }
}

/// How a half is rounded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoundingMode {
    /// A half is rounded away from zero (0.125 to 0.13).
    HalfUp,
    /// A half is rounded to the even digit (0.125 to 0.12, 0.135 to 0.14).
    HalfEven,
}

impl HalfRule for RoundingMode {
    fn half_away_from_zero(self) -> bool {
        self == Self::HalfUp
    }
}

impl RoundingMode {
    fn name(self) -> &'static str {
        match self {
            Self::HalfUp => "half_up",
            Self::HalfEven => "half_even",
        }
    }
}

/// Rounding of the amount that the schedule type keeps constant (SPEC-0009 R19).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
// Both fields are required: `mode` is optional only in Rust, so that its absence is reported with
// a message naming `rounding.mode` instead of the generic missing-field text.
#[schemars(extend("required" = ["decimal_places", "mode"]))]
pub struct Rounding {
    /// Number of decimal places, from 0 to 6 (2 rounds to the cent).
    pub decimal_places: u32,
    /// `half_up` or `half_even`; required, there is no default mode. A missing mode is
    /// reported as `FM-E001` naming `rounding.mode` and its allowed values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<RoundingMode>,
}

impl Rounding {
    /// The mode and the decimal places are checked apart: neither hides the other.
    fn validate(&self) -> Result<()> {
        let mut found = Found::new();
        if self.mode.is_none() {
            found.push(
                FairmarkError::invalid(
                    "`rounding.mode` is required when `rounding` is given: `half_up` or \
                     `half_even` (there is no default mode)"
                        .to_owned(),
                )
                .at("/rounding/mode", Reason::Missing)
                .expected(["half_up", "half_even"])
                .fix("give `rounding.mode`: `half_up` or `half_even`"),
            );
        }
        if self.decimal_places > MAX_DECIMAL_PLACES {
            found.push(
                FairmarkError::invalid(format!(
                    "`rounding.decimal_places` must be between 0 and {MAX_DECIMAL_PLACES} (got {})",
                    self.decimal_places
                ))
                .at("/rounding/decimal_places", Reason::Range)
                .expected([format!("a whole number from 0 to {MAX_DECIMAL_PLACES}")])
                .fix(format!(
                    "give `rounding.decimal_places` from 0 to {MAX_DECIMAL_PLACES}"
                )),
            );
        }
        found.finish()
    }

    /// The grid of the contractual regime (R39); `validate` has checked that the mode is given,
    /// so a missing mode here is an internal error, never a silent default.
    fn grid(&self) -> Result<Grid> {
        let mode = self.mode.ok_or(FairmarkError::Internal(
            "loans: the rounding mode was not checked",
        ))?;
        Ok(Grid {
            places: self.decimal_places,
            mode,
        })
    }
}

/// What the rounding of a schedule applies to (SPEC-0009 Amendment A R23).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoundingAppliesTo {
    /// The amount the schedule type keeps constant only: the instalment (`french`) or the
    /// principal portion (`fixed_amortisation_schedule`); interest portions are not rounded
    /// (the behaviour of version 3, R19).
    ConstantAmount,
    /// Every amount: the constant amount and the interest portion of each period, each
    /// interest rounded once from its exact value; the last instalment absorbs the residual
    /// (R24 to R27).
    EveryAmount,
}

/// JSON pointer of `rounding.applies_to`, required under `regime` `contractual` (Amendment B
/// R39; the default of R23 is the rule of versions 4 and 5).
const APPLIES_TO: &str = "/rounding/applies_to";

/// Rounding of an amortisation schedule: the amount the schedule type keeps constant (SPEC-0009
/// R19) and, with `applies_to` `every_amount`, every amount (Amendment A R23).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
// The schedule's own rounding keeps the name of the definition of version 3 in its schema; it
// adds `applies_to`, which `loans.instalment` does not accept (R31).
#[schemars(
    rename = "Rounding",
    extend("required" = ["decimal_places", "mode", "applies_to"])
)]
pub struct ScheduleRounding {
    /// Number of decimal places, from 0 to 6 (2 rounds to the cent).
    pub decimal_places: u32,
    /// `half_up` or `half_even`; required, there is no default mode. A missing mode is
    /// reported as `FM-E001` naming `rounding.mode` and its allowed values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<RoundingMode>,
    /// The mode of the contractual regime, required, no default: `constant_amount` (only the
    /// instalment of `french` or the principal portion of `fixed_amortisation_schedule`; the
    /// interest portions are not rounded and the identities hold within 10^-26 of the
    /// principal) or `every_amount` (also the interest portion of each period, rounded once from
    /// its exact value, the last instalment absorbing the residual, every identity exact;
    /// `principal` and `balloon_amount` must then have at most `decimal_places` places).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "RoundingAppliesTo")]
    pub applies_to: Option<RoundingAppliesTo>,
}

impl ScheduleRounding {
    /// The places and the mode, the rounding of the constant amount (R19).
    fn places_and_mode(&self) -> Rounding {
        Rounding {
            decimal_places: self.decimal_places,
            mode: self.mode,
        }
    }

    /// True when every amount is rounded (R24).
    fn every_amount(&self) -> bool {
        self.applies_to == Some(RoundingAppliesTo::EveryAmount)
    }
}

// ---------------------------------------------------------------- regimes (Amendment B)

/// How the amounts of a loan result are computed (SPEC-0009 Amendment B R38): required, with
/// no default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Regime {
    /// The amounts the borrower pays: every amount in the currency unit the analyst gives in
    /// `rounding` (its decimal places and mode); a schedule closes at exactly zero through the
    /// final adjustment.
    Contractual,
    /// The amounts of a model: no currency unit, but one common number of decimal places for
    /// the whole result, derived from the principal (`scale`), `half_even`, so that every row
    /// identity and the sum of the principal portions hold exactly.
    Analytical,
}

/// JSON pointer of `regime`.
const REGIME: &str = "/regime";

/// What each regime means, for the messages and fixes of R38.
const REGIMES: &str = "`contractual` (every amount rounded to the currency unit given in \
    `rounding`, as the borrower pays it) or `analytical` (every amount at one common scale \
    derived from the principal, with exact identities, no `rounding`)";

/// R38: the regime is given, `contractual` with `rounding`, `analytical` without; every error
/// is reported with the other input errors (ADR 0014 G5).
fn check_regime(regime: Option<Regime>, rounding_given: bool, found: &mut Found) {
    match (regime, rounding_given) {
        (None, _) => {
            found.push(
                FairmarkError::invalid(format!(
                    "`regime` is required: {REGIMES}; there is no default"
                ))
                .at(REGIME, Reason::Missing)
                .expected(["contractual", "analytical"])
                .fix(format!("give `regime`: {REGIMES}")),
            );
        }
        (Some(Regime::Contractual), false) => {
            found.push(
                FairmarkError::invalid(
                    "`regime` `contractual` needs `rounding` with its `decimal_places` and \
                     `mode`: the currency unit of every amount"
                        .to_owned(),
                )
                .at("/rounding", Reason::Missing)
                .between(["/rounding", REGIME])
                .fix(
                    "give `rounding` with `decimal_places` and `mode`, or use `regime` \
                      `analytical`",
                ),
            );
        }
        (Some(Regime::Analytical), true) => {
            found.push(
                FairmarkError::invalid(
                    "`regime` `analytical` has no currency unit, so `rounding` is not accepted: \
                     its scale is derived from the principal"
                        .to_owned(),
                )
                .at("/rounding", Reason::Conflict)
                .between(["/rounding", REGIME])
                .fix("remove `rounding`, or use `regime` `contractual`"),
            );
        }
        _ => {}
    }
}

/// The places and the mode every amount is rounded to: the `rounding` of the contractual regime,
/// or the scale of the analytical regime in `half_even` (R39, R41).
#[derive(Debug, Clone, Copy)]
struct Grid {
    places: u32,
    mode: RoundingMode,
}

impl Grid {
    fn tie(self) -> Tie {
        self.mode.tie()
    }

    fn describe(self) -> String {
        format!("{} decimal places, {}", self.places, self.mode.name())
    }

    /// The regular amount `x` rounded once from its exact value.
    fn apply(self, x: &Quotient) -> Result<Decimal> {
        x.rounded(self.places, self.tie())
    }
}

/// The analytical scale of R40, with what derived it.
#[derive(Debug, Clone)]
struct Scale {
    /// X = n × P × max(1 + max(i, 0), |w|), as its step writes it.
    x_text: String,
    /// The formula of X with its numbers.
    x_formula: String,
    q: u32,
    s0: u32,
    s: u32,
    /// The amounts whose places raised s above s0, with their places.
    raised_by: Vec<(&'static str, u32)>,
}

impl Scale {
    fn grid(&self) -> Grid {
        Grid {
            places: self.s,
            mode: RoundingMode::HalfEven,
        }
    }

    /// The derivation, for the convention and the step of R43.
    fn derivation(&self) -> String {
        let raised = if self.raised_by.is_empty() {
            String::new()
        } else {
            format!(
                "; raised to {} by the places of {}",
                self.s,
                self.raised_by
                    .iter()
                    .map(|(name, places)| format!("{name} ({places})"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        format!(
            "X = {} ({}), q = {}, s0 = {} (max(0, 28 − q)){raised}",
            self.x_text, self.x_formula, self.q, self.s0
        )
    }

    /// The convention and the step of the scale (R43).
    fn report(&self, ex: &mut Explain) {
        ex.convention(format!(
            "analytical: every amount at one common scale of {} decimal places derived from the \
             principal, half_even, not a currency unit",
            self.s
        ));
        ex.convention(format!(
            "scale: {}; X bounds every amount of the result, so that every amount, totals \
             included, is held exactly at this one scale",
            self.derivation()
        ));
        ex.step(
            "Scale of the analytical regime, s",
            self.derivation(),
            Decimal::from(self.s),
        );
    }
}

/// The decimal places of `x`, trailing zeros removed.
fn places_of(x: Decimal) -> u32 {
    x.normalize().scale()
}

/// R40: the scale of the analytical regime, before any amount is computed. `n` is the number of
/// instalments of the result (10000 in `loans.number_of_instalments`); `amounts` the principal,
/// the balloon amount and the instalment given, with their names, whose places can raise it.
fn analytical_scale(
    p: Decimal,
    i: Decimal,
    n: u32,
    amounts: &[(&'static str, Decimal)],
) -> Result<Scale> {
    let base = Exact::one().add(&Exact::of(i));
    let w = Exact::of(i).div(&base).ok_or(FairmarkError::Internal(
        "loans: a base of zero after the check of the rate",
    ))?;
    let w_abs = if w.is_negative() { w.neg() } else { w };
    let grown = if i.is_sign_negative() {
        Exact::one()
    } else {
        base.clone()
    };
    let (factor, factor_text) = if w_abs.compare(&grown).is_gt() {
        (w_abs, format!("|{i} / (1 + {i})|", i = operand(i)))
    } else if i.is_sign_negative() {
        (grown, "1".to_owned())
    } else {
        (grown, format!("(1 + {})", operand(i)))
    };
    let x = Exact::of(Decimal::from(n)).mul(&Exact::of(p)).mul(&factor);
    // q: the digits of the integer part of X, 0 below 1, counted against the powers of ten.
    let ten = Exact::of(Decimal::TEN);
    let mut power = Exact::one();
    let mut q = 0;
    while x.compare(&power).is_ge() && q < 64 {
        q += 1;
        power = power.mul(&ten);
    }
    let s0 = 28u32.saturating_sub(q);
    let mut s = s0;
    let mut raised_by = Vec::new();
    for (name, amount) in amounts {
        let places = places_of(*amount);
        if places > s0 {
            raised_by.push((*name, places));
        }
        s = s.max(places);
    }
    let x_text = match x.round().value() {
        Some(v) => text(v).to_string(),
        None => "beyond the decimal range".to_owned(),
    };
    Ok(Scale {
        x_text,
        x_formula: format!("{n} × {p} × {factor_text}", p = text(p)),
        q,
        s0,
        s,
        raised_by,
    })
}

/// R40: when the places of an amount given raise the analytical scale above s0, an amount beyond
/// the decimal range is not covered by the bound of R42 (c); the report names the amounts and
/// their places. `None` when the scale was not raised.
fn raised_scale_fix(scale: &Scale) -> Option<String> {
    if scale.raised_by.is_empty() {
        return None;
    }
    let raised = scale
        .raised_by
        .iter()
        .map(|(name, places)| format!("`{name}` ({places} decimal places)"))
        .collect::<Vec<_>>()
        .join(" and ");
    Some(format!(
        "the analytical scale is {} decimal places, raised from {} by {raised}: give the amount \
         with fewer decimal places, or use `regime` `contractual` with a currency unit",
        scale.s, scale.s0
    ))
}

/// What the contractual grid rounds in a result, for its convention and its `scale` (R43).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Applies {
    /// `loans.instalment`: the instalment.
    Instalment,
    /// A schedule under `every_amount`: every amount.
    EveryAmount,
    /// A schedule under `constant_amount`: the instalment of `french` or the principal portion
    /// of `fixed_amortisation_schedule` only; no common scale.
    ConstantAmount,
    /// `loans.number_of_instalments`: the declaration of the instalment.
    Count,
}

/// What the regime of one result decides, once for the three methods (R38 to R43): the grid of
/// its rounded amounts, the `scale` of the output and, under `analytical`, the derivation of the
/// scale that the report of an amount beyond the range reuses (R40).
struct Decided {
    regime: Regime,
    grid: Grid,
    /// The `scale` of the output: d or s; none under `constant_amount`.
    scale: Option<u32>,
    analytical: Option<Scale>,
}

impl Decided {
    /// The fix of an amount beyond the range when places of an input raised the analytical
    /// scale (R40), from the scale already derived.
    fn raised_fix(&self) -> Option<String> {
        self.analytical.as_ref().and_then(raised_scale_fix)
    }
}

/// The regime of a result (R38 to R43), with its conventions and its scale step: the grid of
/// `rounding` under `contractual`, the scale of R40 derived from `p`, `i`, `n` and `amounts`
/// under `analytical`. `check_regime` has paired them, so another pair is an internal error.
fn decide_regime(
    regime: Option<Regime>,
    rounding: Option<&Rounding>,
    applies: Applies,
    (p, i, n): (Decimal, Decimal, u32),
    amounts: &[(&'static str, Decimal)],
    ex: &mut Explain,
) -> Result<Decided> {
    match (regime, rounding) {
        (Some(Regime::Contractual), Some(r)) => {
            let grid = r.grid()?;
            let what = grid.describe();
            ex.convention(match applies {
                Applies::Instalment => format!(
                    "contractual: the instalment rounded to {what}, as chosen by the analyst; \
                     scale: the decimal places of the instalment; an amount given with more \
                     decimal places (the balloon amount) and the totals that include it keep \
                     those places"
                ),
                Applies::EveryAmount => {
                    format!("contractual: every amount rounded to {what}, as chosen by the analyst")
                }
                Applies::ConstantAmount => format!(
                    "contractual (constant_amount): the constant amount rounded to {what}, as \
                     chosen by the analyst; scale: none, since only the constant amount is at {} \
                     decimal places and the interest portions are not rounded",
                    grid.places
                ),
                Applies::Count => format!(
                    "contractual: the instalment declared rounded to {what}, as chosen by the \
                     analyst; scale: the decimal places of the schedule this count belongs to; \
                     the final instalment is exact, rounded once to a decimal"
                ),
            });
            if applies == Applies::ConstantAmount {
                return Ok(Decided {
                    regime: Regime::Contractual,
                    grid,
                    scale: None,
                    analytical: None,
                });
            }
            ex.step(
                "Scale of the contractual regime, d",
                format!("the decimal places of `rounding`: {}", grid.places),
                Decimal::from(grid.places),
            );
            Ok(Decided {
                regime: Regime::Contractual,
                grid,
                scale: Some(grid.places),
                analytical: None,
            })
        }
        (Some(Regime::Analytical), None) => {
            let scale = analytical_scale(p, i, n, amounts)?;
            scale.report(ex);
            Ok(Decided {
                regime: Regime::Analytical,
                grid: scale.grid(),
                scale: Some(scale.s),
                analytical: Some(scale),
            })
        }
        _ => Err(FairmarkError::Internal("loans: the regime was not checked")),
    }
}

/// The order of computation of a schedule (R43), shared by the three methods.
const ORDER_OF_COMPUTATION: &str = "order of computation: interest of each period on its \
    opening balance first, rounded once; principal portion by difference; closing balance by \
    difference; the last principal portion repays the opening balance";

/// R50: `FM-W024` when the periodic rate as the method uses it is below zero, at the rate field
/// given; the message states only what changes.
fn negative_rate_warning(form: &RateForm, i: Decimal, ex: &mut Explain) {
    if !i.is_sign_negative() || i.is_zero() {
        return;
    }
    let pointer = form.rate_fields().remove(0);
    let fields = if form.periodic_rate.is_some() {
        "`periodic_rate`".to_owned()
    } else {
        "`rate` with `compounding` and `payment_frequency`".to_owned()
    };
    ex.warn(
        WarningCode::NegativeLoanRate,
        Some(pointer.to_owned()),
        format!(
            "The periodic rate {i} (from {fields}) is below zero: the interest is below zero, \
             so the total interest is below zero and, in a schedule, a principal portion \
             exceeds its instalment wherever the interest is below zero; a present value at \
             that rate has discount factors above 1, so later amounts weigh more than earlier \
             ones, and the present value of the payments returned differs from the principal \
             by the discounted net rounding of interest, amplified by those factors; in a \
             schedule in advance below −50% a period, the interest in advance w × D exceeds the \
             balance in magnitude. The closing at zero, the row identities and the sum of the \
             principal portions hold as at a non-negative rate (exactly under `analytical` and \
             `every_amount`, within 10^-26 of the principal under `constant_amount`). The \
             result is computed as given.",
            i = text(i)
        ),
    );
}

/// The rate fields shared by the loan inputs (R1).
struct RateForm {
    rate: Option<Decimal>,
    compounding: Option<Compounding>,
    payment_frequency: Option<PaymentFrequency>,
    periodic_rate: Option<Decimal>,
}

impl RateForm {
    /// The fields that set the level instalment's annuity factor, for the report of SPEC-0015
    /// R19: the rate field given, then, in form (a), the fields its conversion depends on,
    /// and the number of instalments last.
    fn size_fields(&self) -> (&'static str, Vec<&'static str>) {
        let mut fields = self.rate_fields();
        let rate = fields.remove(0);
        fields.push("/number_of_instalments");
        (rate, fields)
    }

    /// The rate fields given: `/periodic_rate` in form (b); `/rate`, `/compounding` and
    /// `/payment_frequency` in form (a).
    fn rate_fields(&self) -> Vec<&'static str> {
        match self.periodic_rate {
            Some(_) => vec!["/periodic_rate"],
            None => vec!["/rate", "/compounding", "/payment_frequency"],
        }
    }
}

/// The fields of a loan amount beyond the decimal range, for the report of SPEC-0015 R13
/// (decision D27): `first` (`/principal`, or `/rounding` when the rounding causes it), the
/// principal when it is not first, the fields of the rate and the number of instalments
/// ([`RateForm::size_fields`]), then the balloon amount when given.
fn amount_fields(form: &RateForm, first: &'static str, balloon: bool) -> Vec<&'static str> {
    let (rate, others) = form.size_fields();
    let mut fields = vec![first];
    if first != PRINCIPAL {
        fields.push(PRINCIPAL);
    }
    fields.push(rate);
    fields.extend(others);
    if balloon {
        fields.push("/balloon_amount");
    }
    fields
}

/// JSON pointer of the principal, the first field of an amount beyond the decimal range.
const PRINCIPAL: &str = "/principal";

/// R1, R1a, R3: one rate form, complete, and a periodic rate above -100%; the checks that need
/// no conversion, so that they are reported with the other input errors (ADR 0014 G5).
fn check_rate_form(form: &RateForm) -> Result<()> {
    // Which form is given decides every check: each error reads the four fields.
    rate_form_errors(form).map_err(|e| {
        e.reads([
            "/rate",
            "/compounding",
            "/payment_frequency",
            "/periodic_rate",
        ])
    })
}

fn rate_form_errors(form: &RateForm) -> Result<()> {
    let form_a = [
        ("rate", form.rate.is_some()),
        ("compounding", form.compounding.is_some()),
        ("payment_frequency", form.payment_frequency.is_some()),
    ];
    let given: Vec<&str> = form_a.iter().filter(|f| f.1).map(|f| f.0).collect();
    if let Some(i) = form.periodic_rate {
        if !given.is_empty() {
            let mut pointers = vec!["/periodic_rate".to_owned()];
            pointers.extend(given.iter().map(|g| format!("/{g}")));
            return Err(FairmarkError::invalid(format!(
                "give the rate in one form only: `periodic_rate` (form b) conflicts with `{}` \
                 (form a); remove `periodic_rate` or remove `rate`, `compounding` and \
                 `payment_frequency`",
                given.join("`, `")
            ))
            .at("/periodic_rate", Reason::Conflict)
            .between(pointers)
            .fix(
                "remove `periodic_rate`, or remove `rate`, `compounding` and `payment_frequency`",
            ));
        }
        check_rate(i, "/periodic_rate")?;
        return Ok(());
    }
    if let (Some(rate), Some(compounding), Some(frequency)) =
        (form.rate, form.compounding, form.payment_frequency)
    {
        // The conversion's own check of the rate, so that a rate out of range is reported with
        // the other input errors (ADR 0014 G5); `periodic_rate` converts it again.
        return rates::convert(&ConvertInput {
            rate,
            from: compounding,
            to: frequency.compounding(),
        })
        .map(|_| ())
        .map_err(|e| {
            // The domain of the rate depends on its compounding (a continuous rate may be -2).
            rate_field("/rate", compounding.per_year())(e).between(["/rate", "/compounding"])
        });
    }
    if given.is_empty() {
        return Err(FairmarkError::invalid(
            "no rate: give `periodic_rate` (form b), or `rate` with `compounding` and \
             `payment_frequency` (form a)"
                .to_owned(),
        )
        .at("/periodic_rate", Reason::Missing)
        .between(["/periodic_rate", "/rate"])
        .fix("give `periodic_rate`, or `rate` with `compounding` and `payment_frequency`"));
    }
    let missing: Vec<&str> = form_a.iter().filter(|f| !f.1).map(|f| f.0).collect();
    Err(FairmarkError::invalid(format!(
        "rate form (a) needs `rate`, `compounding` and `payment_frequency`; missing `{}`: \
         add it, or give `periodic_rate` (form b) instead",
        missing.join("`, `")
    ))
    .at(format!("/{}", missing[0]), Reason::Missing)
    .between(missing.iter().map(|m| format!("/{m}")))
    .fix(format!(
        "add `{}`, or give `periodic_rate` instead",
        missing.join("`, `")
    )))
}

/// Reports the rate form and returns the periodic rate (R1, R1a, R3, R5); the form was checked
/// by [`check_rate_form`].
/// The rate per payment period, with its explain steps and conventions, and the building
/// blocks of `wide.rs` its conversion used: the caller states them once, with its own
/// ([`BuildingBlocks::report`]).
fn periodic_rate(form: &RateForm, ex: &mut Explain) -> Result<(Decimal, BuildingBlocks)> {
    periodic_rate_bounded(form, ex).map(|(i, blocks, _)| (i, blocks))
}

/// Decimal places of the ends of the intervals of `loans.number_of_instalments`: each end is
/// rounded outwards to this many places, so that it stays a bound and its products keep the
/// places the fixed width forms exactly ([`Exact::in_arithmetic`]).
const INTERVAL_PLACES: u32 = 40;

/// The gross periodic rates u = 1 + i that the rate given allows (maintainer decision of
/// 2026-12-28, SPEC-0009 R36 item 7): the exact rate the conversion stands for and the rate
/// the engine uses lie in [lo, hi]. For a rate given (form b) both ends are u.
#[derive(Debug, Clone)]
struct RateInterval {
    lo: Exact,
    hi: Exact,
    /// How the interval was found, as its step writes it.
    rule: String,
}

/// The interval of the gross periodic rate of form (a), from the one rounding of the periodic
/// rate, bounded in its direction (SPEC-0009 R36 item 7). The periodic rate i is one exact
/// expression of the rate given rounded once (`rates::periodic_equivalent_rate`, issue #561,
/// defect D-R), never a rate derived from a rounded intermediate:
/// - a whole ratio of the compoundings (m a multiple of m') or the rate given divided by m'
///   (the same compounding): i is the correctly rounded value, within half a unit of its last
///   place of the exact rate;
/// - otherwise (1 + r / m)^(m/m') − 1 or e^(r / m') − 1, a power or an exponential of
///   `wide.rs` rounded once: i is one of the two decimals next to the exact rate
///   (`rates::Direct`), so the exact rate lies within the gap between two decimals next to each
///   other. That gap is one unit of the last place of i when |i| is below 7, where every
///   decimal has 28 places, and at most ten units of it otherwise, where the places of two
///   neighbours can differ by one: the interval is i widened by that margin, and its lower end
///   is raised to a proven lower bound above zero of the exact gross rate when that is higher
///   (`rates::Direct::gross_lower_bound`; audit of 23e3002, R-A: at −65 compounded
///   continuously with annual payments u is 10^-28, one unit of its last place, and u − d = 0).
///
/// Each end is rounded outwards to [`INTERVAL_PLACES`]. `None` when the lower end of the gross
/// rate is not above zero: no interval bounds the rate.
fn rate_interval(
    rate: Decimal,
    compounding: Compounding,
    target: Compounding,
    i: Decimal,
) -> Result<Option<RateInterval>> {
    let u = Exact::one().add(&Exact::of(i));
    let unit = num::unit_in_the_last_place(i);
    let direct = rates::WholeRatio::of(compounding, target).is_none() && compounding != target;
    let (margin, rule) = if !direct {
        (
            Exact::of(unit)
                .mul(&Exact::unit_of_place(1))
                .mul(&Exact::of(Decimal::from(5))),
            format!(
                "1 + {i} ± {} / 2: one exact expression of the rate given, rounded once to \
                 the nearest decimal",
                text(unit),
                i = operand(i)
            ),
        )
    } else {
        let units = if i.abs() < Decimal::from(7) { 1 } else { 10 };
        let margin = num::mul(unit, Decimal::from(units))?;
        (
            Exact::of(margin),
            format!(
                "1 + {i} ± {}: one exact expression of the rate given, a power or an \
                 exponential rounded once, one of the two decimals next to the exact rate",
                text(margin),
                i = operand(i)
            ),
        )
    };
    // For a power or an exponential the lower end is never below a proven lower bound L above
    // zero of the exact gross rate (audit of 23e3002, R-A): a gross rate of one unit of its
    // last place less that unit is 0, and the exact rate is above zero. L is taken no higher
    // than u, so u stays inside. A correctly rounded rate is never closer to zero than half a
    // unit of its last place, so its lower end u − h is above zero already.
    let mut lo = u.sub(&margin);
    let mut rule = rule;
    let bound = if direct {
        rates::Direct::of(rate, compounding, target)?.gross_lower_bound()
    } else {
        None
    };
    if let Some(bound) = bound {
        let bound = if bound.compare(&u).is_gt() {
            u.clone()
        } else {
            bound
        };
        if bound.compare(&lo).is_gt() {
            lo = bound;
            rule.push_str(
                "; the lower end raised to a lower bound above zero of the exact gross rate",
            );
        }
    }
    let lo = lo.rounded_to(INTERVAL_PLACES, false);
    let hi = u.add(&margin).rounded_to(INTERVAL_PLACES, true);
    let (Some(lo), Some(hi)) = (lo, hi) else {
        return Ok(None);
    };
    // A gross rate of zero or below has no balance recurrence: no interval.
    if lo.is_negative() || lo.is_zero() {
        return Ok(None);
    }
    Ok(Some(RateInterval { lo, hi, rule }))
}

/// [`periodic_rate`] with the interval of the gross periodic rate the rate given allows
/// ([`RateInterval`]): both ends u for a rate given, `None` when no interval bounds it.
fn periodic_rate_bounded(
    form: &RateForm,
    ex: &mut Explain,
) -> Result<(Decimal, BuildingBlocks, Option<RateInterval>)> {
    check_rate_form(form)?;
    if let Some(i) = form.periodic_rate {
        ex.convention("rate form (b): rate per payment period, as given");
        ex.convention(format!("periodic rate: {i}", i = text(i)));
        ex.step("Periodic rate (given)", format!("{i}", i = text(i)), i);
        let u = Exact::one().add(&Exact::of(i));
        let interval = RateInterval {
            lo: u.clone(),
            hi: u,
            rule: "the rate given: no rounding".to_owned(),
        };
        return Ok((i, BuildingBlocks::default(), Some(interval)));
    }
    let (Some(rate), Some(compounding), Some(frequency)) =
        (form.rate, form.compounding, form.payment_frequency)
    else {
        return Err(FairmarkError::Internal("rate form not checked"));
    };
    let target = frequency.compounding();
    // The rule is that of the given compounding: the conversion raises the rate's error.
    let at_rate = rate_field("/rate", compounding.per_year());
    let (_, conversion) = rates::convert(&ConvertInput {
        rate,
        from: compounding,
        to: target,
    })
    .map_err(&at_rate)?;
    for step in conversion.steps {
        ex.step(
            format!("Rate conversion: {}", step.label.to_lowercase()),
            step.formula,
            step.value,
        );
    }
    let per_year = frequency.per_year();
    let periodic = rates::periodic_equivalent_rate(rate, compounding, target)?;
    let i = periodic.value;
    if i <= -Decimal::ONE {
        // Not reached: a rate that passed the conversion has a periodic rate above -1, so
        // reaching this is a defect, not an input error.
        return Err(FairmarkError::Internal(
            "periodic rate at or below -1 after a valid rate conversion",
        ));
    }
    present_value::step(ex, "Periodic rate", &periodic);
    ex.convention(format!(
        "rate form (a): annual borrowing rate {rate} converted to the rate per payment period",
        rate = text(rate)
    ));
    ex.convention(format!("source compounding: {}", compounding.label()));
    ex.convention(format!(
        "payment frequency: {} ({per_year} instalments a year); periodic rate = rate per \
         period of the equivalent rate with {}, computed as one exact expression of the given \
         rate rounded once, never from the rounded growth over one year",
        frequency.name(),
        target.label(),
    ));
    ex.convention(format!("periodic rate: {i}", i = text(i)));
    let interval = rate_interval(rate, compounding, target, i)?;
    Ok((i, rates::conversion_blocks(compounding, target), interval))
}

fn timing_convention(timing: AnnuityTiming) -> &'static str {
    match timing {
        AnnuityTiming::Ordinary => {
            "payments in arrears: instalment k at the end of period k (time k)"
        }
        AnnuityTiming::Due => {
            "payments in advance: instalment k at the beginning of period k (time k − 1)"
        }
    }
}

/// R47 in `loans.instalment` and `loans.number_of_instalments` (review of #603): with payments
/// in advance, the interest each instalment carries, as in the schedule the result belongs to.
const ADVANCE_INTEREST: &str = "interest with payments in advance (a Fairmark convention, \
    derived from the financial equivalence): each instalment carries the interest accrued since \
    the payment before it, so the first one carries none; in the schedule this result belongs to \
    (`loans.amortisation_schedule`), only an interest-only period pays its interest in advance, \
    w × balance with w = i / (1 + i)";

fn check_principal(principal: Decimal) -> Result<()> {
    if principal <= Decimal::ZERO {
        return Err(FairmarkError::invalid(format!(
            "`principal` must be greater than 0 (got {principal})",
            principal = text(principal)
        ))
        .at("/principal", Reason::Range)
        .expected(["an amount greater than 0"]));
    }
    Ok(())
}

/// The balloon amount with its convention; `FM-E020` outside 0 ≤ B < P (R7, R17). It is paid at
/// t = n in both timings: with the last instalment in arrears, one period after it in advance
/// (R46).
fn balloon(
    principal: Decimal,
    balloon: Option<Decimal>,
    timing: AnnuityTiming,
    ex: &mut Explain,
) -> Result<Decimal> {
    let b = balloon.unwrap_or_default();
    if b < Decimal::ZERO || b >= principal {
        return Err(FairmarkError::BalloonOutOfRange(format!(
            "`balloon_amount` must be at least 0 and below `principal` ({principal}); got {b}",
            principal = text(principal),
            b = text(b)
        ))
        .at("/balloon_amount", Reason::Range)
        .between(["/balloon_amount", "/principal"]));
    }
    ex.convention(match balloon {
        Some(v) => format!(
            "balloon amount: {v} (given), paid at t = n: {when}",
            v = text(v),
            when = match timing {
                AnnuityTiming::Ordinary => "with the last instalment in arrears",
                AnnuityTiming::Due => "one period after the last instalment in advance",
            }
        ),
        None => "balloon amount: 0 (default)".to_owned(),
    });
    Ok(b)
}

/// The building blocks [`level_instalment`] uses: none at a rate of zero (the limit form
/// `(P − B) / n`), otherwise the annuity factor and the present value of the balloon, exact
/// and rounded once.
fn level_blocks(i: Decimal) -> BuildingBlocks {
    BuildingBlocks {
        exact: !i.is_zero(),
        series: false,
    }
}

/// The expression of a regular amount of a loan (SPEC-0009 R19, decisions of 2026-12-22), written
/// once over [`Rational`] and evaluated by the fast path of ADR 0019 P2 (a fixed width with a
/// proven error bound), with the exact rational as its fallback ([`round_once`]).
#[derive(Debug, Clone, Copy)]
enum Amount {
    /// The level instalment of R6: (P (1 + i)^n − B) i / ((1 + i)^n − 1), divided by (1 + i)
    /// when due.
    Level {
        p: Decimal,
        b: Decimal,
        i: Decimal,
        n: u32,
        due: bool,
    },
    /// (P − B) / n: the level instalment at a rate of zero, the principal portion of R14.
    Ratio { p: Decimal, b: Decimal, n: u32 },
    /// (P − B / (1 + i)) / n: the principal portion of a fixed amortisation schedule in advance
    /// with a balloon amount paid at t = n (Amendment B R46).
    RatioAdvance {
        p: Decimal,
        b: Decimal,
        i: Decimal,
        n: u32,
    },
}

impl Expression for Amount {
    fn value<T: Rational>(&self) -> Option<T> {
        match *self {
            Self::Ratio { p, b, n } => T::of(p).sub(&T::of(b)).div(&T::of(Decimal::from(n))),
            Self::RatioAdvance { p, b, i, n } => {
                let base = T::of(Decimal::ONE).add(&T::of(i));
                T::of(p)
                    .sub(&T::of(b).div(&base)?)
                    .div(&T::of(Decimal::from(n)))
            }
            Self::Level { p, b, i, n, due } => {
                let one = T::of(Decimal::ONE);
                let base = one.add(&T::of(i));
                // The power of `wide.rs`, at the fixed width or exact (decision D13 allows it;
                // written as a path, so that it reads as the power of `Rational`).
                let growth = Rational::powi(&base, n);
                let level = T::of(p)
                    .mul(&growth)
                    .sub(&T::of(b))
                    .mul(&T::of(i))
                    .div(&growth.sub(&one))?;
                if due {
                    level.div(&base)
                } else {
                    Some(level)
                }
            }
        }
    }
}

/// A regular amount of a loan: its expression, its exact value rounded once to a decimal, and
/// the expression with its numbers for the steps. A rounding chosen by the input rounds the
/// exact value once ([`Quotient::rounded`]), so the amount shown unrounded and the amount
/// rounded come from the same number.
struct Quotient {
    amount: Amount,
    /// The exact value rounded once to a decimal (28 to 29 significant digits).
    value: Decimal,
    formula: String,
}

impl Quotient {
    fn of(amount: Amount, formula: String) -> Result<Self> {
        let (rounded, _) = round_once(&amount)
            .ok_or(FairmarkError::Internal("a regular amount divided by zero"))?;
        let value = rounded
            .value()
            .ok_or(FairmarkError::Overflow("regular amount"))?;
        Ok(Self {
            amount,
            value,
            formula,
        })
    }

    /// The exact value rounded once to `places` decimal places, a tie decided by `tie`: at the
    /// fixed width when its bound decides, exactly otherwise (the result is the exact one in
    /// both cases).
    fn rounded(&self, places: u32, tie: Tie) -> Result<Decimal> {
        if let Some(fast) = self
            .amount
            .value::<Bounded>()
            .and_then(|fast| fast.round_to(places, tie))
        {
            return Ok(fast);
        }
        self.rounded_exactly(places, tie)
    }

    /// [`Quotient::rounded`] by the exact rational alone: the reference of the fast path.
    fn rounded_exactly(&self, places: u32, tie: Tie) -> Result<Decimal> {
        self.amount
            .value::<Exact>()
            .ok_or(FairmarkError::Internal("a regular amount divided by zero"))?
            .round_to(places, tie)
            .ok_or(FairmarkError::Overflow("rounding"))
    }
}

/// The constant instalment of R6, unrounded, with its steps: the present value at the periodic
/// rate `i` of `n` instalments and of `b` at the end of period `n` equals `p`.
///
/// The present value of the balloon is the amount divided by its compounding factor
/// `(1 + i)^n`, rounded once by the shared function (SPEC-0015 R5). An annuity factor beyond
/// the decimal range, at a periodic rate so close to -100% that the debt cannot be held, is
/// the `FM-E008` of R19 at the rate field given (`form`), never an instalment of 0.
fn level_instalment(
    p: Decimal,
    b: Decimal,
    i: Decimal,
    n: u32,
    timing: AnnuityTiming,
    form: &RateForm,
    ex: &mut Explain,
) -> Result<Quotient> {
    if i.is_zero() {
        let formula = format!("({p} − {b}) / {n}", p = text(p), b = operand(b));
        let a = Quotient::of(Amount::Ratio { p, b, n }, formula)?;
        ex.step(
            "Instalment (rate zero, limit form)",
            a.formula.clone(),
            a.value,
        );
        return Ok(a);
    }
    // The factor first: the report of R19 does not depend on the balloon amount. The factor and
    // the present value of the balloon are the checks of R19 and of decision D26 of SPEC-0015
    // and steps of the explain; the instalment is the exact rational below, which they do not
    // enter.
    let (_factor, steps) =
        tvm::annuity_factor(i, Decimal::ZERO, n, timing).map_err(|e| match e {
            FairmarkError::Overflow(_) => {
                let (rate, others) = form.size_fields();
                error::instalment_beyond_range(rate, &others)
            }
            other => other,
        })?;
    if !b.is_zero() {
        // A balloon worth more at the start than a decimal holds is refused at the rate, with
        // the balloon among the fields to change (SPEC-0015 decision D26).
        let pv_b =
            present_value::present_value(b, &CompoundingFactor::periodic(i, Decimal::from(n))?)
                .map_err(|e| match e {
                    FairmarkError::Overflow(_) => {
                        let (rate, mut others) = form.size_fields();
                        others.push("/balloon_amount");
                        error::balloon_beyond_range(rate, &others)
                    }
                    other => other,
                })?;
        present_value::step(ex, "Present value of the balloon amount", &pv_b);
    }
    ex.steps.extend(tvm::level_factor_steps(steps, i, n));
    let a = exact_level_instalment(p, b, i, n, timing)?;
    ex.convention(
        "level instalment: the exact rational (P (1 + i)^m − B) × i / ((1 + i)^m − 1) over the m \
         amortising periods (n, or n − g after a grace period), divided by (1 + i) when paid in \
         advance (the balloon amount paid at \
         t = n in both timings); its step shows it rounded once to a decimal, and the instalment \
         used is the same exact rational rounded once to the grid of the regime (the decimal \
         places of `rounding` under `contractual`, the scale s under `analytical`), never the \
         decimal shown rounded again; the annuity factor and the present value of the balloon \
         amount shown are rounded values that do not enter it",
    );
    ex.step(
        "Instalment (computed exactly and rounded once)",
        a.formula.clone(),
        a.value,
    );
    Ok(a)
}

/// The level instalment of R6 as one exact rational (decision of 2026-12-22, numerical audit of
/// #516, F8): A = (P (1 + i)^n − B) i / ((1 + i)^n − 1), the form of R6 multiplied above and
/// below by (1 + i)^n so that no power is inverted, divided by (1 + i) when due. The power is
/// exact (`wide::Exact::powi`); the decimals shown in the steps before it (the annuity factor,
/// the present value of the balloon) are rounded once each and do not enter it.
fn exact_level_instalment(
    p: Decimal,
    b: Decimal,
    i: Decimal,
    n: u32,
    timing: AnnuityTiming,
) -> Result<Quotient> {
    let due = timing == AnnuityTiming::Due;
    let formula = format!(
        "({p} × (1 + {i})^{n} − {b}) × {i} / ((1 + {i})^{n} − 1){due}",
        p = text(p),
        b = operand(b),
        i = operand(i),
        due = if due {
            format!(" / (1 + {})", operand(i))
        } else {
            String::new()
        },
    );
    Quotient::of(Amount::Level { p, b, i, n, due }, formula)
}

fn rounding_convention(grid: Grid, what: &str) -> String {
    format!("rounding: {}, applied to the {what}", grid.describe())
}

// ---------------------------------------------------------------- loans.instalment

/// Input of `loans.instalment`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
// `regime` is required: optional only in Rust, so that its absence is reported with the other
// input errors and a fix that names both regimes (R38).
#[schemars(extend("required" = ["principal", "number_of_instalments", "timing", "regime"]))]
pub struct InstalmentInput {
    /// Amount borrowed, in currency units, greater than zero.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub principal: Decimal,
    /// Annual borrowing rate, decimal fraction (0.05 = 5% a year), quoted with `compounding`.
    /// Rate form (a): give it with `compounding` and `payment_frequency`, or give
    /// `periodic_rate` instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<Decimal>,
    /// Compounding of `rate` (form a); required with `rate`, no default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compounding: Option<Compounding>,
    /// Instalments per year (form a): `annual`, `semi_annual`, `four_monthly` (3 a year),
    /// `quarterly`, `bimonthly` (every two months, 6 a year) or `monthly`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_frequency: Option<PaymentFrequency>,
    /// Rate per payment period, decimal fraction (form b), greater than -1; instead of `rate`,
    /// `compounding` and `payment_frequency`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub periodic_rate: Option<Decimal>,
    /// Number of instalments, from 1 to 10000.
    pub number_of_instalments: u32,
    /// `ordinary` (in arrears: instalment k at the end of period k) or `due` (in advance: at the
    /// beginning of period k).
    pub timing: AnnuityTiming,
    /// Amount repaid at the end of the last period on top of the last instalment, in currency
    /// units, at least 0 and lower than the principal. Default: 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub balloon_amount: Option<Decimal>,
    /// The currency unit of the instalment, its decimal places and mode: required under
    /// `regime` `contractual`, refused under `analytical`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rounding: Option<Rounding>,
    /// `contractual` (the instalment rounded once to `rounding`) or `analytical` (rounded once,
    /// `half_even`, to the scale derived from the principal, the rate and the number of
    /// instalments). Required, no default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Regime")]
    pub regime: Option<Regime>,
}

/// Output of `loans.instalment`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct InstalmentOutput {
    /// Constant instalment, in currency units, rounded once to the grid of the regime.
    pub instalment: Decimal,
    /// Rate per payment period used, decimal fraction.
    pub periodic_rate: Decimal,
    /// Instalments times their number, plus the balloon amount, in currency units.
    pub total_paid: Decimal,
    /// Total paid less the principal, in currency units.
    pub total_interest: Decimal,
    /// The regime used, as given.
    pub regime: Regime,
    /// Decimal places: under `contractual` those of the instalment, the places of `rounding`
    /// (a balloon amount given with more places, and the totals that include it, keep those
    /// places); under `analytical` the scale derived from the principal, the places of every
    /// amount of the result.
    pub scale: u32,
}

/// Every input error of `instalment`, without computing (ADR 0014 G5).
fn check_instalment(input: &InstalmentInput) -> Result<()> {
    // Every input error is reported (ADR 0014 G5), in the order of the checks.
    let mut found = Found::new();
    let principal_valid = found.check(check_principal(input.principal));
    found.check(check_periods(
        input.number_of_instalments,
        "/number_of_instalments",
    ));
    check_regime(input.regime, input.rounding.is_some(), &mut found);
    // The rounding is checked unless the regime refuses it, so that no error hides another.
    if let Some(r) = input
        .rounding
        .as_ref()
        .filter(|_| input.regime != Some(Regime::Analytical))
    {
        // Checked unless the regime refuses the rounding.
        found.check(r.validate().map_err(|e| e.reads([REGIME])));
    }
    found.check(check_rate_form(&RateForm {
        rate: input.rate,
        compounding: input.compounding,
        payment_frequency: input.payment_frequency,
        periodic_rate: input.periodic_rate,
    }));
    // The balloon is compared with the principal: skipped when the principal is refused.
    if principal_valid {
        let mut scratch = Explain::new("");
        found.check(
            balloon(
                input.principal,
                input.balloon_amount,
                input.timing,
                &mut scratch,
            )
            .map(|_| ()),
        );
    }
    found.finish()
}

pub fn instalment(input: &InstalmentInput) -> Result<(InstalmentOutput, Explain)> {
    check_instalment(input)?;
    let mut ex = Explain::new(
        "A = (P − B (1 + i)^−n) × i / (1 − (1 + i)^−n), divided by (1 + i) if due; \
         (P − B) / n when i = 0",
    );
    ex.convention(timing_convention(input.timing));
    if input.timing == AnnuityTiming::Due {
        ex.convention(ADVANCE_INTEREST);
    }
    let form = RateForm {
        rate: input.rate,
        compounding: input.compounding,
        payment_frequency: input.payment_frequency,
        periodic_rate: input.periodic_rate,
    };
    let (i, conversion) = periodic_rate(&form, &mut ex)?;
    negative_rate_warning(&form, i, &mut ex);
    // The arithmetic of `wide.rs` this result used (constitution II): the conversion of the
    // rate and, at a rate other than zero, the level annuity factor and the present value of
    // the balloon, each exact and rounded once.
    conversion.and(level_blocks(i)).report(&mut ex);
    let b = balloon(input.principal, input.balloon_amount, input.timing, &mut ex)?;
    let n = input.number_of_instalments;
    let decided = decide_regime(
        input.regime,
        input.rounding.as_ref(),
        Applies::Instalment,
        (input.principal, i, n),
        &[("principal", input.principal), ("balloon_amount", b)],
        &mut ex,
    )?;
    let (regime, grid) = (decided.regime, decided.grid);
    ex.convention(ORDER_OF_COMPUTATION);
    ex.convention(match regime {
        Regime::Contractual => rounding_convention(grid, "instalment"),
        Regime::Analytical => format!(
            "rounding: the instalment rounded once to the scale, {}",
            grid.describe()
        ),
    });
    ex.convention(
        "totals: number of instalments × instalment (as returned) + balloon amount; with \
         rounding, the final adjustment is computed by loans.amortisation_schedule",
    );
    ex.convention(num::formulas_convention("the total paid"));
    // An instalment or a total beyond the decimal range names the principal first (SPEC-0015
    // decision D27); the reports of R19 and of the balloon are kept.
    let fields = amount_fields(&form, PRINCIPAL, input.balloon_amount.is_some());
    let located = error::locate_overflow(fields[0], &fields[1..]);
    let raised = decided.raised_fix();
    let beyond = |e: FairmarkError| {
        let overflow = matches!(e, FairmarkError::Overflow(_));
        let e = located(e);
        match (&raised, overflow) {
            (Some(fix), true) => e.fix(fix.clone()),
            _ => e,
        }
    };
    let level =
        level_instalment(input.principal, b, i, n, input.timing, &form, &mut ex).map_err(beyond)?;
    let a = round_regular(&level, grid, "instalment", &mut ex).map_err(beyond)?;
    // n × A + B, computed exactly and rounded once (ADR 0019 decision 8).
    let total_paid = num::once(
        &Exact::of(Decimal::from(n))
            .mul(&Exact::of(a))
            .add(&Exact::of(b)),
        "the total paid",
    )
    .map_err(beyond)?;
    ex.step(
        "Total paid",
        format!("{n} × {a} + {b}", a = operand(a), b = operand(b)),
        total_paid,
    );
    let total_interest = num::sub(total_paid, input.principal).map_err(beyond)?;
    ex.step(
        "Total interest",
        format!(
            "{total_paid} − {}",
            operand(input.principal),
            total_paid = text(total_paid)
        ),
        total_interest,
    );
    Ok((
        InstalmentOutput {
            instalment: a,
            periodic_rate: i,
            total_paid,
            total_interest,
            regime,
            scale: grid.places,
        },
        ex,
    ))
}

// ---------------------------------------------------------------- loans.number_of_instalments

/// Input of `loans.number_of_instalments`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
// `regime` is required: optional only in Rust, so that its absence is reported with the other
// input errors and a fix that names both regimes (R38).
#[schemars(extend("required" = ["principal", "instalment", "timing", "regime"]))]
pub struct NumberOfInstalmentsInput {
    /// Amount borrowed, in currency units, greater than zero.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub principal: Decimal,
    /// Annual borrowing rate, decimal fraction (0.05 = 5% a year), quoted with `compounding`.
    /// Rate form (a): give it with `compounding` and `payment_frequency`, or give
    /// `periodic_rate` instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<Decimal>,
    /// Compounding of `rate` (form a); required with `rate`, no default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compounding: Option<Compounding>,
    /// Instalments per year (form a): `annual`, `semi_annual`, `four_monthly` (3 a year),
    /// `quarterly`, `bimonthly` (every two months, 6 a year) or `monthly`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_frequency: Option<PaymentFrequency>,
    /// Rate per payment period, decimal fraction (form b), greater than -1; instead of `rate`,
    /// `compounding` and `payment_frequency`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub periodic_rate: Option<Decimal>,
    /// Constant instalment, in currency units; it must exceed the interest of the first period.
    /// Under `contractual` it has at most `rounding.decimal_places` decimal places.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub instalment: Decimal,
    /// `ordinary` (in arrears: instalment k at the end of period k) or `due` (in advance: at the
    /// beginning of period k).
    pub timing: AnnuityTiming,
    /// How the instalment was rounded, its decimal places and mode: required under `regime`
    /// `contractual`, refused under `analytical`. It sets the uncertainty e_A of the
    /// instalment, half a unit of its decimal places, which decides only the notice FM-W025 and
    /// the warning FM-W022, never the count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rounding: Option<Rounding>,
    /// `contractual` (the instalment is an amount rounded to `rounding`) or `analytical` (an
    /// amount of the analytical regime, at its scale, rounded `half_even`). Required, no
    /// default; the count and the final instalment are the same in both regimes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Regime")]
    pub regime: Option<Regime>,
}

/// Output of `loans.number_of_instalments`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct NumberOfInstalmentsOutput {
    /// Rate per payment period used, decimal fraction.
    pub periodic_rate: Decimal,
    /// Exact number of periods n* that repays the loan with the given instalment, in periods.
    pub exact_number_of_periods: Decimal,
    /// Number of instalments (a count of payment periods), from 1 to 10000: N0, the first
    /// instalment whose exact amount owed does not exceed the instalment, the mathematical
    /// count; the contractual reading, when the last instalment is only the residual of the
    /// declared rounding, is the notice FM-W025 (SPEC-0009 R45).
    pub number_of_instalments: u32,
    /// Amount of the last instalment, in currency units: the exact amount owed on its payment
    /// date, at most the instalment and above zero, rounded once to a decimal, so that the
    /// outstanding balance is exactly zero.
    pub final_instalment: Decimal,
    /// The regime used, as given.
    pub regime: Regime,
    /// The decimal places of the schedule this count belongs to: `rounding.decimal_places`
    /// (`contractual`) or the analytical scale derived with 10000 instalments (`analytical`);
    /// the final instalment is exact, rounded once to a decimal.
    pub scale: u32,
}

/// The guidance of `FM-W022`, which depends on the regime (decision 1 of 2026-12-30 on R45):
/// under `contractual` the declaration is the narrowest there is; under `analytical` an
/// instalment of at most 6 decimal places, the most `rounding` declares, may be an amount the
/// contract rounds.
fn undetermined_count_guidance(regime: Regime, places: u32) -> String {
    match regime {
        Regime::Contractual => "The count stands for the instalment as declared; no other \
            declaration narrows the interval."
            .to_owned(),
        Regime::Analytical if places <= MAX_DECIMAL_PLACES => format!(
            "If the instalment is an amount the contract rounds, declare it: `regime` \
             `contractual` with `rounding.decimal_places` {places} and its `rounding.mode`; \
             otherwise the count stands for the instalment as given."
        ),
        Regime::Analytical => "The count stands for the instalment as given.".to_owned(),
    }
}

/// Every input error of `number_of_instalments`, without computing (ADR 0014 G5).
fn check_number_of_instalments(input: &NumberOfInstalmentsInput) -> Result<()> {
    let mut found = Found::new();
    found.check(check_principal(input.principal));
    check_regime(input.regime, input.rounding.is_some(), &mut found);
    if let Some(r) = input
        .rounding
        .as_ref()
        .filter(|_| input.regime != Some(Regime::Analytical))
    {
        let valid = found.check(r.validate().map_err(|e| e.reads([REGIME])));
        // R45 item 1: the instalment is an amount at the declared decimal places.
        let given = places_of(input.instalment);
        if valid && given > r.decimal_places {
            found.push(
                FairmarkError::invalid(format!(
                    "`instalment` ({a}) has {given} decimal places, more than \
                     `rounding.decimal_places` ({d}): under `regime` `contractual` the \
                     instalment is an amount rounded to the declared places",
                    a = text(input.instalment),
                    d = r.decimal_places
                ))
                .at("/instalment", Reason::Range)
                .between(["/instalment", "/rounding/decimal_places"])
                // Checked when the regime takes the rounding and the rounding is valid.
                .reads([REGIME, "/rounding/mode"])
                .fix(if given > MAX_DECIMAL_PLACES {
                    // No `rounding` can declare more than 6 places (review of #603, S7).
                    format!(
                        "give `instalment` to {} decimal places, or use `regime` `analytical`: \
                         its {given} decimal places are more than `rounding` can declare (at \
                         most {MAX_DECIMAL_PLACES})",
                        r.decimal_places
                    )
                } else {
                    format!(
                        "give `instalment` to {} decimal places, or declare the places it has in \
                         `rounding.decimal_places`",
                        r.decimal_places
                    )
                }),
            );
        }
    }
    found.check(check_rate_form(&RateForm {
        rate: input.rate,
        compounding: input.compounding,
        payment_frequency: input.payment_frequency,
        periodic_rate: input.periodic_rate,
    }));
    found.finish()
}

pub fn number_of_instalments(
    input: &NumberOfInstalmentsInput,
) -> Result<(NumberOfInstalmentsOutput, Explain)> {
    check_number_of_instalments(input)?;
    let (p, a) = (input.principal, input.instalment);
    let mut ex = Explain::new(
        "n* = −ln((A (1 + i) − i b_1) / (A (1 + i))) / ln(1 + i), b_1 = P (1 + i) (ordinary) or \
         P (due); n* = P / A when i = 0; N0 = the first k whose exact amount owed b_k, from the \
         balance recurrence b_k = (b_(k−1) − A) (1 + i), does not exceed A; the interval \
         [n_lo, n_hi] of the instalments within e_A and the rates the rate given allows decides \
         only the notice FM-W025 and the warning FM-W022",
    );
    ex.convention(timing_convention(input.timing));
    if input.timing == AnnuityTiming::Due {
        ex.convention(ADVANCE_INTEREST);
    }
    let form = RateForm {
        rate: input.rate,
        compounding: input.compounding,
        payment_frequency: input.payment_frequency,
        periodic_rate: input.periodic_rate,
    };
    let (i, conversion, interval) = periodic_rate_bounded(&form, &mut ex)?;
    negative_rate_warning(&form, i, &mut ex);
    // R40, R45: the declaration of the instalment, its places; the analytical scale uses
    // 10000 instalments, the most allowed, so that e_A is known before the count.
    let decided = decide_regime(
        input.regime,
        input.rounding.as_ref(),
        Applies::Count,
        (p, i, MAX_PERIODS),
        &[("principal", p), ("instalment", a)],
        &mut ex,
    )?;
    let (regime, grid) = (decided.regime, decided.grid);
    ex.convention(format!(
        "{ORDER_OF_COMPUTATION}, in the schedule this count belongs to \
         (`loans.amortisation_schedule`)"
    ));
    ex.convention(format!(
        "e_A = 10^-{places} / 2 = {e_a}, from the declared rounding: half a unit of the {places} \
         decimal places of {source}, never from the digits of the instalment",
        e_a = declared_uncertainty(grid.places)
            .exact_text(INTERVAL_PLACES)
            .ok_or(FairmarkError::Internal("loans: e_A as text"))?,
        places = grid.places,
        source = match regime {
            Regime::Contractual => "`rounding`, rounded to nearest by its mode",
            Regime::Analytical => "the analytical scale, rounded half_even",
        }
    ));
    ex.convention(
        "number of instalments (SPEC-0009 R45, decision D1): N0, the first k whose exact \
         amount owed does not exceed the instalment, the smallest whole number not below the \
         exact number of periods n*, whatever the interval; every instalment within e_A of the \
         one given and every rate the rate given allows, from u_lo to u_hi, repays the loan in \
         a fractional number of instalments between its values at the fast corner (A + e_A, \
         u_lo) and the slow corner (A − e_A, u_hi); n_lo is the first k whose balance at the \
         fast corner is at most zero and n_hi the last k whose balance at the slow corner is at \
         least zero, each found on exact values with no tolerance; when n_lo = n_hi = N0 − 1 \
         the notice FM-W025 gives the contractual reading, N0 − 1 instalments with the final \
         adjustment; when the interval holds more than one whole number or its slow corner \
         does not repay the loan within the instalments allowed, the warning FM-W022; e_A, u_lo \
         and u_hi are written exactly in the formulas of their steps, and their values are \
         rounded once",
    );
    ex.convention(num::formulas_convention(
        "the first amount owed b_1, held exactly in the recurrence, the balances at the corners \
         and the final instalment (the balance recurrence held exactly from b_1)",
    ));
    ex.convention(
        "the exact number of periods is computed from the exact share of the instalment left \
         after the interest on b_1, (A (1 + i) − i b_1) / (A (1 + i)): no quotient is rounded \
         before the logarithms; the amount the instalment must exceed, i b_1 / (1 + i), is \
         computed exactly and rounded towards zero, so an instalment one unit of its last digit \
         above it repays the loan",
    );
    ex.convention(
        "final instalment: the exact amount owed on its payment date, at most the instalment \
         and above zero, rounded once to a decimal (not to the grid of the regime), so that the \
         outstanding balance is exactly zero",
    );
    // A periodic rate whose base 1 + i exceeds the decimal range, at the rate field given
    // (SPEC-0015 decision D27); form (a) is refused by the conversion first (decision D19).
    num::one_plus(i).map_err(|_| {
        let (rate, _) = form.size_fields();
        rate_field(rate, None)(error::base_beyond_range(i, 1))
    })?;
    // An amount beyond the decimal range names the principal, the rate fields and the timing
    // (SPEC-0015 decision D27).
    let amount_fields: Vec<&str> = form.rate_fields().into_iter().chain(["/timing"]).collect();
    let beyond = error::locate_overflow(PRINCIPAL, &amount_fields);
    // The arithmetic of `wide.rs` this result used (constitution II): the conversion of the
    // rate and the two logarithms. The closed formulas are stated by their own convention.
    conversion
        .and(BuildingBlocks {
            exact: false,
            series: !i.is_zero(),
        })
        .report(&mut ex);
    // The first amount owed, on the payment date of the first instalment: P (1 + i) in
    // arrears, the principal in advance. It is held exactly in the recurrence and in every
    // formula below (maintainer decision of 2026-12-28): its step shows it rounded once.
    let arrears = matches!(input.timing, AnnuityTiming::Ordinary);
    let first_text = if arrears {
        let first = num::grown(p, i).map_err(&beyond)?;
        let written = format!("{p} × (1 + {i})", p = text(p), i = operand(i));
        ex.step("First amount owed, b_1", written.clone(), first);
        written
    } else {
        ex.step(
            "First amount owed, b_1",
            "the principal as given: the first instalment is paid at once",
            p,
        );
        text(p).to_string()
    };
    // One condition, one code: an instalment that never repays the loan is FM-E021 whatever
    // the sign of the rate (with a negative rate and an instalment <= 0 the balance never
    // reaches zero either). Decision 3, maintainer, 2026-11-08. The condition is the one of
    // the balance recurrence itself, on exact values (maintainer rule of 2026-12-26; SPEC-0009
    // R36): b_2 = (b_1 − A) × (1 + i) is below b_1 exactly when A × (1 + i) > i × b_1, that is
    // A > i × b_1 / (1 + i). The amounts owed then fall at every instalment; otherwise they
    // never do. No rounded amount decides it.
    let base = Exact::one().add(&Exact::of(i));
    // A × (1 + i), and what is left of it after the interest on b_1: above zero for a loan
    // that is repaid. In arrears it is (1 + i) × (A − i P), in advance A (1 + i) − i P: `core`
    // is the factor with at most 56 decimal places, which the fixed width forms exactly.
    let paid = Exact::of(a).mul(&base);
    let principal_interest = Exact::of(i).mul(&Exact::of(p));
    let core = if arrears {
        Exact::of(a).sub(&principal_interest)
    } else {
        paid.sub(&principal_interest)
    };
    let left = if arrears {
        core.mul(&base)
    } else {
        core.clone()
    };
    // The amount the instalment must exceed, i × b_1 / (1 + i): i P in arrears, i P / (1 + i)
    // in advance, rounded towards zero: the largest decimal that is refused, so that one unit
    // of its last digit more is accepted.
    let to_exceed = if arrears {
        principal_interest
    } else {
        principal_interest
            .div(&base)
            .ok_or(FairmarkError::Internal(
                "loans: a base of zero after the check of the rate",
            ))?
    };
    let threshold = towards_zero(&to_exceed).map_err(&beyond)?;
    if left.is_negative() || left.is_zero() || a <= Decimal::ZERO {
        return Err(FairmarkError::LoanNeverRepaid {
            instalment: a,
            interest: threshold,
        });
    }
    // n* beyond the decimal range is far more than the instalments allowed: the report of
    // that limit, at the instalment (SPEC-0015 decision D27; one condition, one code).
    let max = Decimal::from(MAX_PERIODS);
    let too_many = |n_star: &str| {
        FairmarkError::invalid(format!(
            "with this `instalment` the loan needs more than the {MAX_PERIODS} instalments \
             allowed (n* = {n_star}): raise `instalment`"
        ))
        .at("/instalment", Reason::Range)
        .fix("raise `instalment`")
    };
    let n_star_beyond = |e: FairmarkError| match e {
        FairmarkError::Overflow(_) => too_many(concat!(
            "beyond the decimal range, ",
            crate::error::decimal_range!()
        )),
        other => other,
    };
    let exact = if i.is_zero() {
        let e = num::div(p, a).map_err(n_star_beyond)?;
        ex.step(
            "Exact number of periods (rate zero, limit form)",
            format!("{p} / {a}", p = text(p), a = text(a)),
            e,
        );
        e
    } else {
        ex.step(
            "Amount the instalment must exceed",
            format!(
                "{i} × {first_text} / (1 + {i}), rounded towards zero",
                i = operand(i)
            ),
            threshold,
        );
        // n* from the exact share of the instalment left after the interest on b_1,
        // (A × (1 + i) − i × b_1) / (A × (1 + i)), above zero by the check of FM-E021: the
        // share is a rational held exactly, and only the two logarithms and their quotient are
        // taken at the working width, rounded once (class 3). No quotient rounded first enters
        // it, so it is within one unit of its last digit also next to the boundary.
        let e = left
            .div(&paid)
            .and_then(|share| wide::ln(&share))
            .zip(wide::ln(&base))
            .and_then(|(numerator, denominator)| numerator.neg().div(&denominator))
            .and_then(|n_star| n_star.round().value())
            .ok_or(FairmarkError::Overflow("logarithm"))
            .map_err(n_star_beyond)?;
        ex.step(
            "Exact number of periods",
            format!(
                "−ln(({a} × (1 + {i}) − {i} × {first_text}) / ({a} × (1 + {i}))) / ln(1 + {i})",
                a = text(a),
                i = operand(i)
            ),
            e,
        );
        e
    };
    let exact_text = text(exact).to_string();
    let too_many = || too_many(&exact_text);
    // n* comes from series logarithms: it is the place where the search starts, never what
    // decides. The number of instalments and the limit of the instalments allowed are decided
    // by the recurrence.
    let candidate = exact
        .ceil()
        .max(Decimal::ONE)
        .min(max)
        .to_u32()
        .ok_or_else(too_many)?;
    // The balance recurrence: the amount owed on the payment date of instalment k, time k
    // (ordinary) or k − 1 (due), b_1 = P (1 + i) or P, b_k = (b_(k−1) − A) × (1 + i), and the
    // balance after k instalments r_k = b_k − A. Each is the exact value of the recurrence
    // from the exact b_1, its closed form ([`Owed`]), so that no amount owed is rounded before
    // the next one; only the final one is rounded, once (ADR 0019 decision 8). "Repaid by
    // instalment k", r_k ≤ 0, holds from some k on (SPEC-0009 R36 item 7), so each count is
    // found by bisection from the candidate ([`first_repaid`]), with no tolerance (maintainer
    // decision of 2026-12-28). One instalment beyond the limit is searched: the count of the
    // interval can be the last instalment allowed.
    let main = Corner::new(p, Exact::of(a), base.clone(), arrears);
    let first_with = |corner: &Corner, strict: bool, limit: u32| {
        first_repaid(candidate, limit, |k| {
            let sign = sign_of(&corner.owed(p, k, true))?;
            Ok(if strict { sign.is_lt() } else { sign.is_le() })
        })
    };
    let plain = first_with(&main, false, MAX_PERIODS + 1)?.ok_or_else(too_many)?;
    // The interval of the fractional number of instalments (maintainer decisions of
    // 2026-12-28; SPEC-0009 R36 items 6 to 8): every instalment within e_A of the one given
    // and every rate the rate given allows repays the loan between the fast corner
    // (A + e_A, u_lo) and the slow corner (A − e_A, u_hi). n_lo, the first k whose balance at
    // the fast corner is at most zero, and n_hi, the last k whose balance at the slow corner
    // is at least zero, are the whole numbers at its ends.
    let e_a = declared_uncertainty(grid.places);
    let at_text = |value: &Exact| {
        value
            .exact_text(INTERVAL_PLACES)
            .ok_or(FairmarkError::Internal(
                "loans: an end of an interval as text",
            ))
    };
    let at_places = |value: Exact, up: bool| {
        value
            .rounded_to(INTERVAL_PLACES, up)
            .ok_or(FairmarkError::Internal("loans: an end of an interval"))
    };
    let fast_a = at_places(Exact::of(a).add(&e_a), true)?;
    let slow_a = at_places(Exact::of(a).sub(&e_a), false)?;
    ex.step(
        "Uncertainty of the instalment, e_A",
        format!(
            "half a unit of the {} declared decimal places ({}): 10^-{} / 2 = {}",
            grid.places,
            match regime {
                Regime::Contractual => "`rounding.decimal_places`",
                Regime::Analytical => "the analytical scale",
            },
            grid.places,
            at_text(&e_a)?
        ),
        shown_exact(&e_a)?,
    );
    let fast = interval
        .as_ref()
        .map(|interval| Corner::new(p, fast_a.clone(), interval.lo.clone(), arrears));
    let slow = interval
        .as_ref()
        .map(|interval| Corner::new(p, slow_a.clone(), interval.hi.clone(), arrears));
    if let Some(interval) = &interval {
        ex.step(
            "Lowest gross periodic rate, u_lo",
            format!("{}: {}", interval.rule, at_text(&interval.lo)?),
            shown_exact(&interval.lo)?,
        );
        ex.step(
            "Highest gross periodic rate, u_hi",
            format!("{}: {}", interval.rule, at_text(&interval.hi)?),
            shown_exact(&interval.hi)?,
        );
    }
    // The fast corner repays the loan no later than the instalment and rate used.
    let n_lo = match &fast {
        Some(fast) => first_with(fast, false, plain)?,
        None => None,
    };
    let n_hi = match &slow {
        Some(slow) if slow.amortises() => {
            first_with(slow, true, MAX_PERIODS + 1)?.map(|below| below - 1)
        }
        _ => None,
    };
    let balance = |corner: &Corner, k: u32| -> Result<String> {
        if k == 0 {
            return Ok(format!("r_0 = {}", text(p)));
        }
        Ok(format!(
            "r_{k} = {}",
            text(shown(&corner.owed(p, k, true)).map_err(&beyond)?)
        ))
    };
    if let (Some(fast), Some(n_lo), Some(interval)) = (&fast, n_lo, &interval) {
        ex.step(
            "Fast corner, n_lo",
            format!(
                "first k whose balance at A + e_A = {} and u_lo = {} is at most zero: {}, {}",
                at_text(&fast_a)?,
                at_text(&interval.lo)?,
                balance(fast, n_lo - 1)?,
                balance(fast, n_lo)?
            ),
            Decimal::from(n_lo),
        );
    }
    if let (Some(slow), Some(n_hi), Some(interval)) = (&slow, n_hi, &interval) {
        ex.step(
            "Slow corner, n_hi",
            format!(
                "last k whose balance at A − e_A = {} and u_hi = {} is at least zero: {}, {}",
                at_text(&slow_a)?,
                at_text(&interval.hi)?,
                balance(slow, n_hi)?,
                balance(slow, n_hi + 1)?
            ),
            Decimal::from(n_hi),
        );
    }
    let slow_reason = match (&slow, n_hi) {
        (None, _) => Some("The rate given cannot be bounded above zero".to_owned()),
        (Some(slow), None) if !slow.amortises() => Some(
            "The slow corner, A − e_A at u_hi, does not repay the loan (A − e_A does not exceed \
             the interest of the first period)"
                .to_owned(),
        ),
        (Some(_), None) => Some(format!(
            "The slow corner, A − e_A at u_hi, needs more than the {MAX_PERIODS} instalments \
             allowed"
        )),
        _ => None,
    };
    let decision = match (n_lo, n_hi) {
        (Some(lo), Some(hi)) if lo == hi && slow_reason.is_none() => Decision::One(lo),
        (Some(lo), Some(hi)) if hi < lo => Decision::None,
        _ => Decision::Several,
    };
    // R45: the count is always N0; the interval decides only the notice and the warning.
    let count = plain;
    let contract = match decision {
        Decision::One(n) if n + 1 == count => Some(n),
        _ => None,
    };
    // The contractual reading, the exact amount owed at N0 − 1 rounded once (R45 item 1).
    let contract_last = match contract {
        Some(n) => Some(shown(&main.owed(p, n, false)).map_err(&beyond)?),
        None => None,
    };
    if count > MAX_PERIODS {
        let reading = match (contract, contract_last) {
            (Some(n), Some(last)) => format!(
                "; with the final adjustment the contract has {n} instalments, the last of {}: \
                 see loans.amortisation_schedule",
                text(last)
            ),
            _ => String::new(),
        };
        return Err(FairmarkError::invalid(format!(
            "with this `instalment` the loan needs more than the {MAX_PERIODS} instalments \
             allowed (n* = {exact_text}){reading}: raise `instalment`"
        ))
        .at("/instalment", Reason::Range)
        .fix("raise `instalment`"));
    }
    let owed_exact = main.owed(p, count, false);
    let owed = shown(&owed_exact).map_err(&beyond)?;
    let lo_text = n_lo.map_or("none".to_owned(), |n| n.to_string());
    let hi_text = n_hi.map_or("none".to_owned(), |n| n.to_string());
    if let (Some(n), Some(last)) = (contract, contract_last) {
        ex.warn(
            WarningCode::LastInstalmentIsRoundingResidual,
            Some("/instalment".to_owned()),
            format!(
                "Instalment {count}, the last, is only the residual of the declared rounding of \
                 `instalment`: n_lo = n_hi = {n}; with the final adjustment the contract has {n} \
                 instalments, the last of {last}; the number of instalments returned is the \
                 mathematical one, {count}. See loans.amortisation_schedule for the plan of the \
                 contract.",
                last = text(last)
            ),
        );
    }
    if matches!(decision, Decision::Several) {
        let condition = match &slow_reason {
            Some(reason) => format!("{reason}."),
            None => format!(
                "The instalments within e_A of it, half a unit of its declared decimal places \
                 ({}), and the rates the rate given allows repay the loan in a fractional number \
                 of instalments whose interval holds more than one whole number: n_lo = \
                 {lo_text} and n_hi = {hi_text}.",
                at_text(&e_a)?
            ),
        };
        let reason = match &slow_reason {
            Some(_) => "it cannot be decided by the interval of the declaration",
            None => "the interval of the declaration holds more than one whole number",
        };
        let guidance = undetermined_count_guidance(regime, places_of(a));
        ex.warn(
            WarningCode::CountNotDeterminedByDeclaration,
            Some("/instalment".to_owned()),
            format!(
                "The number of instalments, {count}, is the mathematical one, but the \
                 declaration does not determine it: {reason}. {condition} {guidance}"
            ),
        );
    }
    ex.step(
        "Number of instalments",
        format!(
            "{searched}; {decided}",
            searched = if plain == candidate {
                format!(
                    "⌈{}⌉ = {plain}, confirmed by the balance recurrence (first k whose amount \
                     owed does not exceed {})",
                    text(exact),
                    text(a)
                )
            } else {
                format!(
                    "⌈{}⌉ = {candidate}, moved to {plain} by the balance recurrence (first k \
                     whose amount owed does not exceed {})",
                    text(exact),
                    text(a)
                )
            },
            decided = match decision {
                Decision::One(n) if contract.is_some() =>
                    format!("n_lo = n_hi = {n} = N0 − 1: notice FM-W025, the contractual reading"),
                Decision::One(n) => format!("n_lo = n_hi = {n} = N0: no diagnostic"),
                Decision::None => format!(
                    "n_hi = {hi_text} < n_lo = {lo_text}: the interval holds no whole number, no \
                     diagnostic"
                ),
                Decision::Several => match &slow_reason {
                    Some(reason) =>
                        format!("n_lo = {lo_text}, n_hi = {hi_text}. {reason}: warning FM-W022"),
                    None => format!(
                        "n_lo = {lo_text} < n_hi = {hi_text}: the interval holds more than one \
                         whole number, warning FM-W022"
                    ),
                },
            }
        ),
        Decimal::from(count),
    );
    ex.step(
        "Final instalment (amount owed on its payment date)",
        format!(
            "b_1 = {first_text}, b_k = (b_(k−1) − {a}) × (1 + {i}) for k = 2 to {count}; \
             final = b_{count}",
            a = operand(a),
            i = operand(i)
        ),
        owed,
    );
    if owed.is_zero() {
        // R54: the exact final instalment is above zero (r_(N0−1) > 0); shown 0 only below the
        // precision of a decimal, and the count is not changed.
        ex.step(
            "Final instalment below the precision of a decimal",
            format!(
                "b_1 = {first_text}, b_k = (b_(k−1) − {a}) × (1 + {i}) for k = 2 to {count}: \
                 b_{count}, exact, is above zero and below half a unit of the 28th decimal \
                 place: shown 0",
                a = operand(a),
                i = operand(i)
            ),
            owed,
        );
        ex.convention(format!(
            "final instalment below the precision of a decimal: the exact amount owed b_{count} \
             is above zero and below half a unit of the 28th decimal place, so it is shown 0; \
             the number of instalments, {count}, is not changed"
        ));
    }
    Ok((
        NumberOfInstalmentsOutput {
            periodic_rate: i,
            exact_number_of_periods: exact,
            number_of_instalments: count,
            final_instalment: owed,
            regime,
            scale: grid.places,
        },
        ex,
    ))
}

/// What the interval of the fractional number of instalments holds (SPEC-0009 R36 item 6). In
/// version 5 it decides only the diagnostics; the count is always N0 (R45, decision D1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decision {
    /// One whole number n: N0 is n with no diagnostic, or n + 1 with the notice FM-W025 (the
    /// contractual reading of n instalments).
    One(u32),
    /// No whole number (n_hi below n_lo): no diagnostic.
    None,
    /// More than one whole number, or a slow corner that does not repay the loan within the
    /// limit: warning FM-W022 on the same N0.
    Several,
}

/// An exact amount rounded once, as a step shows it: a value nearer to zero than any decimal
/// is shown 0 (ADR 0019 decision 8); `FM-E008` beyond the range.
fn shown_exact(value: &Exact) -> Result<Decimal> {
    value.round().value().ok_or(FairmarkError::Overflow(
        "an amount of the number of instalments",
    ))
}

/// An amount owed or a balance rounded once; `FM-E008` beyond the range.
fn shown(owed: &Owed) -> Result<Decimal> {
    round_once(owed)
        .and_then(|(rounded, _)| rounded.value())
        .ok_or(FairmarkError::Overflow(
            "an amount owed of the balance recurrence",
        ))
}

/// e_A of version 5 (SPEC-0009 R45, decision C2): half a unit of the declared decimal places,
/// 10^-places / 2, from the declaration of the regime (`rounding.decimal_places` or the
/// analytical scale), never from the digits of the instalment. Both modes offered round to
/// nearest, so the exact instalment is within half a unit.
fn declared_uncertainty(places: u32) -> Exact {
    Exact::unit_of_place(places + 1).mul(&Exact::of(Decimal::from(5)))
}

/// The smallest `k` from 1 to `limit` for which `repaid(k)` holds, `None` when there is none.
/// `repaid` holds from some `k` on (the amounts owed only fall), so the search is a bisection
/// that starts at `candidate`, from 1 to `limit`: it doubles its step away from the candidate
/// until it has one `k` that is not repaid and one that is, then halves the gap between them.
/// At most about twice the binary logarithm of `limit` evaluations, whatever the distance of
/// the candidate from the answer.
fn first_repaid(
    candidate: u32,
    limit: u32,
    repaid: impl Fn(u32) -> Result<bool>,
) -> Result<Option<u32>> {
    // Every `k` evaluated is at most `limit`: a defect that would reach beyond it is an error
    // at once, not the exact power of a number of periods far beyond the limit.
    let repaid = |k: u32| {
        if k > limit {
            return Err(FairmarkError::Internal(
                "loans: a number of instalments beyond the limit was evaluated",
            ));
        }
        repaid(k)
    };
    // The search is from 1 to `limit`: a candidate beyond it starts at the limit (the fast
    // corner is searched up to the plain count, which a candidate from n* can exceed).
    let candidate = candidate.min(limit);
    // `below` is not repaid (0 stands for "before the first instalment"); `at` is repaid.
    let (mut below, mut at);
    let mut step = 1;
    if repaid(candidate)? {
        at = candidate;
        loop {
            let probe = at.saturating_sub(step);
            if probe == 0 {
                below = 0;
                break;
            }
            if repaid(probe)? {
                at = probe;
                step = step.saturating_mul(2);
            } else {
                below = probe;
                break;
            }
        }
    } else {
        below = candidate;
        loop {
            if below >= limit {
                return Ok(None);
            }
            let probe = below.saturating_add(step).min(limit);
            if repaid(probe)? {
                at = probe;
                break;
            }
            below = probe;
            step = step.saturating_mul(2);
        }
    }
    // The gap halves at each step, so a gap of a `u32` closes in at most 32 steps: a fixed
    // iteration cap (constitution I), and a defect that does not close it is an error, not a
    // loop without end.
    for _ in 0..u32::BITS {
        if at - below <= 1 {
            return Ok(Some(at));
        }
        let middle = below + (at - below) / 2;
        if repaid(middle)? {
            at = middle;
        } else {
            below = middle;
        }
    }
    Err(FairmarkError::Internal(
        "loans: the bisection of the number of instalments did not close its gap",
    ))
}

/// `value` rounded once towards zero to a decimal: the decimal nearest to it, less one unit of
/// its last digit when the nearest one is further from zero. `FM-E008` beyond the range.
fn towards_zero(value: &Exact) -> Result<Decimal> {
    let nearest = num::once(value, "division")?;
    let magnitude = |x: &Exact| if x.is_negative() { x.neg() } else { x.clone() };
    if magnitude(&Exact::of(nearest))
        .compare(&magnitude(value))
        .is_gt()
    {
        let unit = num::unit_in_the_last_place(nearest);
        return if nearest.is_sign_negative() {
            num::add(nearest, unit)
        } else {
            num::sub(nearest, unit)
        };
    }
    Ok(nearest)
}

/// A loan of `loans.number_of_instalments` at one instalment and one gross periodic rate: the
/// one used, or a corner of the interval (SPEC-0009 R36 item 7). Every value is exact, with
/// at most [`INTERVAL_PLACES`] decimal places.
#[derive(Debug, Clone)]
struct Corner {
    /// The instalment A.
    instalment: Exact,
    /// The periodic rate i = u − 1, held apart from u so that the fixed width forms a rate near
    /// zero without the cancellation of 1 + i − 1.
    rate: Exact,
    /// `core`: A − i P in arrears, A u − i P in advance; what is left of the instalment after
    /// the interest on b_1, `left` = A u − i b_1, is `core` × u in arrears and `core` in
    /// advance.
    core: Exact,
    arrears: bool,
}

impl Corner {
    fn new(principal: Decimal, instalment: Exact, base: Exact, arrears: bool) -> Self {
        let rate = base.sub(&Exact::one());
        let interest = rate.mul(&Exact::of(principal));
        let core = if arrears {
            instalment.sub(&interest)
        } else {
            instalment.mul(&base).sub(&interest)
        };
        Self {
            instalment,
            rate,
            core,
            arrears,
        }
    }

    /// The amounts owed fall at every instalment: A > 0, u > 0 and `left` > 0, the condition
    /// of `FM-E021` at this corner.
    fn amortises(&self) -> bool {
        let positive = |x: &Exact| !x.is_negative() && !x.is_zero();
        positive(&self.instalment)
            && positive(&Exact::one().add(&self.rate))
            && positive(&self.core)
    }

    /// b_k, or the balance r_k = b_k − A after k instalments with `excess`.
    fn owed(&self, principal: Decimal, k: u32, excess: bool) -> Owed<'_> {
        Owed {
            principal,
            corner: self,
            k,
            excess,
        }
    }
}

/// The amount owed b_k of the balance recurrence of `loans.number_of_instalments`, b_k =
/// (b_(k−1) − A) × (1 + i) from the exact b_1, in closed form, or the balance after k
/// instalments r_k = b_k − A with `excess`. With u = 1 + i the recurrence has the fixed point
/// A u / i and b_k = (A u − left × u^(k−1)) / i; at u = 1, b_k = P − (k − 1) A. One rational
/// expression, rounded once ([`round_once`]): its value is the exact recurrence.
///
/// `core` enters each arithmetic as it is ([`Exact::in_arithmetic`]): next to the boundary of
/// `FM-E021` it is the difference of two amounts equal to their last digits, which the fixed
/// width would lose. With it the fixed width keeps its bound at every k, so a probe of the
/// search costs one power at 256 bits, and the exact arithmetic is the fallback of a rounding
/// or a sign that the bound cannot decide (ADR 0019 P2).
#[derive(Clone, Copy)]
struct Owed<'a> {
    principal: Decimal,
    corner: &'a Corner,
    k: u32,
    excess: bool,
}

impl Expression for Owed<'_> {
    fn value<T: Rational>(&self) -> Option<T> {
        let corner = self.corner;
        let a: T = in_arithmetic(&corner.instalment)?;
        let periods = self.k - 1;
        if corner.rate.is_zero() {
            let owed = T::of(self.principal).sub(&a.mul(&T::of(Decimal::from(periods))));
            return Some(if self.excess { owed.sub(&a) } else { owed });
        }
        let rate: T = in_arithmetic(&corner.rate)?;
        let base = T::of(Decimal::ONE).add(&rate);
        let core: T = in_arithmetic(&corner.core)?;
        let left = if corner.arrears {
            core.mul(&base)
        } else {
            core
        };
        // b_k = (A u − left u^(k−1)) / i and r_k = b_k − A, in two differences: each cancels
        // less than the fixed width admits in one (`Bounded`), where one difference
        // (A − left u^(k−1)) / i would cancel both at once.
        let owed = a
            .mul(&base)
            .sub(&left.mul(&Rational::powi(&base, periods)))
            .div(&rate)?;
        Some(if self.excess { owed.sub(&a) } else { owed })
    }
}

/// `x` in the arithmetic `T`: as a decimal when it is one (one unit of the fixed width), from
/// its digits otherwise ([`Exact::in_arithmetic`]).
fn in_arithmetic<T: Rational>(x: &Exact) -> Option<T> {
    match x.round() {
        Rounded::Value(v) if Exact::of(v).compare(x).is_eq() => Some(T::of(v)),
        _ => x.in_arithmetic(),
    }
}

/// The closed form of the amount owed divides by the rate only when the rate is not zero, so
/// it always has a value: one without a value is a defect.
const NO_AMOUNT_OWED: &str = "loans: the closed form of the amount owed has no value";

/// The sign of the exact value of `expression`: decided on the value rounded once when it is
/// not zero, and on the exact value when the rounding cannot tell (zero, below the precision or
/// beyond the range).
fn sign_of(expression: &impl Expression) -> Result<std::cmp::Ordering> {
    match round_once(expression).map(|(rounded, _)| rounded) {
        Some(Rounded::Value(v)) if !v.is_zero() => Ok(v.cmp(&Decimal::ZERO)),
        Some(_) => expression
            .value::<Exact>()
            .map(|exact| exact.compare(&Exact::zero()))
            .ok_or(FairmarkError::Internal(NO_AMOUNT_OWED)),
        None => Err(FairmarkError::Internal(NO_AMOUNT_OWED)),
    }
}

// ---------------------------------------------------------------- loans.amortisation_schedule

/// How the principal is repaid (Regulation (EU) 2016/867, Annex IV, "amortisation type").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AmortisationType {
    /// Constant instalment (French amortisation, "ammortamento alla francese").
    French,
    /// Constant principal portion ("ammortamento all'italiana").
    FixedAmortisationSchedule,
    /// Interest only; the full principal is repaid at t = n: with the last instalment in arrears,
    /// in the maturity row in advance.
    Bullet,
}

impl AmortisationType {
    fn describe(self) -> &'static str {
        match self {
            Self::French => "french (constant instalment)",
            Self::FixedAmortisationSchedule => {
                "fixed_amortisation_schedule (constant principal portion)"
            }
            Self::Bullet => {
                "bullet (interest only, principal repaid at t = n: with the last instalment in arrears, in the maturity row in advance)"
            }
        }
    }
}

/// Input of `loans.amortisation_schedule`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
// `regime` is required: optional only in Rust, so that its absence is reported with the other
// input errors and a fix that names both regimes (R38).
#[schemars(extend(
    "required" = ["principal", "number_of_instalments", "timing", "amortisation_type", "regime"]
))]
pub struct AmortisationScheduleInput {
    /// Amount borrowed, in currency units, greater than zero.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub principal: Decimal,
    /// Annual borrowing rate, decimal fraction (0.05 = 5% a year), quoted with `compounding`.
    /// Rate form (a): give it with `compounding` and `payment_frequency`, or give
    /// `periodic_rate` instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<Decimal>,
    /// Compounding of `rate` (form a); required with `rate`, no default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compounding: Option<Compounding>,
    /// Instalments per year (form a): `annual`, `semi_annual`, `four_monthly` (3 a year),
    /// `quarterly`, `bimonthly` (every two months, 6 a year) or `monthly`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_frequency: Option<PaymentFrequency>,
    /// Rate per payment period, decimal fraction (form b), greater than -1; instead of `rate`,
    /// `compounding` and `payment_frequency`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub periodic_rate: Option<Decimal>,
    /// Number of instalments over the full term, grace periods included, from 1 to 10000.
    pub number_of_instalments: u32,
    /// `ordinary` (in arrears: instalment k at the end of period k, time k) or `due` (in
    /// advance: instalment k at the beginning of period k, time k − 1; the interest of a grace
    /// period or of a `bullet` period is paid at its start, and a balloon amount or the
    /// principal of `bullet` is repaid at time n in a maturity row).
    pub timing: AnnuityTiming,
    /// `french` (constant instalment), `fixed_amortisation_schedule` (constant principal
    /// portion) or `bullet` (principal repaid at t = n: with the last instalment in arrears, in
    /// the maturity row in advance).
    pub amortisation_type: AmortisationType,
    /// Number of interest-only periods at the start, lower than `number_of_instalments`.
    /// Default: 0. Not accepted with `bullet`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub principal_grace_periods: Option<u32>,
    /// Principal repaid at the end of the last period (time n) on top of the amortised amount,
    /// in currency units, at least 0 and lower than the principal: with the last instalment in
    /// arrears, in a maturity row one period after the last instalment in advance. Default: 0.
    /// Not accepted with `bullet`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub balloon_amount: Option<Decimal>,
    /// The currency unit of the contractual regime: its decimal places, its mode and what it
    /// applies to (`constant_amount` or `every_amount`), all required under `regime`
    /// `contractual`; refused under `analytical`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rounding: Option<ScheduleRounding>,
    /// `contractual` (every amount, or only the constant amount, rounded to `rounding`) or
    /// `analytical` (every amount rounded once, `half_even`, to one scale derived from the
    /// principal, the rate and the number of instalments). Required, no default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Regime")]
    pub regime: Option<Regime>,
}

/// One period of the schedule.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ScheduleRow {
    /// The number of the payment, from 1 to n, or n + 1 for the maturity row of a schedule in
    /// advance with a balloon amount or of type `bullet`.
    pub period: u32,
    /// Payment time, in periods from the start: k in arrears, k − 1 in advance, n for the
    /// maturity row.
    pub time: u32,
    /// Amount paid, interest plus principal portion (balloon amount included in the last row),
    /// in currency units.
    pub instalment: Decimal,
    /// The interest the payment carries, in currency units: the periodic rate × the balance
    /// outstanding since the payment before it; in advance, the interest of a grace or
    /// `bullet` period is paid at its start, w × balance with w = i / (1 + i), and the first
    /// amortising payment carries none. Rounded to the grid of the regime, except under
    /// `constant_amount`.
    pub interest_portion: Decimal,
    /// Principal repaid in the period (balloon amount included in the last row), in currency
    /// units.
    pub principal_portion: Decimal,
    /// Balloon amount repaid with the instalment, in currency units; present in the last row
    /// only (the maturity row in advance, 0 for `bullet`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub balloon_amount: Option<Decimal>,
    /// Outstanding balance after the instalment, in currency units.
    pub outstanding_balance: Decimal,
}

/// Sums over all the rows.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ScheduleTotals {
    /// Sum of the instalments, in currency units.
    pub instalments: Decimal,
    /// Sum of the interest portions, in currency units.
    pub interest: Decimal,
    /// Sum of the principal portions (equal to the principal), in currency units.
    pub principal: Decimal,
}

/// Output of `loans.amortisation_schedule`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct AmortisationScheduleOutput {
    /// Rate per payment period used, decimal fraction.
    pub periodic_rate: Decimal,
    /// One row per period, amounts in currency units.
    pub rows: Vec<ScheduleRow>,
    /// Totals of instalments, interest and principal, in currency units.
    pub totals: ScheduleTotals,
    /// Last instalment less the balloon amount less the regular instalment of the last period
    /// (the maturity row: its instalment less the balloon amount, or less the principal for
    /// `bullet`): the correction that brings the outstanding balance exactly to zero, in
    /// currency units.
    pub final_adjustment: Decimal,
    /// The regime used, as given.
    pub regime: Regime,
    /// The number of decimal places of every amount of the result: the places of `rounding`
    /// (`contractual` with `every_amount`) or the scale derived from the principal
    /// (`analytical`); null under `constant_amount`, where the interest portions are not
    /// rounded and no common scale exists.
    pub scale: Option<u32>,
}

/// The amount the schedule keeps constant: the instalment, the principal portion or nothing.
#[derive(Clone, Copy)]
enum Regular {
    Instalment(Decimal),
    PrincipalPortion(Decimal),
    InterestOnly,
}

/// Every input error of `amortisation_schedule`, without computing (ADR 0014 G5).
fn check_amortisation_schedule(input: &AmortisationScheduleInput) -> Result<()> {
    // Every input error is reported (ADR 0014 G5), in the order of the checks.
    let mut found = Found::new();
    let principal_valid = found.check(check_principal(input.principal));
    let instalments_valid = found.check(check_periods(
        input.number_of_instalments,
        "/number_of_instalments",
    ));
    check_regime(input.regime, input.rounding.is_some(), &mut found);
    if let Some(r) = input
        .rounding
        .as_ref()
        .filter(|_| input.regime != Some(Regime::Analytical))
    {
        // Checked unless the regime refuses the rounding.
        found.check(
            r.places_and_mode()
                .validate()
                .map_err(|e| e.reads([REGIME])),
        );
        if r.applies_to.is_none() {
            found.push(
                FairmarkError::invalid(
                    "`rounding.applies_to` is required under `regime` `contractual`: \
                     `constant_amount` rounds only the instalment (french) or the principal \
                     portion (fixed_amortisation_schedule) and leaves the interest portions \
                     unrounded, so the schedule closes within 10^-26 of the principal; \
                     `every_amount` also rounds the interest of each period once and closes at \
                     exactly zero; there is no default"
                        .to_owned(),
                )
                .at(APPLIES_TO, Reason::Missing)
                .reads([REGIME])
                .expected(["constant_amount", "every_amount"])
                .fix(
                    "give `rounding.applies_to`: `constant_amount` (only the constant amount \
                     rounded) or `every_amount` (every amount rounded, exact identities)",
                ),
            );
        }
        // R26 reads the number of places, not the mode: a missing mode does not hide it.
        if r.every_amount() && r.decimal_places <= MAX_DECIMAL_PLACES {
            for (pointer, amount) in [
                (PRINCIPAL, Some(input.principal)),
                ("/balloon_amount", input.balloon_amount),
            ] {
                if let Some(amount) = amount {
                    found.check(check_places(pointer, amount, r.decimal_places));
                }
            }
        }
    }
    let kind = input.amortisation_type;
    let mut grace_checked = false;
    if kind == AmortisationType::Bullet {
        if let Some(b) = input.balloon_amount {
            found.push(
                FairmarkError::BalloonOutOfRange(format!(
                    "`balloon_amount` ({b}) cannot be given with `amortisation_type` `bullet`, \
                     which repays the full principal with the last instalment: omit \
                     `balloon_amount`",
                    b = text(b)
                ))
                .at("/balloon_amount", Reason::Requires)
                .between(["/balloon_amount", "/amortisation_type"])
                .fix("omit `balloon_amount`"),
            );
        }
        if let Some(g) = input.principal_grace_periods {
            grace_checked = true;
            found.push(
                FairmarkError::GracePeriodOutOfRange(format!(
                    "`principal_grace_periods` ({g}) cannot be given with `amortisation_type` \
                     `bullet`, which is interest only until the last instalment: omit \
                     `principal_grace_periods`"
                ))
                .at("/principal_grace_periods", Reason::Requires)
                .between(["/principal_grace_periods", "/amortisation_type"])
                .fix("omit `principal_grace_periods`"),
            );
        }
    }
    let n = input.number_of_instalments;
    let g = input.principal_grace_periods.unwrap_or_default();
    if g >= n && instalments_valid && !grace_checked {
        found.push(
            FairmarkError::GracePeriodOutOfRange(format!(
                "`principal_grace_periods` must be lower than `number_of_instalments` ({n}); got \
                 {g}"
            ))
            .at("/principal_grace_periods", Reason::Range)
            .between(["/principal_grace_periods", "/number_of_instalments"])
            .expected([format!("a whole number from 0 to {}", n - 1)])
            .fix(format!("give a whole number from 0 to {}", n - 1))
            // Checked when the amortisation type accepts a grace period.
            .reads(["/amortisation_type"]),
        );
    }
    found.check(check_rate_form(&RateForm {
        rate: input.rate,
        compounding: input.compounding,
        payment_frequency: input.payment_frequency,
        periodic_rate: input.periodic_rate,
    }));
    // The balloon is compared with the principal: skipped when the principal is refused.
    if principal_valid && kind != AmortisationType::Bullet {
        let mut scratch = Explain::new("");
        found.check(
            balloon(
                input.principal,
                input.balloon_amount,
                input.timing,
                &mut scratch,
            )
            .map(|_| ())
            // Checked when the amortisation type accepts a balloon.
            .map_err(|e| e.reads(["/amortisation_type"])),
        );
    }
    found.finish()
}

/// R26: under `every_amount` an amount of the input has at most `places` decimal places, so that
/// every amount of every row is a whole multiple of 10^-places.
fn check_places(pointer: &'static str, amount: Decimal, places: u32) -> Result<()> {
    let given = amount.normalize().scale();
    if given <= places {
        return Ok(());
    }
    Err(FairmarkError::invalid(format!(
        "`{field}` ({amount}, as read) has {given} decimal places, more than \
         `rounding.decimal_places` \
         ({places}): with `rounding.applies_to` `every_amount` every amount of the schedule is a \
         whole multiple of 10^-{places}; give `{field}` to {places} decimal places, or raise \
         `rounding.decimal_places`",
        field = &pointer[1..],
        amount = text(amount)
    ))
    .at(pointer, Reason::Range)
    .between([pointer, "/rounding/decimal_places"])
    .reads([APPLIES_TO, REGIME])
    .fix(format!(
        "give `{}` to {places} decimal places, or raise `rounding.decimal_places` (up to \
         {MAX_DECIMAL_PLACES})",
        &pointer[1..]
    )))
}

pub fn amortisation_schedule(
    input: &AmortisationScheduleInput,
) -> Result<(AmortisationScheduleOutput, Explain)> {
    // The fix of R40 when places of an input raised the analytical scale, from the scale the
    // schedule derived (never derived again).
    let mut raised = None;
    schedule(input, &mut raised).map_err(|e| {
        // In the analytical regime there is no `rounding` to name: an amount its scale cannot
        // hold is the report of an amount beyond the decimal range (R40, R42).
        let analytical = input.regime == Some(Regime::Analytical);
        let e = match e.kind() {
            FairmarkError::Overflow(what) if analytical && *what == NOT_HELD => {
                FairmarkError::Overflow("an amount of the schedule at its analytical scale")
            }
            _ => e,
        };
        if !matches!(e, FairmarkError::Overflow(_)) {
            return e;
        }
        // A value beyond the decimal range (SPEC-0015 decision D27) names the principal
        // first, or the rounding when the same schedule in the analytical regime fits: a
        // rounded regular amount moves the balance by its rounding error, compounded every
        // period.
        let rounding_causes_it = input.regime == Some(Regime::Contractual)
            && schedule(
                &AmortisationScheduleInput {
                    rounding: None,
                    regime: Some(Regime::Analytical),
                    ..input.clone()
                },
                &mut None,
            )
            .is_ok();
        let first = if rounding_causes_it {
            "/rounding"
        } else {
            PRINCIPAL
        };
        let form = RateForm {
            rate: input.rate,
            compounding: input.compounding,
            payment_frequency: input.payment_frequency,
            periodic_rate: input.periodic_rate,
        };
        let balloon =
            input.balloon_amount.is_some() && input.amortisation_type != AmortisationType::Bullet;
        let fields = amount_fields(&form, first, balloon);
        let report = error::beyond_range(fields[0], &fields[1..]);
        match raised.take() {
            Some(fix) => report.fix(fix),
            None => report,
        }
    })
}

/// [`amortisation_schedule`] before an amount beyond the decimal range is located; `raised`
/// receives the fix of R40 when places of an input raised the analytical scale.
fn schedule(
    input: &AmortisationScheduleInput,
    raised: &mut Option<String>,
) -> Result<(AmortisationScheduleOutput, Explain)> {
    check_amortisation_schedule(input)?;
    let kind = input.amortisation_type;
    let (p, n) = (input.principal, input.number_of_instalments);
    let g = input.principal_grace_periods.unwrap_or_default();
    let due = input.timing == AnnuityTiming::Due;
    let regime = input
        .regime
        .ok_or(FairmarkError::Internal("loans: the regime was not checked"))?;
    // Every amount on one grid (the analytical regime, or `every_amount`), or only the constant
    // amount rounded (`constant_amount`).
    let every = match regime {
        Regime::Analytical => true,
        Regime::Contractual => input.rounding.is_some_and(|r| r.every_amount()),
    };
    let mut ex = Explain::new(if every {
        "interest_k = round(i × opening balance_k) (in advance, round(w × balance) at the start \
         of an interest-only period, w = i / (1 + i)), rounded once from the exact product; \
         principal_k = instalment − interest_k (french), the constant principal portion \
         (fixed_amortisation_schedule), 0 in the interest-only periods; closing balance_k = \
         opening balance_k − principal_k, exact; the last principal portion repays the opening \
         balance"
    } else {
        "interest_k = i × opening balance_k (in advance, w × balance at the start of an \
         interest-only period, w = i / (1 + i)); principal_k = instalment − interest_k (french), \
         the constant principal portion (fixed_amortisation_schedule), 0 in the interest-only \
         periods; closing balance_k = P − (principal_1 + … + principal_k), exact and rounded \
         once; the last principal portion repays the opening balance"
    });
    ex.convention(timing_convention(input.timing));
    ex.convention(format!("amortisation type: {}", kind.describe()));
    let form = RateForm {
        rate: input.rate,
        compounding: input.compounding,
        payment_frequency: input.payment_frequency,
        periodic_rate: input.periodic_rate,
    };
    let (i, conversion) = periodic_rate(&form, &mut ex)?;
    negative_rate_warning(&form, i, &mut ex);
    // As in `instalment`: a french schedule computes its regular instalment with the level
    // annuity factor of [`level_instalment`].
    if kind == AmortisationType::French {
        conversion.and(level_blocks(i)).report(&mut ex);
    } else {
        conversion.report(&mut ex);
    }
    let b = if kind == AmortisationType::Bullet {
        Decimal::ZERO
    } else {
        balloon(p, input.balloon_amount, input.timing, &mut ex)?
    };
    if kind != AmortisationType::Bullet {
        ex.convention(match input.principal_grace_periods {
            Some(v) => format!("principal grace periods: {v} (given), interest only"),
            None => "principal grace periods: 0 (default)".to_owned(),
        });
    }
    let rate = ExactRate::of(&form, i);
    let decided = decide_regime(
        Some(regime),
        input.rounding.map(|r| r.places_and_mode()).as_ref(),
        if every {
            Applies::EveryAmount
        } else {
            Applies::ConstantAmount
        },
        (p, i, n),
        &[("principal", p), ("balloon_amount", b)],
        &mut ex,
    )?;
    let (grid, scale) = (decided.grid, decided.scale);
    *raised = decided.raised_fix();
    ex.convention(ORDER_OF_COMPUTATION);
    let interest = if every {
        let rule = match regime {
            Regime::Contractual => every_amount_convention(grid, kind),
            Regime::Analytical => format!(
                "rounding: the scale of the analytical regime, {}, applied to every amount: the \
                 constant amount and the interest portion of each period; the last instalment \
                 absorbs the residual",
                grid.describe()
            ),
        };
        ex.convention(rule);
        // F7: the amounts used, as read (after a rounding on reading, warning FM-W001).
        ex.convention(format!(
            "principal used: {p}, as read; it has at most {d} decimal places",
            p = text(p),
            d = grid.places
        ));
        ex.convention(format!(
            "interest of a period = periodic rate × opening balance (compound interest regime), \
             rounded once to {} from the exact product of the opening balance and {}, with no \
             intermediate rounding",
            grid.describe(),
            rate.evaluation
        ));
        InterestRule::EveryAmount { grid, rate }
    } else {
        ex.convention(constant_amount_convention(grid, kind));
        ex.convention(
            "interest of a period = periodic rate × opening balance (compound interest regime); \
             interest portions are not rounded",
        );
        InterestRule::Unrounded
    };
    // The schedule repays at t = n what is left after the last instalment in advance: a
    // balloon amount, or the principal of `bullet` (R47 item 3).
    let maturity = due && (kind == AmortisationType::Bullet || !b.is_zero());
    if due {
        ex.convention(
            "interest in advance (a Fairmark convention, derived from the financial \
             equivalence: the present value at the contract rate of the payments equals the \
             principal): in a principal grace period and in every period of bullet the interest \
             of the period is paid at its start, w × balance with w = i / (1 + i), the discount \
             rate of the period; an amortising payment carries the interest accrued since the \
             payment before it, so the first one carries none; what is left after the last \
             instalment, at time n − 1, is repaid at t = n in a maturity row with the interest \
             of period n (a balloon amount B: principal B v and interest i × B v in the exact \
             plan). Other readings: the German amortisation, with interest in advance in every \
             row (Palestini, sections 4.3 and 4.5.1), and the balloon one period after the last \
             rent in leasing (Pratelli, lecture 12)",
        );
    }
    ex.convention(if maturity {
        "final adjustment: the last row is the maturity row at t = n, whose principal portion \
         equals the balance after the last instalment, so that the final outstanding balance is \
         exactly zero; final_adjustment = its instalment − the balloon amount (bullet: − the \
         principal)"
    } else {
        "final adjustment: the last principal portion equals the opening balance of the \
         last period (balloon amount included), so that the final outstanding balance is \
         exactly zero; final_adjustment = last instalment − balloon amount − regular instalment \
         of the last period"
    });
    ex.convention(num::totals_convention(
        "the final adjustment, the total instalments, the total interest and the total \
         principal",
    ));
    ex.convention(num::formulas_convention(
        "each closing balance, the principal less the principal portions so far",
    ));
    let amortising = n - g;
    let regular = match kind {
        AmortisationType::French => {
            let a = level_instalment(p, b, i, amortising, input.timing, &form, &mut ex)?;
            Regular::Instalment(
                round_regular(&a, grid, "instalment", &mut ex)
                    .map_err(|e| held_exactly(e, every))?,
            )
        }
        AmortisationType::FixedAmortisationSchedule => {
            let c = if due && !b.is_zero() {
                // (P − B v) / (n − g): the balance after the last instalment, at time n − 1, is
                // B v, the value one period earlier of the balloon amount paid at t = n (R46).
                let formula = format!(
                    "({p} − {b} / (1 + {i})) / ({n} − {g})",
                    p = text(p),
                    b = operand(b),
                    i = operand(i)
                );
                Quotient::of(
                    Amount::RatioAdvance {
                        p,
                        b,
                        i,
                        n: amortising,
                    },
                    formula,
                )?
            } else {
                let formula = format!("({p} − {b}) / ({n} − {g})", p = text(p), b = operand(b));
                Quotient::of(
                    Amount::Ratio {
                        p,
                        b,
                        n: amortising,
                    },
                    formula,
                )?
            };
            ex.step("Principal portion", c.formula.clone(), c.value);
            Regular::PrincipalPortion(
                round_regular(&c, grid, "principal portion", &mut ex)
                    .map_err(|e| held_exactly(e, every))?,
            )
        }
        AmortisationType::Bullet => Regular::InterestOnly,
    };
    let interest_k = interest.recurrence(i);
    ex.step(
        "Recurrence of every period k (value: the periodic rate i; the rows carry the numbers)",
        match regular {
            Regular::Instalment(a) => format!(
                "{interest_k}; principal_k = {a} − interest_k (0 in the grace periods); closing \
                 balance_k = P − (principal_1 + … + principal_k)",
                a = text(a)
            ),
            Regular::PrincipalPortion(c) => format!(
                "{interest_k}; principal_k = {c} (0 in the grace periods); instalment_k = \
                 principal_k + interest_k; closing balance_k = P − (principal_1 + … + \
                 principal_k)",
                c = text(c)
            ),
            Regular::InterestOnly => format!(
                "{interest_k}; principal_k = 0 before the last period; instalment_k = interest_k"
            ),
        },
        i,
    );

    // Every amount on the grid is a whole multiple of 10^-places (R26, R42): added and
    // subtracted in integer units, and refused when a decimal cannot hold it exactly.
    let amounts = if every {
        Amounts::Exact {
            places: grid.places,
        }
    } else {
        Amounts::Decimal
    };
    let refusal = Refusal {
        regime,
        grid_places: grid.places,
    };
    let mut rows = Vec::with_capacity(n as usize + 1);
    let mut balance = p;
    // What is still owed after each period, P − Σ principal portions so far, held exactly
    // (SPEC-0009 R35): each closing balance is rounded once from it, never from the balance
    // before it, so the principal portions add up to the principal.
    let mut owed = wide::RunningSum::new();
    owed.add(p);
    let mut final_adjustment = Decimal::ZERO;
    // Σ of the opening balances of the rows charged at i, and of those charged at w in
    // advance, for the net rounding of interest (R29).
    let mut openings = interest.openings();
    let mut advance_openings = interest.openings();
    let mut zero_principal: Vec<u32> = Vec::new();
    let mut zero_payments: Vec<u32> = Vec::new();
    for k in 1..=n {
        let opening = balance;
        let interest_only = k <= g || kind == AmortisationType::Bullet;
        // The interest a row carries: in arrears i × opening; in advance, w × opening at the
        // start of an interest-only period, none on the first amortising row, i × opening on
        // the others (R46, R47).
        let accrual = if !due {
            Accrual::Arrears
        } else if interest_only {
            Accrual::Advance
        } else if k == g + 1 {
            Accrual::None(if g > 0 {
                "interest of the previous period paid in advance"
            } else {
                "no interest before the first instalment"
            })
        } else {
            Accrual::Arrears
        };
        let interest_amount = match accrual {
            Accrual::Arrears => {
                openings.add(opening)?;
                interest.of(i, opening)?
            }
            Accrual::Advance => {
                advance_openings.add(opening)?;
                interest.in_advance(i, opening)?
            }
            Accrual::None(_) => Decimal::ZERO,
        };
        let closes = k == n && !maturity;
        let row = if closes {
            let row = closing_row(
                ClosingInput {
                    k,
                    time: if due { k - 1 } else { k },
                    opening,
                    interest: interest_amount,
                    regular,
                    b,
                    p,
                    first_shown: k == 1 || k == g + 1,
                    accrual,
                    refusal,
                },
                amounts,
                &interest,
                i,
                &mut ex,
            )?;
            final_adjustment = row.1;
            row.0
        } else {
            let (principal, instalment) = match regular {
                _ if interest_only => (Decimal::ZERO, interest_amount),
                Regular::InterestOnly => (Decimal::ZERO, interest_amount),
                Regular::Instalment(a) => (amounts.sub(a, interest_amount)?, a),
                Regular::PrincipalPortion(c) => (c, amounts.add(c, interest_amount)?),
            };
            // R32 (contractual: zero or below refused) and R41 (analytical: below zero
            // refused, zero returned and named): every amortising row that does not close.
            if !interest_only && principal <= Decimal::ZERO {
                if principal.is_zero() && regime == Regime::Analytical {
                    zero_principal.push(k);
                } else if let Some(e) =
                    no_principal_repaid(regular, (k, n), interest_amount, principal, refusal)
                {
                    return Err(e);
                }
            }
            let (closing, below_zero) = amounts.closing(&mut owed, opening, principal)?;
            if below_zero {
                // The amounts have at most 28 decimal places, so a balance below zero never
                // rounds to 0: the amount shown is negative.
                return Err(refusal.too_coarse(format!(
                    "the outstanding balance would become negative ({closing}) in period {k} of \
                     {n}",
                    closing = text(closing)
                )));
            }
            if instalment.is_zero() {
                zero_payments.push(k);
            }
            // The first period, and the first amortising period after a grace period, with the
            // numbers substituted (R22, R53); the rows carry every other period.
            if k == 1 || k == g + 1 {
                let period = Period {
                    k,
                    opening,
                    interest: interest_amount,
                    principal,
                    instalment,
                    closing,
                };
                first_period_steps(
                    &mut ex,
                    &interest,
                    i,
                    &period,
                    regular,
                    interest_only,
                    accrual,
                )?;
            }
            ScheduleRow {
                period: k,
                time: if due { k - 1 } else { k },
                instalment,
                interest_portion: interest_amount,
                principal_portion: principal,
                balloon_amount: None,
                outstanding_balance: closing,
            }
        };
        balance = row.outstanding_balance;
        rows.push(row);
    }
    if maturity {
        // R47 item 3: the maturity row at t = n repays what is left after the last instalment,
        // with the interest of period n in arrears (none for bullet, paid in advance).
        let opening = balance;
        let interest_amount = if kind == AmortisationType::Bullet {
            Decimal::ZERO
        } else {
            openings.add(opening)?;
            interest.of(i, opening)?
        };
        let instalment = amounts.add(interest_amount, opening)?;
        let owed_back = if kind == AmortisationType::Bullet {
            p
        } else {
            b
        };
        if opening < Decimal::ZERO || instalment <= Decimal::ZERO {
            return Err(refusal.too_coarse(format!(
                "the maturity row would repay {opening} with a payment of {instalment}",
                opening = text(opening),
                instalment = text(instalment)
            )));
        }
        let adjustment = amounts.sub(instalment, owed_back)?;
        ex.step(
            format!("Maturity row {}: payment at t = {n}", n + 1),
            format!(
                "principal {opening} (the balance after the last instalment) + interest \
                 {interest} ({what}) = {instalment}; final adjustment {instalment} − {owed}",
                opening = text(opening),
                interest = text(interest_amount),
                what = if kind == AmortisationType::Bullet {
                    "none: the interest of period n was paid in advance".to_owned()
                } else {
                    format!("{} × {}", interest.rate_text(i), text(opening))
                },
                instalment = text(instalment),
                owed = operand(owed_back)
            ),
            instalment,
        );
        final_adjustment = adjustment;
        rows.push(ScheduleRow {
            period: n + 1,
            time: n,
            instalment,
            interest_portion: interest_amount,
            principal_portion: opening,
            balloon_amount: Some(b),
            outstanding_balance: Decimal::ZERO,
        });
    }
    if let (Some(first), true) = (zero_principal.first(), regime == Regime::Analytical) {
        ex.convention(format!(
            "principal portions of zero: {count} periods before the last, the first period \
             {first}, repay no principal, since the exact value of their principal portion is \
             below one unit of the scale (10^-{s}); the schedule is returned and the last \
             instalment repays the balance",
            count = zero_principal.len(),
            s = grid.places
        ));
    }
    if let Some(first) = zero_payments.first() {
        ex.convention(format!(
            "rows with a payment of 0: {count} rows, the first period {first}, kept: the grace \
             periods at a periodic rate of zero, whose interest is 0",
            count = zero_payments.len()
        ));
    }
    let totals = ScheduleTotals {
        instalments: amounts.total(rows.iter().map(|r| r.instalment))?,
        interest: amounts.total(rows.iter().map(|r| r.interest_portion))?,
        principal: amounts.total(rows.iter().map(|r| r.principal_portion))?,
    };
    ex.step(
        "Total instalments",
        "Σ instalments of the rows",
        totals.instalments,
    );
    ex.step(
        "Total interest",
        "Σ interest portions of the rows",
        totals.interest,
    );
    ex.step(
        "Total principal",
        "Σ principal portions of the rows",
        totals.principal,
    );
    let residual = amounts.sub(totals.principal, p)?;
    ex.convention(format!(
        "the residual of the closing, the sum of the principal portions less the principal, is \
         {}{}",
        text(residual),
        if every {
            ""
        } else {
            " (constant_amount: the identities hold within 10^-26 of the principal)"
        }
    ));
    if let InterestRule::EveryAmount { rate, .. } = &interest {
        let (formula, net) = openings.net_rounding(&advance_openings, rate, totals.interest)?;
        ex.step("Net rounding of interest", formula, net);
    }
    Ok((
        AmortisationScheduleOutput {
            periodic_rate: i,
            rows,
            totals,
            final_adjustment,
            regime,
            scale,
        },
        ex,
    ))
}

/// How the interest of a row accrues (SPEC-0009 R46, R47).
#[derive(Debug, Clone, Copy)]
enum Accrual {
    /// The periodic rate × the opening balance, the interest since the payment before.
    Arrears,
    /// In advance, at the start of an interest-only period: w × the balance, w = i / (1 + i).
    Advance,
    /// None: the first amortising row in advance, with the reason its step states.
    None(&'static str),
}

/// The numbers of the row that closes a schedule.
struct ClosingInput {
    k: u32,
    time: u32,
    opening: Decimal,
    interest: Decimal,
    regular: Regular,
    b: Decimal,
    p: Decimal,
    first_shown: bool,
    accrual: Accrual,
    refusal: Refusal,
}

/// The last row (R20, R25): its principal portion is the opening balance, with its steps; returns
/// the row and the final adjustment.
fn closing_row(
    row: ClosingInput,
    amounts: Amounts,
    interest: &InterestRule,
    i: Decimal,
    ex: &mut Explain,
) -> Result<(ScheduleRow, Decimal)> {
    let ClosingInput {
        k,
        time,
        opening,
        interest: interest_amount,
        regular,
        b,
        p,
        first_shown,
        accrual,
        refusal,
    } = row;
    let principal = opening;
    let instalment = amounts.add(interest_amount, principal)?;
    let (adjustment, formula) = match regular {
        Regular::Instalment(a) => (
            amounts.total([instalment, -b, -a])?,
            format!(
                "{instalment} − {b} − {a}",
                instalment = text(instalment),
                b = operand(b),
                a = operand(a)
            ),
        ),
        // The definition of `final_adjustment`: the last instalment less the balloon amount
        // less the regular instalment of the period, its interest plus the constant principal
        // portion; one exact sum rounded once (auditor D3 of the review of c7a10ca: it was
        // computed from the principal portion, which differs when the last instalment is
        // rounded).
        Regular::PrincipalPortion(c) => (
            amounts.total([instalment, -b, -interest_amount, -c])?,
            format!(
                "{instalment} − {b} − ({interest} + {c}), the last instalment less the balloon \
                 amount less the regular instalment of the period",
                instalment = text(instalment),
                b = operand(b),
                interest = text(interest_amount),
                c = operand(c)
            ),
        ),
        Regular::InterestOnly => (
            amounts.sub(principal, p)?,
            format!(
                "{principal} − {p}, the principal repaid as scheduled",
                principal = text(principal),
                p = operand(p)
            ),
        ),
    };
    // R21 and R54: a last principal portion or instalment below zero, or a last instalment of
    // zero, is a rounding too coarse for the loan.
    if principal < Decimal::ZERO || instalment <= Decimal::ZERO {
        return Err(refusal.too_coarse(format!(
            "the last principal portion ({principal}) or instalment ({instalment}) would be \
             zero or negative",
            principal = text(principal),
            instalment = text(instalment)
        )));
    }
    ex.step(
        format!("Period {k}: opening balance (balloon amount included)"),
        if k == 1 {
            "the principal".to_owned()
        } else {
            format!("closing balance of period {}", k - 1)
        },
        opening,
    );
    // The last period is also the first one shown (one period, or one period after the grace
    // period): its interest before rounding is shown, as in R29.
    interest.steps(ex, k, i, opening, interest_amount, first_shown, accrual)?;
    ex.step(
        format!("Period {k}: principal portion (the opening balance)"),
        format!("{opening}", opening = text(opening)),
        principal,
    );
    ex.step(
        format!("Period {k}: last instalment"),
        format!(
            "{interest} + {principal}",
            interest = text(interest_amount),
            principal = operand(principal)
        ),
        instalment,
    );
    ex.step("Final adjustment", formula, adjustment);
    Ok((
        ScheduleRow {
            period: k,
            time,
            instalment,
            interest_portion: interest_amount,
            principal_portion: principal,
            balloon_amount: Some(b),
            outstanding_balance: amounts.sub(opening, principal)?,
        },
        adjustment,
    ))
}

/// The refusals of a schedule whose rounding is too coarse for the loan (R21, R32, R41): at
/// `/rounding/decimal_places` in the contractual regime, at `/number_of_instalments` with
/// `/regime` in the analytical regime, whose scale is derived.
#[derive(Debug, Clone, Copy)]
struct Refusal {
    regime: Regime,
    grid_places: u32,
}

impl Refusal {
    fn too_coarse(self, what: String) -> FairmarkError {
        match self.regime {
            Regime::Contractual => FairmarkError::RoundingTooCoarse(format!(
                "with `rounding` {what}: raise `rounding.decimal_places` (up to \
                 {MAX_DECIMAL_PLACES}) or use fewer instalments"
            )),
            Regime::Analytical => FairmarkError::RoundingTooCoarse(format!(
                "at the analytical scale of {} decimal places {what}: use fewer instalments",
                self.grid_places
            ))
            .at("/number_of_instalments", Reason::Range)
            .between(["/number_of_instalments", REGIME])
            .fix("use fewer instalments: the scale of the analytical regime is derived"),
        }
    }
}

/// R32: the refusal of a rounded regular amount that repays no principal in period `k`, after
/// the grace period and before the last period; `None` for bullet, which repays none by design.
fn no_principal_repaid(
    regular: Regular,
    period: (u32, u32),
    interest: Decimal,
    principal: Decimal,
    refusal: Refusal,
) -> Option<FairmarkError> {
    let (k, n) = period;
    let what = match regular {
        Regular::Instalment(a) => format!(
            "the rounded instalment ({a}) does not exceed the interest of that period \
             ({interest}), so its principal portion is {principal}",
            a = text(a),
            interest = text(interest),
            principal = text(principal)
        ),
        Regular::PrincipalPortion(c) => {
            format!("the rounded principal portion is {c}", c = text(c))
        }
        Regular::InterestOnly => return None,
    };
    if refusal.regime == Regime::Analytical {
        return Some(refusal.too_coarse(format!(
            "the schedule repays less than nothing in period {k} of {n}: {what}"
        )));
    }
    Some(
        FairmarkError::RoundingTooCoarse(format!(
            "with `rounding` the schedule repays no principal in period {k} of {n}: {what}, and \
             the last instalment would repay the principal left: raise \
             `rounding.decimal_places` (up to {MAX_DECIMAL_PLACES}) or lower \
             `number_of_instalments`"
        ))
        .at("/rounding/decimal_places", Reason::Range)
        .between(["/rounding/decimal_places", "/number_of_instalments"])
        .fix("round to more decimal places, or use fewer instalments"),
    )
}

/// How the interest portion of a period is computed: unrounded (R19), or rounded once from the
/// exact product (`every_amount`, R24, R27).
enum InterestRule {
    Unrounded,
    EveryAmount { grid: Grid, rate: ExactRate },
}

impl InterestRule {
    /// The interest portion on `opening` at the periodic rate `i`.
    fn of(&self, i: Decimal, opening: Decimal) -> Result<Decimal> {
        match self {
            Self::Unrounded => num::mul(i, opening),
            Self::EveryAmount { grid, rate } => rate
                .times(opening)
                .round_to(grid.places, grid.tie())
                .ok_or_else(not_held),
        }
    }

    /// The interest paid in advance on `balance` (R47): w × balance, w = i / (1 + i), exact and
    /// rounded once, to the grid when every amount is on it.
    fn in_advance(&self, i: Decimal, balance: Decimal) -> Result<Decimal> {
        let exact = match self {
            Self::Unrounded => discount_rate(&Exact::of(i))?.mul(&Exact::of(balance)),
            Self::EveryAmount { rate, .. } => rate.discount()?.mul(&Exact::of(balance)),
        };
        match self {
            Self::Unrounded => num::once(&exact, "interest in advance"),
            Self::EveryAmount { grid, .. } => {
                exact.round_to(grid.places, grid.tie()).ok_or_else(not_held)
            }
        }
    }

    /// The rate the interest is computed with, as its steps write it.
    fn rate_text(&self, i: Decimal) -> String {
        match self {
            Self::Unrounded => text(i).to_string(),
            Self::EveryAmount { rate, .. } => rate.text.clone(),
        }
    }

    /// The interest of the recurrence, stated once (R22, R29).
    fn recurrence(&self, i: Decimal) -> String {
        match self {
            Self::Unrounded => format!("interest_k = {i} × opening balance_k", i = text(i)),
            Self::EveryAmount { grid, rate } => format!(
                "interest_k = round({} × opening balance_k, {})",
                rate.text,
                grid.describe()
            ),
        }
    }

    /// The steps of the interest portion of period `k`: the formula with its numbers; under
    /// `every_amount`, with `before_rounding`, the unrounded interest first, then its rounding
    /// (R29: the first period and the first period after the grace period).
    #[allow(clippy::too_many_arguments)]
    fn steps(
        &self,
        ex: &mut Explain,
        k: u32,
        i: Decimal,
        opening: Decimal,
        interest: Decimal,
        before_rounding: bool,
        accrual: Accrual,
    ) -> Result<()> {
        let label = format!("Period {k}: interest portion");
        match accrual {
            Accrual::None(reason) => {
                ex.step(label, format!("0: {reason}"), interest);
                return Ok(());
            }
            Accrual::Advance => {
                let rate = self.rate_text(i);
                let (rounding, w) = match self {
                    Self::Unrounded => (String::new(), discount_rate(&Exact::of(i))?),
                    Self::EveryAmount { grid, rate } => (
                        format!(", rounded to {}", grid.describe()),
                        rate.discount()?,
                    ),
                };
                // The value of w, rounded once to a decimal for the step (review of #603).
                let w = w
                    .round()
                    .value()
                    .ok_or(FairmarkError::Overflow("the discount rate of the period"))?;
                ex.step(
                    format!("{label}, paid in advance"),
                    format!(
                        "w × {opening}, w = i / (1 + i) = {rate} / (1 + {rate}) = {w}, the \
                         discount rate of the period{rounding}",
                        opening = operand(opening),
                        w = text(w)
                    ),
                    interest,
                );
                return Ok(());
            }
            Accrual::Arrears => {}
        }
        let formula = match self {
            Self::Unrounded => format!("{i} × {opening}", i = text(i), opening = operand(opening)),
            Self::EveryAmount {
                grid: rounding,
                rate,
            } if before_rounding => {
                let unrounded = rate.unrounded(opening)?;
                ex.step(
                    format!("{label} before rounding"),
                    format!("{} × {opening}", rate.text, opening = operand(opening)),
                    unrounded,
                );
                format!(
                    "round({unrounded}, {})",
                    rounding.describe(),
                    unrounded = text(unrounded)
                )
            }
            Self::EveryAmount {
                grid: rounding,
                rate,
            } => format!(
                "round({} × {opening}, {})",
                rate.text,
                rounding.describe(),
                opening = operand(opening)
            ),
        };
        ex.step(label, formula, interest);
        Ok(())
    }

    fn openings(&self) -> Openings {
        match self {
            Self::Unrounded => Openings::NotKept,
            Self::EveryAmount { grid, .. } => Openings::Kept {
                units: Wide::default(),
                places: grid.places,
            },
        }
    }
}

/// The periodic rate an interest portion is computed with under `every_amount` (R27): exact,
/// with its text in the explain and the convention that states how it is evaluated.
struct ExactRate {
    value: Exact,
    text: String,
    evaluation: String,
}

impl ExactRate {
    /// Form (b): the rate as given. Form (a) with the compounding equal to the payment
    /// frequency: the exact quotient of the annual rate and the payments per year (0.05 / 12
    /// has no finite decimal expansion). Other form (a) cases: the periodic rate as held.
    fn of(form: &RateForm, i: Decimal) -> Self {
        if let (None, Some(rate), Some(compounding), Some(frequency)) = (
            form.periodic_rate,
            form.rate,
            form.compounding,
            form.payment_frequency,
        ) {
            if compounding == frequency.compounding() {
                let m = frequency.per_year();
                if let Some(value) = Exact::of(rate).div(&Exact::of(Decimal::from(m))) {
                    let text = format!("{rate} / {m}", rate = text(rate));
                    return Self {
                        evaluation: format!(
                            "the exact quotient {text}, not the rounded periodic rate"
                        ),
                        value,
                        text,
                    };
                }
            }
            return Self {
                value: Exact::of(i),
                text: text(i).to_string(),
                evaluation: format!(
                    "the periodic rate as the engine holds it ({i}, the conversion of the rate \
                     correctly rounded to a decimal)",
                    i = text(i)
                ),
            };
        }
        Self {
            value: Exact::of(i),
            text: text(i).to_string(),
            evaluation: format!("the periodic rate as given ({i})", i = text(i)),
        }
    }

    /// The discount rate of the period, w = r / (1 + r), exact (R47).
    fn discount(&self) -> Result<Exact> {
        discount_rate(&self.value)
    }

    /// The exact product of `amount` and the rate.
    fn times(&self, amount: Decimal) -> Exact {
        Exact::of(amount).mul(&self.value)
    }

    /// The interest on `opening` before its rounding: the exact product rounded once to a
    /// decimal, for the explain.
    fn unrounded(&self, opening: Decimal) -> Result<Decimal> {
        self.times(opening)
            .round()
            .value()
            .ok_or(FairmarkError::Overflow("interest portion"))
    }
}

/// w = r / (1 + r), the discount rate of a period of rate r, exact (R47).
fn discount_rate(r: &Exact) -> Result<Exact> {
    r.div(&Exact::one().add(r)).ok_or(FairmarkError::Internal(
        "loans: a base of zero after the check of the rate",
    ))
}

/// The sum of the opening balances of the rows, in units of 10^-places, exact: under
/// `every_amount` every balance is a whole multiple of that unit (R26) and none is negative
/// (R21), so the sum is a wide unsigned integer, whatever the size of the principal and the
/// number of periods.
enum Openings {
    NotKept,
    Kept { units: Wide, places: u32 },
}

impl Openings {
    fn add(&mut self, opening: Decimal) -> Result<()> {
        if let Self::Kept { units, places } = self {
            let (negative, mantissa, scale) = Wide::from_decimal(opening.normalize());
            let shift =
                places
                    .checked_sub(scale)
                    .filter(|_| !negative)
                    .ok_or(FairmarkError::Internal(
                        "an opening balance below zero or the rounding unit",
                    ))?;
            *units = units.add(&mantissa.mul(&Wide::from_u64(10).pow(shift)));
        }
        Ok(())
    }

    /// The sum of the balances kept, exact, and as its formula shows it.
    fn sum(&self) -> Result<(Exact, String)> {
        let Self::Kept { units, places } = self else {
            return Err(FairmarkError::Internal("opening balances not kept"));
        };
        // The sum as an exact value: its limbs of 64 bits, each a decimal.
        let two_64 = Exact::of(Decimal::from(u64::MAX)).add(&Exact::one());
        let whole = units.limbs().iter().rev().fold(Exact::zero(), |sum, limb| {
            sum.mul(&two_64).add(&Exact::of(Decimal::from(*limb)))
        });
        let sum = whole.mul(&Exact::unit_of_place(*places));
        let shown = match units.to_decimal(false, *places) {
            Some(shown) => text(shown).to_string(),
            None => "Σ opening balances (beyond the decimal range, held exactly)".to_owned(),
        };
        Ok((sum, shown))
    }

    /// R29: Σ_k (I_k − exact interest_k) = Σ I_k − i × Σ D (the rows charged at i) − w × Σ D
    /// (the rows charged in advance at w = i / (1 + i)), exact and rounded once, with its
    /// formula. The sums of the balances are substituted when a decimal holds them.
    fn net_rounding(
        &self,
        advance: &Openings,
        rate: &ExactRate,
        interest: Decimal,
    ) -> Result<(String, Decimal)> {
        let (sum, balances) = self.sum()?;
        let (advance_sum, advance_balances) = advance.sum()?;
        let net = Exact::of(interest)
            .sub(&sum.mul(&rate.value))
            .sub(&advance_sum.mul(&rate.discount()?))
            .round()
            .value()
            .ok_or(FairmarkError::Overflow("net rounding of interest"))?;
        let in_advance = if advance_sum.is_zero() {
            String::new()
        } else {
            format!(
                " − w × {advance_balances}, w = {rate} / (1 + {rate}) on the balances of the \
                 interest paid in advance",
                rate = rate.text
            )
        };
        Ok((
            format!(
                "Σ_k (interest_k − exact interest_k) = {interest} − {rate} × \
                 {balances}{in_advance}, the rounded interest less the unrounded interest on the \
                 same balances",
                rate = rate.text,
                interest = text(interest),
            ),
            net,
        ))
    }
}

/// The numbers of one period, for the steps of [`first_period_steps`].
struct Period {
    k: u32,
    opening: Decimal,
    interest: Decimal,
    principal: Decimal,
    instalment: Decimal,
    closing: Decimal,
}

/// The rounding convention of a schedule under `constant_amount`, whose interest is not
/// rounded: the constant amount only (R19, R29).
fn constant_amount_convention(grid: Grid, kind: AmortisationType) -> String {
    let given = "(applies_to: constant_amount, given)";
    match kind {
        AmortisationType::French => format!("{} {given}", rounding_convention(grid, "instalment")),
        AmortisationType::FixedAmortisationSchedule => {
            format!("{} {given}", rounding_convention(grid, "principal portion"))
        }
        AmortisationType::Bullet => format!(
            "rounding: {} {given}; rounding does not change a bullet schedule (it has no \
             constant amount other than its interest, which is not rounded)",
            grid.describe()
        ),
    }
}

/// The rounding convention under `every_amount` (R29).
fn every_amount_convention(grid: Grid, kind: AmortisationType) -> String {
    let constant = match kind {
        AmortisationType::French => "the instalment and ",
        AmortisationType::FixedAmortisationSchedule => "the principal portion and ",
        AmortisationType::Bullet => "",
    };
    format!(
        "rounding: {}, applied to every amount: {constant}the interest portion of each period; \
         the last instalment absorbs the residual (applies_to: every_amount, given)",
        grid.describe()
    )
}

/// The regular amount `x`, rounded once from its exact quotient to the grid of the regime (R19,
/// R39), with its step.
fn round_regular(x: &Quotient, grid: Grid, what: &str, ex: &mut Explain) -> Result<Decimal> {
    let rounded = grid.apply(x)?;
    ex.step(
        format!("Rounded {what}"),
        format!("round({}, {})", x.formula, grid.describe()),
        rounded,
    );
    Ok(rounded)
}

fn first_period_steps(
    ex: &mut Explain,
    interest_rule: &InterestRule,
    i: Decimal,
    period: &Period,
    regular: Regular,
    in_grace: bool,
    accrual: Accrual,
) -> Result<()> {
    let Period {
        k,
        opening,
        interest,
        principal,
        instalment,
        closing,
    } = *period;
    interest_rule.steps(ex, k, i, opening, interest, true, accrual)?;
    let (principal_formula, instalment_formula) = match regular {
        _ if in_grace => (
            "0 (grace period, interest only)".to_owned(),
            format!("{interest} (interest only)", interest = text(interest)),
        ),
        Regular::InterestOnly => (
            "0 (interest only before the last period)".to_owned(),
            format!("{interest} (interest only)", interest = text(interest)),
        ),
        Regular::Instalment(a) => (
            format!(
                "{a} − {interest}",
                a = text(a),
                interest = operand(interest)
            ),
            format!("{a} (constant)", a = text(a)),
        ),
        Regular::PrincipalPortion(c) => (
            format!("{c} (constant)", c = text(c)),
            format!(
                "{c} + {interest}",
                c = text(c),
                interest = operand(interest)
            ),
        ),
    };
    ex.step(
        format!("Period {k}: principal portion"),
        principal_formula,
        principal,
    );
    ex.step(
        format!("Period {k}: instalment"),
        instalment_formula,
        instalment,
    );
    ex.step(
        format!("Period {k}: outstanding balance"),
        format!(
            "{opening} − {principal}",
            opening = text(opening),
            principal = operand(principal)
        ),
        closing,
    );
    Ok(())
}

/// The additions and subtractions of the amounts of a schedule: in decimal arithmetic, or,
/// under `every_amount`, exactly in integer units of 10^-places (R26, AC24).
#[derive(Clone, Copy)]
enum Amounts {
    Decimal,
    Exact { places: u32 },
}

impl Amounts {
    fn add(self, a: Decimal, b: Decimal) -> Result<Decimal> {
        match self {
            Self::Decimal => num::add(a, b),
            Self::Exact { places } => {
                let sum = units(a, places)?.checked_add(units(b, places)?);
                sum.map_or_else(|| Err(not_held()), |u| from_units(u, places))
            }
        }
    }

    /// The closing balance after `principal` is repaid from `opening`, and whether it is below
    /// zero. In decimal arithmetic it is P − Σ principal portions so far, `owed`, held exactly
    /// and rounded once (SPEC-0009 R35), its sign decided on the exact value; under
    /// `every_amount` the amounts are whole units and `opening − principal` is exact.
    fn closing(
        self,
        owed: &mut wide::RunningSum,
        opening: Decimal,
        principal: Decimal,
    ) -> Result<(Decimal, bool)> {
        owed.add(-principal);
        match self {
            Self::Decimal => {
                let exact = owed.exact();
                Ok((num::once(&exact, "subtraction")?, exact.is_negative()))
            }
            Self::Exact { .. } => {
                let closing = self.sub(opening, principal)?;
                Ok((closing, closing < Decimal::ZERO))
            }
        }
    }

    fn sub(self, a: Decimal, b: Decimal) -> Result<Decimal> {
        match self {
            Self::Decimal => num::sub(a, b),
            Self::Exact { places } => {
                let difference = units(a, places)?.checked_sub(units(b, places)?);
                difference.map_or_else(|| Err(not_held()), |u| from_units(u, places))
            }
        }
    }

    /// The total of `values`, each with its sign: in decimal arithmetic the exact sum rounded
    /// once (the totals rule, `num::total`); under `every_amount` the exact sum in integer
    /// units, refused when a decimal cannot hold it.
    fn total(self, values: impl IntoIterator<Item = Decimal>) -> Result<Decimal> {
        match self {
            Self::Decimal => num::total(values),
            Self::Exact { places } => {
                let mut sum: i128 = 0;
                for x in values {
                    sum = sum.checked_add(units(x, places)?).ok_or_else(not_held)?;
                }
                from_units(sum, places)
            }
        }
    }
}

/// `x`, a whole multiple of 10^-places, as an integer number of those units.
fn units(x: Decimal, places: u32) -> Result<i128> {
    let x = x.normalize();
    let shift = places
        .checked_sub(x.scale())
        .ok_or(FairmarkError::Internal(
            "an amount with more places than the rounding",
        ))?;
    10i128
        .checked_pow(shift)
        .and_then(|f| x.mantissa().checked_mul(f))
        .ok_or_else(not_held)
}

/// The decimal of `units` × 10^-places, exactly; trailing zeros are dropped to fit the 96 bits
/// of a mantissa, and a value that still does not fit is refused ([`not_held`]).
fn from_units(mut units: i128, places: u32) -> Result<Decimal> {
    let mut scale = places;
    loop {
        if let Ok(x) = Decimal::try_from_i128_with_scale(units, scale) {
            return Ok(x);
        }
        if scale == 0 || units % 10 != 0 {
            return Err(not_held());
        }
        units /= 10;
        scale -= 1;
    }
}

/// Under `every_amount`, a regular amount that a decimal cannot hold at the places chosen is
/// [`not_held`]; any other error is returned unchanged.
fn held_exactly(e: FairmarkError, every_amount: bool) -> FairmarkError {
    match e {
        FairmarkError::Overflow(_) if every_amount => not_held(),
        other => other,
    }
}

/// What [`not_held`] reports as not computed.
const NOT_HELD: &str = "an amount of the schedule exactly: with `rounding.applies_to` \
    `every_amount` every amount is a whole multiple of 10^-decimal_places, and this one needs \
    more than about 28 significant digits at the chosen decimal places";

/// `FM-E008` (`range`) at `/principal` (numerical audit of #516, F6): under `every_amount` an
/// amount of the schedule needs more significant digits at `rounding.decimal_places` than a
/// decimal holds (its value × 10^decimal_places above about 7.9 × 10^28), so it cannot be a
/// whole multiple of 10^-decimal_places; it is refused, never rounded.
fn not_held() -> FairmarkError {
    FairmarkError::Overflow(NOT_HELD)
        .at(PRINCIPAL, Reason::Range)
        .between([
            PRINCIPAL,
            "/rounding/decimal_places",
            "/number_of_instalments",
        ])
        .expected(["amounts whose value × 10^decimal_places is at most about 7.9 × 10^28"])
        .fix(
            "give a smaller principal or fewer `rounding.decimal_places`, or use fewer instalments",
        )
}

// ---------------------------------------------------------------- method registrations

/// `loans.instalment`: see the methodology page.
pub struct Instalment;

impl Method for Instalment {
    const ID: &'static str = "loans.instalment";
    const TITLE: &'static str = "Loan instalment (constant instalment, optional balloon)";
    const DESCRIPTION: &'static str =
        "Constant instalment of a loan from its principal, rate, number of instalments and \
        timing, with an optional balloon amount and an explicit rounding.";
    // Version 6 (SPEC-0009 Amendment B, R38 to R44, R50): the required `regime`, the
    // analytical scale, the output fields `regime` and `scale`, FM-W024 at a negative rate.
    // Version 5 (issue #561): the exact total paid. Version 4 (SPEC-0009, decision of
    // 2026-12-22): a rounded instalment is rounded once from the exact quotient, not from its
    // 28-digit decimal.
    // Version 3 (SPEC-0015 R5, R12, R19): the exact annuity factor, rounded once, and the
    // balloon divided by its compounding factor in the shared function.
    const VERSION: &'static str = "6";
    type Input = InstalmentInput;
    type Output = InstalmentOutput;

    fn validate(input: &Self::Input, _defaults: &[crate::explain::DefaultApplied]) -> Result<()> {
        check_instalment(input)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        instalment(input)
    }
}

/// `loans.amortisation_schedule`: see the methodology page.
pub struct AmortisationSchedule;

impl Method for AmortisationSchedule {
    const ID: &'static str = "loans.amortisation_schedule";
    const TITLE: &'static str = "Amortisation schedule (French, constant principal, bullet)";
    const DESCRIPTION: &'static str =
        "Period-by-period schedule of a loan with instalment, interest portion, principal \
        portion and outstanding balance; French, fixed amortisation schedule or bullet, with an \
        optional grace period, balloon amount and rounding.";
    // Version 6 (SPEC-0009 Amendment B, R38 to R54): the required `regime` and
    // `rounding.applies_to` under `contractual`, the analytical regime on the code path of
    // `every_amount`, schedules in advance with interest in advance and the maturity row, the
    // output fields `regime` and `scale`, FM-W024 at a negative rate.
    // Version 5 (issue #561): exact totals and closing balances. Version 4 (SPEC-0009 Amendment
    // A, R23 to R32): `rounding.applies_to`, the rounding of every amount, and the refusal of a
    // rounded schedule that repays no principal before the last period. Version 3 (SPEC-0015
    // R5, R12, R19): the level instalment of `loans.instalment` version 3.
    const VERSION: &'static str = "6";
    type Input = AmortisationScheduleInput;
    type Output = AmortisationScheduleOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check_amortisation_schedule(input)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        amortisation_schedule(input)
    }

    /// Every amount on a grid (R26, R40): a value rounded as it was read is checked as read,
    /// and the warning says how to give it (decision of 2026-12-22, numerical audit of #516,
    /// F7).
    fn reading_fix(input: &Self::Input, pointer: &str) -> Option<String> {
        let places = input
            .rounding
            .filter(ScheduleRounding::every_amount)?
            .decimal_places;
        [PRINCIPAL, "/balloon_amount"].contains(&pointer).then(|| {
            format!(
                "with `rounding.applies_to` `every_amount` the value used is checked against \
                 `rounding.decimal_places`: give `{}` with at most {places} decimal places",
                &pointer[1..]
            )
        })
    }
}

/// `loans.number_of_instalments`: see the methodology page.
pub struct NumberOfInstalments;

impl Method for NumberOfInstalments {
    const ID: &'static str = "loans.number_of_instalments";
    const TITLE: &'static str = "Number of instalments of a loan";
    const DESCRIPTION: &'static str =
        "Number of instalments needed to repay a loan with a given instalment, the exact number \
        of periods and the final instalment.";
    // Version 5 (SPEC-0009 Amendment B, R45, R50, R54): the required `regime` and, under
    // `contractual`, `rounding`; the count is always the mathematical one, N0, with its exact
    // final instalment; e_A from the declaration decides only FM-W025 and FM-W022; the output
    // fields `regime` and `scale`, FM-W024 at a negative rate. Version 4 (issue #561 and the
    // maintainer decisions of 2026-12-28): the interval of the number of instalments.
    const VERSION: &'static str = "5";
    type Input = NumberOfInstalmentsInput;
    type Output = NumberOfInstalmentsOutput;

    fn validate(input: &Self::Input, _defaults: &[crate::explain::DefaultApplied]) -> Result<()> {
        check_number_of_instalments(input)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        number_of_instalments(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decision 1 of 2026-12-30 on R45: the guidance of `FM-W022` by regime and by the places of
    /// the instalment.
    #[test]
    fn the_guidance_of_an_undetermined_count_depends_on_the_regime() {
        let contractual = undetermined_count_guidance(Regime::Contractual, 2);
        assert!(contractual.contains("as declared; no other declaration narrows the interval"));
        assert!(!contractual.contains("`regime`"));
        let short = undetermined_count_guidance(Regime::Analytical, 6);
        assert!(short.contains("`regime` `contractual` with `rounding.decimal_places` 6"));
        let long = undetermined_count_guidance(Regime::Analytical, 7);
        assert_eq!(long, "The count stands for the instalment as given.");
    }

    /// AC50 (SPEC-0009 R41): under `analytical` a principal portion below zero is refused with
    /// `FM-E023` at `/number_of_instalments`, `/regime` in `pointers`, and a fix that asks for
    /// fewer instalments, since the scale is derived and cannot be raised.
    #[test]
    fn an_analytical_refusal_points_at_the_number_of_instalments() {
        let refusal = Refusal {
            regime: Regime::Analytical,
            grid_places: 24,
        };
        let e = no_principal_repaid(
            Regular::Instalment(Decimal::new(5, 1)),
            (2, 3),
            Decimal::new(6, 1),
            Decimal::new(-1, 1),
            refusal,
        )
        .expect("a principal portion below zero is refused");
        assert_eq!(e.code(), "FM-E023");
        let report = e.to_report().first;
        assert_eq!(report.pointer.as_deref(), Some("/number_of_instalments"));
        assert_eq!(report.pointers, ["/number_of_instalments", REGIME]);
        assert_eq!(
            report.fix.as_deref(),
            Some("use fewer instalments: the scale of the analytical regime is derived")
        );
        assert!(
            report
                .message
                .contains("analytical scale of 24 decimal places"),
            "{}",
            report.message
        );
        assert!(
            report.message.contains("period 2 of 3"),
            "{}",
            report.message
        );
    }

    /// AC53 (SPEC-0009 R45): e_A is half a unit of the declared decimal places, whatever the
    /// digits of the instalment: 10^-2 / 2 = 0.005, 10^0 / 2 = 0.5, 10^-28 / 2 = 5 × 10^-29.
    /// No function of version 5 reads the last nonzero decimal place of the instalment.
    #[test]
    fn the_uncertainty_of_the_instalment_comes_from_the_declaration() {
        let text = |places: u32| declared_uncertainty(places).exact_text(40).unwrap();
        assert_eq!(text(2), "0.005");
        assert_eq!(text(0), "0.5");
        assert_eq!(text(6), "0.0000005");
        assert_eq!(text(28), "0.00000000000000000000000000005");
    }

    /// `first_repaid` is the smallest k that is repaid, from any candidate, and none when no
    /// k up to the limit is; it asks a number of times that grows with the logarithm of the
    /// limit, not with the distance of the candidate (review of pull request #570: the search
    /// upwards was one evaluation an instalment).
    #[test]
    fn first_repaid_bisects_from_the_candidate() {
        let limit = 10_000;
        for answer in [1, 2, 3, 7, 64, 65, 2615, 9_999, 10_000] {
            for candidate in [1, 2, answer.max(2) - 1, answer, answer + 1, 5_000, 10_000] {
                let candidate = candidate.min(limit);
                let asked = std::cell::Cell::new(0_u32);
                let found = first_repaid(candidate, limit, |k| {
                    asked.set(asked.get() + 1);
                    Ok(k >= answer)
                })
                .unwrap();
                assert_eq!(found, Some(answer), "candidate {candidate}");
                assert!(asked.get() <= 30, "{} evaluations", asked.get());
            }
        }
        for candidate in [1, 5_000, 10_000] {
            assert_eq!(first_repaid(candidate, limit, |_| Ok(false)).unwrap(), None);
        }
        let refused = first_repaid(1, limit, |_| Err(FairmarkError::Internal("stop")));
        assert_eq!(refused.unwrap_err().code(), "FM-E012");
    }

    /// The balloon is compared with the principal only when the principal is valid and the
    /// type accepts a balloon: a refused principal is the only error, not a second one about the
    /// balloon (mutants of #361, `check_amortisation_schedule`).
    #[test]
    fn a_refused_principal_is_not_compared_with_the_balloon() {
        let input = serde_json::json!({"principal": "-100", "balloon_amount": "50",
            "rate": "0.05", "compounding": "annual", "payment_frequency": "annual",
            "number_of_instalments": 6, "timing": "ordinary", "amortisation_type": "french",
            "regime": "analytical"});
        let errors = crate::run("loans.amortisation_schedule", &input.to_string())
            .unwrap_err()
            .into_errors();
        let pointers: Vec<Option<String>> = errors.iter().map(|e| e.details().pointer).collect();
        assert_eq!(pointers, [Some("/principal".to_owned())]);
    }
    use std::str::FromStr;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    fn loan(n: u32, timing: AnnuityTiming) -> InstalmentInput {
        InstalmentInput {
            principal: d("20000"),
            rate: Some(d("0.06")),
            compounding: Some(Compounding::Monthly),
            payment_frequency: Some(PaymentFrequency::Monthly),
            periodic_rate: None,
            number_of_instalments: n,
            timing,
            balloon_amount: None,
            rounding: None,
            regime: Some(Regime::Analytical),
        }
    }

    /// Review of #516: the fast path of a regular amount (the fixed width with its bound) gives
    /// the result of the exact rational in every case it decides, at 28 digits and at the
    /// places of a rounding; it falls back to the exact rational otherwise. Checked on the
    /// near-tie cases of the numerical audits, at 10,000 periods and on a seeded sample.
    #[test]
    fn the_fast_path_equals_the_exact_path() {
        let modes = [Tie::HalfUp, Tie::HalfEven];
        let check = |amount: Amount, places: u32| {
            let q = Quotient::of(amount, String::new()).unwrap();
            let exact = amount.value::<Exact>().unwrap();
            assert_eq!(Some(q.value), exact.round().value(), "{amount:?}");
            for tie in modes {
                assert_eq!(
                    q.rounded(places, tie).ok(),
                    exact.round_to(places, tie),
                    "{amount:?} {places} {tie:?}"
                );
            }
        };
        let level = |p: &str, b: &str, i: &str, n: u32, due: bool| Amount::Level {
            p: d(p),
            b: d(b),
            i: d(i),
            n,
            due,
        };
        // The near ties of the numerical audits of #516 (F5, F8).
        check(level("83637169", "0", "2.3935", 187, false), 3);
        check(
            level("38780.88077336188052893302069", "0", "0.08379", 418, false),
            1,
        );
        check(
            Amount::Ratio {
                p: d("1.0099999999999999999999999999"),
                b: Decimal::ZERO,
                n: 2,
            },
            2,
        );
        // Long horizons, rates of 28 places, both timings, a balloon (the exact path takes
        // seconds at 10,000 periods in a debug build: one case there).
        check(
            level(
                "150000",
                "10000",
                "0.0123456789012345678901234567",
                10_000,
                false,
            ),
            2,
        );
        // The fast path decides there, so the long horizon costs no exact power at run time.
        let long = level(
            "150000",
            "10000",
            "0.0123456789012345678901234567",
            10_000,
            false,
        );
        assert!(long
            .value::<Bounded>()
            .and_then(|fast| fast.round_to(2, Tie::HalfUp))
            .is_some());
        for due in [false, true] {
            check(
                level(
                    "150000",
                    "10000",
                    "0.0041666666666666666666666667",
                    1_000,
                    due,
                ),
                2,
            );
        }
        // A seeded sample: principals, balloons and rates of many digits, 0 to 6 places.
        let mut state: u64 = 0x0049_8f88;
        let mut next = |high: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % high
        };
        for _ in 0..crate::test_profile::count("fast path", 300, 30) {
            let p = Decimal::new(next(10_000_000_000) as i64 + 1, 2);
            let b = Decimal::new(next(1_000_000_000) as i64, 4).min(p / Decimal::TWO);
            let i = Decimal::new(next(500_000_000_000) as i64 + 1, 13);
            let n = next(600) as u32 + 1;
            check(
                level(
                    &p.to_string(),
                    &b.to_string(),
                    &i.to_string(),
                    n,
                    next(2) == 1,
                ),
                next(7) as u32,
            );
        }
    }

    /// Fifth audit of #516: the exact fallback runs, and is right, when the fixed-width interval
    /// straddles a rounding boundary. 1.01 / 2 = 0.505 exactly, a tie at the cent: the bound of
    /// the fixed width cannot decide it (`Bounded::round_to` is `None`), and the exact rational
    /// gives 0.51 half up and 0.50 half to even.
    #[test]
    fn the_exact_fallback_decides_a_tie() {
        let tie = Amount::Ratio {
            p: d("1.01"),
            b: Decimal::ZERO,
            n: 2,
        };
        let q = Quotient::of(tie, String::new()).unwrap();
        assert_eq!(q.value, d("0.505"));
        for (mode, expected) in [(Tie::HalfUp, "0.51"), (Tie::HalfEven, "0.5")] {
            let fast = tie.value::<Bounded>().unwrap();
            assert_eq!(fast.round_to(2, mode), None, "{mode:?}");
            assert_eq!(q.rounded(2, mode).unwrap(), d(expected), "{mode:?}");
        }
        // A level instalment with an exact half: P = 0.2525, i = 1, n = 1, no balloon gives
        // A = (0.2525 × 2) × 1 / (2 − 1) = 0.505.
        let level = Amount::Level {
            p: d("0.2525"),
            b: Decimal::ZERO,
            i: Decimal::ONE,
            n: 1,
            due: false,
        };
        let q = Quotient::of(level, String::new()).unwrap();
        assert_eq!(q.value, d("0.505"));
        for (mode, expected) in [(Tie::HalfUp, "0.51"), (Tie::HalfEven, "0.5")] {
            let fast = level.value::<Bounded>().unwrap();
            assert_eq!(fast.round_to(2, mode), None, "{mode:?}");
            assert_eq!(q.rounded(2, mode).unwrap(), d(expected), "{mode:?}");
        }
    }

    /// AC12a: form (a) and the equivalent periodic rate in form (b) give the same instalment.
    #[test]
    fn rate_forms_agree() {
        let a = loan(36, AnnuityTiming::Ordinary);
        let b = InstalmentInput {
            rate: None,
            compounding: None,
            payment_frequency: None,
            periodic_rate: Some(d("0.005")),
            ..a.clone()
        };
        let (x, _) = instalment(&a).unwrap();
        let (y, _) = instalment(&b).unwrap();
        assert_eq!(x.periodic_rate, d("0.005"));
        assert_eq!(x.instalment, y.instalment);
    }

    /// SPEC-0015 decision D32: in form (a), when the compounding frequency is a whole
    /// multiple of the payment frequency (k = m / m'), the periodic rate (1 + r / m)^k − 1 is
    /// one rational rounded once, not the nominal rate rounded and then divided by m'. The
    /// expected value is the exact rational rounded once, half to even, by
    /// `scripts/reference_wide.py`; the engine returned 0.556 units above it before the
    /// decision (numerical audit T20, second pass).
    #[test]
    fn d32_a_whole_ratio_periodic_rate_is_rounded_once() {
        let input = InstalmentInput {
            rate: Some(d("0.059353")),
            compounding: Some(Compounding::Bimonthly),
            payment_frequency: Some(PaymentFrequency::FourMonthly),
            ..loan(24, AnnuityTiming::Ordinary)
        };
        let (out, ex) = instalment(&input).unwrap();
        assert_eq!(out.periodic_rate, d("0.0198821882946944444444444444"));
        // The explain shows the one expression that gives it.
        let step = ex
            .steps
            .iter()
            .find(|s| s.label == "Periodic rate")
            .expect("a periodic rate step");
        assert_eq!(step.formula, "(1 + 0.059353 / 6)^2 − 1");
        assert_eq!(step.value, out.periodic_rate);
    }

    /// SPEC-0015 D33: a periodic rate below the decimal precision is 0, its limit, and the
    /// step says so with the one wording of that condition: through the whole ratio, monthly
    /// to quarterly, and through the division, monthly to monthly.
    #[test]
    fn d33_a_periodic_rate_below_the_precision_is_reported() {
        let label = format!(
            "Periodic rate ({})",
            crate::present_value::BELOW_PRECISION_STEP
        );
        for (frequency, formula) in [
            (
                PaymentFrequency::Quarterly,
                "(1 + 0.0000000000000000000000000001 / 12)^3 − 1",
            ),
            (
                PaymentFrequency::Monthly,
                "0.0000000000000000000000000001 / 12",
            ),
        ] {
            let input = InstalmentInput {
                rate: Some(d("0.0000000000000000000000000001")),
                compounding: Some(Compounding::Monthly),
                payment_frequency: Some(frequency),
                ..loan(24, AnnuityTiming::Ordinary)
            };
            let (out, ex) = instalment(&input).unwrap();
            assert_eq!(out.periodic_rate, Decimal::ZERO, "{frequency:?}");
            let step = ex
                .steps
                .iter()
                .find(|s| s.label.starts_with("Periodic rate"))
                .expect("a periodic rate step");
            assert_eq!(step.label, label, "{frequency:?}");
            assert_eq!(step.formula, formula, "{frequency:?}");
            assert_eq!(step.value, Decimal::ZERO, "{frequency:?}");
        }
    }

    /// R1a: the conflicting or missing fields are named.
    #[test]
    fn rate_form_errors_name_the_fields() {
        let mut both = loan(12, AnnuityTiming::Ordinary);
        both.periodic_rate = Some(d("0.01"));
        let e = instalment(&both).unwrap_err();
        assert_eq!(e.code(), "FM-E001");
        assert!(e.to_string().contains("payment_frequency"), "{e}");
        let mut partial = loan(12, AnnuityTiming::Ordinary);
        partial.compounding = None;
        let e = instalment(&partial).unwrap_err();
        assert!(e.to_string().contains("missing `compounding`"), "{e}");
    }

    /// AC11, R4: rate zero uses the limit form in a step of its own.
    #[test]
    fn rate_zero_limit_forms_are_separate_steps() {
        let mut input = loan(24, AnnuityTiming::Due);
        input.rate = Some(Decimal::ZERO);
        let (out, ex) = instalment(&input).unwrap();
        // Analytical: X = 24 × 20000 × 1 = 480000, q = 6, so the scale is 22 places.
        assert_eq!(out.scale, 22);
        assert_eq!(out.instalment, (d("20000") / d("24")).round_dp(22));
        assert!(ex.steps.iter().any(|s| s.label.contains("rate zero")));
        let (out, ex) = number_of_instalments(&NumberOfInstalmentsInput {
            principal: d("1000"),
            rate: None,
            compounding: None,
            payment_frequency: None,
            periodic_rate: Some(Decimal::ZERO),
            instalment: d("300"),
            timing: AnnuityTiming::Due,
            rounding: None,
            regime: Some(Regime::Analytical),
        })
        .unwrap();
        assert_eq!(
            (out.number_of_instalments, out.final_instalment),
            (4, d("100"))
        );
        assert!(ex.steps.iter().any(|s| s.label.contains("rate zero")));
    }

    /// The round trip of version 5 (R45): the analytical instalment of n periods gives back n,
    /// with a final instalment equal to the instalment within `tolerance`, when it was rounded
    /// up; or n + 1 when it was rounded down, with a final instalment that is the tiny residual
    /// of the rounding and the notice FM-W025 naming n (or FM-W022 when the interval does not
    /// decide).
    fn assert_round_trip(
        out: &NumberOfInstalmentsOutput,
        ex: &Explain,
        n: u32,
        a: Decimal,
        tolerance: Decimal,
        label: &str,
    ) {
        let codes: Vec<&str> = ex
            .diagnostics()
            .warnings
            .iter()
            .map(|w| w.code.code())
            .collect();
        if out.number_of_instalments == n {
            assert!(!codes.contains(&"FM-W025"), "{label}: {codes:?}");
            assert!((out.final_instalment - a).abs() < tolerance, "{label}");
        } else {
            assert_eq!(out.number_of_instalments, n + 1, "{label}");
            assert!(
                codes.contains(&"FM-W025") || codes.contains(&"FM-W022"),
                "{label}: {codes:?}"
            );
            assert!(
                out.final_instalment < tolerance,
                "{label}: {}",
                out.final_instalment
            );
        }
    }

    /// AC3 restated for version 5 (R45): the number of instalments of the analytical
    /// instalment, both timings, is n or n + 1 by the round trip of R45.
    #[test]
    fn number_of_instalments_inverts_the_instalment() {
        for timing in [AnnuityTiming::Ordinary, AnnuityTiming::Due] {
            for n in [1, 7, 60, 360] {
                let (a, _) = instalment(&loan(n, timing)).unwrap();
                let (out, ex) = number_of_instalments(&NumberOfInstalmentsInput {
                    principal: d("20000"),
                    rate: Some(d("0.06")),
                    compounding: Some(Compounding::Monthly),
                    payment_frequency: Some(PaymentFrequency::Monthly),
                    periodic_rate: None,
                    instalment: a.instalment,
                    timing,
                    rounding: None,
                    regime: Some(Regime::Analytical),
                })
                .unwrap();
                let gap = (out.exact_number_of_periods - Decimal::from(n)).abs();
                assert!(gap < d("1e-15"), "{timing:?} {n}: {gap}");
                let label = format!("{timing:?} {n}");
                assert_round_trip(&out, &ex, n, a.instalment, d("1e-15"), &label);
            }
        }
    }

    /// AC13, R5: conventions name the timing, the rate form, the periodic rate, the rounding
    /// and the defaults.
    #[test]
    fn instalment_reports_its_conventions() {
        let (_, ex) = instalment(&loan(12, AnnuityTiming::Ordinary)).unwrap();
        let all = ex.conventions.join("\n");
        for text in [
            "payments in arrears",
            "rate form (a)",
            "source compounding: monthly compounding",
            "payment frequency: monthly",
            "periodic rate: 0.005",
            "analytical: every amount at one common scale of 22 decimal places derived from \
             the principal, half_even, not a currency unit",
            "X = 241200 (12 × 20000 × (1 + 0.005)), q = 6, s0 = 22 (max(0, 28 − q))",
            "rounding: the instalment rounded once to the scale, 22 decimal places, half_even",
            "order of computation: interest of each period on its opening balance first",
            "balloon amount: 0 (default)",
        ] {
            assert!(all.contains(text), "missing '{text}' in {all}");
        }
        assert!(ex.steps.iter().any(|s| s.label == "Periodic rate"));
    }

    fn schedule_input(
        kind: AmortisationType,
        i: &str,
        n: u32,
        grace: Option<u32>,
        balloon_amount: Option<Decimal>,
        rounding: Option<ScheduleRounding>,
    ) -> AmortisationScheduleInput {
        AmortisationScheduleInput {
            principal: d("150000"),
            rate: None,
            compounding: None,
            payment_frequency: None,
            periodic_rate: Some(d(i)),
            number_of_instalments: n,
            timing: AnnuityTiming::Ordinary,
            amortisation_type: kind,
            principal_grace_periods: grace,
            balloon_amount,
            // Amendment B: a rounding is the contractual regime, with `constant_amount` where
            // versions 4 and 5 applied it by default; no rounding is the analytical regime.
            regime: Some(if rounding.is_some() {
                Regime::Contractual
            } else {
                Regime::Analytical
            }),
            rounding: rounding.map(|r| ScheduleRounding {
                applies_to: r.applies_to.or(Some(RoundingAppliesTo::ConstantAmount)),
                ..r
            }),
        }
    }

    /// AC14, AC9, AC8 on a grid of schedules: principal portions add up to the principal,
    /// instalments to interest plus principal, balances never rise after the grace period,
    /// the final balance is zero, interest is never rounded, the regular amount is kept, the
    /// payment time is k, and without rounding the present value of the instalments is the
    /// principal and the final adjustment vanishes.
    #[test]
    fn schedule_properties_hold_on_a_grid() {
        // Relative to the principal (AC14 within 1e-18 relative).
        let tol = d("1e-18") * d("150000");
        let roundings = [
            None,
            Some(ScheduleRounding {
                decimal_places: 2,
                mode: Some(RoundingMode::HalfUp),
                applies_to: None,
            }),
            Some(ScheduleRounding {
                decimal_places: 0,
                mode: Some(RoundingMode::HalfEven),
                applies_to: None,
            }),
        ];
        let (mut checked_exact, mut checked_rounded) = (0, 0);
        for kind in [
            AmortisationType::French,
            AmortisationType::FixedAmortisationSchedule,
            AmortisationType::Bullet,
        ] {
            for i in ["0", "0.004", "0.0125", "-0.001", "0.05"] {
                for n in [1u32, 2, 12, 37, 360, 1200] {
                    for grace in [None, Some(2)] {
                        for balloon_amount in [None, Some(d("30000"))] {
                            for rounding in roundings {
                                let bullet = kind == AmortisationType::Bullet;
                                if bullet && (grace.is_some() || balloon_amount.is_some()) {
                                    continue;
                                }
                                if grace.unwrap_or_default() >= n {
                                    continue;
                                }
                                let input =
                                    schedule_input(kind, i, n, grace, balloon_amount, rounding);
                                let (out, _) = match amortisation_schedule(&input) {
                                    Err(e)
                                        if matches!(
                                            e.kind(),
                                            FairmarkError::RoundingTooCoarse(_)
                                        ) =>
                                    {
                                        continue
                                    }
                                    other => other.unwrap(),
                                };
                                let rate = out.periodic_rate;
                                let label = format!("{kind:?} i={i} n={n} g={grace:?} b={balloon_amount:?} r={rounding:?}");
                                assert_eq!(out.rows.len(), n as usize, "{label}");
                                let p = input.principal;
                                // AC14: the principal portions add up to the principal to
                                // the last of the 28 significant digits.
                                assert!(
                                    (out.totals.principal - p).abs() <= d("1e-26") * p,
                                    "{label}: {}",
                                    out.totals.principal
                                );
                                assert!(
                                    (out.totals.instalments
                                        - out.totals.interest
                                        - out.totals.principal)
                                        .abs()
                                        < tol,
                                    "{label}"
                                );
                                let g = grace.unwrap_or_default();
                                let mut opening = p;
                                let mut pv = Decimal::ZERO;
                                for (k, row) in out.rows.iter().enumerate() {
                                    let k = k as u32 + 1;
                                    assert_eq!((row.period, row.time), (k, k), "{label}");
                                    // Analytical (no rounding): the interest on the scale,
                                    // rounded once; constant_amount: not rounded.
                                    let exact = rate * opening;
                                    let want = match out.scale {
                                        Some(s) => exact.round_dp_with_strategy(
                                            s,
                                            rust_decimal::RoundingStrategy::MidpointNearestEven,
                                        ),
                                        None => exact,
                                    };
                                    assert_eq!(row.interest_portion, want, "{label}");
                                    // AC14: row identities to the last of the 28 significant
                                    // digits (a few units of 1e-27 relative to the principal).
                                    let ulp = d("1e-26") * p;
                                    assert!(
                                        (row.instalment
                                            - row.interest_portion
                                            - row.principal_portion)
                                            .abs()
                                            <= ulp,
                                        "{label}: row {k}"
                                    );
                                    assert!(
                                        (opening - row.principal_portion - row.outstanding_balance)
                                            .abs()
                                            <= ulp,
                                        "{label}: row {k}"
                                    );
                                    if k > g {
                                        assert!(row.outstanding_balance <= opening, "{label}");
                                    }
                                    if k < n && k > g {
                                        match (kind, rounding) {
                                            (AmortisationType::French, Some(r)) => {
                                                assert_eq!(
                                                    row.instalment.round_dp(r.decimal_places),
                                                    row.instalment,
                                                    "{label}"
                                                );
                                                assert_eq!(
                                                    row.instalment, out.rows[g as usize].instalment,
                                                    "{label}"
                                                );
                                            }
                                            (AmortisationType::FixedAmortisationSchedule, _) => {
                                                assert_eq!(
                                                    row.principal_portion,
                                                    out.rows[g as usize].principal_portion,
                                                    "{label}"
                                                );
                                            }
                                            _ => {}
                                        }
                                    }
                                    pv += row.instalment
                                        * tvm::discount_factor(rate, Decimal::from(k)).unwrap();
                                    opening = row.outstanding_balance;
                                }
                                assert!(opening.is_zero(), "{label}: final balance {opening}");
                                if rounding.is_none() {
                                    assert!((pv - p).abs() < tol, "{label}: pv {pv}");
                                    // AC9 restated for the analytical regime (Amendment B,
                                    // Migration impact): the adjustment is a multiple of
                                    // u = 10^-s and at most u × Σ_(m < n − g) (1 + i)^m for
                                    // i ≥ 0, plus one u for the rounding of the instalment.
                                    let s = out.scale.expect("the analytical scale");
                                    let u = Decimal::new(1, s);
                                    if rate >= Decimal::ZERO {
                                        let mut bound = u;
                                        let mut power = Decimal::ONE;
                                        for _ in 0..(n - g) {
                                            bound += u * power;
                                            power *= Decimal::ONE + rate;
                                        }
                                        assert!(
                                            out.final_adjustment.abs() <= bound,
                                            "{label}: {}",
                                            out.final_adjustment
                                        );
                                    }
                                }
                                if rounding.is_some() {
                                    checked_rounded += 1;
                                } else {
                                    checked_exact += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(
            checked_exact >= 200,
            "only {checked_exact} unrounded schedules checked"
        );
        assert!(
            checked_rounded >= 400,
            "only {checked_rounded} rounded schedules checked"
        );
    }

    /// AC12a: the same loan in form (a) and form (b) gives the same rows.
    #[test]
    fn schedule_rate_forms_agree() {
        let b = schedule_input(AmortisationType::French, "0.005", 48, Some(3), None, None);
        let a = AmortisationScheduleInput {
            rate: Some(d("0.06")),
            compounding: Some(Compounding::Monthly),
            payment_frequency: Some(PaymentFrequency::Monthly),
            periodic_rate: None,
            ..b.clone()
        };
        let (x, _) = amortisation_schedule(&a).unwrap();
        let (y, _) = amortisation_schedule(&b).unwrap();
        assert_eq!(x.periodic_rate, y.periodic_rate);
        assert_eq!(x.final_adjustment, y.final_adjustment);
        for (r, q) in x.rows.iter().zip(&y.rows) {
            assert_eq!(
                (
                    r.instalment,
                    r.interest_portion,
                    r.principal_portion,
                    r.outstanding_balance
                ),
                (
                    q.instalment,
                    q.interest_portion,
                    q.principal_portion,
                    q.outstanding_balance
                )
            );
        }
    }

    /// AC13, R22: the explain of a schedule has the same steps whatever the number of periods,
    /// and states the recurrence once, the first period, the final adjustment and the totals.
    #[test]
    fn schedule_explain_is_bounded() {
        for kind in [
            AmortisationType::French,
            AmortisationType::FixedAmortisationSchedule,
        ] {
            let (_, short) =
                amortisation_schedule(&schedule_input(kind, "0.004", 12, Some(1), None, None))
                    .unwrap();
            let (_, long) =
                amortisation_schedule(&schedule_input(kind, "0.004", 10000, Some(1), None, None))
                    .unwrap();
            assert_eq!(short.steps.len(), long.steps.len(), "{kind:?}");
            assert!(long.steps.len() < 40, "{kind:?}: {}", long.steps.len());
            let labels: Vec<&str> = long.steps.iter().map(|s| s.label.as_str()).collect();
            for wanted in [
                "Recurrence of every period k (value: the periodic rate i; the rows carry the numbers)",
                "Period 1: interest portion",
                "Period 2: principal portion",
                "Final adjustment",
                "Total instalments",
                "Total interest",
                "Total principal",
            ] {
                assert!(labels.contains(&wanted), "{kind:?}: missing {wanted}");
            }
        }
    }

    /// R46 (Amendment B; R2 and AC8 restated): payments in advance are accepted, instalment
    /// k at time k − 1, the first one carrying no interest.
    #[test]
    fn schedule_accepts_payments_in_advance() {
        let mut input = schedule_input(AmortisationType::French, "0.01", 12, None, None, None);
        input.timing = AnnuityTiming::Due;
        let (out, _) = amortisation_schedule(&input).unwrap();
        assert_eq!(out.rows.len(), 12);
        assert_eq!((out.rows[0].time, out.rows[11].time), (0, 11));
        assert!(out.rows[0].interest_portion.is_zero());
        assert!(out.rows[11].outstanding_balance.is_zero());
    }

    /// B1 (audit 2026-11-08), restated for version 5 (R45): small rates of either sign give back
    /// the number of instalments of the instalment computed for it by the round trip, never an
    /// internal error or a false limit error.
    #[test]
    fn small_rates_give_back_their_number_of_instalments() {
        for i in [
            "-0.000000005",
            "-0.000000001",
            "-0.0000000003",
            "-0.00000000001",
            "0.00000000001",
            "0.000000001",
        ] {
            for n in [1200u32, 5000, 10000] {
                for timing in [AnnuityTiming::Ordinary, AnnuityTiming::Due] {
                    let mut input = loan(n, timing);
                    input.rate = None;
                    input.compounding = None;
                    input.payment_frequency = None;
                    input.periodic_rate = Some(d(i));
                    let (a, _) = instalment(&input).unwrap();
                    let result = number_of_instalments(&NumberOfInstalmentsInput {
                        principal: input.principal,
                        rate: None,
                        compounding: None,
                        payment_frequency: None,
                        periodic_rate: Some(d(i)),
                        instalment: a.instalment,
                        timing,
                        rounding: None,
                        regime: Some(Regime::Analytical),
                    });
                    // R45 (Migration impact): an instalment rounded down over 10000 periods
                    // needs N0 = 10001, beyond the limit: FM-E001, naming the 10000 instalments
                    // of the contractual reading.
                    let (out, ex) = match result {
                        Err(e) if n == MAX_PERIODS && e.code() == "FM-E001" => {
                            let message = e.to_string();
                            assert!(
                                message.contains(
                                    "with the final adjustment the contract has 10000 instalments"
                                ),
                                "{i} {timing:?}: {message}"
                            );
                            continue;
                        }
                        other => other.unwrap_or_else(|e| panic!("{i} {n} {timing:?}: {e}")),
                    };
                    assert!((out.exact_number_of_periods - Decimal::from(n)).abs() < d("1e-15"));
                    let label = format!("{i} {n} {timing:?}");
                    let tolerance = d("1e-18") * input.principal;
                    assert_round_trip(&out, &ex, n, a.instalment, tolerance, &label);
                }
            }
        }
    }
}
