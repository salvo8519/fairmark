//! Financial statements reorganised into an operating and financing view (SPEC-0005).
//!
//! One method, `statements.reorganise` version 5 (its status is in `AVAILABLE` of `registry.rs`,
//! ADR 0012). It takes one or more financial years, in any order and named by their dates,
//! each in the `statutory` form
//! (aggregates of art. 2424 and 2425) or in the `reclassified` form (totals already
//! reorganised), any subset of the totals, and returns per year, oldest first, what they allow:
//! best effort, with every missing output listed in `diagnostics.not_computed` with the pointers
//! of the missing inputs (R6), and every relation checked exactly when both sides are given,
//! listed in `diagnostics.checks` (R7; SPEC-0012).
//!
//! It returns the reorganised balance sheet in both forms, the net financial position in the
//! SPEC-0007 type, the bridge items in the `dcf.fcff` types, the current and non-current block for
//! SPEC-0007, the reorganised income statement in both forms with the subtotals aligned with IFRS
//! 18 and its reconciliations with A − B, and the changes between consecutive years (R23, R37 to
//! R41, `changes`), computed from the amounts each year returns.

mod balance_sheet;
pub mod cash_flows;
mod changes;
mod checks;
mod esma;
mod income_statement;
pub mod input;
mod partial;
mod reclassified;
mod validate;

use std::collections::BTreeMap;

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::Serialize;

pub use cash_flows::CashFlows;
pub use changes::YearChange;
pub use checks::{Check, CheckStatus};
pub use input::*;

use crate::dates::Date;
use crate::dcf::BridgeClaim;
use crate::error::Result;
use crate::explain::{DefaultApplied, Explain};
use crate::method::Method;
use crate::ratios::{NetFinancialPosition, NFP_CONVENTION};
use crate::tv::Line;

/// The form a year was given in (R6: every output states its form).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    /// Aggregates of art. 2424 and 2425 (Appendix A).
    Statutory,
    /// Totals already reclassified (Appendix B).
    Reclassified,
}

/// Where an aggregate, or the part of it moved by an adjustment, goes (Appendix A, B, C).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Destination {
    /// Operating fixed assets, in invested capital.
    OperatingFixedAssets,
    /// Operating working capital, in invested capital.
    OperatingWorkingCapital,
    /// Operating provisions, deducted in invested capital.
    OperatingProvisions,
    /// Non-operating assets, outside invested capital, for the bridge.
    NonOperatingAssets,
    /// Gross debt of the net financial position.
    NetFinancialPositionGrossDebt,
    /// Cash of the net financial position.
    NetFinancialPositionCash,
    /// An other item of the net financial position, an asset (negative in it).
    NetFinancialPositionOtherFinancialAsset,
    /// An other item of the net financial position, a liability (positive in it).
    NetFinancialPositionOtherFinancialLiability,
    /// Quasi-equity items, among the sources next to equity.
    QuasiEquityItems,
    /// Debt-like items, for the bridge.
    DebtLikeItems,
    /// Equity.
    Equity,
    /// Deducted from equity (subscribed capital unpaid).
    DeductedFromEquity,
    /// Value of production, layer of the income statement (A1 to A5, core).
    ValueOfProduction,
    /// External costs, deducted in value added (B6, B7, B8, B11, B14, core; E1).
    ExternalCosts,
    /// Deducted in EBITDA (B9).
    Ebitda,
    /// Depreciation and amortisation, below EBITDA (B10 a and b, lease depreciation).
    DepreciationAndAmortisation,
    /// Other charges below EBITDA (B12, B13; B10 d with the treatment `operating`; E2).
    OtherChargesBelowEbitda,
    /// Income from operating investments, below EBITDA and in operating profit (C15 when
    /// financial fixed assets are wholly `operating` for the year; P2).
    IncomeFromOperatingInvestments,
    /// Investing result, below operating profit (A5 and B14 investing parts, C15 unless
    /// operating, C16, D18, D19; B10 c and B10 d with the treatment `investing`).
    InvestingResult,
    /// Non-recurring result (parts moved by `non_recurring` adjustments).
    NonRecurringResult,
    /// Financing result (C17, C17-bis; the interest cost of a debt-like employee severance
    /// indemnity, P2).
    FinancingResult,
    /// Income taxes, item 20 as given.
    IncomeTaxes,
    /// Removed from its aggregate by the financial-method restatement of a lease and replaced
    /// by depreciation and interest (lease payments out of B8, R21).
    RemovedByRestatement,
}

impl Form {
    /// The value as written in the result.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Statutory => "statutory",
            Self::Reclassified => "reclassified",
        }
    }
}

impl Destination {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::OperatingFixedAssets => "operating_fixed_assets",
            Self::OperatingWorkingCapital => "operating_working_capital",
            Self::OperatingProvisions => "operating_provisions",
            Self::NonOperatingAssets => "non_operating_assets",
            Self::NetFinancialPositionGrossDebt => "net_financial_position_gross_debt",
            Self::NetFinancialPositionCash => "net_financial_position_cash",
            Self::NetFinancialPositionOtherFinancialAsset => {
                "net_financial_position_other_financial_asset"
            }
            Self::NetFinancialPositionOtherFinancialLiability => {
                "net_financial_position_other_financial_liability"
            }
            Self::QuasiEquityItems => "quasi_equity_items",
            Self::DebtLikeItems => "debt_like_items",
            Self::Equity => "equity",
            Self::DeductedFromEquity => "deducted_from_equity",
            Self::ValueOfProduction => "value_of_production",
            Self::ExternalCosts => "external_costs",
            Self::Ebitda => "ebitda",
            Self::DepreciationAndAmortisation => "depreciation_and_amortisation",
            Self::OtherChargesBelowEbitda => "other_charges_below_ebitda",
            Self::IncomeFromOperatingInvestments => "income_from_operating_investments",
            Self::InvestingResult => "investing_result",
            Self::NonRecurringResult => "non_recurring_result",
            Self::FinancingResult => "financing_result",
            Self::IncomeTaxes => "income_taxes",
            Self::RemovedByRestatement => "removed_by_restatement",
        }
    }
}

/// Who chose a destination (R11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// The fixed or default destination of Appendix A.
    Mapping,
    /// A treatment or an override stated by the analyst.
    Analyst,
}

impl Origin {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Mapping => "mapping",
            Self::Analyst => "analyst",
        }
    }
}

/// One aggregate given, assigned to its destination before the adjustments (R11).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Assignment {
    /// Statutory reference, for example "B.III" or "liabilities D, remainder".
    pub reference: &'static str,
    /// JSON pointer of the input aggregate, from the root of the input sent.
    #[serde(rename = "aggregate_pointer")]
    pub aggregate: String,
    /// Amount assigned, in currency units.
    pub amount: Decimal,
    /// Where the amount goes.
    pub destination: Destination,
    /// `mapping` (Appendix A) or `analyst` (treatment or override).
    pub origin: Origin,
}

/// One adjustment applied to a year (R11).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct AppliedAdjustment {
    /// JSON pointer of the adjustment entry in the input, `/adjustments/<k>` (SPEC-0014 R23).
    pub input_pointer: String,
    /// The kind of Appendix C, for example `operating_cash`.
    pub kind: AdjustmentKind,
    /// The adjustment's label, as given.
    pub label: String,
    /// Amount moved, in currency units.
    pub amount: Decimal,
    /// The adjustment's reason, as given.
    pub reason: String,
    /// JSON pointer of the source aggregate, from the root of the input sent.
    #[serde(rename = "source_pointer")]
    pub source: String,
    /// Where the amount goes.
    pub target: Destination,
    /// For a `lease` adjustment, which of its amounts this entry moves: `asset`, `liability`,
    /// `prepayment`, `equity_effect`, `payments`, `depreciation` or `interest`; for a
    /// `debt_like_provision` of the employee severance indemnity, `interest_cost` on the entry
    /// that moves its interest cost out of B9 (P2); omitted otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<AdjustmentLine>,
    /// Position of the entry in `adjustments`: the order of `adjustments_applied`.
    #[serde(skip)]
    #[schemars(skip)]
    entry: usize,
}

