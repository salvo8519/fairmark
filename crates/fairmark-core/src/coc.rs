//! Cost of capital: CAPM with explicit premia, beta unlevering and relevering, peer betas,
//! cost of debt and WACC (SPEC-0003).
//!
//! All rates are annual effective rates, decimal fractions (`0.05` = 5%). Every formula here
//! is rational (additions, multiplications, divisions), so results are exact up to the
//! 28-digit decimal precision.

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::{FairmarkError, Found, Reason, Result};
use crate::explain::{DefaultApplied, Explain};
use crate::input_checks::{check_fraction_below_one, check_not_empty};
use crate::method::Method;
use crate::num::{div, mul, once, operand, quotient, sub, text, total};
use crate::wide::{Exact, ROUNDING_CONVENTION};

const ANNUAL: &str = "all rates are annual effective rates (decimal fractions)";

/// Default beta of debt: 0, debt free of systematic risk (SPEC-0003).
const DEFAULT_DEBT_BETA: Decimal = Decimal::ZERO;
/// Default country risk, size and specific risk premia: 0, no premium (SPEC-0003).
const DEFAULT_PREMIUM: Decimal = Decimal::ZERO;
/// Default exposure to the country risk (lambda): 1, the full premium (SPEC-0003).
const DEFAULT_COUNTRY_EXPOSURE: Decimal = Decimal::ONE;
/// Why the debt beta defaults to 0.
const DEBT_BETA_REASON: &str =
    "risk-free debt: the debt bears no systematic risk, the common practice of the Hamada and \
     Harris-Pringle relations";

/// The documented default of the debt beta at `pointer`, when it is not given (issue #604).
fn debt_beta_default(given: &Option<Decimal>, pointer: &str) -> Option<DefaultApplied> {
    DefaultApplied::decimal_when_absent(given, pointer, DEFAULT_DEBT_BETA, DEBT_BETA_REASON)
}

/// The JSON pointer of a field named as in the messages: `peers[0].tax_rate` is
/// `/peers/0/tax_rate`.
fn pointer(field: &str) -> String {
    format!("/{}", field.replace("].", "/").replace(['[', '.'], "/"))
}

fn check_leverage(de: Decimal, field: &str) -> Result<()> {
    if de < Decimal::ZERO {
        return Err(FairmarkError::invalid(format!(
            "{field} cannot be negative (got {de})",
            de = text(de)
        ))
        .at(pointer(field), Reason::Sign)
        .expected(["zero or more"]));
    }
    Ok(())
}

// ---------------------------------------------------------------- declarations

/// The basis on which the debt and the equity behind a ratio are measured (SPEC-0003 R11). A
/// required declaration (ADR 0014, maintainer decision of 2026-12-29): it changes no number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RatioBasis {
    /// Market values of debt and equity, as the sources of the methodology recommend.
    MarketValue,
    /// Book values of debt and equity, given only under a convention that prescribes them:
    /// requires the justification and raises warning FM-W023.
    BookValue,
}

impl RatioBasis {
    const fn name(self) -> &'static str {
        match self {
            Self::MarketValue => "market_value",
            Self::BookValue => "book_value",
        }
    }
}

/// The capital structure that a ratio describes (SPEC-0003 R11). A required declaration: it
/// changes no number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CapitalStructureReference {
    /// The company's structure at the valuation date.
    Current,
    /// The structure the company is expected to keep over the forecast, from its financing
    /// policy or the analyst's estimate.
    Target,
    /// The structure typical of comparable companies.
    Industry,
    /// The structure a specific buyer plans after the transaction.
    PlannedByBuyer,
    /// The structure implied by the values of debt and equity that the valuation itself
    /// produces.
    ImpliedByValuation,
    /// A structure fixed by law, regulation, contract or the terms of the engagement: requires
    /// `prescribed_reference`.
    Prescribed,
}

impl CapitalStructureReference {
    const fn name(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Target => "target",
            Self::Industry => "industry",
            Self::PlannedByBuyer => "planned_by_buyer",
            Self::ImpliedByValuation => "implied_by_valuation",
            Self::Prescribed => "prescribed",
        }
    }
}

/// The definition of the debt behind a ratio, the same as the debt subtracted in the bridge to
/// equity (SPEC-0003 R11, decision Q5). A required declaration: it changes no number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DebtDefinition {
    /// Financial debt before subtracting cash and cash equivalents.
    Gross,
    /// Financial debt less cash and cash equivalents.
    Net,
}

impl DebtDefinition {
    const fn name(self) -> &'static str {
        match self {
            Self::Gross => "gross",
            Self::Net => "net",
        }
    }
}

/// The fix of a companion field that the declaration made does not use (R12, R13).
const REMOVE_OR_CHANGE: &str = "remove the field, or change the declaration";

/// A text given and not blank, trimmed; `None` when absent, empty or only white space.
fn given_text(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|t| !t.is_empty())
}

/// The [`Declarations`] of an input type, from the names of its basis field and of the
/// justification of that field: the name of the basis field is written once, as the field.
macro_rules! declaration_set {
    ($input:expr, $prefix:literal, $basis:ident, $justification:ident) => {
        Declarations {
            prefix: $prefix,
            basis_field: stringify!($basis),
            basis: $input.$basis,
            justification: $input.$justification.as_deref(),
            reference: $input.capital_structure_reference,
            prescribed_reference: $input.prescribed_reference.as_deref(),
            debt: $input.debt_definition,
        }
    };
}

/// The declaration set of one ratio (SPEC-0003 R11 to R14), read from the input of a method:
/// one definition of the checks and the conventions for the four methods that take one. The
/// declarations are read only here, never by the arithmetic, so they change no number (R14).
struct Declarations<'a> {
    /// The pointer prefix of the set: empty at the input root, `/relever` in
    /// `coc.cost_of_equity`.
    prefix: &'static str,
    /// The name of the basis field: `weight_basis` or `debt_to_equity_basis` (decision Q10).
    basis_field: &'static str,
    basis: RatioBasis,
    justification: Option<&'a str>,
    reference: CapitalStructureReference,
    prescribed_reference: Option<&'a str>,
    debt: DebtDefinition,
}

impl Declarations<'_> {
    fn pointer(&self, field: &str) -> String {
        format!("{}/{field}", self.prefix)
    }

    fn justification_field(&self) -> String {
        format!("{}_justification", self.basis_field)
    }

    /// Every error of the set (R12, R13), recorded in `found` (ADR 0014 G5).
    fn check(&self, found: &mut Found) {
        let (basis, field) = (self.pointer(self.basis_field), self.justification_field());
        let justification = self.pointer(&field);
        match (self.basis, self.justification) {
            (RatioBasis::BookValue, j) if given_text(j).is_none() => found.push(
                FairmarkError::invalid(format!(
                    "`{}` `book_value` requires `{field}`, the convention that prescribes \
                     book values",
                    self.basis_field
                ))
                .at(justification.clone(), Reason::Missing)
                .between([justification, basis])
                .fix(format!(
                    "write `{field}`, the convention that prescribes book values, or give the \
                     ratios at market values and declare `market_value`"
                )),
            ),
            (RatioBasis::MarketValue, Some(_)) => found.push(
                FairmarkError::invalid(format!(
                    "`{field}` is used only with `{}` `book_value`",
                    self.basis_field
                ))
                .at(justification.clone(), Reason::Requires)
                .between([justification, basis])
                .fix(REMOVE_OR_CHANGE),
            ),
            _ => {}
        }
        let reference = self.pointer("capital_structure_reference");
        let prescribed = self.pointer("prescribed_reference");
        match (self.reference, self.prescribed_reference) {
            (CapitalStructureReference::Prescribed, r) if given_text(r).is_none() => found.push(
                FairmarkError::invalid(
                    "`capital_structure_reference` `prescribed` requires `prescribed_reference`",
                )
                .at(prescribed.clone(), Reason::Missing)
                .between([prescribed, reference])
                .fix(
                    "write `prescribed_reference`: the law, regulation, contract clause or \
                     engagement term that fixes the capital structure",
                ),
            ),
            (r, Some(_)) if r != CapitalStructureReference::Prescribed => found.push(
                FairmarkError::invalid(
                    "`prescribed_reference` is used only with `capital_structure_reference` \
                     `prescribed`",
                )
                .at(prescribed.clone(), Reason::Requires)
                .between([prescribed, reference])
                .fix(REMOVE_OR_CHANGE),
            ),
            _ => {}
        }
    }

    /// The echo of every declaration in the conventions (R14) and, with `book_value`, warning
    /// FM-W023 at the basis field (R19). Called after [`Declarations::check`] passed.
    fn write(&self, ex: &mut Explain) {
        // `relever: ` for the set at `/relever`: the echo names the object that holds it.
        let lead = match self.prefix.trim_start_matches('/') {
            "" => String::new(),
            holder => format!("{holder}: "),
        };
        let mut basis = format!(
            "{lead}{}: {}, declared (changes no number)",
            self.basis_field,
            self.basis.name()
        );
        if let Some(j) = given_text(self.justification) {
            basis.push_str(&format!("; justification: {j}"));
        }
        ex.convention(basis);
        let mut reference = format!(
            "{lead}capital structure reference: {}, declared (changes no number)",
            self.reference.name()
        );
        if let Some(r) = given_text(self.prescribed_reference) {
            reference.push_str(&format!("; prescribed by: {r}"));
        }
        ex.convention(reference);
        ex.convention(format!(
            "{lead}debt definition: {}, declared (changes no number)",
            self.debt.name()
        ));
        if self.basis == RatioBasis::BookValue {
            ex.warn(
                crate::diagnostics::WarningCode::BookValueCapitalStructure,
                Some(self.pointer(self.basis_field)),
                format!(
                    "`{}` is `book_value`: the sources of the methodology recommend the weights \
                     and the D/E at market values, so the result rests on the convention that \
                     the justification states",
                    self.basis_field
                ),
            );
        }
    }
}

// ---------------------------------------------------------------- beta

/// Formula linking levered and unlevered beta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BetaFormula {
    /// Hamada: β_L = β_U + (β_U − β_D)(1 − t) D/E (debt at a fixed amount, tax shield at the
    /// cost of debt).
    Hamada,
    /// Harris-Pringle: β_L = β_U + (β_U − β_D) D/E (debt rebalanced to a target ratio).
    HarrisPringle,
}

impl BetaFormula {
    fn label(self) -> &'static str {
        match self {
            Self::Hamada => "Hamada: β_L = β_U + (β_U − β_D)(1 − t) D/E",
            Self::HarrisPringle => "Harris-Pringle: β_L = β_U + (β_U − β_D) D/E",
        }
    }

    /// Leverage multiplier: (1 − t) D/E for Hamada, D/E for Harris-Pringle, computed exactly
    /// and rounded once.
    fn leverage(self, de: Decimal, t: Decimal) -> Result<Decimal> {
        match self {
            Self::Hamada => once(
                &Exact::one().sub(&Exact::of(t)).mul(&Exact::of(de)),
                "the leverage factor",
            ),
            Self::HarrisPringle => Ok(de),
        }
    }

    /// β_L from β_U: β_U + (β_U − β_D) × k, computed exactly from the leverage factor k as its
    /// step shows it and rounded once (ADR 0019 decision 8).
    pub fn relever(self, bu: Decimal, de: Decimal, t: Decimal, bd: Decimal) -> Result<Decimal> {
        let (bu, k) = (Exact::of(bu), Exact::of(self.leverage(de, t)?));
        once(&bu.add(&bu.sub(&Exact::of(bd)).mul(&k)), "the levered beta")
    }

    /// β_U from β_L (inverse of [`BetaFormula::relever`]): (β_L + β_D × k) / (1 + k), computed
    /// exactly from the leverage factor k as its step shows it and rounded once.
    pub fn unlever(self, bl: Decimal, de: Decimal, t: Decimal, bd: Decimal) -> Result<Decimal> {
        let k = Exact::of(self.leverage(de, t)?);
        quotient(
            &Exact::of(bl).add(&Exact::of(bd).mul(&k)),
            &Exact::one().add(&k),
            "the unlevered beta",
        )
    }
}

