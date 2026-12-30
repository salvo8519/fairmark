//! The changes between consecutive years (SPEC-0005 amendment I: R23, R37 to R41).
//!
//! One entry per pair of consecutive years in chronological order: each change is the amount
//! of the later year − the amount of the earlier year, as each year returns it, by one exact
//! subtraction (R37); a change whose amounts are not both computed is null and listed with the
//! entries not computed of those amounts (R38); each pair checks that the change of the funds
//! invested equals the change of the sources (R39). One table, [`ROWS`], holds the fields of
//! R37: a later field is one row and one field of [`YearChange`].

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::Serialize;

use super::{AdjustmentKind, BalanceSheet, NotComputedEntry, ReorganiseInput, YearOutput};
use crate::dates::Date;
use crate::diagnostics::{Check, CheckStatus, NotComputed, ReasonCode};
use crate::error::{FairmarkError, Result};
use crate::explain::Explain;
use crate::num::{operand, text};
use crate::wide::Exact;

/// The changes between two consecutive years (R23, R37): each in currency units, the amount of
/// the later year − the amount of the earlier year, signed, positive for an increase; null when
/// an amount of either year is not computed, with the change listed in
/// `diagnostics.not_computed` (R38).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct YearChange {
    /// Balance sheet date of the earlier year.
    pub from_date: Date,
    /// Balance sheet date of the later year.
    pub to_date: Date,
    /// Label of the earlier year as given; null when not given.
    pub from_label: Option<String>,
    /// Label of the later year as given; null when not given.
    pub to_label: Option<String>,
    /// Change in `operating.operating_fixed_assets`, in currency units, signed.
    pub change_in_operating_fixed_assets: Option<Decimal>,
    /// Change in `operating.operating_working_capital`, in currency units, signed, positive for
    /// an increase (the sign of `change_in_net_working_capital` of `dcf.free_cash_flows`).
    pub change_in_operating_working_capital: Option<Decimal>,
    /// Change in `operating.operating_provisions`, in currency units, signed, positive for an
    /// increase of the provisions.
    pub change_in_operating_provisions: Option<Decimal>,
    /// Change in `operating.invested_capital`, in currency units, signed.
    pub change_in_invested_capital: Option<Decimal>,
    /// Change in `non_operating_assets_total`, in currency units, signed.
    pub change_in_non_operating_assets: Option<Decimal>,
    /// Change in `total_funds_invested`, in currency units, signed.
    pub change_in_total_funds_invested: Option<Decimal>,
    /// Change in `sources.equity`, in currency units, signed.
    pub change_in_equity: Option<Decimal>,
    /// Change in `sources.quasi_equity_items_total`, in currency units, signed.
    pub change_in_quasi_equity_items: Option<Decimal>,
    /// Change in `sources.net_financial_position.total`, in currency units, signed, positive for
    /// more net debt.
    pub change_in_net_financial_position: Option<Decimal>,
    /// Change in `sources.debt_like_items_total`, in currency units, signed.
    pub change_in_debt_like_items: Option<Decimal>,
    /// Change in `sources.total_sources`, in currency units, signed.
    pub change_in_total_sources: Option<Decimal>,
}

impl YearChange {
    /// The entry between two dates, every label and change null.
    fn between(from_date: Date, to_date: Date) -> Self {
        Self {
            from_date,
            to_date,
            from_label: None,
            to_label: None,
            change_in_operating_fixed_assets: None,
            change_in_operating_working_capital: None,
            change_in_operating_provisions: None,
            change_in_invested_capital: None,
            change_in_non_operating_assets: None,
            change_in_total_funds_invested: None,
            change_in_equity: None,
            change_in_quasi_equity_items: None,
            change_in_net_financial_position: None,
            change_in_debt_like_items: None,
            change_in_total_sources: None,
        }
    }
}

/// One row of the table of R37.
struct Row {
    /// The field of [`YearChange`].
    field: &'static str,
    /// The amount in words, for the explain step (R41).
    words: &'static str,
    /// The pointer of the amount below the balance sheet of a year.
    path: &'static str,
    /// The amount of a year.
    amount: fn(&BalanceSheet) -> Option<Decimal>,
    /// The field of the entry.
    slot: fn(&mut YearChange) -> &mut Option<Decimal>,
}

