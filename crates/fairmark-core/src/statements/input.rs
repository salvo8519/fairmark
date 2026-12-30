//! Input of `statements.reorganise` version 5 (SPEC-0005 R1 to R5, R8 to R10, R17, R21, R22,
//! R25 to R28, R35, R36, R43, R48, R51, R55, R57, R58; SPEC-0014 R19 to R27).
//!
//! Both forms (`statutory`, `reclassified`), both statements, the treatments, the per-year
//! overrides and every adjustment kind of Appendix C. Version 3 added the statements contract
//! of SPEC-0014: dated years in any order (SPEC-0014 R19, SPEC-0014 R20), flat adjustments
//! keyed by the year's date (SPEC-0014 R22), a node total written as one decimal (SPEC-0014
//! R24), the unit of the amounts (SPEC-0014 R25) and the current and non-current block of a
//! reclassified year (SPEC-0014 R26). Version 4, never released, adds no field: it reads a zero
//! amount without its split, and a part not given within an aggregate given as zero, as zero
//! (R43, R48). Version 5 adds no field either: it declares no default for the items taken as
//! zero (R51), reads a part beyond one year given without its total (R55) and refuses a year
//! name given twice and the overrides of a year without a form (R57, R58).
//!
//! Every amount is in the unit of the statements stated by `amounts_unit`, one unit per call,
//! never scaled, and entered as presented in the statutory layouts (R3): zero or more unless the
//! field says "signed". Every node is optional (R6): a missing input is never taken as zero,
//! except the items of [`TAKEN_AS_ZERO`], taken as zero and stated in the conventions (R51).

use std::borrow::Cow;
use std::ops::Deref;

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::dates::Date;
use crate::dcf::BridgeClaim;
use crate::ratios::NetFinancialPosition;
use crate::tv::Line;

use super::Destination;

/// Input of `statements.reorganise` (version 5).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReorganiseInput {
    /// One or more financial years, in any order, each in the `statutory` or the
    /// `reclassified` form. The years are sorted by `date`, oldest first (SPEC-0014 R20); with more
    /// than one year every year gives its `date` (SPEC-0014 R19), and consecutive years in that
    /// order are one financial year apart.
    #[schemars(length(min = 1))]
    pub years: Vec<Year>,
    /// Unit of every amount of the input and of the result: `units`, `thousands` or
    /// `millions` of the currency of the statements (art. 2423 c.c.). Echoed in
    /// `value.amounts_unit` and in the conventions; no amount is ever scaled (SPEC-0014 R25).
    /// Optional, no default: when not given, the result states that no unit was stated.
    #[serde(default)]
    pub amounts_unit: Option<AmountsUnit>,
    /// Treatments stated once for the call, applied to every statutory year (R8, R9, R17).
    /// A treatment is needed only for an aggregate given and not zero. Default: none, except
    /// `write_downs_of_receivables` and `write_downs_of_fixed_assets`, which default to
    /// `operating`, filled in and listed in `meta.defaults_applied` whenever a statutory year
    /// gives an income statement (A4).
    #[serde(default)]
    pub treatments: Treatments,
    /// Labelled adjustments of Appendix C, one entry per adjustment and year, each with the
    /// `date` of its year (SPEC-0014 R22). A year with no entry has no such adjustment. They apply
    /// to statutory entries only. Default: none.
    #[serde(default)]
    pub adjustments: Vec<Adjustment>,
    /// Views of the net financial position returned besides the functional one of R13, each at
    /// most once: `esma`, the ESMA table of net financial indebtedness (ESMA32-382-1138,
    /// guideline 39, lines A to M), in `esma_view` of each year (SPEC-0005 R29). Not given, or
    /// empty: the functional view only, which is also the only one that feeds `dcf.fcff` and
    /// `ratios.*`; nothing is listed in `meta.defaults_applied`, because no number depends on it.
    #[serde(default)]
    pub net_financial_position_views: Vec<NetFinancialPositionView>,
    /// Where the analyst places in the ESMA table five items whose line depends on facts the
    /// statutory layout does not give (whether a loan bears interest) or that ESMA32-382-1138,
    /// Guideline 39, does not address (maintainer decision of 2026-12-19 on T44), stated once for
    /// the call and used only by the ESMA view. An item not zero in a year without its placement
    /// leaves the lines it could enter not computed (`choice_required`). Default: none; requires
    /// `net_financial_position_views` with `esma`.
    #[serde(default)]
    pub esma_placements: EsmaPlacements,
}

/// The ESMA line of an item that may be interest-bearing financial debt (paragraph 180) or a
/// non-current non-interest-bearing debt with a significant financing component (paragraphs
/// 183, 184), or neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EsmaPlacement {
    /// Financial debt: the current part in G (E + F), the non-current part in I + J.
    FinancialDebt,
    /// Line K, non-current trade and other payables.
    NonCurrentTradeAndOtherPayables,
    /// Left out of the table.
    Excluded,
}

/// The ESMA line of a current item (accrued interest payable): line K is non-current.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CurrentEsmaPlacement {
    /// Current financial debt, in G (E + F).
    FinancialDebt,
    /// Left out of the table.
    Excluded,
}

/// The ESMA line of a loan (shareholder loans, intercompany financing): Guideline 39 places
/// every loan, so it cannot be excluded (maintainer decision of 2026-12-19).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LoanPlacement {
    /// Interest-bearing: financial debt, the current part in G (E + F), the non-current part in
    /// I + J (paragraph 180).
    FinancialDebt,
    /// Not interest-bearing: the part beyond one year in line K; the part within one year stays
    /// outside the table, as a reconciling item (paragraph 183).
    NonCurrentTradeAndOtherPayables,
}

/// The ESMA placements declared by the analyst (SPEC-0005 R30 as amended on 2026-12-19). A
/// placement not given is omitted from the canonical input, so the default of the object holds
/// no `null`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct EsmaPlacements {
    /// Shareholder loans (D.3), whatever their functional treatment: `financial_debt` when
    /// interest-bearing (paragraph 180), or `non_current_trade_and_other_payables` when not
    /// (paragraph 183: the part beyond one year in K, the part within one year outside the
    /// table). Not given: none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shareholder_loans: Option<LoanPlacement>,
    /// The `intercompany_financing` entries (D.9 to D.11-bis moved to gross debt), placed as
    /// shareholder loans are. Not given: none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intercompany_financing: Option<LoanPlacement>,
    /// Derivative liabilities treated `financial_liability` (non-current, D3), not addressed by
    /// Guideline 39: `financial_debt` (I + J), `non_current_trade_and_other_payables` (K) or
    /// `excluded`. Not given: none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub derivative_liabilities: Option<EsmaPlacement>,
    /// Accrued interest moved by `accrued_interest` adjustments (current), not addressed by
    /// Guideline 39: `financial_debt` (G) or `excluded`. Not given: none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accrued_interest: Option<CurrentEsmaPlacement>,
    /// Tax payables moved by `tax_instalments` adjustments, not addressed by Guideline 39:
    /// `financial_debt` (G or I + J by the entry's maturity),
    /// `non_current_trade_and_other_payables` (K, non-current: refused, `FM-E001` `conflict`,
    /// while an entry due within one year is not zero) or `excluded`. Not given: none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tax_instalments: Option<EsmaPlacement>,
}

impl EsmaPlacement {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::FinancialDebt => "financial_debt",
            Self::NonCurrentTradeAndOtherPayables => "non_current_trade_and_other_payables",
            Self::Excluded => "excluded",
        }
    }
}

impl From<LoanPlacement> for EsmaPlacement {
    fn from(p: LoanPlacement) -> Self {
        match p {
            LoanPlacement::FinancialDebt => Self::FinancialDebt,
            LoanPlacement::NonCurrentTradeAndOtherPayables => Self::NonCurrentTradeAndOtherPayables,
        }
    }
}

impl From<CurrentEsmaPlacement> for EsmaPlacement {
    fn from(p: CurrentEsmaPlacement) -> Self {
        match p {
            CurrentEsmaPlacement::FinancialDebt => Self::FinancialDebt,
            CurrentEsmaPlacement::Excluded => Self::Excluded,
        }
    }
}

/// A view of the net financial position returned besides the functional one (SPEC-0005 R29).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NetFinancialPositionView {
    /// The ESMA table of net financial indebtedness (ESMA32-382-1138, guideline 39, lines A to
    /// M; Consob, Richiamo di attenzione n. 5/21), with its reconciliation with the functional
    /// net financial position.
    Esma,
}

/// Unit of the amounts of a call (SPEC-0014 R25): stated, echoed, never applied to a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AmountsUnit {
    /// Currency units, as in statements in euro units without decimals.
    Units,
    /// Thousands of currency units, as allowed in the notes (art. 2423 c.c., sixth paragraph).
    Thousands,
    /// Millions of currency units.
    Millions,
}

impl AmountsUnit {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Units => "units",
            Self::Thousands => "thousands",
            Self::Millions => "millions",
        }
    }
}

/// A node with a total and parts, given as an object of its fields or as one decimal, which is its
/// total (SPEC-0014 R24): `"receivables": "500"` reads as `"receivables": {"total": "500"}`. The
/// canonical input writes the object, so both spellings have the same `meta.input_hash`; the
/// pointers that name the total of a node given as one decimal name the node as sent.
#[derive(Debug, Clone)]
pub struct TotalOrParts<T> {
    node: T,
    /// Whether the node was given as one decimal.
    shorthand: bool,
}

/// A node type with a `total` (SPEC-0014 R24).
pub trait WithTotal: Default {
    /// The node with its total alone.
    fn with_total(total: Decimal) -> Self;
}

impl<T> TotalOrParts<T> {
    /// Whether the node was given as one decimal, its total.
    pub(crate) fn is_shorthand(&self) -> bool {
        self.shorthand
    }
}

impl<T: Default> Default for TotalOrParts<T> {
    fn default() -> Self {
        T::default().into()
    }
}

impl<T> From<T> for TotalOrParts<T> {
    fn from(node: T) -> Self {
        Self {
            node,
            shorthand: false,
        }
    }
}

impl<T> Deref for TotalOrParts<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.node
    }
}

impl<T: Serialize> Serialize for TotalOrParts<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.node.serialize(serializer)
    }
}

impl<'de, T: serde::de::DeserializeOwned + WithTotal> Deserialize<'de> for TotalOrParts<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        use serde_json::Value;

        let value = Value::deserialize(deserializer)?;
        if let Value::String(text) = &value {
            // The grammar of the core reader (SPEC-0014 R7, R8), as for every decimal field.
            if !crate::number_format::is_decimal_text(text) {
                return Err(D::Error::custom(format!(
                    "invalid value: string \"{text}\", expected a decimal (the total of the \
                     node) or an object of its fields"
                )));
            }
        }
        if matches!(value, Value::String(_) | Value::Number(_)) {
            let total: Decimal = serde_path_to_error::deserialize(value)
                .map_err(|e| D::Error::custom(crate::registry::nested_error(&[], e)))?;
            return Ok(Self {
                node: T::with_total(total),
                shorthand: true,
            });
        }
        serde_path_to_error::deserialize(value)
            .map(T::into)
            .map_err(|e| D::Error::custom(crate::registry::nested_error(&[], e)))
    }
}