/// The relevering or unlevering calculation written out with the numbers substituted.
fn beta_formula_text(
    formula: BetaFormula,
    direction: BetaDirection,
    b: Decimal,
    k: Decimal,
    bd: Decimal,
) -> String {
    let _ = formula;
    match direction {
        BetaDirection::Relever => format!(
            "{b} + ({b} − {bd}) × {k}",
            b = text(b),
            bd = operand(bd),
            k = operand(k)
        ),
        BetaDirection::Unlever => {
            format!(
                "({b} + {bd} × {k}) / (1 + {k})",
                b = text(b),
                bd = operand(bd),
                k = operand(k)
            )
        }
    }
}

/// Leverage factor written out: (1 − t) × D/E for Hamada, D/E for Harris-Pringle.
fn leverage_text(formula: BetaFormula, de: Decimal, t: Decimal) -> String {
    match formula {
        BetaFormula::Hamada => format!("(1 − {t}) × {de}", t = operand(t), de = operand(de)),
        BetaFormula::HarrisPringle => format!("{de} (tax rate not used)", de = text(de)),
    }
}

fn formula_conventions(ex: &mut Explain, formula: BetaFormula) {
    ex.convention(format!("formula: {}", formula.label()));
    if formula == BetaFormula::HarrisPringle {
        ex.convention("Harris-Pringle does not use the tax rate: the tax rates given are not used");
    }
}

/// Cost of equity by CAPM with additive premia: rf + β × ERP + CRP × λ + size + specific, the
/// exact sum of the five terms rounded once (the totals rule, `num::total`), β × ERP rounded
/// once first as the step "Market risk component" of `coc.cost_of_equity` shows it. A helper
/// of the Rust API, kept as public surface; `coc.cost_of_equity` computes its sum with it.
pub fn capm(
    rf: Decimal,
    beta: Decimal,
    erp: Decimal,
    crp_times_lambda: Decimal,
    size: Decimal,
    specific: Decimal,
) -> Result<Decimal> {
    total([rf, mul(beta, erp)?, crp_times_lambda, size, specific])
}

/// WACC from the cost of equity, pre-tax cost of debt, tax rate and debt weight D/V:
/// (1 − D/V) × ke + D/V × kd × (1 − t), computed exactly and rounded once, the value of
/// `coc.wacc` for the same inputs (SPEC-0003 R9). A helper of the Rust API, kept as public
/// surface: no method of the registry calls it.
pub fn wacc_rate(ke: Decimal, kd: Decimal, t: Decimal, debt_weight: Decimal) -> Result<Decimal> {
    once(
        &exact_wacc(ke, kd, t, &WeightsForm::DebtWeight(debt_weight))?,
        "the WACC",
    )
}

/// The exact after-tax cost of debt kd × (1 − t).
fn exact_after_tax(kd: Decimal, t: Decimal) -> Exact {
    Exact::of(kd).mul(&Exact::one().sub(&Exact::of(t)))
}

/// The exact WACC of SPEC-0003 R9, from the inputs and never from a rounded weight:
/// (ke + D/E × kd × (1 − t)) / (1 + D/E) with D/E given, (1 − w) × ke + w × kd × (1 − t) with
/// w = D/(D + E) given.
fn exact_wacc(ke: Decimal, kd: Decimal, t: Decimal, form: &WeightsForm) -> Result<Exact> {
    let (ke, after_tax) = (Exact::of(ke), exact_after_tax(kd, t));
    match *form {
        WeightsForm::DebtToEquity(de) => {
            let de = Exact::of(de);
            ke.add(&de.mul(&after_tax))
                .div(&Exact::one().add(&de))
                .ok_or(FairmarkError::Internal("1 + D/E is zero after the checks"))
        }
        WeightsForm::DebtWeight(w) => {
            let w = Exact::of(w);
            Ok(Exact::one().sub(&w).mul(&ke).add(&w.mul(&after_tax)))
        }
    }
}

/// Direction of a beta conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BetaDirection {
    /// The given beta is unlevered; return the levered beta.
    Relever,
    /// The given beta is levered; return the unlevered beta.
    Unlever,
}

/// Input of `coc.beta_relever`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BetaReleverInput {
    /// Beta to convert (unlevered for `relever`, levered for `unlever`), dimensionless.
    pub beta: Decimal,
    /// `relever` or `unlever`.
    pub direction: BetaDirection,
    /// Debt-to-equity ratio D/E, decimal (0.5 = debt equal to half of equity), not negative,
    /// measured as `debt_to_equity_basis` and `debt_definition` declare, for the structure that
    /// `capital_structure_reference` names.
    pub debt_to_equity: Decimal,
    /// Tax rate of the tax shield, decimal fraction from 0 to below 1.
    pub tax_rate: Decimal,
    /// `hamada` or `harris_pringle`.
    pub formula: BetaFormula,
    /// Beta of debt, dimensionless. Default: 0 (risk-free debt).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debt_beta: Option<Decimal>,
    /// The basis on which the debt and the equity of `debt_to_equity` are measured. A required
    /// declaration: it changes no number and is echoed in the conventions.
    pub debt_to_equity_basis: RatioBasis,
    /// The convention that prescribes book values, text: required with `book_value`, refused
    /// with `market_value`. Echoed in the conventions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debt_to_equity_basis_justification: Option<String>,
    /// The capital structure that `debt_to_equity` describes, in both directions. A required
    /// declaration: it changes no number.
    pub capital_structure_reference: CapitalStructureReference,
    /// The law, regulation, contract clause or engagement term that fixes the structure, text:
    /// required with `prescribed`, refused with any other reference. Echoed in the conventions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prescribed_reference: Option<String>,
    /// `gross` or `net` debt, the same definition as the debt subtracted in the bridge to
    /// equity. A required declaration: it changes no number.
    pub debt_definition: DebtDefinition,
}

impl BetaReleverInput {
    fn declarations(&self) -> Declarations<'_> {
        declaration_set!(
            self,
            "",
            debt_to_equity_basis,
            debt_to_equity_basis_justification
        )
    }
}

/// Output of `coc.beta_relever`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct BetaReleverOutput {
    /// The converted beta.
    pub beta: Decimal,
}

/// The debt beta used: a given one is echoed; one not given is the default, reported once by
/// the shared "default:" convention (issue #604).
fn debt_beta_convention(ex: &mut Explain, bd: Option<Decimal>) -> Decimal {
    match bd {
        Some(b) => {
            ex.convention(format!("debt beta {b} (given)", b = text(b)));
            b
        }
        None => DEFAULT_DEBT_BETA,
    }
}

/// Every input error of `beta_relever`, without computing (ADR 0014 G5).
fn check_beta_relever(input: &BetaReleverInput) -> Result<()> {
    // Every input error is reported (ADR 0014 G5), in the order of the checks.
    let mut found = Found::new();
    found.check(check_leverage(input.debt_to_equity, "debt_to_equity"));
    found.check(check_fraction_below_one(input.tax_rate, "/tax_rate"));
    input.declarations().check(&mut found);
    found.finish()
}

pub fn beta_relever(input: &BetaReleverInput) -> Result<(BetaReleverOutput, Explain)> {
    check_beta_relever(input)?;
    let headline = match input.direction {
        BetaDirection::Relever => "β_L = β_U + (β_U − β_D) × k",
        BetaDirection::Unlever => "β_U = (β_L + β_D × k) / (1 + k)",
    };
    let mut ex = Explain::new(&format!(
        "{headline}; k = (1 − t) D/E (Hamada) or D/E (Harris-Pringle)"
    ));
    input.declarations().write(&mut ex);
    formula_conventions(&mut ex, input.formula);
    ex.convention(crate::num::formulas_convention(match input.direction {
        BetaDirection::Relever => "the leverage factor and the levered beta",
        BetaDirection::Unlever => "the leverage factor and the unlevered beta",
    }));
    let bd = debt_beta_convention(&mut ex, input.debt_beta);
    let (de, t, b) = (input.debt_to_equity, input.tax_rate, input.beta);
    let k = input.formula.leverage(de, t)?;
    ex.step("Leverage factor k", leverage_text(input.formula, de, t), k);
    let (out, label) = match input.direction {
        BetaDirection::Relever => (input.formula.relever(b, de, t, bd)?, "Levered beta"),
        BetaDirection::Unlever => (input.formula.unlever(b, de, t, bd)?, "Unlevered beta"),
    };
    ex.step(
        label,
        beta_formula_text(input.formula, input.direction, b, k, bd),
        out,
    );
    Ok((BetaReleverOutput { beta: out }, ex))
}

// ---------------------------------------------------------------- peer betas

/// One comparable company. Its D/E is given as `debt_to_equity` or as the pair `debt` and
/// `equity`, exactly one of the two forms (SPEC-0003 R16).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Peer {
    /// Name of the comparable, used in the audit trail only.
    pub name: String,
    /// Observed levered beta, dimensionless.
    pub levered_beta: Decimal,
    /// Debt-to-equity ratio D/E of the comparable, decimal, not negative, measured as
    /// `debt_to_equity_basis` and `debt_definition` declare. Give either this or `debt` and
    /// `equity`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debt_to_equity: Option<Decimal>,
    /// Debt of the comparable, in currency units, zero or more, measured as
    /// `debt_to_equity_basis` and `debt_definition` declare; with `equity`, instead of
    /// `debt_to_equity`. The amounts of all comparables are in one currency and unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub debt: Option<Decimal>,
    /// Equity of the comparable, in currency units, greater than zero, measured as
    /// `debt_to_equity_basis` declares; with `debt`, instead of `debt_to_equity`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub equity: Option<Decimal>,
    /// Tax rate of the comparable, decimal fraction from 0 to below 1: required with
    /// `unlever_each_then_aggregate`, refused with `aggregate_then_unlever`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_rate: Option<Decimal>,
}

/// Statistic of the betas: of the unlevered betas with `unlever_each_then_aggregate`, of the
/// levered betas with `aggregate_then_unlever`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PeerStatistic {
    /// Arithmetic mean.
    Mean,
    /// Median (mean of the two central values for an even count).
    Median,
}

impl PeerStatistic {
    const fn name(self) -> &'static str {
        match self {
            Self::Mean => "mean",
            Self::Median => "median",
        }
    }
}

/// The order in which the betas of the comparables are unlevered and aggregated (SPEC-0003
/// R15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PeerProcedure {
    /// Each comparable is unlevered at its own D/E and tax rate, `statistic` selects the mean
    /// or the median of the unlevered betas, and that value is relevered at the target
    /// structure.
    UnleverEachThenAggregate,
    /// `statistic` selects the mean or the median of the levered betas, that value is
    /// unlevered at the sector D/E and `sector_tax_rate`, and the result is relevered at the
    /// target structure.
    AggregateThenUnlever,
}

/// The sector D/E of `aggregate_then_unlever` (SPEC-0003 R17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SectorDebtToEquityMeasure {
    /// The sum of the comparables' debt over the sum of their equity: every comparable gives
    /// `debt` and `equity`.
    Aggregate,
    /// The median of the comparables' D/E.
    Median,
}

