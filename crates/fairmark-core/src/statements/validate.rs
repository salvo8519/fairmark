//! Validation before any computation (R2, R3, R5, R9, R10, R24): forms, dates, signs,
//! reclassified lines, overrides and adjustments. Every refusal is `FM-E001` naming the field
//! by its JSON pointer and stating the fix. Unknown fields, unknown destinations and an
//! override of another aggregate are refused while the input is read (`deny_unknown_fields`).

use crate::num::text;
use rust_decimal::Decimal;

use super::input::{
    Adjustment, Counterparty, DebtLikeProvisionAdjustment, Equity, EsmaPlacement,
    FinancialFixedAssetsOverride, LeaseAdjustment, Maturing, Maturity, NetFinancialPositionView,
    NetFixedAsset, Payables, ProvisionSource, Provisions, Receivables, ReclassifiedBalanceSheet,
    ReclassifiedIncomeStatement, ReorganiseInput, ShareholderLoansDestination,
    ShareholderLoansOverride, StatutoryBalanceSheet, StatutoryIncomeStatement,
};
use crate::dates::{is_month_end, Date};
use crate::error::{FairmarkError, Found, Reason, Reconciliation, Result};

/// Every check of this module, in a fixed order: every refusal is collected (ADR 0014 G5), and
/// the first is the one a single refusal would be.
pub(crate) fn validate(input: &ReorganiseInput) -> Result<()> {
    let mut f = Found::new();
    crate::input_checks::check_not_empty(input.years.is_empty(), "/years", "financial year")?;
    labels(input, &mut f);
    for (i, y) in input.years.iter().enumerate() {
        if y.statutory.is_none() && y.reclassified.is_none() && y.treatment_overrides.is_some() {
            // R58 (review S6): as for a reclassified year, an override needs a statutory year.
            f.push(
                FairmarkError::invalid(format!(
                    "`/years/{i}/treatment_overrides` is given for an entry with neither \
                     `statutory` nor `reclassified`: overrides apply to the aggregates of a \
                     statutory year (R9, R58); give the year's statutory aggregates, or remove \
                     the overrides"
                ))
                .at(format!("/years/{i}/treatment_overrides"), Reason::Requires)
                .fix("give the year's statutory aggregates, or remove the overrides"),
            );
        }
        if y.statutory.is_some() && y.reclassified.is_some() {
            f.push(
                FairmarkError::invalid(format!(
                    "`/years/{i}` has both `statutory` and `reclassified`: give one form per \
                     year; to compare the two forms of the same year, make two calls"
                ))
                .at(format!("/years/{i}"), Reason::Conflict)
                .between([
                    format!("/years/{i}/statutory"),
                    format!("/years/{i}/reclassified"),
                ])
                .fix("give one form per year, and make two calls to compare the two forms"),
            );
        }
    }
    if dates(input, &mut f) {
        adjustment_dates(input, &mut f);
    }
    for (i, y) in input.years.iter().enumerate() {
        if let Some(st) = &y.statutory {
            if let Some(bs) = &st.balance_sheet {
                statutory_balance_sheet(bs, &format!("/years/{i}/statutory/balance_sheet"), &mut f);
            }
            if let Some(is) = &st.income_statement {
                statutory_income_statement(
                    is,
                    &format!("/years/{i}/statutory/income_statement"),
                    &mut f,
                );
            }
        }
        if let Some(rc) = &y.reclassified {
            if let Some(bs) = &rc.balance_sheet {
                reclassified_balance_sheet(
                    bs,
                    &format!("/years/{i}/reclassified/balance_sheet"),
                    &mut f,
                );
            }
            if let Some(is) = &rc.income_statement {
                reclassified_income_statement(
                    is,
                    &format!("/years/{i}/reclassified/income_statement"),
                    &mut f,
                );
            }
            if y.treatment_overrides.is_some() {
                f.push(
                    FairmarkError::invalid(format!(
                        "`/years/{i}/treatment_overrides` is given for a reclassified entry: \
                         treatments apply to statutory entries only (R5); give the totals \
                         already reclassified, or remove the overrides"
                    ))
                    .at(format!("/years/{i}/treatment_overrides"), Reason::Requires)
                    .fix("remove the overrides, and give the totals already reclassified"),
                );
            }
        }
        if let Some(o) = &y.treatment_overrides {
            let at = format!("/years/{i}/treatment_overrides");
            if let Some(FinancialFixedAssetsOverride::Split(parts)) = &o.financial_fixed_assets {
                for (j, p) in parts.iter().enumerate() {
                    let pp = format!("{at}/financial_fixed_assets/split/{j}");
                    unsigned(&format!("{pp}/amount"), Some(p.amount), &mut f);
                    not_blank(&format!("{pp}/label"), &p.label, "name the part", &mut f);
                }
            }
            if let Some(ShareholderLoansOverride::Split(parts)) = &o.shareholder_loans {
                for (j, p) in parts.iter().enumerate() {
                    let pp = format!("{at}/shareholder_loans/split/{j}");
                    unsigned(&format!("{pp}/amount"), Some(p.amount), &mut f);
                    unsigned(&format!("{pp}/beyond_one_year"), p.beyond_one_year, &mut f);
                    if p.beyond_one_year.is_some()
                        && p.destination == ShareholderLoansDestination::QuasiEquity
                    {
                        f.push(
                            FairmarkError::invalid(format!(
                                "`{pp}/beyond_one_year` is given for a `quasi_equity` part: a \
                                 quasi-equity part is not in the net financial position and has \
                                 no maturity there; remove the field, or give the part the \
                                 destination `financial_debt`"
                            ))
                            .at(format!("{pp}/beyond_one_year"), Reason::Requires)
                            .between([format!("{pp}/beyond_one_year"), format!("{pp}/destination")])
                            .fix(
                                "remove `beyond_one_year`, or give the part the destination \
                                 `financial_debt`",
                            ),
                        );
                    }
                    not_blank(&format!("{pp}/label"), &p.label, "name the part", &mut f);
                }
            }
        }
    }
    for (k, adj) in input.adjustments.iter().enumerate() {
        adjustment(input, k, adj, &mut f);
    }
    views(input, &mut f);
    placements(input, &mut f);
    f.finish()
}