impl<T: JsonSchema> JsonSchema for TotalOrParts<T> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        format!("TotalOrParts_{}", T::schema_name()).into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let mut total = generator.subschema_for::<Decimal>();
        total.insert(
            "description".to_owned(),
            "The total of the node alone, in currency units: the same as an object with only \
             `total` (SPEC-0014 R24)."
                .into(),
        );
        total.insert(
            crate::reading::UNIT_ANNOTATION.to_owned(),
            crate::reading::AMOUNT_UNIT.into(),
        );
        schemars::json_schema!({"anyOf": [total, generator.subschema_for::<T>()]})
    }
}

/// Implements [`WithTotal`] for node types whose total is the field `total`.
macro_rules! with_total {
    ($($name:ident),* $(,)?) => {$(
        impl WithTotal for $name {
            fn with_total(total: Decimal) -> Self {
                Self { total: Some(total), ..Self::default() }
            }
        }
    )*};
}

/// One financial year (R2).
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Year {
    /// Name of the year in the result, for example "2024". Optional; reported as given.
    pub label: Option<String>,
    /// Balance sheet date (closing date of the financial year), ISO 8601 `YYYY-MM-DD`. Required
    /// when `years` has more than one entry (SPEC-0014 R19); a single year may omit it. The years
    /// are sorted by it, and adjustments name their year by it (SPEC-0014 R20, SPEC-0014 R22).
    pub date: Option<Date>,
    /// The statutory aggregates of art. 2424 and 2425 (Appendix A). Give this or
    /// `reclassified`, not both.
    pub statutory: Option<Statutory>,
    /// Totals already reclassified (Appendix B). Give this or `statutory`, not both.
    pub reclassified: Option<Reclassified>,
    /// For this year only, another treatment of financial fixed assets (B.III) or of
    /// shareholder loans, or a split by amounts (R9). No other aggregate can be overridden.
    pub treatment_overrides: Option<TreatmentOverrides>,
}

/// The statutory layout, echoed in the result; no number depends on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    /// Ordinary layout, art. 2424 and 2425 of the Civil Code.
    Ordinary,
    /// Abridged layout, art. 2435-bis.
    Abridged,
    /// Micro-entity layout, art. 2435-ter.
    MicroEntity,
}

impl Layout {
    /// The value as written in the input and the result.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Ordinary => "ordinary",
            Self::Abridged => "abridged",
            Self::MicroEntity => "micro_entity",
        }
    }
}

/// A year in the statutory form.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Statutory {
    /// `ordinary`, `abridged` or `micro_entity`; optional, echoed only.
    pub layout: Option<Layout>,
    /// Balance sheet aggregates (art. 2424; abridged art. 2435-bis).
    pub balance_sheet: Option<StatutoryBalanceSheet>,
    /// Income statement aggregates (art. 2425; groupings of art. 2435-bis).
    pub income_statement: Option<StatutoryIncomeStatement>,
}

/// A fixed asset shown net of accumulated amortisation, depreciation and write-downs.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct NetFixedAsset {
    /// Net carrying amount, in currency units. Checked against `gross − accumulated` when all
    /// three are given.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub total: Option<Decimal>,
    /// Gross amount (historical cost and revaluations), in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub gross: Option<Decimal>,
    /// Accumulated amortisation or depreciation and write-downs, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub accumulated: Option<Decimal>,
}

/// Generates a node of an aggregate with its part due beyond the next financial year: the
/// shared type, and the two separate lines (assets D, liabilities E) whose total is taken as
/// zero when they are presented within another aggregate, each with the description of its own
/// total (SPEC-0014 decision P18), and implements [`Maturing`] for it with [`maturing!`].
macro_rules! with_maturity {
    ($(#[$doc:meta])* $name:ident, $(#[$total:meta])*; $(#[$beyond:meta])*) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
        #[serde(default, deny_unknown_fields)]
        pub struct $name {
            $(#[$total])*
            #[schemars(extend("x-fairmark-unit" = "amount"))]
            pub total: Option<Decimal>,
            /// Of which due beyond the next financial year (non-current), in currency units.
            /// Not needed when the total is zero: its parts within and beyond one year are
            /// then zero (R43).
            $(#[$beyond])*
            #[schemars(extend("x-fairmark-unit" = "amount"))]
            pub beyond_one_year: Option<Decimal>,
        }

        maturing!($name);
    };
}

/// A node with a total and its part due beyond the next financial year, read alike whatever
/// its type.
pub(crate) trait Maturing {
    /// The total and the part beyond one year.
    fn maturity(&self) -> WithMaturity;
}

/// Implements `Maturing` for a node type with its own fields `total` and `beyond_one_year`: the
/// one implementation of the four node types and of the three types of [`with_maturity!`].
macro_rules! maturing {
    ($($name:ident),+) => {$(
        impl Maturing for $name {
            fn maturity(&self) -> WithMaturity {
                WithMaturity {
                    total: self.total,
                    beyond_one_year: self.beyond_one_year,
                }
            }
        }
    )+};
}

maturing!(Provisions, Receivables, Payables);

impl Maturing for ShareholderLoansPart {
    /// The part's amount as its total, with its own part beyond one year (R43 item 3).
    fn maturity(&self) -> WithMaturity {
        WithMaturity {
            total: Some(self.amount),
            beyond_one_year: self.beyond_one_year,
        }
    }
}

/// An aggregate with "of which" parts, receivables C.II or payables D, whose parts are read alike
/// (R48, amendment K): one rule for every part, the trade parts, financial debt and shareholder
/// loans.
pub(crate) trait OfWhich {
    /// The aggregate as given.
    fn aggregate(&self) -> Option<Decimal>;

    /// R48: the aggregate is given as zero and the "of which" part `part` is not given. The part
    /// is then zero: the parts are zero or more (R3) and together at most their aggregate (R7),
    /// so zero is its only value.
    fn zero_without<T>(&self, part: Option<T>) -> bool {
        part.is_none() && self.aggregate().is_some_and(|t| t.is_zero())
    }

    /// An "of which" amount (a trade part) as read: as given; zero when R48 applies; otherwise
    /// not given. The checks of R7 read the input as given instead (R49).
    fn of_which_amount(&self, part: Option<Decimal>) -> Option<Decimal> {
        if self.zero_without(part) {
            Some(Decimal::ZERO)
        } else {
            part
        }
    }

    /// An "of which" node with its split (financial debt, shareholder loans) as read: as given;
    /// an amount of zero without its split when R48 applies, whose parts R43 then reads as zero;
    /// otherwise not given.
    fn of_which(&self, node: Option<&TotalOrParts<WithMaturity>>) -> Option<WithMaturity> {
        if self.zero_without(node) {
            return Some(WithMaturity {
                total: Some(Decimal::ZERO),
                beyond_one_year: None,
            });
        }
        node.map(|n| WithMaturity::clone(n))
    }
}

impl OfWhich for Payables {
    fn aggregate(&self) -> Option<Decimal> {
        self.total
    }
}

impl OfWhich for Receivables {
    fn aggregate(&self) -> Option<Decimal> {
        self.total
    }
}

impl WithMaturity {
    /// R43 (amendment J): the amount is given and zero by value, and its part beyond one year
    /// is not given. Its parts within and beyond one year are then zero: a part is zero or
    /// more (R3) and at most its amount (R7), so zero is its only value.
    pub(crate) fn zero_without_split(&self) -> bool {
        self.beyond_one_year.is_none() && self.total.is_some_and(|t| t.is_zero())
    }
}

with_maturity!(
    /// An aggregate with its part due beyond the next financial year.
    WithMaturity,
    /// The aggregate, in currency units.
    ;
);
with_maturity!(
    /// Assets D, prepayments and accrued income, with the part beyond one year.
    PrepaymentsAndAccruedIncome,
    /// Assets D, in currency units. With the node `prepayments_and_accrued_income` not given
    /// while assets D are presented within receivables C.II
    /// (`receivables/prepayments_and_accrued_income`, art. 2435-bis): taken as zero, no separate
    /// line D, stated in the conventions (M2, R51). With the node given, its total not given is
    /// missing, never taken as zero (R51 item 1).
    ;
    /// Read without the total, for the non-current amounts (R55).
);
with_maturity!(
    /// Liabilities E, accruals and deferred income, with the part beyond one year.
    AccrualsAndDeferredIncome,
    /// Liabilities E, in currency units. With the node `accruals_and_deferred_income` not given
    /// while liabilities E are presented within payables D
    /// (`payables/accruals_and_deferred_income`, art. 2435-bis): taken as zero, no separate line
    /// E, stated in the conventions (M2, R51). With the node given, its total not given is
    /// missing, never taken as zero (R51 item 1).
    ;
    /// Read without the total, for the non-current amounts (R55).
);

/// Receivables (C.II) with their "of which" parts.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Receivables {
    /// Receivables C.II, in currency units, including the parts below.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub total: Option<Decimal>,
    /// Of which due beyond the next financial year, in currency units; needed for the current
    /// and non-current block, except when the total is zero: its parts within and beyond one
    /// year are then zero (R43).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub beyond_one_year: Option<Decimal>,
    /// Of which trade receivables, in currency units; needed for `trade_working_capital`, except
    /// when the total is zero: it is then zero (R48).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub trade: Option<Decimal>,
    /// Of which subscribed capital unpaid (item A presented within C.II, art. 2435-bis), in
    /// currency units; deducted from equity. Not given: none within C.II (D2), taken as zero and
    /// stated in the conventions (R51); given, zero included, it enters the checks.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub subscribed_capital_unpaid: Option<Decimal>,
    /// Of which prepayments and accrued income (assets D presented within C.II,
    /// art. 2435-bis), in currency units; when given without a separate line D, that line is
    /// zero. Not given: none within C.II (D2), taken as zero and stated in the conventions
    /// (R51); given, zero included, it enters the checks.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub prepayments_and_accrued_income: Option<Decimal>,
}

/// Equity, liabilities A, as a total or by its Roman numerals.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Equity {
    /// Total equity A, in currency units, signed (negative for a deficit).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub total: Option<Decimal>,
    /// A.I share capital, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub share_capital: Option<Decimal>,
    /// A.II share premium reserve, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub share_premium: Option<Decimal>,
    /// A.III revaluation reserves, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub revaluation_reserves: Option<Decimal>,
    /// A.IV legal reserve, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub legal_reserve: Option<Decimal>,
    /// A.V statutory reserves, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub statutory_reserves: Option<Decimal>,
    /// A.VI other reserves, including the rounding reserve of statements in euro units, in
    /// currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub other_reserves: Option<Decimal>,
    /// A.VII cash flow hedge reserve, in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub cash_flow_hedge_reserve: Option<Decimal>,
    /// A.VIII retained earnings (losses carried forward), in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub retained_earnings: Option<Decimal>,
    /// A.IX profit (loss) for the year, in currency units, signed; checked against item 21.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub profit_or_loss_for_the_year: Option<Decimal>,
    /// A.X negative reserve for own shares held, in currency units, zero or negative.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub negative_reserve_for_own_shares: Option<Decimal>,
}

/// Provisions for risks and charges, liabilities B.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Provisions {
    /// Provisions B, in currency units, including the derivative part.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub total: Option<Decimal>,
    /// Of which due beyond the next financial year, in currency units. Not given: all
    /// non-current, reported; when the total is zero, both parts are zero, reported (R43). Read
    /// without the total, for the non-current amounts (R55).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub beyond_one_year: Option<Decimal>,
    /// Of which derivative liabilities (B.3), in currency units; needs the treatment
    /// `derivative_liabilities` when not zero. Not given: none within B (D2, D3), taken as zero
    /// and stated in the conventions (R51); given, zero included, it enters the checks. The only
    /// "of which" part named with the prefix `of_which_`: its bare name would read as a separate
    /// item of the balance sheet (R60 item 3).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub of_which_derivative_liabilities: Option<Decimal>,
}

