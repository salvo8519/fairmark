//! `statements.cash_flows` (SPEC-0011 and its Amendment A of 2026-12-30): the OIC 10 indirect
//! cash flow statement of each pair of consecutive financial years, its reconciliation with the
//! net financial position, and the free cash flow lines of `dcf.free_cash_flows`.
//!
//! The method takes the input of `statements.reorganise` unchanged (its types reused, ADR 0014
//! G9) and three optional blocks: `classification`, `movements` and `free_cash_flow_taxes`. It
//! runs the reorganisation through its typed function (ADR 0009) and reads every reorganised
//! amount from its result (R1); the statutory amounts of a year are those the reorganisation read
//! and listed in `assignments` and `adjustments_applied` (Amendment A.3). Every line is one exact
//! expression of the amounts it names, rounded once; every total is the exact sum of its lines
//! shown, rounded once (R23); a value beyond the decimal range is not computed, never an error
//! (R24). Section A.8 of the amendment defines every line; the functions below follow it in
//! order: [`operating`], [`investing`], [`financing`], [`non_cash`], [`reconciliation`] and
//! [`free_cash_flows`].

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::input::{
    AdjustmentKind, AdjustmentLine, AmountsUnit, EsmaPlacements, NetFinancialPositionView,
    StatutoryBalanceSheet, StatutoryIncomeStatement, Treatments, Year,
};
use super::{Adjustment, Reorganise, ReorganiseInput, ReorganiseOutput, YearOutput};
use crate::dates::Date;
use crate::dcf::free_cash_flows::{
    self as fcf, FreeCashFlowLines, FreeCashFlowsInput, NegativeEbit,
};
use crate::diagnostics::{Check, CheckStatus, NotComputed, Permitted, ReasonCode, WarningCode};
use crate::error::{FairmarkError, Found, MinimumInput, Reason, Reconciliation, Result};
use crate::explain::{DefaultApplied, Explain};
use crate::method::Method;
use crate::num::{operand, text};
use crate::wide::Exact;

use super::changes::{alone, combine};

// ---------------------------------------------------------------- input

/// Where interest and dividends are presented (R7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum InterestAndDividends {
    /// Interest paid, interest received and dividends received in operating activities (OIC 10,
    /// December 2016, paragraphs 41 and 42, the text in force; IAS 7, 2023 edition, paragraph
    /// 33).
    Operating,
    /// Interest paid in financing activities, interest and dividends received in investing
    /// activities (OIC 10 consultation draft of May 2026, not in force; IAS 7 as amended by IFRS
    /// 18, paragraph 34A).
    BySource,
}

/// The section of the hedged item, where the cash flows of hedging derivatives are presented
/// (Amendment A4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HedgedSection {
    /// Operating activities (A).
    Operating,
    /// Investing activities (B).
    Investing,
    /// Financing activities (C).
    Financing,
}

impl HedgedSection {
    /// The values, in the order of the sections.
    const VALUES: [&'static str; 3] = ["operating", "investing", "financing"];
}

/// The classification choices of the statement (R7; Amendment A4).
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Classification {
    /// Where interest paid, interest received and dividends received are presented:
    /// `operating` or `by_source` (R7). Dividends paid are in financing activities under both.
    /// Optional; default `operating` (OIC 10, December 2016, the text in force), listed in
    /// `meta.defaults_applied` with warning `FM-W024`.
    #[schemars(extend("default" = "operating"))]
    pub interest_and_dividends: Option<InterestAndDividends>,
    /// The section of the hedged item, where the cash flows of hedging derivatives are
    /// presented: `operating`, `investing` or `financing` (Amendment A4). Needed only when a
    /// hedging derivative asset within C.III or a derivative liability within provisions B is
    /// given and not zero in a year of a pair; no default: without it the sections are not
    /// computed (`choice_required`).
    pub hedging_derivatives: Option<HedgedSection>,
}

/// Disposals of tangible and intangible fixed assets in the later year of a pair (R9).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Disposals {
    /// The price realised, in currency units, zero or more.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub proceeds: Decimal,
    /// The carrying amount of the assets disposed of, in currency units, zero or more.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub carrying_amount: Decimal,
}

/// The movements of the financial year that ends on `date`, which two balance sheets do not show
/// (R9). Every amount is in the unit of the call, zero or more, and optional: a movement not
/// given leaves its gross line not computed and the net line in the statement (R11).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Movement {
    /// The closing date of the later year of a pair, ISO 8601 `YYYY-MM-DD`: one of the dates of
    /// `years` after the first, each at most once.
    pub date: Date,
    /// Interest paid in cash in the year, in currency units, zero or more.
    #[serde(default)]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub interest_paid: Option<Decimal>,
    /// Interest received in cash in the year, in currency units, zero or more.
    #[serde(default)]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub interest_received: Option<Decimal>,
    /// Dividends received in cash in the year, in currency units, zero or more.
    #[serde(default)]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub dividends_received: Option<Decimal>,
    /// Income taxes paid in the year, in currency units, zero or more.
    #[serde(default)]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub income_taxes_paid: Option<Decimal>,
    /// Provisions and employee severance indemnity used in the year, in currency units, zero or
    /// more.
    #[serde(default)]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub use_of_provisions: Option<Decimal>,
    /// Disposals of tangible and intangible fixed assets. Optional; default none (no
    /// disposals), listed in `meta.defaults_applied` with warning `FM-W025`.
    #[serde(default)]
    pub disposals: Option<Disposals>,
    /// Revaluations of tangible and intangible fixed assets credited to equity in the year, in
    /// currency units, zero or more. Optional; default none, listed in `meta.defaults_applied`,
    /// with warning `FM-W026` when the revaluation reserves (A.III) are given in both years and
    /// increased.
    #[serde(default)]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub revaluations: Option<Decimal>,
    /// New financial debt raised in the year, in currency units, zero or more.
    #[serde(default)]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub loans_raised: Option<Decimal>,
    /// Financial debt repaid in the year, in currency units, zero or more.
    #[serde(default)]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub loans_repaid: Option<Decimal>,
    /// Capital contributed in cash by the shareholders in the year, in currency units, zero or
    /// more.
    #[serde(default)]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub capital_contributions: Option<Decimal>,
    /// Capital repaid to the shareholders in the year, in currency units, zero or more.
    #[serde(default)]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub capital_repaid: Option<Decimal>,
    /// Dividends paid in cash in the year, in currency units, zero or more.
    #[serde(default)]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub dividends_paid: Option<Decimal>,
    /// Shareholder loans converted into equity in the year, a non-cash transaction, in currency
    /// units, zero or more.
    #[serde(default)]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub shareholder_loans_converted_to_equity: Option<Decimal>,
}

impl Movement {
    fn on(date: Date) -> Self {
        Self {
            date,
            interest_paid: None,
            interest_received: None,
            dividends_received: None,
            income_taxes_paid: None,
            use_of_provisions: None,
            disposals: None,
            revaluations: None,
            loans_raised: None,
            loans_repaid: None,
            capital_contributions: None,
            capital_repaid: None,
            dividends_paid: None,
            shareholder_loans_converted_to_equity: None,
        }
    }

    /// The amounts given, by field name, in the order of the fields.
    fn amounts(&self) -> [(&'static str, Option<Decimal>); 14] {
        let d = self.disposals.as_ref();
        [
            ("interest_paid", self.interest_paid),
            ("interest_received", self.interest_received),
            ("dividends_received", self.dividends_received),
            ("income_taxes_paid", self.income_taxes_paid),
            ("use_of_provisions", self.use_of_provisions),
            ("disposals/proceeds", d.map(|d| d.proceeds)),
            ("disposals/carrying_amount", d.map(|d| d.carrying_amount)),
            ("revaluations", self.revaluations),
            ("loans_raised", self.loans_raised),
            ("loans_repaid", self.loans_repaid),
            ("capital_contributions", self.capital_contributions),
            ("capital_repaid", self.capital_repaid),
            ("dividends_paid", self.dividends_paid),
            (
                "shareholder_loans_converted_to_equity",
                self.shareholder_loans_converted_to_equity,
            ),
        ]
    }
}

/// How the taxes on EBIT of the free cash flows are given (R19).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TaxBasis {
    /// A notional rate on EBIT: `notional_tax_rate` and `negative_ebit`.
    NotionalRate,
    /// Taxes on EBIT as amounts, one per pair: `operating_taxes`, and `interest_tax_rate` for
    /// the free cash flow to equity.
    Amounts,
}

/// The taxes on EBIT of one pair, keyed by the closing date of its later year.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DatedAmount {
    /// The closing date of the later year of a pair, ISO 8601 `YYYY-MM-DD`.
    pub date: Date,
    /// Taxes on EBIT, in currency units, positive for a tax paid.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub value: Decimal,
}

/// The tax basis of the free cash flows (R19). Without it no free cash flow is computed and no
/// tax rate is assumed.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FreeCashFlowTaxes {
    /// `notional_rate` or `amounts`.
    pub kind: TaxBasis,
    /// With `notional_rate`: the tax rate on EBIT, a decimal fraction from 0 to below 1 (0.24 =
    /// 24%). Required with `notional_rate`, refused with `amounts`.
    #[serde(default)]
    pub notional_tax_rate: Option<Decimal>,
    /// With `notional_rate`: `credit` (taxes = rate × EBIT also when EBIT is negative) or
    /// `zero`. Required with `notional_rate`, refused with `amounts`.
    #[serde(default)]
    pub negative_ebit: Option<NegativeEbit>,
    /// With `amounts`: the taxes on EBIT of each pair, keyed by the closing date of its later
    /// year, each date at most once. Required with `amounts`, refused with `notional_rate`; a
    /// pair without its entry has no free cash flow.
    #[serde(default)]
    pub operating_taxes: Option<Vec<DatedAmount>>,
    /// With `amounts`: the rate of the interest tax shield of the free cash flow to equity, a
    /// decimal fraction from 0 to below 1. Optional with `amounts`, refused with
    /// `notional_rate`; without it the free cash flow to equity is not computed.
    #[serde(default)]
    pub interest_tax_rate: Option<Decimal>,
}

/// Input of `statements.cash_flows` (version 1): the input of `statements.reorganise`, its
/// fields and types unchanged, and the three blocks of the statement (R2).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CashFlowsInput {
    /// Two or more financial years, each with its closing `date`, in any order, each in the
    /// `statutory` or the `reclassified` form, as in `statements.reorganise`. Sorted by date,
    /// one statement for each pair of consecutive years, one financial year apart (R3).
    #[schemars(length(min = 1))]
    pub years: Vec<Year>,
    /// Unit of every amount of the input and of the result, as in `statements.reorganise`:
    /// `units`, `thousands` or `millions`; never applied to a number. Optional, no default.
    #[serde(default)]
    pub amounts_unit: Option<AmountsUnit>,
    /// The treatments of `statements.reorganise`: they change the reorganised amounts and the
    /// free cash flow lines, never the OIC 10 classification of a line (R5). Defaults as in
    /// `statements.reorganise`.
    #[serde(default)]
    pub treatments: Treatments,
    /// The adjustments of `statements.reorganise`, each with the `date` of its year. Default:
    /// none.
    #[serde(default)]
    pub adjustments: Vec<Adjustment>,
    /// The views of the net financial position of `statements.reorganise`, validated as there;
    /// they change no line of the statement (R2). Default: none.
    #[serde(default)]
    pub net_financial_position_views: Vec<NetFinancialPositionView>,
    /// The ESMA placements of `statements.reorganise`, validated as there; they change no line
    /// of the statement (R2). Default: none.
    #[serde(default)]
    pub esma_placements: EsmaPlacements,
    /// The classification choices (R7; Amendment A4). Default: `interest_and_dividends`
    /// `operating`, listed in `meta.defaults_applied`.
    #[serde(default)]
    pub classification: Classification,
    /// The movements of each later year of a pair, keyed by its `date` (R9). An entry with only
    /// `date` is filled in for each pair without one, so that the defaults of `disposals` and
    /// `revaluations` are named (Amendment A.2). Default: none.
    #[serde(default)]
    pub movements: Vec<Movement>,
    /// The tax basis of the free cash flows (R19). Optional, no default: without it the free
    /// cash flows are not computed.
    #[serde(default)]
    pub free_cash_flow_taxes: Option<FreeCashFlowTaxes>,
}

impl CashFlowsInput {
    /// The input of `statements.reorganise` within this one.
    fn reorganise_input(&self) -> ReorganiseInput {
        ReorganiseInput {
            years: self.years.clone(),
            amounts_unit: self.amounts_unit,
            treatments: self.treatments.clone(),
            adjustments: self.adjustments.clone(),
            net_financial_position_views: self.net_financial_position_views.clone(),
            esma_placements: self.esma_placements.clone(),
        }
    }

    /// The later dates of the pairs, when every year has a date (none otherwise).
    fn later_dates(&self) -> Vec<Date> {
        let mut dates: Vec<Date> = self.years.iter().filter_map(|y| y.date).collect();
        if dates.len() != self.years.len() || dates.len() < 2 {
            return Vec::new();
        }
        dates.sort();
        dates.dedup();
        dates.into_iter().skip(1).collect()
    }
}

// ---------------------------------------------------------------- output

/// The id of a line of the statement (Amendment A.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LineId {
    /// Profit or loss for the year, the net income of the reorganisation.
    ProfitOrLoss,
    /// Income taxes, added back.
    IncomeTaxes,
    /// Interest expense less interest income, added back.
    NetInterest,
    /// Dividends (C15), taken out.
    DividendsReceived,
    /// Gains or losses on disposals of fixed assets, taken out.
    GainsLossesOnDisposals,
    /// Change in provisions and employee severance indemnity (accruals when the use is given).
    ChangeInProvisions,
    /// Depreciation and amortisation.
    DepreciationAndAmortisation,
    /// Write-downs of fixed assets outside depreciation and amortisation, and value adjustments
    /// of financial assets.
    WriteDownsAndRevaluations,
    /// Change in inventories.
    ChangeInInventories,
    /// Change in trade receivables.
    ChangeInTradeReceivables,
    /// Change in trade payables.
    ChangeInTradePayables,
    /// Change in prepayments and accrued income.
    ChangeInPrepaymentsAndAccruedIncome,
    /// Change in accruals and deferred income.
    ChangeInAccrualsAndDeferredIncome,
    /// Other changes in working capital, the residual line.
    OtherChangesInWorkingCapital,
    /// Interest paid.
    InterestPaid,
    /// Interest received.
    InterestReceived,
    /// Dividends received in cash.
    DividendsReceivedInCash,
    /// Income taxes paid.
    IncomeTaxesPaid,
    /// Use of provisions.
    UseOfProvisions,
    /// Cash flows of hedging derivatives.
    HedgingDerivatives,
    /// Net investment in tangible and intangible fixed assets.
    NetInvestmentInFixedAssets,
    /// Investments in tangible and intangible fixed assets (detail).
    InvestmentsInFixedAssets,
    /// Disinvestments of tangible and intangible fixed assets (detail).
    DisinvestmentsOfFixedAssets,
    /// Change in financial fixed assets.
    ChangeInFinancialFixedAssets,
    /// Change in current financial assets.
    ChangeInCurrentFinancialAssets,
    /// Change in financial receivables.
    ChangeInFinancialReceivables,
    /// Change in other non-operating assets.
    ChangeInOtherNonOperatingAssets,
    /// Interest and dividends received (under `by_source`).
    InterestAndDividendsReceived,
    /// Change in financial debt.
    ChangeInFinancialDebt,
    /// Loans raised (detail).
    LoansRaised,
    /// Loans repaid (detail).
    LoansRepaid,
    /// Lease principal repaid.
    LeasePrincipalRepaid,
    /// Change in shareholder loans.
    ChangeInShareholderLoans,
    /// Capital contributions.
    CapitalContributions,
    /// Capital repaid.
    CapitalRepaid,
    /// Dividends paid.
    DividendsPaid,
    /// Other equity movements, the residual line.
    OtherEquityMovements,
    /// Right-of-use assets acquired (non-cash).
    RightOfUseAssetsAcquired,
    /// Revaluations of fixed assets (non-cash).
    RevaluationsOfFixedAssets,
    /// Write-downs of fixed assets outside depreciation and amortisation (non-cash).
    WriteDownsOfFixedAssets,
    /// Value adjustments of financial assets (non-cash).
    ValueAdjustmentsOfFinancialAssets,
    /// Shareholder loans converted to equity (non-cash).
    ShareholderLoansConvertedToEquity,
    /// Change in the reserve for hedges of expected cash flows (non-cash).
    ChangeInCashFlowHedgeReserve,
    /// Operating activities (A), in the reconciliation.
    OperatingActivities,
    /// Investing activities (B), in the reconciliation.
    InvestingActivities,
    /// Financing activities (C), in the reconciliation.
    FinancingActivities,
    /// Minus the change in operating cash, in the reconciliation.
    ChangeInOperatingCash,
    /// Minus the change in gross debt, in the reconciliation.
    ChangeInGrossDebt,
    /// Minus the change in the other items of the net financial position, in the
    /// reconciliation.
    ChangeInOtherItems,
}