/// R30 as amended on 2026-12-19: the ESMA placements serve the ESMA view only, and line K holds
/// non-current amounts only (paragraph 183), so tax instalments due within one year cannot be
/// placed there.
fn placements(input: &ReorganiseInput, f: &mut Found) {
    let p = &input.esma_placements;
    let given = [
        ("shareholder_loans", p.shareholder_loans.is_some()),
        ("intercompany_financing", p.intercompany_financing.is_some()),
        ("derivative_liabilities", p.derivative_liabilities.is_some()),
        ("accrued_interest", p.accrued_interest.is_some()),
        ("tax_instalments", p.tax_instalments.is_some()),
    ];
    if !input
        .net_financial_position_views
        .contains(&NetFinancialPositionView::Esma)
    {
        for (key, _) in given.iter().filter(|(_, g)| *g) {
            let at = format!("/esma_placements/{key}");
            f.push(
                FairmarkError::invalid(format!(
                    "`{at}` is given without the ESMA view: a placement in the ESMA table is used \
                     only by that view (R30); add `esma` to `net_financial_position_views`, or \
                     remove the placement"
                ))
                .at(at, Reason::Requires)
                .fix("add `esma` to `net_financial_position_views`, or remove the placement"),
            );
        }
    }
    if p.tax_instalments == Some(EsmaPlacement::NonCurrentTradeAndOtherPayables) {
        for (k, _) in current_tax_instalments(input) {
            let at = "/esma_placements/tax_instalments".to_owned();
            f.push(
                FairmarkError::invalid(format!(
                    "`{at}` is `non_current_trade_and_other_payables`, but `/adjustments/{k}` is \
                     due within one year: line K of the ESMA table holds non-current amounts \
                     only (ESMA32-382-1138, paragraph 183); place tax instalments in \
                     `financial_debt` or `excluded`"
                ))
                .at(at.clone(), Reason::Conflict)
                .between([at, format!("/adjustments/{k}/maturity")])
                .fix("place tax instalments in `financial_debt` or `excluded`"),
            );
        }
    }
}

/// The `tax_instalments` entries due within one year with an amount not zero: line K cannot
/// hold them (paragraph 183), so K is neither accepted nor offered for tax instalments while one
/// is given (review finding B1 of the second review).
pub(crate) fn current_tax_instalments(
    input: &ReorganiseInput,
) -> impl Iterator<Item = (usize, &Adjustment)> {
    input.adjustments.iter().enumerate().filter(|(_, adj)| {
        matches!(adj, Adjustment::TaxInstalments(t)
            if t.maturity == Maturity::WithinOneYear && !t.amount.is_zero())
    })
}