/// Payables, liabilities D, with their "of which" parts.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Payables {
    /// Payables D, in currency units, including the parts below.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub total: Option<Decimal>,
    /// Of which due beyond the next financial year, in currency units; needed for the current
    /// and non-current block, except when the total is zero: its parts within and beyond one
    /// year are then zero (R43).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub beyond_one_year: Option<Decimal>,
    /// Of which financial debt (bonds, banks, other lenders: D.1, D.2, D.4, D.5), with its part
    /// beyond one year; needed for the net financial position (Decision 4), except when payables D
    /// are given as zero: it is then zero, with its parts (R48); the part beyond one year is not
    /// needed when the total is zero (R43). Or its total as one decimal (SPEC-0014 R24).
    pub financial_debt: Option<TotalOrParts<WithMaturity>>,
    /// Of which shareholder loans (D.3), with its part beyond one year; needed for the net
    /// financial position, except when payables D are given as zero: they are then zero, with their
    /// parts (R48); needs the treatment `shareholder_loans` when not zero; the part beyond one year
    /// is not needed when the total is zero (R43). Or its total as one decimal (SPEC-0014 R24).
    pub shareholder_loans: Option<TotalOrParts<WithMaturity>>,
    /// Of which trade payables, in currency units; needed for `trade_working_capital`, except
    /// when the total is zero: it is then zero (R48).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub trade: Option<Decimal>,
    /// Of which payables to subsidiaries (D.9), in currency units, zero or more; within the
    /// total when both are given. They stay in operating working capital unless an
    /// `intercompany_financing` adjustment with `counterparty` `subsidiaries` moves a part
    /// (R25). Not given: no default; only that adjustment's check against the line is not
    /// checked.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub to_subsidiaries: Option<Decimal>,
    /// Of which payables to associates (D.10), in currency units, zero or more; as
    /// `to_subsidiaries`, with `counterparty` `associates` (R25).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub to_associates: Option<Decimal>,
    /// Of which payables to parent companies (D.11), in currency units, zero or more; as
    /// `to_subsidiaries`, with `counterparty` `parents` (R25).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub to_parents: Option<Decimal>,
    /// Of which payables to companies under the control of the parents (D.11-bis), in
    /// currency units, zero or more; as `to_subsidiaries`, with `counterparty`
    /// `sister_companies` (R25). The numbering D.9 to D.11-bis follows art. 2424 as amended by
    /// D.Lgs. 139/2015, to verify against the published text; no number depends on it.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub to_sister_companies: Option<Decimal>,
    /// Of which accruals and deferred income (liabilities E presented within D,
    /// art. 2435-bis), in currency units; when given without a separate line E, that line is
    /// zero. Not given: none within D (D2), taken as zero and stated in the conventions (R51);
    /// given, zero included, it enters the checks.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub accruals_and_deferred_income: Option<Decimal>,
}

/// Balance sheet aggregates of art. 2424 (Appendix A.1). Each is optional; a node accepts a
/// total, its components or both.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct StatutoryBalanceSheet {
    /// Assets A, subscribed capital unpaid, in currency units; deducted from equity. Not given:
    /// taken as zero (D1) and stated in the conventions (R51); give it, zero included, to have
    /// total assets checked.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub subscribed_capital_unpaid: Option<Decimal>,
    /// B.I intangible assets, net, or gross and accumulated amortisation; or the net amount
    /// as one decimal (SPEC-0014 R24).
    pub intangible_assets: Option<TotalOrParts<NetFixedAsset>>,
    /// B.II tangible assets, net, or gross and accumulated depreciation; or the net amount as
    /// one decimal (SPEC-0014 R24).
    pub tangible_assets: Option<TotalOrParts<NetFixedAsset>>,
    /// B.III financial fixed assets, in currency units; needs the treatment
    /// `financial_fixed_assets` when not zero.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub financial_fixed_assets: Option<Decimal>,
    /// Total B, fixed assets, in currency units; checked against B.I + B.II + B.III.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub fixed_assets: Option<Decimal>,
    /// C.I inventories, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub inventories: Option<Decimal>,
    /// C.II receivables with their "of which" parts, or their total as one decimal (SPEC-0014 R24).
    pub receivables: Option<TotalOrParts<Receivables>>,
    /// C.III current financial assets (financial assets that are not fixed assets), in
    /// currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub current_financial_assets: Option<Decimal>,
    /// Of which hedging derivative assets presented within C.III (C.III.5), in currency units,
    /// zero or more and at most `current_financial_assets` (R36). The functional net financial
    /// position keeps them as their own current component, with the same total (D3); the ESMA
    /// view leaves them out of line C, as a reconciling item; a `non_operating_asset` part of
    /// C.III moves at most C.III less them. Not given: no default; the ESMA view takes none out
    /// of line C and says so.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub hedging_derivative_assets_within_current_financial_assets: Option<Decimal>,
    /// C.IV cash and cash equivalents, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub cash: Option<Decimal>,
    /// Total C, current assets, in currency units; checked against C.I + C.II + C.III + C.IV.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub current_assets: Option<Decimal>,
    /// Assets D, prepayments and accrued income, with the part beyond one year, or their total
    /// as one decimal (SPEC-0014 R24). Not needed when assets D are given within C.II.
    pub prepayments_and_accrued_income: Option<TotalOrParts<PrepaymentsAndAccruedIncome>>,
    /// Total assets, in currency units; checked against A + B + C + D.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub total_assets: Option<Decimal>,
    /// Liabilities A, equity, as a total or by its Roman numerals, or its total as one decimal
    /// (SPEC-0014 R24).
    pub equity: Option<TotalOrParts<Equity>>,
    /// Liabilities B, provisions for risks and charges, or their total as one decimal (SPEC-0014
    /// R24).
    pub provisions: Option<TotalOrParts<Provisions>>,
    /// Liabilities C, employee severance indemnity (TFR), with the part beyond one year, or its
    /// total as one decimal (SPEC-0014 R24). The part beyond one year not given: all non-current,
    /// reported; with a total of zero, both parts zero, reported (R43); given without the total,
    /// read for the non-current amounts (R55).
    pub employee_severance_indemnity: Option<TotalOrParts<WithMaturity>>,
    /// Liabilities D, payables, with their "of which" parts, or their total as one decimal
    /// (SPEC-0014 R24).
    pub payables: Option<TotalOrParts<Payables>>,
    /// Liabilities E, accruals and deferred income, with the part beyond one year, or their
    /// total as one decimal (SPEC-0014 R24). Not needed when liabilities E are given within D.
    pub accruals_and_deferred_income: Option<TotalOrParts<AccrualsAndDeferredIncome>>,
    /// Total liabilities and equity, in currency units; checked against A + B + C + D + E and
    /// against total assets.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub total_liabilities_and_equity: Option<Decimal>,
}

/// B10 depreciation, amortisation and write-downs.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct DepreciationAndWriteDowns {
    /// B10 total, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub total: Option<Decimal>,
    /// B10 a to c as one amount, as grouped by the abridged layout (art. 2435-bis), in
    /// currency units. With its B10 a, b part and without `write_downs_of_fixed_assets`,
    /// B10 c is the difference (D1-IS). With neither part, it is all in depreciation and
    /// amortisation under the treatment `operating`, and read as depreciation and
    /// amortisation with B10 c none under `investing`, reported (R17).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub value_adjustments_of_fixed_assets: Option<Decimal>,
    /// B10 a and b, amortisation of intangible and depreciation of tangible assets, in
    /// currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub depreciation_and_amortisation: Option<Decimal>,
    /// B10 c, other write-downs of fixed assets, in currency units; with depreciation and
    /// amortisation below EBITDA by default, or in the investing result with
    /// `treatments.write_downs_of_fixed_assets: investing` (R17, P1).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub write_downs_of_fixed_assets: Option<Decimal>,
    /// B10 d, write-downs of current receivables and cash, in currency units; in the other
    /// charges below EBITDA by default, or in the investing result with
    /// `treatments.write_downs_of_receivables: investing` (R17, E3).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub write_downs_of_receivables: Option<Decimal>,
}