impl AppliedAdjustment {
    /// The entry `k` of `adjustments` applied: `amount` moved from `source` to `target`.
    pub(crate) fn new(
        k: usize,
        adj: &Adjustment,
        amount: Decimal,
        source: String,
        target: Destination,
        line: Option<AdjustmentLine>,
    ) -> Self {
        Self {
            input_pointer: format!("/adjustments/{k}"),
            kind: adj.kind(),
            label: adj.label().to_owned(),
            amount,
            reason: adj.reason().to_owned(),
            source,
            target,
            line,
            entry: k,
        }
    }
}

/// The operating block (Appendix B.1).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct OperatingBlock {
    /// Operating fixed assets, in currency units.
    pub operating_fixed_assets: Option<Decimal>,
    /// Operating working capital, in currency units, signed.
    pub operating_working_capital: Option<Decimal>,
    /// Trade receivables + inventories − trade payables, in currency units, signed.
    pub trade_working_capital: Option<Decimal>,
    /// Provisions and employee severance indemnity treated as operating, in currency units.
    pub operating_provisions: Option<Decimal>,
    /// Operating fixed assets + operating working capital − operating provisions, in currency
    /// units, signed.
    pub invested_capital: Option<Decimal>,
}

/// One component of the net financial position, with its source and maturities (R13).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct NfpComponent {
    /// What the component is, for example "Cash (C.IV)".
    pub label: String,
    /// JSON pointer of the input it comes from (an aggregate or an adjustment), from the root of
    /// the input sent.
    #[serde(rename = "source_pointer")]
    pub source: String,
    /// Amount added to the net financial position, in currency units, signed (negative for an
    /// asset).
    pub amount: Decimal,
    /// Part due within one year, in currency units, signed; null when its maturity split is not
    /// given and its amount is not zero.
    pub current: Option<Decimal>,
    /// Part due beyond one year, in currency units, signed; null when its maturity split is not
    /// given and its amount is not zero.
    pub non_current: Option<Decimal>,
}

/// The net financial position in the SPEC-0007 type, with its total, maturities and
/// composition (R13).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct NetFinancialPositionBlock {
    /// The SPEC-0007 object, accepted unchanged by `ratios.*` and `dcf.fcff`.
    pub position: Option<NetFinancialPosition>,
    /// Gross debt − cash + other items, positive for net debt, in currency units, signed.
    pub total: Option<Decimal>,
    /// Part due within one year, in currency units, signed; null when the maturity split of a
    /// component is not given and its amount is not zero.
    pub current: Option<Decimal>,
    /// Part due beyond one year, in currency units, signed; null when the maturity split of a
    /// component is not given and its amount is not zero.
    pub non_current: Option<Decimal>,
    /// Every component by source (statutory form).
    pub composition: Option<Vec<NfpComponent>>,
    /// The ESMA table of net financial indebtedness (ESMA32-382-1138, guideline 39, lines A to
    /// M), present only when `net_financial_position_views` asks for `esma` (R29, R30); null for
    /// a reclassified year, which has no composition (R31). Never fed to another method.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub esma_view: Option<Option<EsmaView>>,
}

/// The ESMA table of net financial indebtedness of a statutory year (SPEC-0005 R30 to R33,
/// Appendix D): each line in currency units, signed as in the table (assets and debts positive
/// within their lines; indebtedness positive for net debt); null when not computed, with the
/// line listed in `diagnostics.not_computed`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct EsmaView {
    /// A, cash: C.IV in full, operating cash included, in currency units.
    pub cash: Option<Decimal>,
    /// B, cash equivalents: zero, the statutory layout presents them within C.IV and C.III, in
    /// currency units.
    pub cash_equivalents: Option<Decimal>,
    /// C, other current financial assets: C.III less its non-operating parts and less the
    /// hedging derivative assets given, plus financial receivables within one year, in
    /// currency units.
    pub other_current_financial_assets: Option<Decimal>,
    /// D, liquidity: A + B + C, in currency units.
    pub liquidity: Option<Decimal>,
    /// G = E + F, current financial indebtedness: the current parts of financial debt,
    /// intercompany financing and lease liabilities, in currency units; E and F are not
    /// separable (`not_separable`).
    pub current_financial_indebtedness: Option<Decimal>,
    /// H, net current financial indebtedness: G − D, in currency units, signed.
    pub net_current_financial_indebtedness: Option<Decimal>,
    /// I + J, non-current financial debt and debt instruments: the non-current parts of the
    /// items of G, in currency units; I and J are not separable (`not_separable`).
    pub non_current_financial_debt_and_debt_instruments: Option<Decimal>,
    /// K, non-current trade and other payables: the `non_current_trade_payables` entries, in
    /// currency units.
    pub non_current_trade_and_other_payables: Option<Decimal>,
    /// L, non-current financial indebtedness: I + J + K, in currency units.
    pub non_current_financial_indebtedness: Option<Decimal>,
    /// M, total financial indebtedness: H + L (or, with a maturity split missing, every item of
    /// G and L whole less D), in currency units, signed, positive for net debt.
    pub total_financial_indebtedness: Option<Decimal>,
    /// The lines the statutory aggregates cannot separate, reported as their sums.
    pub not_separable: Vec<NotSeparable>,
    /// From the functional total to M (R32); null when a side is not computed.
    pub reconciliation: Option<EsmaReconciliation>,
}

/// Lines of the ESMA table reported as their sum (R30, Open question 5).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct NotSeparable {
    /// The lines, for example `["E", "F"]`.
    pub esma_lines: [EsmaLineLetter; 2],
    /// The field of `esma_view` that holds their sum.
    pub reported_in: EsmaSumField,
    /// Why the statutory aggregates cannot separate them.
    pub reason: &'static str,
}

/// A line of the ESMA table that the statutory aggregates cannot separate from another (R30,
/// R59): its letter in ESMA32-382-1138, guideline 39.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub enum EsmaLineLetter {
    /// Current financial debt.
    E,
    /// Current portion of non-current financial debt.
    F,
    /// Non-current financial debt.
    I,
    /// Debt instruments.
    J,
}

/// A field of `esma_view` that holds the sum of two lines not separable (R30, R59).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EsmaSumField {
    /// G = E + F.
    CurrentFinancialIndebtedness,
    /// I + J.
    NonCurrentFinancialDebtAndDebtInstruments,
}

/// From the functional net financial position to line M of the ESMA table (R32):
/// `start` + Σ `lines` = `end`, exactly.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct EsmaReconciliation {
    /// The functional net financial position (`total`), in currency units, signed.
    pub start: Decimal,
    /// Every item that one view counts and the other does not, each only when not zero, in the
    /// order: operating cash, financial fixed assets, financial receivables beyond one year,
    /// hedging derivative assets within C.III.
    pub lines: Vec<EsmaReconciliationLine>,
    /// Line M, in currency units, signed.
    pub end: Decimal,
}

/// One reconciling item (R32).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct EsmaReconciliationLine {
    /// What the item is and why it differs.
    pub label: String,
    /// JSON pointer of the input it comes from: an aggregate, or the amount of an adjustment
    /// (`/adjustments/<k>/amount`).
    #[serde(rename = "source_pointer")]
    pub source: String,
    /// Amount added to the functional total, in currency units, signed.
    pub amount: Decimal,
}