/// Input of `coc.beta_peers`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BetaPeersInput {
    /// Comparable companies, at least one.
    pub peers: Vec<Peer>,
    /// `hamada` or `harris_pringle`, used to unlever and to relever.
    pub formula: BetaFormula,
    /// `mean` or `median`: of the unlevered betas with `unlever_each_then_aggregate`, of the
    /// levered betas with `aggregate_then_unlever`.
    pub statistic: PeerStatistic,
    /// The order of unlevering and aggregating: `unlever_each_then_aggregate` or
    /// `aggregate_then_unlever`. Required, no default: the two give different numbers.
    pub procedure: PeerProcedure,
    /// Tax rate to unlever the sector beta, decimal fraction from 0 to below 1: required with
    /// `aggregate_then_unlever`, refused with `unlever_each_then_aggregate`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sector_tax_rate: Option<Decimal>,
    /// The sector D/E, `aggregate` or `median`: required with `aggregate_then_unlever`, refused
    /// with `unlever_each_then_aggregate`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sector_debt_to_equity_measure: Option<SectorDebtToEquityMeasure>,
    /// Debt-to-equity ratio D/E of the company being valued, decimal, not negative, for the
    /// structure that `capital_structure_reference` names.
    pub target_debt_to_equity: Decimal,
    /// Tax rate of the company being valued, decimal fraction from 0 to below 1.
    pub target_tax_rate: Decimal,
    /// Beta of debt, dimensionless, for peers and target. Default: 0 (risk-free debt).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debt_beta: Option<Decimal>,
    /// The basis on which the debt and the equity of the comparables and of the target are
    /// measured (decision Q8: one field for both). A required declaration: it changes no
    /// number and is echoed in the conventions.
    pub debt_to_equity_basis: RatioBasis,
    /// The convention that prescribes book values, text: required with `book_value`, refused
    /// with `market_value`. Echoed in the conventions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debt_to_equity_basis_justification: Option<String>,
    /// The capital structure that `target_debt_to_equity` describes. A required declaration:
    /// it changes no number.
    pub capital_structure_reference: CapitalStructureReference,
    /// The law, regulation, contract clause or engagement term that fixes the structure, text:
    /// required with `prescribed`, refused with any other reference. Echoed in the conventions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prescribed_reference: Option<String>,
    /// `gross` or `net` debt, the same definition as the debt subtracted in the bridge to
    /// equity. A required declaration: it changes no number.
    pub debt_definition: DebtDefinition,
}

impl BetaPeersInput {
    fn declarations(&self) -> Declarations<'_> {
        declaration_set!(
            self,
            "",
            debt_to_equity_basis,
            debt_to_equity_basis_justification
        )
    }
}

/// Output of `coc.beta_peers`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct BetaPeersOutput {
    /// Unlevered beta of each peer, in input order; `null` with `aggregate_then_unlever`,
    /// which does not unlever each comparable.
    pub unlevered_betas: Option<Vec<Decimal>>,
    /// Arithmetic mean of the unlevered betas; `null` with `aggregate_then_unlever`.
    pub mean_unlevered_beta: Option<Decimal>,
    /// Median of the unlevered betas; `null` with `aggregate_then_unlever`.
    pub median_unlevered_beta: Option<Decimal>,
    /// Arithmetic mean of the levered betas of the comparables, in both procedures.
    pub mean_levered_beta: Decimal,
    /// Median of the levered betas of the comparables, in both procedures.
    pub median_levered_beta: Decimal,
    /// The sector D/E at which the selected levered beta is unlevered, decimal; `null` with
    /// `unlever_each_then_aggregate`.
    pub sector_debt_to_equity: Option<Decimal>,
    /// The unlevered beta selected: the statistic of the unlevered betas with
    /// `unlever_each_then_aggregate`, the statistic of the levered betas unlevered at the
    /// sector D/E with `aggregate_then_unlever`.
    pub selected_unlevered_beta: Decimal,
    /// Selected unlevered beta relevered to the target structure.
    pub relevered_beta: Decimal,
}

/// The D/E of a comparable in the form given (SPEC-0003 R16).
#[derive(Clone, Copy)]
enum PeerLeverage {
    /// `debt_to_equity`, given.
    Ratio(Decimal),
    /// `debt` and `equity`, whose quotient is the D/E.
    Amounts { debt: Decimal, equity: Decimal },
}

/// The inputs of `coc.beta_peers` its check resolves.
struct PeerTerms {
    /// The D/E of each comparable, in input order.
    leverage: Vec<PeerLeverage>,
    /// The tax rate of each comparable with `unlever_each_then_aggregate`.
    tax_rates: Vec<Decimal>,
    /// The sector tax rate and measure with `aggregate_then_unlever`.
    sector: Option<(Decimal, SectorDebtToEquityMeasure)>,
}

/// `FM-E001` `requires` (decision Q4): a field of the other procedure.
/// The field at a JSON pointer named as in the messages of this module, the inverse of
/// [`pointer`]: `/peers/0/tax_rate` is `peers[0].tax_rate`.
fn field_name(pointer: &str) -> String {
    let mut name = String::new();
    for token in pointer.trim_start_matches('/').split('/') {
        if token.bytes().all(|b| b.is_ascii_digit()) && !token.is_empty() {
            name.push_str(&format!("[{token}]"));
        } else {
            if !name.is_empty() {
                name.push('.');
            }
            name.push_str(token);
        }
    }
    name
}

fn other_procedure_error(pointer: &str, procedure: &str) -> FairmarkError {
    FairmarkError::invalid(format!(
        "`{field}` is not used by the procedure `{procedure}`",
        field = field_name(pointer)
    ))
    .at(pointer, Reason::Requires)
    .between([pointer, "/procedure"])
    .fix("remove the field, or change `procedure`")
}

/// `FM-E001` `missing`: a field the procedure chosen needs.
fn procedure_field_missing(pointer: &str, procedure: &str) -> FairmarkError {
    let field = field_name(pointer);
    FairmarkError::invalid(format!("the procedure `{procedure}` requires `{field}`"))
        .at(pointer, Reason::Missing)
        .between([pointer, "/procedure"])
        .fix(format!("give `{field}`, or change `procedure`"))
}

/// The form of the D/E of comparable `i` (R16), its errors recorded in `found`.
fn check_peer_leverage(
    found: &mut Found,
    i: usize,
    p: &Peer,
    aggregate: bool,
) -> Option<PeerLeverage> {
    let (de_at, debt_at, equity_at) = (
        format!("/peers/{i}/debt_to_equity"),
        format!("/peers/{i}/debt"),
        format!("/peers/{i}/equity"),
    );
    if let Some(de) = p.debt_to_equity {
        found.check(check_leverage(de, &format!("peers[{i}].debt_to_equity")));
    }
    if let Some(debt) = p.debt.filter(|d| *d < Decimal::ZERO) {
        found.push(
            FairmarkError::invalid(format!(
                "peers[{i}].debt cannot be negative (got {debt})",
                debt = text(debt)
            ))
            .at(debt_at.clone(), Reason::Sign)
            .expected(["zero or more"]),
        );
    }
    if let Some(equity) = p.equity.filter(|e| *e <= Decimal::ZERO) {
        found.push(
            FairmarkError::invalid(format!(
                "peers[{i}].equity must be greater than zero (got {equity})",
                equity = text(equity)
            ))
            .at(equity_at.clone(), Reason::Sign)
            .expected(["greater than zero"]),
        );
    }
    let form = "give either `debt_to_equity`, or both `debt` and `equity`";
    match (p.debt_to_equity, p.debt, p.equity) {
        (Some(de), None, None) => {
            if aggregate {
                found.push(
                    FairmarkError::invalid(format!(
                        "the sector D/E `aggregate` requires `debt` and `equity` of every \
                         comparable; peers[{i}] gives `debt_to_equity` only"
                    ))
                    .at(debt_at.clone(), Reason::Missing)
                    .between([
                        debt_at,
                        equity_at,
                        "/sector_debt_to_equity_measure".to_owned(),
                    ])
                    .reads([de_at, "/procedure".to_owned()])
                    .fix(
                        "give `debt` and `equity` of every comparable, or set \
                         `sector_debt_to_equity_measure` to `median`",
                    ),
                );
                return None;
            }
            Some(PeerLeverage::Ratio(de))
        }
        (None, Some(debt), Some(equity)) => Some(PeerLeverage::Amounts { debt, equity }),
        (Some(_), debt, equity) => {
            // The fields given are named; whether the error is raised, and which fields it
            // names, depends on all three (as the form error of `coc.cost_of_debt`).
            let mut fields = vec![de_at.clone()];
            if debt.is_some() {
                fields.push(debt_at.clone());
            }
            if equity.is_some() {
                fields.push(equity_at.clone());
            }
            found.push(
                FairmarkError::invalid(format!("peers[{i}]: {form}, not both"))
                    .at(de_at.clone(), Reason::Conflict)
                    .between(fields)
                    .reads([de_at, debt_at, equity_at]),
            );
            None
        }
        (None, None, None) => {
            found.push(
                FairmarkError::invalid(format!("peers[{i}]: {form}"))
                    .at(de_at.clone(), Reason::Missing)
                    .between([de_at, debt_at, equity_at]),
            );
            None
        }
        (None, debt, _) => {
            let (given, absent, absent_at) = if debt.is_none() {
                ("equity", "debt", debt_at.clone())
            } else {
                ("debt", "equity", equity_at.clone())
            };
            found.push(
                FairmarkError::invalid(format!(
                    "peers[{i}]: `{given}` is given without `{absent}`"
                ))
                .at(absent_at, Reason::Missing)
                .fix("give both `debt` and `equity`, or `debt_to_equity` instead")
                .between([debt_at, equity_at])
                .reads([de_at]),
            );
            None
        }
    }
}

/// Every input error of `beta_peers`, without computing (ADR 0014 G5): the terms of the
/// procedure, when nothing is refused.
fn check_beta_peers(input: &BetaPeersInput) -> Result<PeerTerms> {
    check_not_empty(input.peers.is_empty(), "/peers", "comparable")?;
    // Every input error is reported (ADR 0014 G5): the target, then each comparable, then the
    // fields of the procedure and the declarations.
    let mut found = Found::new();
    found.check(check_leverage(
        input.target_debt_to_equity,
        "target_debt_to_equity",
    ));
    found.check(check_fraction_below_one(
        input.target_tax_rate,
        "/target_tax_rate",
    ));
    let (each, procedure) = match input.procedure {
        PeerProcedure::UnleverEachThenAggregate => (true, "unlever_each_then_aggregate"),
        PeerProcedure::AggregateThenUnlever => (false, "aggregate_then_unlever"),
    };
    let aggregate =
        !each && input.sector_debt_to_equity_measure == Some(SectorDebtToEquityMeasure::Aggregate);
    let mut leverage = Vec::with_capacity(input.peers.len());
    let mut tax_rates = Vec::with_capacity(input.peers.len());
    for (i, p) in input.peers.iter().enumerate() {
        if let Some(l) = check_peer_leverage(&mut found, i, p, aggregate) {
            leverage.push(l);
        }
        let at = format!("/peers/{i}/tax_rate");
        match (each, p.tax_rate) {
            (true, Some(t)) => {
                if found.check(check_fraction_below_one(t, &at)) {
                    tax_rates.push(t);
                }
            }
            (true, None) => found.push(procedure_field_missing(&at, procedure)),
            (false, Some(_)) => found.push(other_procedure_error(&at, procedure)),
            (false, None) => {}
        }
    }
    let mut sector = None;
    if each {
        if input.sector_tax_rate.is_some() {
            found.push(other_procedure_error("/sector_tax_rate", procedure));
        }
        if input.sector_debt_to_equity_measure.is_some() {
            found.push(other_procedure_error(
                "/sector_debt_to_equity_measure",
                procedure,
            ));
        }
    } else {
        let t = match input.sector_tax_rate {
            Some(t) => found
                .check(check_fraction_below_one(t, "/sector_tax_rate"))
                .then_some(t),
            None => {
                found.push(procedure_field_missing("/sector_tax_rate", procedure));
                None
            }
        };
        let measure = input.sector_debt_to_equity_measure;
        if measure.is_none() {
            found.push(
                procedure_field_missing("/sector_debt_to_equity_measure", procedure)
                    .expected(["aggregate", "median"]),
            );
        }
        sector = t.zip(measure);
    }
    input.declarations().check(&mut found);
    found.finish()?;
    Ok(PeerTerms {
        leverage,
        tax_rates,
        sector,
    })
}

