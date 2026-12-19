//! The ESMA view of the net financial position (SPEC-0005 amendment H3, R29 to R33, R36;
//! Appendix D): the table of net financial indebtedness of ESMA32-382-1138, guideline 39, lines
//! A to M, built from the components of the functional net financial position (R13), each of
//! which carries the Appendix D line it enters, set where the component is created. The two
//! views therefore read the same amounts and cannot drift; the reconciliation of R32 goes from
//! the functional total to line M through the components that only one view counts.
//!
//! An item whose ESMA placement is not verified (Open question 6) is never placed: for a year
//! where it is not zero, the lines it could enter and the reconciliation are not applicable,
//! with the reason (R30). Verifying a placement (task T44) moves its row from
//! [`UNVERIFIED`] to [`PLACEMENTS`]; no other code changes.

use super::balance_sheet::{Component, Outputs};
use super::input::{NetFinancialPositionView, ReorganiseInput};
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
    /// Line K: non-current trade payables.
    NonCurrentTradePayables,
    /// Outside the table, counted by the functional view only: a reconciling item (R32).
    Outside(Reconciling),
    /// An item whose placement is not verified (R30): never placed.
    Unverified(Unverified),
}

/// A component outside the ESMA table, in the order of the reconciling items of R32.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Reconciling {
    /// B.III treated `financial_asset`, whole or as a split part.
    FinancialFixedAssets,
    /// A `financial_receivable` entry `beyond_one_year`.
    FinancialReceivable,
    /// Hedging derivative assets within C.III (R36; P4).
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

/// An item of Open question 6, not placed while its placement is not verified (R30).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Unverified {
    DerivativeLiabilities,
    AccruedInterest,
    ShareholderLoans,
    TaxInstalments,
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
    Reconciliation,
}

impl Field {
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
            Self::Reconciliation => "reconciliation",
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
            Self::Reconciliation => "the reconciliation",
        }
    }
}

/// The items whose placement in the ESMA table is not verified, the lines each could enter,
/// and its name in the reasons (R30, Open question 6). One row each.
const UNVERIFIED: &[(Unverified, &str, &[Field])] = &[
    (
        Unverified::DerivativeLiabilities,
        "derivative liabilities",
        &[Field::IJ, Field::L, Field::M, Field::Reconciliation],
    ),
    (
        Unverified::AccruedInterest,
        "accrued interest",
        &[Field::G, Field::H, Field::M, Field::Reconciliation],
    ),
    (
        Unverified::ShareholderLoans,
        "shareholder loans",
        &[
            Field::G,
            Field::H,
            Field::IJ,
            Field::L,
            Field::M,
            Field::Reconciliation,
        ],
    ),
    (
        Unverified::TaxInstalments,
        "tax instalments",
        &[Field::K, Field::L, Field::M, Field::Reconciliation],
    ),
];

/// The placements of Appendix D that are applied, stated in the conventions (R33).
const PLACEMENTS: &str = "ESMA placements (Appendix D): C.IV in line A, operating cash \
    included; line B zero; C.III less its non-operating parts and less the hedging derivative \
    assets given, and financial receivables within one year, in line C; financial debt (D), \
    intercompany financing and lease liabilities (paragraph 180) in G for their current part \
    and in I + J for their non-current part; non-current trade payables in K; financial fixed \
    assets (B.III) treated `financial_asset`, financial receivables beyond one year and hedging \
    derivative assets within C.III outside the table, as reconciling items; debt-like items in \
    neither view";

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

/// The conventions of the ESMA view stated once for the call (R33), when it is requested.
pub(crate) fn conventions(input: &ReorganiseInput, ex: &mut Explain) {
    if !requested(input) {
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
}

/// A line: computed (or missing with its inputs), or not placed for the reason given.
enum Value {
    Computed(Partial),
    NotPlaced(String),
}

/// The ESMA view of a statutory year, before it becomes output.
pub(crate) struct Lines {
    lines: Vec<(Field, Value)>,
    reconciliation: Recon,
}

/// What the functional view of a statutory year read, for the ESMA view.
pub(crate) struct Statutory<'a> {
    /// The components of the functional net financial position, each with its line.
    pub components: &'a [Component],
    /// The `operating_cash` entries of the year: index, label and amount moved.
    pub operating_cash: Vec<(usize, &'a str, &'a Partial)>,
    /// Shareholder loans (D), whole, whatever their treatment.
    pub shareholder_loans: &'a Partial,
    /// C.III given, and the hedging derivative assets within it given (R33, R36).
    pub current_financial_assets_given: bool,
    pub hedging_given: bool,
}