/// The sources (Appendix B.1).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Sources {
    /// Equity after subscribed capital unpaid and dividends declared, in currency units,
    /// signed.
    pub equity: Option<Decimal>,
    /// Quasi-equity items, each a label and an amount in currency units.
    pub quasi_equity_items: Option<Vec<Line>>,
    /// Σ quasi-equity items, in currency units.
    pub quasi_equity_items_total: Option<Decimal>,
    /// The net financial position (SPEC-0007 type) with its total, parts and composition.
    pub net_financial_position: NetFinancialPositionBlock,
    /// In the type of the `dcf.fcff` bridge, at carrying amount (`book_value`), amounts in
    /// currency units.
    pub debt_like_items: Option<Vec<BridgeClaim>>,
    /// Σ debt-like items, in currency units.
    pub debt_like_items_total: Option<Decimal>,
    /// The rounding difference of the sources, in currency units, signed (SPEC-0005 R66): the
    /// amount that makes `total_sources` equal `total_funds_invested` as shown when the lines
    /// shown, each rounded once, do not add up to it in their last digit. Zero whenever a
    /// decimal holds the sums of the year exactly, so zero for any statement in ordinary
    /// amounts, and zero when `total_sources` or `total_funds_invested` is not computed: none
    /// is applied then.
    pub rounding_difference: Decimal,
    /// Equity + quasi-equity + net financial position + debt-like items + the rounding
    /// difference, in currency units, signed.
    pub total_sources: Option<Decimal>,
}

/// The reorganised balance sheet (R12).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct BalanceSheet {
    /// The operating block, up to invested capital.
    pub operating: OperatingBlock,
    /// In the type `dcf.fcff` takes, never part of invested capital; amounts in currency
    /// units.
    pub non_operating_assets: Option<Vec<Line>>,
    /// Σ non-operating assets, in currency units.
    pub non_operating_assets_total: Option<Decimal>,
    /// Invested capital + Σ non-operating assets, in currency units, signed; equals
    /// `total_sources`.
    pub total_funds_invested: Option<Decimal>,
    /// Equity, quasi-equity, net financial position and debt-like items.
    pub sources: Sources,
    /// Cash of the net financial position: C.IV less operating cash, in currency units.
    pub excess_cash: Option<Decimal>,
}

/// Current and non-current amounts with the field names of the SPEC-0007 inputs (R15).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct CurrentNonCurrent {
    /// Non-current assets (B, C.II and assets D beyond one year), in currency units.
    pub fixed_assets: Option<Decimal>,
    /// Current assets (C less C.II beyond one year and item A within it, plus assets D within
    /// one year), in currency units.
    pub current_assets: Option<Decimal>,
    /// Inventories C.I, in currency units.
    pub inventories: Option<Decimal>,
    /// Cash C.IV, in currency units.
    pub cash: Option<Decimal>,
    /// Fixed + current assets: total assets less subscribed capital unpaid, in currency units.
    pub total_assets: Option<Decimal>,
    /// Liabilities due within one year (B, C, D, E), in currency units.
    pub current_liabilities: Option<Decimal>,
    /// Liabilities due beyond one year (B, C, D, E), in currency units.
    pub non_current_liabilities: Option<Decimal>,
}

pub use crate::not_computed::{NotComputedEntry, Permitted};

/// The outputs not computed of one year, one list per block, sorted by output pointer; they
/// become entries of `diagnostics.not_computed` (SPEC-0012 R5).
#[derive(Debug, Clone)]
pub struct NotComputed {
    /// Outputs of the balance sheet block.
    pub balance_sheet: Vec<NotComputedEntry>,
    /// Outputs of the income statement block.
    pub income_statement: Vec<NotComputedEntry>,
    /// Outputs of the current and non-current block.
    pub current_non_current: Vec<NotComputedEntry>,
}

/// One amount moved between A − B and a subtotal (R19).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ReconciliationLine {
    /// What the amount is, for example "B10 c, write-downs of fixed assets (investing result)".
    pub label: String,
    /// JSON pointers of the inputs actually read for it: an aggregate (both D18 and D19 when
    /// both are read; the B10 a to c group when B10 c is read as none, with B10 a, b when
    /// B10 c is derived from them), or the amount of an adjustment for the year
    /// (`/adjustments/<k>/amount`, its `payments` or `depreciation` for a lease,
    /// `/adjustments/<k>/interest_cost` for an interest cost).
    #[serde(rename = "source_pointers")]
    pub sources: Vec<String>,
    /// Amount added to A − B, in currency units, signed.
    pub amount: Decimal,
}

/// A subtotal reconciled with the statutory difference between value and costs of production
/// (R19): `start` + Σ `lines` = `end`, exactly.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Reconciliation {
    /// A − B of the statutory income statement, in currency units, signed.
    pub start: Decimal,
    /// Every amount moved, in the order: write-downs, then adjustments in the order given, then
    /// the investing items.
    pub lines: Vec<ReconciliationLine>,
    /// The subtotal reconciled, in currency units, signed.
    pub end: Decimal,
}

/// The reconciliations of the two IFRS 18 aligned subtotals with A − B (R19).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Reconciliations {
    /// A − B to `operating_profit`.
    pub operating_profit: Option<Reconciliation>,
    /// A − B to `profit_before_financing_and_taxes`.
    pub profit_before_financing_and_taxes: Option<Reconciliation>,
}

/// The reorganised income statement (Appendix B.2; R16 to R20). Amounts named after a
/// statutory item are the core amounts that enter the layers: less the parts moved by
/// adjustments, with lease depreciation and interest added (R21).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct IncomeStatement {
    /// Revenue (A1, core), in currency units.
    pub revenue: Option<Decimal>,
    /// Value of production (A1 to A5, core), in currency units, signed.
    pub value_of_production: Option<Decimal>,
    /// Purchases (B6, core), in currency units.
    pub purchases: Option<Decimal>,
    /// Materials consumed (B6 + B11, core), in currency units, signed.
    pub materials_consumed: Option<Decimal>,
    /// External costs: B6 + B7 + B8 + B11 + B14, core (E1), in currency units, signed.
    pub external_costs: Option<Decimal>,
    /// Value added: value of production − external costs, in currency units, signed.
    pub value_added: Option<Decimal>,
    /// Personnel costs (B9, core), in currency units.
    pub personnel_costs: Option<Decimal>,
    /// EBITDA (margine operativo lordo, MOL): value added − personnel costs, in currency units,
    /// signed.
    pub ebitda: Option<Decimal>,
    /// The definition of `ebitda` in words, usable as `ebitda_definition` of SPEC-0007 (R18).
    pub ebitda_definition: &'static str,
    /// Depreciation and amortisation (B10 a and b, core, plus B10 c when it is operating, P1,
    /// plus lease depreciation), in currency units; the field of `FreeCashFlowLines`.
    pub depreciation_and_amortisation: Option<Decimal>,
    /// Other charges below EBITDA: B12 + B13 (+ B10 d with the treatment `operating`), core
    /// (E2), in currency units.
    pub other_charges_below_ebitda: Option<Decimal>,
    /// Income from operating investments: C15 (core) when financial fixed assets (B.III) are
    /// wholly `operating` for the year, zero otherwise (P2), in currency units.
    pub income_from_operating_investments: Option<Decimal>,
    /// Operating profit of the core business (reddito operativo della gestione caratteristica,
    /// MON; IFRS 18 "operating profit or loss"): EBITDA − depreciation and amortisation − other
    /// charges below EBITDA + income from operating investments, in currency units, signed.
    pub operating_profit: Option<Decimal>,
    /// Investing result (risultato della gestione accessoria), in currency units, signed.
    pub investing_result: Option<Decimal>,
    /// Operating profit + investing result (reddito operativo aziendale, EBIT in Italian
    /// practice; IFRS 18 "profit or loss before financing and income taxes"), in currency
    /// units, signed.
    pub profit_before_financing_and_taxes: Option<Decimal>,
    /// Σ non-recurring income − Σ non-recurring charges, in currency units, signed; zero when no
    /// item is labelled non-recurring, null when the year gives no income statement (E6).
    pub non_recurring_result: Option<Decimal>,
    /// C17-bis − C17 (core, with lease interest) − the interest cost of a debt-like employee
    /// severance indemnity (P2), in currency units, signed.
    pub financing_result: Option<Decimal>,
    /// C17 (core, plus lease interest), in currency units.
    pub interest_and_other_financial_charges: Option<Decimal>,
    /// Profit before financing and taxes + non-recurring result + financing result, in
    /// currency units, signed.
    pub profit_before_tax: Option<Decimal>,
    /// Item 20 as given, in currency units, signed (positive for a tax charge).
    pub income_taxes: Option<Decimal>,
    /// The rounding difference of net income, in currency units, signed (SPEC-0005 R66): the
    /// amount that makes `net_income` equal the exact net income rounded once when the lines
    /// shown, each rounded once, do not add up to it in their last digit. Zero whenever a
    /// decimal holds the sums of the year exactly, so zero for any statement in ordinary
    /// amounts, and zero when `net_income` is not computed: none is applied then.
    pub rounding_difference: Decimal,
    /// Profit before tax − income taxes + the rounding difference, in currency units, signed:
    /// the exact net income rounded once, item 21 as given when the statement gives it (apart
    /// from the lease restatements).
    pub net_income: Option<Decimal>,
    /// The reconciliations of `operating_profit` and `profit_before_financing_and_taxes` with
    /// A − B (statutory form only).
    pub reconciliations: Reconciliations,
}

