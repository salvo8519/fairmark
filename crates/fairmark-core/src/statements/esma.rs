//! The ESMA view of the net financial position (SPEC-0005 amendment H3, R29 to R33, R36;
//! Appendix D): the indebtedness statement of ESMA32-382-1138, Guideline 39 (paragraphs 175 to
//! 189), lines A to M, built from the components of the functional net financial position
//! (R13), each of which carries the Appendix D line it enters, set where the component is
//! created. The two views therefore read the same amounts and cannot drift; the reconciliation
//! of R32 goes from the functional total to line M through the amounts that only one view
//! counts.
//!
//! Four items are not placed by the text of Guideline 39 alone (maintainer decision of
//! 2026-12-19 on T44): shareholder loans, derivative liabilities, accrued interest payable and
//! tax payables by instalment. The analyst declares their line in `esma_placements`; an item
//! that is not zero without its placement leaves the lines it could enter not computed, waiting
//! for the choice (`choice_required`), and each permitted value computes them.

use std::collections::BTreeMap;

use super::balance_sheet::{Component, Outputs};
use super::input::{EsmaPlacement, Maturity, NetFinancialPositionView, ReorganiseInput};
use super::partial::{reconcile, total, Partial, Sign};
use super::{EsmaReconciliation, EsmaReconciliationLine, EsmaView, NotSeparable};
use crate::error::Result;
use crate::explain::Explain;

use Sign::{Minus, Plus};

/// The Appendix D line a component of the functional net financial position enters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Line {
    /// Line A: C.IV in full (the functional view deducts the operating cash).
    Cash,
    /// Line C: C.III less the parts moved to non-operating assets and less the hedging
    /// derivative assets given; financial receivables within one year.
    OtherCurrentFinancialAssets,
    /// G for the current part, I + J for the non-current part: financial debt, intercompany
    /// financing, lease liabilities (paragraph 180).
    FinancialDebt,
    /// Line K: non-current trade payables (paragraph 183).
    NonCurrentTradePayables,
    /// Outside the table, counted by the functional view only: a reconciling item (R32).
    Outside(Reconciling),
    /// An item whose line the analyst declares (R30 as amended on 2026-12-19).
    Declared(Item),
}

/// A component outside the ESMA table, in the order of the reconciling items of R32.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Reconciling {
    /// B.III treated `financial_asset`, whole or as a split part.
    FinancialFixedAssets,
    /// A `financial_receivable` entry `beyond_one_year`.
    FinancialReceivable,
    /// Hedging derivative assets within C.III (paragraph 179; R36).
    HedgingDerivativeAssets,
}

impl Reconciling {
    fn label(self, component: &str) -> String {
        match self {
            Self::FinancialFixedAssets => format!("{component}, outside the ESMA table"),
            Self::FinancialReceivable => {
                format!("{component}: non-current financial receivable, outside the ESMA table")
            }
            Self::HedgingDerivativeAssets => format!("{component}, outside ESMA line C"),
        }
    }
}

/// An item whose ESMA line the analyst declares, in the order of the reconciling items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Item {
    ShareholderLoans,
    DerivativeLiabilities,
    AccruedInterest,
    TaxInstalments,
}

impl Item {
    const ALL: [Item; 4] = [
        Self::ShareholderLoans,
        Self::DerivativeLiabilities,
        Self::AccruedInterest,
        Self::TaxInstalments,
    ];