impl LineId {
    fn id(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    }
}

/// One line of the statement.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct StatementLine {
    /// The id of the line.
    pub id: LineId,
    /// What the line is, in words.
    pub label: String,
    /// The line of OIC 10 Schema 1 (December 2016) it presents, in English; null for a line of
    /// the reconciliation.
    pub oic10_line: Option<&'static str>,
    /// The amount, in currency units, signed: positive for an inflow; null when not computed,
    /// listed in `diagnostics.not_computed`.
    pub value: Option<Decimal>,
}

/// Operating activities (A), by the indirect method (R12, R13; Amendment A.4).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct OperatingActivities {
    /// The lines in the order of OIC 10 Schema 1: line 1, the adjustments of line 2, the
    /// working capital lines and the other adjustments.
    pub lines: Vec<StatementLine>,
    /// Profit before tax as reorganised, shown beside line 1 and not one of its lines (R12), in
    /// currency units, signed.
    pub profit_before_tax: Option<Decimal>,
    /// Line 1, profit before income taxes, interest, dividends and gains or losses on disposals,
    /// in currency units, signed.
    pub line_1: Option<Decimal>,
    /// Line 2, cash flow before the changes in working capital, in currency units, signed.
    pub line_2: Option<Decimal>,
    /// Line 3, cash flow after the changes in working capital, in currency units, signed.
    pub line_3: Option<Decimal>,
    /// The sum of the working capital lines, in currency units, signed.
    pub working_capital_total: Option<Decimal>,
    /// The sum of the other adjustments computed, in currency units, signed.
    pub other_adjustments_total: Option<Decimal>,
    /// Operating activities (A), in currency units, signed.
    pub total: Option<Decimal>,
}

/// Investing (B) or financing (C) activities (R14, R15; Amendment A.5, A.6).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Section {
    /// The lines that enter the total.
    pub lines: Vec<StatementLine>,
    /// The detail of a net line when its movement is given (investments and disinvestments,
    /// loans raised and repaid): not in the total.
    pub details: Vec<StatementLine>,
    /// The section total, in currency units, signed.
    pub total: Option<Decimal>,
}

/// A list of lines and their total.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Lines {
    /// The lines.
    pub lines: Vec<StatementLine>,
    /// The exact sum of the lines shown, rounded once, in currency units, signed.
    pub total: Option<Decimal>,
}

/// The statement of one pair of consecutive years.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct CashFlowPair {
    /// Closing date of the earlier year.
    pub from_date: Date,
    /// Closing date of the later year; the flows are those of the year ending on it.
    pub to_date: Date,
    /// Label of the earlier year as given; null when not given.
    pub from_label: Option<String>,
    /// Label of the later year as given; null when not given.
    pub to_label: Option<String>,
    /// Cash (C.IV in full, or the cash of a reclassified year) of the earlier year, in currency
    /// units.
    pub cash_at_start: Option<Decimal>,
    /// Cash of the later year, in currency units.
    pub cash_at_end: Option<Decimal>,
    /// `cash_at_end` − `cash_at_start`, in currency units, signed (R16).
    pub change_in_cash: Option<Decimal>,
    /// Operating activities (A).
    pub operating_activities: OperatingActivities,
    /// Investing activities (B).
    pub investing_activities: Section,
    /// Financing activities (C).
    pub financing_activities: Section,
    /// The non-cash transactions excluded from the three sections (R8), in currency units.
    pub non_cash_transactions: Lines,
    /// A + B + C, less the change in operating cash, gross debt and other items: equals minus
    /// the change in the net financial position (R17; Amendment A.8), in currency units.
    pub net_financial_position_reconciliation: Lines,
    /// The lines of `dcf.free_cash_flows` for the later year (R18); null when a line it requires
    /// is not computed or is negative where it must be zero or more.
    pub free_cash_flow_lines: Option<FreeCashFlowLines>,
    /// Free cash flow to the firm of `dcf.free_cash_flows`, in currency units (R19).
    pub free_cash_flow_to_firm: Option<Decimal>,
    /// Free cash flow to equity of `dcf.free_cash_flows`, in currency units (R19).
    pub free_cash_flow_to_equity: Option<Decimal>,
}

/// Output of `statements.cash_flows` (version 1).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct CashFlowsOutput {
    /// One statement per pair of consecutive years, oldest first.
    pub pairs: Vec<CashFlowPair>,
    /// The classification of interest and dividends used.
    pub interest_and_dividends: InterestAndDividends,
    /// The section of the hedged item used for the cash flows of hedging derivatives; null when
    /// not given.
    pub hedging_derivatives: Option<HedgedSection>,
    /// The unit of every amount, as given in `amounts_unit`; null when not given.
    pub amounts_unit: Option<AmountsUnit>,
}

// ---------------------------------------------------------------- amounts

/// An amount computed, its value shown and its exact value (R23 item 4).
#[derive(Debug, Clone)]
struct Val {
    shown: Decimal,
    exact: Exact,
}

/// An amount, or the entry of `diagnostics.not_computed` that says why it is not computed (its
/// pointer set where the output is placed).
type Amt = std::result::Result<Val, Box<NotComputed>>;

fn given(d: Decimal) -> Amt {
    Ok(Val {
        shown: d,
        exact: Exact::of(d),
    })
}

fn zero() -> Amt {
    given(Decimal::ZERO)
}

fn missing<S: Into<String>>(pointers: impl IntoIterator<Item = S>) -> Amt {
    let mut set: Vec<String> = pointers.into_iter().map(Into::into).collect();
    set.sort();
    set.dedup();
    Err(Box::new(NotComputed::missing_input(
        String::new(),
        vec![set],
    )))
}

fn not_applicable(reason: impl Into<String>) -> Amt {
    Err(Box::new(NotComputed::not_applicable(String::new(), reason)))
}

/// The value shown of an amount, if computed.
fn shown(a: &Amt) -> Option<Decimal> {
    a.as_ref().ok().map(|v| v.shown)
}

/// The entry of the first amount not computed, combined with every other (R21).
fn gap_of<'a>(amounts: impl IntoIterator<Item = &'a Amt>) -> Option<NotComputed> {
    amounts.into_iter().filter_map(|a| a.as_ref().err()).fold(
        None,
        |acc: Option<NotComputed>, e| {
            Some(match acc {
                None => alone(e),
                Some(acc) => combine(&acc, e),
            })
        },
    )
}

/// One term of a line: a sign, its words and its amount.
struct Term<'a> {
    plus: bool,
    words: String,
    amount: &'a Amt,
}

fn plus<'a>(words: impl Into<String>, amount: &'a Amt) -> Term<'a> {
    Term {
        plus: true,
        words: words.into(),
        amount,
    }
}

fn minus<'a>(words: impl Into<String>, amount: &'a Amt) -> Term<'a> {
    Term {
        plus: false,
        words: words.into(),
        amount,
    }
}

/// The two terms of a change: the later amount less the earlier (Δ X).
fn change<'a>(words: &str, a: &'a Amt, b: &'a Amt, names: &(String, String)) -> [Term<'a>; 2] {
    [
        plus(format!("{words} {}", names.1), b),
        minus(format!("{words} {}", names.0), a),
    ]
}

/// The terms with their signs reversed: − (x − y) = − x + y.
fn negated<'a>(terms: impl IntoIterator<Item = Term<'a>>) -> impl Iterator<Item = Term<'a>> {
    terms.into_iter().map(|t| Term { plus: !t.plus, ..t })
}

// ---------------------------------------------------------------- the years as read

/// The amounts of one year that the statement reads (Amendment A.3).
struct YearAmounts {
    b1: Amt,
    b2: Amt,
    b3: Amt,
    c1: Amt,
    c2: Amt,
    trade_receivables: Amt,
    c3: Amt,
    cash: Amt,
    prepayments: Amt,
    equity: Amt,
    cash_flow_hedge_reserve: Option<Decimal>,
    revaluation_reserves: Option<Decimal>,
    unpaid: Amt,
    provisions: Amt,
    derivative_liabilities: Amt,
    hedging_derivative_assets: Amt,
    severance: Amt,
    financial_debt: Amt,
    shareholder_loans: Amt,
    trade_payables: Amt,
    payables_rest: Amt,
    accruals: Amt,
    financial_receivables: Amt,
    non_operating_receivables: Amt,
    non_operating_c3: Amt,
    intercompany: Amt,
    operating_cash: Amt,
    lease_asset: Amt,
    lease_liability: Amt,
    lease_equity: Amt,
    lease_depreciation: Amt,
    lease_interest: Amt,
    lease_given: bool,
    /// The reorganised amounts (R1).
    net_income: Amt,
    income_taxes: Amt,
    depreciation: Amt,
    operating_profit: Amt,
    profit_before_tax: Amt,
    interest_charges: Amt,
    operating_fixed_assets: Amt,
    operating_working_capital: Amt,
    operating_provisions: Amt,
    gross_debt: Amt,
    other_items: Amt,
    /// The statement whose amounts a value beyond the range would change (R24).
    statement: String,
}

/// The income statement items of a statutory later year (Amendment A.3).
struct IncomeItems {
    c15: Amt,
    c16: Amt,
    c17: Amt,
    b10: Amt,
    d: Amt,
    exchange: Option<Decimal>,
}

/// What reading a year needs.
struct Reading<'a> {
    input: &'a CashFlowsInput,
    output: &'a ReorganiseOutput,
    diagnostics: &'a [NotComputed],
    taken_as_zero: Vec<String>,
}

