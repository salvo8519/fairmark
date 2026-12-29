//! Best effort (SPEC-0005 R6): an amount, or the sets of input pointers whose absence prevents
//! it, one per way to compute it (SPEC-0014 audit N1: a total given or derived from its parts).
//! Missing data is never an error and never a silent zero: a sum with a missing term is missing,
//! and carries every way to complete its missing terms, so `not_computed` can name them.

use crate::num::text;
use std::collections::BTreeSet;

use rust_decimal::Decimal;

use crate::error::{FairmarkError, Result};
use crate::explain::Explain;
use crate::num;
use crate::wide::Exact;

/// An amount in currency units, or the JSON pointers of the inputs it needs and lacks: a list
/// of alternatives, never empty, each a set of pointers that together let it be computed, in
/// the order they are offered (a total given before its parts).
#[derive(Debug, Clone)]
pub(crate) enum Partial {
    /// An amount as given, or as the engine shows it.
    Known(Decimal),
    /// A sum ([`Partial::sum`]): the amount shown, the exact sum of the values shown on its
    /// lines rounded once (the totals rule), and the exact value of the sum of the exact terms,
    /// with no rounding of any amount before it, which an identity compares (SPEC-0005 R64).
    Summed(Decimal, Exact),
    /// An amount known exactly that no decimal can show: a sum beyond the range of a decimal,
    /// held with its exact value alone so that the relations it enters are still decided
    /// (SPEC-0005 R65). Only `Checks::held` makes one, when it defers the `FM-E008` of the
    /// amount; `Checks::stop` then ends the year with the relations that differ or, when none
    /// does, with that `FM-E008`, so that no output is ever read from it.
    Beyond(Exact),
    Missing(Vec<BTreeSet<String>>),
}

/// The sign of a term in a sum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Sign {
    Plus,
    Minus,
}

impl Partial {
    pub(crate) const ZERO: Partial = Partial::Known(Decimal::ZERO);

    /// Missing for lack of the input at `pointer`.
    pub(crate) fn lacking(pointer: impl Into<String>) -> Self {
        Self::Missing(vec![BTreeSet::from([pointer.into()])])
    }

    /// Missing with no input that could supply it in this form (for example an output of the
    /// statutory form in a reclassified entry); the conventions say why.
    pub(crate) fn unavailable() -> Self {
        Self::Missing(vec![BTreeSet::new()])
    }

    /// A total: `self` when known, else the total given (`given`, what giving it lacks) first,
    /// then the ways to derive it from its parts (`derived`), when they are missing too.
    pub(crate) fn or_derived(given: &Partial, derived: &Partial) -> Partial {
        match (given, derived) {
            (Self::Known(_) | Self::Summed(..) | Self::Beyond(_), _) => given.clone(),
            (_, Self::Known(_) | Self::Summed(..) | Self::Beyond(_)) => derived.clone(),
            (Self::Missing(a), Self::Missing(b)) => {
                Self::Missing(minimal(a.iter().chain(b).cloned()))
            }
        }
    }

    pub(crate) fn of(value: Option<Decimal>, pointer: impl FnOnce() -> String) -> Self {
        match value {
            Some(v) => Self::Known(v),
            None => Self::lacking(pointer()),
        }
    }

    /// The amount shown; none when it is missing or beyond the range of a decimal.
    pub(crate) fn value(&self) -> Option<Decimal> {
        match self {
            Self::Known(v) | Self::Summed(v, _) => Some(*v),
            Self::Beyond(_) | Self::Missing(_) => None,
        }
    }

    /// The exact value: the amount itself, or the exact sum that was rounded once to show it;
    /// none when it is missing.
    pub(crate) fn exact(&self) -> Option<Exact> {
        match self {
            Self::Known(v) => Some(Exact::of(*v)),
            Self::Summed(_, exact) | Self::Beyond(exact) => Some(exact.clone()),
            Self::Missing(_) => None,
        }
    }