/// R57 (review S4, and review 2 of #545): a label names its year in messages and conventions, so
/// it is not blank, and no two years have the same name: the label without its surrounding
/// spaces, or the date of a year without a label (the name of `year_name`). A label that repeats
/// another name is refused at that label, naming both sources.
fn labels(input: &ReorganiseInput, f: &mut Found) {
    let name_of = |i: usize| -> Option<(String, String)> {
        let y = &input.years[i];
        match (&y.label, y.date) {
            (Some(l), _) if !l.trim().is_empty() => {
                Some((l.trim().to_owned(), format!("/years/{i}/label")))
            }
            (None, Some(d)) => Some((d.to_string(), format!("/years/{i}/date"))),
            _ => None,
        }
    };
    for (i, y) in input.years.iter().enumerate() {
        // A label that gives no name is blank: the one test of a blank label, shared with the
        // names compared below.
        let Some((name, source)) = name_of(i) else {
            if let Some(label) = &y.label {
                not_blank(
                    &format!("/years/{i}/label"),
                    label,
                    "give the year a name, for example \"2024\", or leave out `label`",
                    f,
                );
            }
            continue;
        };
        let Some((first, earlier)) = (0..i).find_map(|j| {
            name_of(j)
                .filter(|(other, _)| *other == name)
                .map(|(_, at)| (j, at))
        }) else {
            continue;
        };
        // The label that makes the names equal: this year's, or the earlier year's when this one
        // is named by its date. Two years named by their dates are the `conflict` of their dates
        // (SPEC-0014 R19), one condition with one code.
        let at = match (&y.label, earlier.ends_with("/label")) {
            (Some(_), _) => source.clone(),
            (None, true) => earlier.clone(),
            (None, false) => continue,
        };
        f.push(
            FairmarkError::invalid(format!(
                "`{at}` gives the name '{name}' of `/years/{first}` and `/years/{i}`: a label \
                 names one year in messages and conventions, as does the date of a year without \
                 a label (R57); give each year its own label, or leave it out"
            ))
            .at(at, Reason::Duplicate)
            .between([earlier, source])
            .fix("give each year its own label, or leave it out"),
        );
    }
}

/// R29: each view of the net financial position at most once (an unknown view is refused while
/// the input is read).
fn views(input: &ReorganiseInput, f: &mut Found) {
    let views = &input.net_financial_position_views;
    for (j, view) in views.iter().enumerate() {
        if let Some(first) = views[..j].iter().position(|v| v == view) {
            let at = format!("/net_financial_position_views/{j}");
            f.push(
                FairmarkError::invalid(format!(
                    "`{at}` repeats `/net_financial_position_views/{first}`: each view of the net \
                     financial position is requested once (R29); remove the repeated view"
                ))
                .at(at.clone(), Reason::Duplicate)
                .between([at, format!("/net_financial_position_views/{first}")])
                .fix("request each view once"),
            );
        }
    }
}

/// The positions of the years in chronological order (SPEC-0014 R20): by date, ascending, a single
/// undated year alone. Years with the same date keep the order given; they are refused by
/// [`dates`].
pub(crate) fn chronological(input: &ReorganiseInput) -> Vec<usize> {
    let mut order: Vec<usize> = (0..input.years.len()).collect();
    order.sort_by_key(|&i| input.years[i].date);
    order
}

