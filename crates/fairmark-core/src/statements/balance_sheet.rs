//! The statutory balance sheet reorganised (Appendix A.1 and B.1; R8 to R15, R22): each
//! aggregate assigned to its destination (fixed, default, or by the analyst's treatment or
//! override), the balance sheet adjustments of Appendix C applied in the order given, then the
//! operating block, the non-operating assets, the sources with the net financial position in
//! the SPEC-0007 type, the bridge items in the `dcf.fcff` types and the current and non-current
//! block for SPEC-0007.

use crate::num::text;
use std::collections::BTreeMap;

use rust_decimal::Decimal;

use super::checks::{self, Checks, Side};
use super::esma::{self, Item, Line as EsmaLine, Reconciling};
use super::input::{
    Adjustment, AdjustmentKind, AdjustmentKind as K, AdjustmentLine, Counterparty,
    DerivativeLiabilitiesDestination as Deriv, Equity, FinancialFixedAssetsDestination as Ffa,
    FinancialFixedAssetsOverride, IntercompanyFinancingAdjustment, Maturing, Maturity,
    NetFixedAsset, NonOperatingSource, OfWhich, Payables, ProvisionSource, ReorganiseInput,
    ShareholderLoansDestination as Sl, ShareholderLoansOverride, StatutoryBalanceSheet,
    TotalOrParts, WithMaturity, TAKEN_AS_ZERO,
};
use super::partial::{source_not_available, tied_total, total, Partial, Sign, Tied};
use super::{
    AppliedAdjustment, Assignment, BalanceSheet, CurrentNonCurrent, Destination,
    NetFinancialPositionBlock, NfpComponent, Notes, OperatingBlock, Origin, Sources, YearBody,
};
use crate::dcf::{BridgeClaim, MeasurementBasis};
use crate::error::{FairmarkError, Reconciliation, Result};
use crate::explain::Explain;
use crate::ratios::{NetFinancialPosition, NfpItem};
use crate::tv::Line;
use crate::wide::Exact;

use Sign::{Minus, Plus};

/// The amount of an aggregate that a treatment sends to one destination.
struct Share {
    destination: Destination,
    label: String,
    amount: Partial,
    /// For a part of a split of shareholder loans: its amount and part beyond one year as given.
    maturity: Option<WithMaturity>,
    /// For a part of a split of shareholder loans: its part beyond one year as read (R43).
    beyond: Option<Partial>,
}

/// One part of a split override as read: its destination, label and amount, and for a part of
/// shareholder loans its maturity (R43 item 3).
struct SplitPart {
    destination: Destination,
    label: String,
    amount: Decimal,
    maturity: Option<WithMaturity>,
}

/// A treatment as read for one year: its pointer, and one destination or a split.
enum Choice {
    None,
    Whole(Destination),
    Split(Vec<SplitPart>),
}

/// The part beyond one year of an amount with a maturity split, read alike for the nine splits
/// of the statutory input (R43): as given; zero when the amount is given as zero without it,
/// since a part is zero or more (R3) and at most its amount (R7); otherwise `absent`.
fn beyond_one_year(split: WithMaturity, absent: impl FnOnce() -> Partial) -> Partial {
    match split.beyond_one_year {
        Some(v) => Partial::Known(v),
        None if split.zero_without_split() => Partial::ZERO,
        None => absent(),
    }
}

/// The destination shares of an aggregate with a required treatment (R8, R9), and the
/// permitted destinations of a treatment that is needed and missing.
#[allow(clippy::too_many_arguments)]
fn shares_of(
    checks: &mut Checks,
    value: &Partial,
    aggregate: (&str, String),
    choice: Choice,
    pointer: &str,
    permitted: &[(Destination, &'static str)],
    label: &str,
    relation: &'static str,
    permits: &mut BTreeMap<String, Vec<&'static str>>,
) -> Result<Vec<Share>> {
    let share = |destination, amount: &Partial| Share {
        destination,
        label: label.to_owned(),
        amount: amount.clone(),
        maturity: None,
        beyond: None,
    };
    Ok(match choice {
        Choice::None => {
            if value.value().is_some_and(|v| v.is_zero()) {
                return Ok(Vec::new());
            }
            let amount = if value.is_known() {
                permits.insert(
                    pointer.to_owned(),
                    permitted.iter().map(|(_, name)| *name).collect(),
                );
                Partial::lacking(pointer)
            } else {
                value.clone()
            };
            permitted.iter().map(|(d, _)| share(*d, &amount)).collect()
        }
        Choice::Whole(d) => vec![share(d, value)],
        Choice::Split(parts) => {
            let split_pointer = format!("{pointer}/split");
            match value.value() {
                Some(_) => checks.equal(
                    relation,
                    Side::of(aggregate.0, vec![aggregate.1], value),
                    Side::sum(
                        "the parts of the split",
                        vec![split_pointer.clone()],
                        parts.iter().map(|part| part.amount),
                    ),
                    "the parts of a split sum to the aggregate of the year (R9): correct an \
                     amount of the split",
                )?,
                None => checks.not_checked(relation, vec![split_pointer.clone()]),
            }
            parts
                .into_iter()
                .enumerate()
                .map(|(j, part)| Share {
                    destination: part.destination,
                    label: part.label,
                    amount: if value.is_known() {
                        Partial::Known(part.amount)
                    } else {
                        value.clone()
                    },
                    beyond: part.maturity.clone().map(|m| {
                        beyond_one_year(m, || {
                            Partial::lacking(format!("{split_pointer}/{j}/beyond_one_year"))
                        })
                    }),
                    maturity: part.maturity,
                })
                .collect()
        }
    })
}

/// The maturities of a split of shareholder loans (review of PR 1): each `financial_debt`
/// part's amount beyond one year is at most the part; and the parts' amounts beyond one year sum
/// to the loans' when every part is financial debt with its maturity given (otherwise not
/// checked, but a sum already larger than the loans' is refused). `FM-E026` on a difference.
fn split_maturities(
    checks: &mut Checks,
    choice: Option<&ShareholderLoansOverride>,
    node_beyond: Option<Decimal>,
    split: &str,
    node_pointer: &str,
) -> Result<()> {
    const PARTS: &str = "shareholder_loans_split_parts_beyond_one_year";
    const SUM: &str = "shareholder_loans_split_beyond_one_year";
    let Some(ShareholderLoansOverride::Split(parts)) = choice else {
        checks.not_checked(PARTS, Vec::new());
        checks.not_checked(SUM, Vec::new());
        return Ok(());
    };
    let mut given = Vec::new();
    // R60 item 4 (nit N10): the `beyond_one_year` of each `financial_debt` part that does not
    // give it, named while the relation is not checked.
    let mut to_give = Vec::new();
    let mut beyond_parts = Vec::new();
    let mut complete = true;
    for (j, part) in parts.iter().enumerate() {
        if part.destination != Sl::FinancialDebt {
            complete = false;
            continue;
        }
        let Some(beyond) = part.beyond_one_year else {
            complete = false;
            to_give.push(format!("{split}/{j}/beyond_one_year"));
            continue;
        };
        let at = format!("{split}/{j}/beyond_one_year");
        checks.at_most(
            PARTS,
            Side::new("the part beyond one year", vec![at.clone()], Some(beyond)),
            Side::new(
                "the part",
                vec![format!("{split}/{j}/amount")],
                Some(part.amount),
            ),
            "the amount beyond one year of a part cannot exceed the part: correct one of them",
        )?;
        beyond_parts.push(beyond);
        given.push(at);
    }
    let every_part = complete && !given.is_empty();
    if every_part {
        checks.map.insert(
            PARTS,
            checks::Check {
                status: checks::CheckStatus::Reconciled,
                pointers: given.clone(),
            },
        );
    } else {
        checks.not_checked(PARTS, given.iter().chain(&to_give).cloned().collect());
    }
    // The exact sum of the parts given.
    let parts_side = Side::sum("the parts beyond one year", given.clone(), beyond_parts);
    let node_side = Side::new(
        "shareholder loans beyond one year",
        vec![node_pointer.to_owned()],
        node_beyond,
    );
    let fix = "the parts of a split of shareholder loans hold the loans' amount beyond one year: \
               correct a part or the loans' amount beyond one year";
    match node_beyond {
        Some(_) if every_part => checks.equal(SUM, parts_side, node_side, fix)?,
        Some(_) if parts_side.exceeds(&node_side) => {
            let error = checks.error(&parts_side, &node_side, fix)?;
            checks.refuse(error);
        }
        _ => {
            let mut pointers = given;
            pointers.push(node_pointer.to_owned());
            checks.not_checked(SUM, pointers);
        }
    }
    Ok(())
}

fn dest_sum(shares: &[Share], destination: Destination) -> Result<Partial> {
    Partial::plus_all(
        shares
            .iter()
            .filter(|s| s.destination == destination)
            .map(|s| &s.amount),
    )
}

/// Where an adjustment takes its amount from (Appendix C).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Source {
    IntangibleAssets,
    TangibleAssets,
    Receivables,
    CurrentFinancialAssets,
    Cash,
    Accruals,
    PayablesRemainder,
    Provisions,
    EmployeeSeveranceIndemnity,
    Equity,
    /// Assets D as a separate line (zero when presented within C.II).
    Prepayments,
    /// Assets D presented within C.II.
    PrepaymentsWithin,
}

impl Source {
    fn key(self) -> &'static str {
        match self {
            Self::IntangibleAssets => "intangible_assets",
            Self::TangibleAssets => "tangible_assets",
            Self::Receivables => "receivables",
            Self::CurrentFinancialAssets => "current_financial_assets",
            Self::Cash => "cash",
            Self::Accruals => "accruals_and_deferred_income",
            Self::PayablesRemainder => "payables",
            Self::Provisions => "provisions",
            Self::EmployeeSeveranceIndemnity => "employee_severance_indemnity",
            Self::Equity => "equity",
            Self::Prepayments => "prepayments_and_accrued_income",
            Self::PrepaymentsWithin => "receivables/prepayments_and_accrued_income",
        }
    }
}

/// An adjustment applied to one year.
struct Moved {
    index: usize,
    kind: AdjustmentKind,
    label: String,
    amount: Partial,
    maturity: Option<Maturity>,
    /// For a lease liability: its part due within one year.
    current: Option<Decimal>,
}

/// The balance sheet side of a `lease` adjustment for one year (R21).
struct LeaseMove {
    label: String,
    asset: Partial,
    effect: Partial,
}

/// Reads the statutory amounts with the pointers that name them when they are missing (R6).
struct Reader {
    base: String,
    /// Hedging derivative assets within C.III are given (R36): what remains of C.III for the
    /// adjustments is C.III less them, and an error says so.
    hedging: bool,
}

impl Reader {
    fn p(&self, key: &str) -> String {
        format!("{}/{key}", self.base)
    }

    fn leaf(&self, value: Option<Decimal>, key: &str) -> Partial {
        Partial::of(value, || self.p(key))
    }

    /// A node with a `total`: the node's pointer when it is absent, its total's when that is.
    fn node<N: Maturing>(&self, node: Option<&N>, key: &str) -> Partial {
        match node.map(N::maturity) {
            None => Partial::lacking(self.p(key)),
            Some(n) => Partial::of(n.total, || self.p(&format!("{key}/total"))),
        }
    }

    fn part(&self, given: bool, value: Option<Decimal>, key: &str, sub: &str) -> Partial {
        if !given {
            return Partial::lacking(self.p(key));
        }
        Partial::of(value, || self.p(&format!("{key}/{sub}")))
    }

    fn net(&self, node: Option<&NetFixedAsset>, key: &str) -> Result<Partial> {
        let Some(n) = node else {
            return Ok(Partial::lacking(self.p(key)));
        };
        if let Some(t) = n.total {
            return Ok(Partial::Known(t));
        }
        if let (Some(g), Some(a)) = (n.gross, n.accumulated) {
            return Partial::difference(g, a);
        }
        // The net amount given, or gross and accumulated (SPEC-0014 audit N1).
        let parts = Partial::sum(&[
            (Plus, &self.leaf(n.gross, &format!("{key}/gross"))),
            (
                Minus,
                &self.leaf(n.accumulated, &format!("{key}/accumulated")),
            ),
        ])?;
        Ok(Partial::or_derived(
            &Partial::lacking(self.p(&format!("{key}/total"))),
            &parts,
        ))
    }