/// R37: the changes, in the order of the table and of the fields of [`YearChange`].
const ROWS: [Row; 11] = [
    Row {
        field: "change_in_operating_fixed_assets",
        words: "operating fixed assets",
        path: "/operating/operating_fixed_assets",
        amount: |b| b.operating.operating_fixed_assets,
        slot: |c| &mut c.change_in_operating_fixed_assets,
    },
    Row {
        field: "change_in_operating_working_capital",
        words: "operating working capital",
        path: "/operating/operating_working_capital",
        amount: |b| b.operating.operating_working_capital,
        slot: |c| &mut c.change_in_operating_working_capital,
    },
    Row {
        field: "change_in_operating_provisions",
        words: "operating provisions",
        path: "/operating/operating_provisions",
        amount: |b| b.operating.operating_provisions,
        slot: |c| &mut c.change_in_operating_provisions,
    },
    Row {
        field: "change_in_invested_capital",
        words: "invested capital",
        path: "/operating/invested_capital",
        amount: |b| b.operating.invested_capital,
        slot: |c| &mut c.change_in_invested_capital,
    },
    Row {
        field: "change_in_non_operating_assets",
        words: "non-operating assets",
        path: "/non_operating_assets_total",
        amount: |b| b.non_operating_assets_total,
        slot: |c| &mut c.change_in_non_operating_assets,
    },
    Row {
        field: "change_in_total_funds_invested",
        words: "total funds invested",
        path: "/total_funds_invested",
        amount: |b| b.total_funds_invested,
        slot: |c| &mut c.change_in_total_funds_invested,
    },
    Row {
        field: "change_in_equity",
        words: "equity",
        path: "/sources/equity",
        amount: |b| b.sources.equity,
        slot: |c| &mut c.change_in_equity,
    },
    Row {
        field: "change_in_quasi_equity_items",
        words: "quasi-equity items",
        path: "/sources/quasi_equity_items_total",
        amount: |b| b.sources.quasi_equity_items_total,
        slot: |c| &mut c.change_in_quasi_equity_items,
    },
    Row {
        field: "change_in_net_financial_position",
        words: "net financial position",
        path: "/sources/net_financial_position/total",
        amount: |b| b.sources.net_financial_position.total,
        slot: |c| &mut c.change_in_net_financial_position,
    },
    Row {
        field: "change_in_debt_like_items",
        words: "debt-like items",
        path: "/sources/debt_like_items_total",
        amount: |b| b.sources.debt_like_items_total,
        slot: |c| &mut c.change_in_debt_like_items,
    },
    Row {
        field: "change_in_total_sources",
        words: "total sources",
        path: "/sources/total_sources",
        amount: |b| b.sources.total_sources,
        slot: |c| &mut c.change_in_total_sources,
    },
];

/// The relation of R39.
pub(crate) const RELATION: &str = "change_in_funds_invested_equals_change_in_sources";

/// K1 to K4 of R41: the conventions of the call.
const K1: &str = "changes between consecutive years (`changes`): one entry per pair of \
    consecutive years in chronological order; each change is the amount of the later year − the \
    amount of the earlier year, as reorganised and returned in `years`, signed as the amount \
    itself, positive for an increase (for the net financial position, more net debt); exact, no \
    rounding (R23, R37)";
const K2: &str = "one year: `changes` is empty (R23)";
const K3: &str = "capital expenditure is not estimated from the changes: disposals, write-downs \
    and revaluations are not in the aggregates (R23)";
const K4: &str = "the change in total funds invested equals the change in total sources, because \
    in each year the funds invested equal the sources (R12); listed as \
    `change_in_funds_invested_equals_change_in_sources` (R39)";

/// One year as the changes read it: its output, its position in the input, its name and the
/// entries not computed of its balance sheet (output pointers below the year, `/balance_sheet/...`).
pub(crate) struct YearRead<'a> {
    pub output: &'a YearOutput,
    pub input: usize,
    pub name: String,
    pub not_computed: &'a [NotComputedEntry],
    /// The exact total funds invested and total sources of the year, when both are computed.
    pub totals: Option<&'a (Exact, Exact)>,
}