/// SPEC-0014 R19, SPEC-0014 R20: with more than one year every year has a date; no two years have
/// the same date; consecutive years in chronological order are one financial year apart. Returns
/// whether the years can be told apart by date, so that adjustments can be matched to them.
fn dates(input: &ReorganiseInput, f: &mut Found) -> bool {
    let n = input.years.len();
    let undated: Vec<usize> = (0..n).filter(|&i| input.years[i].date.is_none()).collect();
    if n > 1 && !undated.is_empty() {
        for i in undated {
            f.push(
                FairmarkError::invalid(format!(
                    "`/years/{i}/date` is missing: with more than one year, every year gives \
                     its closing date, by which the years are ordered (SPEC-0014 R19); give the \
                     closing date of every year"
                ))
                .at(format!("/years/{i}/date"), Reason::Missing)
                .fix("give the closing date of every year"),
            );
        }
        return false;
    }
    let order = chronological(input);
    let mut distinct = true;
    for pair in order.windows(2) {
        let (i, j) = (pair[0], pair[1]);
        let (Some(a), Some(b)) = (input.years[i].date, input.years[j].date) else {
            continue;
        };
        // In chronological order, `j` is the later year, or the later entry of the same date.
        let (problem, fix) = if a == b {
            distinct = false;
            (
                format!("two years have the same date {a}"),
                "give each year its own closing date, or remove the repeated year",
            )
        } else if consecutive(a, b) {
            continue;
        } else {
            (
                format!("in chronological order {a} and {b} are not one financial year apart"),
                "give years one financial year apart, or reorganise a year of a different \
                 length in a separate call",
            )
        };
        f.push(
            FairmarkError::invalid(format!(
                "`/years/{j}/date` is {b} and `/years/{i}/date` is {a}: {problem}; consecutive \
                 years are one financial year apart (same month and day one calendar year \
                 later, or both the last day of their month) (SPEC-0014 R20)"
            ))
            .at(format!("/years/{j}/date"), Reason::Conflict)
            .between([format!("/years/{j}/date"), format!("/years/{i}/date")])
            .fix(fix),
        );
    }
    distinct
}

/// SPEC-0014 R22: each entry names a year by its date, and no two entries have the same `kind`,
/// `label` and `date`.
fn adjustment_dates(input: &ReorganiseInput, f: &mut Found) {
    let dates: Vec<Date> = chronological(input)
        .into_iter()
        .filter_map(|i| input.years[i].date)
        .collect();
    let expected: Vec<String> = dates.iter().map(Date::to_string).collect();
    // The dates an entry is matched against: an error about the entry's date also read them.
    let year_dates: Vec<String> = (0..input.years.len())
        .filter(|&i| input.years[i].date.is_some())
        .map(|i| format!("/years/{i}/date"))
        .collect();
    for (k, adj) in input.adjustments.iter().enumerate() {
        let at = format!("/adjustments/{k}/date");
        match adj.date() {
            None if !dates.is_empty() => f.push(
                FairmarkError::invalid(format!(
                    "`{at}` is missing: the entry names its year by the year's closing date \
                     (SPEC-0014 R22); give one of the dates of `years`"
                ))
                .at(at, Reason::Missing)
                .expected(expected.clone())
                .fix("give the date of the year the adjustment applies to")
                .reads(year_dates.clone()),
            ),
            Some(d) if dates.is_empty() => f.push(
                FairmarkError::invalid(format!(
                    "`{at}` is {d}, but the single year has no date: an entry names its year \
                     by the year's closing date (SPEC-0014 R22); give the date in \
                     `/years/0/date`, or remove it from the entry"
                ))
                .at(at, Reason::Conflict)
                .between([format!("/adjustments/{k}/date"), "/years/0/date".to_owned()])
                .fix("give the year's date in `/years/0/date`, or remove the entry's date"),
            ),
            Some(d) if !dates.contains(&d) => f.push(
                FairmarkError::invalid(format!(
                    "`{at}` is {d}, which is the date of no year: an entry names its year by \
                     the year's closing date (SPEC-0014 R22); give one of the dates of `years`"
                ))
                .at(at, Reason::Enum)
                .expected(expected.clone())
                .fix("give one of the dates of `years`")
                .reads(year_dates.clone()),
            ),
            _ => {}
        }
        if let Some(first) = input.adjustments[..k].iter().position(|other| {
            other.kind() == adj.kind() && other.label() == adj.label() && other.date() == adj.date()
        }) {
            let when = adj.date().map_or("the year".to_owned(), |d| d.to_string());
            f.push(
                FairmarkError::invalid(format!(
                    "`/adjustments/{k}` repeats `/adjustments/{first}`: the same kind `{}`, \
                     label '{}' and date ({when}); give one entry per adjustment and year, or \
                     another label to a different adjustment (SPEC-0014 R22)",
                    adj.kind().id(),
                    adj.label()
                ))
                .at(format!("/adjustments/{k}"), Reason::Duplicate)
                .between([format!("/adjustments/{k}"), format!("/adjustments/{first}")])
                .fix("give one entry per adjustment and year, or another label"),
            );
        }
    }
}

/// `b` is one financial year after `a`: the same month one calendar year later, and the same
/// day, or 28 February after 29 February, or both the last day of their month (the
/// end-of-month rule of SPEC-0010).
pub(crate) fn consecutive(a: Date, b: Date) -> bool {
    if b.year() != a.year() + 1 || b.month() != a.month() {
        return false;
    }
    if b.day() == a.day() {
        return true;
    }
    is_month_end(a) && is_month_end(b)
}