impl Reading<'_> {
    /// The entry of the reorganisation for its output at `pointer`, or a defect (R21).
    fn entry(&self, pointers: &[String]) -> NotComputed {
        pointers
            .iter()
            .find_map(|p| self.diagnostics.iter().find(|e| &e.pointer == p))
            .map(alone)
            .unwrap_or_else(|| {
                // A reorganised amount null without its entry: the most specific pointer is
                // reported as missing, never as zero.
                NotComputed::missing_input(String::new(), vec![vec![pointers[0].clone()]])
            })
    }

    /// A reorganised amount of year `pos` at `path` below its result, with the entry of the
    /// reorganisation when it is null; `parents` are the blocks whose entry also explains it.
    fn reorganised(&self, pos: usize, value: Option<Decimal>, path: &str, parents: &[&str]) -> Amt {
        match value {
            Some(v) => given(v),
            None => {
                let mut pointers = vec![format!("/value/years/{pos}{path}")];
                pointers.extend(parents.iter().map(|p| format!("/value/years/{pos}{p}")));
                Err(Box::new(self.entry(&pointers)))
            }
        }
    }

    fn year(&self, pos: usize) -> YearAmounts {
        let out = &self.output.years[pos];
        let i: usize = out.input_pointer["/years/".len()..].parse().unwrap_or(pos);
        let year = &self.input.years[i];
        let is = &out.income_statement;
        let bs = &out.balance_sheet;
        let nfp = &bs.sources.net_financial_position;
        let position = nfp.position.as_ref();
        let nfp_path = "/balance_sheet/sources/net_financial_position";
        let position_parents = [
            "/balance_sheet/sources/net_financial_position/position",
            "/balance_sheet/sources/net_financial_position/total",
        ];
        let r = |value, path: &str, parents: &[&str]| self.reorganised(pos, value, path, parents);
        let statutory = year.statutory.as_ref();
        let sbs = statutory.and_then(|s| s.balance_sheet.as_ref());
        let base = format!("/years/{i}/statutory/balance_sheet");
        let form_words = if year.reclassified.is_some() {
            "the reclassified form does not give"
        } else {
            "the year gives no statutory balance sheet with"
        };
        let assigned = |reference: &str, key: &str, zero_key: Option<&str>| -> Amt {
            let Some(bs) = sbs else {
                return if year.reclassified.is_some() {
                    not_applicable(format!("{form_words} {reference}"))
                } else {
                    missing([format!("{base}/{key}")])
                };
            };
            let parts: Vec<Decimal> = out
                .assignments
                .iter()
                .filter(|a| a.reference == reference)
                .map(|a| a.amount)
                .collect();
            if !parts.is_empty() {
                return sum_of(&parts);
            }
            if let Some(z) = zero_key {
                if self.taken_as_zero.contains(&format!("{base}/{z}")) {
                    return zero();
                }
            }
            match leaf(bs, key) {
                Some(v) => given(v),
                None => missing([format!("{base}/{key}")]),
            }
        };
        // The parts moved by adjustments apply to statutory years only: a reclassified total is
        // never split (Amendment A5).
        let adjusted =
            |kind: AdjustmentKind, source: Option<&str>, line: Option<AdjustmentLine>| -> Amt {
                if sbs.is_none() {
                    return not_applicable(format!("{form_words} the parts moved by adjustments"));
                }
                let parts: Vec<Decimal> = out
                    .adjustments_applied
                    .iter()
                    .filter(|a| a.kind == kind && a.line == line)
                    .filter(|a| source.is_none_or(|s| a.source.ends_with(s)))
                    .map(|a| a.amount)
                    .collect();
                sum_of(&parts)
            };
        let lease_given = out
            .adjustments_applied
            .iter()
            .any(|a| a.kind == AdjustmentKind::Lease);
        let lp = adjusted(
            AdjustmentKind::Lease,
            None,
            Some(AdjustmentLine::Prepayment),
        );
        let assets_d = assigned(
            "assets D",
            "prepayments_and_accrued_income",
            Some("prepayments_and_accrued_income/total"),
        );
        let prepayments = line_value(&[plus("", &assets_d), minus("", &lp)]);
        let e_sep = assigned(
            "liabilities E",
            "accruals_and_deferred_income",
            Some("accruals_and_deferred_income/total"),
        );
        let e_within = assigned(
            "liabilities E within D",
            "payables/accruals_and_deferred_income",
            Some("payables/accruals_and_deferred_income"),
        );
        let accruals = line_value(&[plus("", &e_sep), plus("", &e_within)]);
        let unpaid_a = assigned(
            "assets A",
            "subscribed_capital_unpaid",
            Some("subscribed_capital_unpaid"),
        );
        let unpaid_c2 = assigned(
            "assets A within C.II",
            "receivables/subscribed_capital_unpaid",
            Some("receivables/subscribed_capital_unpaid"),
        );
        let unpaid = line_value(&[plus("", &unpaid_a), plus("", &unpaid_c2)]);
        let rest = assigned("liabilities D, remainder", "payables", None);
        // A debt part not given within payables given as zero is zero, as the reorganisation
        // reads it (SPEC-0005 R48): the remainder is then assigned and the part is not.
        let debt_part = |reference: &str, key: &str| match assigned(reference, key, None) {
            Err(_) if rest.is_ok() && leaf(sbs.unwrap_or(&EMPTY), key).is_none() => zero(),
            other => other,
        };
        let trade = |node: Option<(Option<Decimal>, Option<Decimal>)>, key: &str| -> Amt {
            match node {
                _ if sbs.is_none() => not_applicable(format!("{form_words} {key}")),
                Some((Some(t), _)) => given(t),
                Some((None, Some(total))) if total.is_zero() => zero(),
                _ => missing([format!("{base}/{key}")]),
            }
        };
        let rec = sbs.and_then(|b| b.receivables.as_deref());
        let pay = sbs.and_then(|b| b.payables.as_deref());
        let eq = sbs.and_then(|b| b.equity.as_deref());
        let hd = match sbs {
            None => not_applicable(format!("{form_words} C.III")),
            Some(b) => match b.hedging_derivative_assets_within_current_financial_assets {
                Some(v) => given(v),
                None => zero(),
            },
        };
        let derivative_liabilities = if sbs.is_some() {
            let parts: Vec<Decimal> = out
                .assignments
                .iter()
                .filter(|a| a.reference == "liabilities B, derivatives")
                .map(|a| a.amount)
                .collect();
            if parts.is_empty() {
                zero()
            } else {
                sum_of(&parts)
            }
        } else {
            not_applicable(format!("{form_words} provisions B"))
        };
        let cash = if sbs.is_some() {
            assigned("C.IV", "cash", None)
        } else if year.reclassified.is_some() {
            r(
                position.map(|p| p.cash),
                &format!("{nfp_path}/position/cash"),
                &position_parents,
            )
        } else {
            missing([format!("{base}/cash")])
        };
        let other_items = match position {
            Some(p) => sum_of(
                &p.other_items
                    .iter()
                    .flatten()
                    .map(|x| x.amount)
                    .collect::<Vec<_>>(),
            ),
            None => r(None, &format!("{nfp_path}/position"), &position_parents),
        };
        YearAmounts {
            b1: assigned("B.I", "intangible_assets", None),
            b2: assigned("B.II", "tangible_assets", None),
            b3: assigned("B.III", "financial_fixed_assets", None),
            c1: assigned("C.I", "inventories", None),
            c2: assigned("C.II", "receivables", None),
            trade_receivables: trade(rec.map(|r| (r.trade, r.total)), "receivables/trade"),
            c3: assigned("C.III", "current_financial_assets", None),
            cash,
            prepayments,
            equity: assigned("liabilities A", "equity", None),
            cash_flow_hedge_reserve: eq.and_then(|e| e.cash_flow_hedge_reserve),
            revaluation_reserves: eq.and_then(|e| e.revaluation_reserves),
            unpaid,
            provisions: assigned("liabilities B", "provisions", None),
            derivative_liabilities,
            hedging_derivative_assets: hd,
            severance: assigned("liabilities C", "employee_severance_indemnity", None),
            financial_debt: debt_part("liabilities D, financial debt", "payables/financial_debt"),
            shareholder_loans: debt_part(
                "liabilities D, shareholder loans",
                "payables/shareholder_loans",
            ),
            trade_payables: trade(pay.map(|p| (p.trade, p.total)), "payables/trade"),
            payables_rest: rest,
            accruals,
            financial_receivables: adjusted(AdjustmentKind::FinancialReceivable, None, None),
            non_operating_receivables: adjusted(
                AdjustmentKind::NonOperatingAsset,
                Some("/receivables"),
                None,
            ),
            non_operating_c3: adjusted(
                AdjustmentKind::NonOperatingAsset,
                Some("/current_financial_assets"),
                None,
            ),
            intercompany: adjusted(AdjustmentKind::IntercompanyFinancing, None, None),
            // The cash of a reclassified year is that of its net financial position: no
            // operating cash is moved out of it (R6).
            operating_cash: if sbs.is_some() {
                adjusted(AdjustmentKind::OperatingCash, None, None)
            } else {
                zero()
            },
            lease_asset: adjusted(AdjustmentKind::Lease, None, Some(AdjustmentLine::Asset)),
            lease_liability: adjusted(AdjustmentKind::Lease, None, Some(AdjustmentLine::Liability)),
            lease_equity: adjusted(
                AdjustmentKind::Lease,
                None,
                Some(AdjustmentLine::EquityEffect),
            ),
            lease_depreciation: adjusted(
                AdjustmentKind::Lease,
                None,
                Some(AdjustmentLine::Depreciation),
            ),
            lease_interest: adjusted(AdjustmentKind::Lease, None, Some(AdjustmentLine::Interest)),
            lease_given,
            net_income: r(is.net_income, "/income_statement/net_income", &[]),
            income_taxes: r(is.income_taxes, "/income_statement/income_taxes", &[]),
            depreciation: r(
                is.depreciation_and_amortisation,
                "/income_statement/depreciation_and_amortisation",
                &[],
            ),
            operating_profit: r(
                is.operating_profit,
                "/income_statement/operating_profit",
                &[],
            ),
            profit_before_tax: r(
                is.profit_before_tax,
                "/income_statement/profit_before_tax",
                &[],
            ),
            interest_charges: r(
                is.interest_and_other_financial_charges,
                "/income_statement/interest_and_other_financial_charges",
                &[],
            ),
            operating_fixed_assets: r(
                bs.operating.operating_fixed_assets,
                "/balance_sheet/operating/operating_fixed_assets",
                &[],
            ),
            operating_working_capital: r(
                bs.operating.operating_working_capital,
                "/balance_sheet/operating/operating_working_capital",
                &[],
            ),
            operating_provisions: r(
                bs.operating.operating_provisions,
                "/balance_sheet/operating/operating_provisions",
                &[],
            ),
            gross_debt: r(
                position.map(|p| p.gross_debt),
                &format!("{nfp_path}/position/gross_debt"),
                &position_parents,
            ),
            other_items,
            statement: if year.reclassified.is_some() {
                format!("/years/{i}/reclassified/balance_sheet")
            } else {
                base
            },
        }
    }

    /// The income statement items of year `pos` that the reorganisation does not return on
    /// their own line (Amendment A.3), read from the input of a statutory year.
    fn income(&self, pos: usize) -> IncomeItems {
        let out = &self.output.years[pos];
        let i: usize = out.input_pointer["/years/".len()..].parse().unwrap_or(pos);
        let year = &self.input.years[i];
        let base = format!("/years/{i}/statutory/income_statement");
        let Some(is) = year
            .statutory
            .as_ref()
            .and_then(|s| s.income_statement.as_ref())
        else {
            let absent = |key: &str| -> Amt {
                if year.reclassified.is_some() {
                    not_applicable(format!("the reclassified form does not give {key}"))
                } else {
                    missing([format!("{base}/{key}")])
                }
            };
            return IncomeItems {
                c15: absent("income_from_equity_investments"),
                c16: absent("other_financial_income"),
                c17: absent("interest_and_other_financial_charges"),
                b10: absent("depreciation_and_write_downs"),
                d: absent("value_adjustments_of_financial_assets"),
                exchange: None,
            };
        };
        let item = |v: Option<Decimal>, key: &str| match v {
            Some(v) => given(v),
            None => missing([format!("{base}/{key}")]),
        };
        let b10 = is.depreciation_and_write_downs.as_deref();
        let b10 = match b10 {
            Some(n) => match (
                n.value_adjustments_of_fixed_assets,
                n.depreciation_and_amortisation,
                n.write_downs_of_fixed_assets,
            ) {
                (Some(abc), _, _) => given(abc),
                (None, Some(ab), Some(c)) => sum_of(&[ab, c]),
                _ => Err(Box::new(NotComputed::missing_input(
                    String::new(),
                    vec![
                        vec![format!(
                            "{base}/depreciation_and_write_downs/value_adjustments_of_fixed_assets"
                        )],
                        vec![
                            format!(
                                "{base}/depreciation_and_write_downs/depreciation_and_amortisation"
                            ),
                            format!(
                                "{base}/depreciation_and_write_downs/write_downs_of_fixed_assets"
                            ),
                        ],
                    ],
                ))),
            },
            None => missing([format!("{base}/depreciation_and_write_downs")]),
        };
        let d = match (
            is.value_adjustments_of_financial_assets,
            is.revaluations_of_financial_assets,
            is.write_downs_of_financial_assets,
        ) {
            (Some(d), _, _) => given(d),
            (None, Some(d18), Some(d19)) => {
                line_value(&[plus("", &given(d18)), minus("", &given(d19))])
            }
            _ => Err(Box::new(NotComputed::missing_input(
                String::new(),
                vec![
                    vec![format!("{base}/value_adjustments_of_financial_assets")],
                    vec![
                        format!("{base}/revaluations_of_financial_assets"),
                        format!("{base}/write_downs_of_financial_assets"),
                    ],
                ],
            ))),
        };
        IncomeItems {
            c15: item(
                is.income_from_equity_investments,
                "income_from_equity_investments",
            ),
            c16: item(is.other_financial_income, "other_financial_income"),
            c17: item(
                is.interest_and_other_financial_charges,
                "interest_and_other_financial_charges",
            ),
            b10,
            d,
            exchange: exchange(is),
        }
    }
}

/// An empty balance sheet, for a year without one.
static EMPTY: StatutoryBalanceSheet = StatutoryBalanceSheet {
    subscribed_capital_unpaid: None,
    intangible_assets: None,
    tangible_assets: None,
    financial_fixed_assets: None,
    fixed_assets: None,
    inventories: None,
    receivables: None,
    current_financial_assets: None,
    hedging_derivative_assets_within_current_financial_assets: None,
    cash: None,
    current_assets: None,
    prepayments_and_accrued_income: None,
    total_assets: None,
    equity: None,
    provisions: None,
    employee_severance_indemnity: None,
    payables: None,
    accruals_and_deferred_income: None,
    total_liabilities_and_equity: None,
};

/// C17-bis of the year, given or derived from its parts (SPEC-0005 R35, R53).
fn exchange(is: &StatutoryIncomeStatement) -> Option<Decimal> {
    is.exchange_gains_and_losses.or_else(|| {
        is.exchange_gains
            .zip(is.exchange_losses)
            .and_then(|(g, l)| g.checked_sub(l))
    })
}

/// The amount given of an aggregate of the statutory balance sheet, its total for a node.
fn leaf(bs: &StatutoryBalanceSheet, key: &str) -> Option<Decimal> {
    match key {
        "intangible_assets" => bs.intangible_assets.as_ref().and_then(|n| n.total),
        "tangible_assets" => bs.tangible_assets.as_ref().and_then(|n| n.total),
        "financial_fixed_assets" => bs.financial_fixed_assets,
        "inventories" => bs.inventories,
        "receivables" => bs.receivables.as_ref().and_then(|n| n.total),
        "current_financial_assets" => bs.current_financial_assets,
        "cash" => bs.cash,
        "prepayments_and_accrued_income" => bs
            .prepayments_and_accrued_income
            .as_ref()
            .and_then(|n| n.total),
        "equity" => bs.equity.as_ref().and_then(|n| n.total),
        "provisions" => bs.provisions.as_ref().and_then(|n| n.total),
        "employee_severance_indemnity" => bs
            .employee_severance_indemnity
            .as_ref()
            .and_then(|n| n.total),
        "payables/financial_debt" => bs
            .payables
            .as_deref()
            .and_then(|p| p.financial_debt.as_ref())
            .and_then(|n| n.total),
        "payables/shareholder_loans" => bs
            .payables
            .as_deref()
            .and_then(|p| p.shareholder_loans.as_ref())
            .and_then(|n| n.total),
        _ => None,
    }
}

/// The exact sum of decimals, rounded once.
fn sum_of(parts: &[Decimal]) -> Amt {
    let exact = Exact::sum(parts.iter().copied());
    match exact.round().value() {
        Some(shown) => Ok(Val { shown, exact }),
        None => Err(Box::new(NotComputed::out_of_range(
            String::new(),
            "its exact value exceeds the decimal range",
            &[],
        ))),
    }
}

/// The exact signed sum of terms, rounded once, without an explain step: an amount read, not a
/// line of the statement.
fn line_value(terms: &[Term<'_>]) -> Amt {
    if let Some(gap) = gap_of(terms.iter().map(|t| t.amount)) {
        return Err(Box::new(gap));
    }
    let exact = terms.iter().fold(Exact::zero(), |acc, t| {
        let v = &t
            .amount
            .as_ref()
            .map(|v| v.exact.clone())
            .unwrap_or_else(|_| Exact::zero());
        if t.plus {
            acc.add(v)
        } else {
            acc.sub(v)
        }
    });
    match exact.round().value() {
        Some(shown) => Ok(Val { shown, exact }),
        None => Err(Box::new(NotComputed::out_of_range(
            String::new(),
            "its exact value exceeds the decimal range",
            &[],
        ))),
    }
}

// ---------------------------------------------------------------- one pair

/// The words, OIC 10 line (Schema 1, December 2016, in English) of a line.
fn describe(id: LineId) -> (&'static str, Option<&'static str>) {
    use LineId as L;
    match id {
        L::ProfitOrLoss => ("Profit or loss for the year", Some("Profit (loss) for the year")),
        L::IncomeTaxes => ("Income taxes", Some("Income taxes")),
        L::NetInterest => ("Interest expense less interest income", Some("Interest expense/(interest income)")),
        L::DividendsReceived => ("Dividends (C15)", Some("(Dividends)")),
        L::GainsLossesOnDisposals => ("Gains or losses on disposals of fixed assets", Some("(Gains)/losses on the disposal of assets")),
        L::ChangeInProvisions => ("Change in provisions and employee severance indemnity", Some("Provisions")),
        L::DepreciationAndAmortisation => ("Depreciation and amortisation", Some("Depreciation and amortisation of fixed assets")),
        L::WriteDownsAndRevaluations => ("Write-downs of fixed assets outside depreciation, and value adjustments of financial assets", Some("Impairment losses; value adjustments of financial assets")),
        L::ChangeInInventories => ("Change in inventories", Some("Decrease/(increase) in inventories")),
        L::ChangeInTradeReceivables => ("Change in trade receivables", Some("Decrease/(increase) in trade receivables")),
        L::ChangeInTradePayables => ("Change in trade payables", Some("Increase/(decrease) in trade payables")),
        L::ChangeInPrepaymentsAndAccruedIncome => ("Change in prepayments and accrued income", Some("Decrease/(increase) in prepayments and accrued income")),
        L::ChangeInAccrualsAndDeferredIncome => ("Change in accruals and deferred income", Some("Increase/(decrease) in accruals and deferred income")),
        L::OtherChangesInWorkingCapital => ("Other changes in working capital", Some("Other changes in net working capital")),
        L::InterestPaid => ("Interest paid", Some("Interest received/(paid)")),
        L::InterestReceived => ("Interest received", Some("Interest received/(paid)")),
        L::DividendsReceivedInCash => ("Dividends received", Some("Dividends received")),
        L::IncomeTaxesPaid => ("Income taxes paid", Some("(Income taxes paid)")),
        L::UseOfProvisions => ("Use of provisions", Some("(Use of provisions)")),
        L::HedgingDerivatives => ("Hedging derivatives", None),
        L::NetInvestmentInFixedAssets => ("Net investment in tangible and intangible fixed assets", Some("Tangible and intangible fixed assets: (investments), disinvestments")),
        L::InvestmentsInFixedAssets => ("Investments in tangible and intangible fixed assets", Some("(Investments)")),
        L::DisinvestmentsOfFixedAssets => ("Disinvestments of tangible and intangible fixed assets", Some("Disinvestments")),
        L::ChangeInFinancialFixedAssets => ("Change in financial fixed assets", Some("Financial fixed assets")),
        L::ChangeInCurrentFinancialAssets => ("Change in current financial assets", Some("Current financial assets")),
        L::ChangeInFinancialReceivables => ("Change in financial receivables", Some("Financial fixed assets")),
        L::ChangeInOtherNonOperatingAssets => ("Change in other non-operating assets", None),
        L::InterestAndDividendsReceived => ("Interest and dividends received", None),
        L::ChangeInFinancialDebt => ("Change in financial debt", Some("Third-party funds: increase (decrease) in short-term bank debt; new loans; (repayment of loans)")),
        L::LoansRaised => ("Loans raised", Some("New loans")),
        L::LoansRepaid => ("Loans repaid", Some("(Repayment of loans)")),
        L::LeasePrincipalRepaid => ("Lease principal repaid", None),
        L::ChangeInShareholderLoans => ("Change in shareholder loans", Some("Third-party funds")),
        L::CapitalContributions => ("Capital contributions", Some("Paid capital increase")),
        L::CapitalRepaid => ("Capital repaid", Some("(Repayment of capital)")),
        L::DividendsPaid => ("Dividends paid", Some("(Dividends and interim dividends paid)")),
        L::OtherEquityMovements => ("Other equity movements", Some("Own funds")),
        L::RightOfUseAssetsAcquired => ("Right-of-use assets acquired under a restated lease", None),
        L::RevaluationsOfFixedAssets => ("Revaluations of fixed assets credited to equity", None),
        L::WriteDownsOfFixedAssets => ("Write-downs of fixed assets outside depreciation and amortisation", None),
        L::ValueAdjustmentsOfFinancialAssets => ("Value adjustments of financial assets (D19 − D18)", None),
        L::ShareholderLoansConvertedToEquity => ("Shareholder loans converted to equity", None),
        L::ChangeInCashFlowHedgeReserve => ("Change in the reserve for hedges of expected cash flows (A.VII)", None),
        L::OperatingActivities => ("Operating activities (A)", None),
        L::InvestingActivities => ("Investing activities (B)", None),
        L::FinancingActivities => ("Financing activities (C)", None),
        L::ChangeInOperatingCash => ("Minus the change in operating cash moved out of the net financial position", None),
        L::ChangeInGrossDebt => ("Minus the change in the gross debt of the net financial position", None),
        L::ChangeInOtherItems => ("Minus the change in the other items of the net financial position", None),
    }
}

/// The computation of one pair: its names, its explain and its entries not computed.
struct Pair<'a> {
    p: usize,
    names: (String, String),
    statements: [String; 2],
    ex: &'a mut Explain,
    not_computed: Vec<NotComputed>,
}