    /// A known amount from its exact value, rounded once; `FM-E008` beyond the decimal range.
    pub(crate) fn from_exact(exact: Exact) -> Result<Partial> {
        Ok(Self::Summed(num::once(&exact, "addition")?, exact))
    }

    /// `a − b` of two amounts, rounded once, with its exact value.
    pub(crate) fn difference(a: Decimal, b: Decimal) -> Result<Partial> {
        Self::Known(a).less(b)
    }

    /// What remains of a known amount after `amount` is taken from it: the exact value less
    /// `amount`, rounded once where it is shown, so that no partial difference is rounded
    /// (SPEC-0005 R63). A missing amount stays missing.
    pub(crate) fn less(&self, amount: Decimal) -> Result<Partial> {
        match self.exact() {
            Some(exact) => Self::from_exact(exact.sub(&Exact::of(amount))),
            None => Ok(self.clone()),
        }
    }

    pub(crate) fn is_known(&self) -> bool {
        matches!(self, Self::Known(_) | Self::Summed(..) | Self::Beyond(_))
    }

    /// The ways to complete the missing inputs, each a set of pointers; empty for a known
    /// amount.
    pub(crate) fn missing(&self) -> Vec<BTreeSet<String>> {
        match self {
            Self::Known(_) | Self::Summed(..) | Self::Beyond(_) => Vec::new(),
            Self::Missing(m) => m.clone(),
        }
    }

    /// The signed sum of `terms`: missing when a term is missing, with every way to complete
    /// the missing terms, one way of each combined. A known sum is the exact sum of the terms
    /// rounded once (the totals rule, `num::total`); `FM-E008` when the sum, not a partial
    /// sum, exceeds the decimal range. A sum with a term beyond the range (`Beyond`), whose
    /// `FM-E008` is already deferred, is held the same way: its exact value alone.
    pub(crate) fn sum(terms: &[(Sign, &Partial)]) -> Result<Partial> {
        let mut missing: Vec<BTreeSet<String>> = vec![BTreeSet::new()];
        let mut any_missing = false;
        let any_beyond = terms.iter().any(|(_, t)| matches!(t, Self::Beyond(_)));
        // The values shown, for the amount shown (the totals rule), and the exact values, for
        // the identities (SPEC-0005 R64).
        let mut shown = Vec::with_capacity(terms.len());
        let mut exact = Exact::zero();
        for (sign, term) in terms {
            match term {
                Self::Missing(m) => {
                    any_missing = true;
                    missing = minimal(
                        missing
                            .iter()
                            .flat_map(|so_far| {
                                m.iter()
                                    .map(move |way| so_far.union(way).cloned().collect())
                            })
                            .collect::<Vec<_>>(),
                    );
                }
                // A known term after a missing one adds to sums that the result never reads.
                Self::Known(_) | Self::Summed(..) | Self::Beyond(_) => {
                    let (v, e) = (
                        term.value().unwrap_or_default(),
                        term.exact().unwrap_or_else(Exact::zero),
                    );
                    match sign {
                        Sign::Plus => {
                            shown.push(v);
                            exact = exact.add(&e);
                        }
                        Sign::Minus => {
                            shown.push(-v);
                            exact = exact.sub(&e);
                        }
                    }
                }
            }
        }
        Ok(if any_missing {
            Self::Missing(missing)
        } else if any_beyond {
            Self::Beyond(exact)
        } else {
            // The amount shown is the exact sum of the values shown, rounded once (the totals
            // rule); beside it the exact value of the sum of the exact terms, which carries no
            // rounding of the amounts before it (SPEC-0005 R64).
            Self::Summed(num::total(shown)?, exact)
        })
    }