/// R23, R37 to R41: the entries of `changes`, with their outputs not computed, steps and
/// conventions in `ex`, and the relation of each pair, in pair order, for the caller to place
/// before the checks of the years (SPEC-0013 R9, pointer order); `years` in chronological
/// order.
pub(crate) fn compute(
    input: &ReorganiseInput,
    years: &[YearRead<'_>],
    ex: &mut Explain,
) -> Result<(Vec<YearChange>, Vec<Check>)> {
    if years.len() < 2 {
        ex.convention(K2);
        return Ok((Vec::new(), Vec::new()));
    }
    for k in [K1, K3, K4] {
        ex.convention(k);
    }
    let mut out = Vec::with_capacity(years.len() - 1);
    let mut not_computed = Vec::new();
    let mut beyond_range = Vec::new();
    let mut checks = Vec::new();
    for (p, pair) in years.windows(2).enumerate() {
        let (a, b) = (&pair[0], &pair[1]);
        // SPEC-0014 R19: with two or more years every year has a date.
        let dated = |y: &YearRead<'_>| {
            y.output.date.ok_or(FairmarkError::Internal(
                "statements: a year of a pair of consecutive years has no date",
            ))
        };
        let mut entry = YearChange::between(dated(a)?, dated(b)?);
        entry.from_label.clone_from(&a.output.label);
        entry.to_label.clone_from(&b.output.label);
        for row in &ROWS {
            let (earlier, later) = (
                (row.amount)(&a.output.balance_sheet),
                (row.amount)(&b.output.balance_sheet),
            );
            if let (Some(x), Some(y)) = (earlier, later) {
                // Decided on 2026-12-21 (R37 item 2, R38): a change beyond the decimal range is
                // not computed, and the rest of the result is returned as version 3 returns it.
                let Some(change) = y.checked_sub(x) else {
                    beyond_range.push(NotComputed::out_of_range(
                        format!("/value/changes/{p}/{}", row.field),
                        crate::error::change_not_computed_reason(row.words),
                        &[&balance_sheet_of(input, a)?, &balance_sheet_of(input, b)?],
                    ));
                    continue;
                };
                ex.step(
                    format!("Change in {} ({} to {})", row.words, a.name, b.name),
                    format!(
                        "{w} {later} − {w} {earlier} = {y} − {x}",
                        w = row.words,
                        later = b.name,
                        earlier = a.name,
                        y = text(y),
                        x = operand(x),
                    ),
                    change,
                );
                *(row.slot)(&mut entry) = Some(change);
            } else {
                let output = format!("/changes/{p}/{}", row.field);
                not_computed.push(not_computed_entry(
                    &output,
                    side(earlier, a.not_computed, row.path)?,
                    side(later, b.not_computed, row.path)?,
                ));
            }
        }
        // R65: the exact changes of the two totals, each the later exact total less the earlier.
        let exact = a
            .totals
            .zip(b.totals)
            .map(|(earlier, later)| (later.0.sub(&earlier.0), later.1.sub(&earlier.1)));
        checks.push(relation(&entry, p, exact.as_ref())?);
        pair_conventions(input, a, b, ex);
        out.push(entry);
    }
    ex.not_computed(beyond_range);
    ex.not_computed(not_computed);
    Ok((out, checks))
}

/// The input of the balance sheet of a year, the inputs to change for a change beyond the
/// decimal range. Only a statutory or a reclassified year computes the amounts of a change, so
/// a year without a form here is a defect (`FM-E012`).
fn balance_sheet_of(input: &ReorganiseInput, y: &YearRead<'_>) -> Result<String> {
    let i = y.input;
    let year = &input.years[i];
    if year.statutory.is_some() {
        Ok(format!("/years/{i}/statutory/balance_sheet"))
    } else if year.reclassified.is_some() {
        Ok(format!("/years/{i}/reclassified/balance_sheet"))
    } else {
        Err(FairmarkError::Internal(
            "statements: a change beyond the decimal range in a year without a form",
        ))
    }
}