    fn equity(&self, node: Option<&Equity>) -> Result<Partial> {
        let Some(e) = node else {
            return Ok(Partial::lacking(self.p("equity")));
        };
        if let Some(t) = e.total {
            return Ok(Partial::Known(t));
        }
        let parts = [
            e.share_capital,
            e.share_premium,
            e.revaluation_reserves,
            e.legal_reserve,
            e.statutory_reserves,
            e.other_reserves,
            e.cash_flow_hedge_reserve,
            e.retained_earnings,
            e.profit_or_loss_for_the_year,
            e.negative_reserve_for_own_shares,
        ];
        // The exact sum of the Roman numerals, kept beside the amount shown (R64).
        let given: Option<Vec<Partial>> = parts.iter().map(|v| v.map(Partial::Known)).collect();
        Ok(match given {
            Some(numerals) => Partial::plus_all(&numerals)?,
            // The total given, or every Roman numeral (SPEC-0014 audit N1).
            None => {
                let keys = [
                    "share_capital",
                    "share_premium",
                    "revaluation_reserves",
                    "legal_reserve",
                    "statutory_reserves",
                    "other_reserves",
                    "cash_flow_hedge_reserve",
                    "retained_earnings",
                    "profit_or_loss_for_the_year",
                    "negative_reserve_for_own_shares",
                ];
                let read: Vec<Partial> = parts
                    .iter()
                    .zip(keys)
                    .map(|(v, k)| self.leaf(*v, &format!("equity/{k}")))
                    .collect();
                Partial::or_derived(
                    &Partial::lacking(self.p("equity/total")),
                    &Partial::plus_all(&read)?,
                )
            }
        })
    }

    /// Item A, assets D or liabilities E as a separate item: zero when presented within C.II
    /// or D and not given separately (art. 2435-bis).
    fn separate(&self, given: Partial, is_given: bool, within_given: bool) -> Partial {
        if !is_given && within_given {
            Partial::ZERO
        } else {
            given
        }
    }

    /// The part beyond one year of a node whose split is needed (C.II, D, financial debt,
    /// shareholder loans): the node's pointer when it is absent, the split's when the split is
    /// not given and the amount is not zero (R43).
    fn beyond<N: Maturing>(&self, node: Option<&N>, key: &str) -> Partial {
        match node {
            None => Partial::lacking(self.p(key)),
            Some(n) => beyond_one_year(n.maturity(), || {
                Partial::lacking(self.p(&format!("{key}/beyond_one_year")))
            }),
        }
    }

    /// The non-current part of a node with a default maturity (R15): given, also without the
    /// total of its node (R55, audit M2), as for C.II and D; zero for an amount given as zero
    /// (R43); otherwise by the rule, which reads the total.
    fn beyond_or<N: Maturing>(
        &self,
        node: Option<&N>,
        whole: &Partial,
        whole_if_absent: bool,
    ) -> Partial {
        if let Some(v) = node.and_then(|n| n.maturity().beyond_one_year) {
            return Partial::Known(v);
        }
        if !whole.is_known() {
            return whole.clone();
        }
        let by_rule = || {
            if whole_if_absent {
                whole.clone()
            } else {
                Partial::ZERO
            }
        };
        match node {
            Some(n) => beyond_one_year(n.maturity(), by_rule),
            None => by_rule(),
        }
    }
}