    fn key(self) -> &'static str {
        match self {
            Self::ShareholderLoans => "shareholder_loans",
            Self::DerivativeLiabilities => "derivative_liabilities",
            Self::AccruedInterest => "accrued_interest",
            Self::TaxInstalments => "tax_instalments",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::ShareholderLoans => "shareholder loans",
            Self::DerivativeLiabilities => "derivative liabilities treated `financial_liability`",
            Self::AccruedInterest => "accrued interest",
            Self::TaxInstalments => "tax instalments",
        }
    }

    fn pointer(self) -> String {
        format!("/esma_placements/{}", self.key())
    }

    /// The values the analyst may give: line K is non-current, so a current item cannot go
    /// there (paragraph 183).
    fn permitted(self) -> Vec<&'static str> {
        let all = [
            EsmaPlacement::FinancialDebt,
            EsmaPlacement::NonCurrentTradeAndOtherPayables,
            EsmaPlacement::Excluded,
        ];
        all.iter()
            .filter(|p| {
                self != Self::AccruedInterest
                    || **p != EsmaPlacement::NonCurrentTradeAndOtherPayables
            })
            .map(|p| p.id())
            .collect()
    }

    fn placement(self, input: &ReorganiseInput) -> Option<EsmaPlacement> {
        let p = &input.esma_placements;
        match self {
            Self::ShareholderLoans => p.shareholder_loans,
            Self::DerivativeLiabilities => p.derivative_liabilities,
            Self::AccruedInterest => p.accrued_interest.map(EsmaPlacement::from),
            Self::TaxInstalments => p.tax_instalments,
        }
    }

    /// The source of the placement, stated in the conventions (R33).
    fn basis(self, placement: EsmaPlacement) -> &'static str {
        match (self, placement) {
            (Self::ShareholderLoans, EsmaPlacement::FinancialDebt) => {
                "interest-bearing debt is financial debt (Guideline 39, paragraph 180)"
            }
            (Self::ShareholderLoans, EsmaPlacement::NonCurrentTradeAndOtherPayables) => {
                "non-interest-bearing loans belong in K (Guideline 39, paragraph 183)"
            }
            _ => "not addressed by Guideline 39; placement declared by the analyst",
        }
    }
}

/// A line of the table, by output field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    A,
    B,
    C,
    D,
    G,
    H,
    IJ,
    K,
    L,
    M,
}

impl Field {
    const ALL: [Field; 10] = [
        Self::A,
        Self::B,
        Self::C,
        Self::D,
        Self::G,
        Self::H,
        Self::IJ,
        Self::K,
        Self::L,
        Self::M,
    ];

    fn key(self) -> &'static str {
        match self {
            Self::A => "cash",
            Self::B => "cash_equivalents",
            Self::C => "other_current_financial_assets",
            Self::D => "liquidity",
            Self::G => "current_financial_indebtedness",
            Self::H => "net_current_financial_indebtedness",
            Self::IJ => "non_current_financial_debt_and_debt_instruments",
            Self::K => "non_current_trade_and_other_payables",
            Self::L => "non_current_financial_indebtedness",
            Self::M => "total_financial_indebtedness",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
            Self::G => "G",
            Self::H => "H",
            Self::IJ => "I + J",
            Self::K => "K",
            Self::L => "L",
            Self::M => "M",
        }
    }
}

/// The placements of Appendix D that the text decides, stated in the conventions (R33).
const PLACEMENTS: &str = "ESMA placements (Appendix D; ESMA32-382-1138, Guideline 39): C.IV in \
    line A, operating cash included; line B zero; C.III less its non-operating parts and less the \
    hedging derivative assets given (paragraph 179), and financial receivables within one year, \
    in line C; financial debt (D), intercompany financing and lease liabilities (interest-bearing \
    debt, paragraph 180) in G for their current part and in I + J for their non-current part; \
    non-current trade payables in K (paragraph 183); financial fixed assets (B.III) treated \
    `financial_asset`, financial receivables beyond one year and hedging derivative assets \
    within C.III outside the table, as reconciling items; debt-like items in neither view";

/// Lines E and F, I and J: reported as their sums (R30, Open question 5).
const NOT_SEPARABLE: [NotSeparable; 2] = [
    NotSeparable {
        esma_lines: ["E", "F"],
        reported_in: "current_financial_indebtedness",
        reason: "the statutory payables D.4 and D.5 do not separate the current portion of \
                 non-current debt (F) from current financial debt (E)",
    },
    NotSeparable {
        esma_lines: ["I", "J"],
        reported_in: "non_current_financial_debt_and_debt_instruments",
        reason: "bonds (D.1, D.2) are within financial_debt with bank and other loans (D.4, \
                 D.5): debt instruments (J) are not separable from non-current financial debt (I)",
    },
];