impl Pair<'_> {
    fn out_of_range(&self, what: &str) -> NotComputed {
        NotComputed::out_of_range(
            String::new(),
            format!(
                "the exact value of {what} exceeds the largest decimal, about 7.9 × 10^28; the \
                 other outputs are computed (SPEC-0011 R24)"
            ),
            &[self.statements[0].as_str(), self.statements[1].as_str()],
        )
    }

    fn label(&self, what: &str) -> String {
        format!("{what} ({} to {})", self.names.0, self.names.1)
    }

    /// A line: the exact signed sum of its terms, rounded once, with its step (R20, R23 item 1).
    fn line(&mut self, id: LineId, terms: &[Term<'_>]) -> Amt {
        self.named(&format!("`{}`", id.id()), terms)
    }

    /// A value named `name`: the exact signed sum of its terms, rounded once, with its step.
    fn named(&mut self, name: &str, terms: &[Term<'_>]) -> Amt {
        let value = match line_value(terms) {
            Err(e) if e.reason_code == ReasonCode::OutOfRange => {
                return Err(Box::new(self.out_of_range(name)))
            }
            other => other?,
        };
        let words: Vec<String> = terms
            .iter()
            .enumerate()
            .map(|(n, t)| match (n, t.plus) {
                (0, true) => t.words.clone(),
                (0, false) => format!("− {}", t.words),
                (_, true) => format!("+ {}", t.words),
                (_, false) => format!("− {}", t.words),
            })
            .collect();
        let values: Vec<String> = terms
            .iter()
            .enumerate()
            .map(|(n, t)| {
                let v = t.amount.as_ref().map(|v| v.shown).unwrap_or_default();
                match (n, t.plus) {
                    (0, true) => text(v).to_string(),
                    (0, false) => format!("− {}", operand(v)),
                    (_, true) => format!("+ {}", operand(v)),
                    (_, false) => format!("− {}", operand(v)),
                }
            })
            .collect();
        self.ex.step(
            self.label(name),
            format!("{} = {}", words.join(" "), values.join(" ")),
            value.shown,
        );
        Ok(value)
    }

    /// A total shown line by line: the exact sum of the values shown on its lines, rounded
    /// once, with the exact sum of their exact values beside it (R23 items 2 and 4). A line not
    /// computed stops the total unless it is `optional` (its amount is within another line).
    fn total(&mut self, name: &str, lines: &[(String, &Amt, bool)]) -> Amt {
        if let Some(gap) = gap_of(lines.iter().filter(|(_, _, o)| !o).map(|(_, a, _)| *a)) {
            return Err(Box::new(gap));
        }
        let computed: Vec<(&str, &Val)> = lines
            .iter()
            .filter_map(|(id, a, _)| a.as_ref().ok().map(|v| (id.as_str(), v)))
            .collect();
        let shown_sum = Exact::sum(computed.iter().map(|(_, v)| v.shown));
        let exact = computed
            .iter()
            .fold(Exact::zero(), |acc, (_, v)| acc.add(&v.exact));
        let Some(value) = shown_sum.round().value() else {
            return Err(Box::new(self.out_of_range(name)));
        };
        let words: Vec<&str> = computed.iter().map(|(id, _)| *id).collect();
        let values: Vec<String> = computed
            .iter()
            .enumerate()
            .map(|(n, (_, v))| {
                if n == 0 {
                    text(v.shown).to_string()
                } else {
                    format!("+ {}", operand(v.shown))
                }
            })
            .collect();
        self.ex.step(
            self.label(name),
            format!(
                "{} = {}",
                if words.is_empty() {
                    "no line".to_owned()
                } else {
                    words.join(" + ")
                },
                if values.is_empty() {
                    "0".to_owned()
                } else {
                    values.join(" ")
                }
            ),
            value,
        );
        Ok(Val {
            shown: value,
            exact,
        })
    }

    /// The value of an output, its entry listed at `pointer` when it is not computed (R21).
    fn put(&mut self, pointer: String, a: &Amt) -> Option<Decimal> {
        match a {
            Ok(v) => Some(v.shown),
            Err(e) => {
                let mut e = e.clone();
                e.pointer = pointer;
                self.not_computed.push(*e);
                None
            }
        }
    }

    /// The lines of `section` as written in the result.
    fn lines(
        &mut self,
        section: &str,
        list: &str,
        lines: Vec<(LineId, Amt)>,
    ) -> Vec<StatementLine> {
        lines
            .into_iter()
            .enumerate()
            .map(|(n, (id, a))| {
                let (label, oic) = describe(id);
                StatementLine {
                    id,
                    label: label.to_owned(),
                    oic10_line: oic,
                    value: self.put(
                        format!("/value/pairs/{}/{section}/{list}/{n}/value", self.p),
                        &a,
                    ),
                }
            })
            .collect()
    }
}

/// What every pair shares: the input, the classification and the movements.
struct Shared<'a> {
    input: &'a CashFlowsInput,
    classification: InterestAndDividends,
    hedging: Option<HedgedSection>,
}

/// The movement of the later date of a pair, with its position, if any.
fn movement_of(input: &CashFlowsInput, date: Date) -> Option<(usize, &Movement)> {
    input
        .movements
        .iter()
        .enumerate()
        .find(|(_, m)| m.date == date)
}

/// The lines of a total: each line's id, amount and whether a null leaves the total computed.
fn rows(lines: &[(LineId, Amt)], optional: impl Fn(LineId) -> bool) -> Vec<(String, &Amt, bool)> {
    lines
        .iter()
        .map(|(i, a)| (i.id(), a, optional(*i)))
        .collect()
}

/// One pair computed, with what its checks compare.
struct PairResult {
    pair: CashFlowPair,
    checks: Vec<Check>,
    warnings: Vec<(WarningCode, String, String)>,
    not_computed: Vec<NotComputed>,
}