/// The reorganised statutory balance sheet of year `i` (`year` names it in messages).
pub(crate) fn statutory(
    input: &ReorganiseInput,
    i: usize,
    year: &str,
    ex: &mut Explain,
    notes: &mut Notes,
) -> Result<YearBody> {
    let y = &input.years[i];
    let st = y.statutory.clone().unwrap_or_default();
    let bs = st.balance_sheet.clone().unwrap_or_default();
    // R52: in a year without a balance sheet, an output that would be zero or an empty list
    // for want of items is not computed, with the pointer of the balance sheet; the amounts
    // that other outputs read are unchanged, so their entries are too.
    let given = st.balance_sheet.is_some();
    let statement = format!("/years/{i}/statutory/balance_sheet");
    let is = st.income_statement.clone().unwrap_or_default();
    let base = format!("/years/{i}/statutory/balance_sheet");
    let is_base = format!("/years/{i}/statutory/income_statement");
    let r = Reader {
        base: base.clone(),
        hedging: bs
            .hedging_derivative_assets_within_current_financial_assets
            .is_some(),
    };
    let mut checks = Checks::new(year);
    checks::balance_sheet(&mut checks, &bs, &is, &base, &is_base)?;
    checks::income_statement(&mut checks, &is, &is_base)?;

    // Items of Appendix A.1.
    let rec = bs.receivables.clone();
    let pay = bs.payables.clone();
    let prov_node = bs.provisions.clone();
    let a_within = rec.as_ref().and_then(|n| n.subscribed_capital_unpaid);
    let d_within = rec.as_ref().and_then(|n| n.prepayments_and_accrued_income);
    let e_within = pay.as_ref().and_then(|n| n.accruals_and_deferred_income);
    // D1, D2: item A and its part within C.II are zero when not given, the same zero wherever
    // they enter a number (stated in the conventions, R51).
    let a_within_v = Partial::Known(a_within.unwrap_or_default());
    let a_sep = Partial::Known(bs.subscribed_capital_unpaid.unwrap_or_default());
    let a_total = total(
        ex,
        &format!("Subscribed capital unpaid, deducted from equity ({year})"),
        &[
            (Plus, "assets A", &a_sep),
            (Plus, "within C.II", &a_within_v),
        ],
    )?;
    let b1 = r.net(bs.intangible_assets.as_deref(), "intangible_assets")?;
    let b2 = r.net(bs.tangible_assets.as_deref(), "tangible_assets")?;
    let b3 = r.leaf(bs.financial_fixed_assets, "financial_fixed_assets");
    let c1 = r.leaf(bs.inventories, "inventories");
    let c2 = match &rec {
        None => Partial::lacking(r.p("receivables")),
        Some(n) => Partial::of(n.total, || r.p("receivables/total")),
    };
    let c3 = r.leaf(bs.current_financial_assets, "current_financial_assets");
    // R36: the hedging derivative assets within C.III are their own component of the net
    // financial position; what remains of C.III for the adjustments excludes them.
    let hedging = bs
        .hedging_derivative_assets_within_current_financial_assets
        .map(Partial::Known);
    let c3_rest = match &hedging {
        Some(h) => Partial::sum(&[(Plus, &c3), (Minus, h)])?,
        None => c3.clone(),
    };
    let c4 = r.leaf(bs.cash, "cash");
    let d_sep = r.separate(
        r.node(
            bs.prepayments_and_accrued_income.as_deref(),
            "prepayments_and_accrued_income",
        ),
        bs.prepayments_and_accrued_income.is_some(),
        d_within.is_some(),
    );
    let eq = r.equity(bs.equity.as_deref())?;
    let prov = match &prov_node {
        None => Partial::lacking(r.p("provisions")),
        Some(n) => Partial::of(n.total, || r.p("provisions/total")),
    };
    let deriv = prov_node
        .as_ref()
        .and_then(|n| n.of_which_derivative_liabilities)
        .unwrap_or_default();
    let tfr = r.node(
        bs.employee_severance_indemnity.as_deref(),
        "employee_severance_indemnity",
    );
    let payables = match &pay {
        None => Partial::lacking(r.p("payables")),
        Some(n) => Partial::of(n.total, || r.p("payables/total")),
    };
    // R48: financial debt and shareholder loans as read, zero when not given within payables D
    // given as zero. A part taken as zero is not given: it has no assignment step (R50 item 3),
    // and the aggregate of a split of the loans is then payables D (R48 item 3).
    let fd_read = pay
        .as_ref()
        .and_then(|n| n.of_which(n.financial_debt.as_ref()));
    let sl_read = pay
        .as_ref()
        .and_then(|n| n.of_which(n.shareholder_loans.as_ref()));
    let fd_node = fd_read.as_ref();
    let sl_node = sl_read.as_ref();
    let fd_taken_as_zero = pay
        .as_ref()
        .is_some_and(|n| n.zero_without(n.financial_debt.as_ref()));
    let sl_taken_as_zero = pay
        .as_ref()
        .is_some_and(|n| n.zero_without(n.shareholder_loans.as_ref()));
    let fd = r.node(fd_node, "payables/financial_debt");
    let sl = r.node(sl_node, "payables/shareholder_loans");
    let e_sep = r.separate(
        r.node(
            bs.accruals_and_deferred_income.as_deref(),
            "accruals_and_deferred_income",
        ),
        bs.accruals_and_deferred_income.is_some(),
        e_within.is_some(),
    );
    let e_within_v = Partial::Known(e_within.unwrap_or_default());
    let deriv_v = Partial::Known(deriv);

    // Treatments and overrides (R8, R9).
    let mut permits = BTreeMap::new();
    let (ffa_choice, sl_choice) = treatments(input, i);
    split_maturities(
        &mut checks,
        y.treatment_overrides
            .as_ref()
            .and_then(|o| o.shareholder_loans.as_ref()),
        sl_node.and_then(|n| n.beyond_one_year),
        &format!("/years/{i}/treatment_overrides/shareholder_loans/split"),
        &r.p("payables/shareholder_loans/beyond_one_year"),
    )?;
    let ffa_analyst = !matches!(ffa_choice.0, Choice::None);
    let sl_analyst = !matches!(sl_choice.0, Choice::None);
    checks.not_checked("financial_fixed_assets_split", Vec::new());
    checks.not_checked("shareholder_loans_split", Vec::new());
    let ffa = shares_of(
        &mut checks,
        &b3,
        (
            "financial fixed assets B.III",
            r.p("financial_fixed_assets"),
        ),
        ffa_choice.0,
        &ffa_choice.1,
        &[
            (Destination::OperatingFixedAssets, "operating"),
            (Destination::NonOperatingAssets, "non_operating"),
            (
                Destination::NetFinancialPositionOtherFinancialAsset,
                "financial_asset",
            ),
        ],
        "Financial fixed assets (B.III)",
        "financial_fixed_assets_split",
        &mut permits,
    )?;
    let sl_aggregate = if sl_taken_as_zero {
        (
            "shareholder loans, zero within payables D given as zero (R48)",
            r.p("payables/total"),
        )
    } else {
        ("shareholder loans", r.p("payables/shareholder_loans/total"))
    };
    let sls = shares_of(
        &mut checks,
        &sl,
        sl_aggregate,
        sl_choice.0,
        &sl_choice.1,
        &[
            (Destination::NetFinancialPositionGrossDebt, "financial_debt"),
            (Destination::QuasiEquityItems, "quasi_equity"),
        ],
        "Shareholder loans (D)",
        "shareholder_loans_split",
        &mut permits,
    )?;
    let deriv_choice = input
        .treatments
        .derivative_liabilities
        .map_or(Choice::None, |d| Choice::Whole(deriv_destination(d)));
    let deriv_analyst = !matches!(deriv_choice, Choice::None);
    let dshares = shares_of(
        &mut checks,
        &deriv_v,
        (
            "derivative liabilities",
            r.p("provisions/of_which_derivative_liabilities"),
        ),
        deriv_choice,
        "/treatments/derivative_liabilities",
        &[
            (
                Destination::NetFinancialPositionOtherFinancialLiability,
                "financial_liability",
            ),
            (Destination::OperatingProvisions, "operating_provision"),
        ],
        "Derivative liabilities (B)",
        "derivative_liabilities_split",
        &mut permits,
    )?;
    // R54: every relation between totals and parts of the year is checked; one or more that
    // differ stop the year here, before any output reads them.
    checks.stop()?;
    statutory_conventions(&bs, &sls, year, ex);

    // Assignments (R11): every aggregate given, with its destination and origin.
    let c2_op = Partial::sum(&[(Plus, &c2), (Minus, &a_within_v)])?;
    let prov_rest = Partial::sum(&[(Plus, &prov), (Minus, &deriv_v)])?;
    let pay_rest = Partial::sum(&[
        (Plus, &payables),
        (Minus, &fd),
        (Minus, &sl),
        (Minus, &e_within_v),
    ])?;
    let assignments = assignments(
        &r,
        &bs,
        &Given {
            a_sep: &a_sep,
            a_within,
            a_within_v: &a_within_v,
            b1: &b1,
            b2: &b2,
            ffa: &ffa,
            ffa_analyst,
            c1: &c1,
            c2_op: &c2_op,
            c3: &c3,
            c4: &c4,
            d_sep: &d_sep,
            eq: &eq,
            prov_rest: &prov_rest,
            dshares: &dshares,
            deriv_analyst,
            tfr: &tfr,
            fd_taken_as_zero,
            fd: &fd,
            sls: &sls,
            sl_taken_as_zero,
            sl_analyst,
            pay_rest: &pay_rest,
            e_sep: &e_sep,
            e_within,
            e_within_v: &e_within_v,
        },
        year,
        ex,
    );

    // Adjustments of Appendix C, in the order given (R10).
    let deriv_fin = dest_sum(
        &dshares,
        Destination::NetFinancialPositionOtherFinancialLiability,
    )?;
    let mut remaining: BTreeMap<Source, Partial> = BTreeMap::from([
        (Source::IntangibleAssets, b1.clone()),
        (Source::TangibleAssets, b2.clone()),
        (Source::Receivables, c2_op.clone()),
        (Source::CurrentFinancialAssets, c3_rest),
        (Source::Cash, c4.clone()),
        (
            Source::Accruals,
            Partial::sum(&[(Plus, &e_sep), (Plus, &e_within_v)])?,
        ),
        (Source::PayablesRemainder, pay_rest.clone()),
        (
            Source::Provisions,
            Partial::sum(&[(Plus, &prov), (Minus, &deriv_fin)])?,
        ),
        (Source::EmployeeSeveranceIndemnity, tfr.clone()),
        (
            Source::Equity,
            Partial::sum(&[(Plus, &eq), (Minus, &a_total)])?,
        ),
        (Source::Prepayments, d_sep.clone()),
        (
            Source::PrepaymentsWithin,
            Partial::Known(d_within.unwrap_or_default()),
        ),
    ]);
    let mut applied = Vec::new();
    let mut group = GroupLines::default();
    let (moved, leases) = apply_adjustments(
        Applying {
            input,
            i,
            bs: &bs,
            r: &r,
            checks: &checks,
            year,
        },
        &mut remaining,
        &mut group,
        &mut applied,
        ex,
        notes,
    )?;
    group.record(&mut checks);
    let rem = |s: Source| remaining[&s].clone();
    let of_kind =
        |kind: AdjustmentKind| -> Vec<&Moved> { moved.iter().filter(|m| m.kind == kind).collect() };
    let op_cash = Partial::plus_all(of_kind(K::OperatingCash).iter().map(|m| &m.amount))?;

    // Operating block (B.1).
    let ffa_op = dest_sum(&ffa, Destination::OperatingFixedAssets)?;
    let (b1_rem, b2_rem) = (rem(Source::IntangibleAssets), rem(Source::TangibleAssets));
    let mut ofa_terms: Vec<(Sign, &str, &Partial)> = vec![
        (Plus, "B.I", &b1_rem),
        (Plus, "B.II", &b2_rem),
        (Plus, "B.III operating", &ffa_op),
    ];
    ofa_terms.extend(leases.iter().map(|l| (Plus, l.label.as_str(), &l.asset)));
    let ofa = total(ex, &format!("Operating fixed assets ({year})"), &ofa_terms)?;
    let owc = total(
        ex,
        &format!("Operating working capital ({year})"),
        &[
            (Plus, "C.I", &c1),
            (Plus, "C.II operating", &rem(Source::Receivables)),
            (Plus, "assets D", &rem(Source::Prepayments)),
            (Plus, "operating cash", &op_cash),
            (
                Minus,
                "payables D operating",
                &rem(Source::PayablesRemainder),
            ),
            (Minus, "liabilities E operating", &rem(Source::Accruals)),
        ],
    )?;
    // R48: a trade part not given within an aggregate given as zero is zero.
    let trade_rec = r.part(
        rec.is_some(),
        rec.as_ref().and_then(|n| n.of_which_amount(n.trade)),
        "receivables",
        "trade",
    );
    let trade_pay = r.part(
        pay.is_some(),
        pay.as_ref().and_then(|n| n.of_which_amount(n.trade)),
        "payables",
        "trade",
    );
    let twc = total(
        ex,
        &format!("Trade working capital ({year})"),
        &[
            (Plus, "trade receivables", &trade_rec),
            (Plus, "C.I", &c1),
            (Minus, "trade payables", &trade_pay),
        ],
    )?;
    let op_prov = total(
        ex,
        &format!("Operating provisions ({year})"),
        &[
            (Plus, "provisions B operating", &rem(Source::Provisions)),
            (
                Plus,
                "employee severance indemnity C operating",
                &rem(Source::EmployeeSeveranceIndemnity),
            ),
        ],
    )?;
    let ic = total(
        ex,
        &format!("Invested capital ({year})"),
        &[
            (Plus, "operating fixed assets", &ofa),
            (Plus, "operating working capital", &owc),
            (Minus, "operating provisions", &op_prov),
        ],
    )?;

    // Non-operating assets, outside invested capital (R12, R14).
    let mut noa_lines: Vec<(String, Partial)> = ffa
        .iter()
        .filter(|s| s.destination == Destination::NonOperatingAssets)
        .map(|s| (s.label.clone(), s.amount.clone()))
        .collect();
    noa_lines.extend(
        of_kind(K::NonOperatingAsset)
            .iter()
            .map(|m| (m.label.clone(), m.amount.clone())),
    );
    let noa_terms: Vec<(Sign, &str, &Partial)> = noa_lines
        .iter()
        .map(|(l, a)| (Plus, l.as_str(), a))
        .collect();
    let noa_total = total(ex, &format!("Non-operating assets ({year})"), &noa_terms)?;
    let noa = noa_total.value().map(|_| {
        noa_lines
            .iter()
            .map(|(label, a)| Line {
                label: label.clone(),
                value: a.value().unwrap_or_default(),
            })
            .collect::<Vec<_>>()
    });
    let tfi = total(
        ex,
        &format!("Total funds invested ({year})"),
        &[
            (Plus, "invested capital", &ic),
            (Plus, "non-operating assets", &noa_total),
        ],
    )?;

    // Sources.
    let equity = rem(Source::Equity);
    if let Some(v) = equity.value() {
        let mut formula = format!(
            "liabilities A {} − subscribed capital unpaid {} − dividends declared {}",
            text(eq.value().unwrap_or_default()),
            text(a_total.value().unwrap_or_default()),
            text(
                Partial::plus_all(of_kind(K::DividendsDeclared).iter().map(|m| &m.amount))?
                    .value()
                    .unwrap_or_default()
            )
        );
        for l in &leases {
            formula.push_str(&format!(
                " + lease equity effect {} {}",
                l.label,
                text(l.effect.value().unwrap_or_default())
            ));
        }
        ex.step(format!("Equity ({year})"), formula, v);
    }
    let q_lines: Vec<(String, Partial)> = sls
        .iter()
        .filter(|s| s.destination == Destination::QuasiEquityItems)
        .map(|s| (s.label.clone(), s.amount.clone()))
        .collect();
    let q_terms: Vec<(Sign, &str, &Partial)> =
        q_lines.iter().map(|(l, a)| (Plus, l.as_str(), a)).collect();
    let q_total = total(ex, &format!("Quasi-equity items ({year})"), &q_terms)?;
    let qe = q_total.value().map(|_| {
        q_lines
            .iter()
            .map(|(label, a)| Line {
                label: label.clone(),
                value: a.value().unwrap_or_default(),
            })
            .collect::<Vec<_>>()
    });
    let dl_moves: Vec<&Moved> = moved
        .iter()
        .filter(|m| {
            matches!(
                m.kind,
                K::DebtLikeProvision | K::TaxInstalments | K::DividendsDeclared
            )
        })
        .collect();
    let dl_terms: Vec<(Sign, &str, &Partial)> = dl_moves
        .iter()
        .map(|m| (Plus, m.label.as_str(), &m.amount))
        .collect();
    let dl_total = total(ex, &format!("Debt-like items ({year})"), &dl_terms)?;
    let dl = dl_total.value().map(|_| {
        dl_moves
            .iter()
            .map(|m| BridgeClaim {
                label: m.label.clone(),
                value: m.amount.value().unwrap_or_default(),
                measurement_basis: MeasurementBasis::BookValue,
                basis_note: None,
            })
            .collect::<Vec<_>>()
    });

    // Net financial position (R13): signed components with their maturities.
    let nfp = net_financial_position(
        &Financing {
            r: &r,
            year,
            fd: &fd,
            fd_node,
            sl: &sl,
            sl_node,
            sls: &sls,
            ffa: &ffa,
            dshares: &dshares,
            c4: &c4,
            op_cash: &op_cash,
            c3: rem(Source::CurrentFinancialAssets),
            hedging: hedging.as_ref(),
            moved: &moved,
        },
        ex,
    )?;
    let cash_terms = [(Plus, "C.IV", &c4), (Minus, "operating cash", &op_cash)];
    let source_terms = [
        (Plus, "equity", &equity),
        (Plus, "quasi-equity items", &q_total),
        (Plus, "net financial position", &nfp.total),
        (Plus, "debt-like items", &dl_total),
    ];
    let exact_sources = Partial::sum(&source_terms.map(|(s, _, p)| (s, p)))?;
    // R12 compares exact values, never the amounts shown (SPEC-0005 R64).
    match (tfi.exact(), exact_sources.exact()) {
        (Some(uses), Some(sources)) => {
            if !uses.compare(&sources).is_eq() {
                return Err(identity_error(&bs, &base, year, &uses, &sources)?);
            }
            // Both sides are outputs computed from every item of the year, not inputs, so the
            // relation names no pointer; its status counts the items taken as zero stated in the
            // conventions (D1, M2, R51), as the computation does.
            checks.map.insert(
                "funds_invested_equals_sources",
                checks::Check {
                    status: checks::CheckStatus::Reconciled,
                    pointers: Vec::new(),
                },
            );
        }
        _ => checks.not_checked("funds_invested_equals_sources", Vec::new()),
    }
    // R66: the sources equal the funds invested exactly, so total sources shows the amount of
    // total funds invested; the rounding difference is the line that makes its step add up.
    let Tied {
        total: total_sources,
        rounding_difference: sources_rounding,
    } = tied_total(ex, &format!("Total sources ({year})"), &source_terms, &tfi)?;
    let excess_cash = total(ex, &format!("Excess cash ({year})"), &cash_terms)?;

    // Current and non-current (R15).
    let cnc = current_non_current(
        &r,
        &bs,
        &CncItems {
            b: [&b1, &b2, &b3],
            c: [&c1, &c2, &c3, &c4],
            d: &d_sep,
            a: &a_sep,
            a_within: &a_within_v,
            provisions: &prov,
            severance: &tfr,
            payables: &payables,
            e: &e_sep,
        },
        year,
        ex,
    )?;

    let esma_lines = esma::statutory(
        input,
        i,
        year,
        &esma::Statutory {
            components: &nfp.components,
            operating_cash: of_kind(K::OperatingCash)
                .into_iter()
                .map(|m| (m.index, m.label.as_str(), &m.amount))
                .collect(),
            tax_instalments: of_kind(K::TaxInstalments)
                .into_iter()
                .map(|m| (m.index, m.label.as_str(), &m.amount, m.maturity))
                .collect(),
            shareholder_loans: &sl,
            shareholder_loans_beyond: &nfp.shareholder_loans_beyond,
            balance_sheet: (base.clone(), st.balance_sheet.is_some()),
            current_financial_assets_given: bs.current_financial_assets.is_some(),
            hedging_given: hedging.is_some(),
        },
        &nfp.total,
        &mut permits,
        ex,
    )?;
    let mut out = Outputs::new(permits);
    let (balance_sheet, current_non_current) = outputs(
        &mut out,
        Computed {
            statement: (&statement, given),
            ofa: &ofa,
            owc: &owc,
            twc: &twc,
            op_prov: &op_prov,
            ic: &ic,
            noa,
            noa_total: &noa_total,
            tfi: &tfi,
            equity: &equity,
            qe,
            q_total: &q_total,
            nfp,
            esma_lines,
            dl,
            dl_total: &dl_total,
            sources_rounding,
            total_sources: &total_sources,
            excess_cash: &excess_cash,
            cnc: &cnc,
            c1: &c1,
            c4: &c4,
        },
    );
    Ok(YearBody {
        balance_sheet,
        current_non_current,
        assignments,
        adjustments_applied: applied,
        checks: checks.map,
        not_computed: out.finish(),
        totals: tfi.exact().zip(total_sources.exact()),
    })
}