/// Whether the call asks for the ESMA view (R29).
pub(crate) fn requested(input: &ReorganiseInput) -> bool {
    input
        .net_financial_position_views
        .contains(&NetFinancialPositionView::Esma)
}

/// The conventions of the ESMA view stated once for the call (R33), when it is requested and a
/// statutory year builds a table.
pub(crate) fn conventions(input: &ReorganiseInput, ex: &mut Explain) {
    if !requested(input) || !input.years.iter().any(|y| y.statutory.is_some()) {
        return;
    }
    for text in [
        "ESMA view requested: lines A to M of ESMA32-382-1138; the functional net financial \
         position stays the one used by dcf.fcff and ratios",
        "C.IV is line A and line B is zero: the statutory layout presents cash equivalents within \
         C.IV and C.III",
        "C.III, less the parts moved to non-operating assets and less the hedging derivative \
         assets given (R36), is line C",
        "lines E and F, and I and J, are not separable from the statutory aggregates and are \
         reported as their sums",
        PLACEMENTS,
    ] {
        ex.convention(text);
    }
    for item in Item::ALL {
        if let Some(p) = item.placement(input) {
            ex.convention(format!(
                "ESMA placement of {} declared by the analyst: `{}`; {} (R30)",
                item.name(),
                p.id(),
                item.basis(p)
            ));
        }
    }
}

/// The ESMA view of a statutory year, before it becomes output.
pub(crate) struct Lines {
    lines: Vec<(Field, Partial)>,
    reconciliation: Recon,
}

/// A `tax_instalments` entry of the year: index, label, amount moved and maturity.
pub(crate) type TaxEntry<'a> = (usize, &'a str, &'a Partial, Option<Maturity>);

/// What the functional view of a statutory year read, for the ESMA view.
pub(crate) struct Statutory<'a> {
    /// The components of the functional net financial position, each with its line.
    pub components: &'a [Component],
    /// The `operating_cash` entries of the year: index, label and amount moved.
    pub operating_cash: Vec<(usize, &'a str, &'a Partial)>,
    /// The `tax_instalments` entries of the year.
    pub tax_instalments: Vec<TaxEntry<'a>>,
    /// Shareholder loans (D), whole and beyond one year, whatever their treatment.
    pub shareholder_loans: &'a Partial,
    pub shareholder_loans_beyond: &'a Partial,
    /// The pointer of the balance sheet, and whether the year gives one (finding S6).
    pub balance_sheet: (String, bool),
    /// C.III given, and the hedging derivative assets within it given (R33, R36).
    pub current_financial_assets_given: bool,
    pub hedging_given: bool,
}

/// The terms of one line: label and amount.
type Terms = Vec<(Sign, String, Partial)>;