/// One financial year reorganised.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct YearOutput {
    /// JSON pointer of the year in the input, `/years/<i>` with the position given (SPEC-0014 R21).
    pub input_pointer: String,
    /// The year's label, as given.
    pub label: Option<String>,
    /// The balance sheet date, as given.
    pub date: Option<Date>,
    /// `statutory`, `reclassified`, or null when the entry gives neither.
    pub form: Option<Form>,
    /// The statutory layout, echoed.
    pub layout: Option<Layout>,
    /// The reorganised balance sheet (R12).
    pub balance_sheet: BalanceSheet,
    /// The reorganised income statement (R16).
    pub income_statement: IncomeStatement,
    /// Current and non-current amounts for SPEC-0007 (R15).
    pub current_non_current: CurrentNonCurrent,
    /// Every aggregate given, with its destination (R11).
    pub assignments: Vec<Assignment>,
    /// Every adjustment applied to the year (R11).
    pub adjustments_applied: Vec<AppliedAdjustment>,
}

/// Output of `statements.reorganise` (version 5). The relation of R39 of every pair, then the
/// relations of R7 and R12 of every year (pointer order, SPEC-0013 R9), are in
/// `diagnostics.checks`, the outputs not computed in
/// `diagnostics.not_computed` (SPEC-0012); their pointers into the result use the chronological
/// positions (SPEC-0014 R21).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ReorganiseOutput {
    /// One entry per input year, in chronological order, oldest first (SPEC-0014 R20, R21).
    pub years: Vec<YearOutput>,
    /// One entry per pair of consecutive years, in chronological order: entry `p` compares
    /// `years[p]` with `years[p + 1]` (R23, R37); empty for one year. Amounts in currency units.
    pub changes: Vec<YearChange>,
    /// The unit of every amount of the input and the result, as given in `amounts_unit`; null
    /// when not given. Never applied to a number (SPEC-0014 R25).
    pub amounts_unit: Option<AmountsUnit>,
}

/// What `balance_sheet` and `reclassified` compute for one year.
pub(crate) struct YearBody {
    pub balance_sheet: BalanceSheet,
    pub current_non_current: CurrentNonCurrent,
    pub assignments: Vec<Assignment>,
    pub adjustments_applied: Vec<AppliedAdjustment>,
    pub checks: BTreeMap<&'static str, Check>,
    pub not_computed: NotComputed,
    /// The exact total funds invested and total sources, when both are computed: the relation
    /// between two years compares their exact changes (R39, R65).
    pub totals: Option<(crate::wide::Exact, crate::wide::Exact)>,
}

/// Conventions written while a year is computed.
pub(crate) struct Notes<'a>(&'a mut Vec<String>);

impl Notes<'_> {
    pub(crate) fn convention(&mut self, text: String) {
        if !self.0.contains(&text) {
            self.0.push(text);
        }
    }
}

const FORMULA: &str = "invested capital = operating fixed assets + operating working capital − \
    operating provisions; total funds invested = invested capital + Σ non-operating assets = \
    equity + Σ quasi-equity items + net financial position + Σ debt-like items; net financial \
    position = gross debt − cash + other items";

/// The name of year `i` in messages: its label, its date, or its position.
fn year_name(input: &ReorganiseInput, i: usize) -> String {
    let y = &input.years[i];
    match (&y.label, y.date) {
        (Some(l), _) => l.trim().to_owned(),
        (None, Some(d)) => d.to_string(),
        (None, None) => format!("entry {i}"),
    }
}

/// The fields filled in with a value because they were not given: a destination given to an
/// item the user gave is not one of them.
fn taken_by_default(defaults: &[DefaultApplied]) -> Vec<String> {
    defaults
        .iter()
        .filter(|d| d.is_field())
        .map(|d| d.pointer.clone())
        .collect()
}

/// The fields an error never names: those filled in by default and the items taken as zero
/// (R51 item 3), which the user did not give.
fn unnamed(input: &ReorganiseInput, defaults: &[DefaultApplied]) -> Vec<String> {
    let mut out = taken_by_default(defaults);
    out.extend(input::taken_as_zero(input));
    out
}

/// R51 (decision L1): the items of the statutory balance sheet of year `i` taken as zero because
/// they are not given, one convention each, in the order of art. 2424.
fn taken_as_zero_conventions(input: &ReorganiseInput, i: usize, name: &str, ex: &mut Explain) {
    let Some(bs) = input.years[i]
        .statutory
        .as_ref()
        .and_then(|s| s.balance_sheet.as_ref())
    else {
        return;
    };
    for row in TAKEN_AS_ZERO.iter().filter(|row| (row.applies)(bs)) {
        ex.convention(format!("year {name}: {}", row.convention));
    }
}

/// `statements.reorganise` through a typed call (ADR 0009): the documented defaults are filled
/// in and reported first in the conventions, as through the registry.
pub fn reorganise(input: &ReorganiseInput) -> Result<(ReorganiseOutput, Explain)> {
    let mut input = input.clone();
    Reorganise::run_typed(&mut input).map(|(output, explain, _)| (output, explain))
}

/// Which treatments of the write-downs were stated by the analyst (their origin in
/// `assignments` is then `analyst`), not filled in by default.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stated {
    pub write_downs_of_receivables: bool,
    pub write_downs_of_fixed_assets: bool,
}

/// The nodes given as one decimal, their total (SPEC-0014 R24): every pointer that names the
/// total of such a node names the node as sent, in the result, its diagnostics and its errors.
struct Shorthand(Vec<String>);

/// Whether an optional node was given as one decimal.
fn is_shorthand<T>(node: &Option<TotalOrParts<T>>) -> bool {
    node.as_ref().is_some_and(TotalOrParts::is_shorthand)
}