    /// The exact value of the signed sum of `terms`; none when a term is missing.
    pub(crate) fn exact_sum(terms: &[(Sign, &Partial)]) -> Option<Exact> {
        terms.iter().try_fold(Exact::zero(), |sum, (sign, term)| {
            let exact = term.exact()?;
            Some(match sign {
                Sign::Plus => sum.add(&exact),
                Sign::Minus => sum.sub(&exact),
            })
        })
    }

    /// Σ `terms`, all added.
    pub(crate) fn plus_all<'a>(terms: impl IntoIterator<Item = &'a Partial>) -> Result<Partial> {
        let terms: Vec<(Sign, &Partial)> = terms.into_iter().map(|t| (Sign::Plus, t)).collect();
        Self::sum(&terms)
    }

    /// `−self`.
    pub(crate) fn negated(&self) -> Result<Partial> {
        Self::sum(&[(Sign::Minus, self)])
    }
}

/// R52 (decision L2): an output of a statement that the year does not give is not computed, with
/// the pointer of the statement, where it would be zero or an empty list for want of items; an
/// output already not computed keeps its own pointers. The one rule of the balance sheet, the
/// income statement and the ESMA view.
pub(crate) fn of_statement(given: bool, statement: &str, amount: &Partial) -> Partial {
    if !given && amount.is_known() {
        Partial::lacking(statement)
    } else {
        amount.clone()
    }
}

/// R56 (finding L-2 of the audit of #545): why an adjustment is not applied to a year, in its
/// convention: its source not given, or its source not computed for want of the inputs of the
/// first way to compute it.
pub(crate) fn source_not_available(source: &str, read: &Partial) -> String {
    let first = read.missing().into_iter().next().unwrap_or_default();
    if first.is_empty() || (first.len() == 1 && first.contains(source)) {
        return format!("its source `{source}` is not given");
    }
    let named: Vec<String> = first.iter().map(|p| format!("`{p}`")).collect();
    format!(
        "its source `{source}` is not computed: {} not given",
        named.join(", ")
    )
}

/// `ways` without repetitions and without a way that needs more than another (a superset of
/// it), in the order given.
fn minimal(ways: impl IntoIterator<Item = BTreeSet<String>>) -> Vec<BTreeSet<String>> {
    let ways: Vec<BTreeSet<String>> = ways.into_iter().collect();
    let mut out: Vec<BTreeSet<String>> = Vec::new();
    for (i, way) in ways.iter().enumerate() {
        let covered = ways
            .iter()
            .enumerate()
            .any(|(j, other)| (other.is_subset(way) && other != way) || (other == way && j < i));
        if !covered {
            out.push(way.clone());
        }
    }
    out
}

/// The signed sum of named terms with its explain step: "label: a 10 + b 20 − c 5", value 25.
/// The step is written only when the total is known; a missing total is reported in
/// `not_computed` instead.
pub(crate) fn total(
    ex: &mut Explain,
    label: &str,
    terms: &[(Sign, &str, &Partial)],
) -> Result<Partial> {
    total_noted(ex, label, terms, "")
}

/// [`total`] with `note` after the terms of its step.
fn total_noted(
    ex: &mut Explain,
    label: &str,
    terms: &[(Sign, &str, &Partial)],
    note: &str,
) -> Result<Partial> {
    let signed: Vec<(Sign, &Partial)> = terms.iter().map(|(s, _, p)| (*s, *p)).collect();
    let result = Partial::sum(&signed)?;
    if let Some(value) = result.value() {
        ex.step(label, format!("{}{note}", formula_of(terms)), value);
    }
    Ok(result)
}

/// The terms of a step with their values shown: "a 10 + b 20 − c 5", or "none".
fn formula_of(terms: &[(Sign, &str, &Partial)]) -> String {
    let mut formula = String::new();
    for (k, (sign, name, term)) in terms.iter().enumerate() {
        let v = term.value().unwrap_or_default();
        match (k, sign) {
            (0, Sign::Plus) => formula.push_str(&format!("{name} {v}", v = text(v))),
            (0, Sign::Minus) => formula.push_str(&format!("− {name} {v}", v = text(v))),
            (_, Sign::Plus) => formula.push_str(&format!(" + {name} {v}", v = text(v))),
            (_, Sign::Minus) => formula.push_str(&format!(" − {name} {v}", v = text(v))),
        }
    }
    if terms.is_empty() {
        formula.push_str("none");
    }
    formula
}