/// R30 to R33: the lines of a statutory year, their steps and conventions, and the
/// reconciliation with the functional total; `None` when the view is not requested. Every
/// placement that a missing choice holds back is registered in `permits` (R8).
pub(crate) fn statutory(
    input: &ReorganiseInput,
    i: usize,
    year: &str,
    f: &Statutory,
    functional: &Partial,
    permits: &mut BTreeMap<String, Vec<&'static str>>,
    ex: &mut Explain,
) -> Result<Option<Lines>> {
    if !requested(input) {
        return Ok(None);
    }
    if f.current_financial_assets_given && !f.hedging_given {
        ex.convention(format!(
            "year {year}: hedging derivative assets within C.III not given: none taken out of \
             line C (R33, R36)"
        ));
    }
    let of = |line: Line| f.components.iter().filter(move |c| c.esma == line);
    let named = |c: &Component, what: &str| format!("{}{what} `{}`", c.label, c.source);
    let not_zero = |p: &Partial| p.value().is_some_and(|v| !v.is_zero());
    let entry_not_zero = |kind: &str| {
        input
            .adjustments_of(i)
            .any(|(_, a)| a.kind() == kind && a.amount().is_some_and(|v| !v.is_zero()))
    };
    // The derivative liabilities still waiting for their treatment wait in every line that
    // could hold them (R31).
    let derivatives: Vec<&Component> = of(Line::Declared(Item::DerivativeLiabilities)).collect();
    let waiting: Vec<&Component> = derivatives
        .iter()
        .copied()
        .filter(|c| !c.amount.is_known())
        .collect();
    let needs = |item: Item| match item {
        Item::ShareholderLoans => not_zero(f.shareholder_loans),
        Item::DerivativeLiabilities => derivatives.iter().any(|c| not_zero(&c.amount)),
        Item::AccruedInterest => entry_not_zero("accrued_interest"),
        Item::TaxInstalments => entry_not_zero("tax_instalments"),
    };
    // R30: each item placed as declared; not zero without a placement, its choice is missing
    // in every line it could enter.
    let (mut g, mut ij, mut k): (Terms, Terms, Terms) = (Vec::new(), Vec::new(), Vec::new());
    let mut recon: Vec<(String, String, Partial)> = Vec::new();
    for item in Item::ALL {
        let placement = item.placement(input);
        if item == Item::ShareholderLoans && !f.shareholder_loans.is_known() {
            // Shareholder loans not given: whether they need a placement is not known either;
            // the lines they could enter wait for them (R6).
            let sl = f.shareholder_loans.clone();
            g.push((Plus, "Shareholder loans (D)".into(), sl.clone()));
            ij.push((Plus, "Shareholder loans (D)".into(), sl.clone()));
            k.push((Plus, "Shareholder loans (D)".into(), sl));
            continue;
        }
        if placement.is_none() {
            if needs(item) {
                let choice = Partial::lacking(item.pointer());
                permits.insert(item.pointer(), item.permitted());
                let what = format!("{}, ESMA placement not given", item.name());
                g.push((Plus, what.clone(), choice.clone()));
                if item != Item::AccruedInterest {
                    ij.push((Plus, what.clone(), choice.clone()));
                    k.push((Plus, what, choice));
                }
            }
            continue;
        }
        let place = placement.unwrap_or(EsmaPlacement::Excluded);
        let declared = |what: &str| {
            format!(
                "{what}: ESMA placement `{}` declared by the analyst",
                place.id()
            )
        };
        match item {
            Item::ShareholderLoans => {
                let sl = f.shareholder_loans;
                if sl.value().is_some_and(|v| v.is_zero()) {
                    continue;
                }
                let at = "Shareholder loans (D)";
                let esma_in = match place {
                    EsmaPlacement::FinancialDebt => {
                        let current =
                            Partial::sum(&[(Plus, sl), (Minus, f.shareholder_loans_beyond)])?;
                        g.push((Plus, format!("{at}, current part"), current));
                        ij.push((
                            Plus,
                            format!("{at}, non-current part"),
                            f.shareholder_loans_beyond.clone(),
                        ));
                        sl.clone()
                    }
                    EsmaPlacement::NonCurrentTradeAndOtherPayables => {
                        k.push((Plus, at.into(), sl.clone()));
                        sl.clone()
                    }
                    EsmaPlacement::Excluded => Partial::ZERO,
                };
                let functional_part = Partial::plus_all(
                    of(Line::Declared(Item::ShareholderLoans)).map(|c| &c.amount),
                )?;
                let source = of(Line::Declared(Item::ShareholderLoans))
                    .map(|c| c.source.clone())
                    .next()
                    .unwrap_or_else(|| format!("{}/payables/shareholder_loans", f.balance_sheet.0));
                recon.push((
                    declared(at),
                    source,
                    Partial::sum(&[(Plus, &esma_in), (Minus, &functional_part)])?,
                ));
            }
            Item::DerivativeLiabilities | Item::AccruedInterest => {
                for c in of(Line::Declared(item)) {
                    match place {
                        EsmaPlacement::FinancialDebt if item == Item::AccruedInterest => {
                            g.push((Plus, named(c, ""), c.amount.clone()));
                        }
                        EsmaPlacement::FinancialDebt => {
                            ij.push((Plus, named(c, ""), c.amount.clone()));
                        }
                        EsmaPlacement::NonCurrentTradeAndOtherPayables => {
                            k.push((Plus, named(c, ""), c.amount.clone()));
                        }
                        EsmaPlacement::Excluded => recon.push((
                            declared(&c.label),
                            adjustment_amount(&c.source),
                            c.amount.negated()?,
                        )),
                    }
                }
            }
            Item::TaxInstalments => {
                for (index, label, amount, maturity) in &f.tax_instalments {
                    let what = format!("{label} `/adjustments/{index}/amount`");
                    match (place, maturity) {
                        (EsmaPlacement::Excluded, _) => continue,
                        (EsmaPlacement::FinancialDebt, Some(Maturity::WithinOneYear)) => {
                            g.push((Plus, what, (*amount).clone()));
                        }
                        (EsmaPlacement::FinancialDebt, _) => {
                            ij.push((Plus, what, (*amount).clone()));
                        }
                        (EsmaPlacement::NonCurrentTradeAndOtherPayables, _) => {
                            k.push((Plus, what, (*amount).clone()));
                        }
                    }
                    recon.push((
                        declared(label),
                        format!("/adjustments/{index}/amount"),
                        (*amount).clone(),
                    ));
                }
            }
        }
    }

    let step = |ex: &mut Explain, field: Field, terms: &[(Sign, String, Partial)]| {
        let borrowed: Vec<(Sign, &str, &Partial)> =
            terms.iter().map(|(s, l, a)| (*s, l.as_str(), a)).collect();
        total(
            ex,
            &format!("ESMA line {}, {} ({year})", field.name(), field.key()),
            &borrowed,
        )
    };
    let mut terms: Terms = Vec::new();
    let suffix = if f.operating_cash.is_empty() {
        ""
    } else {
        " less operating cash"
    };
    for c in of(Line::Cash) {
        terms.push((Plus, named(c, suffix), c.amount.negated()?));
    }
    for (k, label, amount) in &f.operating_cash {
        terms.push((
            Plus,
            format!("{label}, operating cash `/adjustments/{k}/amount`"),
            (*amount).clone(),
        ));
    }
    let a = step(ex, Field::A, &terms)?;
    let b = Partial::ZERO;
    ex.step(
        format!("ESMA line B, cash_equivalents ({year})"),
        "zero: the statutory layout presents cash equivalents within C.IV and C.III",
        rust_decimal::Decimal::ZERO,
    );
    let terms: Terms = of(Line::OtherCurrentFinancialAssets)
        .map(|c| Ok((Plus, named(c, ""), c.amount.negated()?)))
        .collect::<Result<_>>()?;
    let c = step(ex, Field::C, &terms)?;
    let d = step(
        ex,
        Field::D,
        &[
            (Plus, "A".into(), a.clone()),
            (Plus, "B".into(), b.clone()),
            (Plus, "C".into(), c.clone()),
        ],
    )?;
    let debt: Vec<&Component> = of(Line::FinancialDebt).collect();
    let mut terms: Terms = debt
        .iter()
        .map(|c| (Plus, named(c, ", current part"), c.current.clone()))
        .collect();
    terms.extend(g.iter().cloned());
    let g_line = step(ex, Field::G, &terms)?;
    let mut terms: Terms = debt
        .iter()
        .map(|c| (Plus, named(c, ", non-current part"), c.non_current.clone()))
        .collect();
    terms.extend(ij.iter().cloned());
    terms.extend(
        waiting
            .iter()
            .map(|c| (Plus, named(c, ""), c.amount.clone())),
    );
    let ij_line = step(ex, Field::IJ, &terms)?;
    // Finding S6: without a balance sheet line K is not computed; with one and nothing in K, it
    // is zero and the conventions say so.
    let mut terms: Terms = of(Line::NonCurrentTradePayables)
        .map(|c| (Plus, named(c, ""), c.amount.clone()))
        .collect();
    terms.extend(k.iter().cloned());
    terms.extend(
        waiting
            .iter()
            .map(|c| (Plus, named(c, ""), c.amount.clone())),
    );
    let k_line = if !f.balance_sheet.1 {
        Partial::lacking(f.balance_sheet.0.clone())
    } else {
        if terms.is_empty() {
            ex.convention(format!(
                "year {year}: no amount is placed in line K (no `non_current_trade_payables` \
                 entry and no placement in K): line K is zero; the remainder of payables D stays \
                 operating (R30)"
            ));
        }
        step(ex, Field::K, &terms)?
    };
    let h = step(
        ex,
        Field::H,
        &[
            (Plus, "G".into(), g_line.clone()),
            (Minus, "D".into(), d.clone()),
        ],
    )?;
    let l = step(
        ex,
        Field::L,
        &[
            (Plus, "I + J".into(), ij_line.clone()),
            (Plus, "K".into(), k_line.clone()),
        ],
    )?;
    let m = if h.is_known() && l.is_known() {
        step(
            ex,
            Field::M,
            &[(Plus, "H".into(), h.clone()), (Plus, "L".into(), l.clone())],
        )?
    } else {
        // R30: with a maturity split missing, every item of G and L whole, less D. The steps of
        // a line not computed are never written (finding B1).
        let mut terms: Terms = debt
            .iter()
            .map(|c| {
                (
                    Plus,
                    named(c, ", whole (maturity split not used)"),
                    c.amount.clone(),
                )
            })
            .collect();
        terms.extend(
            of(Line::NonCurrentTradePayables).map(|c| (Plus, named(c, ""), c.amount.clone())),
        );
        terms.extend(whole(f, &g, &ij, &k)?);
        terms.extend(
            waiting
                .iter()
                .map(|c| (Plus, named(c, ""), c.amount.clone())),
        );
        if !f.balance_sheet.1 {
            terms.push((Plus, "K".into(), k_line.clone()));
        }
        terms.push((Minus, "D".into(), d.clone()));
        step(ex, Field::M, &terms)?
    };
    let values = [a, b, c, d, g_line, h, ij_line, k_line, l, m.clone()];
    let lines = Field::ALL.into_iter().zip(values).collect();
    let reconciliation = reconciliation(year, f, functional, &m, recon, ex)?;
    Ok(Some(Lines {
        lines,
        reconciliation,
    }))
}