/// The amounts of a year that its outputs show, as computed by `statutory`.
struct Computed<'a> {
    /// The pointer of the balance sheet of the year and whether it is given (R52).
    statement: (&'a str, bool),
    ofa: &'a Partial,
    owc: &'a Partial,
    twc: &'a Partial,
    op_prov: &'a Partial,
    ic: &'a Partial,
    noa: Option<Vec<Line>>,
    noa_total: &'a Partial,
    tfi: &'a Partial,
    equity: &'a Partial,
    qe: Option<Vec<Line>>,
    q_total: &'a Partial,
    nfp: Nfp,
    esma_lines: Option<esma::Lines>,
    dl: Option<Vec<BridgeClaim>>,
    dl_total: &'a Partial,
    sources_rounding: Decimal,
    total_sources: &'a Partial,
    excess_cash: &'a Partial,
    cnc: &'a CurrentNonCurrentAmounts,
    c1: &'a Partial,
    c4: &'a Partial,
}

/// The reclassified balance sheet and the current and non-current view of a year, with an
/// entry in `not_computed` for every output that is not computed (R6, R52).
fn outputs(out: &mut Outputs, v: Computed) -> (BalanceSheet, CurrentNonCurrent) {
    let (statement, given) = v.statement;
    let absent = |p: &Partial| super::partial::of_statement(given, statement, p);
    let bsb = "balance_sheet";
    let cncb = "current_non_current";
    let balance_sheet = BalanceSheet {
        operating: OperatingBlock {
            operating_fixed_assets: out.amount(bsb, "operating/operating_fixed_assets", v.ofa),
            operating_working_capital: out.amount(
                bsb,
                "operating/operating_working_capital",
                v.owc,
            ),
            trade_working_capital: out.amount(bsb, "operating/trade_working_capital", v.twc),
            operating_provisions: out.amount(bsb, "operating/operating_provisions", v.op_prov),
            invested_capital: out.amount(bsb, "operating/invested_capital", v.ic),
        },
        non_operating_assets: out.list(
            bsb,
            "non_operating_assets",
            v.noa.filter(|_| given),
            &absent(v.noa_total),
        ),
        non_operating_assets_total: out.amount(
            bsb,
            "non_operating_assets_total",
            &absent(v.noa_total),
        ),
        total_funds_invested: out.amount(bsb, "total_funds_invested", v.tfi),
        sources: Sources {
            equity: out.amount(bsb, "sources/equity", v.equity),
            quasi_equity_items: out.list(
                bsb,
                "sources/quasi_equity_items",
                v.qe.filter(|_| given),
                &absent(v.q_total),
            ),
            quasi_equity_items_total: out.amount(
                bsb,
                "sources/quasi_equity_items_total",
                &absent(v.q_total),
            ),
            net_financial_position: NetFinancialPositionBlock {
                position: out.list(
                    bsb,
                    "sources/net_financial_position/position",
                    v.nfp.position,
                    &v.nfp.total,
                ),
                total: out.amount(bsb, "sources/net_financial_position/total", &v.nfp.total),
                current: out.amount(
                    bsb,
                    "sources/net_financial_position/current",
                    &v.nfp.current,
                ),
                non_current: out.amount(
                    bsb,
                    "sources/net_financial_position/non_current",
                    &v.nfp.non_current,
                ),
                composition: out.list(
                    bsb,
                    "sources/net_financial_position/composition",
                    v.nfp.composition,
                    &v.nfp.total,
                ),
                esma_view: v.esma_lines.and_then(|l| l.output(out)),
            },
            debt_like_items: out.list(
                bsb,
                "sources/debt_like_items",
                v.dl.filter(|_| given),
                &absent(v.dl_total),
            ),
            debt_like_items_total: out.amount(
                bsb,
                "sources/debt_like_items_total",
                &absent(v.dl_total),
            ),
            rounding_difference: v.sources_rounding,
            total_sources: out.amount(bsb, "sources/total_sources", v.total_sources),
        },
        excess_cash: out.amount(bsb, "excess_cash", v.excess_cash),
    };
    let current_non_current = CurrentNonCurrent {
        fixed_assets: out.amount(cncb, "fixed_assets", &v.cnc.fixed),
        current_assets: out.amount(cncb, "current_assets", &v.cnc.current),
        inventories: out.amount(cncb, "inventories", v.c1),
        cash: out.amount(cncb, "cash", v.c4),
        total_assets: out.amount(cncb, "total_assets", &v.cnc.total_assets),
        current_liabilities: out.amount(cncb, "current_liabilities", &v.cnc.current_liabilities),
        non_current_liabilities: out.amount(
            cncb,
            "non_current_liabilities",
            &v.cnc.non_current_liabilities,
        ),
    };
    (balance_sheet, current_non_current)
}

/// The treatments of financial fixed assets and of shareholder loans in year `i`, each with the
/// pointer of where it is chosen: the override of the year, else the treatment of the request
/// (R8, R9).
fn treatments(input: &ReorganiseInput, i: usize) -> ((Choice, String), (Choice, String)) {
    let y = &input.years[i];
    let ffa_choice = match y
        .treatment_overrides
        .as_ref()
        .and_then(|o| o.financial_fixed_assets.as_ref())
    {
        Some(FinancialFixedAssetsOverride::Destination(d)) => (
            Choice::Whole(ffa_destination(*d)),
            format!("/years/{i}/treatment_overrides/financial_fixed_assets"),
        ),
        Some(FinancialFixedAssetsOverride::Split(parts)) => (
            Choice::Split(
                parts
                    .iter()
                    .map(|p| SplitPart {
                        destination: ffa_destination(p.destination),
                        label: p.label.clone(),
                        amount: p.amount,
                        maturity: None,
                    })
                    .collect(),
            ),
            format!("/years/{i}/treatment_overrides/financial_fixed_assets"),
        ),
        None => (
            input
                .treatments
                .financial_fixed_assets
                .map_or(Choice::None, |d| Choice::Whole(ffa_destination(d))),
            "/treatments/financial_fixed_assets".to_owned(),
        ),
    };
    let sl_choice = match y
        .treatment_overrides
        .as_ref()
        .and_then(|o| o.shareholder_loans.as_ref())
    {
        Some(ShareholderLoansOverride::Destination(d)) => (
            Choice::Whole(sl_destination(*d)),
            format!("/years/{i}/treatment_overrides/shareholder_loans"),
        ),
        Some(ShareholderLoansOverride::Split(parts)) => (
            Choice::Split(
                parts
                    .iter()
                    .map(|p| SplitPart {
                        destination: sl_destination(p.destination),
                        label: p.label.clone(),
                        amount: p.amount,
                        maturity: Some(p.maturity()),
                    })
                    .collect(),
            ),
            format!("/years/{i}/treatment_overrides/shareholder_loans"),
        ),
        None => (
            input
                .treatments
                .shareholder_loans
                .map_or(Choice::None, |d| Choice::Whole(sl_destination(d))),
            "/treatments/shareholder_loans".to_owned(),
        ),
    };
    (ffa_choice, sl_choice)
}

/// The items of a year that the net financial position reads (R13).
struct Financing<'a> {
    r: &'a Reader,
    year: &'a str,
    fd: &'a Partial,
    fd_node: Option<&'a WithMaturity>,
    sl: &'a Partial,
    sl_node: Option<&'a WithMaturity>,
    sls: &'a [Share],
    ffa: &'a [Share],
    dshares: &'a [Share],
    c4: &'a Partial,
    op_cash: &'a Partial,
    /// What remains of current financial assets C.III after the adjustments.
    c3: Partial,
    hedging: Option<&'a Partial>,
    moved: &'a [Moved],
}

/// The net financial position of a year: its components, totals and outputs (R13).
struct Nfp {
    components: Vec<Component>,
    shareholder_loans_beyond: Partial,
    total: Partial,
    current: Partial,
    non_current: Partial,
    position: Option<NetFinancialPosition>,
    composition: Option<Vec<NfpComponent>>,
}

