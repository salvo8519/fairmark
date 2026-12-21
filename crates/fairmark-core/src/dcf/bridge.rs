//! The lines from the discounted value to equity value, shared by both bases of the DCF
//! (SPEC-0001 R23 to R26): labelled non-operating assets added, labelled claims (debt-like
//! items, non-controlling interests) subtracted, each echoed in `explain`.
//!
//! Each basis assembles its own bridge from these pieces (`dcf.fcff`: R23, `dcf.fcfe`: R24);
//! the checks, the explain steps and the conventions are written once, here.

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::diagnostics::WarningCode;
use crate::error::{locate_overflow, FairmarkError, Found, Reason, Result};
use crate::explain::Explain;
use crate::num::{add, text};
use crate::tv::Line;

/// A claim on the value of the company other than the net financial position, subtracted from
/// enterprise value to reach equity value: a debt-like item or a non-controlling interest
/// (R25). Fairmark subtracts the amount as given and does not choose how it is measured.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BridgeClaim {
    /// What the claim is, for example "Unfunded pension obligation" or "30% of Subsidiary A".
    /// Not empty.
    pub label: String,
    /// Amount at the valuation date, in currency units, zero or more; subtracted.
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub value: Decimal,
    /// How the amount was measured, stated by the analyst: `book_value`, `market_value`,
    /// `fair_value`, `present_value` or `other` (then describe it in `basis_note`). Required,
    /// no default. Reported with the amount, never used in the calculation.
    pub measurement_basis: MeasurementBasis,
    /// Free text that qualifies the basis, for example "net of tax" or "49% of the book value
    /// of equity of the subsidiary"; required with `other`, optional otherwise, never empty
    /// when given. Reported, never used in the calculation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis_note: Option<String>,
}

/// How the amount of a bridge claim was measured (Decision 21). Fairmark does not choose the
/// basis: the analyst states it and the result reports it next to the amount.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MeasurementBasis {
    /// Book value per the accounts at the valuation date.
    BookValue,
    /// Quoted market price at the valuation date.
    MarketValue,
    /// Fair value as defined by IFRS 13.
    FairValue,
    /// Present value of the obligation, for example unfunded pensions or provisions.
    PresentValue,
    /// Another basis, described in `basis_note` (required).
    Other,
}

impl MeasurementBasis {
    /// The JSON value and its meaning, as reported in `explain`.
    fn describe(self) -> (&'static str, &'static str) {
        match self {
            Self::BookValue => ("book_value", "book value per the accounts"),
            Self::MarketValue => ("market_value", "quoted market price"),
            Self::FairValue => ("fair_value", "fair value as defined by IFRS 13"),
            Self::PresentValue => ("present_value", "present value of the obligation"),
            Self::Other => ("other", "described in the note"),
        }
    }
}

/// R25, R27: the lines of the bridge are checked before any calculation: each non-operating
/// asset, debt-like item and non-controlling interest has a label and a value of zero or more,
/// and each claim a note when its basis is `other`. Every refusal names the field by its JSON
/// pointer and states the fix.
pub(crate) fn check_lines(
    non_operating_assets: &[Line],
    debt_like_items: &[BridgeClaim],
    non_controlling_interests: &[BridgeClaim],
    asset_sign_rule: &str,
    f: &mut Found,
) {
    for (i, a) in non_operating_assets.iter().enumerate() {
        check_labelled_amount(
            &format!("{NON_OPERATING_ASSETS}/{i}"),
            &a.label,
            a.value,
            "name the asset",
            asset_sign_rule,
            f,
        );
    }
    check_claims(
        debt_like_items,
        "debt_like_items",
        "a debt-like item is zero or more (an asset belongs in `non_operating_assets`)",
        f,
    );
    check_claims(
        non_controlling_interests,
        "non_controlling_interests",
        "a non-controlling interest is zero or more (SPEC-0001 R25); give zero or a positive \
         amount",
        f,
    );
}

/// R25, R27: a bridge line at `pointer` has a value of zero or more and a label that is not
/// empty; each refusal names the field by its JSON pointer and states the fix.
fn check_labelled_amount(
    pointer: &str,
    label: &str,
    value: Decimal,
    label_fix: &str,
    sign_rule: &str,
    f: &mut Found,
) {
    if value.is_sign_negative() && !value.is_zero() {
        f.push(
            FairmarkError::InvalidInput(format!(
                "`{pointer}/value` is {value}; {sign_rule}",
                value = text(value)
            ))
            .at(format!("{pointer}/value"), Reason::Sign)
            .expected(["zero or more"])
            .fix("give the amount as zero or more"),
        );
    }
    if label.trim().is_empty() {
        f.push(
            FairmarkError::InvalidInput(format!("`{pointer}/label` is empty; {label_fix}"))
                .at(format!("{pointer}/label"), Reason::Blank)
                .fix(label_fix),
        );
    }
}