#[allow(clippy::too_many_lines)]
fn pair(
    shared: &Shared<'_>,
    reading: &Reading<'_>,
    p: usize,
    ex: &mut Explain,
) -> Result<PairResult> {
    let (oa, ob) = (&reading.output.years[p], &reading.output.years[p + 1]);
    let dated = |y: &YearOutput| {
        y.date.ok_or(FairmarkError::Internal(
            "statements.cash_flows: a year of a pair has no date",
        ))
    };
    let (from_date, to_date) = (dated(oa)?, dated(ob)?);
    let name = |y: &YearOutput, d: Date| y.label.clone().unwrap_or_else(|| d.to_string());
    let names = (name(oa, from_date), name(ob, to_date));
    let (a, b) = (reading.year(p), reading.year(p + 1));
    let inc = reading.income(p + 1);
    let mut c = Pair {
        p,
        names: names.clone(),
        statements: [a.statement.clone(), b.statement.clone()],
        ex,
        not_computed: Vec::new(),
    };
    let movement = movement_of(shared.input, to_date);
    let k = movement.map(|(k, _)| k);
    let mv = movement.map(|(_, m)| m);
    let at = |field: &str| match k {
        Some(k) => format!("/movements/{k}/{field}"),
        None => "/movements".to_owned(),
    };
    let moved = |v: Option<Decimal>, field: &str| match v {
        Some(v) => given(v),
        None => missing([at(field)]),
    };
    let interest_paid = moved(mv.and_then(|m| m.interest_paid), "interest_paid");
    let interest_received = moved(mv.and_then(|m| m.interest_received), "interest_received");
    let dividends_cash = moved(mv.and_then(|m| m.dividends_received), "dividends_received");
    let taxes_paid = moved(mv.and_then(|m| m.income_taxes_paid), "income_taxes_paid");
    let use_given = mv.and_then(|m| m.use_of_provisions);
    let use_of_provisions = moved(use_given, "use_of_provisions");
    let disposals = mv.and_then(|m| m.disposals.as_ref());
    let (proceeds, carrying) = match disposals {
        Some(d) => (given(d.proceeds), given(d.carrying_amount)),
        None => (zero(), zero()),
    };
    let revaluations = match mv.and_then(|m| m.revaluations) {
        Some(v) => given(v),
        None => zero(),
    };
    let conversions = mv.and_then(|m| m.shareholder_loans_converted_to_equity);
    let conversions_amt = conversions.map_or_else(zero, given);
    let n = &names;
    let by_source = shared.classification == InterestAndDividends::BySource;

    // Amendment A4: derivatives given in a year of the pair.
    let not_zero = |x: &Amt| shown(x).is_some_and(|v| !v.is_zero());
    let derivatives = [
        &a.derivative_liabilities,
        &b.derivative_liabilities,
        &a.hedging_derivative_assets,
        &b.hedging_derivative_assets,
    ]
    .into_iter()
    .any(not_zero);
    let reserve_moved =
        derivatives && a.cash_flow_hedge_reserve.is_some() && b.cash_flow_hedge_reserve.is_some();
    let (reserve_a, reserve_b) = (
        a.cash_flow_hedge_reserve.map_or_else(zero, given),
        b.cash_flow_hedge_reserve.map_or_else(zero, given),
    );
    let section_needed = derivatives && shared.hedging.is_none();
    let choice =
        || {
            NotComputed::choice_required(
            String::new(),
            "derivatives are given: the section of the hedged item, where their cash flows are \
             presented, must be chosen (Amendment A4); it is never assumed",
            vec![Permitted {
                pointer: "/classification/hedging_derivatives".to_owned(),
                values: HedgedSection::VALUES.iter().map(|v| (*v).to_owned()).collect(),
            }],
        )
        };
    let hedging_line = if derivatives {
        let mut terms = vec![];
        terms.extend(negated(change(
            "hedging derivative assets",
            &a.hedging_derivative_assets,
            &b.hedging_derivative_assets,
            n,
        )));
        terms.extend(change(
            "derivative liabilities",
            &a.derivative_liabilities,
            &b.derivative_liabilities,
            n,
        ));
        if reserve_moved {
            terms.extend(change("A.VII", &reserve_a, &reserve_b, n));
        }
        if section_needed {
            Some(Err(Box::new(choice())))
        } else {
            Some(c.line(LineId::HedgingDerivatives, &terms))
        }
    } else {
        None
    };
    let hedging_in = |s: HedgedSection| match (&hedging_line, shared.hedging) {
        (Some(l), Some(h)) if h == s => Some(l.clone()),
        _ => None,
    };

    // A.4, line 1
    let profit = c.line(
        LineId::ProfitOrLoss,
        &[plus(format!("net income {}", n.1), &b.net_income)],
    );
    let taxes = c.line(
        LineId::IncomeTaxes,
        &[plus(format!("income taxes {}", n.1), &b.income_taxes)],
    );
    let net_interest = c.line(
        LineId::NetInterest,
        &[
            plus("C17", &inc.c17),
            plus("lease interest", &b.lease_interest),
            minus("C16", &inc.c16),
        ],
    );
    let dividends = c.line(LineId::DividendsReceived, &[minus("C15", &inc.c15)]);
    let gains = c.line(
        LineId::GainsLossesOnDisposals,
        &[
            minus("proceeds", &proceeds),
            plus("carrying amount", &carrying),
        ],
    );
    let line1_lines = [
        (LineId::ProfitOrLoss, profit),
        (LineId::IncomeTaxes, taxes),
        (LineId::NetInterest, net_interest),
        (LineId::DividendsReceived, dividends),
        (LineId::GainsLossesOnDisposals, gains),
    ];
    let line1 = c.total("`line_1`", &rows(&line1_lines, |_| false));

    // A.4, line 2
    let mut prov_terms = vec![];
    prov_terms.extend(change("provisions B", &a.provisions, &b.provisions, n));
    prov_terms.extend(change(
        "employee severance indemnity",
        &a.severance,
        &b.severance,
        n,
    ));
    if use_given.is_some() {
        prov_terms.push(plus("use of provisions", &use_of_provisions));
    }
    let provisions = c.line(LineId::ChangeInProvisions, &prov_terms);
    let depreciation = c.line(
        LineId::DepreciationAndAmortisation,
        &[plus(
            format!("depreciation and amortisation {}", n.1),
            &b.depreciation,
        )],
    );
    let write_downs = c.line(
        LineId::WriteDownsAndRevaluations,
        &[
            plus("B10 a to c", &inc.b10),
            plus("lease depreciation", &b.lease_depreciation),
            minus("depreciation and amortisation", &b.depreciation),
            minus("D", &inc.d),
        ],
    );
    let line2_lines = [
        (LineId::ChangeInProvisions, provisions),
        (LineId::DepreciationAndAmortisation, depreciation),
        (LineId::WriteDownsAndRevaluations, write_downs),
    ];
    let mut l2 = vec![("line_1".to_owned(), &line1, false)];
    l2.extend(rows(&line2_lines, |_| false));
    let line2 = c.total("`line_2`", &l2);

    // A.4, working capital
    let inventories = c.line(
        LineId::ChangeInInventories,
        &negated(change("C.I", &a.c1, &b.c1, n)).collect::<Vec<_>>(),
    );
    let trade_receivables = c.line(
        LineId::ChangeInTradeReceivables,
        &negated(change(
            "trade receivables",
            &a.trade_receivables,
            &b.trade_receivables,
            n,
        ))
        .collect::<Vec<_>>(),
    );
    let trade_payables = c.line(
        LineId::ChangeInTradePayables,
        &change("trade payables", &a.trade_payables, &b.trade_payables, n),
    );
    let prepayments = c.line(
        LineId::ChangeInPrepaymentsAndAccruedIncome,
        &negated(change("assets D", &a.prepayments, &b.prepayments, n)).collect::<Vec<_>>(),
    );
    let accruals = c.line(
        LineId::ChangeInAccrualsAndDeferredIncome,
        &change("liabilities E", &a.accruals, &b.accruals, n),
    );
    // The cash amount lines, with the value each takes in the statement.
    let paid_value = c.line(
        LineId::InterestPaid,
        &[minus("interest paid", &interest_paid)],
    );
    let received_value = c.line(
        LineId::InterestReceived,
        &[plus("interest received", &interest_received)],
    );
    let dividends_value = c.line(
        LineId::DividendsReceivedInCash,
        &[plus("dividends received", &dividends_cash)],
    );
    let taxes_value = c.line(
        LineId::IncomeTaxesPaid,
        &[minus("income taxes paid", &taxes_paid)],
    );
    let use_value = c.line(
        LineId::UseOfProvisions,
        &[minus("use of provisions", &use_of_provisions)],
    );
    fn wc_of(y: &YearAmounts) -> Vec<Term<'_>> {
        vec![
            plus("C.I", &y.c1),
            plus("C.II", &y.c2),
            minus("financial receivables", &y.financial_receivables),
            minus("non-operating receivables", &y.non_operating_receivables),
            plus("assets D", &y.prepayments),
            minus("payables D", &y.payables_rest),
            plus("intercompany financing", &y.intercompany),
            minus("liabilities E", &y.accruals),
        ]
    }
    let mut residual_terms: Vec<Term<'_>> = Vec::new();
    for t in negated(wc_of(&b)) {
        residual_terms.push(Term {
            words: format!("{} {}", t.words, n.1),
            ..t
        });
    }
    for t in wc_of(&a) {
        residual_terms.push(Term {
            words: format!("{} {}", t.words, n.0),
            ..t
        });
    }
    residual_terms.push(minus("income_taxes", &line1_lines[1].1));
    residual_terms.push(minus("net_interest", &line1_lines[2].1));
    residual_terms.push(minus("dividends_received", &line1_lines[3].1));
    // The cash amounts given, wherever they sit (Amendment A.4); under `by_source` interest and
    // dividends are needed, under `operating` a cash amount not given counts 0.
    let counted = |v: &Amt, needed: bool| -> Amt {
        match v {
            Err(_) if !needed => zero(),
            other => other.clone(),
        }
    };
    let cash_terms = [
        counted(&paid_value, by_source),
        counted(&received_value, by_source),
        counted(&dividends_value, by_source),
        counted(&taxes_value, false),
    ];
    for (t, w) in cash_terms.iter().zip([
        "interest_paid",
        "interest_received",
        "dividends_received_in_cash",
        "income_taxes_paid",
    ]) {
        residual_terms.push(minus(w, t));
    }
    let detail_wc = [
        (LineId::ChangeInInventories, &inventories),
        (LineId::ChangeInTradeReceivables, &trade_receivables),
        (LineId::ChangeInTradePayables, &trade_payables),
        (LineId::ChangeInPrepaymentsAndAccruedIncome, &prepayments),
        (LineId::ChangeInAccrualsAndDeferredIncome, &accruals),
    ];
    for (id, v) in &detail_wc {
        if v.is_ok() {
            residual_terms.push(minus(id.id(), v));
        }
    }
    let residual = c.line(LineId::OtherChangesInWorkingCapital, &residual_terms);
    let wc_lines: Vec<(LineId, Amt)> = detail_wc
        .iter()
        .map(|(i, v)| (*i, (*v).clone()))
        .chain(std::iter::once((
            LineId::OtherChangesInWorkingCapital,
            residual.clone(),
        )))
        .collect();
    let wc_optional = |id: LineId| {
        matches!(
            id,
            LineId::ChangeInTradeReceivables | LineId::ChangeInTradePayables
        )
    };
    let wc_total = c.total("`working_capital_total`", &rows(&wc_lines, wc_optional));
    // The relation of the working capital lines (R23 item 4): their exact sum is the change in
    // working capital less the accruals of line 1 and the cash amounts, on exact values.
    let wc_check = match (&wc_total, &residual) {
        (Ok(_), Ok(_)) => CheckStatus::Reconciled,
        _ => CheckStatus::NotChecked,
    };

    let mut other_lines: Vec<(LineId, Amt)> = Vec::new();
    if !by_source {
        other_lines.push((LineId::InterestPaid, paid_value.clone()));
        other_lines.push((LineId::InterestReceived, received_value.clone()));
        other_lines.push((LineId::DividendsReceivedInCash, dividends_value.clone()));
    }
    other_lines.push((LineId::IncomeTaxesPaid, taxes_value.clone()));
    other_lines.push((LineId::UseOfProvisions, use_value.clone()));
    if let Some(h) = hedging_in(HedgedSection::Operating) {
        other_lines.push((LineId::HedgingDerivatives, h));
    }
    let other_optional = |id: LineId| !matches!(id, LineId::HedgingDerivatives);
    let other_total = c.total(
        "`other_adjustments_total`",
        &rows(&other_lines, other_optional),
    );
    let mut l3 = vec![("line_2".to_owned(), &line2, false)];
    l3.extend(rows(&wc_lines, wc_optional));
    let line3 = c.total("`line_3`", &l3);
    let mut la = vec![("line_3".to_owned(), &line3, false)];
    la.extend(rows(&other_lines, other_optional));
    let mut total_a = c.total("`operating_activities` total", &la);
    if section_needed {
        total_a = Err(Box::new(choice()));
    }

    // A.5, investing
    let net_terms = {
        let mut t = vec![];
        t.extend(negated(change("B.I", &a.b1, &b.b1, n)));
        t.extend(negated(change("B.II", &a.b2, &b.b2, n)));
        t.push(minus("B10 a to c", &inc.b10));
        t.push(plus("revaluations", &revaluations));
        t.push(plus("proceeds", &proceeds));
        t.push(minus("carrying amount", &carrying));
        t
    };
    let net_investment = c.line(LineId::NetInvestmentInFixedAssets, &net_terms);
    let mut details_b: Vec<(LineId, Amt)> = Vec::new();
    let mut disposals_check = CheckStatus::NotChecked;
    if disposals.is_some() {
        if let Ok(net) = &net_investment {
            let mut t = vec![];
            t.extend(negated(change("B.I", &a.b1, &b.b1, n)));
            t.extend(negated(change("B.II", &a.b2, &b.b2, n)));
            t.push(minus("B10 a to c", &inc.b10));
            t.push(plus("revaluations", &revaluations));
            t.push(minus("carrying amount", &carrying));
            let investments = c.line(LineId::InvestmentsInFixedAssets, &t);
            if let Ok(v) = &investments {
                if v.exact.compare(&Exact::zero()).is_gt() {
                    return Err(gross_investment_error(
                        shared.input,
                        reading,
                        p,
                        k,
                        &v.exact,
                    ));
                }
            }
            let disinvestments = c.line(
                LineId::DisinvestmentsOfFixedAssets,
                &[plus("proceeds", &proceeds)],
            );
            if let (Ok(i), Ok(d)) = (&investments, &disinvestments) {
                if !i.exact.add(&d.exact).compare(&net.exact).is_eq() {
                    return Err(FairmarkError::Internal(
                        "statements.cash_flows: disposals_within_investment",
                    ));
                }
                disposals_check = CheckStatus::Reconciled;
            }
            details_b.push((LineId::InvestmentsInFixedAssets, investments));
            details_b.push((LineId::DisinvestmentsOfFixedAssets, disinvestments));
        }
    }
    let ffa = {
        let mut t: Vec<Term<'_>> = negated(change("B.III", &a.b3, &b.b3, n)).collect();
        t.push(plus("D", &inc.d));
        c.line(LineId::ChangeInFinancialFixedAssets, &t)
    };
    let c3_of = |y: &YearAmounts| {
        line_value(&[
            plus("", &y.c3),
            minus("", &y.non_operating_c3),
            minus("", &y.hedging_derivative_assets),
        ])
    };
    let (c3a, c3b) = (c3_of(&a), c3_of(&b));
    let current_financial = c.line(
        LineId::ChangeInCurrentFinancialAssets,
        &negated(change(
            "C.III less its non-operating and hedging parts",
            &c3a,
            &c3b,
            n,
        ))
        .collect::<Vec<_>>(),
    );
    let financial_receivables = c.line(
        LineId::ChangeInFinancialReceivables,
        &negated(change(
            "financial receivables",
            &a.financial_receivables,
            &b.financial_receivables,
            n,
        ))
        .collect::<Vec<_>>(),
    );
    let noa = {
        let mut t: Vec<Term<'_>> = negated(change(
            "non-operating receivables",
            &a.non_operating_receivables,
            &b.non_operating_receivables,
            n,
        ))
        .collect();
        t.extend(negated(change(
            "non-operating C.III",
            &a.non_operating_c3,
            &b.non_operating_c3,
            n,
        )));
        c.line(LineId::ChangeInOtherNonOperatingAssets, &t)
    };
    let mut invest_lines: Vec<(LineId, Amt)> = vec![
        (LineId::NetInvestmentInFixedAssets, net_investment.clone()),
        (LineId::ChangeInFinancialFixedAssets, ffa),
        (LineId::ChangeInCurrentFinancialAssets, current_financial),
        (LineId::ChangeInFinancialReceivables, financial_receivables),
        (LineId::ChangeInOtherNonOperatingAssets, noa),
    ];
    if by_source {
        let v = c.line(
            LineId::InterestAndDividendsReceived,
            &[
                plus("interest received", &interest_received),
                plus("dividends received", &dividends_cash),
            ],
        );
        invest_lines.push((LineId::InterestAndDividendsReceived, v));
    }
    if let Some(h) = hedging_in(HedgedSection::Investing) {
        invest_lines.push((LineId::HedgingDerivatives, h));
    }
    let mut total_b = c.total(
        "`investing_activities` total",
        &rows(&invest_lines, |_| false),
    );
    if section_needed {
        total_b = Err(Box::new(choice()));
    }

    // A.6, financing
    let debt_terms = {
        let mut t: Vec<Term<'_>> =
            change("financial debt", &a.financial_debt, &b.financial_debt, n)
                .into_iter()
                .collect();
        t.extend(change(
            "intercompany financing",
            &a.intercompany,
            &b.intercompany,
            n,
        ));
        t
    };
    let financial_debt = c.line(LineId::ChangeInFinancialDebt, &debt_terms);
    let mut details_c: Vec<(LineId, Amt)> = Vec::new();
    let mut loans_check = CheckStatus::NotChecked;
    let (raised, repaid) = (
        mv.and_then(|m| m.loans_raised),
        mv.and_then(|m| m.loans_repaid),
    );
    if raised.is_some() || repaid.is_some() {
        if let Ok(debt) = &financial_debt {
            let (r, q) = loans(shared.input, reading, p, k, raised, repaid, &debt.exact)?;
            let raised_line = c.line(LineId::LoansRaised, &[plus("loans raised", &r)]);
            let repaid_line = c.line(LineId::LoansRepaid, &[minus("loans repaid", &q)]);
            loans_check = CheckStatus::Reconciled;
            details_c.push((LineId::LoansRaised, raised_line));
            details_c.push((LineId::LoansRepaid, repaid_line));
        }
    }
    let lease_principal = c.line(
        LineId::LeasePrincipalRepaid,
        &[
            plus(format!("lease liability {}", n.1), &b.lease_liability),
            minus(format!("lease liability {}", n.0), &a.lease_liability),
            minus(format!("lease asset {}", n.1), &b.lease_asset),
            plus(format!("lease asset {}", n.0), &a.lease_asset),
            minus("lease depreciation", &b.lease_depreciation),
        ],
    );
    let shareholder_loans = {
        let mut t: Vec<Term<'_>> = change(
            "shareholder loans",
            &a.shareholder_loans,
            &b.shareholder_loans,
            n,
        )
        .into_iter()
        .collect();
        if conversions.is_some() {
            t.push(plus(
                "shareholder loans converted to equity",
                &conversions_amt,
            ));
        }
        c.line(LineId::ChangeInShareholderLoans, &t)
    };
    let contributions = c.line(
        LineId::CapitalContributions,
        &[plus(
            "capital contributions",
            &moved(
                mv.and_then(|m| m.capital_contributions),
                "capital_contributions",
            ),
        )],
    );
    let capital_repaid = c.line(
        LineId::CapitalRepaid,
        &[minus(
            "capital repaid",
            &moved(mv.and_then(|m| m.capital_repaid), "capital_repaid"),
        )],
    );
    let dividends_paid = c.line(
        LineId::DividendsPaid,
        &[minus(
            "dividends paid",
            &moved(mv.and_then(|m| m.dividends_paid), "dividends_paid"),
        )],
    );
    let equity_terms = {
        let mut t: Vec<Term<'_>> = change("equity A", &a.equity, &b.equity, n)
            .into_iter()
            .collect();
        t.extend(change(
            "lease equity effect",
            &a.lease_equity,
            &b.lease_equity,
            n,
        ));
        t.extend(negated(change(
            "subscribed capital unpaid",
            &a.unpaid,
            &b.unpaid,
            n,
        )));
        t.push(minus(format!("net income {}", n.1), &b.net_income));
        t.push(minus("revaluations", &revaluations));
        if conversions.is_some() {
            t.push(minus(
                "shareholder loans converted to equity",
                &conversions_amt,
            ));
        }
        if reserve_moved {
            t.extend(negated(change("A.VII", &reserve_a, &reserve_b, n)));
        }
        for (w, v) in [
            ("capital_contributions", &contributions),
            ("capital_repaid", &capital_repaid),
            ("dividends_paid", &dividends_paid),
        ] {
            if v.is_ok() {
                t.push(minus(w, v));
            }
        }
        t
    };
    let other_equity = c.line(LineId::OtherEquityMovements, &equity_terms);
    let mut finance_lines: Vec<(LineId, Amt)> = vec![
        (LineId::ChangeInFinancialDebt, financial_debt),
        (LineId::LeasePrincipalRepaid, lease_principal),
        (LineId::ChangeInShareholderLoans, shareholder_loans),
        (LineId::CapitalContributions, contributions),
        (LineId::CapitalRepaid, capital_repaid),
        (LineId::DividendsPaid, dividends_paid),
        (LineId::OtherEquityMovements, other_equity),
    ];
    if by_source {
        finance_lines.push((LineId::InterestPaid, paid_value.clone()));
    }
    if let Some(h) = hedging_in(HedgedSection::Financing) {
        finance_lines.push((LineId::HedgingDerivatives, h));
    }
    let equity_optional = |id: LineId| {
        matches!(
            id,
            LineId::CapitalContributions | LineId::CapitalRepaid | LineId::DividendsPaid
        )
    };
    let mut total_c = c.total(
        "`financing_activities` total",
        &rows(&finance_lines, equity_optional),
    );
    if section_needed {
        total_c = Err(Box::new(choice()));
    }

    // R16: cash and its change, one exact subtraction.
    let change_in_cash = c.named("`change_in_cash`", &change("cash", &a.cash, &b.cash, n));
    let flows = gap_of([&total_a, &total_b, &total_c]).is_none();
    let mut checks = Vec::new();
    let cash_check = match (&total_a, &total_b, &total_c, &change_in_cash) {
        (Ok(x), Ok(y), Ok(z), Ok(w)) if flows => {
            if !x
                .exact
                .add(&y.exact)
                .add(&z.exact)
                .compare(&w.exact)
                .is_eq()
            {
                return Err(FairmarkError::Internal(
                    "statements.cash_flows: change_in_cash_equals_flows",
                ));
            }
            CheckStatus::Reconciled
        }
        _ => CheckStatus::NotChecked,
    };

    // A.8, non-cash transactions
    let mut non_cash_lines: Vec<(LineId, Amt)> = Vec::new();
    if a.lease_given || b.lease_given {
        let v = c.line(
            LineId::RightOfUseAssetsAcquired,
            &[
                plus(format!("lease asset {}", n.1), &b.lease_asset),
                minus(format!("lease asset {}", n.0), &a.lease_asset),
                plus("lease depreciation", &b.lease_depreciation),
            ],
        );
        non_cash_lines.push((LineId::RightOfUseAssetsAcquired, v));
    }
    if mv.and_then(|m| m.revaluations).is_some() {
        let v = c.line(
            LineId::RevaluationsOfFixedAssets,
            &[plus("revaluations", &revaluations)],
        );
        non_cash_lines.push((LineId::RevaluationsOfFixedAssets, v));
    }
    if inc.b10.is_ok() {
        let v = c.line(
            LineId::WriteDownsOfFixedAssets,
            &[
                plus("B10 a to c", &inc.b10),
                plus("lease depreciation", &b.lease_depreciation),
                minus("depreciation and amortisation", &b.depreciation),
            ],
        );
        non_cash_lines.push((LineId::WriteDownsOfFixedAssets, v));
    }
    if inc.d.is_ok() {
        let v = c.line(
            LineId::ValueAdjustmentsOfFinancialAssets,
            &[minus("D", &inc.d)],
        );
        non_cash_lines.push((LineId::ValueAdjustmentsOfFinancialAssets, v));
    }
    if conversions.is_some() {
        let v = c.line(
            LineId::ShareholderLoansConvertedToEquity,
            &[plus(
                "shareholder loans converted to equity",
                &conversions_amt,
            )],
        );
        non_cash_lines.push((LineId::ShareholderLoansConvertedToEquity, v));
    }
    if reserve_moved {
        let v = c.line(
            LineId::ChangeInCashFlowHedgeReserve,
            &change("A.VII", &reserve_a, &reserve_b, n),
        );
        non_cash_lines.push((LineId::ChangeInCashFlowHedgeReserve, v));
    }
    let non_cash_total = c.total(
        "`non_cash_transactions` total",
        &rows(&non_cash_lines, |_| false),
    );

    // A.8, the reconciliation with the net financial position
    let opcash = c.line(
        LineId::ChangeInOperatingCash,
        &negated(change(
            "operating cash",
            &a.operating_cash,
            &b.operating_cash,
            n,
        ))
        .collect::<Vec<_>>(),
    );
    let gross = c.line(
        LineId::ChangeInGrossDebt,
        &negated(change("gross debt", &a.gross_debt, &b.gross_debt, n)).collect::<Vec<_>>(),
    );
    let others = c.line(
        LineId::ChangeInOtherItems,
        &negated(change("other items", &a.other_items, &b.other_items, n)).collect::<Vec<_>>(),
    );
    let rec_lines: Vec<(LineId, Amt)> = vec![
        (LineId::OperatingActivities, total_a.clone()),
        (LineId::InvestingActivities, total_b.clone()),
        (LineId::FinancingActivities, total_c.clone()),
        (LineId::ChangeInOperatingCash, opcash),
        (LineId::ChangeInGrossDebt, gross),
        (LineId::ChangeInOtherItems, others),
    ];
    let reconciliation = c.total(
        "`net_financial_position_reconciliation` total",
        &rows(&rec_lines, |_| false),
    );
    let nfp_check = match &reconciliation {
        Ok(r) => {
            // − Δ NFP on exact values, NFP = gross debt − cash of the net financial position +
            // other items, the cash being C.IV less operating cash (R6).
            let nfp = |y: &YearAmounts| -> Option<Exact> {
                let (g, cash, op, o) = (
                    y.gross_debt.as_ref().ok()?,
                    y.cash.as_ref().ok()?,
                    y.operating_cash.as_ref().ok()?,
                    y.other_items.as_ref().ok()?,
                );
                Some(g.exact.sub(&cash.exact).add(&op.exact).add(&o.exact))
            };
            match (nfp(&a), nfp(&b)) {
                (Some(x), Some(y)) => {
                    if !r.exact.compare(&x.sub(&y)).is_eq() {
                        return Err(FairmarkError::Internal(
                            "statements.cash_flows: net_financial_position_reconciles",
                        ));
                    }
                    CheckStatus::Reconciled
                }
                _ => CheckStatus::NotChecked,
            }
        }
        Err(_) => CheckStatus::NotChecked,
    };
    for (id, status) in [
        ("change_in_cash_equals_flows", cash_check),
        ("disposals_within_investment", disposals_check),
        ("loans_within_change", loans_check),
        ("net_financial_position_reconciles", nfp_check),
        ("working_capital_lines_sum", wc_check),
    ] {
        checks.push(Check {
            id: id.to_owned(),
            status,
            pointer: format!("/value/pairs/{p}"),
            pointers: Vec::new(),
        });
    }

    // R18, R19: the free cash flows
    let (lines, fcff, fcfe) =
        free_cash_flows(&mut c, shared, (&a, &b), &inc, &revaluations, to_date)?;

    // Warnings (Interfaces)
    let mut warnings = Vec::new();
    if disposals.is_none() {
        warnings.push((
            WarningCode::DisposalResultsInOperating,
            format!("/value/pairs/{p}"),
            format!(
                "{} to {}: no disposals are given, so the default none applies: any gain or loss \
                 on disposals stays in operating activities and the disposals are within the net \
                 investment of investing activities; the change in cash is exact; give \
                 `disposals` to present them at the price realised",
                n.0, n.1
            ),
        ));
    }
    if mv.and_then(|m| m.revaluations).is_none() {
        if let (Some(x), Some(y)) = (a.revaluation_reserves, b.revaluation_reserves) {
            if y > x {
                let i: usize = ob.input_pointer["/years/".len()..].parse().unwrap_or(p + 1);
                warnings.push((
                    WarningCode::RevaluationReserveIncrease,
                    format!("/years/{i}/statutory/balance_sheet/equity/revaluation_reserves"),
                    format!(
                        "{} to {}: the revaluation reserves (A.III) rise from {} to {} while no \
                         revaluation is given: the default none reads the increase as an \
                         investment in fixed assets and an equity movement; give `revaluations` \
                         to exclude it as a non-cash transaction",
                        n.0,
                        n.1,
                        text(x),
                        text(y)
                    ),
                ));
            }
        }
    }
    if inc.exchange.is_some_and(|v| !v.is_zero()) {
        warnings.push((
            WarningCode::ExchangeEffectNotSeparated,
            format!("/value/pairs/{p}"),
            format!(
                "{} to {}: exchange gains and losses (C17-bis) are not zero; the effect of \
                 exchange rates on cash is not separated and stays within the flows (R26)",
                n.0, n.1
            ),
        ));
    }

    // The result, with every output not computed listed (R21).
    let at = |section: &str, key: &str| format!("/value/pairs/{p}/{section}/{key}");
    let mut op_lines: Vec<(LineId, Amt)> = line1_lines.into_iter().collect();
    op_lines.extend(line2_lines);
    op_lines.extend(wc_lines);
    op_lines.extend(other_lines);
    let operating = OperatingActivities {
        lines: c.lines("operating_activities", "lines", op_lines),
        profit_before_tax: c.put(
            at("operating_activities", "profit_before_tax"),
            &b.profit_before_tax,
        ),
        line_1: c.put(at("operating_activities", "line_1"), &line1),
        line_2: c.put(at("operating_activities", "line_2"), &line2),
        line_3: c.put(at("operating_activities", "line_3"), &line3),
        working_capital_total: c.put(
            at("operating_activities", "working_capital_total"),
            &wc_total,
        ),
        other_adjustments_total: c.put(
            at("operating_activities", "other_adjustments_total"),
            &other_total,
        ),
        total: c.put(at("operating_activities", "total"), &total_a),
    };
    let investing = Section {
        lines: c.lines("investing_activities", "lines", invest_lines),
        details: c.lines("investing_activities", "details", details_b),
        total: c.put(at("investing_activities", "total"), &total_b),
    };
    let financing = Section {
        lines: c.lines("financing_activities", "lines", finance_lines),
        details: c.lines("financing_activities", "details", details_c),
        total: c.put(at("financing_activities", "total"), &total_c),
    };
    let non_cash = Lines {
        lines: c.lines("non_cash_transactions", "lines", non_cash_lines),
        total: c.put(at("non_cash_transactions", "total"), &non_cash_total),
    };
    let rec = Lines {
        lines: c.lines("net_financial_position_reconciliation", "lines", rec_lines),
        total: c.put(
            at("net_financial_position_reconciliation", "total"),
            &reconciliation,
        ),
    };
    let base = format!("/value/pairs/{p}");
    let pair = CashFlowPair {
        from_date,
        to_date,
        from_label: oa.label.clone(),
        to_label: ob.label.clone(),
        cash_at_start: c.put(format!("{base}/cash_at_start"), &a.cash),
        cash_at_end: c.put(format!("{base}/cash_at_end"), &b.cash),
        change_in_cash: c.put(format!("{base}/change_in_cash"), &change_in_cash),
        operating_activities: operating,
        investing_activities: investing,
        financing_activities: financing,
        non_cash_transactions: non_cash,
        net_financial_position_reconciliation: rec,
        free_cash_flow_lines: match lines {
            Ok(l) => Some(l),
            Err(e) => {
                c.put(format!("{base}/free_cash_flow_lines"), &Err(e));
                None
            }
        },
        free_cash_flow_to_firm: c.put(format!("{base}/free_cash_flow_to_firm"), &fcff),
        free_cash_flow_to_equity: c.put(format!("{base}/free_cash_flow_to_equity"), &fcfe),
    };
    Ok(PairResult {
        pair,
        checks,
        warnings,
        not_computed: c.not_computed,
    })
}