impl Shorthand {
    fn of(input: &ReorganiseInput) -> Self {
        let mut nodes = Vec::new();
        for (i, y) in input.years.iter().enumerate() {
            let st = y.statutory.as_ref();
            if let Some(bs) = st.and_then(|s| s.balance_sheet.as_ref()) {
                let payables = bs.payables.as_deref();
                for (key, given) in [
                    ("intangible_assets", is_shorthand(&bs.intangible_assets)),
                    ("tangible_assets", is_shorthand(&bs.tangible_assets)),
                    ("receivables", is_shorthand(&bs.receivables)),
                    (
                        "prepayments_and_accrued_income",
                        is_shorthand(&bs.prepayments_and_accrued_income),
                    ),
                    ("equity", is_shorthand(&bs.equity)),
                    ("provisions", is_shorthand(&bs.provisions)),
                    (
                        "employee_severance_indemnity",
                        is_shorthand(&bs.employee_severance_indemnity),
                    ),
                    ("payables", is_shorthand(&bs.payables)),
                    (
                        "payables/financial_debt",
                        payables.is_some_and(|p| is_shorthand(&p.financial_debt)),
                    ),
                    (
                        "payables/shareholder_loans",
                        payables.is_some_and(|p| is_shorthand(&p.shareholder_loans)),
                    ),
                    (
                        "accruals_and_deferred_income",
                        is_shorthand(&bs.accruals_and_deferred_income),
                    ),
                ] {
                    if given {
                        nodes.push(format!("/years/{i}/statutory/balance_sheet/{key}"));
                    }
                }
            }
            if st
                .and_then(|s| s.income_statement.as_ref())
                .is_some_and(|is| is_shorthand(&is.depreciation_and_write_downs))
            {
                nodes.push(format!(
                    "/years/{i}/statutory/income_statement/depreciation_and_write_downs"
                ));
            }
            if let Some(bs) = y
                .reclassified
                .as_ref()
                .and_then(|r| r.balance_sheet.as_ref())
            {
                for (key, given) in [
                    (
                        "operating_working_capital",
                        is_shorthand(&bs.operating_working_capital),
                    ),
                    (
                        "net_financial_position",
                        is_shorthand(&bs.net_financial_position),
                    ),
                ] {
                    if given {
                        nodes.push(format!("/years/{i}/reclassified/balance_sheet/{key}"));
                    }
                }
            }
        }
        Self(nodes)
    }

    /// `text` with every `<node>/total` of a node given as one decimal written `<node>`: a
    /// pointer alone, or a pointer within a message (followed by a character that cannot
    /// continue a pointer).
    fn text(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for node in &self.0 {
            let total = format!("{node}/total");
            let mut done = String::with_capacity(out.len());
            let mut rest = out.as_str();
            while let Some(at) = rest.find(&total) {
                let after = &rest[at + total.len()..];
                let ends = after
                    .chars()
                    .next()
                    .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_' || c == '/'));
                done.push_str(&rest[..at]);
                done.push_str(if ends { node } else { &total });
                rest = after;
            }
            done.push_str(rest);
            out = done;
        }
        out
    }

    fn texts(&self, texts: &mut [String]) {
        for t in texts {
            *t = self.text(t);
        }
    }

    fn error(&self, e: crate::error::FairmarkError) -> crate::error::FairmarkError {
        if self.0.is_empty() {
            return e;
        }
        e.rename_pointers(&|t| self.text(t))
    }

    /// The pointers of the result and the texts of `explain`.
    fn result(&self, output: &mut ReorganiseOutput, ex: &mut Explain) {
        if self.0.is_empty() {
            return;
        }
        for y in &mut output.years {
            for a in &mut y.assignments {
                a.aggregate = self.text(&a.aggregate);
            }
            for a in &mut y.adjustments_applied {
                a.source = self.text(&a.source);
            }
            for c in y
                .balance_sheet
                .sources
                .net_financial_position
                .composition
                .iter_mut()
                .flatten()
            {
                c.source = self.text(&c.source);
            }
            let r = &mut y.income_statement.reconciliations;
            for rec in [
                &mut r.operating_profit,
                &mut r.profit_before_financing_and_taxes,
            ]
            .into_iter()
            .flatten()
            {
                for line in &mut rec.lines {
                    self.texts(&mut line.sources);
                }
            }
        }
        self.texts(&mut ex.conventions);
        for step in &mut ex.steps {
            step.label = self.text(&step.label);
            step.formula = self.text(&step.formula);
        }
    }
}

/// The convention line of the order of the years (SPEC-0014 R21): the dates in chronological
/// order with the input positions they came from.
fn order_convention(input: &ReorganiseInput, order: &[usize]) -> String {
    let years: Vec<String> = order
        .iter()
        .map(|&i| match input.years[i].date {
            Some(d) => format!("{d} (`/years/{i}`)"),
            None => format!("`/years/{i}`, one year without a date (SPEC-0014 R19)"),
        })
        .collect();
    format!(
        "years in chronological order: {} (SPEC-0014 R20, SPEC-0014 R21)",
        years.join(", ")
    )
}

/// The convention line of the unit of the amounts (SPEC-0014 R25): echoed, never applied. The
/// only line that states the unit and that no amount is scaled (audit N4).
fn unit_convention(unit: Option<AmountsUnit>) -> String {
    match unit {
        Some(u) => format!(
            "amounts_unit `{}`: every amount of the input and the result is in {}, the unit \
             stated; the engine scales none of them (SPEC-0014 R25)",
            u.id(),
            match u {
                AmountsUnit::Units => "currency units",
                AmountsUnit::Thousands => "thousands of currency units",
                AmountsUnit::Millions => "millions of currency units",
            }
        ),
        None => "amounts_unit not given: no unit of the amounts is stated; amounts are read and \
                 returned as given, and the engine scales none of them (SPEC-0014 R25)"
            .to_owned(),
    }
}

/// The calculation, on an input whose defaults were filled in.
fn compute(input: &ReorganiseInput, stated: Stated) -> Result<(ReorganiseOutput, Explain)> {
    let shorthand = Shorthand::of(input);
    validate::validate(input).map_err(|e| shorthand.error(e))?;
    let (mut output, mut ex) = years(input, stated, &shorthand).map_err(|e| shorthand.error(e))?;
    shorthand.result(&mut output, &mut ex);
    Ok((output, ex))
}

/// The conventions that hold for the whole request, before those of each year.
fn request_conventions(input: &ReorganiseInput, order: &[usize], ex: &mut Explain) {
    let statutory = input.years.iter().any(|y| y.statutory.is_some());
    ex.convention(order_convention(input, order));
    ex.convention(unit_convention(input.amounts_unit));
    ex.convention(
        "missing inputs are never taken as zero: an output whose inputs are missing is null and \
         listed in `diagnostics.not_computed` with the pointers of the missing inputs (R6)",
    );
    ex.convention(
        "checks are exact, with no tolerance, listed in `diagnostics.checks`; a relation with a \
         side missing is reported as `not_checked` (R7, Decision 2)",
    );
    ex.convention(
        "each side of a check is the exact sum of the amounts given, never a sum rounded to the \
         decimal type: a consistent statement is never refused and sides that differ are always \
         refused (R65)",
    );
    ex.convention(crate::num::totals_convention(
        "every aggregate, subtotal and change computed from amounts",
    ));
    if statutory {
        ex.convention("amounts as presented in the statutory layouts (R3, Decision 3)");
    }
    income_statement::conventions(input, ex);
    ex.convention(partial::ROUNDING_DIFFERENCE_CONVENTION);
    ex.convention(NFP_CONVENTION);
    esma::conventions(input, ex);
    if statutory {
        ex.convention(
            "net financial position: C.III and all of C.IV inside, operating cash out only by an \
             `operating_cash` adjustment (Decision 11); financial debt and shareholder loans \
             treated as financial debt are its gross debt",
        );
        ex.convention(
            "bridge items at their carrying amount: non-operating assets as labelled amounts, \
             debt-like items with measurement basis `book_value` (Decision 15)",
        );
        ex.convention(
            "subscribed capital unpaid (assets A, and item A presented within C.II) deducted from \
             equity (Decision 14); not given, it is zero (D1)",
        );
        ex.convention(
            "derivative liabilities within provisions B treated as `financial_liability` are \
             non-current in the net financial position (D3)",
        );
        ex.convention(
            "derivative assets are not given separately and follow their aggregate (D3): those \
             within B.III (B.III.4) follow the treatment of B.III and are non-current in the net \
             financial position; those within C.III (C.III.5) are current financial assets of \
             the net financial position",
        );
        ex.convention(
            "current and non-current: receivables (C.II) and payables (D) split by their \
             statutory amounts beyond one year, read as twelve months (R15); the adjustments of \
             the reorganisation do not change the statutory maturities",
        );
    }
    if input.years.iter().any(|y| {
        y.statutory
            .as_ref()
            .is_some_and(|s| s.balance_sheet.is_some())
    }) {
        ex.convention(
            "payables to group companies (D.9 to D.11-bis) stay in operating working capital \
             unless an `intercompany_financing` adjustment moves their financial part (R27)",
        );
    }
    let reclassified: Vec<String> = order
        .iter()
        .copied()
        .filter(|&i| input.years[i].reclassified.is_some())
        .map(|i| year_name(input, i))
        .collect();
    if !reclassified.is_empty() {
        ex.convention(format!(
            "treatments and adjustments do not apply to the reclassified entries: {}",
            reclassified.join(", ")
        ));
    }
}