/// The net financial position of a year (R13): signed components with their maturities, the
/// steps of gross debt, cash, current and non-current parts and the total.
fn net_financial_position(f: &Financing, ex: &mut Explain) -> Result<Nfp> {
    let mut comps: Vec<Component> = Vec::new();
    let fd_beyond = if f.fd.is_known() {
        f.r.beyond(f.fd_node, "payables/financial_debt")
    } else {
        f.fd.clone()
    };
    comps.push(Component::split(
        "Financial debt (D)",
        f.r.p("payables/financial_debt"),
        f.fd,
        &fd_beyond,
        EsmaLine::FinancialDebt,
    )?);
    let sl_beyond = if f.sl.is_known() {
        f.r.beyond(f.sl_node, "payables/shareholder_loans")
    } else {
        f.sl.clone()
    };
    for s in f
        .sls
        .iter()
        .filter(|s| s.destination == Destination::NetFinancialPositionGrossDebt)
    {
        let beyond = s.beyond.clone().unwrap_or_else(|| sl_beyond.clone());
        comps.push(Component::split(
            &s.label,
            f.r.p("payables/shareholder_loans"),
            &s.amount,
            &beyond,
            EsmaLine::Declared(Item::ShareholderLoans),
        )?);
    }
    let cash_terms = [(Plus, "C.IV", f.c4), (Minus, "operating cash", f.op_cash)];
    let cash_nfp = total(ex, &format!("Cash ({})", f.year), &cash_terms)?;
    comps.push(Component::current(
        "Cash (C.IV)",
        f.r.p("cash"),
        &cash_nfp.negated()?,
        EsmaLine::Cash,
    ));
    let mut other: Vec<(String, Partial)> = Vec::new();
    let neg_c3 = f.c3.negated()?;
    other.push(("Current financial assets (C.III)".into(), neg_c3.clone()));
    comps.push(Component::current(
        "Current financial assets (C.III)",
        f.r.p("current_financial_assets"),
        &neg_c3,
        EsmaLine::OtherCurrentFinancialAssets,
    ));
    if let Some(h) = f.hedging {
        // R36: their own current component (D3); the total is the same as without the input.
        const LABEL: &str = "Hedging derivative assets within C.III";
        let neg = h.negated()?;
        other.push((LABEL.into(), neg.clone()));
        comps.push(Component::current(
            LABEL,
            f.r.p(checks::HEDGING),
            &neg,
            EsmaLine::Outside(Reconciling::HedgingDerivativeAssets),
        ));
    }
    for m in f.moved.iter().filter(|m| m.kind == K::FinancialReceivable) {
        let neg = m.amount.negated()?;
        other.push((m.label.clone(), neg.clone()));
        let at = format!("/adjustments/{}", m.index);
        comps.push(match m.maturity {
            Some(Maturity::WithinOneYear) => {
                Component::current(&m.label, at, &neg, EsmaLine::OtherCurrentFinancialAssets)
            }
            _ => Component::non_current(
                &m.label,
                at,
                &neg,
                EsmaLine::Outside(Reconciling::FinancialReceivable),
            ),
        });
    }
    for s in f
        .ffa
        .iter()
        .filter(|s| s.destination == Destination::NetFinancialPositionOtherFinancialAsset)
    {
        let neg = s.amount.negated()?;
        other.push((s.label.clone(), neg.clone()));
        comps.push(Component::non_current(
            &s.label,
            f.r.p("financial_fixed_assets"),
            &neg,
            EsmaLine::Outside(Reconciling::FinancialFixedAssets),
        ));
    }
    for s in f
        .dshares
        .iter()
        .filter(|s| s.destination == Destination::NetFinancialPositionOtherFinancialLiability)
    {
        other.push((s.label.clone(), s.amount.clone()));
        comps.push(Component::non_current(
            &s.label,
            f.r.p("provisions/of_which_derivative_liabilities"),
            &s.amount,
            EsmaLine::Declared(Item::DerivativeLiabilities),
        ));
    }
    for m in f.moved {
        let at = format!("/adjustments/{}", m.index);
        match m.kind {
            K::AccruedInterest => {
                other.push((m.label.clone(), m.amount.clone()));
                comps.push(Component::current(
                    &m.label,
                    at,
                    &m.amount,
                    EsmaLine::Declared(Item::AccruedInterest),
                ));
            }
            K::NonCurrentTradePayables => {
                other.push((m.label.clone(), m.amount.clone()));
                comps.push(Component::non_current(
                    &m.label,
                    at,
                    &m.amount,
                    EsmaLine::NonCurrentTradePayables,
                ));
            }
            K::IntercompanyFinancing => {
                // R26, R27: gross debt with its maturity, sourced at the amount of the entry.
                let at = format!("{at}/amount");
                let line = EsmaLine::Declared(Item::IntercompanyFinancing);
                comps.push(match m.maturity {
                    Some(Maturity::WithinOneYear) => {
                        Component::current(&m.label, at, &m.amount, line)
                    }
                    _ => Component::non_current(&m.label, at, &m.amount, line),
                });
            }
            K::Lease => {
                // R21, P3: the lease liability, gross debt with its current part
                // (ESMA32-382-1138 paragraph 180).
                let current = Partial::Known(m.current.unwrap_or_default());
                comps.push(Component {
                    label: m.label.clone(),
                    source: at,
                    amount: m.amount.clone(),
                    non_current: Partial::sum(&[(Plus, &m.amount), (Minus, &current)])?,
                    current,
                    esma: EsmaLine::FinancialDebt,
                });
            }
            _ => {}
        }
    }
    let mut gross_terms: Vec<(Sign, &str, &Partial)> = vec![(Plus, "Financial debt (D)", f.fd)];
    gross_terms.extend(
        f.sls
            .iter()
            .filter(|s| s.destination == Destination::NetFinancialPositionGrossDebt)
            .map(|s| (Plus, s.label.as_str(), &s.amount)),
    );
    gross_terms.extend(
        f.moved
            .iter()
            .filter(|m| matches!(m.kind, K::Lease | K::IntercompanyFinancing))
            .map(|m| (Plus, m.label.as_str(), &m.amount)),
    );
    let gross = total(ex, &format!("Gross debt ({})", f.year), &gross_terms)?;
    let nfp_total = Partial::plus_all(comps.iter().map(|c| &c.amount))?;
    let parts = |part: fn(&Component) -> &Partial| -> Vec<(Sign, &str, &Partial)> {
        comps
            .iter()
            .map(|c| (Plus, c.label.as_str(), part(c)))
            .collect()
    };
    let nfp_current = total(
        ex,
        &format!("Net financial position, current ({})", f.year),
        &parts(|c| &c.current),
    )?;
    let nfp_non_current = total(
        ex,
        &format!("Net financial position, non-current ({})", f.year),
        &parts(|c| &c.non_current),
    )?;
    let (position, composition, nfp_total) = match nfp_total.exact() {
        Some(exact) => {
            let position = NetFinancialPosition {
                gross_debt: gross.value().unwrap_or_default(),
                cash: cash_nfp.value().unwrap_or_default(),
                other_items: Some(
                    other
                        .iter()
                        .map(|(name, a)| NfpItem {
                            name: name.clone(),
                            amount: a.value().unwrap_or_default(),
                        })
                        .collect(),
                ),
            };
            // R13: the total is the SPEC-0007 function's, so AC8 holds by construction. Its
            // steps restate gross debt and cash "as given"; here they were computed above with
            // their parts substituted, so only the other items and the total are kept.
            let mut scratch = Explain::new("");
            let shown = position.total(&mut scratch, f.year)?;
            // The position and the composition hold the same amounts: compared on exact
            // values (R64, R65), gross debt − cash + the other items against the sum of the
            // components. The total shown is the one of the position as shown, the exact sum
            // of its lines rounded once (the totals rule), with the exact value beside it.
            let mut lines = vec![(Plus, &gross), (Minus, &cash_nfp)];
            lines.extend(other.iter().map(|(_, amount)| (Plus, amount)));
            let composed = Partial::sum(&lines)?.exact();
            if !composed.is_some_and(|c| c.compare(&exact).is_eq()) {
                return Err(FairmarkError::Internal(
                    "statements: net financial position differs from its composition",
                ));
            }
            for mut step in scratch.steps {
                if step.label.starts_with("Gross debt") || step.label.starts_with("Cash") {
                    continue;
                }
                if step.label.starts_with("Other item") {
                    step.formula = "as assigned, signed for the net financial position (an asset \
                                    is negative)"
                        .to_owned();
                }
                ex.steps.push(step);
            }
            let composition = comps
                .iter()
                .map(|c| NfpComponent {
                    label: c.label.clone(),
                    source: c.source.clone(),
                    amount: c.amount.value().unwrap_or_default(),
                    current: c.current.value(),
                    non_current: c.non_current.value(),
                })
                .collect();
            (
                Some(position),
                Some(composition),
                Partial::Summed(shown, exact),
            )
        }
        None => (None, None, nfp_total),
    };
    Ok(Nfp {
        components: comps,
        shareholder_loans_beyond: sl_beyond,
        total: nfp_total,
        current: nfp_current,
        non_current: nfp_non_current,
        position,
        composition,
    })
}

/// The aggregates of a statutory balance sheet as read and assigned, for the assignment steps.
struct Given<'a> {
    a_sep: &'a Partial,
    a_within: Option<Decimal>,
    a_within_v: &'a Partial,
    b1: &'a Partial,
    b2: &'a Partial,
    ffa: &'a [Share],
    ffa_analyst: bool,
    c1: &'a Partial,
    c2_op: &'a Partial,
    c3: &'a Partial,
    c4: &'a Partial,
    d_sep: &'a Partial,
    eq: &'a Partial,
    prov_rest: &'a Partial,
    dshares: &'a [Share],
    deriv_analyst: bool,
    tfr: &'a Partial,
    fd_taken_as_zero: bool,
    fd: &'a Partial,
    sls: &'a [Share],
    sl_taken_as_zero: bool,
    sl_analyst: bool,
    pay_rest: &'a Partial,
    e_sep: &'a Partial,
    e_within: Option<Decimal>,
    e_within_v: &'a Partial,
}

/// R11: every aggregate given, with its destination and origin, one step each, in the order of
/// art. 2424.
fn assignments(
    r: &Reader,
    bs: &StatutoryBalanceSheet,
    g: &Given,
    year: &str,
    ex: &mut Explain,
) -> Vec<Assignment> {
    let Given {
        a_sep,
        a_within,
        a_within_v,
        b1,
        b2,
        ffa,
        ffa_analyst,
        c1,
        c2_op,
        c3,
        c4,
        d_sep,
        eq,
        prov_rest,
        dshares,
        deriv_analyst,
        tfr,
        fd_taken_as_zero,
        fd,
        sls,
        sl_taken_as_zero,
        sl_analyst,
        pay_rest,
        e_sep,
        e_within,
        e_within_v,
    } = *g;
    let mut assignments = Vec::new();
    let mut assign = |ex: &mut Explain,
                      reference: &'static str,
                      pointer: String,
                      amount: &Partial,
                      destination: Destination,
                      origin: Origin| {
        if let Some(v) = amount.value() {
            ex.step(
                format!(
                    "Assignment ({year}): {reference} to {} ({})",
                    destination.id(),
                    origin.id()
                ),
                format!("`{pointer}` = {v}", v = text(v)),
                v,
            );
            assignments.push(Assignment {
                reference,
                aggregate: pointer,
                amount: v,
                destination,
                origin,
            });
        }
    };
    let mapping = Origin::Mapping;
    let origin_of = |analyst: bool| {
        if analyst {
            Origin::Analyst
        } else {
            Origin::Mapping
        }
    };
    if bs.subscribed_capital_unpaid.is_some() {
        assign(
            ex,
            "assets A",
            r.p("subscribed_capital_unpaid"),
            a_sep,
            Destination::DeductedFromEquity,
            mapping,
        );
    }
    if a_within.is_some() {
        assign(
            ex,
            "assets A within C.II",
            r.p("receivables/subscribed_capital_unpaid"),
            a_within_v,
            Destination::DeductedFromEquity,
            mapping,
        );
    }
    assign(
        ex,
        "B.I",
        r.p("intangible_assets"),
        b1,
        Destination::OperatingFixedAssets,
        mapping,
    );
    assign(
        ex,
        "B.II",
        r.p("tangible_assets"),
        b2,
        Destination::OperatingFixedAssets,
        mapping,
    );
    for s in ffa {
        assign(
            ex,
            "B.III",
            r.p("financial_fixed_assets"),
            &s.amount,
            s.destination,
            origin_of(ffa_analyst),
        );
    }
    assign(
        ex,
        "C.I",
        r.p("inventories"),
        c1,
        Destination::OperatingWorkingCapital,
        mapping,
    );
    assign(
        ex,
        "C.II",
        r.p("receivables"),
        c2_op,
        Destination::OperatingWorkingCapital,
        mapping,
    );
    assign(
        ex,
        "C.III",
        r.p("current_financial_assets"),
        c3,
        Destination::NetFinancialPositionOtherFinancialAsset,
        mapping,
    );
    assign(
        ex,
        "C.IV",
        r.p("cash"),
        c4,
        Destination::NetFinancialPositionCash,
        mapping,
    );
    if bs.prepayments_and_accrued_income.is_some() {
        assign(
            ex,
            "assets D",
            r.p("prepayments_and_accrued_income"),
            d_sep,
            Destination::OperatingWorkingCapital,
            mapping,
        );
    }
    assign(
        ex,
        "liabilities A",
        r.p("equity"),
        eq,
        Destination::Equity,
        mapping,
    );
    assign(
        ex,
        "liabilities B",
        r.p("provisions"),
        prov_rest,
        Destination::OperatingProvisions,
        mapping,
    );
    for s in dshares {
        assign(
            ex,
            "liabilities B, derivatives",
            r.p("provisions/of_which_derivative_liabilities"),
            &s.amount,
            s.destination,
            origin_of(deriv_analyst),
        );
    }
    assign(
        ex,
        "liabilities C",
        r.p("employee_severance_indemnity"),
        tfr,
        Destination::OperatingProvisions,
        mapping,
    );
    if !fd_taken_as_zero {
        assign(
            ex,
            "liabilities D, financial debt",
            r.p("payables/financial_debt"),
            fd,
            Destination::NetFinancialPositionGrossDebt,
            mapping,
        );
    }
    for s in sls.iter().filter(|_| !sl_taken_as_zero) {
        assign(
            ex,
            "liabilities D, shareholder loans",
            r.p("payables/shareholder_loans"),
            &s.amount,
            s.destination,
            origin_of(sl_analyst),
        );
    }
    assign(
        ex,
        "liabilities D, remainder",
        r.p("payables"),
        pay_rest,
        Destination::OperatingWorkingCapital,
        mapping,
    );
    if bs.accruals_and_deferred_income.is_some() {
        assign(
            ex,
            "liabilities E",
            r.p("accruals_and_deferred_income"),
            e_sep,
            Destination::OperatingWorkingCapital,
            mapping,
        );
    }
    if e_within.is_some() {
        assign(
            ex,
            "liabilities E within D",
            r.p("payables/accruals_and_deferred_income"),
            e_within_v,
            Destination::OperatingWorkingCapital,
            mapping,
        );
    }
    assignments
}