/// R18, R19: the free cash flow lines of the later year and, with a tax basis, the free cash
/// flows of `dcf.free_cash_flows` (version 5) through its typed function. An error of that
/// function is never returned: a value beyond the range is `out_of_range` (R24).
#[allow(clippy::too_many_lines)]
fn free_cash_flows(
    c: &mut Pair<'_>,
    shared: &Shared<'_>,
    (a, b): (&YearAmounts, &YearAmounts),
    inc: &IncomeItems,
    revaluations: &Amt,
    date: Date,
) -> Result<(
    std::result::Result<FreeCashFlowLines, Box<NotComputed>>,
    Amt,
    Amt,
)> {
    let n = c.names.clone();
    let capex = c.named(
        "`capital_expenditure` implied",
        &[
            plus(
                format!("operating fixed assets {}", n.1),
                &b.operating_fixed_assets,
            ),
            minus(
                format!("operating fixed assets {}", n.0),
                &a.operating_fixed_assets,
            ),
            plus("B10 a to c", &inc.b10),
            plus("lease depreciation", &b.lease_depreciation),
            minus("revaluations", revaluations),
        ],
    );
    let nwc = c.named(
        "`change_in_net_working_capital`",
        &change(
            "operating working capital",
            &a.operating_working_capital,
            &b.operating_working_capital,
            &n,
        ),
    );
    let provisions = c.named(
        "change in operating provisions",
        &change(
            "operating provisions",
            &a.operating_provisions,
            &b.operating_provisions,
            &n,
        ),
    );
    let net_borrowing = c.named(
        "`net_borrowing`",
        &change("gross debt", &a.gross_debt, &b.gross_debt, &n),
    );
    let v = |x: &Amt| x.as_ref().map(|v| v.shown).unwrap_or_default();
    let negative = [
        ("depreciation and amortisation", shown(&b.depreciation)),
        (
            "interest and other financial charges",
            shown(&b.interest_charges),
        ),
    ]
    .into_iter()
    .find_map(|(what, x)| {
        x.filter(|x| x.is_sign_negative() && !x.is_zero())
            .map(|x| (what, x))
    });
    if let Some((what, x)) = negative {
        let e = NotComputed::not_applicable(
            String::new(),
            format!(
                "the {what} of the later year is negative as reorganised ({}): \
                 `dcf.free_cash_flows` takes it zero or more, so the free cash flows are not \
                 computed and the amount is not moved to another line (SPEC-0011 R19)",
                text(x)
            ),
        );
        let e = Box::new(e);
        return Ok((Err(e.clone()), Err(e.clone()), Err(e)));
    }
    let needed = [
        &b.operating_profit,
        &b.depreciation,
        &capex,
        &nwc,
        &provisions,
    ];
    if let Some(gap) = gap_of(needed) {
        let gap = Box::new(gap);
        return Ok((Err(gap.clone()), Err(gap.clone()), Err(gap)));
    }
    let implied = v(&capex);
    let mut adjustments = vec![fcf::Adjustment {
        label: "Change in operating provisions".to_owned(),
        value: v(&provisions),
    }];
    if implied.is_sign_negative() && !implied.is_zero() {
        adjustments.push(fcf::Adjustment {
            label: "Net disinvestment of operating fixed assets".to_owned(),
            value: -implied,
        });
    }
    let financing = shown(&b.interest_charges).zip(shown(&net_borrowing));
    let lines = FreeCashFlowLines {
        ebit: v(&b.operating_profit),
        operating_taxes: None,
        depreciation_and_amortisation: v(&b.depreciation),
        capital_expenditure: implied.max(Decimal::ZERO),
        change_in_net_working_capital: v(&nwc),
        other_adjustments: Some(adjustments),
        interest_expense: financing.map(|f| f.0),
        net_borrowing: financing.map(|f| f.1),
    };
    let without = |pointer: &str| -> Amt { missing([pointer]) };
    let Some(taxes) = shared.input.free_cash_flow_taxes.as_ref() else {
        let e = without("/free_cash_flow_taxes");
        return Ok((Ok(lines), e.clone(), e));
    };
    let mut call = lines.clone();
    let (rate, negative_ebit, shield) = match taxes.kind {
        TaxBasis::NotionalRate => (taxes.notional_tax_rate, taxes.negative_ebit, None),
        TaxBasis::Amounts => {
            let found = taxes
                .operating_taxes
                .iter()
                .flatten()
                .find(|e| e.date == date);
            let Some(found) = found else {
                let e = without("/free_cash_flow_taxes/operating_taxes");
                return Ok((Ok(lines), e.clone(), e));
            };
            call.operating_taxes = Some(found.value);
            (None, None, taxes.interest_tax_rate)
        }
    };
    let equity_gap: Option<NotComputed> = if taxes.kind == TaxBasis::Amounts && shield.is_none() {
        without("/free_cash_flow_taxes/interest_tax_rate")
            .err()
            .map(|e| *e)
    } else {
        gap_of([&b.interest_charges, &net_borrowing])
    };
    if equity_gap.is_some() {
        call.interest_expense = None;
        call.net_borrowing = None;
    }
    let run = |lines: FreeCashFlowLines, with_shield: bool| {
        fcf::free_cash_flows(&FreeCashFlowsInput {
            periods: vec![lines],
            notional_tax_rate: rate,
            negative_ebit,
            interest_tax_rate: if with_shield { shield } else { None },
        })
    };
    let beyond = |e: &FairmarkError| {
        matches!(
            e.kind(),
            FairmarkError::Overflow(_) | FairmarkError::RateNotRepresentable { .. }
        )
    };
    let has_financing = call.interest_expense.is_some();
    let result = match run(call.clone(), has_financing) {
        Ok(r) => Some(r),
        Err(e) if beyond(&e) && has_financing => {
            let mut plain = call.clone();
            plain.interest_expense = None;
            plain.net_borrowing = None;
            match run(plain, false) {
                Ok(r) => Some(r),
                Err(e) if beyond(&e) => None,
                Err(_) => {
                    return Err(FairmarkError::Internal(
                        "statements.cash_flows: dcf.free_cash_flows refused the lines",
                    ))
                }
            }
        }
        Err(e) if beyond(&e) => None,
        Err(_) => {
            return Err(FairmarkError::Internal(
                "statements.cash_flows: dcf.free_cash_flows refused the lines",
            ))
        }
    };
    let Some((out, _)) = result else {
        let e: Amt = Err(Box::new(c.out_of_range("the free cash flows")));
        return Ok((Ok(lines), e.clone(), e));
    };
    let period = &out.periods[0];
    let fcff = period.free_cash_flow_to_firm;
    c.ex.step(
        c.label("`free_cash_flow_to_firm` (dcf.free_cash_flows version 5)"),
        format!(
            "ebit − operating taxes + depreciation and amortisation − capital expenditure − \
             change in net working capital + other adjustments = {} − {} + {} − {} − {} + {}",
            text(period.ebit),
            operand(period.operating_taxes),
            operand(period.depreciation_and_amortisation),
            operand(period.capital_expenditure),
            operand(period.change_in_net_working_capital),
            operand(period.other_adjustments_total),
        ),
        fcff,
    );
    let fcfe: Amt = match (period.free_cash_flow_to_equity, &equity_gap) {
        (_, Some(gap)) => Err(Box::new(gap.clone())),
        (Some(fcfe), None) => {
            let after = period.interest_after_taxes.unwrap_or_default();
            let borrowing = period.net_borrowing.unwrap_or_default();
            c.ex.step(
                c.label("`free_cash_flow_to_equity` (dcf.free_cash_flows version 5)"),
                format!(
                    "free cash flow to the firm − interest after taxes + net borrowing = {} − {} + {}",
                    text(fcff),
                    operand(after),
                    operand(borrowing)
                ),
                fcfe,
            );
            given(fcfe)
        }
        (None, None) => Err(Box::new(c.out_of_range("the free cash flow to equity"))),
    };
    Ok((Ok(lines), given(fcff), fcfe))
}