/// R30 to R33: the lines of a statutory year, their steps and conventions, and the
/// reconciliation with the functional total; `None` when the view is not requested.
pub(crate) fn statutory(
    input: &ReorganiseInput,
    i: usize,
    year: &str,
    f: &Statutory,
    functional: &Partial,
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
    // R30: the items given and not zero whose placement is not verified.
    let not_zero = |p: &Partial| p.value().is_some_and(|v| !v.is_zero());
    let entry_not_zero = |kind: &str| {
        input
            .adjustments_of(i)
            .any(|(_, a)| a.kind() == kind && a.amount().is_some_and(|v| !v.is_zero()))
    };
    let unverified_components = |item: Unverified| {
        f.components
            .iter()
            .filter(move |c| c.esma == Line::Unverified(item))
    };
    let given = |item: Unverified| match item {
        Unverified::DerivativeLiabilities => {
            unverified_components(item).any(|c| not_zero(&c.amount))
        }
        Unverified::AccruedInterest => entry_not_zero("accrued_interest"),
        Unverified::ShareholderLoans => not_zero(f.shareholder_loans),
        Unverified::TaxInstalments => entry_not_zero("tax_instalments"),
    };
    let unplaced: Vec<(&str, &[Field])> = UNVERIFIED
        .iter()
        .filter(|(item, _, _)| given(*item))
        .map(|(_, name, fields)| (*name, *fields))
        .collect();
    let reason_for = |field: Field| -> Option<String> {
        let items: Vec<&str> = unplaced
            .iter()
            .filter(|(_, fields)| fields.contains(&field))
            .map(|(name, _)| *name)
            .collect();
        (!items.is_empty()).then(|| {
            format!(
                "placement of {} in the ESMA table not verified",
                items.join(" and ")
            )
        })
    };
    for (name, fields) in &unplaced {
        let lines: Vec<&str> = fields
            .iter()
            .filter(|f| **f != Field::Reconciliation)
            .map(|f| f.name())
            .collect();
        ex.convention(format!(
            "year {year}: {name} not placed in the ESMA table: its placement is not verified \
             (R30, Open question 6); lines {} and the reconciliation are not computed",
            lines.join(", ")
        ));
    }
    // A treatment still missing keeps the derivative liabilities missing: the lines that
    // could hold them wait for it (R31).
    let waiting: Vec<&Component> = unverified_components(Unverified::DerivativeLiabilities)
        .filter(|c| !c.amount.is_known())
        .collect();

    let of = |line: Line| f.components.iter().filter(move |c| c.esma == line);
    let named = |c: &Component, what: &str| format!("{}{what} `{}`", c.label, c.source);
    let step = |ex: &mut Explain, field: Field, terms: &[(Sign, String, Partial)]| {
        let borrowed: Vec<(Sign, &str, &Partial)> =
            terms.iter().map(|(s, l, a)| (*s, l.as_str(), a)).collect();
        total(
            ex,
            &format!("ESMA line {}, {} ({year})", field.name(), field.key()),
            &borrowed,
        )
    };
    let mut terms: Vec<(Sign, String, Partial)> = Vec::new();
    for c in of(Line::Cash) {
        terms.push((Plus, named(c, " less operating cash"), c.amount.negated()?));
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
    let mut terms = Vec::new();
    for c in of(Line::OtherCurrentFinancialAssets) {
        terms.push((Plus, named(c, ""), c.amount.negated()?));
    }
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
    let terms: Vec<(Sign, String, Partial)> = debt
        .iter()
        .map(|c| (Plus, named(c, ", current part"), c.current.clone()))
        .collect();
    let g = step(ex, Field::G, &terms)?;
    let mut terms: Vec<(Sign, String, Partial)> = debt
        .iter()
        .map(|c| (Plus, named(c, ", non-current part"), c.non_current.clone()))
        .collect();
    terms.extend(
        waiting
            .iter()
            .map(|c| (Plus, named(c, ""), c.amount.clone())),
    );
    let ij = step(ex, Field::IJ, &terms)?;
    let terms: Vec<(Sign, String, Partial)> = of(Line::NonCurrentTradePayables)
        .map(|c| (Plus, named(c, ""), c.amount.clone()))
        .collect();
    let k = step(ex, Field::K, &terms)?;
    let h = step(
        ex,
        Field::H,
        &[
            (Plus, "G".into(), g.clone()),
            (Minus, "D".into(), d.clone()),
        ],
    )?;
    let l = step(
        ex,
        Field::L,
        &[
            (Plus, "I + J".into(), ij.clone()),
            (Plus, "K".into(), k.clone()),
        ],
    )?;
    let m = if h.is_known() && l.is_known() {
        step(
            ex,
            Field::M,
            &[(Plus, "H".into(), h.clone()), (Plus, "L".into(), l.clone())],
        )?
    } else {
        // R30: with a maturity split missing, every item of G and L whole, less D.
        let mut terms: Vec<(Sign, String, Partial)> = debt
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
            of(Line::NonCurrentTradePayables)
                .chain(waiting.iter().copied())
                .map(|c| (Plus, named(c, ""), c.amount.clone())),
        );
        terms.push((Minus, "D".into(), d.clone()));
        step(ex, Field::M, &terms)?
    };
    let value = |field: Field, p: Partial| match reason_for(field) {
        Some(reason) => Value::NotPlaced(reason),
        None => Value::Computed(p),
    };
    let lines = vec![
        (Field::A, value(Field::A, a)),
        (Field::B, value(Field::B, b)),
        (Field::C, value(Field::C, c)),
        (Field::D, value(Field::D, d)),
        (Field::G, value(Field::G, g)),
        (Field::H, value(Field::H, h)),
        (Field::IJ, value(Field::IJ, ij)),
        (Field::K, value(Field::K, k)),
        (Field::L, value(Field::L, l)),
        (Field::M, value(Field::M, m.clone())),
    ];
    let reconciliation = match reason_for(Field::Reconciliation) {
        Some(reason) => Recon::NotPlaced(reason),
        None => reconciliation(year, f, functional, &m, ex)?,
    };
    Ok(Some(Lines {
        lines,
        reconciliation,
    }))
}