/// The sorted values listed in a step: `0.9, 1.2, 1.8`.
fn listed(sorted: &[Decimal]) -> String {
    sorted
        .iter()
        .map(|b| text(b).to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The sum and the mean of `values`, in sorted order so that neither depends on the order of
/// the comparables, each with its step: `Sum of <what>s`, `Mean <what>`.
fn mean_step(ex: &mut Explain, values: &[Decimal], what: &str) -> Result<Decimal> {
    let mut sorted = values.to_vec();
    sorted.sort();
    let sum = total(sorted.iter().copied())?;
    ex.step(
        format!("Sum of {what}s"),
        format!("Σ of [{}]", listed(&sorted)),
        sum,
    );
    let n = sorted.len();
    let mean = div(sum, Decimal::from(n))?;
    ex.step(
        format!("Mean {what}"),
        format!("{sum} / {n}", sum = text(sum)),
        mean,
    );
    Ok(mean)
}

/// The median of R10: the central value of the sorted values, or the mean of the two central
/// values rounded once; with its step `label`.
fn median_step(
    ex: &mut Explain,
    values: &[Decimal],
    label: &str,
    what: &'static str,
) -> Result<Decimal> {
    let mut sorted = values.to_vec();
    sorted.sort();
    let n = sorted.len();
    let (median, formula) = if n % 2 == 1 {
        (
            sorted[n / 2],
            format!("value {} of {n} sorted: [{}]", n / 2 + 1, listed(&sorted)),
        )
    } else {
        (
            quotient(
                &Exact::sum([sorted[n / 2 - 1], sorted[n / 2]]),
                &Exact::of(Decimal::TWO),
                what,
            )?,
            format!(
                "({} + {}) / 2, values {} and {} of {n} sorted",
                text(sorted[n / 2 - 1]),
                operand(sorted[n / 2]),
                n / 2,
                n / 2 + 1
            ),
        )
    };
    ex.step(label, formula, median);
    Ok(median)
}

/// The D/E of each comparable: as given, or debt / equity computed exactly and rounded once,
/// with the step `Debt-to-equity ratio, <name>` (R16).
fn peer_ratio(ex: &mut Explain, p: &Peer, leverage: PeerLeverage) -> Result<Decimal> {
    match leverage {
        PeerLeverage::Ratio(de) => Ok(de),
        PeerLeverage::Amounts { debt, equity } => {
            let de = quotient(
                &Exact::of(debt),
                &Exact::of(equity),
                "the debt-to-equity ratio of a comparable",
            )?;
            ex.step(
                format!("Debt-to-equity ratio, {}", p.name),
                format!(
                    "{debt} / {equity}",
                    debt = text(debt),
                    equity = operand(equity)
                ),
                de,
            );
            Ok(de)
        }
    }
}

const NOT_EACH: &str = "the procedure aggregate_then_unlever does not unlever each comparable";

pub fn beta_peers(input: &BetaPeersInput) -> Result<(BetaPeersOutput, Explain)> {
    // `check_beta_peers` refuses an empty list, every comparable out of range and every field
    // the procedure does not use or lacks first.
    let terms = check_beta_peers(input)?;
    let each = input.procedure == PeerProcedure::UnleverEachThenAggregate;
    let mut ex = Explain::new(if each {
        "β_U,i = (β_L,i + β_D × k_i) / (1 + k_i); statistic of β_U,i; β_L = β_U + (β_U − β_D) × k_target"
    } else {
        "β_U = (β_S + β_D × k_s) / (1 + k_s), β_S the statistic of β_L,i and k_s at the sector D/E; β_L = β_U + (β_U − β_D) × k_target"
    });
    input.declarations().write(&mut ex);
    ex.convention(if each {
        "procedure: unlever_each_then_aggregate (each comparable unlevered at its own D/E and \
         tax rate, then the statistic of the unlevered betas)"
    } else {
        "procedure: aggregate_then_unlever (the statistic of the levered betas, unlevered at the \
         sector D/E and the sector tax rate)"
    });
    formula_conventions(&mut ex, input.formula);
    // The D/E of a comparable is a formula only when it is given as amounts.
    let ratios = if terms
        .leverage
        .iter()
        .any(|l| matches!(l, PeerLeverage::Amounts { .. }))
    {
        "the debt-to-equity ratios, "
    } else {
        ""
    };
    ex.convention(crate::num::formulas_convention(&if each {
        format!(
            "{ratios}the leverage factors, the unlevered betas, the means, the medians and the \
             relevered beta"
        )
    } else {
        format!(
            "{ratios}the sector debt-to-equity ratio, the mean, the median, the leverage factors, \
             the unlevered beta and the relevered beta"
        )
    }));
    ex.convention(crate::num::totals_convention(if each {
        "the sum of the unlevered betas and the sum of the levered betas"
    } else {
        "the sum of the levered betas, the sum of debt and the sum of equity"
    }));
    let bd = debt_beta_convention(&mut ex, input.debt_beta);
    ex.convention("one debt beta applies to every comparable and to the target");
    let levered: Vec<Decimal> = input.peers.iter().map(|p| p.levered_beta).collect();
    let pick = |mean: Decimal, median: Decimal| match input.statistic {
        PeerStatistic::Mean => mean,
        PeerStatistic::Median => median,
    };
    let (unlevered, mean_unlevered, median_unlevered, sector_de, selected);
    // The statistics of the levered betas: computed before the unlevering in
    // `aggregate_then_unlever`, after the steps of version 3 in `unlever_each_then_aggregate`.
    let mut levered_statistics = None;
    if each {
        ex.convention(match input.statistic {
            PeerStatistic::Mean => "selected statistic: mean",
            PeerStatistic::Median => {
                "selected statistic: median (mean of the two central values for an even count)"
            }
        });
        let mut betas = Vec::with_capacity(input.peers.len());
        for ((p, leverage), t) in input
            .peers
            .iter()
            .zip(&terms.leverage)
            .zip(&terms.tax_rates)
        {
            let de = peer_ratio(&mut ex, p, *leverage)?;
            let k = input.formula.leverage(de, *t)?;
            ex.step(
                format!("Leverage factor, {}", p.name),
                leverage_text(input.formula, de, *t),
                k,
            );
            let bu = input.formula.unlever(p.levered_beta, de, *t, bd)?;
            ex.step(
                format!("Unlevered beta, {}", p.name),
                beta_formula_text(input.formula, BetaDirection::Unlever, p.levered_beta, k, bd),
                bu,
            );
            betas.push(bu);
        }
        let mean = mean_step(&mut ex, &betas, "unlevered beta")?;
        let median = median_step(
            &mut ex,
            &betas,
            "Median unlevered beta",
            "the median unlevered beta",
        )?;
        selected = pick(mean, median);
        (unlevered, mean_unlevered, median_unlevered) = (Some(betas), Some(mean), Some(median));
        sector_de = None;
        ex.not_computed([crate::diagnostics::NotComputed::not_applicable(
            "/value/sector_debt_to_equity",
            "the procedure unlever_each_then_aggregate does not unlever at a sector D/E",
        )]);
    } else {
        let (sector_t, measure) = terms.sector.ok_or(FairmarkError::Internal(
            "sector terms of beta_peers not checked",
        ))?;
        let mut ratios = Vec::with_capacity(input.peers.len());
        for (p, leverage) in input.peers.iter().zip(&terms.leverage) {
            ratios.push(peer_ratio(&mut ex, p, *leverage)?);
        }
        let de = match measure {
            SectorDebtToEquityMeasure::Aggregate => {
                ex.convention(
                    "sector D/E: aggregate (sum of debt / sum of equity) of the comparables",
                );
                let (mut debts, mut equities) = (Vec::new(), Vec::new());
                for leverage in &terms.leverage {
                    match *leverage {
                        PeerLeverage::Amounts { debt, equity } => {
                            debts.push(debt);
                            equities.push(equity);
                        }
                        PeerLeverage::Ratio(_) => {
                            return Err(FairmarkError::Internal(
                                "a comparable without amounts under the aggregate D/E",
                            ))
                        }
                    }
                }
                let sum_debt = total(debts.iter().copied())?;
                ex.step(
                    "Sum of debt",
                    format!("Σ of [{}]", listed(&debts)),
                    sum_debt,
                );
                let sum_equity = total(equities.iter().copied())?;
                ex.step(
                    "Sum of equity",
                    format!("Σ of [{}]", listed(&equities)),
                    sum_equity,
                );
                let de = quotient(
                    &Exact::of(sum_debt),
                    &Exact::of(sum_equity),
                    "the sector debt-to-equity ratio",
                )?;
                ex.step(
                    "Sector debt-to-equity ratio",
                    format!(
                        "{sum_debt} / {sum_equity}",
                        sum_debt = text(sum_debt),
                        sum_equity = operand(sum_equity)
                    ),
                    de,
                );
                de
            }
            SectorDebtToEquityMeasure::Median => {
                ex.convention("sector D/E: median of the D/E of the comparables");
                median_step(
                    &mut ex,
                    &ratios,
                    "Sector debt-to-equity ratio",
                    "the sector debt-to-equity ratio",
                )?
            }
        };
        ex.convention(format!(
            "selected statistic: {} of the levered betas",
            input.statistic.name()
        ));
        let mean = mean_step(&mut ex, &levered, "levered beta")?;
        let median = median_step(
            &mut ex,
            &levered,
            "Median levered beta",
            "the median levered beta",
        )?;
        levered_statistics = Some((mean, median));
        let beta_s = pick(mean, median);
        let k = input.formula.leverage(de, sector_t)?;
        ex.step(
            "Leverage factor, sector",
            leverage_text(input.formula, de, sector_t),
            k,
        );
        selected = input.formula.unlever(beta_s, de, sector_t, bd)?;
        ex.step(
            "Unlevered beta, sector",
            beta_formula_text(input.formula, BetaDirection::Unlever, beta_s, k, bd),
            selected,
        );
        (unlevered, mean_unlevered, median_unlevered) = (None, None, None);
        sector_de = Some(de);
        ex.not_computed(
            [
                "/value/unlevered_betas",
                "/value/mean_unlevered_beta",
                "/value/median_unlevered_beta",
            ]
            .map(|p| crate::diagnostics::NotComputed::not_applicable(p, NOT_EACH)),
        );
    }
    let (tde, tt) = (input.target_debt_to_equity, input.target_tax_rate);
    let k = input.formula.leverage(tde, tt)?;
    ex.step(
        "Leverage factor, target",
        leverage_text(input.formula, tde, tt),
        k,
    );
    let relevered = input.formula.relever(selected, tde, tt, bd)?;
    ex.step(
        "Relevered beta at the target structure",
        beta_formula_text(input.formula, BetaDirection::Relever, selected, k, bd),
        relevered,
    );
    // In `unlever_each_then_aggregate` the statistics of the levered betas, new in version 4,
    // come after the steps of version 3, which keep their order (R14).
    let (mean_l, median_l) = match levered_statistics {
        Some(statistics) => statistics,
        None => (
            mean_step(&mut ex, &levered, "levered beta")?,
            median_step(
                &mut ex,
                &levered,
                "Median levered beta",
                "the median levered beta",
            )?,
        ),
    };
    Ok((
        BetaPeersOutput {
            unlevered_betas: unlevered,
            mean_unlevered_beta: mean_unlevered,
            median_unlevered_beta: median_unlevered,
            mean_levered_beta: mean_l,
            median_levered_beta: median_l,
            sector_debt_to_equity: sector_de,
            selected_unlevered_beta: selected,
            relevered_beta: relevered,
        },
        ex,
    ))
}

// ---------------------------------------------------------------- cost of equity

/// Unlevered beta to relever inside `coc.cost_of_equity`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Relever {
    /// Unlevered (asset) beta, dimensionless.
    pub unlevered_beta: Decimal,
    /// Debt-to-equity ratio D/E to relever at, decimal, not negative, measured as
    /// `debt_to_equity_basis` and `debt_definition` declare, for the structure that
    /// `capital_structure_reference` names.
    pub debt_to_equity: Decimal,
    /// Tax rate of the tax shield, decimal fraction from 0 to below 1.
    pub tax_rate: Decimal,
    /// `hamada` or `harris_pringle`.
    pub formula: BetaFormula,
    /// Beta of debt, dimensionless. Default: 0 (risk-free debt).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debt_beta: Option<Decimal>,
    /// The basis on which the debt and the equity of `debt_to_equity` are measured. A required
    /// declaration: it changes no number and is echoed in the conventions.
    pub debt_to_equity_basis: RatioBasis,
    /// The convention that prescribes book values, text: required with `book_value`, refused
    /// with `market_value`. Echoed in the conventions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debt_to_equity_basis_justification: Option<String>,
    /// The capital structure that `debt_to_equity` describes. A required declaration: it
    /// changes no number.
    pub capital_structure_reference: CapitalStructureReference,
    /// The law, regulation, contract clause or engagement term that fixes the structure, text:
    /// required with `prescribed`, refused with any other reference. Echoed in the conventions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prescribed_reference: Option<String>,
    /// `gross` or `net` debt, the same definition as the debt subtracted in the bridge to
    /// equity. A required declaration: it changes no number.
    pub debt_definition: DebtDefinition,
}

impl Relever {
    fn declarations(&self) -> Declarations<'_> {
        declaration_set!(
            self,
            "/relever",
            debt_to_equity_basis,
            debt_to_equity_basis_justification
        )
    }
}