/// Income statement aggregates of art. 2425 by nature (Appendix A.2). Each is optional.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct StatutoryIncomeStatement {
    /// Total A, value of production, in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub value_of_production: Option<Decimal>,
    /// A1 revenue from sales and services, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub revenue: Option<Decimal>,
    /// A2 and A3 changes in inventories of work in progress, semi-finished and finished
    /// products and in contract work in progress, in currency units, signed (positive for an
    /// increase).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub change_in_product_inventories: Option<Decimal>,
    /// A4 own work capitalised, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub own_work_capitalised: Option<Decimal>,
    /// A5 other revenue and income, in currency units. Default destination: the value of
    /// production, core (Decision 7), listed in `meta.defaults_applied`; investing and
    /// non-recurring parts move only by adjustment.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub other_revenue_and_income: Option<Decimal>,
    /// Total B, costs of production, in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub costs_of_production: Option<Decimal>,
    /// B6 raw materials, consumables and goods purchased, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub purchases: Option<Decimal>,
    /// B7 services, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub services: Option<Decimal>,
    /// B8 use of third-party assets, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub use_of_third_party_assets: Option<Decimal>,
    /// B9 personnel costs, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub personnel_costs: Option<Decimal>,
    /// B10 depreciation, amortisation and write-downs, by part, or the B10 total as one
    /// decimal (SPEC-0014 R24).
    pub depreciation_and_write_downs: Option<TotalOrParts<DepreciationAndWriteDowns>>,
    /// B11 change in inventories of raw materials, consumables and goods, in currency units,
    /// signed (positive for a decrease, a cost).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub change_in_raw_material_inventories: Option<Decimal>,
    /// B12 provisions for risks, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub provisions_for_risks: Option<Decimal>,
    /// B13 other provisions, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub other_provisions: Option<Decimal>,
    /// B14 other operating expenses, in currency units. Default destination: external costs,
    /// core (Decision 7, E1), listed in `meta.defaults_applied`; investing and non-recurring
    /// parts move only by adjustment.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub other_operating_expenses: Option<Decimal>,
    /// A − B, difference between value and costs of production, in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub difference_between_value_and_costs_of_production: Option<Decimal>,
    /// Total C, financial income and charges, in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub financial_income_and_charges: Option<Decimal>,
    /// C15 income from equity investments, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub income_from_equity_investments: Option<Decimal>,
    /// C16 other financial income, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub other_financial_income: Option<Decimal>,
    /// C17 interest and other financial charges, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub interest_and_other_financial_charges: Option<Decimal>,
    /// C17-bis exchange gains and losses, in currency units, signed (positive for a net gain).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub exchange_gains_and_losses: Option<Decimal>,
    /// Of which exchange gains within C17-bis, in currency units, zero or more; C17-bis =
    /// `exchange_gains` − `exchange_losses`, checked when all three are given (R35). With two of
    /// the three given the third is derived and stated; one part alone is not used. Not given:
    /// no default. With both parts known, a `non_recurring` part of C17-bis is checked against
    /// them, so a one-off loss inside a net gain can be moved.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub exchange_gains: Option<Decimal>,
    /// Of which exchange losses within C17-bis, in currency units, zero or more (a loss is
    /// given without sign); as `exchange_gains` (R35).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub exchange_losses: Option<Decimal>,
    /// Total D, value adjustments of financial assets, in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub value_adjustments_of_financial_assets: Option<Decimal>,
    /// D18 revaluations of financial assets, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub revaluations_of_financial_assets: Option<Decimal>,
    /// D19 write-downs of financial assets, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub write_downs_of_financial_assets: Option<Decimal>,
    /// Profit (loss) before tax, A − B ± C ± D, in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub profit_before_tax: Option<Decimal>,
    /// Item 20, income taxes for the year, current, deferred and prepaid, in currency units,
    /// signed (positive for a tax charge).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub income_taxes: Option<Decimal>,
    /// Item 21, profit (loss) for the year, in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub profit_or_loss_for_the_year: Option<Decimal>,
}

/// A year in the reclassified form: totals already reorganised (Appendix B, R5).
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Reclassified {
    /// Reclassified balance sheet totals (Appendix B.1).
    pub balance_sheet: Option<ReclassifiedBalanceSheet>,
    /// Reclassified income statement totals (Appendix B.2).
    pub income_statement: Option<ReclassifiedIncomeStatement>,
}

/// Operating working capital, as a total or by its components.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct OperatingWorkingCapital {
    /// Operating working capital, in currency units, signed; checked against its components.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub total: Option<Decimal>,
    /// Trade receivables, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub trade_receivables: Option<Decimal>,
    /// Inventories, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub inventories: Option<Decimal>,
    /// Other operating assets (other receivables, prepayments, operating cash), in currency
    /// units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub other_operating_assets: Option<Decimal>,
    /// Trade payables, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub trade_payables: Option<Decimal>,
    /// Other operating liabilities (other payables, accruals), in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub other_operating_liabilities: Option<Decimal>,
}

/// The net financial position of a reclassified balance sheet: a total, the SPEC-0007 object,
/// or both, and optionally its current and non-current parts.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ReclassifiedNetFinancialPosition {
    /// Net financial position, in currency units, signed, positive for net debt.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub total: Option<Decimal>,
    /// The net financial position with its composition (SPEC-0007 R6): gross debt − cash +
    /// signed other items.
    pub position: Option<NetFinancialPosition>,
    /// Part due within the next financial year, in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub current: Option<Decimal>,
    /// Part due beyond the next financial year, in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub non_current: Option<Decimal>,
}

/// Reclassified balance sheet totals, the output fields of Appendix B.1 (R5). Each is
/// optional; every total its formula allows is derived from what is given and checked against
/// a total given.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ReclassifiedBalanceSheet {
    /// Operating fixed assets, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub operating_fixed_assets: Option<Decimal>,
    /// Operating working capital, as a total or by its components, or its total as one decimal
    /// (SPEC-0014 R24).
    pub operating_working_capital: Option<TotalOrParts<OperatingWorkingCapital>>,
    /// Operating provisions (provisions and employee severance indemnity treated as
    /// operating), in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub operating_provisions: Option<Decimal>,
    /// Invested capital, operating fixed assets + operating working capital − operating
    /// provisions, in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub invested_capital: Option<Decimal>,
    /// Non-operating assets, each a label and a carrying amount in currency units (zero or
    /// more). An empty list states that there are none.
    pub non_operating_assets: Option<Vec<Line>>,
    /// Total funds invested, invested capital + Σ non-operating assets, in currency units,
    /// signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub total_funds_invested: Option<Decimal>,
    /// Equity, in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub equity: Option<Decimal>,
    /// Quasi-equity items (for example subordinated shareholder loans), each a label and an
    /// amount in currency units. An empty list states that there are none.
    pub quasi_equity_items: Option<Vec<Line>>,
    /// Net financial position, as a total, the SPEC-0007 object, or both, or its total as one
    /// decimal (SPEC-0014 R24).
    pub net_financial_position: Option<TotalOrParts<ReclassifiedNetFinancialPosition>>,
    /// Debt-like items, each a label, an amount in currency units and its measurement basis
    /// (the `dcf.fcff` bridge type). An empty list states that there are none.
    pub debt_like_items: Option<Vec<BridgeClaim>>,
    /// Total sources, equity + Σ quasi-equity items + net financial position + Σ debt-like
    /// items, in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub total_sources: Option<Decimal>,
    /// Current and non-current amounts, with the field names of the result's block (SPEC-0014 R26).
    /// Optional: each output of the block is computed from the amounts given, and listed in
    /// `diagnostics.not_computed` when one it needs is missing.
    pub current_non_current: Option<ReclassifiedCurrentNonCurrent>,
}

/// Current and non-current amounts of a reclassified year, as the result gives them for a
/// statutory year (SPEC-0014 R26; SPEC-0005 R15).
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ReclassifiedCurrentNonCurrent {
    /// Non-current assets, in currency units, zero or more.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub fixed_assets: Option<Decimal>,
    /// Current assets, in currency units, zero or more.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub current_assets: Option<Decimal>,
    /// Inventories, in currency units, zero or more; when not given, those of the operating
    /// working capital, and checked against them when both are given.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub inventories: Option<Decimal>,
    /// Cash, in currency units, zero or more.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub cash: Option<Decimal>,
    /// Total assets, non-current + current assets, in currency units, zero or more; derived from
    /// them when not given and checked against them when given.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub total_assets: Option<Decimal>,
    /// Liabilities due within one year, in currency units, zero or more.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub current_liabilities: Option<Decimal>,
    /// Liabilities due beyond one year, in currency units, zero or more.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub non_current_liabilities: Option<Decimal>,
}

with_total!(
    NetFixedAsset,
    WithMaturity,
    PrepaymentsAndAccruedIncome,
    AccrualsAndDeferredIncome,
    Receivables,
    Equity,
    Provisions,
    Payables,
    DepreciationAndWriteDowns,
    OperatingWorkingCapital,
    ReclassifiedNetFinancialPosition,
);

/// Reclassified income statement totals, the output fields of Appendix B.2 (R5). Each is
/// optional.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ReclassifiedIncomeStatement {
    /// Revenue (A1), in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub revenue: Option<Decimal>,
    /// Value of production (A, core), in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub value_of_production: Option<Decimal>,
    /// Purchases (B6), in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub purchases: Option<Decimal>,
    /// Materials consumed (B6 + B11), in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub materials_consumed: Option<Decimal>,
    /// External costs, B6 + B7 + B8 + B11 + B14 net of the parts moved by adjustments (B8 also
    /// net of lease payments), in currency units, signed (E1 of 2026-11-09).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub external_costs: Option<Decimal>,
    /// Value added, value of production − external costs, in currency units, signed; derived
    /// from them when not given and checked against them when given.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub value_added: Option<Decimal>,
    /// Personnel costs (B9), in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub personnel_costs: Option<Decimal>,
    /// EBITDA (MOL), value added − personnel costs, in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub ebitda: Option<Decimal>,
    /// Depreciation and amortisation: B10 a, b, plus B10 c when it is operating (P1) and lease
    /// depreciation, in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub depreciation_and_amortisation: Option<Decimal>,
    /// Other charges below EBITDA, B12 + B13 (+ B10 d when it is treated as operating) net of
    /// moved parts, in currency units, zero or more (E2 of 2026-11-09).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub other_charges_below_ebitda: Option<Decimal>,
    /// Income from operating investments, C15 of financial fixed assets treated as operating,
    /// in currency units, zero or more (P2); needed to derive operating profit.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub income_from_operating_investments: Option<Decimal>,
    /// Operating profit (reddito operativo, MON), EBITDA − depreciation and amortisation −
    /// other charges below EBITDA + income from operating investments, in currency units,
    /// signed; derived when not given and checked when given.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub operating_profit: Option<Decimal>,
    /// Investing result (accessory area), in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub investing_result: Option<Decimal>,
    /// Profit before financing and income taxes, operating profit + investing result, in
    /// currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub profit_before_financing_and_taxes: Option<Decimal>,
    /// Non-recurring result, in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub non_recurring_result: Option<Decimal>,
    /// Financing result: C17-bis − C17, less lease interest and the interest cost of a debt-like
    /// employee severance indemnity when the statement was restated for them (Appendix B.2), as
    /// reclassified, in currency units, signed (negative for a net charge).
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub financing_result: Option<Decimal>,
    /// Interest and other financial charges (C17), in currency units.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub interest_and_other_financial_charges: Option<Decimal>,
    /// Profit before tax, in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub profit_before_tax: Option<Decimal>,
    /// Income taxes (item 20), in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub income_taxes: Option<Decimal>,
    /// Net income (item 21), in currency units, signed.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub net_income: Option<Decimal>,
}

/// Destination of financial fixed assets (B.III), Decision 10.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FinancialFixedAssetsDestination {
    /// Strategic holdings used by the business: operating fixed assets.
    Operating,
    /// Surplus holdings: non-operating assets, outside invested capital, for the bridge.
    NonOperating,
    /// Financial investments: an other financial asset of the net financial position.
    FinancialAsset,
}

/// Destination of shareholder loans (D.3), Decision 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShareholderLoansDestination {
    /// Gross debt of the net financial position.
    FinancialDebt,
    /// Quasi-equity, among the sources next to equity.
    QuasiEquity,
}

/// Destination of the derivative liabilities within provisions B, Decision 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DerivativeLiabilitiesDestination {
    /// An other financial liability of the net financial position.
    FinancialLiability,
    /// Operating provisions, with the other provisions B.
    OperatingProvision,
}

/// Where write-downs of receivables (B10 d) go (R17, Decision 17 as amended by E3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WriteDownsOfReceivables {
    /// Investing (extra-characteristic) result, below operating profit.
    Investing,
    /// Operating profit, below EBITDA, in the other charges below EBITDA (IFRS 18 practice
    /// for trade receivables). The default (E3 of 2026-11-09).
    Operating,
}