/// A total with its rounding difference (SPEC-0005 R66).
pub(crate) struct Tied {
    /// The total: it shows the target when both are known.
    pub total: Partial,
    /// The rounding difference applied to the total: the target shown less the exact sum of the
    /// lines shown; zero whenever a decimal holds that sum, and zero when the total or the
    /// target is not computed, since none is applied then.
    pub rounding_difference: Decimal,
}

/// A total as the input gives it, tied to another amount ([`tied_total`]): what its step says
/// when the amount shown is not the amount given.
pub(crate) struct Given<'a> {
    /// The total in words, for example `total sources`.
    pub name: &'a str,
    /// The amount given.
    pub amount: Decimal,
    /// The amount it is tied to, in words, for example `total funds invested`.
    pub target: &'a str,
}

/// The label of the line of a rounding difference in a step.
pub(crate) const ROUNDING_DIFFERENCE: &str = "rounding difference";

/// The convention of the rounding differences (SPEC-0005 R66), stated once.
pub(crate) const ROUNDING_DIFFERENCE_CONVENTION: &str =
    "rounding difference: a total shown is the exact sum of the lines shown, rounded once, so \
     with amounts that need more digits together than a decimal holds two totals that are equal \
     exactly could be shown apart in their last digit; net income and total sources then carry \
     a line `rounding_difference`, in the statutory and in the reclassified form: the amount \
     that makes net income shown equal the exact net income rounded once (item 21 or the net \
     income as given, apart from the lease restatements) and total sources shown equal total \
     funds invested shown; it is zero otherwise (R66)";

/// The signed sum of `terms` tied to `target`, an amount equal to it on exact values that is
/// shown elsewhere (SPEC-0005 R66, maintainer decision of 2026-12-27): the total shows the
/// target, and the rounding difference is the target shown less the exact sum of the lines
/// shown, so that the step, written with that line when it is not zero, still adds up to the
/// last digit (the totals rule). The exact value of the total is the exact sum of the exact
/// terms, without the rounding difference. When the total or the target is missing, or cannot
/// be shown (`Partial::Beyond`), the total is the plain one of [`total`] and no rounding
/// difference is applied: it is zero. A target that differs from the sum on exact values is a
/// defect of the caller, which ties only amounts found equal (`FM-E012`). When the input gives
/// the total (`given`) and the amount shown is not the amount given, the step says so after
/// its terms (numerical audit of pull request #570, S4).
pub(crate) fn tied_total(
    ex: &mut Explain,
    label: &str,
    terms: &[(Sign, &str, &Partial)],
    target: &Partial,
    given: Option<Given<'_>>,
) -> Result<Tied> {
    let signed: Vec<(Sign, &Partial)> = terms.iter().map(|(s, _, p)| (*s, *p)).collect();
    let sum = Partial::sum(&signed)?;
    let (Some(exact), Some(shown), Some(_)) = (sum.exact(), target.value(), sum.value()) else {
        return Ok(Tied {
            total: total(ex, label, terms)?,
            rounding_difference: Decimal::ZERO,
        });
    };
    if !target
        .exact()
        .is_some_and(|tied| tied.compare(&exact).is_eq())
    {
        return Err(FairmarkError::Internal(
            "statements: a total tied to an amount that differs from it",
        ));
    }
    let note = match given {
        Some(Given {
            name,
            amount,
            target,
        }) if amount != shown => format!(
            "; {name} is given as {amount}: it equals {target} on exact values and is shown as \
             {target} (R66)",
            amount = text(amount)
        ),
        _ => String::new(),
    };
    // The exact sum of the lines as shown, each with its sign.
    let lines = Exact::sum(terms.iter().map(|(sign, _, term)| {
        let value = term.value().unwrap_or_default();
        match sign {
            Sign::Plus => value,
            Sign::Minus => -value,
        }
    }));
    // The target and the lines shown are decimals, so their difference has at most 28 decimal
    // places; it is the rounding of the lines accumulated up to the total, hundreds of units
    // of its last digit at most in the audit of pull request #570 (316 observed), so a
    // decimal holds it and `once` rounds nothing. A difference that a decimal could not hold
    // would be `FM-E008`, never a difference rounded.
    let difference = num::once(&Exact::of(shown).sub(&lines), "subtraction")?;
    if difference.is_zero() {
        total_noted(ex, label, terms, &note)?;
    } else {
        ex.step(
            format!("Rounding difference, {label}"),
            format!(
                "{shown} − ({lines}), the amount shown less the exact sum of the lines shown",
                shown = text(shown),
                lines = formula_of(terms)
            ),
            difference,
        );
        let rounding = Partial::Known(difference);
        let mut with_difference = terms.to_vec();
        with_difference.push((Sign::Plus, ROUNDING_DIFFERENCE, &rounding));
        total_noted(ex, label, &with_difference, &note)?;
    }
    Ok(Tied {
        total: Partial::Summed(shown, exact),
        rounding_difference: difference,
    })
}