/// The entry not computed of a year amount, `None` when the amount is computed; a null amount
/// without its entry is a defect (R38, R6).
fn side<'a>(
    amount: Option<Decimal>,
    entries: &'a [NotComputedEntry],
    path: &str,
) -> Result<Option<&'a NotComputedEntry>> {
    if amount.is_some() {
        return Ok(None);
    }
    let output = format!("/balance_sheet{path}");
    entries
        .iter()
        .find(|e| e.output == output)
        .map(Some)
        .ok_or(FairmarkError::Internal(
            "statements: a year amount of a change is null and not listed in not_computed",
        ))
}

/// R38: the entry of a change at `output` from the entries of its two amounts, at least one of
/// them given, by the rule of [`combine`].
fn not_computed_entry(
    output: &str,
    earlier: Option<&NotComputedEntry>,
    later: Option<&NotComputedEntry>,
) -> NotComputed {
    let side = |e: Option<&NotComputedEntry>| e.map(|e| e.clone().into_diagnostic());
    let mut entry = match (side(earlier), side(later)) {
        (Some(a), Some(b)) => combine(&a, &b),
        (Some(one), None) | (None, Some(one)) => alone(&one),
        (None, None) => alone(&NotComputed::not_applicable(String::new(), String::new())),
    };
    entry.pointer = format!("/value{output}");
    entry
}

/// One entry, with the reason of its code (I4): an output not computed because one amount it
/// reads is not computed takes that amount's code, sets and permitted values (R38 item 2).
pub(crate) fn alone(e: &NotComputed) -> NotComputed {
    let mut out = e.clone();
    if out.reason_code != ReasonCode::OutOfRange {
        out.reason = crate::not_computed::code_reason(out.reason_code).to_owned();
    }
    out
}

/// R38 items 1 and 2 (SPEC-0005; SPEC-0011 R21): the entry of an output that reads two amounts
/// not computed, the one rule of every method of the financial statements. `not_applicable`
/// when either is, with no set and no permitted value; then `out_of_range` when either is, with
/// the inputs to change of both; otherwise `choice_required` when either is, otherwise
/// `missing_input`; the sets in the order of `a`, then of `b`, each the sorted union of one of
/// each, a set equal to an earlier one dropped; `permitted` of `a`, then those of `b` whose
/// pointer is not listed. The reason is that of the code (I4). The pointer is that of `a`.
pub(crate) fn combine(a: &NotComputed, b: &NotComputed) -> NotComputed {
    let codes = [a.reason_code, b.reason_code];
    let applicable = |code: ReasonCode| !matches!(code, ReasonCode::NotApplicable);
    if !codes.into_iter().all(applicable) {
        return alone(&NotComputed::not_applicable(
            a.pointer.clone(),
            String::new(),
        ));
    }
    if codes.contains(&ReasonCode::OutOfRange) {
        let mut out = if a.reason_code == ReasonCode::OutOfRange {
            a.clone()
        } else {
            b.clone()
        };
        for p in a
            .inputs_to_change_pointers
            .iter()
            .chain(&b.inputs_to_change_pointers)
        {
            if !out.inputs_to_change_pointers.contains(p) {
                out.inputs_to_change_pointers.push(p.clone());
            }
        }
        out.pointer.clone_from(&a.pointer);
        return out;
    }
    let mut sets: Vec<Vec<String>> = Vec::new();
    for x in &a.missing_any_of {
        for y in &b.missing_any_of {
            let mut union: Vec<String> = x.iter().chain(y).cloned().collect();
            union.sort();
            union.dedup();
            if !sets.contains(&union) {
                sets.push(union);
            }
        }
    }
    let mut permitted: Vec<crate::diagnostics::Permitted> = Vec::new();
    if codes.contains(&ReasonCode::ChoiceRequired) {
        for p in a.permitted.iter().chain(&b.permitted) {
            if !permitted.iter().any(|q| q.pointer == p.pointer) {
                permitted.push(p.clone());
            }
        }
    }
    let code = if !permitted.is_empty() {
        ReasonCode::ChoiceRequired
    } else if sets.is_empty() {
        ReasonCode::NotApplicable
    } else {
        ReasonCode::MissingInput
    };
    NotComputed {
        pointer: a.pointer.clone(),
        reason_code: code,
        reason: crate::not_computed::code_reason(code).to_owned(),
        missing_any_of: sets,
        permitted,
        inputs_to_change_pointers: Vec::new(),
    }
}