/// Where write-downs of tangible and intangible fixed assets (B10 c) go (R17, P1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WriteDownsOfFixedAssets {
    /// Investing (extra-characteristic) result, below operating profit.
    Investing,
    /// Operating profit, below EBITDA, with depreciation and amortisation (IFRS 18; OIC 12
    /// paragraph 75). The default (P1 of 2026-11-09).
    Operating,
}

/// Treatments stated once for the call (R8, R9, R17). A treatment not given is omitted from
/// the canonical input, so the default of the object holds no `null` (SPEC-0014 R27).
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Treatments {
    /// Financial fixed assets (B.III): `operating`, `non_operating` or `financial_asset`.
    /// Needed when B.III is given and not zero. Default: none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub financial_fixed_assets: Option<FinancialFixedAssetsDestination>,
    /// Shareholder loans (D.3): `financial_debt` or `quasi_equity`. Needed when the loans are
    /// given and not zero. Default: none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shareholder_loans: Option<ShareholderLoansDestination>,
    /// Derivative liabilities within provisions B: `financial_liability` or
    /// `operating_provision`. Needed when the derivative part is given and not zero.
    /// Default: none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub derivative_liabilities: Option<DerivativeLiabilitiesDestination>,
    /// Write-downs of receivables (B10 d): `operating` (other charges below EBITDA) or
    /// `investing`. Default: `operating`, filled in and reported in `meta.defaults_applied`
    /// only when a statutory year gives an income statement (E3, A4, SPEC-0014 R27).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(extend("default" = "operating"))]
    pub write_downs_of_receivables: Option<WriteDownsOfReceivables>,
    /// Write-downs of fixed assets (B10 c): `operating` (with depreciation and amortisation) or
    /// `investing`. Default: `operating`, filled in and reported in `meta.defaults_applied`
    /// only when a statutory year gives an income statement (P1, A4, SPEC-0014 R27).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(extend("default" = "operating"))]
    pub write_downs_of_fixed_assets: Option<WriteDownsOfFixedAssets>,
}

/// One part of a split of financial fixed assets for one year.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FinancialFixedAssetsPart {
    /// Destination of this part.
    pub destination: FinancialFixedAssetsDestination,
    /// Amount of this part, in currency units, zero or more. The parts sum to B.III.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub amount: Decimal,
    /// What the part is, for example "Shares in a listed company"; not blank. Used as the
    /// label of the non-operating asset or of the item of the net financial position.
    pub label: String,
}

/// One part of a split of shareholder loans for one year.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShareholderLoansPart {
    /// Destination of this part.
    pub destination: ShareholderLoansDestination,
    /// Amount of this part, in currency units, zero or more. The parts sum to the loans.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub amount: Decimal,
    /// What the part is, for example "Subordinated loan"; not blank.
    pub label: String,
    /// For a `financial_debt` part: of which due beyond the next financial year, in currency
    /// units; needed for the current and non-current parts of the net financial position,
    /// except when `amount` is zero: both parts are then zero (R43).
    #[serde(default)]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub beyond_one_year: Option<Decimal>,
}

/// Describes the tag `kind` of each variant of [`Adjustment`], which `schemars` writes as a bare
/// constant: what the value selects, from the variant's own description.
fn describe_adjustment_kind(schema: &mut schemars::Schema) {
    let Some(variants) = schema.get_mut("oneOf").and_then(|v| v.as_array_mut()) else {
        return;
    };
    for variant in variants {
        let what = variant
            .get("description")
            .and_then(serde_json::Value::as_str)
            .map(|d| {
                let d = d.split_whitespace().collect::<Vec<_>>().join(" ");
                d.trim_end_matches('.').to_owned()
            })
            .unwrap_or_default();
        let Some(kind) = variant.pointer_mut("/properties/kind") else {
            continue;
        };
        let Some(value) = kind.get("const").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let text = format!(
            "The kind of adjustment, required: `{value}` selects this adjustment ({what}) and the \
             fields it takes."
        );
        if let Some(object) = kind.as_object_mut() {
            object.insert("description".to_owned(), serde_json::Value::String(text));
        }
    }
}

/// Another treatment of financial fixed assets for one year: one destination, or a split.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FinancialFixedAssetsOverride {
    /// One destination for the whole of B.III this year.
    Destination(FinancialFixedAssetsDestination),
    /// Parts with their destinations, summing to B.III of the year.
    Split(
        /// The parts of B.III of the year, each an amount in currency units with its
        /// destination; their amounts sum to B.III of the year.
        Vec<FinancialFixedAssetsPart>,
    ),
}

/// Another treatment of shareholder loans for one year: one destination, or a split.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShareholderLoansOverride {
    /// One destination for the whole of the loans this year.
    Destination(ShareholderLoansDestination),
    /// Parts with their destinations, summing to the loans of the year.
    Split(
        /// The parts of the shareholder loans (D.3) of the year, each an amount in currency
        /// units with its destination; their amounts sum to the loans of the year.
        Vec<ShareholderLoansPart>,
    ),
}

/// Per-year overrides (R9): only financial fixed assets and shareholder loans.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct TreatmentOverrides {
    /// Financial fixed assets (B.III) of this year: `{"destination": ...}` or
    /// `{"split": [...]}`.
    pub financial_fixed_assets: Option<FinancialFixedAssetsOverride>,
    /// Shareholder loans of this year: `{"destination": ...}` or `{"split": [...]}`.
    pub shareholder_loans: Option<ShareholderLoansOverride>,
}

/// Maturity of a financial receivable, of tax instalments or of an intercompany financing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Maturity {
    /// Due within the next financial year (current).
    WithinOneYear,
    /// Due beyond the next financial year (non-current).
    BeyondOneYear,
}

impl Maturity {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::WithinOneYear => "within_one_year",
            Self::BeyondOneYear => "beyond_one_year",
        }
    }
}

/// Source of a `non_operating_asset` adjustment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NonOperatingSource {
    /// B.I.
    IntangibleAssets,
    /// B.II.
    TangibleAssets,
    /// C.II.
    Receivables,
    /// C.III.
    CurrentFinancialAssets,
}

/// The group companies an `intercompany_financing` adjustment names: the line of payables D it
/// takes its amount from (R25, R26).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Counterparty {
    /// Subsidiaries, D.9 (`payables.to_subsidiaries`).
    Subsidiaries,
    /// Associates, D.10 (`payables.to_associates`).
    Associates,
    /// Parent companies, D.11 (`payables.to_parents`).
    Parents,
    /// Companies under the control of the parents, D.11-bis (`payables.to_sister_companies`).
    SisterCompanies,
}

impl Counterparty {
    /// The field of the line within `payables`.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Subsidiaries => "to_subsidiaries",
            Self::Associates => "to_associates",
            Self::Parents => "to_parents",
            Self::SisterCompanies => "to_sister_companies",
        }
    }

    /// The line of art. 2424 (numbering to verify against the published text, R25).
    pub(crate) fn reference(self) -> &'static str {
        match self {
            Self::Subsidiaries => "D.9",
            Self::Associates => "D.10",
            Self::Parents => "D.11",
            Self::SisterCompanies => "D.11-bis",
        }
    }

    /// The amount of the line, when given.
    pub(crate) fn line(self, payables: &Payables) -> Option<Decimal> {
        match self {
            Self::Subsidiaries => payables.to_subsidiaries,
            Self::Associates => payables.to_associates,
            Self::Parents => payables.to_parents,
            Self::SisterCompanies => payables.to_sister_companies,
        }
    }

    /// Every counterparty, in the order of art. 2424.
    pub(crate) const ALL: [Counterparty; 4] = [
        Self::Subsidiaries,
        Self::Associates,
        Self::Parents,
        Self::SisterCompanies,
    ];
}

/// Source of a `debt_like_provision` adjustment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProvisionSource {
    /// Provisions B treated as operating.
    Provisions,
    /// Employee severance indemnity C.
    EmployeeSeveranceIndemnity,
}

/// Source of an `investing` adjustment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum InvestingSource {
    /// A5.
    OtherRevenueAndIncome,
    /// B14.
    OtherOperatingExpenses,
}

/// Source of a `non_recurring` adjustment: an income statement aggregate of Appendix A.2 that
/// accepts it. D18 and D19 are fixed in the investing result and cannot be moved (R17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NonRecurringSource {
    /// A1.
    Revenue,
    /// A5.
    OtherRevenueAndIncome,
    /// B6.
    Purchases,
    /// B7.
    Services,
    /// B8.
    UseOfThirdPartyAssets,
    /// B9.
    PersonnelCosts,
    /// B10 a, b.
    DepreciationAndAmortisation,
    /// B10 c.
    WriteDownsOfFixedAssets,
    /// B10 d.
    WriteDownsOfReceivables,
    /// B12.
    ProvisionsForRisks,
    /// B13.
    OtherProvisions,
    /// B14.
    OtherOperatingExpenses,
    /// C15.
    IncomeFromEquityInvestments,
    /// C16.
    OtherFinancialIncome,
    /// C17.
    InterestAndOtherFinancialCharges,
    /// C17-bis.
    ExchangeGainsAndLosses,
}