/// Input of `coc.cost_of_equity`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CostOfEquityInput {
    /// Risk-free rate, annual decimal fraction.
    pub risk_free_rate: Decimal,
    /// Equity risk premium of the market, annual decimal fraction.
    pub equity_risk_premium: Decimal,
    /// Levered beta, dimensionless. Give exactly one of `levered_beta` and `relever`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levered_beta: Option<Decimal>,
    /// Unlevered beta and target structure to relever. Give exactly one of `levered_beta` and
    /// `relever`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relever: Option<Relever>,
    /// Country risk premium, annual decimal fraction, not negative. Default: 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_risk_premium: Option<Decimal>,
    /// Exposure of the company to the country risk (lambda), dimensionless, not negative.
    /// Default: 1. Given only with a `country_risk_premium` other than zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_exposure: Option<Decimal>,
    /// Size premium, annual decimal fraction. Default: 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_premium: Option<Decimal>,
    /// Company-specific risk premium, annual decimal fraction. Default: 0. When not zero,
    /// `specific_risk_justification` is required.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub specific_risk_premium: Option<Decimal>,
    /// Written reason for the specific risk premium, echoed in the audit trail. Given only with
    /// a `specific_risk_premium` other than zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub specific_risk_justification: Option<String>,
}

/// Output of `coc.cost_of_equity`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct CostOfEquityOutput {
    /// Cost of equity, annual decimal fraction.
    pub cost_of_equity: Decimal,
    /// Levered beta used (given or relevered).
    pub levered_beta: Decimal,
}

/// The premium used: a given one is echoed; one not given is the default, reported once by the
/// shared "default:" convention (issue #604).
fn premium(ex: &mut Explain, value: Option<Decimal>, name: &str) -> Decimal {
    match value {
        Some(v) => {
            ex.convention(format!("{name} {v} (given)", v = text(v)));
            v
        }
        None => DEFAULT_PREMIUM,
    }
}

/// `FM-E001`: not exactly one of `levered_beta` and `relever`.
fn beta_form_error(levered_beta_given: bool) -> FairmarkError {
    FairmarkError::invalid("give exactly one of `levered_beta` and `relever`")
        .at(
            "/levered_beta",
            if levered_beta_given {
                Reason::Conflict
            } else {
                Reason::Missing
            },
        )
        .between(["/levered_beta", "/relever"])
}

fn country_risk_premium_error(crp: Decimal) -> FairmarkError {
    FairmarkError::invalid(format!(
        "country_risk_premium cannot be negative (got {crp})",
        crp = text(crp)
    ))
    .at("/country_risk_premium", Reason::Sign)
}

fn country_exposure_error(lambda: Decimal) -> FairmarkError {
    FairmarkError::invalid(format!(
        "country_exposure cannot be negative (got {lambda})",
        lambda = text(lambda)
    ))
    .at("/country_exposure", Reason::Sign)
}

/// `FM-E001` `requires` (SPEC-0003 R13a): a companion field given without the premium it
/// qualifies, absent or zero.
fn companion_error(field: &str, premium: &str, what: &str) -> FairmarkError {
    FairmarkError::invalid(format!(
        "`{field}` is used only with a `{premium}` other than zero"
    ))
    .at(format!("/{field}"), Reason::Requires)
    .between([format!("/{field}"), format!("/{premium}")])
    .fix(format!(
        "remove the field, or give a {what} other than zero"
    ))
}

fn justification_error() -> FairmarkError {
    FairmarkError::invalid("a non-zero specific_risk_premium requires specific_risk_justification")
        .at("/specific_risk_justification", Reason::Missing)
        .between(["/specific_risk_justification", "/specific_risk_premium"])
}

/// The beta of `coc.cost_of_equity` in the form given.
enum BetaSource<'a> {
    /// A levered beta, used as given.
    Levered(Decimal),
    /// An unlevered beta and the target structure to relever it.
    Relever(&'a Relever),
}

/// The inputs of `coc.cost_of_equity` its check resolves.
struct CostOfEquityTerms<'a> {
    /// The form of the beta.
    beta: BetaSource<'a>,
    /// The justification of the specific risk premium, trimmed; `None` when absent or blank,
    /// and given only with a premium other than zero.
    justification: Option<&'a str>,
}

/// Every input error of `coc.cost_of_equity`, without computing (ADR 0014 G5): the form of the
/// beta and the justification, when nothing is refused.
fn check_cost_of_equity(input: &CostOfEquityInput) -> Result<CostOfEquityTerms<'_>> {
    let mut found = Found::new();
    // The form first; then the terms of `relever`, when given, whatever the form.
    let beta = found.take(match (input.levered_beta, &input.relever) {
        (Some(b), None) => Ok(BetaSource::Levered(b)),
        (None, Some(r)) => Ok(BetaSource::Relever(r)),
        _ => Err(beta_form_error(input.levered_beta.is_some())),
    });
    if let Some(r) = &input.relever {
        found.check(check_leverage(r.debt_to_equity, "relever.debt_to_equity"));
        found.check(check_fraction_below_one(r.tax_rate, "/relever/tax_rate"));
        r.declarations().check(&mut found);
    }
    let crp = input.country_risk_premium.unwrap_or(DEFAULT_PREMIUM);
    if crp < Decimal::ZERO {
        found.push(country_risk_premium_error(crp));
    }
    let lambda = input.country_exposure.unwrap_or(DEFAULT_COUNTRY_EXPOSURE);
    if lambda < Decimal::ZERO {
        found.push(country_exposure_error(lambda));
    }
    // R13a: no input is accepted without effect.
    if input.country_exposure.is_some() && crp.is_zero() {
        found.push(companion_error(
            "country_exposure",
            "country_risk_premium",
            "country risk premium",
        ));
    }
    let specific = input.specific_risk_premium.unwrap_or(DEFAULT_PREMIUM);
    let justification = given_text(input.specific_risk_justification.as_deref());
    if !specific.is_zero() && justification.is_none() {
        found.push(justification_error());
    }
    if specific.is_zero() && input.specific_risk_justification.is_some() {
        found.push(companion_error(
            "specific_risk_justification",
            "specific_risk_premium",
            "specific risk premium",
        ));
    }
    found.finish()?;
    Ok(CostOfEquityTerms {
        beta: beta.ok_or(FairmarkError::Internal(
            "beta of the cost of equity not checked",
        ))?,
        justification,
    })
}

pub fn cost_of_equity(input: &CostOfEquityInput) -> Result<(CostOfEquityOutput, Explain)> {
    // `check_cost_of_equity` refuses every invalid input first (form of the beta, terms of
    // `relever`, signs of the country terms, justification), so the steps below only compute.
    let terms = check_cost_of_equity(input)?;
    let mut ex = Explain::new("ke = rf + β_L × ERP + CRP × λ + size premium + specific premium");
    ex.convention(ANNUAL);
    let beta = match terms.beta {
        BetaSource::Levered(b) => {
            ex.convention(format!("levered beta {b} (given)", b = text(b)));
            b
        }
        BetaSource::Relever(r) => {
            r.declarations().write(&mut ex);
            formula_conventions(&mut ex, r.formula);
            ex.convention(crate::num::formulas_convention(
                "the leverage factor and the levered beta",
            ));
            let bd = debt_beta_convention(&mut ex, r.debt_beta);
            let k = r.formula.leverage(r.debt_to_equity, r.tax_rate)?;
            ex.step(
                "Leverage factor k",
                leverage_text(r.formula, r.debt_to_equity, r.tax_rate),
                k,
            );
            let b = r
                .formula
                .relever(r.unlevered_beta, r.debt_to_equity, r.tax_rate, bd)?;
            ex.step(
                "Levered beta",
                beta_formula_text(r.formula, BetaDirection::Relever, r.unlevered_beta, k, bd),
                b,
            );
            b
        }
    };
    let crp = premium(&mut ex, input.country_risk_premium, "country risk premium");
    let lambda = match input.country_exposure {
        Some(l) => {
            ex.convention(format!(
                "country exposure (lambda) {l} (given)",
                l = text(l)
            ));
            l
        }
        // Not given: the default, reported once by the shared "default:" convention (#604).
        None => DEFAULT_COUNTRY_EXPOSURE,
    };
    let size = premium(&mut ex, input.size_premium, "size premium");
    let specific = premium(
        &mut ex,
        input.specific_risk_premium,
        "specific risk premium",
    );
    // A justification is given only with a premium other than zero (`check_cost_of_equity`,
    // SPEC-0003 R13a), and such a premium always has one.
    if let Some(j) = terms.justification {
        ex.convention(format!("specific risk premium justification: {j}"));
    }
    let rf = input.risk_free_rate;
    let erp = input.equity_risk_premium;
    let market = mul(beta, erp)?;
    ex.step(
        "Market risk component",
        format!("{beta} × {erp}", beta = text(beta), erp = operand(erp)),
        market,
    );
    let country = mul(crp, lambda)?;
    ex.step(
        "Country risk component",
        format!(
            "{crp} × {lambda}",
            crp = text(crp),
            lambda = operand(lambda)
        ),
        country,
    );
    ex.convention(crate::num::totals_convention("the cost of equity"));
    let ke = capm(rf, beta, erp, country, size, specific)?;
    ex.step(
        "Cost of equity",
        format!(
            "{rf} + {market} + {country} + {size} + {specific}",
            rf = text(rf),
            market = operand(market),
            country = operand(country),
            size = operand(size),
            specific = operand(specific)
        ),
        ke,
    );
    Ok((
        CostOfEquityOutput {
            cost_of_equity: ke,
            levered_beta: beta,
        },
        ex,
    ))
}