const SIGN_FIX: &str = "amounts are entered as presented in the statutory layouts, zero or more \
    for this item (R3); give the amount without sign";

fn unsigned(at: &str, value: Option<Decimal>, f: &mut Found) {
    if let Some(v) = value.filter(|v| v.is_sign_negative() && !v.is_zero()) {
        f.push(
            FairmarkError::invalid(format!("`{at}` is {v}: {SIGN_FIX}", v = text(v)))
                .at(at, Reason::Sign)
                .expected(["zero or more"])
                .fix("give the amount without sign"),
        );
    }
}

fn not_blank(at: &str, text: &str, fix: &str, f: &mut Found) {
    if text.trim().is_empty() {
        f.push(
            FairmarkError::invalid(format!("`{at}` is blank: {fix}"))
                .at(at, Reason::Blank)
                .fix(fix),
        );
    }
}

fn net(node: Option<&NetFixedAsset>, at: &str, f: &mut Found) {
    if let Some(n) = node {
        unsigned(&format!("{at}/total"), n.total, f);
        unsigned(&format!("{at}/gross"), n.gross, f);
        unsigned(&format!("{at}/accumulated"), n.accumulated, f);
    }
}

fn maturity<N: Maturing>(node: Option<&N>, at: &str, f: &mut Found) {
    if let Some(n) = node.map(N::maturity) {
        unsigned(&format!("{at}/total"), n.total, f);
        unsigned(&format!("{at}/beyond_one_year"), n.beyond_one_year, f);
    }
}

fn statutory_balance_sheet(bs: &StatutoryBalanceSheet, at: &str, f: &mut Found) {
    let p = |k: &str| format!("{at}/{k}");
    unsigned(
        &p("subscribed_capital_unpaid"),
        bs.subscribed_capital_unpaid,
        f,
    );
    net(bs.intangible_assets.as_deref(), &p("intangible_assets"), f);
    net(bs.tangible_assets.as_deref(), &p("tangible_assets"), f);
    unsigned(&p("financial_fixed_assets"), bs.financial_fixed_assets, f);
    unsigned(&p("fixed_assets"), bs.fixed_assets, f);
    unsigned(&p("inventories"), bs.inventories, f);
    if let Some(Receivables {
        total,
        beyond_one_year,
        trade,
        subscribed_capital_unpaid,
        prepayments_and_accrued_income,
    }) = bs.receivables.as_deref()
    {
        for (k, v) in [
            ("total", total),
            ("beyond_one_year", beyond_one_year),
            ("trade", trade),
            ("subscribed_capital_unpaid", subscribed_capital_unpaid),
            (
                "prepayments_and_accrued_income",
                prepayments_and_accrued_income,
            ),
        ] {
            unsigned(&p(&format!("receivables/{k}")), *v, f);
        }
    }
    unsigned(
        &p("current_financial_assets"),
        bs.current_financial_assets,
        f,
    );
    unsigned(
        &p("hedging_derivative_assets_within_current_financial_assets"),
        bs.hedging_derivative_assets_within_current_financial_assets,
        f,
    );
    unsigned(&p("cash"), bs.cash, f);
    unsigned(&p("current_assets"), bs.current_assets, f);
    maturity(
        bs.prepayments_and_accrued_income.as_deref(),
        &p("prepayments_and_accrued_income"),
        f,
    );
    unsigned(&p("total_assets"), bs.total_assets, f);
    if let Some(Equity {
        share_capital,
        share_premium,
        revaluation_reserves,
        legal_reserve,
        statutory_reserves,
        negative_reserve_for_own_shares,
        ..
    }) = bs.equity.as_deref()
    {
        for (k, v) in [
            ("share_capital", share_capital),
            ("share_premium", share_premium),
            ("revaluation_reserves", revaluation_reserves),
            ("legal_reserve", legal_reserve),
            ("statutory_reserves", statutory_reserves),
        ] {
            unsigned(&p(&format!("equity/{k}")), *v, f);
        }
        if let Some(v) = negative_reserve_for_own_shares {
            if v.is_sign_positive() && !v.is_zero() {
                let at = p("equity/negative_reserve_for_own_shares");
                f.push(
                    FairmarkError::invalid(format!(
                        "`{at}` is {v}: the negative reserve for own shares (A.X) is zero or \
                         negative, as presented in the statutory layout (R3); give it with its \
                         minus sign",
                        v = text(v)
                    ))
                    .at(at, Reason::Sign)
                    .expected(["zero or less"])
                    .fix("give the amount with its minus sign"),
                );
            }
        }
    }
    if let Some(Provisions {
        total,
        beyond_one_year,
        of_which_derivative_liabilities,
    }) = bs.provisions.as_deref()
    {
        unsigned(&p("provisions/total"), *total, f);
        unsigned(&p("provisions/beyond_one_year"), *beyond_one_year, f);
        unsigned(
            &p("provisions/of_which_derivative_liabilities"),
            *of_which_derivative_liabilities,
            f,
        );
    }
    maturity(
        bs.employee_severance_indemnity.as_deref(),
        &p("employee_severance_indemnity"),
        f,
    );
    if let Some(
        payables @ Payables {
            total,
            beyond_one_year,
            financial_debt,
            shareholder_loans,
            trade,
            accruals_and_deferred_income,
            ..
        },
    ) = bs.payables.as_deref()
    {
        for c in Counterparty::ALL {
            unsigned(&p(&format!("payables/{}", c.key())), c.line(payables), f);
        }
        unsigned(&p("payables/total"), *total, f);
        unsigned(&p("payables/beyond_one_year"), *beyond_one_year, f);
        maturity(financial_debt.as_deref(), &p("payables/financial_debt"), f);
        maturity(
            shareholder_loans.as_deref(),
            &p("payables/shareholder_loans"),
            f,
        );
        unsigned(&p("payables/trade"), *trade, f);
        unsigned(
            &p("payables/accruals_and_deferred_income"),
            *accruals_and_deferred_income,
            f,
        );
    }
    maturity(
        bs.accruals_and_deferred_income.as_deref(),
        &p("accruals_and_deferred_income"),
        f,
    );
    unsigned(
        &p("total_liabilities_and_equity"),
        bs.total_liabilities_and_equity,
        f,
    );
}