/// Generates the flat entry of one adjustment kind for one year (SPEC-0014 R22): `date`, `label`,
/// `reason`, the fields of the kind, then, for a kind that moves one amount, `amount`, marked
/// as an amount (SPEC-0014 R29). The lease lists its seven amounts among its fields.
macro_rules! adjustment {
    ($(#[$doc:meta])* $name:ident, amount, { $($fields:tt)* }) => {
        adjustment!($(#[$doc])* $name, amount(
            /// The amount moved for the year, in currency units, zero or more.
        ), { $($fields)* });
    };
    ($(#[$doc:meta])* $name:ident, amount($(#[$adoc:meta])*), { $($fields:tt)* }) => {
        adjustment!(@entry $(#[$doc])* $name, {
            $($fields)*
            $(#[$adoc])*
            #[schemars(extend("x-fairmark-unit" = "amount"))]
            amount: Decimal,
        });
    };
    ($(#[$doc:meta])* $name:ident, { $($fields:tt)* }) => {
        adjustment!(@entry $(#[$doc])* $name, { $($fields)* });
    };
    (@entry $(#[$doc:meta])* $name:ident, { $($(#[$fdoc:meta])* $field:ident: $ty:ty,)* }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            /// Balance sheet date of the year the entry applies to, ISO 8601 `YYYY-MM-DD`: one of
            /// the dates of `years` (SPEC-0014 R22). Omitted only when the call has a single year
            /// without a date.
            #[serde(default)]
            pub date: Option<Date>,
            /// What the adjustment is, for example "Idle warehouse"; not blank. Repeated in the
            /// entry of each year; with `kind` and `date`, it identifies the entry.
            pub label: String,
            /// Why it is made; not blank (R10). Repeated in the entry of each year.
            pub reason: String,
            $($(#[$fdoc])* pub $field: $ty,)*
        }
    };
}

adjustment!(
    /// Moves a labelled part of B.I, B.II, C.II or C.III to the non-operating assets.
    NonOperatingAssetAdjustment, amount, {
        /// Source aggregate: `intangible_assets`, `tangible_assets`, `receivables` or
        /// `current_financial_assets`.
        aggregate: NonOperatingSource,
    }
);
adjustment!(
    /// Moves a labelled part of C.II to the net financial position as a financial asset.
    FinancialReceivableAdjustment, amount, {
        /// `within_one_year` or `beyond_one_year`, for the parts of the net financial position.
        maturity: Maturity,
    }
);
adjustment!(
    /// Moves operating cash out of the net financial position into operating working capital
    /// (Decision 11).
    OperatingCashAdjustment,
    amount,
    {}
);
adjustment!(
    /// Moves accrued interest out of E into the net financial position (current).
    AccruedInterestAdjustment,
    amount,
    {}
);
adjustment!(
    /// Moves tax payables settled by instalments out of payables D into debt-like items.
    TaxInstalmentsAdjustment, amount, {
        /// `within_one_year` or `beyond_one_year`, reported with the item.
        maturity: Maturity,
    }
);
adjustment!(
    /// Moves trade payables with extended terms out of payables D into the net financial
    /// position (non-current).
    NonCurrentTradePayablesAdjustment,
    amount,
    {}
);
adjustment!(
    /// Moves a provision B or the employee severance indemnity C into debt-like items.
    DebtLikeProvisionAdjustment, amount, {
        /// Source aggregate: `provisions` or `employee_severance_indemnity`.
        aggregate: ProvisionSource,
        /// Optional, only with `aggregate` `employee_severance_indemnity` (P2): the interest
        /// cost (revaluation) of the employee severance indemnity included in B9 for the year,
        /// in currency units, zero or more and at most what remains of B9. It leaves personnel
        /// costs and EBITDA and enters the financing result. Not given: nothing moves and a
        /// convention says so.
        #[serde(default)]
        #[schemars(extend("x-fairmark-unit" = "amount"))]
        interest_cost: Option<Decimal>,
    }
);
adjustment!(
    /// Moves dividends declared from equity to debt-like items (Decision 14).
    DividendsDeclaredAdjustment,
    amount,
    {}
);
adjustment!(
    /// Restates a lease by the financial method for one year (R21, Decision 9): asset,
    /// liability, equity effect, and the income statement lines; no deferred taxes.
    LeaseAdjustment, {
        /// Right-of-use asset added to operating fixed assets, in currency units.
        #[schemars(extend("x-fairmark-unit" = "amount"))]
        asset: Decimal,
        /// Lease liability added to the net financial position, in currency units.
        #[schemars(extend("x-fairmark-unit" = "amount"))]
        liability: Decimal,
        /// Of which due within the next financial year, in currency units.
        #[schemars(extend("x-fairmark-unit" = "amount"))]
        liability_current: Decimal,
        /// Prepayment (maxicanone) removed from prepayments, in currency units.
        #[schemars(extend("x-fairmark-unit" = "amount"))]
        prepayment: Decimal,
        /// Lease payments of the year removed from B8, in currency units.
        #[schemars(extend("x-fairmark-unit" = "amount"))]
        payments: Decimal,
        /// Depreciation of the right-of-use asset for the year, in currency units.
        #[schemars(extend("x-fairmark-unit" = "amount"))]
        depreciation: Decimal,
        /// Interest on the lease liability for the year, added to C17, in currency units.
        #[schemars(extend("x-fairmark-unit" = "amount"))]
        interest: Decimal,
    }
);
adjustment!(
    /// Moves a labelled part of A5 or B14 to the investing result (Decision 7).
    InvestingAdjustment, amount, {
        /// Source aggregate: `other_revenue_and_income` or `other_operating_expenses`.
        aggregate: InvestingSource,
        /// Label of the non-operating asset the income or expense relates to, if any;
        /// reported only.
        #[serde(default)]
        related_non_operating_asset: Option<String>,
    }
);
adjustment!(
    /// Moves a labelled part of an income statement aggregate to the non-recurring result
    /// (Decision 7; art. 2427 n. 13).
    NonRecurringAdjustment, amount(
        /// The amount moved for the year, in currency units: zero or more, except for C17-bis
        /// (`exchange_gains_and_losses`), whose part is signed (R28): positive for a part of
        /// the exchange gains, negative for a part of the exchange losses, checked against them
        /// when given (R35), otherwise zero or with the sign of what remains of C17-bis and at
        /// most its size.
    ), {
        /// Source aggregate of Appendix A.2; D18 and D19 are not accepted (R17).
        aggregate: NonRecurringSource,
    }
);
adjustment!(
    /// Moves the financial part of the payables to a group company (D.9 to D.11-bis) into the
    /// gross debt of the net financial position, with its maturity (R26).
    IntercompanyFinancingAdjustment, amount, {
        /// `subsidiaries`, `associates`, `parents` or `sister_companies`: the line of payables D
        /// (R25) the amount is part of; required.
        counterparty: Counterparty,
        /// `within_one_year` (current) or `beyond_one_year` (non-current), as for
        /// `financial_receivable`; required.
        maturity: Maturity,
    }
);

/// One labelled adjustment of Appendix C, tagged by `kind` (R10).
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schemars(transform = describe_adjustment_kind)]
pub enum Adjustment {
    /// B.I, B.II, C.II or C.III to non-operating assets.
    NonOperatingAsset(NonOperatingAssetAdjustment),
    /// C.II to the net financial position (other financial asset).
    FinancialReceivable(FinancialReceivableAdjustment),
    /// Cash of the net financial position to operating working capital.
    OperatingCash(OperatingCashAdjustment),
    /// E to the net financial position (other financial liability).
    AccruedInterest(AccruedInterestAdjustment),
    /// Payables D to debt-like items.
    TaxInstalments(TaxInstalmentsAdjustment),
    /// Payables D to the net financial position (other financial liability).
    NonCurrentTradePayables(NonCurrentTradePayablesAdjustment),
    /// Provisions B or C to debt-like items.
    DebtLikeProvision(DebtLikeProvisionAdjustment),
    /// Equity to debt-like items.
    DividendsDeclared(DividendsDeclaredAdjustment),
    /// Financial-method restatement of a lease.
    Lease(LeaseAdjustment),
    /// A5 or B14 to the investing result.
    Investing(InvestingAdjustment),
    /// An income statement aggregate to the non-recurring result.
    NonRecurring(NonRecurringAdjustment),
    /// Payables to a group company to the gross debt of the net financial position.
    IntercompanyFinancing(IntercompanyFinancingAdjustment),
}

/// The kind of an adjustment of Appendix C, as written in `kind` (R10, R59).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AdjustmentKind {
    /// B.I, B.II, C.II or C.III to non-operating assets.
    NonOperatingAsset,
    /// C.II to the net financial position (other financial asset).
    FinancialReceivable,
    /// Cash of the net financial position to operating working capital.
    OperatingCash,
    /// Liabilities E to the net financial position (other financial liability).
    AccruedInterest,
    /// Payables D to debt-like items.
    TaxInstalments,
    /// Payables D to the net financial position (other financial liability).
    NonCurrentTradePayables,
    /// Provisions B or C to debt-like items.
    DebtLikeProvision,
    /// Equity to debt-like items.
    DividendsDeclared,
    /// Financial-method restatement of a lease.
    Lease,
    /// A5 or B14 to the investing result.
    Investing,
    /// An income statement aggregate to the non-recurring result.
    NonRecurring,
    /// Payables to a group company to the gross debt of the net financial position.
    IntercompanyFinancing,
}

impl AdjustmentKind {
    /// Every kind, in the order of Appendix C.
    pub const ALL: [Self; 12] = [
        Self::NonOperatingAsset,
        Self::FinancialReceivable,
        Self::OperatingCash,
        Self::AccruedInterest,
        Self::TaxInstalments,
        Self::NonCurrentTradePayables,
        Self::DebtLikeProvision,
        Self::DividendsDeclared,
        Self::Lease,
        Self::Investing,
        Self::NonRecurring,
        Self::IntercompanyFinancing,
    ];

    /// The value of `kind`, as written in the input and the result.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::NonOperatingAsset => "non_operating_asset",
            Self::FinancialReceivable => "financial_receivable",
            Self::OperatingCash => "operating_cash",
            Self::AccruedInterest => "accrued_interest",
            Self::TaxInstalments => "tax_instalments",
            Self::NonCurrentTradePayables => "non_current_trade_payables",
            Self::DebtLikeProvision => "debt_like_provision",
            Self::DividendsDeclared => "dividends_declared",
            Self::Lease => "lease",
            Self::Investing => "investing",
            Self::NonRecurring => "non_recurring",
            Self::IntercompanyFinancing => "intercompany_financing",
        }
    }
}

/// Which amount of an adjustment an entry of `adjustments_applied` moves, when the adjustment
/// moves more than one (R11, R59): for a `lease`, the input fields `asset`, `liability`,
/// `prepayment`, `payments`, `depreciation` and `interest` as given, and its equity effect,
/// `asset` − `liability` − `prepayment` (`liability_current` is the current part of
/// `liability`, not a line of its own); and the `interest_cost` of a debt-like employee
/// severance indemnity (P2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AdjustmentLine {
    /// The right-of-use asset of a lease, to operating fixed assets.
    Asset,
    /// The lease liability, to the gross debt of the net financial position.
    Liability,
    /// The prepayment of a lease, out of assets D.
    Prepayment,
    /// Asset − liability − prepayment of a lease, to equity.
    EquityEffect,
    /// The lease payments, out of B8.
    Payments,
    /// The depreciation of the right-of-use asset, added to depreciation and amortisation.
    Depreciation,
    /// The interest of the lease liability, added to the financing result.
    Interest,
    /// The interest cost of a debt-like employee severance indemnity, out of B9 (P2).
    InterestCost,
}

impl AdjustmentLine {
    /// The value as written in the result.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Asset => "asset",
            Self::Liability => "liability",
            Self::Prepayment => "prepayment",
            Self::EquityEffect => "equity_effect",
            Self::Payments => "payments",
            Self::Depreciation => "depreciation",
            Self::Interest => "interest",
            Self::InterestCost => "interest_cost",
        }
    }
}

impl Adjustment {
    pub(crate) fn kind(&self) -> AdjustmentKind {
        use AdjustmentKind as K;
        match self {
            Self::NonOperatingAsset(_) => K::NonOperatingAsset,
            Self::FinancialReceivable(_) => K::FinancialReceivable,
            Self::OperatingCash(_) => K::OperatingCash,
            Self::AccruedInterest(_) => K::AccruedInterest,
            Self::TaxInstalments(_) => K::TaxInstalments,
            Self::NonCurrentTradePayables(_) => K::NonCurrentTradePayables,
            Self::DebtLikeProvision(_) => K::DebtLikeProvision,
            Self::DividendsDeclared(_) => K::DividendsDeclared,
            Self::Lease(_) => K::Lease,
            Self::Investing(_) => K::Investing,
            Self::NonRecurring(_) => K::NonRecurring,
            Self::IntercompanyFinancing(_) => K::IntercompanyFinancing,
        }
    }

    pub(crate) fn label(&self) -> &str {
        self.common().1
    }

    pub(crate) fn reason(&self) -> &str {
        self.common().2
    }

    /// The date of the year the entry applies to; `None` only with a single undated year.
    pub(crate) fn date(&self) -> Option<Date> {
        self.common().0
    }

    /// Whether the amount is signed: a `non_recurring` part of C17-bis (R28).
    pub(crate) fn signed_amount(&self) -> bool {
        matches!(self, Self::NonRecurring(a) if a.aggregate == NonRecurringSource::ExchangeGainsAndLosses)
    }

    /// The amount of a kind that moves one amount; `None` for `lease`, whose amounts are
    /// fields of its own.
    pub(crate) fn amount(&self) -> Option<Decimal> {
        Some(match self {
            Self::NonOperatingAsset(a) => a.amount,
            Self::FinancialReceivable(a) => a.amount,
            Self::OperatingCash(a) => a.amount,
            Self::AccruedInterest(a) => a.amount,
            Self::TaxInstalments(a) => a.amount,
            Self::NonCurrentTradePayables(a) => a.amount,
            Self::DebtLikeProvision(a) => a.amount,
            Self::DividendsDeclared(a) => a.amount,
            Self::Investing(a) => a.amount,
            Self::NonRecurring(a) => a.amount,
            Self::IntercompanyFinancing(a) => a.amount,
            Self::Lease(_) => return None,
        })
    }

    fn common(&self) -> (Option<Date>, &str, &str) {
        match self {
            Self::NonOperatingAsset(a) => (a.date, &a.label, &a.reason),
            Self::FinancialReceivable(a) => (a.date, &a.label, &a.reason),
            Self::OperatingCash(a) => (a.date, &a.label, &a.reason),
            Self::AccruedInterest(a) => (a.date, &a.label, &a.reason),
            Self::TaxInstalments(a) => (a.date, &a.label, &a.reason),
            Self::NonCurrentTradePayables(a) => (a.date, &a.label, &a.reason),
            Self::DebtLikeProvision(a) => (a.date, &a.label, &a.reason),
            Self::DividendsDeclared(a) => (a.date, &a.label, &a.reason),
            Self::Lease(a) => (a.date, &a.label, &a.reason),
            Self::Investing(a) => (a.date, &a.label, &a.reason),
            Self::NonRecurring(a) => (a.date, &a.label, &a.reason),
            Self::IntercompanyFinancing(a) => (a.date, &a.label, &a.reason),
        }
    }
}

impl ReorganiseInput {
    /// The adjustments of year `i`, with their positions in `adjustments`, in the order given:
    /// the entries dated with the year's date (SPEC-0014 R22), or, for a single undated year, the
    /// entries without a date.
    pub(crate) fn adjustments_of(&self, i: usize) -> impl Iterator<Item = (usize, &Adjustment)> {
        let date = self.years[i].date;
        self.adjustments
            .iter()
            .enumerate()
            .filter(move |(_, a)| a.date() == date)
    }
}

/// Reads an adjustment tagged by `kind`. The object is buffered as a JSON value (numbers keep
/// their exact text) and the fields of the kind are read from it, so that every error keeps the
/// JSON pointer of its field (issue #174), as `tv::compare` does for techniques.
impl<'de> Deserialize<'de> for Adjustment {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        use serde_json::Value;

        let mut map = serde_json::Map::<String, Value>::deserialize(deserializer)?;
        let Some(kind) = map.remove("kind") else {
            // A misspelt tag is an unknown field at its key, with the rename (ADR 0014 G5).
            if let Some(key) = map
                .keys()
                .find(|k| crate::reading::is_likely_typo(k, "kind"))
            {
                let message = format!("unknown field `{key}`, expected `kind`");
                return Err(D::Error::custom(crate::registry::nested_error_text(
                    std::slice::from_ref(key),
                    &message,
                )));
            }
            return Err(D::Error::missing_field("kind"));
        };
        let relative = |e: serde_path_to_error::Error<serde_json::Error>, at: Vec<String>| {
            D::Error::custom(crate::registry::nested_error(&at, e))
        };
        let kind: String =
            serde_path_to_error::deserialize(kind).map_err(|e| relative(e, vec!["kind".into()]))?;
        let rest = Value::Object(map);
        fn read<T: serde::de::DeserializeOwned>(
            v: Value,
        ) -> std::result::Result<T, serde_path_to_error::Error<serde_json::Error>> {
            serde_path_to_error::deserialize(v)
        }
        let Some(known) = AdjustmentKind::ALL.into_iter().find(|k| k.id() == kind) else {
            let list: Vec<String> = AdjustmentKind::ALL
                .iter()
                .map(|k| format!("`{}`", k.id()))
                .collect();
            let message = format!(
                "unknown variant `{kind}`, expected one of {}",
                list.join(", ")
            );
            return Err(D::Error::custom(crate::registry::nested_error_text(
                &["kind".into()],
                &message,
            )));
        };
        use AdjustmentKind as K;
        let parsed = match known {
            K::NonOperatingAsset => read(rest).map(Self::NonOperatingAsset),
            K::FinancialReceivable => read(rest).map(Self::FinancialReceivable),
            K::OperatingCash => read(rest).map(Self::OperatingCash),
            K::AccruedInterest => read(rest).map(Self::AccruedInterest),
            K::TaxInstalments => read(rest).map(Self::TaxInstalments),
            K::NonCurrentTradePayables => read(rest).map(Self::NonCurrentTradePayables),
            K::DebtLikeProvision => read(rest).map(Self::DebtLikeProvision),
            K::DividendsDeclared => read(rest).map(Self::DividendsDeclared),
            K::Lease => read(rest).map(Self::Lease),
            K::Investing => read(rest).map(Self::Investing),
            K::NonRecurring => {
                // R17: D18 and D19 are fixed in the investing result; the refusal names why,
                // not only the values accepted.
                if let Some(
                    fixed
                    @ ("revaluations_of_financial_assets" | "write_downs_of_financial_assets"),
                ) = rest.get("aggregate").and_then(Value::as_str)
                {
                    let message = format!(
                        "`{fixed}` {}",
                        crate::error::CustomRefusal::FixedAggregate.text()
                    );
                    return Err(D::Error::custom(crate::registry::nested_error_text(
                        &["aggregate".into()],
                        &message,
                    )));
                }
                read(rest).map(Self::NonRecurring)
            }
            K::IntercompanyFinancing => read(rest).map(Self::IntercompanyFinancing),
        };
        parsed.map_err(|e| relative(e, Vec::new()))
    }
}