// ---------------------------------------------------------------- cost of debt

/// Input of `coc.cost_of_debt`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CostOfDebtInput {
    /// Pre-tax cost of debt, annual decimal fraction. Give either this, or `risk_free_rate`
    /// and `credit_spread`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_tax_cost_of_debt: Option<Decimal>,
    /// Risk-free rate, annual decimal fraction (with `credit_spread`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risk_free_rate: Option<Decimal>,
    /// Credit spread over the risk-free rate, annual decimal fraction (with `risk_free_rate`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit_spread: Option<Decimal>,
    /// Tax rate of the tax shield, decimal fraction from 0 to below 1.
    pub tax_rate: Decimal,
}

/// Output of `coc.cost_of_debt`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct CostOfDebtOutput {
    /// Pre-tax cost of debt, annual decimal fraction.
    pub pre_tax_cost_of_debt: Decimal,
    /// After-tax cost of debt kd × (1 − t), annual decimal fraction.
    pub after_tax_cost_of_debt: Decimal,
}

/// `FM-E001`: neither or both forms of the pre-tax cost of debt.
fn debt_form_error(input: &CostOfDebtInput) -> FairmarkError {
    FairmarkError::invalid(
        "give either `pre_tax_cost_of_debt`, or both `risk_free_rate` and `credit_spread`",
    )
    .at(
        "/pre_tax_cost_of_debt",
        if input.pre_tax_cost_of_debt.is_some() {
            Reason::Conflict
        } else {
            Reason::Missing
        },
    )
    .between(debt_form_fields(input))
    // Whether the error is raised depends on all three, named or not.
    .reads(["/pre_tax_cost_of_debt", "/risk_free_rate", "/credit_spread"])
}

/// The fields a debt form error names: every field of the two forms when the pre-tax cost of
/// debt is missing (any of them is to be given), only the fields given when they conflict.
fn debt_form_fields(input: &CostOfDebtInput) -> Vec<&'static str> {
    let mut fields = vec!["/pre_tax_cost_of_debt"];
    let missing = input.pre_tax_cost_of_debt.is_none();
    if missing || input.risk_free_rate.is_some() {
        fields.push("/risk_free_rate");
    }
    if missing || input.credit_spread.is_some() {
        fields.push("/credit_spread");
    }
    fields
}

/// The pre-tax cost of debt of `coc.cost_of_debt` in the form given.
enum DebtForm {
    /// The pre-tax cost of debt, given.
    Given(Decimal),
    /// The risk-free rate and the credit spread to add.
    Spread {
        risk_free_rate: Decimal,
        credit_spread: Decimal,
    },
}

/// Every input error of `cost_of_debt`, without computing (ADR 0014 G5): the form of the pre-tax
/// cost of debt, when nothing is refused.
fn check_cost_of_debt(input: &CostOfDebtInput) -> Result<DebtForm> {
    // Every input error is reported (ADR 0014 G5): the tax rate, then the form of the rate.
    let mut found = Found::new();
    found.check(check_fraction_below_one(input.tax_rate, "/tax_rate"));
    let form = found.take(
        match (
            input.pre_tax_cost_of_debt,
            input.risk_free_rate,
            input.credit_spread,
        ) {
            (Some(k), None, None) => Ok(DebtForm::Given(k)),
            (None, Some(risk_free_rate), Some(credit_spread)) => Ok(DebtForm::Spread {
                risk_free_rate,
                credit_spread,
            }),
            _ => Err(debt_form_error(input)),
        },
    );
    found.finish()?;
    form.ok_or(FairmarkError::Internal(
        "form of the cost of debt not checked",
    ))
}

pub fn cost_of_debt(input: &CostOfDebtInput) -> Result<(CostOfDebtOutput, Explain)> {
    let form = check_cost_of_debt(input)?;
    let mut ex = Explain::new("kd_after_tax = kd × (1 − t)");
    ex.convention(ANNUAL);
    let kd = match form {
        DebtForm::Given(k) => {
            ex.convention("pre-tax cost of debt given");
            k
        }
        DebtForm::Spread {
            risk_free_rate: rf,
            credit_spread: s,
        } => {
            ex.convention("pre-tax cost of debt = risk-free rate + credit spread");
            let k = crate::num::add(rf, s)?;
            ex.step(
                "Pre-tax cost of debt",
                format!("{rf} + {s}", rf = text(rf), s = text(s)),
                k,
            );
            k
        }
    };
    let t = input.tax_rate;
    ex.convention(format!("tax rate of the tax shield {t}", t = text(t)));
    let after = once(&exact_after_tax(kd, t), "the after-tax cost of debt")?;
    ex.step(
        "After-tax cost of debt",
        format!("{kd} × (1 − {t})", kd = text(kd), t = text(t)),
        after,
    );
    Ok((
        CostOfDebtOutput {
            pre_tax_cost_of_debt: kd,
            after_tax_cost_of_debt: after,
        },
        ex,
    ))
}

// ---------------------------------------------------------------- WACC

/// Input of `coc.wacc`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaccInput {
    /// Cost of equity, annual decimal fraction.
    pub cost_of_equity: Decimal,
    /// Pre-tax cost of debt, annual decimal fraction.
    pub pre_tax_cost_of_debt: Decimal,
    /// Tax rate of the tax shield, decimal fraction from 0 to below 1.
    pub tax_rate: Decimal,
    /// Debt-to-equity ratio D/E, decimal, not negative, measured as `weight_basis` and
    /// `debt_definition` declare, for the structure that `capital_structure_reference` names.
    /// Give exactly one of `debt_to_equity` and `debt_weight`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debt_to_equity: Option<Decimal>,
    /// Weight of debt D/(D + E), decimal fraction from 0 to below 1, measured as `weight_basis`
    /// and `debt_definition` declare, for the structure that `capital_structure_reference`
    /// names. Give exactly one of `debt_to_equity` and `debt_weight`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debt_weight: Option<Decimal>,
    /// The basis on which the debt and the equity behind the weights are measured. A required
    /// declaration: it changes no number and is echoed in the conventions.
    pub weight_basis: RatioBasis,
    /// The convention that prescribes book values, text: required with `book_value`, refused
    /// with `market_value`. Echoed in the conventions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_basis_justification: Option<String>,
    /// The capital structure that the weights describe. A required declaration: it changes no
    /// number.
    pub capital_structure_reference: CapitalStructureReference,
    /// The law, regulation, contract clause or engagement term that fixes the structure, text:
    /// required with `prescribed`, refused with any other reference. Echoed in the conventions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prescribed_reference: Option<String>,
    /// `gross` or `net` debt, the same definition as the debt subtracted in the bridge to
    /// equity. A required declaration: it changes no number.
    pub debt_definition: DebtDefinition,
}

impl WaccInput {
    fn declarations(&self) -> Declarations<'_> {
        declaration_set!(self, "", weight_basis, weight_basis_justification)
    }
}

/// Output of `coc.wacc`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct WaccOutput {
    /// Weighted average cost of capital, annual decimal fraction, computed exactly from the
    /// inputs and rounded once (not from the rounded `equity_weight` and `debt_weight`).
    pub wacc: Decimal,
    /// E / (D + E).
    pub equity_weight: Decimal,
    /// D / (D + E).
    pub debt_weight: Decimal,
    /// Target D/E, decimal: the `debt_to_equity` given, unchanged, or, when `debt_weight` w is
    /// given, the ratio it implies, w / (1 − w), rounded once. Compare it with the D/E used to
    /// relever the beta.
    pub debt_to_equity: Decimal,
    /// kd × (1 − t), annual decimal fraction, rounded once.
    pub after_tax_cost_of_debt: Decimal,
}

/// `FM-E001`: not exactly one of `debt_to_equity` and `debt_weight`.
fn weights_form_error(input: &WaccInput) -> FairmarkError {
    FairmarkError::invalid("give exactly one of `debt_to_equity` and `debt_weight`")
        .at(
            "/debt_to_equity",
            if input.debt_to_equity.is_some() {
                Reason::Conflict
            } else {
                Reason::Missing
            },
        )
        .between(["/debt_to_equity", "/debt_weight"])
}

/// The weights of `coc.wacc` in the form given.
enum WeightsForm {
    /// The debt-to-equity ratio D/E.
    DebtToEquity(Decimal),
    /// The weight of debt D/(D + E).
    DebtWeight(Decimal),
}

/// Every input error of `wacc`, without computing (ADR 0014 G5): the form of the target
/// weights, when nothing is refused.
fn check_wacc(input: &WaccInput) -> Result<WeightsForm> {
    // Every input error is reported (ADR 0014 G5): the tax rate, then the weights.
    let mut found = Found::new();
    found.check(check_fraction_below_one(input.tax_rate, "/tax_rate"));
    // The form first; then each weight given is checked on its own, whatever the other.
    let form = found.take(match (input.debt_to_equity, input.debt_weight) {
        (Some(de), None) => Ok(WeightsForm::DebtToEquity(de)),
        (None, Some(w)) => Ok(WeightsForm::DebtWeight(w)),
        _ => Err(weights_form_error(input)),
    });
    if let Some(de) = input.debt_to_equity {
        found.check(check_leverage(de, "debt_to_equity"));
    }
    if let Some(w) = input.debt_weight {
        found.check(check_fraction_below_one(w, "/debt_weight"));
    }
    input.declarations().check(&mut found);
    found.finish()?;
    form.ok_or(FairmarkError::Internal("weights of the WACC not checked"))
}

