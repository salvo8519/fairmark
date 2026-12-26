//! The lines from the discounted value to equity value, shared by both bases of the DCF
//! (SPEC-0001 R23 to R26): labelled non-operating assets added, labelled claims (debt-like
//! items, non-controlling interests) subtracted, each echoed in `explain`.
//!
//! One bridge serves both bases ([`BridgeInput`]): `dcf.fcff` adds the non-operating assets to
//! the value of operations to reach enterprise value, then subtracts the net financial
//! position and the claims (R23); `dcf.fcfe` adds the assets to the present value of the FCFE
//! and subtracts the claims (R24). The checks, the defaults of the lists, the explain steps
//! and the conventions are written once, here.

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::acquisition::{self, EntryPriceBasis};
use super::engine::EngineOutput;
use crate::diagnostics::WarningCode;
use crate::error::{locate_overflow, FairmarkError, Found, Reason, Result};
use crate::explain::{DefaultApplied, Explain};
use crate::num::{operand, text, total};
use crate::ratios::{NetFinancialPosition, NFP_CONVENTION};
use crate::tv::{Line, TerminalBasis};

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
fn check_lines(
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
        "a non-controlling interest is zero or more; give zero or a positive amount",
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
    if value < Decimal::ZERO {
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

/// The label of the step of the equity basis before the claims: the present value of the FCFE
/// and the terminal value plus the non-operating assets.
const GROSS_EQUITY: &str =
    "Present value of the explicit FCFE and the terminal value, plus non-operating assets";

/// The reason of the default `[]` of a bridge list not given (R47).
const NOT_GIVEN: &str = "no item of this kind enters the bridge";

/// True for a bridge list absent or empty: neither is written into the input that
/// `meta.input_hash` reads, so an absent list and `[]` hash alike (R47). The schema states the
/// default `[]` with `extend`, because a default skipped when serialised is not written.
pub(crate) fn absent_or_empty<T>(list: &Option<Vec<T>>) -> bool {
    list.as_ref().is_none_or(Vec::is_empty)
}

/// R47 (ADR 0014 G3): each bridge list not given takes its documented default `[]`, filled in
/// and listed in input order; a list given, even `[]`, is left as it is.
pub(crate) fn list_defaults(
    assets: &mut Option<Vec<Line>>,
    debt_like_items: &mut Option<Vec<BridgeClaim>>,
    non_controlling_interests: &mut Option<Vec<BridgeClaim>>,
) -> Vec<DefaultApplied> {
    let mut out = Vec::new();
    let mut fill = |absent: bool, pointer: &str| {
        if absent {
            out.push(DefaultApplied::new(
                pointer,
                serde_json::json!([]),
                NOT_GIVEN,
            ));
        }
    };
    fill(assets.is_none(), NON_OPERATING_ASSETS);
    fill(debt_like_items.is_none(), DEBT_LIKE_ITEMS);
    fill(
        non_controlling_interests.is_none(),
        NON_CONTROLLING_INTERESTS,
    );
    assets.get_or_insert_with(Vec::new);
    debt_like_items.get_or_insert_with(Vec::new);
    non_controlling_interests.get_or_insert_with(Vec::new);
    out
}

/// The bridge fields of a DCF input, for both bases (R23 to R25, SPEC-0016 R14): the lists
/// after their defaults, the net financial position as given (refused on the equity basis) and
/// the entry price.
pub(crate) struct BridgeInput<'a> {
    pub basis: TerminalBasis,
    pub net_financial_position: Option<&'a NetFinancialPosition>,
    pub non_operating_assets: &'a [Line],
    pub debt_like_items: &'a [BridgeClaim],
    pub non_controlling_interests: &'a [BridgeClaim],
    pub entry_price: Option<Decimal>,
    pub entry_price_basis: Option<EntryPriceBasis>,
}

/// The values of the bridge, for the output of each basis.
pub(crate) struct Bridged {
    pub non_operating_assets_total: Decimal,
    /// The value of operations plus the non-operating assets; `None` on the equity basis.
    pub enterprise_value: Option<Decimal>,
    /// The net financial position subtracted; `None` when none is given (the default of zero,
    /// Decision 25) and on the equity basis.
    pub net_financial_position: Option<Decimal>,
    pub debt_like_items_total: Decimal,
    pub non_controlling_interests_total: Decimal,
    pub equity_value: Decimal,
}

impl BridgeInput<'_> {
    /// Every check of the bridge, before any calculation, each refusal kept for the engine to
    /// report with its own (ADR 0014 G5): on the equity basis a net financial position is
    /// refused here, with the other refusals (R43, Decision 9).
    pub(crate) fn check(&self) -> Found {
        let mut found = Found::new();
        if self.basis == TerminalBasis::Equity && self.net_financial_position.is_some() {
            found.push(
                FairmarkError::MixedBasis(format!(
                    "`{NET_FINANCIAL_POSITION}` is given, but this DCF values on the equity \
                     basis: the FCFE already include the debt through interest and net \
                     borrowing, so subtracting the net financial position would count it twice; \
                     remove it. Give cash that the FCFE do not reflect in \
                     `{NON_OPERATING_ASSETS}`, or value the enterprise with dcf.fcff, which \
                     subtracts the net financial position"
                ))
                .at(NET_FINANCIAL_POSITION, Reason::Conflict)
                .fix(format!("remove `{NET_FINANCIAL_POSITION}`")),
            );
        }
        let asset_sign_rule = match self.basis {
            TerminalBasis::Enterprise => {
                "a non-operating asset is zero or more (obligations belong in the net financial \
                 position)"
            }
            TerminalBasis::Equity => {
                "a non-operating asset is zero or more (obligations whose cash flows are not in \
                 the FCFE belong in `debt_like_items`)"
            }
        };
        check_lines(
            self.non_operating_assets,
            self.debt_like_items,
            self.non_controlling_interests,
            asset_sign_rule,
            &mut found,
        );
        acquisition::check(
            &mut found,
            self.entry_price,
            self.entry_price_basis,
            self.basis,
        );
        found
    }

    /// The totals of the bridge that follow the totals rule (Decision 34), in the words of
    /// [`crate::num::totals_convention`]: the net financial position only when it is given
    /// (otherwise zero is subtracted, its documented default, Decision 25).
    pub(crate) fn totals(&self) -> &'static str {
        match (self.basis, self.net_financial_position.is_some()) {
            (TerminalBasis::Enterprise, true) => {
                "the non-operating assets, the enterprise value, the net financial position, the \
                 debt-like items, the non-controlling interests and the equity value"
            }
            (TerminalBasis::Enterprise, false) => {
                "the non-operating assets, the enterprise value, the debt-like items, the \
                 non-controlling interests and the equity value"
            }
            (TerminalBasis::Equity, _) => {
                "the non-operating assets, the present value of the explicit FCFE and the \
                 terminal value plus the non-operating assets, the debt-like items, the \
                 non-controlling interests and the equity value"
            }
        }
    }

    /// The bridge lines given, for the fields named by a value beyond the decimal range.
    pub(crate) fn given_lines(&self) -> GivenLines {
        GivenLines {
            non_operating_assets: !self.non_operating_assets.is_empty(),
            net_financial_position: self.basis == TerminalBasis::Enterprise
                && self.net_financial_position.is_some(),
            debt_like_items: !self.debt_like_items.is_empty(),
            non_controlling_interests: !self.non_controlling_interests.is_empty(),
        }
    }

    /// R23 to R26: from `start` (the value of operations on the enterprise basis, the present
    /// value of the FCFE and the terminal value on the equity basis) to equity value, every
    /// line echoed in `explain`. A value beyond the decimal range names the inputs of the
    /// engine, then the lines given that it adds (SPEC-0015 decision D27).
    pub(crate) fn apply(
        &self,
        ex: &mut Explain,
        start: Decimal,
        out: &EngineOutput,
    ) -> Result<Bridged> {
        let enterprise = self.basis == TerminalBasis::Enterprise;
        ex.convention("bridge items measured at the valuation date, as given");
        ex.convention(if enterprise {
            "bridge signs: non-operating assets added to the value of operations; net financial \
             position (positive for net debt), debt-like items and non-controlling interests \
             subtracted from enterprise value; every debt-like item and non-controlling interest \
             is zero or more"
        } else {
            "bridge signs (equity basis): non-operating assets added to the present value of the \
             explicit flows and the terminal value; debt-like items and non-controlling interests \
             subtracted; every debt-like item and non-controlling interest is zero or more"
        });
        let assets = non_operating_assets_total(ex, self.non_operating_assets)?;
        let (enterprise_value, nfp) = if enterprise {
            let added: &[&str] = if self.non_operating_assets.is_empty() {
                &[]
            } else {
                &[NON_OPERATING_ASSETS]
            };
            let ev = total([start, assets]).map_err(out.beyond_range(added))?;
            ex.step(
                "Enterprise value",
                format!("{} + {}", text(start), operand(assets)),
                ev,
            );
            let nfp = match self.net_financial_position {
                Some(p) => {
                    ex.convention(NFP_CONVENTION);
                    Some(
                        p.total(ex, "valuation date")
                            .map_err(locate_overflow(NET_FINANCIAL_POSITION, &[]))?,
                    )
                }
                None => None,
            };
            (Some(ev), nfp)
        } else {
            (None, None)
        };
        let debt_like = claims_total(
            ex,
            self.debt_like_items,
            DEBT_LIKE_ITEMS,
            "Debt-like item",
            "Debt-like items",
        )?;
        let non_controlling = claims_total(
            ex,
            self.non_controlling_interests,
            NON_CONTROLLING_INTERESTS,
            "Non-controlling interest",
            "Non-controlling interests",
        )?;
        let lines = self.given_lines().equity();
        let (equity_value, formula) = match enterprise_value {
            Some(ev) => {
                if nfp.is_none() {
                    self.warn_no_net_financial_position(ex);
                }
                let nfp_subtracted = nfp.unwrap_or(Decimal::ZERO);
                // The totals rule (Decision 34): one exact sum of the values shown, rounded
                // once, so no partial difference is rounded or leaves the decimal range.
                let v = total([ev, -nfp_subtracted, -debt_like, -non_controlling])
                    .map_err(out.beyond_range(&lines))?;
                let formula = format!(
                    "{} − {} − {} − {}",
                    text(ev),
                    operand(nfp_subtracted),
                    operand(debt_like),
                    operand(non_controlling)
                );
                (v, formula)
            }
            None => {
                // The line of the equity basis that matches the enterprise value: two totals of
                // the same values shown, so the equity value of `dcf.fcfe` equals that of
                // `dcf.fcff` without a net financial position to the last digit (R22 to R24).
                let added: &[&str] = if self.non_operating_assets.is_empty() {
                    &[]
                } else {
                    &[NON_OPERATING_ASSETS]
                };
                let gross = total([start, assets]).map_err(out.beyond_range(added))?;
                ex.step(
                    GROSS_EQUITY,
                    format!("{} + {}", text(start), operand(assets)),
                    gross,
                );
                let v = total([gross, -debt_like, -non_controlling])
                    .map_err(out.beyond_range(&lines))?;
                let formula = format!(
                    "{} − {} − {}",
                    text(gross),
                    operand(debt_like),
                    operand(non_controlling)
                );
                (v, formula)
            }
        };
        warn_if_negative(
            ex,
            equity_value,
            if enterprise {
                "the claims subtracted exceed the enterprise value"
            } else {
                "the present value of the FCFE and the terminal value plus the non-operating \
                 assets is below the claims subtracted"
            },
        );
        ex.step("Equity value", formula, equity_value);
        Ok(Bridged {
            non_operating_assets_total: assets,
            enterprise_value,
            net_financial_position: nfp,
            debt_like_items_total: debt_like,
            non_controlling_interests_total: non_controlling,
            equity_value,
        })
    }

    /// Decision 25: zero is subtracted as the documented default reported in
    /// `meta.defaults_applied`, with a warning that names only the claims given.
    fn warn_no_net_financial_position(&self, ex: &mut Explain) {
        let rest = match (
            self.debt_like_items.is_empty(),
            self.non_controlling_interests.is_empty(),
        ) {
            (true, true) => "",
            (false, true) => " less the debt-like items given",
            (true, false) => " less the non-controlling interests given",
            (false, false) => " less the debt-like items and non-controlling interests given",
        };
        ex.warn(
            WarningCode::NoNetFinancialPosition,
            Some(NET_FINANCIAL_POSITION.to_owned()),
            format!(
                "no net financial position given (`{NET_FINANCIAL_POSITION}`): zero is \
                 subtracted, so the equity value equals the enterprise value{rest}; give the net \
                 financial position to value the equity"
            ),
        );
    }
}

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
/// their sum as its own step "Non-operating assets, total", like the total of the claims (audit
/// N2 of issue #552); a sum beyond the decimal range names the assets (SPEC-0015 decision D27).
fn non_operating_assets_total(ex: &mut Explain, assets: &[Line]) -> Result<Decimal> {
    if assets.is_empty() {
        ex.convention("non-operating assets: none given");
        return Ok(Decimal::ZERO);
    }
    for a in assets {
        ex.step(
            format!("Non-operating asset: {}", a.label),
            "as given",
            a.value,
        );
    }
    let values: Vec<Decimal> = assets.iter().map(|a| a.value).collect();
    listed_total(ex, &values, NON_OPERATING_ASSETS, "Non-operating assets")
}