/// R10: `FM-E026` when the carrying amount of the disposals leaves the gross investment in
/// fixed assets below zero.
fn gross_investment_error(
    input: &CashFlowsInput,
    reading: &Reading<'_>,
    p: usize,
    k: Option<usize>,
    investments: &Exact,
) -> FairmarkError {
    let inputs = |pos: usize| -> usize {
        reading.output.years[pos].input_pointer["/years/".len()..]
            .parse()
            .unwrap_or(pos)
    };
    let (i, j) = (inputs(p), inputs(p + 1));
    let k = k.unwrap_or(input.movements.len());
    let carrying = format!("/movements/{k}/disposals/carrying_amount");
    let gross = investments.neg();
    FairmarkError::StatementsDoNotReconcile(Box::new(Reconciliation {
        left_name: format!(
            "the gross investment in tangible and intangible fixed assets implied by \
             `{carrying}`, the change in B.I and B.II and B10 a to c"
        ),
        left: gross.decimal_text(),
        right_name: "zero, the least a gross investment can be".to_owned(),
        right: "0".to_owned(),
        difference: gross.decimal_text(),
        fix: format!(
            "the fixed assets fall by more than depreciation, write-downs and the disposals \
             explain: check `{carrying}` (the carrying amount of the assets disposed of), the \
             fixed assets of both years and B10 a to c (SPEC-0011 R10)"
        ),
        pointers: vec![
            carrying,
            format!("/years/{i}/statutory/balance_sheet/tangible_assets"),
            format!("/years/{j}/statutory/balance_sheet/tangible_assets"),
            format!("/years/{i}/statutory/balance_sheet/intangible_assets"),
            format!("/years/{j}/statutory/balance_sheet/intangible_assets"),
        ],
    }))
}

/// R10: loans raised and repaid, the one not given implied from the change in financial debt;
/// `FM-E026` when an implied amount is below zero or both given differ from the change.
fn loans(
    input: &CashFlowsInput,
    reading: &Reading<'_>,
    p: usize,
    k: Option<usize>,
    raised: Option<Decimal>,
    repaid: Option<Decimal>,
    change: &Exact,
) -> Result<(Amt, Amt)> {
    let inputs = |pos: usize| -> usize {
        reading.output.years[pos].input_pointer["/years/".len()..]
            .parse()
            .unwrap_or(pos)
    };
    let (i, j) = (inputs(p), inputs(p + 1));
    let k = k.unwrap_or(input.movements.len());
    let debt = [
        format!("/years/{i}/statutory/balance_sheet/payables/financial_debt"),
        format!("/years/{j}/statutory/balance_sheet/payables/financial_debt"),
    ];
    let error = |left_name: String, left: &Exact, right: &Exact, given: Vec<String>| {
        let mut pointers = given;
        pointers.extend(debt.iter().cloned());
        FairmarkError::StatementsDoNotReconcile(Box::new(Reconciliation {
            left_name,
            left: left.decimal_text(),
            right_name: "the change in financial debt, with the intercompany financing \
                         received"
                .to_owned(),
            right: right.decimal_text(),
            difference: left.sub(right).decimal_text(),
            fix: "give loans raised and repaid whose difference is the change in financial \
                  debt of the two balance sheets, or give one of them only (SPEC-0011 R10)"
                .to_owned(),
            pointers,
        }))
    };
    let at = |f: &str| format!("/movements/{k}/{f}");
    let implied = |v: Exact| -> std::result::Result<Amt, ()> {
        if v.is_negative() {
            return Err(());
        }
        Ok(match v.round().value() {
            Some(shown) => Ok(Val { shown, exact: v }),
            None => Err(Box::new(NotComputed::out_of_range(
                String::new(),
                "beyond the decimal range",
                &[],
            ))),
        })
    };
    match (raised, repaid) {
        (Some(r), Some(q)) => {
            let net = Exact::of(r).sub(&Exact::of(q));
            if !net.compare(change).is_eq() {
                return Err(error(
                    format!(
                        "loans raised − loans repaid (`{}`, `{}`)",
                        at("loans_raised"),
                        at("loans_repaid")
                    ),
                    &net,
                    change,
                    vec![at("loans_raised"), at("loans_repaid")],
                ));
            }
            Ok((given(r), given(q)))
        }
        (Some(r), None) => {
            let q = Exact::of(r).sub(change);
            match implied(q.clone()) {
                Ok(q) => Ok((given(r), q)),
                Err(()) => Err(error(
                    format!("loans raised (`{}`)", at("loans_raised")),
                    &Exact::of(r),
                    change,
                    vec![at("loans_raised")],
                )),
            }
        }
        (None, Some(q)) => {
            let r = change.add(&Exact::of(q));
            match implied(r) {
                Ok(r) => Ok((r, given(q))),
                Err(()) => Err(error(
                    format!("− loans repaid (`{}`)", at("loans_repaid")),
                    &Exact::of(q).neg(),
                    change,
                    vec![at("loans_repaid")],
                )),
            }
        }
        (None, None) => Ok((zero(), zero())),
    }
}

// ---------------------------------------------------------------- validation and defaults

/// The reason of the default `operating` (R7).
const CLASSIFICATION_DEFAULT: &str = "OIC 10, December 2016, paragraphs 41 and 42, the text in \
    force: interest paid, interest received and dividends received in operating activities \
    (SPEC-0011 R7; the 2026 consultation draft is not in force)";
/// The reason of the default none of disposals (R11; Open question 4).
const DISPOSALS_DEFAULT: &str = "no disposals: investing activities net of the disposals at their \
    carrying amount, any gain or loss left in operating activities; the change in cash is exact \
    (SPEC-0011 R11, Open question 4)";
/// The reason of the default none of revaluations (R11; Open question 5).
const REVALUATIONS_DEFAULT: &str = "no revaluation credited to equity in the year (SPEC-0011 R11, \
    Open question 5)";

/// The pointers this method fills in by default: they are never named by an error.
fn own_default(pointer: &str) -> bool {
    pointer.starts_with("/classification") || pointer.starts_with("/movements")
}

/// R9 and R19: the movements, the tax basis and the dates they name.
fn validate_own(input: &CashFlowsInput, f: &mut Found) {
    let dates = input.later_dates();
    // The pairs come from the dates of the years: an error about a date of a movement or of a
    // tax amount depends on them (ADR 0014 G5).
    let year_dates: Vec<String> = (0..input.years.len())
        .map(|i| format!("/years/{i}/date"))
        .collect();
    let dated = !dates.is_empty();
    let expected: Vec<String> = dates.iter().map(ToString::to_string).collect();
    let mut seen: Vec<Date> = Vec::new();
    for (k, m) in input.movements.iter().enumerate() {
        if dated && !dates.contains(&m.date) {
            f.push(
                FairmarkError::invalid(format!(
                    "`/movements/{k}/date` {} is not the closing date of the later year of a pair \
                     of consecutive years: the movements of a year are given at its closing date \
                     (SPEC-0011 R9)",
                    m.date
                ))
                .at(format!("/movements/{k}/date"), Reason::Enum)
                .expected(expected.clone())
                .reads(year_dates.clone()),
            );
        } else if seen.contains(&m.date) {
            f.push(
                FairmarkError::invalid(format!(
                    "`/movements/{k}/date` {} is given twice: one entry per year (SPEC-0011 R9)",
                    m.date
                ))
                .at(format!("/movements/{k}/date"), Reason::Duplicate)
                .reads(year_dates.clone()),
            );
        }
        seen.push(m.date);
        for (field, v) in m.amounts() {
            if v.is_some_and(|v| v.is_sign_negative() && !v.is_zero()) {
                f.push(
                    FairmarkError::invalid(format!(
                        "`/movements/{k}/{field}` is negative: a movement is an amount, zero or \
                         more (SPEC-0011 R9)"
                    ))
                    .at(format!("/movements/{k}/{field}"), Reason::Sign)
                    .fix("give the amount without sign"),
                );
            }
        }
    }
    let Some(t) = &input.free_cash_flow_taxes else {
        return;
    };
    let base = "/free_cash_flow_taxes";
    let kind = format!("{base}/kind");
    let refuse = |f: &mut Found, field: &str, why: &str| {
        f.push(
            FairmarkError::invalid(format!("`{base}/{field}` {why} (SPEC-0011 R19)"))
                .at(format!("{base}/{field}"), Reason::Conflict)
                .reads([kind.clone()]),
        );
    };
    let require = |f: &mut Found, field: &str, value: &str| {
        f.push(
            FairmarkError::invalid(format!(
                "`{base}/{field}` is required with `kind` `{value}` (SPEC-0011 R19)"
            ))
            .at(format!("{base}/{field}"), Reason::Missing)
            .reads([kind.clone()]),
        );
    };
    let rate = |f: &mut Found, field: &str, r: Option<Decimal>| {
        if let Some(r) = r {
            if r.is_sign_negative() && !r.is_zero() || r >= Decimal::ONE {
                f.push(
                    FairmarkError::invalid(format!(
                        "`{base}/{field}` is {}: a tax rate is a decimal fraction from 0 to below \
                         1 (SPEC-0011 R19)",
                        text(r)
                    ))
                    .at(format!("{base}/{field}"), Reason::Range)
                    .reads([kind.clone()]),
                );
            }
        }
    };
    match t.kind {
        TaxBasis::NotionalRate => {
            if t.notional_tax_rate.is_none() {
                require(f, "notional_tax_rate", "notional_rate");
            }
            if t.negative_ebit.is_none() {
                require(f, "negative_ebit", "notional_rate");
            }
            if t.operating_taxes.is_some() {
                refuse(
                    f,
                    "operating_taxes",
                    "is given with `kind` `notional_rate`; remove it",
                );
            }
            if t.interest_tax_rate.is_some() {
                refuse(f, "interest_tax_rate", "is given with `kind` `notional_rate`, whose shield uses `notional_tax_rate`; remove it");
            }
            rate(f, "notional_tax_rate", t.notional_tax_rate);
        }
        TaxBasis::Amounts => {
            if t.operating_taxes.is_none() {
                require(f, "operating_taxes", "amounts");
            }
            if t.notional_tax_rate.is_some() {
                refuse(
                    f,
                    "notional_tax_rate",
                    "is given with `kind` `amounts`; remove it",
                );
            }
            if t.negative_ebit.is_some() {
                refuse(
                    f,
                    "negative_ebit",
                    "is given with `kind` `amounts`; remove it",
                );
            }
            rate(f, "interest_tax_rate", t.interest_tax_rate);
            let mut seen: Vec<Date> = Vec::new();
            for (k, e) in t.operating_taxes.iter().flatten().enumerate() {
                let at = format!("{base}/operating_taxes/{k}/date");
                if dated && !dates.contains(&e.date) {
                    f.push(
                        FairmarkError::invalid(format!(
                            "`{at}` {} is not the closing date of the later year of a pair \
                             (SPEC-0011 R19)",
                            e.date
                        ))
                        .at(at.clone(), Reason::Enum)
                        .expected(expected.clone())
                        .reads(year_dates.clone()),
                    );
                } else if seen.contains(&e.date) {
                    f.push(
                        FairmarkError::invalid(format!("`{at}` {} is given twice", e.date))
                            .at(at.clone(), Reason::Duplicate)
                            .reads(year_dates.clone()),
                    );
                }
                seen.push(e.date);
            }
        }
    }
}

/// R4 (ADR 0014 G10): two or more years, and a pair with the cash of both years and the profit
/// or loss of the later year; otherwise `FM-E027` with the alternative minimum sets. The profit
/// or loss is the net income of the reorganisation (Amendment A7): when it is not computed, the
/// sets of its entry are the inputs that complete it, so that the fix resolves the error.
fn floor(
    input: &CashFlowsInput,
    output: &ReorganiseOutput,
    diagnostics: &[NotComputed],
) -> Result<()> {
    let below = |missing_any_of: Vec<Vec<String>>| {
        Err(FairmarkError::BelowMinimumInput(Box::new(MinimumInput {
            method: CashFlows::ID,
            missing_any_of,
            amounts_given: true,
        })))
    };
    if output.years.len() < 2 {
        return below(vec![vec![format!("/years/{}", input.years.len())]]);
    }
    let index =
        |y: &YearOutput| -> usize { y.input_pointer["/years/".len()..].parse().unwrap_or(0) };
    let cash = |y: &YearOutput| -> Option<String> {
        let i = index(y);
        let year = &input.years[i];
        if year.reclassified.is_some() {
            let given = y
                .balance_sheet
                .sources
                .net_financial_position
                .position
                .is_some();
            (!given).then(|| {
                format!(
                    "/years/{i}/reclassified/balance_sheet/net_financial_position/position/cash"
                )
            })
        } else {
            let given = year
                .statutory
                .as_ref()
                .and_then(|s| s.balance_sheet.as_ref())
                .and_then(|b| b.cash)
                .is_some();
            (!given).then(|| format!("/years/{i}/statutory/balance_sheet/cash"))
        }
    };
    let profit = |pos: usize, y: &YearOutput| -> Option<Vec<Vec<String>>> {
        if y.income_statement.net_income.is_some() {
            return None;
        }
        let pointer = format!("/value/years/{pos}/income_statement/net_income");
        let sets = diagnostics
            .iter()
            .find(|e| e.pointer == pointer)
            .map(|e| e.missing_any_of.clone())
            .filter(|s| !s.is_empty());
        let i = index(y);
        Some(sets.unwrap_or_else(|| {
            vec![vec![if input.years[i].reclassified.is_some() {
                format!("/years/{i}/reclassified/income_statement/net_income")
            } else {
                format!("/years/{i}/statutory/income_statement/profit_or_loss_for_the_year")
            }]]
        }))
    };
    let mut sets: Vec<Vec<String>> = Vec::new();
    for (p, pair) in output.years.windows(2).enumerate() {
        let cash_missing: Vec<String> = [cash(&pair[0]), cash(&pair[1])]
            .into_iter()
            .flatten()
            .collect();
        let profit_sets = profit(p + 1, &pair[1]).unwrap_or_else(|| vec![Vec::new()]);
        if cash_missing.is_empty() && profit_sets == [Vec::<String>::new()] {
            return Ok(());
        }
        for extra in profit_sets {
            let mut set: Vec<String> = cash_missing.iter().cloned().chain(extra).collect();
            set.sort();
            set.dedup();
            if !sets.contains(&set) {
                sets.push(set);
            }
        }
    }
    let mut minimal: Vec<Vec<String>> = sets
        .iter()
        .filter(|s| {
            !sets
                .iter()
                .any(|o| o.len() < s.len() && o.iter().all(|p| s.contains(p)))
        })
        .cloned()
        .collect();
    minimal.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
    below(minimal)
}