/// R32: from the functional total to line M, each reconciling item when not zero; the identity
/// `start` + Σ `lines` = `end` is an internal invariant (`FM-E012`).
fn reconciliation(
    year: &str,
    f: &Statutory,
    functional: &Partial,
    m: &Partial,
    ex: &mut Explain,
) -> Result<Recon> {
    let mut items: Vec<(Reconciling, String, String, Partial)> = Vec::new();
    for c in f.components {
        if let Line::Outside(kind) = c.esma {
            let source = if c.source.starts_with("/adjustments/") {
                format!("{}/amount", c.source)
            } else {
                c.source.clone()
            };
            items.push((kind, kind.label(&c.label), source, c.amount.negated()?));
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

/// The reconciliation of a year: computed, missing with its inputs, or not placed.
enum Recon {
    Computed(EsmaReconciliation),
    Missing(Partial),
    NotPlaced(String),
}

const AT: &str = "sources/net_financial_position/esma_view";

impl Lines {
    /// The output of a statutory year, every line not computed listed (R31).
    pub(crate) fn output(self, out: &mut Outputs) -> Option<Option<EsmaView>> {
        let block = "balance_sheet";
        let mut values = std::collections::BTreeMap::new();
        for (field, value) in self.lines {
            let at = format!("{AT}/{}", field.key());
            let v = match value {
                Value::Computed(p) => out.amount(block, &at, &p),
                Value::NotPlaced(reason) => {
                    out.not_placed(block, &at, reason);
                    None
                }
            };
            values.insert(field.key(), v);
        }
        let at = format!("{AT}/reconciliation");
        let reconciliation = match self.reconciliation {
            Recon::Computed(r) => Some(r),
            Recon::Missing(p) => out.list(block, &at, None, &p),
            Recon::NotPlaced(reason) => {
                out.not_placed(block, &at, reason);
                None
            }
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