/// The balance sheet and income statement of year `i` in its form, or every error found in it
/// (R54: both statements of a reclassified year are checked, so the errors of both are
/// reported).
fn year(
    input: &ReorganiseInput,
    i: usize,
    name: &str,
    form: Option<Form>,
    stated: Stated,
    ex: &mut Explain,
    later: &mut Vec<String>,
) -> std::result::Result<(YearBody, income_statement::IncomeStatementBody), Vec<crate::FairmarkError>>
{
    match form {
        Some(Form::Reclassified) => match (
            reclassified::reclassified(input, i, name, ex),
            income_statement::reclassified(input, i, name, ex),
        ) {
            (Ok(bs), Ok(is)) => Ok((bs, is)),
            (bs, is) => Err(bs.err().into_iter().chain(is.err()).collect()),
        },
        _ => {
            zero_treatment_conventions(input, i, name, ex);
            taken_as_zero_conventions(input, i, name, ex);
            let mut notes = Notes(later);
            balance_sheet::statutory(input, i, name, ex, &mut notes)
                .and_then(|bs| {
                    income_statement::statutory(input, i, name, stated, ex, &mut notes)
                        .map(|is| (bs, is))
                })
                .map_err(|e| vec![e])
        }
    }
}

/// Every year, computed in chronological order (SPEC-0014 R20, R21).
fn years(
    input: &ReorganiseInput,
    stated: Stated,
    shorthand: &Shorthand,
) -> Result<(ReorganiseOutput, Explain)> {
    let order = validate::chronological(input);
    let mut ex = Explain::new(FORMULA);
    request_conventions(input, &order, &mut ex);

    let mut later = Vec::new();
    // R54: the errors of every year, reported together.
    let mut found = crate::error::Found::new();
    let mut years = Vec::with_capacity(input.years.len());
    // R38: the entries not computed of each balance sheet, kept for the changes.
    let mut kept = Vec::with_capacity(input.years.len());
    // R65: the exact totals of each balance sheet, kept for the relation of the changes.
    let mut totals = Vec::with_capacity(input.years.len());
    // SPEC-0013 R9: the checks of the years, written after those of the pairs (pointer order).
    let mut year_checks = Vec::new();
    for (position, &i) in order.iter().enumerate() {
        let y = &input.years[i];
        let name = year_name(input, i);
        let form = match (&y.statutory, &y.reclassified) {
            (Some(_), _) => Some(Form::Statutory),
            (None, Some(_)) => Some(Form::Reclassified),
            (None, None) => None,
        };
        ex.convention(match form {
            Some(Form::Statutory) => format!("year {name}: statutory form"),
            Some(Form::Reclassified) => format!("year {name}: reclassified form"),
            None => format!(
                "year {name}: no form given: nothing is computed; every output is listed in \
                 `diagnostics.not_computed`"
            ),
        });
        let layout = y.statutory.as_ref().and_then(|s| s.layout);
        if let Some(l) = layout {
            ex.convention(format!(
                "year {name}: layout `{}` echoed; no number depends on it",
                l.id()
            ));
        }
        // R54: an error of a year stops that year only; every year is computed, and every
        // error found is reported in one call, in the canonical order (ADR 0014 G5).
        let (mut body, income) = match year(input, i, &name, form, stated, &mut ex, &mut later) {
            Ok(year) => year,
            Err(errors) => {
                errors.into_iter().for_each(|e| found.push(e));
                continue;
            }
        };
        body.assignments.extend(income.assignments);
        body.adjustments_applied.extend(income.adjustments_applied);
        body.adjustments_applied.sort_by_key(|a| a.entry);
        body.checks.extend(income.checks);
        body.not_computed.income_statement = income.not_computed;
        // SPEC-0012 R5, R7: the checks of the year, by relation id, located at the year's block;
        // its outputs not computed, by pointer when the envelope is built.
        // Pointers into the result use the chronological position (SPEC-0014 R21).
        let at = format!("/value/years/{position}");
        year_checks.extend(
            body.checks
                .into_iter()
                .map(|(id, c)| crate::diagnostics::Check {
                    id: id.to_owned(),
                    status: c.status,
                    pointer: at.clone(),
                    pointers: c.pointers.iter().map(|p| shorthand.text(p)).collect(),
                }),
        );
        let NotComputed {
            balance_sheet,
            income_statement,
            current_non_current,
        } = body.not_computed;
        let named = |mut e: NotComputedEntry| {
            e.missing = e.missing.iter().map(|p| shorthand.text(p)).collect();
            e
        };
        let balance_sheet: Vec<NotComputedEntry> = balance_sheet.into_iter().map(named).collect();
        kept.push(balance_sheet.clone());
        totals.push(body.totals);
        ex.not_computed(
            balance_sheet
                .into_iter()
                .chain(income_statement.into_iter().map(named))
                .chain(current_non_current.into_iter().map(named))
                .map(|mut e| {
                    e.output = format!("/years/{position}{}", e.output);
                    e.into_diagnostic()
                }),
        );
        years.push(YearOutput {
            input_pointer: format!("/years/{i}"),
            label: y.label.clone(),
            date: y.date,
            form,
            layout,
            balance_sheet: body.balance_sheet,
            income_statement: income.income_statement,
            current_non_current: body.current_non_current,
            assignments: body.assignments,
            adjustments_applied: body.adjustments_applied,
        });
    }
    found.finish()?;
    for text in later {
        ex.convention(text);
    }
    let read: Vec<changes::YearRead<'_>> = years
        .iter()
        .zip(&order)
        .zip(&kept)
        .zip(&totals)
        .map(|(((output, &i), not_computed), totals)| changes::YearRead {
            output,
            input: i,
            name: year_name(input, i),
            not_computed,
            totals: totals.as_ref(),
        })
        .collect();
    let (changes, pair_checks) = changes::compute(input, &read, &mut ex)?;
    ex.checks(pair_checks);
    ex.checks(year_checks);
    Ok((
        ReorganiseOutput {
            years,
            changes,
            amounts_unit: input.amounts_unit,
        },
        ex,
    ))
}

/// R8: a required treatment of an aggregate given as zero is not needed, and the conventions
/// say so.
fn zero_treatment_conventions(input: &ReorganiseInput, i: usize, name: &str, ex: &mut Explain) {
    let y = &input.years[i];
    let Some(bs) = y.statutory.as_ref().and_then(|s| s.balance_sheet.as_ref()) else {
        return;
    };
    let overrides = y.treatment_overrides.as_ref();
    let zero = |v: Option<Decimal>| v.is_some_and(|v| v.is_zero());
    if zero(bs.financial_fixed_assets)
        && input.treatments.financial_fixed_assets.is_none()
        && overrides
            .and_then(|o| o.financial_fixed_assets.as_ref())
            .is_none()
    {
        ex.convention(format!(
            "year {name}: financial fixed assets (B.III) are zero: no treatment is needed"
        ));
    }
    // R48 item 2: loans taken as zero within payables D given as zero need no treatment either.
    let sl = bs
        .payables
        .as_ref()
        .and_then(|p| p.of_which(p.shareholder_loans.as_ref()))
        .and_then(|n| n.total);
    if zero(sl)
        && input.treatments.shareholder_loans.is_none()
        && overrides
            .and_then(|o| o.shareholder_loans.as_ref())
            .is_none()
    {
        ex.convention(format!(
            "year {name}: shareholder loans (D) are zero: no treatment is needed"
        ));
    }
    let deriv = bs
        .provisions
        .as_ref()
        .and_then(|p| p.of_which_derivative_liabilities);
    if zero(deriv) && input.treatments.derivative_liabilities.is_none() {
        ex.convention(format!(
            "year {name}: derivative liabilities within provisions (B) are zero: no treatment \
             is needed"
        ));
    }
}