// ---------------------------------------------------------------- conventions

const FORMULA: &str = "change in cash = cash at the end − cash at the start = A + B + C; A = \
    profit or loss + income taxes + net interest − dividends ± results of disposals (line 1) + \
    non-cash adjustments (line 2) + changes in working capital (line 3) + other adjustments; B = \
    investing flows; C = financing flows (OIC 10, indirect method, Schema 1)";

fn conventions(
    input: &CashFlowsInput,
    classification: InterestAndDividends,
    pairs: &[CashFlowPair],
    ex: &mut Explain,
) {
    ex.convention(
        "statement of cash flows by the indirect method of OIC 10 (December 2016, paragraph 29 \
         and Appendix A, Schema 1): operating activities start from the profit or loss for the \
         year, the net income of statements.reorganise (Amendment A7); one statement per pair of \
         consecutive years, the flows those of the later year (R3)",
    );
    ex.convention(
        "statements.reorganise version 6 computes every reorganised amount the statement reads, \
         on the same years, treatments and adjustments (R1)",
    );
    ex.convention(
        "cash is C.IV in full in both years (OIC 10 paragraph 11), or the cash of a reclassified \
         year; no cash equivalents; an `operating_cash` adjustment moves no cash out of the \
         statement and is a line of the reconciliation with the net financial position (R6)",
    );
    ex.convention(match classification {
        InterestAndDividends::Operating => {
            "interest_and_dividends `operating`: interest paid, interest received and dividends \
             received in operating activities (OIC 10 paragraphs 41 and 42); all interest is in \
             operating activities, because the aggregates do not identify the interest that \
             relates directly to an investment or a financing (R7)"
        }
        InterestAndDividends::BySource => {
            "interest_and_dividends `by_source`: interest paid in financing activities, interest \
             and dividends received in investing activities (OIC 10 consultation draft of May \
             2026, not in force; IAS 7 as amended by IFRS 18, paragraph 34A) (R7)"
        }
    });
    ex.convention(
        "income taxes in operating activities (OIC 10 paragraph 44); dividends paid in financing \
         activities (OIC 10 paragraph 42)",
    );
    ex.convention(
        "classification by the OIC 10 nature of each aggregate, whatever its reorganisation \
         treatment: financial fixed assets (B.III), current financial assets (C.III), financial \
         receivables and the non-operating parts of C.II and C.III in investing activities; \
         financial debt, intercompany financing received and shareholder loans in financing \
         activities; provisions, the employee severance indemnity, accrued interest, tax \
         instalments and non-current trade payables in operating activities; the treatments \
         change only the free cash flow lines (R5; Amendment A1 to A3)",
    );
    ex.convention(
        "D18 and D19 are all on `change_in_financial_fixed_assets`: the aggregates do not split \
         them between B.III and C.III; the total B is exact (Appendix A.2)",
    );
    ex.convention(
        "net investment in tangible and intangible fixed assets: − (change in B.I and B.II + B10 \
         a to c − revaluations given) + (proceeds − carrying amount) of the disposals given \
         (Amendment A.5)",
    );
    ex.convention(
        "non-cash transactions are excluded from the three sections and listed in \
         `non_cash_transactions` (OIC 10 paragraph 53; IAS 7 paragraphs 43 and 44)",
    );
    if pairs
        .iter()
        .all(|p| p.non_cash_transactions.lines.is_empty())
    {
        ex.convention(
            "no non-cash transaction applies to any pair: `non_cash_transactions` is empty",
        );
    }
    ex.convention(
        "the effect of exchange rates on cash is not separated (OIC 10, December 2016, paragraphs \
         45 to 47): it is within the flows (R26)",
    );
    if input
        .adjustments
        .iter()
        .any(|a| a.kind() == AdjustmentKind::Lease)
    {
        ex.convention(
            "leases restated by `lease` adjustments: the right-of-use assets acquired are a \
             non-cash transaction, the lease principal repaid is in financing activities and the \
             lease interest in net interest; in the free cash flow lines the additions are \
             capital expenditure and the change in the lease liability is net borrowing (Open \
             question 7)",
        );
    } else {
        ex.convention(
            "no `lease` adjustment: no lease is restated, the lease payments are within operating \
             activities and `lease_principal_repaid` is 0, a fact and not a default (R25 item 4)",
        );
    }
    ex.convention(
        "the cash amounts of interest, dividends and income taxes not given are never estimated \
         from the accruals: their lines are not computed and their amounts are within \
         `other_changes_in_working_capital`, which holds the opposite of the accruals of line 1 \
         and of the cash amounts given (R11, Amendment A.7)",
    );
    ex.convention(
        "a gross movement not given (loans, use of provisions, equity movements) leaves its net \
         line under its own name; its counterpart is in that line (R10, R11)",
    );
    if input.classification.hedging_derivatives.is_some() {
        ex.convention(
            "the cash flows of hedging derivatives are presented in the section of the hedged \
             item, `classification.hedging_derivatives`; the reserve for hedges of expected cash \
             flows (A.VII) is not cash and, with derivatives given, is excluded from the equity \
             movements (Amendment A4)",
        );
    }
    if !input.net_financial_position_views.is_empty()
        || serde_json::to_value(&input.esma_placements).is_ok_and(|v| {
            v.as_object()
                .is_some_and(|o| o.values().any(|x| !x.is_null()))
        })
    {
        ex.convention(
            "the ESMA inputs (`net_financial_position_views`, `esma_placements`) are validated as \
             in statements.reorganise and change no line; the reconciliation uses the functional \
             net financial position (SPEC-0005 R29; R2)",
        );
    }
    ex.convention(
        "the reconciliation with the net financial position: A + B + C − the change in operating \
         cash − the change in gross debt − the change in the other items equals minus \
         `change_in_net_financial_position` of statements.reorganise (R17, Amendment A.8)",
    );
    ex.convention(
        "free cash flow lines of the later year: `ebit` = operating profit; capital expenditure \
         implied = change in operating fixed assets + B10 a to c + lease depreciation − \
         revaluations given, zero or more, a net disinvestment as a positive adjustment; change \
         in net working capital = change in operating working capital; the change in operating \
         provisions as an adjustment; interest expense = interest and other financial charges; \
         net borrowing = change in gross debt (R18)",
    );
    ex.convention(match &input.free_cash_flow_taxes {
        Some(_) => {
            "dcf.free_cash_flows version 5 computes the free cash flows to the firm and to \
                    equity from the free cash flow lines and the tax basis given (R19)"
        }
        None => {
            "no `free_cash_flow_taxes`: the free cash flows are not computed and no tax rate \
                 is assumed (dcf.free_cash_flows version 5 would compute them) (R19)"
        }
    });
    ex.convention(
        "checks compare exact values, never the rounded values shown; a difference is an internal \
         defect (FM-E012), a value beyond the decimal range is not computed (R16, R17, R24)",
    );
    ex.convention(crate::num::totals_convention(
        "line 1, line 2, line 3, the working capital lines, the other adjustments, A, B, C, the \
         non-cash transactions and the reconciliation with the net financial position",
    ));
}

// ---------------------------------------------------------------- the method

/// `statements.cash_flows` (SPEC-0011).
pub struct CashFlows;

impl Method for CashFlows {
    const ID: &'static str = "statements.cash_flows";
    const TITLE: &'static str = "Cash flow statement — OIC 10 indirect method";
    const DESCRIPTION: &'static str = "Builds, for each pair of consecutive financial years given \
        to statements.reorganise (statutory or reclassified form), the OIC 10 cash flow statement \
        by the indirect method: operating activities from the profit for the year, investing and \
        financing activities, cash at the start and at the end, the non-cash transactions, the \
        reconciliation with the change in the net financial position, and the free cash flow \
        lines of dcf.free_cash_flows with, given a tax basis, the free cash flows to the firm and \
        to equity; best effort: each line not computable is null and listed in \
        `diagnostics.not_computed` with the inputs that would complete it.";
    const VERSION: &'static str = "1";

    type Input = CashFlowsInput;
    type Output = CashFlowsOutput;

    fn apply_defaults(input: &mut Self::Input) -> Vec<DefaultApplied> {
        let mut reorganise = input.reorganise_input();
        let mut out = Reorganise::apply_defaults(&mut reorganise);
        input.treatments = reorganise.treatments;
        if input.classification.interest_and_dividends.is_none() {
            input.classification.interest_and_dividends = Some(InterestAndDividends::Operating);
            out.push(DefaultApplied::new(
                "/classification/interest_and_dividends",
                serde_json::json!("operating"),
                CLASSIFICATION_DEFAULT,
            ));
        }
        for date in input.later_dates() {
            let k = match input.movements.iter().position(|m| m.date == date) {
                Some(k) => k,
                None => {
                    input.movements.push(Movement::on(date));
                    input.movements.len() - 1
                }
            };
            let m = &input.movements[k];
            if m.disposals.is_none() {
                out.push(DefaultApplied::new(
                    format!("/movements/{k}/disposals"),
                    serde_json::json!("none"),
                    DISPOSALS_DEFAULT,
                ));
            }
            if m.revaluations.is_none() {
                out.push(DefaultApplied::new(
                    format!("/movements/{k}/revaluations"),
                    serde_json::json!("none"),
                    REVALUATIONS_DEFAULT,
                ));
            }
        }
        out
    }

    fn validate(input: &Self::Input, defaults: &[DefaultApplied]) -> Result<()> {
        let reorganise_defaults: Vec<DefaultApplied> = defaults
            .iter()
            .filter(|d| !own_default(&d.pointer))
            .cloned()
            .collect();
        let mut f = Found::new();
        f.check(Reorganise::validate(
            &input.reorganise_input(),
            &reorganise_defaults,
        ));
        validate_own(input, &mut f);
        f.finish()
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        let mut input = input.clone();
        let defaults = Self::apply_defaults(&mut input);
        Self::compute_with_defaults(&input, &defaults)
    }

    fn compute_with_defaults(
        input: &Self::Input,
        defaults: &[DefaultApplied],
    ) -> Result<(Self::Output, Explain)> {
        Self::validate(input, defaults)?;
        let reorganise_defaults: Vec<DefaultApplied> = defaults
            .iter()
            .filter(|d| !own_default(&d.pointer))
            .cloned()
            .collect();
        let reorganise_input = input.reorganise_input();
        let (output, rex) =
            Reorganise::compute_with_defaults(&reorganise_input, &reorganise_defaults)?;
        floor(input, &output, &rex.diagnostics().not_computed)?;
        let classification = input
            .classification
            .interest_and_dividends
            .unwrap_or(InterestAndDividends::Operating);
        let shared = Shared {
            input,
            classification,
            hedging: input.classification.hedging_derivatives,
        };
        let reading = Reading {
            input,
            output: &output,
            diagnostics: &rex.diagnostics().not_computed,
            taken_as_zero: super::input::taken_as_zero(&reorganise_input),
        };
        let mut ex = Explain::new(FORMULA);
        let mut pairs = Vec::new();
        let mut checks = Vec::new();
        let mut warnings = Vec::new();
        let mut not_computed = Vec::new();
        for p in 0..output.years.len() - 1 {
            let r = pair(&shared, &reading, p, &mut ex)?;
            pairs.push(r.pair);
            checks.extend(r.checks);
            warnings.extend(r.warnings);
            not_computed.extend(r.not_computed);
        }
        conventions(input, classification, &pairs, &mut ex);
        for c in &rex.conventions {
            ex.convention(format!("statements.reorganise version 6: {c}"));
        }
        if defaults
            .iter()
            .any(|d| d.pointer == "/classification/interest_and_dividends")
        {
            ex.warn(
                WarningCode::ClassificationDefault,
                Some("/classification/interest_and_dividends".to_owned()),
                "interest_and_dividends is not given: the default `operating` of OIC 10 (December \
                 2016) applies, which decides the totals of operating, investing and financing \
                 activities; give `by_source` for the presentation of IAS 7 as amended by IFRS 18",
            );
        }
        for (code, pointer, message) in warnings {
            ex.warn(code, Some(pointer), message);
        }
        ex.checks(checks);
        ex.not_computed(not_computed);
        Ok((
            CashFlowsOutput {
                pairs,
                interest_and_dividends: classification,
                hedging_derivatives: input.classification.hedging_derivatives,
                amounts_unit: input.amounts_unit,
            },
            ex,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A year whose every amount is `v`.
    fn year_of(v: Decimal) -> YearAmounts {
        let g = || given(v);
        YearAmounts {
            b1: g(),
            b2: g(),
            b3: g(),
            c1: g(),
            c2: g(),
            trade_receivables: g(),
            c3: g(),
            cash: g(),
            prepayments: g(),
            equity: g(),
            cash_flow_hedge_reserve: None,
            revaluation_reserves: None,
            unpaid: g(),
            provisions: g(),
            derivative_liabilities: g(),
            hedging_derivative_assets: g(),
            severance: g(),
            financial_debt: g(),
            shareholder_loans: g(),
            trade_payables: g(),
            payables_rest: g(),
            accruals: g(),
            financial_receivables: g(),
            non_operating_receivables: g(),
            non_operating_c3: g(),
            intercompany: g(),
            operating_cash: g(),
            lease_asset: g(),
            lease_liability: g(),
            lease_equity: g(),
            lease_depreciation: g(),
            lease_interest: g(),
            lease_given: false,
            net_income: g(),
            income_taxes: g(),
            depreciation: g(),
            operating_profit: g(),
            profit_before_tax: g(),
            interest_charges: g(),
            operating_fixed_assets: g(),
            operating_working_capital: g(),
            operating_provisions: g(),
            gross_debt: g(),
            other_items: g(),
            statement: "/years/0/statutory/balance_sheet".to_owned(),
        }
    }

    /// SPEC-0011 AC20 (R19; Open question 23): a negative depreciation and amortisation, or a
    /// negative interest expense, gives the lines and both free cash flows `not_applicable`,
    /// with a reason naming the amount and its sign; with both zero or more they are computed.
    #[test]
    fn ac20_a_negative_line_gives_the_free_cash_flows_not_applicable() {
        let input: CashFlowsInput = serde_json::from_value(serde_json::json!({
            "years": [],
            "free_cash_flow_taxes": {"kind": "notional_rate", "notional_tax_rate": "0.2",
                "negative_ebit": "credit"}
        }))
        .unwrap();
        let shared = Shared {
            input: &input,
            classification: InterestAndDividends::Operating,
            hedging: None,
        };
        let inc = IncomeItems {
            c15: zero(),
            c16: zero(),
            c17: zero(),
            b10: zero(),
            d: zero(),
            exchange: None,
        };
        let date: Date = "2024-12-31".parse().unwrap();
        for (field, negative) in [("depreciation", true), ("interest", true), ("none", false)] {
            let (a, mut b) = (year_of(Decimal::ONE), year_of(Decimal::ONE));
            match field {
                "depreciation" => b.depreciation = given(Decimal::from(-5)),
                "interest" => b.interest_charges = given(Decimal::from(-5)),
                _ => {}
            }
            let mut ex = Explain::new("");
            let mut c = Pair {
                p: 0,
                names: ("2023".to_owned(), "2024".to_owned()),
                statements: [String::new(), String::new()],
                ex: &mut ex,
                not_computed: Vec::new(),
            };
            let (lines, fcff, fcfe) =
                free_cash_flows(&mut c, &shared, (&a, &b), &inc, &zero(), date).unwrap();
            if negative {
                for e in [lines.unwrap_err(), fcff.unwrap_err(), fcfe.unwrap_err()] {
                    assert_eq!(e.reason_code, ReasonCode::NotApplicable, "{field}");
                    assert!(
                        e.reason.contains("negative") && e.reason.contains("-5"),
                        "{e:?}"
                    );
                    assert!(e.missing_any_of.is_empty());
                }
            } else {
                assert!(lines.is_ok() && fcff.is_ok() && fcfe.is_ok());
            }
        }
    }
}