/// What applying the balance sheet adjustments of a year reads.
struct Applying<'a> {
    input: &'a ReorganiseInput,
    i: usize,
    bs: &'a StatutoryBalanceSheet,
    r: &'a Reader,
    checks: &'a Checks,
    year: &'a str,
}

/// The balance sheet adjustments of year `i`, in the order given (R10, R21, R26): each takes at
/// most what remains in its source (`FM-E026` otherwise); a source missing leaves the part moved
/// missing, and a convention says so (R56). Returns the parts moved and the lease restatements.
fn apply_adjustments(
    ctx: Applying,
    remaining: &mut BTreeMap<Source, Partial>,
    group: &mut GroupLines,
    applied: &mut Vec<AppliedAdjustment>,
    ex: &mut Explain,
    notes: &mut Notes,
) -> Result<(Vec<Moved>, Vec<LeaseMove>)> {
    let year = ctx.year;
    let mut moved = Vec::new();
    let mut leases: Vec<LeaseMove> = Vec::new();
    for (k, adj) in ctx.input.adjustments_of(ctx.i) {
        if let Adjustment::IntercompanyFinancing(a) = adj {
            let took = intercompany(
                remaining,
                ctx.checks,
                group,
                (k, adj, a),
                ctx.bs.payables.as_deref(),
                ctx.r,
                year,
                ex,
                notes,
                applied,
            )?;
            moved.push(Moved {
                index: k,
                kind: adj.kind(),
                label: adj.label().to_owned(),
                amount: took,
                maturity: Some(a.maturity),
                current: None,
            });
            continue;
        }
        if let Adjustment::Lease(la) = adj {
            // R21, balance sheet side: the prepayment leaves assets D (the separate line when
            // given, otherwise the part presented within C.II, which also leaves C.II); the
            // asset joins operating fixed assets, the liability the net financial position, and
            // asset − liability − prepayment is the equity effect.
            let at = format!("/adjustments/{k}");
            let mut take_from = |source: Source| {
                take(
                    remaining,
                    ctx.checks,
                    source,
                    la.prepayment,
                    (k, adj.label(), format!("{at}/prepayment")),
                    ctx.r,
                )
            };
            let (prepayment, prepayment_source) = if la.prepayment.is_zero() {
                (Partial::ZERO, None)
            } else if ctx.bs.prepayments_and_accrued_income.is_none()
                && ctx
                    .bs
                    .receivables
                    .as_ref()
                    .is_some_and(|n| n.prepayments_and_accrued_income.is_some())
            {
                let p = take_from(Source::PrepaymentsWithin)?;
                if p.is_known() {
                    take_from(Source::Receivables)?;
                }
                (p, Some(Source::PrepaymentsWithin))
            } else {
                (take_from(Source::Prepayments)?, Some(Source::Prepayments))
            };
            let asset = Partial::Known(la.asset);
            let effect = total(
                ex,
                &format!(
                    "Lease equity effect, adjustment {k} '{}' ({year})",
                    adj.label()
                ),
                &[
                    (Plus, "right-of-use asset", &asset),
                    (Minus, "lease liability", &Partial::Known(la.liability)),
                    (Minus, "prepayment removed", &prepayment),
                ],
            )?;
            let equity_now = remaining[&Source::Equity].clone();
            remaining.insert(
                Source::Equity,
                Partial::sum(&[(Plus, &equity_now), (Plus, &effect)])?,
            );
            let mut line = |line: AdjustmentLine, amount: &Partial, source: String, target| {
                if let Some(v) = amount.value() {
                    ex.step(
                        format!(
                            "Adjustment {k} lease '{}' ({year}): {} to {}",
                            adj.label(),
                            line.id(),
                            Destination::id(target)
                        ),
                        format!("as given; reason: {}", adj.reason()),
                        v,
                    );
                    applied.push(AppliedAdjustment::new(
                        k,
                        adj,
                        v,
                        source,
                        target,
                        Some(line),
                    ));
                }
            };
            line(
                AdjustmentLine::Asset,
                &asset,
                format!("{at}/asset"),
                Destination::OperatingFixedAssets,
            );
            line(
                AdjustmentLine::Liability,
                &Partial::Known(la.liability),
                format!("{at}/liability"),
                Destination::NetFinancialPositionGrossDebt,
            );
            if let Some(source) = prepayment_source {
                line(
                    AdjustmentLine::Prepayment,
                    &prepayment,
                    ctx.r.p(source.key()),
                    Destination::Equity,
                );
            }
            line(
                AdjustmentLine::EquityEffect,
                &effect,
                at.clone(),
                Destination::Equity,
            );
            if !prepayment.is_known() {
                notes.convention(format!(
                    "adjustment {k} '{}' not applied to {year}: {}; the outputs it reaches are \
                     not computed",
                    adj.label(),
                    source_not_available(&ctx.r.p(Source::Prepayments.key()), &prepayment)
                ));
            }
            moved.push(Moved {
                index: k,
                kind: adj.kind(),
                label: adj.label().to_owned(),
                amount: Partial::Known(la.liability),
                maturity: None,
                current: Some(la.liability_current),
            });
            leases.push(LeaseMove {
                label: adj.label().to_owned(),
                asset,
                effect,
            });
            continue;
        }
        // The income statement kinds are applied with the income statement.
        let Some((source, target, maturity)) = route(adj) else {
            continue;
        };
        let Some(amount) = adj.amount() else {
            continue;
        };
        let rem = remaining
            .get(&source)
            .cloned()
            .ok_or(FairmarkError::Internal(
                "statements: unknown adjustment source",
            ))?;
        let took = match rem.value() {
            Some(_) => {
                take(
                    remaining,
                    ctx.checks,
                    source,
                    amount,
                    (k, adj.label(), format!("/adjustments/{k}/amount")),
                    ctx.r,
                )?;
                ex.step(
                    format!(
                        "Adjustment {k} {} '{}' ({year}): {} to {}",
                        adj.kind().id(),
                        adj.label(),
                        source.key(),
                        target.id()
                    ),
                    format!("as given; reason: {}", adj.reason()),
                    amount,
                );
                applied.push(AppliedAdjustment::new(
                    k,
                    adj,
                    amount,
                    ctx.r.p(source.key()),
                    target,
                    None,
                ));
                Partial::Known(amount)
            }
            None => {
                notes.convention(format!(
                    "adjustment {k} '{}' not applied to {year}: {}; the outputs it reaches are \
                     not computed",
                    adj.label(),
                    source_not_available(&ctx.r.p(source.key()), &rem)
                ));
                rem
            }
        };
        moved.push(Moved {
            index: k,
            kind: adj.kind(),
            label: adj.label().to_owned(),
            amount: took,
            maturity,
            current: None,
        });
    }
    Ok((moved, leases))
}