/// The declared items of G, I + J and K taken whole for the fallback of M: a shareholder loan
/// placed as financial debt is its whole amount, not its two parts, so a missing maturity does
/// not hold M back.
fn whole(f: &Statutory, g: &Terms, ij: &Terms, k: &Terms) -> Result<Terms> {
    let mut out: Terms = Vec::new();
    let sl_parts = |t: &&(Sign, String, Partial)| t.1.starts_with("Shareholder loans (D), ");
    if g.iter().any(|t| sl_parts(&t)) {
        out.push((
            Plus,
            "Shareholder loans (D), whole".into(),
            f.shareholder_loans.clone(),
        ));
    }
    out.extend(
        g.iter()
            .chain(ij)
            .chain(k)
            .filter(|t| !sl_parts(t))
            .cloned(),
    );
    Ok(out)
}

/// The pointer of the amount of an adjustment component (`/adjustments/<k>/amount`), or the
/// component's own source.
fn adjustment_amount(source: &str) -> String {
    if source.starts_with("/adjustments/") && !source.ends_with("/amount") {
        format!("{source}/amount")
    } else {
        source.to_owned()
    }
}

/// R32: from the functional total to line M, each reconciling item when not zero; the identity
/// `start` + Σ `lines` = `end` is an internal invariant (`FM-E012`).
fn reconciliation(
    year: &str,
    f: &Statutory,
    functional: &Partial,
    m: &Partial,
    declared: Vec<(String, String, Partial)>,
    ex: &mut Explain,
) -> Result<Recon> {
    let mut items: Vec<(Reconciling, String, String, Partial)> = Vec::new();
    for c in f.components {
        if let Line::Outside(kind) = c.esma {
            items.push((
                kind,
                kind.label(&c.label),
                adjustment_amount(&c.source),
                c.amount.negated()?,
            ));
        }
    }
    items.sort_by_key(|(kind, ..)| *kind);
    let mut lines: Vec<(String, String, Partial)> = Vec::new();
    for (k, label, amount) in &f.operating_cash {
        lines.push((
            format!("{label}: operating cash, in ESMA line A"),
            format!("/adjustments/{k}/amount"),
            amount.negated()?,
        ));
    }
    lines.extend(items.into_iter().map(|(_, l, s, a)| (l, s, a)));
    lines.extend(declared);
    lines.retain(|(_, _, a)| a.value().is_none_or(|v| !v.is_zero()));
    let mut terms: Vec<(Sign, &str, &Partial)> =
        vec![(Plus, "functional net financial position", functional)];
    terms.extend(lines.iter().map(|(l, _, a)| (Plus, l.as_str(), a)));
    let label = format!("ESMA reconciliation, functional net financial position to M ({year})");
    let defect = "statements: the ESMA reconciliation does not add up";
    Ok(match reconcile(ex, &label, &terms, m, defect)? {
        Some(end) => Recon::Computed(EsmaReconciliation {
            start: functional.value().unwrap_or_default(),
            lines: lines
                .into_iter()
                .map(|(label, source, a)| EsmaReconciliationLine {
                    label,
                    source,
                    amount: a.value().unwrap_or_default(),
                })
                .collect(),
            end,
        }),
        None => {
            let mut all: Vec<(Sign, &Partial)> = terms.iter().map(|(s, _, a)| (*s, *a)).collect();
            all.push((Plus, m));
            Recon::Missing(Partial::sum(&all)?)
        }
    })
}