fn statutory_income_statement(is: &StatutoryIncomeStatement, at: &str, f: &mut Found) {
    let p = |k: &str| format!("{at}/{k}");
    for (k, v) in [
        ("revenue", is.revenue),
        ("own_work_capitalised", is.own_work_capitalised),
        ("other_revenue_and_income", is.other_revenue_and_income),
        ("purchases", is.purchases),
        ("services", is.services),
        ("use_of_third_party_assets", is.use_of_third_party_assets),
        ("personnel_costs", is.personnel_costs),
        ("provisions_for_risks", is.provisions_for_risks),
        ("other_provisions", is.other_provisions),
        ("other_operating_expenses", is.other_operating_expenses),
        (
            "income_from_equity_investments",
            is.income_from_equity_investments,
        ),
        ("other_financial_income", is.other_financial_income),
        (
            "interest_and_other_financial_charges",
            is.interest_and_other_financial_charges,
        ),
        (
            "revaluations_of_financial_assets",
            is.revaluations_of_financial_assets,
        ),
        (
            "write_downs_of_financial_assets",
            is.write_downs_of_financial_assets,
        ),
        ("exchange_gains", is.exchange_gains),
        ("exchange_losses", is.exchange_losses),
    ] {
        unsigned(&p(k), v, f);
    }
    if let Some(b10) = &is.depreciation_and_write_downs {
        for (k, v) in [
            ("total", b10.total),
            (
                "value_adjustments_of_fixed_assets",
                b10.value_adjustments_of_fixed_assets,
            ),
            (
                "depreciation_and_amortisation",
                b10.depreciation_and_amortisation,
            ),
            (
                "write_downs_of_fixed_assets",
                b10.write_downs_of_fixed_assets,
            ),
            ("write_downs_of_receivables", b10.write_downs_of_receivables),
        ] {
            unsigned(&p(&format!("depreciation_and_write_downs/{k}")), v, f);
        }
    }
}