/// `statements.reorganise` (SPEC-0005).
pub struct Reorganise;

impl Method for Reorganise {
    const ID: &'static str = "statements.reorganise";
    const TITLE: &'static str = "Financial statements — operating and financing reorganisation";
    const DESCRIPTION: &'static str = "Reorganises statutory aggregates (art. 2424, 2425, \
        abridged art. 2435-bis) or totals already reclassified, for one or more financial years, \
        into invested capital, non-operating assets, equity, quasi-equity, the net financial \
        position (SPEC-0007 type) and debt-like items, plus current and non-current amounts for \
        the ratios, and the income statement by nature reorganised into value of production, \
        value added, EBITDA, operating profit, investing result, profit before financing and \
        taxes (subtotals aligned with IFRS 18), non-recurring and financing results, profit \
        before tax and net income, with its reconciliations with A − B, and the exact changes of \
        the balance sheet amounts between consecutive years; best effort: each output is computed when its inputs are given, otherwise null and listed in \
        `diagnostics.not_computed` with the missing input pointers; totals are checked exactly \
        (FM-E026), every relation listed in `diagnostics.checks`.";
    const VERSION: &'static str = "6";

    type Input = ReorganiseInput;
    type Output = ReorganiseOutput;

    fn validate(input: &Self::Input, defaults: &[crate::explain::DefaultApplied]) -> Result<()> {
        validate::validate(input)
            .map_err(|e| Shorthand::of(input).error(e.without_defaulted(&unnamed(input, defaults))))
    }

    fn compute(input: &ReorganiseInput) -> Result<(ReorganiseOutput, Explain)> {
        compute(
            input,
            Stated {
                write_downs_of_receivables: input.treatments.write_downs_of_receivables.is_some(),
                write_downs_of_fixed_assets: input.treatments.write_downs_of_fixed_assets.is_some(),
            },
        )
    }

    /// A treatment of B10 c or B10 d filled in by default is not the analyst's: its assignment
    /// keeps the origin `mapping`.
    fn compute_with_defaults(
        input: &ReorganiseInput,
        defaults: &[DefaultApplied],
    ) -> Result<(ReorganiseOutput, Explain)> {
        let filled = |field: &str| defaults.iter().any(|d| d.pointer == field);
        compute(
            input,
            Stated {
                write_downs_of_receivables: input.treatments.write_downs_of_receivables.is_some()
                    && !filled("/treatments/write_downs_of_receivables"),
                write_downs_of_fixed_assets: input.treatments.write_downs_of_fixed_assets.is_some()
                    && !filled("/treatments/write_downs_of_fixed_assets"),
            },
        )
        // An item taken as zero is read, never named (final review of #279; R51 item 3).
        .map_err(|e| e.without_defaulted(&unnamed(input, defaults)))
    }