/// The items of a statutory balance sheet that the current and non-current block reads (R15).
struct CncItems<'a> {
    /// B.I, B.II, B.III.
    b: [&'a Partial; 3],
    /// C.I, C.II, C.III, C.IV.
    c: [&'a Partial; 4],
    /// Assets D as a separate line.
    d: &'a Partial,
    /// Item A as a separate line, and within C.II.
    a: &'a Partial,
    a_within: &'a Partial,
    /// Provisions B, the employee severance indemnity C and payables D, in total.
    provisions: &'a Partial,
    severance: &'a Partial,
    payables: &'a Partial,
    /// Liabilities E as a separate line.
    e: &'a Partial,
}

/// The amounts of the current and non-current block of a statutory year (R15).
struct CurrentNonCurrentAmounts {
    fixed: Partial,
    current: Partial,
    total_assets: Partial,
    current_liabilities: Partial,
    non_current_liabilities: Partial,
}

/// R15, R55: the current and non-current block from the statutory split of C.II and D, read as
/// twelve months, and the parts beyond one year of B, C, assets D and liabilities E, given or by
/// the rule; each total with its steps, and every way to compute it when it is not computed.
fn current_non_current(
    r: &Reader,
    bs: &StatutoryBalanceSheet,
    items: &CncItems,
    year: &str,
    ex: &mut Explain,
) -> Result<CurrentNonCurrentAmounts> {
    let [b1, b2, b3] = items.b;
    let [c1, c2, c3, c4] = items.c;
    let (d_sep, e_sep, a_sep, a_within_v) = (items.d, items.e, items.a, items.a_within);
    let (prov, tfr, payables) = (items.provisions, items.severance, items.payables);
    let rec_b = r.beyond(bs.receivables.as_deref(), "receivables");
    let pay_b = r.beyond(bs.payables.as_deref(), "payables");
    let d_b = r.beyond_or(bs.prepayments_and_accrued_income.as_deref(), d_sep, false);
    let e_b = r.beyond_or(bs.accruals_and_deferred_income.as_deref(), e_sep, false);
    let prov_nc = r.beyond_or(bs.provisions.as_deref(), prov, true);
    let tfr_nc = r.beyond_or(bs.employee_severance_indemnity.as_deref(), tfr, true);
    // Review of PR 1 (item 10): totals given (B, C, total assets) stand in for their
    // components; R7 has checked them against the components when both are given.
    let b_given = bs.fixed_assets.map(Partial::Known);
    let mut fixed_terms: Vec<(Sign, &str, &Partial)> = match &b_given {
        Some(b) => vec![(Plus, "total B", b)],
        None => vec![(Plus, "B.I", b1), (Plus, "B.II", b2), (Plus, "B.III", b3)],
    };
    fixed_terms.extend([
        (Plus, "C.II beyond one year", &rec_b),
        (Plus, "assets D beyond one year", &d_b),
    ]);
    let fixed = total(ex, &format!("Non-current assets ({year})"), &fixed_terms)?;
    let c_given = bs.current_assets.map(Partial::Known);
    let mut current_terms: Vec<(Sign, &str, &Partial)> = match &c_given {
        Some(c) => vec![(Plus, "total C", c)],
        None => vec![
            (Plus, "C.I", c1),
            (Plus, "C.II", c2),
            (Plus, "C.III", c3),
            (Plus, "C.IV", c4),
        ],
    };
    current_terms.extend([
        (Minus, "C.II beyond one year", &rec_b),
        (Minus, "assets A within C.II", a_within_v),
        (Plus, "assets D", d_sep),
        (Minus, "assets D beyond one year", &d_b),
    ]);
    let current = total(ex, &format!("Current assets ({year})"), &current_terms)?;
    let cur_liab = total(
        ex,
        &format!("Current liabilities ({year})"),
        &[
            (Plus, "provisions B", prov),
            (Minus, "provisions B non-current", &prov_nc),
            (Plus, "employee severance indemnity C", tfr),
            (Minus, "employee severance indemnity C non-current", &tfr_nc),
            (Plus, "payables D", payables),
            (Minus, "payables D beyond one year", &pay_b),
            (Plus, "liabilities E", e_sep),
            (Minus, "liabilities E beyond one year", &e_b),
        ],
    )?;
    let nc_liab = total(
        ex,
        &format!("Non-current liabilities ({year})"),
        &[
            (Plus, "provisions B non-current", &prov_nc),
            (Plus, "employee severance indemnity C non-current", &tfr_nc),
            (Plus, "payables D beyond one year", &pay_b),
            (Plus, "liabilities E beyond one year", &e_b),
        ],
    )?;
    let ta_given = bs.total_assets.map(Partial::Known);
    let total_assets = total(
        ex,
        &format!("Total assets less subscribed capital unpaid ({year})"),
        &match &ta_given {
            Some(ta) => vec![
                (Plus, "total assets", ta),
                (Minus, "assets A", a_sep),
                (Minus, "assets A within C.II", a_within_v),
            ],
            // B + C + D − A within C.II: the parts beyond one year of C.II and D cancel out, so
            // the total does not wait for them (audit F of review round 2), and equals the
            // total given less item A whenever both exist.
            None => {
                let mut terms = match &b_given {
                    Some(b) => vec![(Plus, "total B", b)],
                    None => vec![(Plus, "B.I", b1), (Plus, "B.II", b2), (Plus, "B.III", b3)],
                };
                match &c_given {
                    Some(c) => terms.push((Plus, "total C", c)),
                    None => terms.extend([
                        (Plus, "C.I", c1),
                        (Plus, "C.II", c2),
                        (Plus, "C.III", c3),
                        (Plus, "C.IV", c4),
                    ]),
                }
                terms.extend([
                    (Plus, "assets D", d_sep),
                    (Minus, "assets A within C.II", a_within_v),
                ]);
                terms
            }
        },
    )?;
    // SPEC-0014 audit N1: a total of the block not computed lists every way to compute it, the
    // total given (B, C, total assets) first, then its components. Only what is missing
    // changes; the amounts and their steps are those above.
    let b_way = match &b_given {
        Some(b) => b.clone(),
        None => Partial::or_derived(
            &Partial::lacking(r.p("fixed_assets")),
            &Partial::plus_all([b1, b2, b3])?,
        ),
    };
    let c_way = match &c_given {
        Some(c) => c.clone(),
        None => Partial::or_derived(
            &Partial::lacking(r.p("current_assets")),
            &Partial::plus_all([c1, c2, c3, c4])?,
        ),
    };
    let ways = |amount: Partial, terms: &[(Sign, &Partial)]| -> Result<Partial> {
        Ok(if amount.is_known() {
            amount
        } else {
            Partial::sum(terms)?
        })
    };
    let fixed = ways(fixed, &[(Plus, &b_way), (Plus, &rec_b), (Plus, &d_b)])?;
    let current = ways(
        current,
        &[
            (Plus, &c_way),
            (Minus, &rec_b),
            (Minus, a_within_v),
            (Plus, d_sep),
            (Minus, &d_b),
        ],
    )?;
    let derived_assets = Partial::sum(&[
        (Plus, &b_way),
        (Plus, &c_way),
        (Plus, d_sep),
        (Minus, a_within_v),
    ])?;
    let total_assets = match ta_given {
        Some(_) => total_assets,
        None => ways(
            total_assets,
            &[(
                Plus,
                &Partial::or_derived(
                    &Partial::sum(&[
                        (Plus, &Partial::lacking(r.p("total_assets"))),
                        (Minus, a_sep),
                        (Minus, a_within_v),
                    ])?,
                    &derived_assets,
                ),
            )],
        )?,
    };
    Ok(CurrentNonCurrentAmounts {
        fixed,
        current,
        total_assets,
        current_liabilities: cur_liab,
        non_current_liabilities: nc_liab,
    })
}

/// R12 in the statutory form (M1): total funds invested differ from the sources. With every
/// item given, the identity follows from the relations of R7, so a difference is a defect
/// (`FM-E012`). Otherwise the items given do not balance once the separate lines taken as zero
/// are counted: `FM-E026` naming those lines. An "of which" part taken as none moves an amount
/// within one side and cannot cause the difference, so it is not named.
fn identity_error(
    bs: &StatutoryBalanceSheet,
    base: &str,
    year: &str,
    uses: &Exact,
    sources: &Exact,
) -> Result<FairmarkError> {
    let pointers: Vec<String> = TAKEN_AS_ZERO
        .iter()
        .filter(|row| row.separate_line && (row.applies)(bs))
        .map(|row| format!("{base}/{}", row.key))
        .collect();
    let zero: Vec<String> = pointers.iter().map(|p| format!("`{p}`")).collect();
    if zero.is_empty() {
        return Ok(FairmarkError::Internal(
            "statements: total funds invested differ from the sources",
        ));
    }
    Ok(FairmarkError::StatementsDoNotReconcile(Box::new(
        Reconciliation {
            left_name: format!(
                "total funds invested of the reorganised balance sheet ({year}), from the assets \
                 given"
            ),
            left: uses.decimal_text(),
            right_name: "the sources, from the liabilities and equity given".to_owned(),
            right: sources.decimal_text(),
            difference: uses.sub(sources).decimal_text(),
            fix: format!(
                "the assets and the liabilities and equity given do not balance with these items \
                 taken as zero: {}; an amount given differs, or one of these items taken as zero \
                 is not zero: correct the amount or give the item (R12, M1){}",
                zero.join(", "),
                totals_to_give(bs, base)
            ),
            pointers,
        },
    )))
}

/// R60 item 4 (nit N9): the totals of the balance sheet not given, whose relations of R7 would
/// locate the amount that differs, as the end of the fix of the `FM-E026` of R12; empty when
/// both are given.
fn totals_to_give(bs: &StatutoryBalanceSheet, base: &str) -> String {
    let missing: Vec<String> = [
        ("total_assets", bs.total_assets),
        (
            "total_liabilities_and_equity",
            bs.total_liabilities_and_equity,
        ),
    ]
    .iter()
    .filter(|(_, v)| v.is_none())
    .map(|(k, _)| format!("`{base}/{k}`"))
    .collect();
    if missing.is_empty() {
        String::new()
    } else {
        format!(
            "; give {}, whose relations of R7 locate the amount that differs",
            missing.join(" and ")
        )
    }
}

/// A component of the net financial position: its signed amount and maturities, and the line
/// of the ESMA table it enters (Appendix D), set here so that both views read one amount.
pub(crate) struct Component {
    pub label: String,
    pub source: String,
    pub amount: Partial,
    pub current: Partial,
    pub non_current: Partial,
    pub esma: EsmaLine,
}

impl Component {
    fn current(label: &str, source: String, amount: &Partial, esma: EsmaLine) -> Self {
        Self {
            label: label.to_owned(),
            source,
            amount: amount.clone(),
            current: amount.clone(),
            non_current: Partial::ZERO,
            esma,
        }
    }

    fn non_current(label: &str, source: String, amount: &Partial, esma: EsmaLine) -> Self {
        Self {
            label: label.to_owned(),
            source,
            amount: amount.clone(),
            current: Partial::ZERO,
            non_current: amount.clone(),
            esma,
        }
    }

    /// A loan split by its part beyond one year. A part never exists without its whole: while
    /// the loan is missing (for example, its treatment is not given), both parts are missing
    /// with the loan's pointers, even when the amount beyond one year is given (R6).
    fn split(
        label: &str,
        source: String,
        amount: &Partial,
        beyond: &Partial,
        esma: EsmaLine,
    ) -> Result<Self> {
        let non_current = if amount.is_known() {
            beyond.clone()
        } else {
            Partial::sum(&[(Plus, amount), (Plus, beyond)])?
        };
        Ok(Self {
            label: label.to_owned(),
            source,
            amount: amount.clone(),
            current: Partial::sum(&[(Plus, amount), (Minus, beyond)])?,
            non_current,
            esma,
        })
    }
}

/// Which source a balance sheet adjustment takes from, where it goes and its maturity; `None`
/// for the kinds applied elsewhere (`lease` above, `investing` and `non_recurring` with the
/// income statement).
fn route(adj: &Adjustment) -> Option<(Source, Destination, Option<Maturity>)> {
    Some(match adj {
        Adjustment::NonOperatingAsset(a) => (
            match a.aggregate {
                NonOperatingSource::IntangibleAssets => Source::IntangibleAssets,
                NonOperatingSource::TangibleAssets => Source::TangibleAssets,
                NonOperatingSource::Receivables => Source::Receivables,
                NonOperatingSource::CurrentFinancialAssets => Source::CurrentFinancialAssets,
            },
            Destination::NonOperatingAssets,
            None,
        ),
        Adjustment::FinancialReceivable(a) => (
            Source::Receivables,
            Destination::NetFinancialPositionOtherFinancialAsset,
            Some(a.maturity),
        ),
        Adjustment::OperatingCash(_) => (Source::Cash, Destination::OperatingWorkingCapital, None),
        Adjustment::AccruedInterest(_) => (
            Source::Accruals,
            Destination::NetFinancialPositionOtherFinancialLiability,
            Some(Maturity::WithinOneYear),
        ),
        Adjustment::TaxInstalments(a) => (
            Source::PayablesRemainder,
            Destination::DebtLikeItems,
            Some(a.maturity),
        ),
        Adjustment::NonCurrentTradePayables(_) => (
            Source::PayablesRemainder,
            Destination::NetFinancialPositionOtherFinancialLiability,
            Some(Maturity::BeyondOneYear),
        ),
        Adjustment::DebtLikeProvision(a) => (
            match a.aggregate {
                ProvisionSource::Provisions => Source::Provisions,
                ProvisionSource::EmployeeSeveranceIndemnity => Source::EmployeeSeveranceIndemnity,
            },
            Destination::DebtLikeItems,
            None,
        ),
        Adjustment::DividendsDeclared(_) => (Source::Equity, Destination::DebtLikeItems, None),
        Adjustment::Lease(_)
        | Adjustment::Investing(_)
        | Adjustment::NonRecurring(_)
        | Adjustment::IntercompanyFinancing(_) => return None,
    })
}

/// Moves `amount` out of what remains in `source` (R10): `FM-E026` when it is larger; the
/// source missing leaves the amount missing with its pointers. `who` is the adjustment's index,
/// label and the pointer of its amount.
fn take(
    remaining: &mut BTreeMap<Source, Partial>,
    checks: &Checks,
    source: Source,
    amount: Decimal,
    who: (usize, &str, String),
    r: &Reader,
) -> Result<Partial> {
    let rem = remaining
        .get(&source)
        .cloned()
        .ok_or(FairmarkError::Internal(
            "statements: unknown adjustment source",
        ))?;
    if !rem.is_known() {
        return Ok(rem);
    }
    // What remains is held exactly after each adjustment and compared exactly (issue #561); its
    // value shown in a refusal is rounded once.
    let taken = Side::new(
        format!("adjustment {} '{}'", who.0, who.1),
        vec![who.2],
        Some(amount),
    );
    // R36: C.III holding hedging derivative assets moves at most C.III less them, and the
    // error names both (review finding S4).
    let (name, pointers) = if source == Source::CurrentFinancialAssets && r.hedging {
        (
            "what remains of C.III less the hedging derivative assets within it",
            vec![r.p(source.key()), r.p(checks::HEDGING)],
        )
    } else {
        ("what remains in its source", vec![r.p(source.key())])
    };
    let remains = Side::of(name, pointers, &rem);
    if taken.exceeds(&remains) && !amount.is_zero() {
        return Err(checks.error(
            &taken,
            &remains,
            "an adjustment moves at most what remains in its source after the adjustments \
             listed before it (R10): lower the amount or check the source",
        )?);
    }
    remaining.insert(source, rem.less(amount)?);
    Ok(Partial::Known(amount))
}

/// R26: what remains of each line of payables to group companies, and the check of the entries
/// of the year against their lines.
#[derive(Default)]
struct GroupLines {
    left: BTreeMap<Counterparty, Partial>,
    pointers: Vec<String>,
    entries: usize,
    unchecked: bool,
}

impl GroupLines {
    /// `intercompany_financing_within_group_payables`, only for a year with an entry (R26).
    fn record(self, checks: &mut Checks) {
        if self.entries == 0 {
            return;
        }
        let status = if self.unchecked {
            checks::CheckStatus::NotChecked
        } else {
            checks::CheckStatus::Reconciled
        };
        checks.map.insert(
            INTERCOMPANY_CHECK,
            checks::Check {
                status,
                pointers: self.pointers,
            },
        );
    }
}

/// R26 item 2: the id of the check of an entry against the line it names.
const INTERCOMPANY_CHECK: &str = "intercompany_financing_within_group_payables";

/// R26, R27: an `intercompany_financing` entry moves its amount out of the remainder of
/// payables D (item 1, R10) and out of the line it names (item 2), into gross debt; its step,
/// its entry of `adjustments_applied` and, without the line, the convention.
#[allow(clippy::too_many_arguments)]
fn intercompany(
    remaining: &mut BTreeMap<Source, Partial>,
    checks: &Checks,
    group: &mut GroupLines,
    (k, adj, a): (usize, &Adjustment, &IntercompanyFinancingAdjustment),
    payables: Option<&Payables>,
    r: &Reader,
    year: &str,
    ex: &mut Explain,
    notes: &mut Notes,
    applied: &mut Vec<AppliedAdjustment>,
) -> Result<Partial> {
    let line = a.counterparty;
    let line_at = r.p(&format!("payables/{}", line.key()));
    let amount_at = format!("/adjustments/{k}/amount");
    let took = take(
        remaining,
        checks,
        Source::PayablesRemainder,
        a.amount,
        (k, adj.label(), amount_at.clone()),
        r,
    )?;
    group.entries += 1;
    group.pointers.extend([amount_at.clone(), line_at.clone()]);
    let line_left = match payables.and_then(|p| line.line(p)) {
        Some(given) => {
            // What remains of the line, exact after each entry (R64).
            let left = group
                .left
                .entry(line)
                .or_insert(Partial::Known(given))
                .clone();
            let entry = Side::new(
                format!("adjustment {k} '{}'", adj.label()),
                vec![amount_at],
                Some(a.amount),
            );
            let line_side = Side::of(
                format!(
                    "what remains of the payables to group companies {}",
                    line.reference()
                ),
                vec![line_at.clone()],
                &left,
            );
            if entry.exceeds(&line_side) {
                return Err(checks.error(
                    &entry,
                    &line_side,
                    "an intercompany financing moves at most what remains of the line it names \
                     after the entries listed before it (R26): lower the amount or check the line",
                )?);
            }
            let rest = left.less(a.amount)?;
            let shown = rest.value();
            group.left.insert(line, rest);
            shown
        }
        None => {
            group.unchecked = true;
            None
        }
    };
    let Some(remainder) = remaining[&Source::PayablesRemainder].value() else {
        notes.convention(format!(
            "adjustment {k} '{}' not applied to {year}: {}; the outputs it reaches are not \
             computed",
            adj.label(),
            source_not_available(
                &r.p(Source::PayablesRemainder.key()),
                &remaining[&Source::PayablesRemainder]
            )
        ));
        return Ok(took);
    };
    let (line_text, source) = match line_left {
        Some(v) => (format!("{} {}", line.reference(), text(v)), line_at),
        None => {
            // R26: stated only once the amount was checked against the remainder (finding S3);
            // the entry is then sourced at the remainder of payables D (R27).
            notes.convention(format!(
                "adjustment {k} '{}' ({year}): `{line_at}` is not given: the amount was checked \
                 against the remainder of payables D only (R26)",
                adj.label()
            ));
            (
                format!("{} not given", line.reference()),
                r.p(Source::PayablesRemainder.key()),
            )
        }
    };
    ex.step(
        format!(
            "Adjustment {k} intercompany_financing '{}' ({year}): {} part to net financial \
             position, gross debt, {}",
            adj.label(),
            line.reference(),
            a.maturity.id()
        ),
        format!(
            "as given; reason: {}; remaining: {line_text}, remainder of payables D {}",
            adj.reason(),
            text(remainder)
        ),
        a.amount,
    );
    applied.push(AppliedAdjustment::new(
        k,
        adj,
        a.amount,
        source,
        Destination::NetFinancialPositionGrossDebt,
        None,
    ));
    Ok(took)
}

fn ffa_destination(d: Ffa) -> Destination {
    match d {
        Ffa::Operating => Destination::OperatingFixedAssets,
        Ffa::NonOperating => Destination::NonOperatingAssets,
        Ffa::FinancialAsset => Destination::NetFinancialPositionOtherFinancialAsset,
    }
}

fn sl_destination(d: Sl) -> Destination {
    match d {
        Sl::FinancialDebt => Destination::NetFinancialPositionGrossDebt,
        Sl::QuasiEquity => Destination::QuasiEquityItems,
    }
}

fn deriv_destination(d: Deriv) -> Destination {
    match d {
        Deriv::FinancialLiability => Destination::NetFinancialPositionOtherFinancialLiability,
        Deriv::OperatingProvision => Destination::OperatingProvisions,
    }
}

/// The conventions of a statutory year that depend on what was given (R2, R8, R15): those of
/// R46 for each amount given as zero without its part beyond one year (R43), in the order of the
/// table of R43, with those of R50 in the place of items 1 and 2 for a part of payables D taken as
/// zero (R48). Shareholder loans given as zero are stated from their resolved shares `loans`,
/// only where an output reads their parts: the whole loans when their share is `financial_debt`,
/// each `financial_debt` part of a split whose amount is known (a zero loan needs no treatment,
/// R8, and has no row in the ESMA view, R30).
fn statutory_conventions(
    bs: &StatutoryBalanceSheet,
    loans: &[Share],
    year: &str,
    ex: &mut Explain,
) {
    const DEBT: &str = "financial debt (D.1, D.2, D.4, D.5)";
    const LOANS: &str = "shareholder loans (D.3)";
    // R60 item 2: the verb and the possessive agree with the item, plural for every item but
    // financial debt, the employee severance indemnity, a part of the loans and a trade part.
    let words = |what: &str| {
        let singular = what == DEBT
            || what.starts_with("employee severance indemnity")
            || what.starts_with("shareholder loans part")
            || what.starts_with("the trade part");
        if singular {
            ("is", "its")
        } else {
            ("are", "their")
        }
    };
    let zero = |what: &str, ex: &mut Explain| {
        let (is, its) = words(what);
        ex.convention(format!(
            "year {year}: {what} {is} given as zero without {its} part beyond one year: {its} \
             parts within and beyond one year are zero (R43)"
        ));
    };
    // R50 item 2: a part of an aggregate given as zero, `zero` saying what is zero.
    let part_taken_as_zero = |what: &str, aggregate: &str, zero: &str, ex: &mut Explain| {
        let (is, _) = words(what);
        ex.convention(format!(
            "year {year}: {what} {is} not given and {aggregate} are given as zero: {zero} (R48)"
        ));
    };
    const PAYABLES: &str = "payables (D)";
    let taken_as_zero = |what: &str, ex: &mut Explain| {
        let (_, its) = words(what);
        let zero = format!("{its} amount and {its} parts within and beyond one year are zero");
        part_taken_as_zero(what, PAYABLES, &zero, ex)
    };
    let pay = bs.payables.as_deref();
    let given_as_zero =
        |n: Option<&TotalOrParts<WithMaturity>>| n.is_some_and(|n| n.zero_without_split());
    let debt = pay.and_then(|p| p.financial_debt.as_ref());
    if pay.is_some_and(|p| p.zero_without(debt)) {
        taken_as_zero(DEBT, ex);
    } else if given_as_zero(debt) {
        zero(DEBT, ex);
    }
    let whole = pay.and_then(|p| p.shareholder_loans.as_ref());
    if pay.is_some_and(|p| p.zero_without(whole)) {
        taken_as_zero(LOANS, ex);
    }
    for share in loans
        .iter()
        .filter(|s| s.destination == Destination::NetFinancialPositionGrossDebt)
    {
        match &share.maturity {
            None if given_as_zero(whole) => zero(LOANS, ex),
            Some(part) if part.zero_without_split() && share.amount.is_known() => {
                zero(&format!("shareholder loans part '{}'", share.label), ex);
            }
            _ => {}
        }
    }
    // Items 4 and 5, each followed by its trade part taken as zero (R48, Open question 21).
    let rec = bs.receivables.as_deref();
    for (node, trade, what) in [
        (
            rec.map(Maturing::maturity),
            rec.is_some_and(|n| n.zero_without(n.trade)),
            "receivables (C.II)",
        ),
        (
            pay.map(Maturing::maturity),
            pay.is_some_and(|n| n.zero_without(n.trade)),
            PAYABLES,
        ),
    ] {
        if node.is_some_and(|m| m.zero_without_split()) {
            zero(what, ex);
        }
        if trade {
            part_taken_as_zero(
                &format!("the trade part of {what}"),
                what,
                "its amount is zero",
                ex,
            );
        }
    }
    for (node, what, current) in [
        (
            bs.provisions.as_deref().map(Maturing::maturity),
            "provisions (B)",
            false,
        ),
        (
            bs.employee_severance_indemnity
                .as_deref()
                .map(Maturing::maturity),
            "employee severance indemnity (C)",
            false,
        ),
        (
            bs.prepayments_and_accrued_income
                .as_deref()
                .map(Maturing::maturity),
            "prepayments and accrued income (assets D)",
            true,
        ),
        (
            bs.accruals_and_deferred_income
                .as_deref()
                .map(Maturing::maturity),
            "accruals and deferred income (liabilities E)",
            true,
        ),
    ] {
        match node {
            Some(m) if m.zero_without_split() => zero(what, ex),
            Some(m) if m.beyond_one_year.is_none() => {
                let reading = if current { "current" } else { "non-current" };
                ex.convention(format!(
                    "year {year}: {what} read as {reading}: the part beyond one year is not \
                     given (R15)"
                ));
            }
            _ => {}
        }
    }
}

/// The outputs of one year as values, and every missing one listed in `not_computed` with the
/// pointers of the missing inputs and, for a missing treatment, its permitted destinations
/// (R6, R8). The pointer of an output is relative to its year.
pub(crate) struct Outputs {
    permits: BTreeMap<String, Vec<&'static str>>,
    balance_sheet: Vec<super::NotComputedEntry>,
    income_statement: Vec<super::NotComputedEntry>,
    current_non_current: Vec<super::NotComputedEntry>,
}

impl Outputs {
    pub(crate) fn new(permits: BTreeMap<String, Vec<&'static str>>) -> Self {
        Self {
            permits,
            balance_sheet: Vec::new(),
            income_statement: Vec::new(),
            current_non_current: Vec::new(),
        }
    }

    fn note(&mut self, block: &str, at: &str, missing: &Partial) {
        // Relative to the year: its position in the result is chronological, set by the caller.
        let output = format!("/{block}/{at}");
        let mut ways = missing.missing().into_iter();
        let missing = ways.next().unwrap_or_default();
        let alternatives: Vec<Vec<String>> = ways.map(|w| w.into_iter().collect()).collect();
        let treatments: std::collections::BTreeSet<&String> = missing
            .iter()
            .chain(alternatives.iter().flatten())
            .collect();
        let permitted = treatments
            .into_iter()
            .filter_map(|p| {
                self.permits.get(p).map(|d| super::Permitted {
                    treatment: p.clone(),
                    destinations: d.clone(),
                })
            })
            .collect();
        let entry = super::NotComputedEntry {
            output,
            missing: missing.into_iter().collect(),
            alternatives,
            permitted,
            reason: None,
        };
        match block {
            "current_non_current" => self.current_non_current.push(entry),
            "income_statement" => self.income_statement.push(entry),
            _ => self.balance_sheet.push(entry),
        }
    }

    pub(crate) fn amount(&mut self, block: &str, at: &str, p: &Partial) -> Option<Decimal> {
        if !p.is_known() {
            self.note(block, at, p);
        }
        p.value()
    }

    pub(crate) fn list<T>(
        &mut self,
        block: &str,
        at: &str,
        value: Option<T>,
        why: &Partial,
    ) -> Option<T> {
        if value.is_none() {
            self.note(block, at, why);
        }
        value
    }

    pub(crate) fn finish(mut self) -> super::NotComputed {
        self.balance_sheet.sort_by(|a, b| a.output.cmp(&b.output));
        self.income_statement
            .sort_by(|a, b| a.output.cmp(&b.output));
        self.current_non_current
            .sort_by(|a, b| a.output.cmp(&b.output));
        super::NotComputed {
            balance_sheet: self.balance_sheet,
            income_statement: self.income_statement,
            current_non_current: self.current_non_current,
        }
    }
}