fn reclassified_balance_sheet(bs: &ReclassifiedBalanceSheet, at: &str, f: &mut Found) {
    let p = |k: &str| format!("{at}/{k}");
    unsigned(&p("operating_fixed_assets"), bs.operating_fixed_assets, f);
    unsigned(&p("operating_provisions"), bs.operating_provisions, f);
    if let Some(owc) = &bs.operating_working_capital {
        for (k, v) in [
            ("trade_receivables", owc.trade_receivables),
            ("inventories", owc.inventories),
            ("other_operating_assets", owc.other_operating_assets),
            ("trade_payables", owc.trade_payables),
            (
                "other_operating_liabilities",
                owc.other_operating_liabilities,
            ),
        ] {
            unsigned(&p(&format!("operating_working_capital/{k}")), v, f);
        }
    }
    for (key, lines) in [
        ("non_operating_assets", &bs.non_operating_assets),
        ("quasi_equity_items", &bs.quasi_equity_items),
    ] {
        for (j, line) in lines.iter().flatten().enumerate() {
            unsigned(&p(&format!("{key}/{j}/value")), Some(line.value), f);
            not_blank(
                &p(&format!("{key}/{j}/label")),
                &line.label,
                "name the item",
                f,
            );
        }
    }
    for (j, c) in bs.debt_like_items.iter().flatten().enumerate() {
        let item = p(&format!("debt_like_items/{j}"));
        unsigned(&format!("{item}/value"), Some(c.value), f);
        not_blank(&format!("{item}/label"), &c.label, "name the item", f);
        match (&c.basis_note, c.measurement_basis) {
            (Some(n), _) if n.trim().is_empty() => {
                f.push(
                    FairmarkError::invalid(format!(
                        "`{item}/basis_note` is blank: write the note or remove the field"
                    ))
                    .at(format!("{item}/basis_note"), Reason::Blank)
                    .fix("write the note, or remove the field"),
                );
            }
            (None, crate::dcf::MeasurementBasis::Other) => {
                f.push(
                    FairmarkError::invalid(format!(
                        "`{item}/basis_note` is missing: with `measurement_basis` `other`, \
                         describe how the amount was measured in `basis_note`"
                    ))
                    .at(format!("{item}/basis_note"), Reason::Missing)
                    .between([
                        format!("{item}/basis_note"),
                        format!("{item}/measurement_basis"),
                    ])
                    .fix("describe in `basis_note` how the amount was measured"),
                );
            }
            _ => {}
        }
    }
    if let Some(b) = &bs.current_non_current {
        for (k, v) in [
            ("fixed_assets", b.fixed_assets),
            ("current_assets", b.current_assets),
            ("inventories", b.inventories),
            ("cash", b.cash),
            ("total_assets", b.total_assets),
            ("current_liabilities", b.current_liabilities),
            ("non_current_liabilities", b.non_current_liabilities),
        ] {
            unsigned(&p(&format!("current_non_current/{k}")), v, f);
        }
    }
    if let Some(nfp) = &bs.net_financial_position {
        if let Some(pos) = &nfp.position {
            unsigned(
                &p("net_financial_position/position/gross_debt"),
                Some(pos.gross_debt),
                f,
            );
            unsigned(
                &p("net_financial_position/position/cash"),
                Some(pos.cash),
                f,
            );
        }
    }
}

fn reclassified_income_statement(is: &ReclassifiedIncomeStatement, at: &str, f: &mut Found) {
    let p = |k: &str| format!("{at}/{k}");
    for (k, v) in [
        ("revenue", is.revenue),
        ("purchases", is.purchases),
        ("personnel_costs", is.personnel_costs),
        (
            "depreciation_and_amortisation",
            is.depreciation_and_amortisation,
        ),
        ("other_charges_below_ebitda", is.other_charges_below_ebitda),
        (
            "income_from_operating_investments",
            is.income_from_operating_investments,
        ),
        (
            "interest_and_other_financial_charges",
            is.interest_and_other_financial_charges,
        ),
    ] {
        unsigned(&p(k), v, f);
    }
}