    /// R8 as clarified on 2026-11-08, R17, R18, E3, F1, P1: by year, the `default` destination
    /// of every statutory aggregate given (balance sheet, then A5, B14, B10 c and B10 d of the
    /// income statement; one entry each, with the pointer of the item, the destination and the
    /// reason; B10 c and B10 d only while their treatment is not given), then the input defaults
    /// `write_downs_of_receivables = operating` and `write_downs_of_fixed_assets = operating`,
    /// each filled in and listed only when a statutory year gives its aggregate (F1). The items
    /// taken as zero are not defaults of the schema: they are stated in the conventions (R51).
    /// `Method::run_typed` then lists them in input order (SPEC-0013 R9).
    fn apply_defaults(input: &mut ReorganiseInput) -> Vec<DefaultApplied> {
        let mut out = Vec::new();
        // A4 of 2026-11-09 (amends F1): the write-down treatments decide what is computed
        // whenever a statutory year gives an income statement, so their defaults are filled in
        // and listed then.
        let income_statement = input.years.iter().any(|y| {
            y.statutory
                .as_ref()
                .is_some_and(|s| s.income_statement.is_some())
        });
        for (i, y) in input.years.iter().enumerate() {
            let Some(st) = &y.statutory else { continue };
            if let Some(bs) = &st.balance_sheet {
                for row in BALANCE_SHEET_DEFAULTS {
                    if (row.given)(bs).is_some() {
                        out.push(DefaultApplied::destination(
                            format!("/years/{i}/statutory/balance_sheet/{}", row.key),
                            row.destination.id(),
                            row.reason,
                        ));
                    }
                }
            }
            if let Some(is) = &st.income_statement {
                for row in INCOME_STATEMENT_DEFAULTS {
                    if (row.given)(is).is_some() && !(row.stated)(&input.treatments) {
                        out.push(DefaultApplied::destination(
                            format!("/years/{i}/statutory/income_statement/{}", row.key),
                            row.destination.id(),
                            row.reason,
                        ));
                    }
                }
            }
        }
        if income_statement && input.treatments.write_downs_of_receivables.is_none() {
            input.treatments.write_downs_of_receivables = Some(WriteDownsOfReceivables::Operating);
            out.push(DefaultApplied::new(
                "/treatments/write_downs_of_receivables",
                serde_json::json!("operating"),
                WRITE_DOWNS_OF_RECEIVABLES_DEFAULT,
            ));
        }
        if income_statement && input.treatments.write_downs_of_fixed_assets.is_none() {
            input.treatments.write_downs_of_fixed_assets = Some(WriteDownsOfFixedAssets::Operating);
            out.push(DefaultApplied::new(
                "/treatments/write_downs_of_fixed_assets",
                serde_json::json!("operating"),
                WRITE_DOWNS_OF_FIXED_ASSETS_DEFAULT,
            ));
        }
        // SPEC-0001 R54: the `other_items` not given of the net financial position of a
        // reclassified year, reported and not written into the input.
        for (i, y) in input.years.iter().enumerate() {
            let position = y
                .reclassified
                .as_ref()
                .and_then(|r| r.balance_sheet.as_ref())
                .and_then(|b| b.net_financial_position.as_ref())
                .and_then(|n| n.position.as_ref());
            if let Some(p) = position {
                out.extend(p.other_items_default(&format!(
                    "/years/{i}/reclassified/balance_sheet/net_financial_position/position"
                )));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use std::collections::BTreeSet;

    /// The object definition a property leads to: its `$ref`, or that of the branch of an
    /// optional property.
    fn object_of<'a>(root: &'a Value, node: &'a Value) -> Option<&'a Value> {
        if let Some(r) = node.get("$ref").and_then(Value::as_str) {
            let def = root.pointer(r.trim_start_matches('#'))?;
            return def.get("properties").is_some().then_some(def);
        }
        let branches = node.get("anyOf").and_then(Value::as_array)?;
        let objects: Vec<&Value> = branches.iter().filter_map(|b| object_of(root, b)).collect();
        match objects.as_slice() {
            [one] => Some(one),
            _ => None,
        }
    }

    /// The branches of `node`, nested choices flattened.
    fn branches(node: &Value) -> Vec<&Value> {
        match node.get("anyOf").and_then(Value::as_array) {
            Some(b) => b.iter().flat_map(branches).collect(),
            None => vec![node],
        }
    }

    /// True for a node with a total and parts (SPEC-0014 R24): a decimal branch beside an object
    /// branch.
    fn total_or_parts(root: &Value, node: &Value) -> bool {
        let b = branches(node);
        b.iter().any(|x| {
            x.get("pattern").and_then(Value::as_str) == Some(crate::number_format::DECIMAL_PATTERN)
        }) && b.iter().any(|x| object_of(root, x).is_some())
    }

    /// Every node of a year that the published input schema lets be given as one decimal, as
    /// a pointer below the year, derived from the schema and not from a list.
    fn shorthand_paths(root: &Value) -> BTreeSet<String> {
        fn walk(root: &Value, def: &Value, at: &str, depth: usize, out: &mut BTreeSet<String>) {
            let Some(props) = def.get("properties").and_then(Value::as_object) else {
                return;
            };
            for (key, node) in props {
                let here = format!("{at}/{key}");
                if total_or_parts(root, node) {
                    out.insert(here.clone());
                }
                if depth < 8 {
                    if let Some(object) = object_of(root, node) {
                        walk(root, object, &here, depth + 1, out);
                    }
                }
            }
        }
        let mut out = BTreeSet::new();
        walk(root, &root["$defs"]["Year"], "", 0, &mut out);
        out
    }

    /// `value` (an object) with `leaf` at `pointer`, every missing parent an empty object.
    fn put(value: &mut Value, pointer: &str, leaf: Value) {
        let mut node = value;
        let tokens: Vec<&str> = pointer.split('/').skip(1).collect();
        for (n, t) in tokens.iter().enumerate() {
            if n + 1 == tokens.len() {
                node[*t] = leaf;
                return;
            }
            if node.get(*t).is_none() {
                node[*t] = json!({});
            }
            node = &mut node[*t];
        }
    }

    /// SPEC-0014 R24: only a whole pointer `<node>/total` is renamed, never a longer field or path
    /// that begins with it; conventions and steps are renamed with the result (mutants of PR #450).
    #[test]
    fn the_shorthand_renames_only_the_total_of_its_nodes() {
        let s = Shorthand(vec!["/n".to_owned()]);
        assert_eq!(s.text("`/n/total` and /n/total"), "`/n` and /n");
        for kept in ["/n/totals", "/n/total_x", "/n/total/x"] {
            assert_eq!(s.text(kept), kept);
        }
        let mut output = ReorganiseOutput {
            years: Vec::new(),
            changes: Vec::new(),
            amounts_unit: None,
        };
        let mut ex = Explain::new("f");
        ex.convention("read `/n/total`".to_owned());
        ex.step(
            "step `/n/total`",
            "`/n/total` = 1",
            rust_decimal::Decimal::ONE,
        );
        s.result(&mut output, &mut ex);
        assert_eq!(ex.conventions, ["read `/n`"]);
        assert_eq!(ex.steps[0].label, "step `/n`");
        assert_eq!(ex.steps[0].formula, "`/n` = 1");
    }

    /// Review of SPEC-0014 (SPEC-0014 R24): every node the published schema lets be given as one
    /// decimal is found by [`Shorthand::of`], alone, at its pointer; the list of `Shorthand::of`
    /// cannot miss a node the schema accepts.
    #[test]
    fn every_node_written_as_one_decimal_is_known_to_the_shorthand() {
        let root = crate::registry::input_schema(Reorganise::ID).unwrap();
        let paths = shorthand_paths(&root);
        assert!(paths.len() >= 14, "{paths:?}");
        for path in &paths {
            let mut year = json!({});
            put(&mut year, path, json!("1"));
            let typed: ReorganiseInput = serde_json::from_value(json!({"years": [year]})).unwrap();
            assert_eq!(
                Shorthand::of(&typed).0,
                [format!("/years/0{path}")],
                "{path}"
            );
        }
    }

    /// A statutory year whose balance sheet balances (invested capital 1200, net financial
    /// position 400, equity 800), and a reclassified year: every node with a total and parts is
    /// given in one of them as an object with its total.
    fn bases() -> [Value; 2] {
        [
            json!({"years": [{"statutory": {
                "balance_sheet": {
                    "subscribed_capital_unpaid": "0",
                    "intangible_assets": {"total": "100"},
                    "tangible_assets": {"total": "900"},
                    "financial_fixed_assets": "0",
                    "inventories": "300",
                    "receivables": {"total": "500"},
                    "current_financial_assets": "0",
                    "cash": "200",
                    "prepayments_and_accrued_income": {"total": "0"},
                    "equity": {"total": "800"},
                    "provisions": {"total": "0"},
                    "employee_severance_indemnity": {"total": "100"},
                    "payables": {"total": "1100", "beyond_one_year": "400",
                        "financial_debt": {"total": "600", "beyond_one_year": "400"},
                        "shareholder_loans": {"total": "0"}},
                    "accruals_and_deferred_income": {"total": "0"}},
                "income_statement": {"depreciation_and_write_downs": {"total": "50"},
                    "personnel_costs": "10"}}}],
                "treatments": {"shareholder_loans": "financial_debt"}}),
            json!({"years": [{"reclassified": {"balance_sheet": {
                "operating_fixed_assets": "1000", "operating_working_capital": {"total": "200"},
                "operating_provisions": "0", "net_financial_position": {"total": "400"},
                "equity": "800"}}}]}),
        ]
    }

    /// `text` with every pointer `<node>/total` written `<node>`, as [`Shorthand::text`] does.
    fn named_by_node(text: &str, node: &str) -> String {
        Shorthand(vec![node.to_owned()]).text(text)
    }

    /// SPEC-0014 R24, AC16: for every node the schema lets be given as one decimal, the decimal and
    /// the object with only `total` give the same envelope and hash, except that the pointers of
    /// the total name the node as sent.
    #[test]
    fn a_node_given_as_one_decimal_is_its_total() {
        let root = crate::registry::input_schema(Reorganise::ID).unwrap();
        for path in shorthand_paths(&root) {
            let pointer = format!("/years/0{path}");
            let base = bases()
                .into_iter()
                .find(|b| b.pointer(&pointer).is_some())
                .unwrap_or_else(|| panic!("{path}: give the node in a base"));
            let total = base.pointer(&format!("{pointer}/total")).unwrap().clone();
            let mut object = base.clone();
            *object.pointer_mut(&pointer).unwrap() = json!({"total": total});
            let mut shorthand = base;
            *shorthand.pointer_mut(&pointer).unwrap() = total;
            let a = crate::run(Reorganise::ID, &object.to_string()).unwrap();
            let b = crate::run(Reorganise::ID, &shorthand.to_string()).unwrap();
            assert_eq!(
                a["meta"]["input_hash"], b["meta"]["input_hash"],
                "{pointer}"
            );
            assert_eq!(
                b.to_string(),
                named_by_node(&a.to_string(), &pointer),
                "{pointer}"
            );
        }
    }

    /// The fields filled in by default are named, the default destination of an item given is
    /// not: an error never names a field the analyst did not give (final review of #279;
    /// mutants of #361, `taken_by_default`).
    #[test]
    fn only_the_fields_filled_in_are_taken_by_default() {
        let defaults = [
            DefaultApplied::destination("/years/0/statutory/balance_sheet/cash", "cash", "r"),
            DefaultApplied::new(
                "/years/0/statutory/balance_sheet/subscribed_capital_unpaid",
                serde_json::json!("0"),
                "r",
            ),
            DefaultApplied::new(
                "/treatments/write_downs_of_receivables",
                serde_json::json!("operating"),
                "r",
            ),
        ];
        assert_eq!(
            taken_by_default(&defaults),
            [
                "/years/0/statutory/balance_sheet/subscribed_capital_unpaid",
                "/treatments/write_downs_of_receivables"
            ]
        );
        assert!(taken_by_default(&defaults[..1]).is_empty());
    }
}