/// R25, R27, Decision 21: every claim has a label, a value of zero or more and a note when the
/// basis is `other`; each refusal names the field by its JSON pointer and states the fix.
fn check_claims(claims: &[BridgeClaim], field: &str, sign_rule: &str, f: &mut Found) {
    for (i, c) in claims.iter().enumerate() {
        check_labelled_amount(
            &format!("/{field}/{i}"),
            &c.label,
            c.value,
            "name the item",
            sign_rule,
            f,
        );
        let at = format!("/{field}/{i}/basis_note");
        let blank = c.basis_note.as_deref().map(|n| n.trim().is_empty());
        match (blank, c.measurement_basis) {
            (None | Some(true), MeasurementBasis::Other) => {
                f.push(
                    FairmarkError::InvalidInput(format!(
                        "`{at}` is missing or empty; with `measurement_basis` `other`, \
                         describe in `basis_note` how the amount was measured, for example \
                         \"settlement amount, undiscounted\", or choose `book_value`, \
                         `market_value`, `fair_value` or `present_value`"
                    ))
                    .at(at.clone(), Reason::Missing)
                    .between([at, format!("/{field}/{i}/measurement_basis")])
                    .fix(
                        "describe in `basis_note` how the amount was measured, or choose \
                         another `measurement_basis`",
                    ),
                );
            }
            (Some(true), _) => {
                f.push(
                    FairmarkError::InvalidInput(format!(
                        "`{at}` is empty; write the note or remove the field"
                    ))
                    .at(at, Reason::Blank)
                    .fix("write the note, or remove the field"),
                );
            }
            _ => {}
        }
    }
}

/// JSON pointer of the non-operating assets, in the input of every DCF method.
pub(crate) const NON_OPERATING_ASSETS: &str = "/non_operating_assets";
/// JSON pointer of the debt-like items, in the input of every DCF method.
pub(crate) const DEBT_LIKE_ITEMS: &str = "/debt_like_items";
/// JSON pointer of the non-controlling interests, in the input of every DCF method.
pub(crate) const NON_CONTROLLING_INTERESTS: &str = "/non_controlling_interests";
/// JSON pointer of the net financial position, in the input of `dcf.fcff`.
pub(crate) const NET_FINANCIAL_POSITION: &str = "/net_financial_position";

/// Which bridge lines a DCF input gives: the one list of the inputs that move a value of the
/// bridge, for the fields named by a value beyond the decimal range (SPEC-0015 decision D27,
/// SPEC-0016 code review B1). `dcf.fcfe` gives no net financial position.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GivenLines {
    pub non_operating_assets: bool,
    pub net_financial_position: bool,
    pub debt_like_items: bool,
    pub non_controlling_interests: bool,
}

impl GivenLines {
    /// The lines given between the value of the discounted flows and the enterprise value.
    pub(crate) fn enterprise(self) -> Vec<&'static str> {
        self.pointers(false)
    }

    /// The lines given between the value of the discounted flows and the equity value, in the
    /// order of the bridge.
    pub(crate) fn equity(self) -> Vec<&'static str> {
        self.pointers(true)
    }

    fn pointers(self, equity: bool) -> Vec<&'static str> {
        [
            (NON_OPERATING_ASSETS, self.non_operating_assets),
            (
                NET_FINANCIAL_POSITION,
                equity && self.net_financial_position,
            ),
            (DEBT_LIKE_ITEMS, equity && self.debt_like_items),
            (
                NON_CONTROLLING_INTERESTS,
                equity && self.non_controlling_interests,
            ),
        ]
        .into_iter()
        .filter_map(|(field, given)| given.then_some(field))
        .collect()
    }
}

/// R25: each non-operating asset as an explain step, "none given" when there is none, and
/// their sum; a sum beyond the decimal range names the assets (SPEC-0015 decision D27).
pub(crate) fn non_operating_assets_total(ex: &mut Explain, assets: &[Line]) -> Result<Decimal> {
    let mut total = Decimal::ZERO;
    if assets.is_empty() {
        ex.convention("non-operating assets: none given");
    }
    for a in assets {
        ex.step(
            format!("Non-operating asset: {}", a.label),
            "as given",
            a.value,
        );
        total = add(total, a.value).map_err(locate_overflow(NON_OPERATING_ASSETS, &[]))?;
    }
    Ok(total)
}

/// R25: each claim as an explain step labelled with its basis, its stated basis as a
/// convention, and the total with the values substituted; a total beyond the decimal range
/// names `field`, the pointer of the claims (SPEC-0015 decision D27).
pub(crate) fn claims_total(
    ex: &mut Explain,
    claims: &[BridgeClaim],
    field: &str,
    singular: &str,
    plural: &str,
) -> Result<Decimal> {
    if claims.is_empty() {
        ex.convention(format!("{}: none given", plural.to_lowercase()));
        return Ok(Decimal::ZERO);
    }
    let mut total = Decimal::ZERO;
    let mut terms = Vec::with_capacity(claims.len());
    for c in claims {
        let (basis, meaning) = c.measurement_basis.describe();
        let (in_label, note) = match &c.basis_note {
            Some(n) => (format!("{basis}: {n}"), format!("; note: {n}")),
            None => (basis.to_owned(), String::new()),
        };
        ex.step(
            format!("{singular}: {} ({in_label})", c.label),
            "as given",
            c.value,
        );
        ex.convention(format!(
            "{} '{}': measurement basis {basis} ({meaning}), stated by the analyst{note}",
            singular.to_lowercase(),
            c.label,
        ));
        total = add(total, c.value).map_err(locate_overflow(field, &[]))?;
        terms.push(text(c.value).to_string());
    }
    ex.step(format!("{plural}, total"), terms.join(" + "), total);
    Ok(total)
}

/// R26: a negative equity value is reported as a warning, never floored at zero and never
/// refused; `reason` says what made it negative on the caller's basis.
pub(crate) fn warn_if_negative(ex: &mut Explain, equity_value: Decimal, reason: &str) {
    if equity_value.is_sign_negative() && !equity_value.is_zero() {
        ex.warn(
            WarningCode::NegativeEquityValue,
            Some("/value/equity_value".to_owned()),
            format!(
                "the equity value is negative ({equity_value}): {reason}; it is reported as \
                 computed, not floored at zero",
                equity_value = text(equity_value)
            ),
        );
    }
}