pub fn wacc(input: &WaccInput) -> Result<(WaccOutput, Explain)> {
    // `check_wacc` refuses every invalid input first (form of the weights, debt weight in
    // [0, 1), leverage not negative), so the arms below only compute; the one error they can
    // still raise, an equity weight rounded to zero, depends on the computation.
    let form = check_wacc(input)?;
    let (ke, kd, t) = (
        input.cost_of_equity,
        input.pre_tax_cost_of_debt,
        input.tax_rate,
    );
    let mut ex = Explain::new("WACC = E/V × ke + D/V × kd × (1 − t)");
    ex.convention(ANNUAL);
    input.declarations().write(&mut ex);
    ex.convention(format!("tax rate of the tax shield {}", text(t)));
    // The weights, the implied ratio and the WACC (SPEC-0003 R8, R9).
    let (we, wd, de, wacc_formula) = match form {
        WeightsForm::DebtToEquity(de) => {
            ex.convention(format!("weights from D/E {de}", de = text(de)));
            // R9: E/V = 1 / (1 + D/E), computed exactly and rounded once.
            let we = once(
                &Exact::one()
                    .div(&Exact::one().add(&Exact::of(de)))
                    .ok_or(FairmarkError::Internal("1 + D/E is zero after the checks"))?,
                "the equity weight",
            )?;
            if we.is_zero() {
                return Err(FairmarkError::invalid(format!(
                    "debt_to_equity {de} is too large: the equity weight rounds to zero",
                    de = text(de)
                ))
                .at("/debt_to_equity", Reason::Range));
            }
            ex.step(
                "Equity weight",
                format!("1 / (1 + {de})", de = text(de)),
                we,
            );
            // 1 − E/V is D/E / (1 + D/E) rounded once: the two exact weights sum to 1.
            let wd = sub(Decimal::ONE, we)?;
            ex.step("Debt weight", format!("1 − {we}", we = text(we)), wd);
            // R8: the ratio given is the ratio reported, never the quotient of the rounded
            // weights.
            ex.step("Debt-to-equity ratio", "given", de);
            let formula = format!(
                "(ke + D/E × kd × (1 − t)) / (1 + D/E) = ({ke} + {de} × {kd} × (1 − {t})) / (1 + {de})",
                ke = text(ke),
                de = text(de),
                kd = text(kd),
                t = text(t)
            );
            (we, wd, de, formula)
        }
        WeightsForm::DebtWeight(w) => {
            ex.convention(format!("weights from D/(D + E) {w}", w = text(w)));
            ex.step("Debt weight", "given", w);
            let we = sub(Decimal::ONE, w)?;
            ex.step("Equity weight", format!("1 − {w}", w = text(w)), we);
            let exact_w = Exact::of(w);
            let de = once(
                &exact_w
                    .div(&Exact::one().sub(&exact_w))
                    .ok_or(FairmarkError::Internal("debt weight 1 after the checks"))?,
                "the implied debt-to-equity ratio",
            )?;
            ex.step(
                "Implied debt-to-equity ratio",
                format!("{w} / (1 − {w})", w = text(w)),
                de,
            );
            let formula = format!(
                "(1 − D/V) × ke + D/V × kd × (1 − t) = (1 − {w}) × {ke} + {w} × {kd} × (1 − {t})",
                w = text(w),
                ke = text(ke),
                kd = text(kd),
                t = text(t)
            );
            (we, w, de, formula)
        }
    };
    ex.convention(ROUNDING_CONVENTION);
    let kd_after = once(&exact_after_tax(kd, t), "the after-tax cost of debt")?;
    ex.step(
        "After-tax cost of debt",
        format!("{kd} × (1 − {t})", kd = text(kd), t = text(t)),
        kd_after,
    );
    let w = once(&exact_wacc(ke, kd, t, &form)?, "the WACC")?;
    ex.step("WACC", wacc_formula, w);
    Ok((
        WaccOutput {
            wacc: w,
            equity_weight: we,
            debt_weight: wd,
            debt_to_equity: de,
            after_tax_cost_of_debt: kd_after,
        },
        ex,
    ))
}

// ---------------------------------------------------------------- method registrations

/// `coc.cost_of_equity`: see the methodology page.
pub struct CostOfEquity;

impl Method for CostOfEquity {
    const ID: &'static str = "coc.cost_of_equity";
    const TITLE: &'static str = "Cost of equity (CAPM with explicit premia)";
    const DESCRIPTION: &'static str =
        "Cost of equity from risk-free rate, levered or relevered beta and equity risk premium, \
        plus optional country, size and specific premia, each reported.";
    // Version 4 (SPEC-0003 R11 to R14, R13a, issue #577): the declarations of `relever`, and
    // no input accepted without effect.
    const VERSION: &'static str = "4";
    type Input = CostOfEquityInput;
    type Output = CostOfEquityOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check_cost_of_equity(input).map(|_| ())
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        cost_of_equity(input)
    }

    /// The premia, the country exposure and the debt beta of `relever` not given: reported,
    /// not written into the input (issue #604).
    fn apply_defaults(input: &mut Self::Input) -> Vec<DefaultApplied> {
        let premium = |given: &Option<Decimal>, pointer: &str, reason: &str| {
            DefaultApplied::decimal_when_absent(given, pointer, DEFAULT_PREMIUM, reason)
        };
        [
            input
                .relever
                .as_ref()
                .and_then(|r| debt_beta_default(&r.debt_beta, "/relever/debt_beta")),
            premium(
                &input.country_risk_premium,
                "/country_risk_premium",
                "no country risk premium: the company is exposed to no country risk beyond \
                 that of the market of the equity risk premium",
            ),
            DefaultApplied::decimal_when_absent(
                &input.country_exposure,
                "/country_exposure",
                DEFAULT_COUNTRY_EXPOSURE,
                "full exposure to the country risk premium (lambda 1), the plain CAPM addition",
            ),
            premium(
                &input.size_premium,
                "/size_premium",
                "no size premium: none is added unless the analyst gives one",
            ),
            premium(
                &input.specific_risk_premium,
                "/specific_risk_premium",
                "no company-specific risk premium: none is added unless the analyst gives one, \
                 with its justification",
            ),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

/// `coc.beta_relever`: see the methodology page.
pub struct BetaRelever;

impl Method for BetaRelever {
    const ID: &'static str = "coc.beta_relever";
    const TITLE: &'static str = "Beta unlevering and relevering";
    const DESCRIPTION: &'static str =
        "Converts an unlevered beta to a levered beta at a target D/E, or the reverse, with the \
        Hamada or Harris-Pringle formula and an optional debt beta.";
    // Version 4 (SPEC-0003 R11 to R14, issue #577): the declarations of the D/E.
    const VERSION: &'static str = "4";
    type Input = BetaReleverInput;
    type Output = BetaReleverOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check_beta_relever(input)
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        beta_relever(input)
    }

    /// The debt beta not given: reported, not written into the input (issue #604).
    fn apply_defaults(input: &mut Self::Input) -> Vec<DefaultApplied> {
        debt_beta_default(&input.debt_beta, "/debt_beta")
            .into_iter()
            .collect()
    }
}

/// `coc.beta_peers`: see the methodology page.
pub struct BetaPeers;

impl Method for BetaPeers {
    const ID: &'static str = "coc.beta_peers";
    const TITLE: &'static str = "Beta from comparable companies";
    const DESCRIPTION: &'static str =
        "Unlevers the betas of comparable companies, takes the mean or median and relevers it to \
        the target capital structure, or averages their levered betas and unlevers the average at \
        the sector D/E, as the procedure chosen says.";
    // Version 4 (SPEC-0003 R11 to R18, issue #577): the declarations, the procedure
    // `aggregate_then_unlever` and comparables given as amounts.
    const VERSION: &'static str = "4";
    type Input = BetaPeersInput;
    type Output = BetaPeersOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check_beta_peers(input).map(|_| ())
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        beta_peers(input)
    }

    /// The debt beta not given: reported, not written into the input (issue #604).
    fn apply_defaults(input: &mut Self::Input) -> Vec<DefaultApplied> {
        debt_beta_default(&input.debt_beta, "/debt_beta")
            .into_iter()
            .collect()
    }
}

/// `coc.cost_of_debt`: see the methodology page.
pub struct CostOfDebt;

impl Method for CostOfDebt {
    const ID: &'static str = "coc.cost_of_debt";
    const TITLE: &'static str = "Cost of debt";
    const DESCRIPTION: &'static str =
        "Pre-tax cost of debt, given or as risk-free rate plus credit spread, and the after-tax \
        cost of debt.";
    const VERSION: &'static str = "2";
    type Input = CostOfDebtInput;
    type Output = CostOfDebtOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check_cost_of_debt(input).map(|_| ())
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        cost_of_debt(input)
    }
}

/// `coc.wacc`: see the methodology page.
pub struct Wacc;

impl Method for Wacc {
    const ID: &'static str = "coc.wacc";
    const TITLE: &'static str = "Weighted average cost of capital (WACC)";
    const DESCRIPTION: &'static str =
        "WACC from cost of equity, cost of debt, tax rate and the weights (D/E or D/(D+E)), with \
        the declared basis, capital structure and debt definition of the weights.";
    // Version 3 (SPEC-0003 R8, R9, issue #553): the D/E given is reported unchanged and the WACC
    // is computed exactly and rounded once. Version 4 (R11 to R14, issue #577): the
    // declarations of the weights.
    const VERSION: &'static str = "4";
    type Input = WaccInput;
    type Output = WaccOutput;

    fn validate(input: &Self::Input, _defaults: &[DefaultApplied]) -> Result<()> {
        check_wacc(input).map(|_| ())
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        wacc(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    /// A `coc.wacc` input with the declarations of SPEC-0003 AC8 (market value, current,
    /// gross); the struct update syntax gives the numbers.
    fn declared_wacc() -> WaccInput {
        WaccInput {
            cost_of_equity: d("0.1"),
            pre_tax_cost_of_debt: d("0.05"),
            tax_rate: d("0.24"),
            debt_to_equity: None,
            debt_weight: None,
            weight_basis: RatioBasis::MarketValue,
            weight_basis_justification: None,
            capital_structure_reference: CapitalStructureReference::Current,
            prescribed_reference: None,
            debt_definition: DebtDefinition::Gross,
        }
    }

    /// A `coc.beta_peers` input of procedure 1 with the declarations of SPEC-0003 AC8; the
    /// struct update syntax gives the comparables and the target.
    fn declared_beta_peers() -> BetaPeersInput {
        BetaPeersInput {
            peers: Vec::new(),
            formula: BetaFormula::Hamada,
            statistic: PeerStatistic::Mean,
            procedure: PeerProcedure::UnleverEachThenAggregate,
            sector_tax_rate: None,
            sector_debt_to_equity_measure: None,
            target_debt_to_equity: d("0"),
            target_tax_rate: d("0.2"),
            debt_beta: None,
            debt_to_equity_basis: RatioBasis::MarketValue,
            debt_to_equity_basis_justification: None,
            capital_structure_reference: CapitalStructureReference::Current,
            prescribed_reference: None,
            debt_definition: DebtDefinition::Gross,
        }
    }

    /// A comparable given as a D/E with its tax rate (procedure 1).
    fn peer_at(name: &str, beta: &str, de: &str, t: &str) -> Peer {
        Peer {
            name: name.to_owned(),
            levered_beta: d(beta),
            debt_to_equity: Some(d(de)),
            debt: None,
            equity: None,
            tax_rate: Some(d(t)),
        }
    }

    /// A `coc.beta_relever` input with the declarations of SPEC-0003 AC8.
    fn declared_beta_relever() -> BetaReleverInput {
        BetaReleverInput {
            beta: d("1"),
            direction: BetaDirection::Relever,
            debt_to_equity: d("0.5"),
            tax_rate: d("0.24"),
            formula: BetaFormula::Hamada,
            debt_beta: None,
            debt_to_equity_basis: RatioBasis::MarketValue,
            debt_to_equity_basis_justification: None,
            capital_structure_reference: CapitalStructureReference::Current,
            prescribed_reference: None,
            debt_definition: DebtDefinition::Gross,
        }
    }

    /// ADR 0019 C4: the relevering and unlevering formulas and the leverage factor are written
    /// out with the numbers read, in canonical text, also when the input wrote trailing zeros.
    #[test]
    fn beta_formulas_are_written_out_in_canonical_text() {
        let (b, k, bd) = (d("0.850"), d("0.4500"), d("0.10"));
        for formula in [BetaFormula::Hamada, BetaFormula::HarrisPringle] {
            assert_eq!(
                beta_formula_text(formula, BetaDirection::Relever, b, k, bd),
                "0.85 + (0.85 − 0.1) × 0.45"
            );
            assert_eq!(
                beta_formula_text(formula, BetaDirection::Unlever, b, k, bd),
                "(0.85 + 0.1 × 0.45) / (1 + 0.45)"
            );
        }
        let (de, t) = (d("0.60"), d("0.240"));
        assert_eq!(
            leverage_text(BetaFormula::Hamada, de, t),
            "(1 − 0.24) × 0.6"
        );
        assert_eq!(
            leverage_text(BetaFormula::HarrisPringle, de, t),
            "0.6 (tax rate not used)"
        );
        // The same texts reach the steps of a result.
        let out = crate::run(
            "coc.beta_relever",
            r#"{"beta": "0.850", "direction": "relever", "formula": "hamada",
                "debt_to_equity": "0.60", "tax_rate": "0.240", "debt_beta": "0.10",
                "debt_to_equity_basis": "market_value",
                "capital_structure_reference": "current", "debt_definition": "gross"}"#,
        )
        .unwrap();
        let formulas: Vec<&str> = out["explain"]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| s["formula"].as_str())
            .collect();
        assert!(formulas.contains(&"(1 − 0.24) × 0.6"), "{formulas:?}");
        assert!(
            formulas.contains(&"0.85 + (0.85 − 0.1) × 0.456"),
            "{formulas:?}"
        );
    }