/// R5, R10, R21, SPEC-0014 R22: the label and reason, the signs, the current part of a lease
/// liability within the liability, the interest cost of a severance indemnity only, and no entry
/// for a reclassified year.
fn adjustment(input: &ReorganiseInput, k: usize, adj: &Adjustment, f: &mut Found) {
    let at = format!("/adjustments/{k}");
    not_blank(
        &format!("{at}/label"),
        adj.label(),
        "name the adjustment",
        f,
    );
    not_blank(
        &format!("{at}/reason"),
        adj.reason(),
        "state why the adjustment is made (R10)",
        f,
    );
    match adj {
        Adjustment::Investing(a) => {
            if let Some(related) = &a.related_non_operating_asset {
                not_blank(
                    &format!("{at}/related_non_operating_asset"),
                    related,
                    "name the non-operating asset, or remove the field",
                    f,
                );
            }
        }
        Adjustment::Lease(l) => {
            lease_signs(l, &at, f);
            f.check(lease_current_part(l, &at));
        }
        Adjustment::DebtLikeProvision(a) => interest_cost(a, &at, f),
        _ => {}
    }
    // R28: the part of C17-bis is signed; every other amount is zero or more.
    if !adj.signed_amount() {
        unsigned(&format!("{at}/amount"), adj.amount(), f);
    }
    for (i, year) in input.years.iter().enumerate() {
        if year.reclassified.is_some() && year.date == adj.date() {
            f.push(
                FairmarkError::invalid(format!(
                    "`{at}` is given for a reclassified entry (`/years/{i}`): adjustments apply \
                     to statutory entries only (R5); give the reclassified totals already \
                     adjusted, and remove the entry"
                ))
                .at(at.clone(), Reason::Requires)
                .between([at.clone(), format!("/years/{i}/reclassified")])
                .fix("remove the entry, and give the reclassified totals already adjusted"),
            );
        }
    }
}

/// P2: the interest cost of the employee severance indemnity, zero or more, only with
/// `aggregate` `employee_severance_indemnity`; that it fits in B9 is checked when it is moved
/// (R10).
fn interest_cost(a: &DebtLikeProvisionAdjustment, at: &str, f: &mut Found) {
    let Some(cost) = a.interest_cost else {
        return;
    };
    if a.aggregate != ProvisionSource::EmployeeSeveranceIndemnity {
        f.push(
            FairmarkError::invalid(format!(
                "`{at}/interest_cost` is given for a debt-like provision of `provisions`: the \
                 interest cost applies only to the employee severance indemnity (P2); remove it"
            ))
            .at(format!("{at}/interest_cost"), Reason::Requires)
            .between([format!("{at}/interest_cost"), format!("{at}/aggregate")])
            .fix("remove `interest_cost`"),
        );
        return;
    }
    unsigned(&format!("{at}/interest_cost"), Some(cost), f);
}

/// R21: every amount of a lease restatement is zero or more.
fn lease_signs(la: &LeaseAdjustment, at: &str, f: &mut Found) {
    for (k, v) in [
        ("asset", la.asset),
        ("liability", la.liability),
        ("liability_current", la.liability_current),
        ("prepayment", la.prepayment),
        ("payments", la.payments),
        ("depreciation", la.depreciation),
        ("interest", la.interest),
    ] {
        unsigned(&format!("{at}/{k}"), Some(v), f);
    }
}

/// R21: the current part of the lease liability is a part of it (`FM-E026` otherwise, as for
/// any part within its whole).
fn lease_current_part(la: &LeaseAdjustment, at: &str) -> Result<()> {
    if la.liability_current > la.liability {
        return Err(FairmarkError::StatementsDoNotReconcile(Box::new(
            Reconciliation {
                left_name: format!(
                    "the current part of the lease liability (`{at}/liability_current`)"
                ),
                left: crate::num::text(la.liability_current).to_string(),
                right_name: format!("the lease liability (`{at}/liability`)"),
                right: crate::num::text(la.liability).to_string(),
                difference: crate::wide::Exact::of(la.liability_current)
                    .sub(&crate::wide::Exact::of(la.liability))
                    .decimal_text(),
                fix: "the part due within the next financial year cannot exceed the liability: \
                      correct one of them (R21)"
                    .to_owned(),
                pointers: vec![format!("{at}/liability_current"), format!("{at}/liability")],
            },
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Date {
        s.parse().unwrap()
    }

    #[test]
    fn consecutive_years_follow_the_end_of_month_rule() {
        assert!(consecutive(d("2023-12-31"), d("2024-12-31")));
        assert!(consecutive(d("2023-02-28"), d("2024-02-29")));
        assert!(consecutive(d("2024-02-29"), d("2025-02-28")));
        assert!(consecutive(d("2023-04-30"), d("2024-04-30")));
        assert!(consecutive(d("2023-06-15"), d("2024-06-15")));
        assert!(!consecutive(d("2023-02-27"), d("2024-02-29")));
        assert!(!consecutive(d("2024-12-31"), d("2023-12-31")));
        assert!(!consecutive(d("2023-12-31"), d("2025-12-31")));
        assert!(!consecutive(d("2023-06-30"), d("2024-07-31")));
        assert!(!consecutive(d("2023-04-29"), d("2024-04-30")));
    }
}