// ---------------------------------------------------------------- Appendix A, choice D

/// A statutory aggregate whose destination is a `default` of Appendix A (choice D).
pub(crate) struct DefaultDestination {
    /// Pointer of the aggregate below the balance sheet.
    pub key: &'static str,
    pub destination: Destination,
    /// The Appendix A row and its decision.
    pub reason: &'static str,
    /// The aggregate's amount when it is given (its total, or for B.I and B.II gross less
    /// accumulated); `None` when it is not, even if its node holds a part of it.
    pub given: fn(&StatutoryBalanceSheet) -> Option<Decimal>,
}

fn net_given(node: Option<&NetFixedAsset>) -> Option<Decimal> {
    let n = node?;
    n.total.or_else(|| n.gross?.checked_sub(n.accumulated?))
}

/// The `default` destinations of Appendix A.1, one row per aggregate, read by `apply_defaults`
/// for `meta.defaults_applied` (R8). Typed rows: a misspelt key or destination cannot compile
/// or silently drop a default.
pub(crate) const BALANCE_SHEET_DEFAULTS: &[DefaultDestination] = &[
    DefaultDestination {
        key: "intangible_assets",
        destination: Destination::OperatingFixedAssets,
        reason: "Appendix A.1, B.I: operating fixed assets by default; a part moves to \
                 non-operating assets only by a `non_operating_asset` adjustment (SPEC-0005 R8)",
        given: |bs| net_given(bs.intangible_assets.as_deref()),
    },
    DefaultDestination {
        key: "tangible_assets",
        destination: Destination::OperatingFixedAssets,
        reason: "Appendix A.1, B.II: operating fixed assets by default; a part moves only by a \
                 `non_operating_asset` or `lease` adjustment (SPEC-0005 R8)",
        given: |bs| net_given(bs.tangible_assets.as_deref()),
    },
    DefaultDestination {
        key: "receivables",
        destination: Destination::OperatingWorkingCapital,
        reason: "Appendix A.1, C.II: operating working capital by default; financial or \
                 non-operating parts move only by a `financial_receivable` or \
                 `non_operating_asset` adjustment (SPEC-0005 R8)",
        given: |bs| bs.receivables.as_ref()?.total,
    },
    DefaultDestination {
        key: "current_financial_assets",
        destination: Destination::NetFinancialPositionOtherFinancialAsset,
        reason: "Appendix A.1, C.III: an other financial asset of the net financial position by \
                 default (Decision 11); a part moves only by a `non_operating_asset` adjustment",
        given: |bs| bs.current_financial_assets,
    },
    DefaultDestination {
        key: "cash",
        destination: Destination::NetFinancialPositionCash,
        reason: "Appendix A.1, C.IV: all cash in the net financial position (Decision 11); \
                 operating cash moves only by an `operating_cash` adjustment",
        given: |bs| bs.cash,
    },
    DefaultDestination {
        key: "prepayments_and_accrued_income",
        destination: Destination::OperatingWorkingCapital,
        reason: "Appendix A.1, assets D: operating working capital by default (SPEC-0005 R8)",
        given: |bs| bs.prepayments_and_accrued_income.as_ref()?.total,
    },
    DefaultDestination {
        key: "provisions",
        destination: Destination::OperatingProvisions,
        reason: "Appendix A.1, provisions B: operating provisions by default, never in the net \
                 financial position (Decision 5; ESMA32-382-1138 guideline 39); debt-like only \
                 by a `debt_like_provision` adjustment",
        given: |bs| bs.provisions.as_ref()?.total,
    },
    DefaultDestination {
        key: "employee_severance_indemnity",
        destination: Destination::OperatingProvisions,
        reason: "Appendix A.1, employee severance indemnity C: operating provisions by default \
                 (Decision 5); debt-like only by a `debt_like_provision` adjustment",
        given: |bs| bs.employee_severance_indemnity.as_ref()?.total,
    },
    DefaultDestination {
        key: "payables",
        destination: Destination::OperatingWorkingCapital,
        reason: "Appendix A.1, payables D less financial debt and shareholder loans: operating \
                 working capital by default; parts move only by a `tax_instalments` or \
                 `non_current_trade_payables` adjustment (SPEC-0005 R8)",
        given: |bs| bs.payables.as_ref()?.total,
    },
    DefaultDestination {
        key: "accruals_and_deferred_income",
        destination: Destination::OperatingWorkingCapital,
        reason: "Appendix A.1, liabilities E: operating working capital by default; accrued \
                 interest moves only by an `accrued_interest` adjustment (SPEC-0005 R8)",
        given: |bs| bs.accruals_and_deferred_income.as_ref()?.total,
    },
];