    /// AC2: unlever then relever at the same structure returns the original beta.
    #[test]
    fn unlever_relever_round_trip() {
        for f in [BetaFormula::Hamada, BetaFormula::HarrisPringle] {
            for bd in ["0", "0.15"] {
                for (bl, de, t) in [
                    ("1.2", "0.6", "0.25"),
                    ("0.7", "0", "0.3"),
                    ("1.9", "2.5", "0"),
                ] {
                    let (bl, de, t, bd) = (d(bl), d(de), d(t), d(bd));
                    let bu = f.unlever(bl, de, t, bd).unwrap();
                    let back = f.relever(bu, de, t, bd).unwrap();
                    assert!(
                        (back - bl).abs() < d("1e-26"),
                        "{f:?} {bl} {de} {t} {bd}: {back}"
                    );
                }
            }
        }
    }

    #[test]
    fn harris_pringle_ignores_the_tax_rate() {
        let a = BetaFormula::HarrisPringle
            .relever(d("0.8"), d("0.5"), d("0"), d("0"))
            .unwrap();
        let b = BetaFormula::HarrisPringle
            .relever(d("0.8"), d("0.5"), d("0.3"), d("0"))
            .unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn wacc_weights_from_debt_to_equity_and_debt_weight_agree() {
        let base = WaccInput {
            cost_of_equity: d("0.11"),
            pre_tax_cost_of_debt: d("0.05"),
            tax_rate: d("0.24"),
            debt_to_equity: Some(d("0.25")),
            debt_weight: None,
            ..declared_wacc()
        };
        assert_eq!(wacc(&base).unwrap().0.debt_to_equity, d("0.25"));
        let by_weight = WaccInput {
            debt_to_equity: None,
            debt_weight: Some(d("0.2")),
            ..base.clone()
        };
        assert_eq!(
            wacc(&base).unwrap().0.wacc,
            wacc(&by_weight).unwrap().0.wacc
        );
    }

    fn wacc_at(debt_to_equity: Option<&str>, debt_weight: Option<&str>) -> (WaccOutput, Explain) {
        wacc(&WaccInput {
            cost_of_equity: d("0.1"),
            pre_tax_cost_of_debt: d("0.05"),
            tax_rate: d("0.24"),
            debt_to_equity: debt_to_equity.map(d),
            debt_weight: debt_weight.map(d),
            ..declared_wacc()
        })
        .unwrap()
    }

    /// SPEC-0003 R8, AC5: the D/E given comes back unchanged (version 2 read 0.7 as
    /// 0.6999999999999999999999999999, the quotient of the rounded weights); with the debt
    /// weight given, the implied D/E is 0.3 / 0.7 rounded once.
    #[test]
    fn wacc_repeats_the_debt_to_equity_given() {
        for de in ["0.7", "0.25", "1.3"] {
            assert_eq!(wacc_at(Some(de), None).0.debt_to_equity, d(de), "{de}");
        }
        let (out, ex) = wacc_at(None, Some("0.3"));
        assert_eq!(out.debt_to_equity, d("0.4285714285714285714285714286"));
        // A numerical change in version 3 (issue #553); version 4 adds the declarations
        // (issue #577) and changes no number.
        assert_eq!(Wacc::VERSION, "4");
        let step = ex
            .steps
            .iter()
            .find(|s| s.label == "Implied debt-to-equity ratio")
            .unwrap();
        assert_eq!(step.formula, "0.3 / (1 − 0.3)");
        let (_, ex) = wacc_at(Some("0.7"), None);
        let step = ex
            .steps
            .iter()
            .find(|s| s.label == "Debt-to-equity ratio")
            .unwrap();
        assert_eq!((step.formula.as_str(), step.value), ("given", d("0.7")));
    }

    /// SPEC-0003 R9, AC6: the WACC is the closed form 0.1266 / 1.7 rounded once, half to even
    /// (version 2 gave 0.0744705882352941176470588236 from the rounded weights); the step
    /// writes the formula with the inputs substituted and the rounding is a convention.
    #[test]
    fn wacc_is_the_closed_form_rounded_once() {
        let (out, ex) = wacc_at(Some("0.7"), None);
        assert_eq!(out.wacc, d("0.0744705882352941176470588235"));
        assert_eq!(out.after_tax_cost_of_debt, d("0.038"));
        let step = ex.steps.iter().find(|s| s.label == "WACC").unwrap();
        assert_eq!(
            step.formula,
            "(ke + D/E × kd × (1 − t)) / (1 + D/E) = (0.1 + 0.7 × 0.05 × (1 − 0.24)) / (1 + 0.7)"
        );
        assert_eq!(step.value, out.wacc);
        assert!(ex
            .conventions
            .iter()
            .any(|c| c == crate::wide::ROUNDING_CONVENTION));
        let (out, ex) = wacc_at(None, Some("0.3"));
        assert_eq!(out.wacc, d("0.0814"));
        let step = ex.steps.iter().find(|s| s.label == "WACC").unwrap();
        assert_eq!(
            step.formula,
            "(1 − D/V) × ke + D/V × kd × (1 − t) = (1 − 0.3) × 0.1 + 0.3 × 0.05 × (1 − 0.24)"
        );
    }

    /// `wacc_rate` against the closed form: 0.7 × 0.1 + 0.3 × 0.05 × 0.76 = 0.07 + 0.0114 =
    /// 0.0814 exactly, the value of `coc.wacc` for the same inputs.
    #[test]
    fn wacc_rate_is_the_closed_form() {
        assert_eq!(
            wacc_rate(d("0.1"), d("0.05"), d("0.24"), d("0.3")).unwrap(),
            d("0.0814")
        );
        assert_eq!(wacc_at(None, Some("0.3")).0.wacc, d("0.0814"));
    }

    /// SPEC-0003 AC6 on the input of `tests/golden/coc.wacc/target-debt-to-equity.yaml`, whose
    /// tolerance of 2e-28 does not prove exactness. Exact fraction, derived by hand:
    /// (0.0852 + 0.5 × 0.055 × 0.76) / 1.5 = 0.1061 / 1.5 = 1061 / 15000 = 0.07073 + 1 / 300000,
    /// and 1 / 300000 = 0.00000333... with the 3 repeating; rounded once to 28 decimal places the
    /// next digit is 3, so nothing rounds up: 0.0707333333333333333333333333.
    #[test]
    fn wacc_of_the_golden_debt_to_equity_case_is_exact() {
        let (out, _) = wacc(&WaccInput {
            cost_of_equity: d("0.0852"),
            pre_tax_cost_of_debt: d("0.055"),
            tax_rate: d("0.24"),
            debt_to_equity: Some(d("0.5")),
            debt_weight: None,
            ..declared_wacc()
        })
        .unwrap();
        assert_eq!(out.wacc, d("0.0707333333333333333333333333"));
        assert_eq!(out.equity_weight, d("0.6666666666666666666666666667"));
        assert_eq!(out.debt_weight, d("0.3333333333333333333333333333"));
        assert_eq!(out.debt_to_equity, d("0.5"));
    }

    #[test]
    fn even_peer_count_takes_the_mean_of_the_central_values() {
        let peer = |b: &str| peer_at(b, b, "0", "0.2");
        let (out, _) = beta_peers(&BetaPeersInput {
            peers: vec![peer("1.0"), peer("0.6"), peer("1.4"), peer("0.8")],
            formula: BetaFormula::Hamada,
            statistic: PeerStatistic::Median,
            target_debt_to_equity: d("0"),
            target_tax_rate: d("0.2"),
            debt_beta: None,
            ..declared_beta_peers()
        })
        .unwrap();
        assert_eq!(out.median_unlevered_beta, Some(d("0.9")));
        assert_eq!(out.median_levered_beta, d("0.9"));
        assert_eq!(out.relevered_beta, d("0.9"));
    }

    #[test]
    fn invalid_inputs_are_rejected() {
        let err = cost_of_debt(&CostOfDebtInput {
            pre_tax_cost_of_debt: Some(d("0.05")),
            risk_free_rate: Some(d("0.03")),
            credit_spread: None,
            tax_rate: d("0.2"),
        })
        .unwrap_err();
        assert_eq!(err.code(), "FM-E001");
        let err = beta_relever(&BetaReleverInput {
            beta: d("1"),
            direction: BetaDirection::Relever,
            debt_to_equity: d("0.5"),
            tax_rate: d("1"),
            formula: BetaFormula::Hamada,
            debt_beta: None,
            ..declared_beta_relever()
        })
        .unwrap_err();
        assert_eq!(err.code(), "FM-E001");
    }

    /// Audit D1: a D/E so large that the equity weight rounds to zero is an error.
    #[test]
    fn wacc_rejects_an_equity_weight_that_rounds_to_zero() {
        let err = wacc(&WaccInput {
            cost_of_equity: d("0.10"),
            pre_tax_cost_of_debt: d("0.06"),
            tax_rate: d("0.25"),
            debt_to_equity: Some(d("21000000000000000000000000000")),
            debt_weight: None,
            ..declared_wacc()
        })
        .unwrap_err();
        assert_eq!(err.code(), "FM-E001");
    }

    /// Audit D3: the mean does not depend on the order of the peers.
    #[test]
    fn peer_mean_is_independent_of_order() {
        let peer = |b: &str, de: &str| peer_at(b, b, de, "0.27");
        let mut peers = vec![
            peer("1.73", "0.31"),
            peer("2.91", "1.7"),
            peer("0.97", "0.05"),
            peer("3.33", "2.2"),
            peer("1.11", "0.9"),
            peer("2.47", "0.44"),
            peer("4.05", "3.1"),
            peer("1.58", "0.12"),
            peer("2.02", "0.8"),
        ];
        let run = |peers: Vec<Peer>| {
            beta_peers(&BetaPeersInput {
                peers,
                formula: BetaFormula::Hamada,
                statistic: PeerStatistic::Mean,
                target_debt_to_equity: d("0.4"),
                target_tax_rate: d("0.24"),
                debt_beta: Some(d("0.0972")),
                ..declared_beta_peers()
            })
            .unwrap()
            .0
        };
        let a = run(peers.clone());
        peers.reverse();
        peers.swap(1, 6);
        let b = run(peers);
        assert_eq!(a.mean_unlevered_beta, b.mean_unlevered_beta);
        assert_eq!(a.mean_levered_beta, b.mean_levered_beta);
        assert_eq!(a.relevered_beta, b.relevered_beta);
    }
}