/// R39: the relation of pair `p`; a difference is a defect, never a refusal of the input. The
/// two changes are compared on their exact values (`exact`, R65), never on the changes shown:
/// each is a difference rounded once, and two totals that are equal exactly can be shown one
/// unit of their last digit apart when their lines need more digits than a decimal holds.
/// Two changes computed always have their exact totals: without them it is a defect too.
fn relation(entry: &YearChange, p: usize, exact: Option<&(Exact, Exact)>) -> Result<Check> {
    let status = match (
        entry.change_in_total_funds_invested,
        entry.change_in_total_sources,
        exact,
    ) {
        (Some(_), Some(_), Some((funds, sources))) if funds.compare(sources).is_eq() => {
            CheckStatus::Reconciled
        }
        (Some(_), Some(_), _) => {
            return Err(FairmarkError::Internal(
                "statements: change_in_funds_invested_equals_change_in_sources",
            ))
        }
        _ => CheckStatus::NotChecked,
    };
    Ok(Check {
        id: RELATION.to_owned(),
        status,
        pointer: format!("/value/changes/{p}"),
        pointers: Vec::new(),
    })
}

/// K5 to K7 of R41 for the pair `a`, `b` (R40 items 1 to 3), each only when it applies.
fn pair_conventions(input: &ReorganiseInput, a: &YearRead<'_>, b: &YearRead<'_>, ex: &mut Explain) {
    let pair = format!("{} to {}", a.name, b.name);
    if let (Some(fa), Some(fb)) = (a.output.form, b.output.form) {
        if fa != fb {
            ex.convention(format!(
                "{pair}: {} in the {} form, {} in the {} form; treatments and adjustments apply \
                 only to the statutory year; each change compares the amounts as returned (R40)",
                a.name,
                fa.id(),
                b.name,
                fb.id()
            ));
        }
    }
    if let (Some(la), Some(lb)) = (a.output.layout, b.output.layout) {
        if la != lb {
            ex.convention(format!(
                "{pair}: layout `{}` then `{}`; no number depends on the layout (R4, R40)",
                la.id(),
                lb.id()
            ));
        }
    }
    if let Some(text) = differences(input, a, b) {
        ex.convention(format!("{pair}: {text}"));
    }
}