/// The total of a list of the bridge as its own step, `<plural>, total`, with the values
/// substituted: one exact sum rounded once (Decision 34); a total beyond the decimal range
/// names `field`, the pointer of the list (SPEC-0015 decision D27).
fn listed_total(
    ex: &mut Explain,
    values: &[Decimal],
    field: &str,
    plural: &str,
) -> Result<Decimal> {
    let sum = total(values.iter().copied()).map_err(locate_overflow(field, &[]))?;
    let terms: Vec<String> = values.iter().map(|v| operand(*v)).collect();
    ex.step(format!("{plural}, total"), terms.join(" + "), sum);
    Ok(sum)
}

/// R25: each claim as an explain step labelled with its basis, its stated basis as a
/// convention, and the total with the values substituted; a total beyond the decimal range
/// names `field`, the pointer of the claims (SPEC-0015 decision D27).
fn claims_total(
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
    }
    let values: Vec<Decimal> = claims.iter().map(|c| c.value).collect();
    listed_total(ex, &values, field, plural)
}

/// R26: a negative equity value is reported as a warning, never floored at zero and never
/// refused; `reason` says what made it negative on the caller's basis.
fn warn_if_negative(ex: &mut Explain, equity_value: Decimal, reason: &str) {
    if equity_value < Decimal::ZERO {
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