/// A reconciliation (R19, R32): `terms` (the start first, then its lines) against `end`.
/// `None` when a side is missing; the internal defect `FM-E012` (`defect`) when both are known
/// and differ, which the computation rules out; otherwise the step with every term
/// substituted, and the end.
pub(crate) fn reconcile(
    ex: &mut Explain,
    label: &str,
    terms: &[(Sign, &str, &Partial)],
    end: &Partial,
    defect: &'static str,
) -> Result<Option<Decimal>> {
    let signed: Vec<(Sign, &Partial)> = terms.iter().map(|(s, _, p)| (*s, *p)).collect();
    let sum = Partial::sum(&signed)?;
    let (Some(sum), Some(exact_end), Some(e)) = (sum.exact(), end.exact(), end.value()) else {
        return Ok(None);
    };
    // The identity compares exact values, never the rounded ones shown (maintainer decision of
    // 2026-12-26, SPEC-0005 R64): a consistent statement never fails it.
    if !sum.compare(&exact_end).is_eq() {
        return Err(crate::error::FairmarkError::Internal(defect));
    }
    total(ex, label, terms)?;
    Ok(Some(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(v: i64) -> Partial {
        Partial::Known(Decimal::from(v))
    }

    /// Fourth round, audit B1: a sum with a term that no decimal can show is held the same
    /// way, with its exact value alone and no amount shown, also when the sum itself is within
    /// the range: 2M − M = M with M = 2^96 − 1 (by hand). A sum shown would have counted the
    /// term as zero.
    #[test]
    fn a_sum_with_a_term_beyond_the_range_has_no_amount_shown() {
        let m = Decimal::MAX;
        let beyond = Partial::Beyond(Exact::of(m).add(&Exact::of(m)));
        let known = Partial::Known(m);
        let terms = [(Sign::Plus, &beyond), (Sign::Minus, &known)];
        let sum = Partial::sum(&terms).unwrap();
        assert!(sum.is_known());
        assert_eq!(sum.value(), None);
        assert!(sum.exact().unwrap().compare(&Exact::of(m)).is_eq());
        assert!(Partial::exact_sum(&terms)
            .unwrap()
            .compare(&Exact::of(m))
            .is_eq());
        let lacking = Partial::lacking("/x");
        assert!(Partial::exact_sum(&[(Sign::Plus, &beyond), (Sign::Plus, &lacking)]).is_none());
        // A term beyond the range ties to nothing: no rounding difference, no step.
        let mut ex = Explain::new("test");
        let named = [(Sign::Plus, "a", &beyond), (Sign::Minus, "b", &known)];
        let Ok(tied) = tied_total(&mut ex, "Total", &named, &known, None) else {
            panic!("a total with a term beyond the range");
        };
        assert_eq!(tied.total.value(), None);
        assert_eq!(tied.rounding_difference, Decimal::ZERO);
    }

    /// Fourth round, review finding 3: a total is tied only to an amount equal to it on exact
    /// values. Lines of 60 and 40 tied to 100 show 100 with no rounding difference; tied to
    /// 101 they are a defect of the caller, `FM-E012`, never a total shown as 101 with a
    /// rounding difference of 1.
    #[test]
    fn a_total_is_tied_only_to_an_amount_equal_to_it() {
        let (a, b) = (k(60), k(40));
        let terms = [(Sign::Plus, "a", &a), (Sign::Plus, "b", &b)];
        let mut ex = Explain::new("test");
        let tied = tied_total(&mut ex, "Total", &terms, &k(100), None).unwrap();
        assert_eq!(tied.total.value(), Some(Decimal::from(100)));
        assert_eq!(tied.rounding_difference, Decimal::ZERO);
        let Err(error) = tied_total(&mut ex, "Total", &terms, &k(101), None) else {
            panic!("a total tied to an amount that differs from it");
        };
        assert_eq!(error.code(), "FM-E012", "{error}");
    }

    /// Issue #561 (maintainer decision of 2026-12-26): what remains of a source after the
    /// amounts taken from it is the exact difference, rounded once. 10^27 − 0.04 − 0.04 is
    /// 999999999999999999999999999.92 exactly (Python `fractions`), rounded once to
    /// 999999999999999999999999999.9; one subtraction at a time gave 10^27 − 0.04 = 10^27 and
    /// again 10^27. The comparison is decided on the exact value.
    #[test]
    fn what_remains_after_amounts_taken_is_exact_and_rounded_once() {
        let d = |s: &str| s.parse::<Decimal>().unwrap();
        let rest = Partial::Known(d("1000000000000000000000000000"))
            .less(d("0.04"))
            .unwrap()
            .less(d("0.04"))
            .unwrap();
        assert_eq!(rest.value(), Some(d("999999999999999999999999999.9")));
        let remains = super::super::checks::Side::of("what remains", Vec::new(), &rest);
        let amount = |s: &str| super::super::checks::Side::new("an amount", Vec::new(), Some(d(s)));
        assert!(amount("1000000000000000000000000000").exceeds(&remains));
        assert!(!amount("999999999999999999999999999.9").exceeds(&remains));
        // Less 999999999999999999999999999.9 again, exactly 0.02 remains (Python `fractions`);
        // one subtraction at a time left 0.1.
        let last = rest.less(d("999999999999999999999999999.9")).unwrap();
        assert_eq!(last.value(), Some(d("0.02")));
        let remains = super::super::checks::Side::of("what remains", Vec::new(), &last);
        assert!(!amount("0.02").exceeds(&remains));
        assert!(amount("0.03").exceeds(&remains));
    }

    #[test]
    fn a_missing_term_makes_the_sum_missing_with_every_pointer() {
        let a = Partial::lacking("/b");
        let b = Partial::lacking("/a");
        let s = Partial::sum(&[(Sign::Plus, &k(1)), (Sign::Minus, &a), (Sign::Plus, &b)]).unwrap();
        assert_eq!(
            s.missing(),
            [BTreeSet::from(["/a".to_owned(), "/b".to_owned()])]
        );
        assert_eq!(s.value(), None);
    }

    #[test]
    fn known_terms_are_added_exactly_with_their_signs() {
        let s = Partial::sum(&[(Sign::Plus, &k(10)), (Sign::Minus, &k(3))]).unwrap();
        assert_eq!(s.value(), Some(Decimal::from(7)));
        assert_eq!(Partial::plus_all([]).unwrap().value(), Some(Decimal::ZERO));
        assert_eq!(k(4).negated().unwrap().value(), Some(Decimal::from(-4)));
    }

    #[test]
    fn the_step_substitutes_every_term() {
        let mut ex = Explain::new("t");
        let t = total(
            &mut ex,
            "Invested capital",
            &[
                (Sign::Plus, "operating fixed assets", &k(100)),
                (Sign::Plus, "operating working capital", &k(50)),
                (Sign::Minus, "operating provisions", &k(30)),
            ],
        )
        .unwrap();
        assert_eq!(t.value(), Some(Decimal::from(120)));
        assert_eq!(
            ex.steps[0].formula,
            "operating fixed assets 100 + operating working capital 50 − operating provisions 30"
        );
        let missing = total(&mut ex, "x", &[(Sign::Plus, "a", &Partial::lacking("/a"))]).unwrap();
        assert!(!missing.is_known());
        assert_eq!(ex.steps.len(), 1);
    }

    #[test]
    fn an_unavailable_term_keeps_the_sum_missing() {
        let s =
            Partial::sum(&[(Sign::Plus, &k(1)), (Sign::Plus, &Partial::unavailable())]).unwrap();
        assert!(!s.is_known());
        assert_eq!(s.missing(), [BTreeSet::new()]);
    }

    /// A repeated way is kept where it first appears (mutants of PR #450).
    #[test]
    fn minimal_keeps_the_first_of_repeated_ways() {
        let set = |p: &str| BTreeSet::from([p.to_owned()]);
        assert_eq!(
            minimal([set("/a"), set("/b"), set("/a")]),
            [set("/a"), set("/b")]
        );
    }

    /// SPEC-0014 audit N1: a total lists itself given first, then the ways to derive it; a sum
    /// combines one way of each missing term, keeping only the ways no other way includes.
    #[test]
    fn every_way_to_complete_a_total_is_kept() {
        let set = |p: &[&str]| p.iter().map(|x| (*x).to_owned()).collect::<BTreeSet<_>>();
        let parts = Partial::sum(&[
            (Sign::Plus, &Partial::lacking("/gross")),
            (Sign::Minus, &Partial::lacking("/accumulated")),
        ])
        .unwrap();
        let net = Partial::or_derived(&Partial::lacking("/total"), &parts);
        assert_eq!(
            net.missing(),
            [set(&["/total"]), set(&["/accumulated", "/gross"])]
        );
        let derived = Partial::or_derived(&Partial::lacking("/t"), &k(1));
        assert_eq!(derived.value(), Some(Decimal::ONE));
        assert_eq!(
            Partial::or_derived(&k(2), &parts).value(),
            Some(Decimal::TWO)
        );
        let s = Partial::sum(&[
            (Sign::Plus, &net),
            (Sign::Plus, &Partial::lacking("/other")),
        ])
        .unwrap();
        assert_eq!(
            s.missing(),
            [
                set(&["/other", "/total"]),
                set(&["/accumulated", "/gross", "/other"])
            ]
        );
        // A way that includes another is dropped; a repeated way is kept once.
        let a = Partial::or_derived(&Partial::lacking("/x"), &Partial::lacking("/x"));
        assert_eq!(a.missing(), [set(&["/x"])]);
        let both = Partial::sum(&[(Sign::Plus, &a), (Sign::Plus, &net)]).unwrap();
        assert_eq!(
            both.missing(),
            [
                set(&["/total", "/x"]),
                set(&["/accumulated", "/gross", "/x"])
            ]
        );
    }

    #[test]
    fn overflow_is_fm_e008() {
        let max = Partial::Known(Decimal::MAX);
        let e = Partial::sum(&[(Sign::Plus, &max), (Sign::Plus, &max)]).unwrap_err();
        assert_eq!(e.code(), "FM-E008");
    }
}