/// An income statement aggregate whose destination is a `default` of Appendix A.2 (choice D).
pub(crate) struct IncomeStatementDefault {
    /// Pointer of the aggregate below the income statement.
    pub key: &'static str,
    pub destination: Destination,
    /// The Appendix A.2 row and its decision.
    pub reason: &'static str,
    /// The aggregate's amount when it is given.
    pub given: fn(&StatutoryIncomeStatement) -> Option<Decimal>,
    /// Whether the analyst stated the treatment that governs this aggregate (B10 c, B10 d): a
    /// treatment stated is not a default, so the row is not listed.
    pub stated: fn(&Treatments) -> bool,
}

/// The `default` destinations of Appendix A.2, read by `apply_defaults` for
/// `meta.defaults_applied` (R8, R17, R18). Typed rows, as for the balance sheet.
pub(crate) const INCOME_STATEMENT_DEFAULTS: &[IncomeStatementDefault] = &[
    IncomeStatementDefault {
        key: "other_revenue_and_income",
        destination: Destination::ValueOfProduction,
        reason: "Appendix A.2, A5: core, in the value of production by default (Decision 7, \
                 R18); investing or non-recurring parts move only by an `investing` or \
                 `non_recurring` adjustment",
        given: |is| is.other_revenue_and_income,
        stated: |_| false,
    },
    IncomeStatementDefault {
        key: "other_operating_expenses",
        destination: Destination::ExternalCosts,
        reason: "Appendix A.2, B14: core, in external costs by default (Decision 7, R18, E1); \
                 investing or non-recurring parts move only by an `investing` or \
                 `non_recurring` adjustment",
        given: |is| is.other_operating_expenses,
        stated: |_| false,
    },
    IncomeStatementDefault {
        key: "depreciation_and_write_downs/write_downs_of_fixed_assets",
        destination: Destination::DepreciationAndAmortisation,
        reason: WRITE_DOWNS_OF_FIXED_ASSETS_DEFAULT,
        given: |is| {
            is.depreciation_and_write_downs
                .as_ref()?
                .write_downs_of_fixed_assets
        },
        stated: |t| t.write_downs_of_fixed_assets.is_some(),
    },
    IncomeStatementDefault {
        key: "depreciation_and_write_downs/write_downs_of_receivables",
        destination: Destination::OtherChargesBelowEbitda,
        reason: WRITE_DOWNS_OF_RECEIVABLES_DEFAULT,
        given: |is| {
            is.depreciation_and_write_downs
                .as_ref()?
                .write_downs_of_receivables
        },
        stated: |t| t.write_downs_of_receivables.is_some(),
    },
];

/// R17, E3: the default destination of B10 d.
pub(crate) const WRITE_DOWNS_OF_RECEIVABLES_DEFAULT: &str = concat!(
    "Appendix A.2, B10 d: operating by default, in the other charges below EBITDA (E3 of ",
    "2026-11-09; IFRS 18 practice for the impairment of trade receivables); the treatment ",
    "`write_downs_of_receivables: investing` places them in the investing result"
);

/// R17, P1: the default destination of B10 c.
pub(crate) const WRITE_DOWNS_OF_FIXED_ASSETS_DEFAULT: &str = concat!(
    "Appendix A.2, B10 c: operating by default, below EBITDA with depreciation and ",
    "amortisation (P1 of 2026-11-09; IFRS 18; OIC 12 paragraph 75); the treatment ",
    "`write_downs_of_fixed_assets: investing` places them in the investing result; a one-off ",
    "impairment is isolated with a `non_recurring` adjustment"
);

/// An item of a statutory balance sheet that the computation takes as zero when it is not
/// given: item A (D1), an "of which" part (D2, D3), or a separate line presented within another
/// aggregate (assets D within C.II, liabilities E within D, art. 2435-bis). Not a default of the
/// schema: it is stated per year in the conventions and never listed in `meta.defaults_applied`
/// (R51, decision L1); a value given, zero included, is a datum.
pub(crate) struct TakenAsZero {
    /// Pointer of the item below the balance sheet, as it would be written in the input.
    pub key: &'static str,
    /// Whether the item is taken as zero in this balance sheet: not given, and, for a separate
    /// line, presented within another aggregate.
    pub applies: fn(&StatutoryBalanceSheet) -> bool,
    /// The convention of R51 item 1, after "year <year>: ".
    pub convention: &'static str,
    /// A separate line of the balance sheet (item A, line D, line E), not an "of which" part:
    /// only such an item can make the funds invested differ from the sources (M1), because an
    /// "of which" part moves an amount within one side.
    pub separate_line: bool,
}

/// Every item taken as zero when not given, in the order of art. 2424.
pub(crate) const TAKEN_AS_ZERO: &[TakenAsZero] = &[
    TakenAsZero {
        key: "subscribed_capital_unpaid",
        applies: |bs| bs.subscribed_capital_unpaid.is_none(),
        convention: "subscribed capital unpaid (assets A) is not given: taken as zero (D1); give \
                     it to have total assets checked",
        separate_line: true,
    },
    TakenAsZero {
        key: "receivables/subscribed_capital_unpaid",
        applies: |bs| {
            bs.receivables
                .as_ref()
                .and_then(|n| n.subscribed_capital_unpaid)
                .is_none()
        },
        convention: "the \"of which\" part subscribed capital unpaid is not given: none within \
                     receivables (C.II) (D2)",
        separate_line: false,
    },
    TakenAsZero {
        key: "receivables/prepayments_and_accrued_income",
        applies: |bs| {
            bs.receivables
                .as_ref()
                .and_then(|n| n.prepayments_and_accrued_income)
                .is_none()
        },
        convention: "the \"of which\" part prepayments and accrued income is not given: none \
                     within receivables (C.II) (D2)",
        separate_line: false,
    },
    TakenAsZero {
        key: "prepayments_and_accrued_income/total",
        applies: |bs| {
            bs.prepayments_and_accrued_income.is_none()
                && bs
                    .receivables
                    .as_ref()
                    .is_some_and(|n| n.prepayments_and_accrued_income.is_some())
        },
        convention: "assets D are presented within receivables (C.II): no separate line D, taken \
                     as zero (M2)",
        separate_line: true,
    },
    TakenAsZero {
        key: "provisions/of_which_derivative_liabilities",
        applies: |bs| {
            bs.provisions
                .as_ref()
                .and_then(|n| n.of_which_derivative_liabilities)
                .is_none()
        },
        convention: "the \"of which\" part derivative liabilities is not given: none within \
                     provisions (B) (D2)",
        separate_line: false,
    },
    TakenAsZero {
        key: "payables/accruals_and_deferred_income",
        applies: |bs| {
            bs.payables
                .as_ref()
                .and_then(|n| n.accruals_and_deferred_income)
                .is_none()
        },
        convention: "the \"of which\" part accruals and deferred income is not given: none \
                     within payables (D) (D2)",
        separate_line: false,
    },
    TakenAsZero {
        key: "accruals_and_deferred_income/total",
        applies: |bs| {
            bs.accruals_and_deferred_income.is_none()
                && bs
                    .payables
                    .as_ref()
                    .is_some_and(|n| n.accruals_and_deferred_income.is_some())
        },
        convention: "liabilities E are presented within payables (D): no separate line E, taken \
                     as zero (M2)",
        separate_line: true,
    },
];

/// The pointers of the items of [`TAKEN_AS_ZERO`] taken as zero in the input: an error never
/// names them (R51 item 3).
pub(crate) fn taken_as_zero(input: &ReorganiseInput) -> Vec<String> {
    let mut out = Vec::new();
    for (i, y) in input.years.iter().enumerate() {
        let Some(bs) = y.statutory.as_ref().and_then(|s| s.balance_sheet.as_ref()) else {
            continue;
        };
        out.extend(
            TAKEN_AS_ZERO
                .iter()
                .filter(|row| (row.applies)(bs))
                .map(|row| format!("/years/{i}/statutory/balance_sheet/{}", row.key)),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// The object definitions a property leads to: its `$ref`, or the `$ref` of each branch of
    /// its `anyOf` or `oneOf` (an optional node, or a node written as one decimal).
    fn objects<'a>(root: &'a Value, node: &'a Value) -> Vec<&'a Value> {
        let resolve = |n: &'a Value| -> Option<&'a Value> {
            let r = n.get("$ref")?.as_str()?;
            root.pointer(r.trim_start_matches('#'))
        };
        let mut out: Vec<&Value> = resolve(node).into_iter().collect();
        for key in ["anyOf", "oneOf"] {
            for branch in node
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                out.extend(objects(root, branch));
            }
        }
        out.into_iter()
            .filter(|o| o.get("properties").is_some())
            .collect()
    }

    /// The pointers, below a statutory balance sheet, of every field whose schema states a
    /// `default`, one level of nodes deep.
    fn declared_defaults(root: &Value) -> Vec<String> {
        let bs = &root["$defs"]["StatutoryBalanceSheet"]["properties"];
        let mut out = Vec::new();
        for (key, prop) in bs.as_object().unwrap() {
            // `schema_for!` writes `"default": null` on optional fields, which the published
            // schema drops (`schema.rs`): only a value is a default.
            if prop.get("default").is_some_and(|d| !d.is_null()) {
                out.push(key.clone());
            }
            for def in objects(root, prop) {
                for (field, sub) in def["properties"].as_object().unwrap() {
                    if sub.get("default").is_some_and(|d| !d.is_null()) {
                        out.push(format!("{key}/{field}"));
                    }
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// The name of the schema of a node with a total and parts names its node type (mutants of
    /// PR #450): the schema is written inline, and its name is what `schemars` reports for it.
    #[test]
    fn the_schema_of_a_node_written_as_one_decimal_names_its_node() {
        assert_eq!(
            <TotalOrParts<Receivables> as JsonSchema>::schema_name(),
            "TotalOrParts_Receivables"
        );
        assert!(<TotalOrParts<Receivables> as JsonSchema>::inline_schema());
    }

    /// R51 (decision L1): no field of the statutory balance sheet declares a default, so an
    /// absent item and a zero given are told apart; every item of [`TAKEN_AS_ZERO`] is a field
    /// of the published schema, written as its pointer below the balance sheet.
    #[test]
    fn the_items_taken_as_zero_declare_no_default() {
        let root = serde_json::to_value(schemars::schema_for!(ReorganiseInput)).unwrap();
        assert!(
            declared_defaults(&root).is_empty(),
            "{:?}",
            declared_defaults(&root)
        );
        let bs = &root["$defs"]["StatutoryBalanceSheet"]["properties"];
        for row in TAKEN_AS_ZERO {
            let (node, field) = row.key.split_once('/').unwrap_or((row.key, ""));
            let prop = &bs[node];
            assert!(!prop.is_null(), "{}", row.key);
            if !field.is_empty() {
                assert!(
                    objects(&root, prop)
                        .iter()
                        .any(|d| !d["properties"][field].is_null()),
                    "{}",
                    row.key
                );
            }
        }
    }
}