/// What K7 says of a pair (R40 item 3, I7; two cases decided on 2026-12-22): the overrides
/// given in both years with different values "differ between the two years"; the overrides
/// given in one year only and the adjustments, identified by kind and label, that apply to one
/// year only "apply to one year only", each named with its year; in the order of the input,
/// singular or plural by the number named. `None` when the years do not differ.
fn differences(input: &ReorganiseInput, a: &YearRead<'_>, b: &YearRead<'_>) -> Option<String> {
    let mut differ = Vec::new();
    let mut one_year = Vec::new();
    // Compared by value (`PartialEq` of the input types, `Decimal` equality), never by their
    // text: "25000" and "25000.00" are the same amount (audit F1 of #519).
    let overrides = |y: &YearRead<'_>| input.years[y.input].treatment_overrides.as_ref();
    let (ffa, sl) = (
        |y: &YearRead<'_>| overrides(y).and_then(|o| o.financial_fixed_assets.as_ref()),
        |y: &YearRead<'_>| overrides(y).and_then(|o| o.shareholder_loans.as_ref()),
    );
    let at =
        |y: &YearRead<'_>, key: &str| format!("`/years/{}/treatment_overrides/{key}`", y.input);
    for (key, same, given) in [
        (
            "financial_fixed_assets",
            ffa(a) == ffa(b),
            [ffa(a).is_some(), ffa(b).is_some()],
        ),
        (
            "shareholder_loans",
            sl(a) == sl(b),
            [sl(a).is_some(), sl(b).is_some()],
        ),
    ] {
        match given {
            _ if same => {}
            [true, true] => differ.push(format!(
                "the override of `{key}` ({} for {}, {} for {})",
                at(a, key),
                a.name,
                at(b, key),
                b.name
            )),
            _ => {
                let year = if given[0] { a } else { b };
                one_year.push(format!("the override {} ({})", at(year, key), year.name));
            }
        }
    }
    let applies = |kind: AdjustmentKind, label: &str, y: &YearRead<'_>| {
        input
            .adjustments
            .iter()
            .any(|e| e.kind() == kind && e.label() == label && e.date() == y.output.date)
    };
    let mut seen: Vec<(AdjustmentKind, &str)> = Vec::new();
    for e in &input.adjustments {
        let id = (e.kind(), e.label());
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let (in_a, in_b) = (applies(id.0, id.1, a), applies(id.0, id.1, b));
        if in_a != in_b {
            let year = if in_a { a } else { b };
            one_year.push(format!(
                "the `{}` adjustment \"{}\" ({})",
                id.0.id(),
                id.1,
                year.name
            ));
        }
    }
    let count = differ.len() + one_year.len();
    if count == 0 {
        return None;
    }
    let mut parts = Vec::new();
    if !differ.is_empty() {
        let verb = if differ.len() == 1 {
            "differs"
        } else {
            "differ"
        };
        parts.push(format!(
            "{} {verb} between the two years",
            differ.join(", ")
        ));
    }
    if !one_year.is_empty() {
        let verb = if one_year.len() == 1 {
            "applies"
        } else {
            "apply"
        };
        parts.push(format!("{} {verb} to one year only", one_year.join(", ")));
    }
    let effect = if count == 1 { "its" } else { "their" };
    Some(format!(
        "{}; each change includes {effect} effect (R40)",
        parts.join("; ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::statements::Permitted;

    fn change() -> YearChange {
        let d: Date = "2024-12-31".parse().unwrap();
        YearChange::between(d, d)
    }

    fn entry(missing: &[&[&str]], permitted: &[&str]) -> NotComputedEntry {
        let mut sets = missing
            .iter()
            .map(|s| s.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>());
        NotComputedEntry {
            output: "/balance_sheet/x".to_owned(),
            missing: sets.next().unwrap_or_default(),
            alternatives: sets.collect(),
            permitted: permitted
                .iter()
                .map(|t| Permitted {
                    treatment: (*t).to_owned(),
                    destinations: vec!["operating", "non_operating"],
                })
                .collect(),
            reason: Some("a reason of the year".to_owned()),
        }
    }

    fn combined(
        a: Option<&NotComputedEntry>,
        b: Option<&NotComputedEntry>,
    ) -> crate::diagnostics::NotComputed {
        not_computed_entry("/changes/0/change_in_equity", a, b)
    }

    /// AC28 item 4, R38 item 2: `not_applicable` takes precedence over the other codes, with no
    /// set and no permitted value, on either side.
    #[test]
    fn not_applicable_takes_precedence() {
        let na = entry(&[], &[]);
        let missing = entry(&[&["/a"]], &[]);
        let choice = entry(&[&["/t"]], &["/t"]);
        for (a, b) in [(&na, &missing), (&missing, &na), (&choice, &na)] {
            let d = combined(Some(a), Some(b));
            assert_eq!(d.reason_code, ReasonCode::NotApplicable);
            assert!(d.missing_any_of.is_empty());
            assert!(d.permitted.is_empty());
        }
        let d = combined(Some(&choice), Some(&missing));
        assert_eq!(d.reason_code, ReasonCode::ChoiceRequired);
        assert_eq!(d.missing_any_of, [["/a", "/t"]]);
        assert_eq!(d.permitted.len(), 1);
    }

    /// AC28 item 4, R38 item 2: the cross product in the order of the earlier year, then of the
    /// later one, each set the sorted union, a repeated set dropped; R38 item 3: the reason of
    /// the code, never that of a year.
    #[test]
    fn the_sets_are_the_ordered_cross_product_without_repeats() {
        let a = entry(&[&["/b"], &["/a"]], &[]);
        let b = entry(&[&["/a"], &["/b"]], &[]);
        let d = combined(Some(&a), Some(&b));
        assert_eq!(d.reason_code, ReasonCode::MissingInput);
        assert_eq!(d.missing_any_of, [vec!["/a", "/b"], vec!["/b"], vec!["/a"]]);
        assert_eq!(d.reason, crate::diagnostics::MISSING_INPUT_REASON);
    }

    /// AC28 item 4, R38: `permitted` is listed once per pointer, the earlier year first; one
    /// side alone is copied with its sets and permitted values.
    #[test]
    fn permitted_values_are_listed_once_per_pointer() {
        let a = entry(&[&["/t"]], &["/t"]);
        let b = entry(&[&["/t", "/u"]], &["/u", "/t"]);
        let d = combined(Some(&a), Some(&b));
        let pointers: Vec<&str> = d.permitted.iter().map(|p| p.pointer.as_str()).collect();
        assert_eq!(pointers, ["/t", "/u"]);
        assert_eq!(d.missing_any_of, [["/t", "/u"]]);
        let one = combined(None, Some(&b));
        assert_eq!(one.reason_code, ReasonCode::ChoiceRequired);
        assert_eq!(one.missing_any_of, [["/t", "/u"]]);
        let pointers: Vec<&str> = one.permitted.iter().map(|p| p.pointer.as_str()).collect();
        assert_eq!(pointers, ["/u", "/t"]);
        assert_ne!(one.reason, "a reason of the year");
    }

    /// AC28 item 4, R38: a null amount without its entry is `FM-E012`; a computed amount needs
    /// none.
    #[test]
    fn a_null_amount_without_its_entry_is_a_defect() {
        let e = side(None, &[], "/sources/equity").unwrap_err();
        assert_eq!(e.code(), "FM-E012");
        assert!(side(Some(Decimal::ONE), &[], "/sources/equity")
            .unwrap()
            .is_none());
        let listed = NotComputedEntry {
            output: "/balance_sheet/sources/equity".to_owned(),
            ..entry(&[&["/x"]], &[])
        };
        let found = side(None, std::slice::from_ref(&listed), "/sources/equity").unwrap();
        assert_eq!(found.unwrap().missing, ["/x"]);
    }

    /// AC30, R39, R65: two computed changes whose exact values differ are `FM-E012` naming the
    /// relation, whatever the changes shown; equal exact values are reconciled, also when the
    /// changes shown are one unit apart; two changes computed without their exact totals are
    /// a defect; a change not computed is not checked.
    #[test]
    fn the_relation_is_an_internal_invariant() {
        let mut c = change();
        c.change_in_total_funds_invested = Some(Decimal::ONE);
        c.change_in_total_sources = Some(Decimal::TWO);
        let (one, two) = (Exact::of(Decimal::ONE), Exact::of(Decimal::TWO));
        let equal = (one.clone(), one.clone());
        let differ = (one, two);
        let check = relation(&c, 3, Some(&equal)).unwrap();
        assert_eq!(check.status, CheckStatus::Reconciled);
        assert_eq!(check.pointer, "/value/changes/3");
        assert!(check.pointers.is_empty());
        c.change_in_total_sources = Some(Decimal::ONE);
        let e = relation(&c, 0, Some(&differ)).unwrap_err();
        assert_eq!(e.code(), "FM-E012");
        assert!(e.to_string().contains(RELATION), "{e}");
        assert_eq!(relation(&c, 0, None).unwrap_err().code(), "FM-E012");
        c.change_in_total_sources = None;
        for exact in [None, Some(&equal)] {
            assert_eq!(
                relation(&c, 0, exact).unwrap().status,
                CheckStatus::NotChecked
            );
        }
    }

    /// R37: one row per field of [`YearChange`], in the order of its fields, each writing its
    /// own field.
    #[test]
    fn the_table_writes_every_field_once_in_order() {
        let schema = schemars::schema_for!(YearChange);
        let value = serde_json::to_value(&schema).unwrap();
        let fields: Vec<&String> = value["properties"].as_object().unwrap().keys().collect();
        let rows: Vec<&str> = ROWS.iter().map(|r| r.field).collect();
        assert_eq!(fields[4..], rows);
        for (n, row) in ROWS.iter().enumerate() {
            let mut c = change();
            *(row.slot)(&mut c) = Some(Decimal::from(n));
            let v = serde_json::to_value(&c).unwrap();
            let written = v[row.field].to_string();
            assert_eq!(written.trim_matches('"'), n.to_string(), "{}", row.field);
            let nulls = ROWS.iter().filter(|r| v[r.field].is_null()).count();
            assert_eq!(nulls, ROWS.len() - 1, "{}", row.field);
        }
    }
}