/// The reconciliation of a year: computed, or missing with its inputs.
enum Recon {
    Computed(EsmaReconciliation),
    Missing(Partial),
}

const AT: &str = "sources/net_financial_position/esma_view";

impl Lines {
    /// The output of a statutory year, every line not computed listed (R31).
    pub(crate) fn output(self, out: &mut Outputs) -> Option<Option<EsmaView>> {
        let block = "balance_sheet";
        let mut values = BTreeMap::new();
        for (field, p) in self.lines {
            let at = format!("{AT}/{}", field.key());
            values.insert(field.key(), out.amount(block, &at, &p));
        }
        let reconciliation = match self.reconciliation {
            Recon::Computed(r) => Some(r),
            Recon::Missing(p) => out.list(block, &format!("{AT}/reconciliation"), None, &p),
        };
        let v = |field: Field| values.get(field.key()).copied().flatten();
        Some(Some(EsmaView {
            cash: v(Field::A),
            cash_equivalents: v(Field::B),
            other_current_financial_assets: v(Field::C),
            liquidity: v(Field::D),
            current_financial_indebtedness: v(Field::G),
            net_current_financial_indebtedness: v(Field::H),
            non_current_financial_debt_and_debt_instruments: v(Field::IJ),
            non_current_trade_and_other_payables: v(Field::K),
            non_current_financial_indebtedness: v(Field::L),
            total_financial_indebtedness: v(Field::M),
            not_separable: NOT_SEPARABLE.to_vec(),
            reconciliation,
        }))
    }
}

/// R31: a reclassified year has no composition, so its ESMA view, when requested, is null and
/// not applicable, as the composition is.
pub(crate) fn reclassified(
    input: &ReorganiseInput,
    year: &str,
    out: &mut Outputs,
    ex: &mut Explain,
) -> Option<Option<EsmaView>> {
    if !requested(input) {
        return None;
    }
    ex.convention(format!(
        "year {year}: the ESMA view needs the composition of the net financial position, which \
         a reclassified entry does not give (R31): it is not computed"
    ));
    out.list::<EsmaView>("balance_sheet", AT, None, &Partial::unavailable());
    Some(None)
}
