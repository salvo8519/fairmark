//! The reclassified form of the balance sheet (R5, R12): totals already reorganised, each
//! given or derived by its formula of Appendix B.1 from what is given, every given total
//! checked exactly against its derived value, and the identity of R12 checked when both sides
//! are known (`FM-E026`). Treatments and adjustments do not apply here.

use rust_decimal::Decimal;

use super::balance_sheet::Outputs;
use super::checks::{given_or_derived, Checks, Derivation, Side};
use super::input::{ReclassifiedBalanceSheet, ReorganiseInput};
use super::partial::{tied_total, Given, Partial, Sign};
use super::{
    BalanceSheet, CurrentNonCurrent, NetFinancialPositionBlock, OperatingBlock, Sources, YearBody,
};
use crate::error::Result;
use crate::explain::Explain;
use crate::ratios::NetFinancialPosition;

use Sign::{Minus, Plus};

/// The totals of the reclassified balance sheet are derived by Appendix B.1.
const BY: Derivation = Derivation {
    formulas: "Appendix B.1",
    fix: "correct the total or its components so that the reclassified statement adds up, or \
        leave out the total to have it derived",
};

/// The net financial position of a reclassified year: its SPEC-0007 object, its total (given,
/// from the object, or from its current and non-current parts) with the pointers it was read
/// from, its parts, and why the object is missing (R5, R13).
struct Nfp {
    position: Option<NetFinancialPosition>,
    total: Partial,
    used: Vec<String>,
    current: Partial,
    non_current: Partial,
    position_why: Partial,
}

/// R5: the net financial position as given or derived, with the relations of its total.
fn net_financial_position(
    bs: &ReclassifiedBalanceSheet,
    p: &dyn Fn(&str) -> String,
    checks: &mut Checks,
    year: &str,
    ex: &mut Explain,
) -> Result<Nfp> {
    let nfp_at = p("net_financial_position");
    let (position, total_, used, current, non_current, position_why) =
        match &bs.net_financial_position {
            None => {
                let m = Partial::lacking(nfp_at.clone());
                (
                    None,
                    m.clone(),
                    vec![nfp_at.clone()],
                    m.clone(),
                    m.clone(),
                    m,
                )
            }
            Some(n) => {
                let from_position = match &n.position {
                    // The total shown by the SPEC-0007 function, with its exact value for
                    // the checks (R65).
                    Some(pos) => {
                        let exact = pos.exact_total();
                        let shown = pos
                            .total(ex, year)
                            .map(|total| Partial::Summed(total, exact.clone()));
                        checks.held(shown, || Some(exact))?
                    }
                    None => Partial::lacking(format!("{nfp_at}/position")),
                };
                let (independent, independent_used) = given_or_derived(
                    checks,
                    &BY,
                    "net_financial_position_total",
                    "net financial position",
                    (n.total, format!("{nfp_at}/total")),
                    &from_position,
                    vec![format!("{nfp_at}/position")],
                )?;
                let current = Partial::of(n.current, || format!("{nfp_at}/current"));
                let non_current = Partial::of(n.non_current, || format!("{nfp_at}/non_current"));
                let parts_used = vec![format!("{nfp_at}/current"), format!("{nfp_at}/non_current")];
                let (nfp_total, nfp_used) = if independent.is_known() {
                    let terms = [(Plus, &current), (Plus, &non_current)];
                    let parts = checks.held(Partial::sum(&terms), || Partial::exact_sum(&terms))?;
                    checks.equal(
                        "net_financial_position_maturity",
                        Side::of(
                            "net financial position",
                            independent_used.clone(),
                            &independent,
                        ),
                        Side::of("its current + non-current parts", parts_used, &parts),
                        BY.fix,
                    )?;
                    (independent, independent_used)
                } else {
                    // R5: the total derived from its parts; comparing it with them would compare
                    // it with itself, so the maturity relation is not checked.
                    checks.not_checked("net_financial_position_maturity", parts_used.clone());
                    let parts = checks.total(
                        ex,
                        &format!("Net financial position from its parts ({year})"),
                        &[
                            (Plus, "current", &current),
                            (Plus, "non-current", &non_current),
                        ],
                    )?;
                    if parts.is_known() {
                        (parts, parts_used)
                    } else {
                        (independent, independent_used)
                    }
                };
                (
                    n.position.clone(),
                    nfp_total,
                    nfp_used,
                    current,
                    non_current,
                    from_position,
                )
            }
        };
    Ok(Nfp {
        position,
        total: total_,
        used,
        current,
        non_current,
        position_why,
    })
}

/// The reorganised balance sheet of a reclassified year `i`.
pub(crate) fn reclassified(
    input: &ReorganiseInput,
    i: usize,
    year: &str,
    ex: &mut Explain,
) -> Result<YearBody> {
    let bs: ReclassifiedBalanceSheet = input.years[i]
        .reclassified
        .as_ref()
        .and_then(|r| r.balance_sheet.clone())
        .unwrap_or_default();
    let base = format!("/years/{i}/reclassified/balance_sheet");
    let p = |k: &str| format!("{base}/{k}");
    let mut checks = Checks::new(year);

    ex.convention(format!(
        "year {year}: the composition of the net financial position needs the statutory form \
         (R13): it is not computed for a reclassified entry"
    ));
    let owc_at = p("operating_working_capital");
    let owc_inventories = match &bs.operating_working_capital {
        None => Partial::lacking(format!("{owc_at}/inventories")),
        Some(n) => Partial::of(n.inventories, || format!("{owc_at}/inventories")),
    };
    let (owc_given, owc_derived, twc) = match &bs.operating_working_capital {
        None => {
            let m = Partial::lacking(owc_at.clone());
            (None, m.clone(), m)
        }
        Some(n) => {
            let part = |v: Option<Decimal>, k: &str| Partial::of(v, || format!("{owc_at}/{k}"));
            let tr = part(n.trade_receivables, "trade_receivables");
            let inv = part(n.inventories, "inventories");
            let oa = part(n.other_operating_assets, "other_operating_assets");
            let tp = part(n.trade_payables, "trade_payables");
            let ol = part(n.other_operating_liabilities, "other_operating_liabilities");
            let derived = checks.total(
                ex,
                &format!("Operating working capital from its components ({year})"),
                &[
                    (Plus, "trade receivables", &tr),
                    (Plus, "inventories", &inv),
                    (Plus, "other operating assets", &oa),
                    (Minus, "trade payables", &tp),
                    (Minus, "other operating liabilities", &ol),
                ],
            )?;
            let twc = checks.total(
                ex,
                &format!("Trade working capital ({year})"),
                &[
                    (Plus, "trade receivables", &tr),
                    (Plus, "inventories", &inv),
                    (Minus, "trade payables", &tp),
                ],
            )?;
            (n.total, derived, twc)
        }
    };
    let owc_total_at = if bs.operating_working_capital.is_some() {
        format!("{owc_at}/total")
    } else {
        owc_at.clone()
    };
    let (owc, owc_used) = given_or_derived(
        &mut checks,
        &BY,
        "operating_working_capital_total",
        "operating working capital",
        (owc_given, owc_total_at),
        &owc_derived,
        vec![owc_at.clone()],
    )?;
    let ofa = Partial::of(bs.operating_fixed_assets, || p("operating_fixed_assets"));
    let op_prov = Partial::of(bs.operating_provisions, || p("operating_provisions"));
    let ic_derived = checks.total(
        ex,
        &format!("Invested capital ({year})"),
        &[
            (Plus, "operating fixed assets", &ofa),
            (Plus, "operating working capital", &owc),
            (Minus, "operating provisions", &op_prov),
        ],
    )?;
    let mut ic_components = vec![p("operating_fixed_assets")];
    ic_components.extend(owc_used);
    ic_components.push(p("operating_provisions"));
    let (ic, ic_used) = given_or_derived(
        &mut checks,
        &BY,
        "invested_capital_total",
        "invested capital",
        (bs.invested_capital, p("invested_capital")),
        &ic_derived,
        ic_components,
    )?;
    // R11: the total of each list is a step with every line substituted.
    let lines_total = |checks: &mut Checks,
                       ex: &mut Explain,
                       lines: Option<Vec<(String, Decimal)>>,
                       key: &str,
                       title: &str|
     -> Result<Partial> {
        let Some(lines) = lines else {
            return Ok(Partial::lacking(p(key)));
        };
        let amounts: Vec<(String, Partial)> = lines
            .into_iter()
            .map(|(label, v)| (label, Partial::Known(v)))
            .collect();
        let terms: Vec<(Sign, &str, &Partial)> = amounts
            .iter()
            .map(|(label, a)| (Plus, label.as_str(), a))
            .collect();
        checks.total(ex, &format!("{title} ({year})"), &terms)
    };
    let noa_total = lines_total(
        &mut checks,
        ex,
        bs.non_operating_assets
            .as_ref()
            .map(|l| l.iter().map(|x| (x.label.clone(), x.value)).collect()),
        "non_operating_assets",
        "Non-operating assets",
    )?;
    let tfi_derived = checks.total(
        ex,
        &format!("Total funds invested ({year})"),
        &[
            (Plus, "invested capital", &ic),
            (Plus, "non-operating assets", &noa_total),
        ],
    )?;
    let mut tfi_components = ic_used;
    tfi_components.push(p("non_operating_assets"));
    let (tfi, tfi_used) = given_or_derived(
        &mut checks,
        &BY,
        "total_funds_invested_total",
        "total funds invested",
        (bs.total_funds_invested, p("total_funds_invested")),
        &tfi_derived,
        tfi_components,
    )?;
    let equity = Partial::of(bs.equity, || p("equity"));
    let q_total = lines_total(
        &mut checks,
        ex,
        bs.quasi_equity_items
            .as_ref()
            .map(|l| l.iter().map(|x| (x.label.clone(), x.value)).collect()),
        "quasi_equity_items",
        "Quasi-equity items",
    )?;
    let dl_total = lines_total(
        &mut checks,
        ex,
        bs.debt_like_items
            .as_ref()
            .map(|l| l.iter().map(|x| (x.label.clone(), x.value)).collect()),
        "debt_like_items",
        "Debt-like items",
    )?;
    let Nfp {
        position,
        total: nfp_total,
        used: nfp_used,
        current,
        non_current,
        position_why,
    } = net_financial_position(&bs, &p, &mut checks, year, ex)?;
    let source_terms = [
        (Plus, "equity", &equity),
        (Plus, "quasi-equity items", &q_total),
        (Plus, "net financial position", &nfp_total),
        (Plus, "debt-like items", &dl_total),
    ];
    let signed_sources = source_terms.map(|(s, _, p)| (s, p));
    let ts_derived = checks.held(Partial::sum(&signed_sources), || {
        Partial::exact_sum(&signed_sources)
    })?;
    let mut ts_components = vec![p("equity"), p("quasi_equity_items")];
    ts_components.extend(nfp_used);
    ts_components.push(p("debt_like_items"));
    let (ts, ts_used) = given_or_derived(
        &mut checks,
        &BY,
        "total_sources_total",
        "total sources",
        (bs.total_sources, p("total_sources")),
        &ts_derived,
        ts_components,
    )?;
    checks.equal(
        "funds_invested_equals_sources",
        Side::of("total funds invested", tfi_used, &tfi),
        Side::of("total sources", ts_used, &ts),
        "in a reorganised balance sheet the funds invested equal the sources (R12): correct \
         the total that differs from the statement",
    )?;
    // R66: where the funds invested equal the sources (the relation above holds, on exact
    // values), total sources shows the amount of total funds invested, with the rounding
    // difference as the line that makes its step add up; a total given equals that amount.
    // Where the relation does not hold or is not checked, the step is the plain sum and no
    // rounding difference is applied.
    let sources_label = format!("Total sources ({year})");
    // The total tied is the one derived from the lines: a total given that differs from it
    // is refused above, and one that equals it is the same exact value.
    let balanced = matches!(
        (tfi.exact(), ts_derived.exact()),
        (Some(funds), Some(sources)) if funds.compare(&sources).is_eq()
    );
    // A side that no decimal can show has its `FM-E008` deferred already (`Checks::held`):
    // no step is written and no rounding difference applied, and the year ends at `stop`.
    let shown = tfi.value().is_some() && ts_derived.value().is_some();
    let (ts, sources_rounding) = if balanced && shown {
        // A total of the sources given is shown as total funds invested (R66 item 2): the
        // step says so when the amount shown is not the amount given.
        let given = bs.total_sources.map(|amount| Given {
            name: "total sources",
            amount,
            target: "total funds invested",
        });
        let tied = tied_total(ex, &sources_label, &source_terms, &tfi, given)?;
        (tied.total, tied.rounding_difference)
    } else {
        checks.total(ex, &sources_label, &source_terms)?;
        (ts, Decimal::ZERO)
    };
    let excess_cash = match &position {
        Some(pos) => checks.total(
            ex,
            &format!("Excess cash ({year})"),
            &[(
                Plus,
                "cash of the net financial position",
                &Partial::Known(pos.cash),
            )],
        )?,
        None => position_why.clone(),
    };

    let block = current_non_current(&bs, &p, owc_inventories, &mut checks, year, ex)?;
    let statutory = Partial::unavailable();
    let mut out = Outputs::new(Default::default());
    let b = "balance_sheet";
    let c = "current_non_current";
    let balance_sheet = BalanceSheet {
        operating: OperatingBlock {
            operating_fixed_assets: out.amount(b, "operating/operating_fixed_assets", &ofa),
            operating_working_capital: out.amount(b, "operating/operating_working_capital", &owc),
            trade_working_capital: out.amount(b, "operating/trade_working_capital", &twc),
            operating_provisions: out.amount(b, "operating/operating_provisions", &op_prov),
            invested_capital: out.amount(b, "operating/invested_capital", &ic),
        },
        non_operating_assets: out.list(
            b,
            "non_operating_assets",
            bs.non_operating_assets.clone(),
            &noa_total,
        ),
        non_operating_assets_total: out.amount(b, "non_operating_assets_total", &noa_total),
        total_funds_invested: out.amount(b, "total_funds_invested", &tfi),
        sources: Sources {
            equity: out.amount(b, "sources/equity", &equity),
            quasi_equity_items: out.list(
                b,
                "sources/quasi_equity_items",
                bs.quasi_equity_items.clone(),
                &q_total,
            ),
            quasi_equity_items_total: out.amount(b, "sources/quasi_equity_items_total", &q_total),
            net_financial_position: NetFinancialPositionBlock {
                position: out.list(
                    b,
                    "sources/net_financial_position/position",
                    position,
                    &position_why,
                ),
                total: out.amount(b, "sources/net_financial_position/total", &nfp_total),
                current: out.amount(b, "sources/net_financial_position/current", &current),
                non_current: out.amount(
                    b,
                    "sources/net_financial_position/non_current",
                    &non_current,
                ),
                composition: out.list(
                    b,
                    "sources/net_financial_position/composition",
                    None,
                    &statutory,
                ),
                esma_view: super::esma::reclassified(input, year, &mut out, ex),
            },
            debt_like_items: out.list(
                b,
                "sources/debt_like_items",
                bs.debt_like_items.clone(),
                &dl_total,
            ),
            debt_like_items_total: out.amount(b, "sources/debt_like_items_total", &dl_total),
            rounding_difference: sources_rounding,
            total_sources: out.amount(b, "sources/total_sources", &ts),
        },
        excess_cash: out.amount(b, "excess_cash", &excess_cash),
    };
    let current_non_current = CurrentNonCurrent {
        fixed_assets: out.amount(c, "fixed_assets", &block.fixed_assets),
        current_assets: out.amount(c, "current_assets", &block.current_assets),
        inventories: out.amount(c, "inventories", &block.inventories),
        cash: out.amount(c, "cash", &block.cash),
        total_assets: out.amount(c, "total_assets", &block.total_assets),
        current_liabilities: out.amount(c, "current_liabilities", &block.current_liabilities),
        non_current_liabilities: out.amount(
            c,
            "non_current_liabilities",
            &block.non_current_liabilities,
        ),
    };
    // R54: every relation of the year that differs, in one error.
    checks.stop()?;
    Ok(YearBody {
        balance_sheet,
        current_non_current,
        assignments: Vec::new(),
        adjustments_applied: Vec::new(),
        checks: checks.map,
        not_computed: out.finish(),
        totals: tfi.exact().zip(ts.exact()),
    })
}

/// The fix of the relation between the inventories of the block and those of the operating
/// working capital.
const FIX_INVENTORIES: &str = "give the same inventories in `current_non_current/inventories` \
    and `operating_working_capital/inventories`, or leave out `current_non_current/inventories` \
    to take those of the operating working capital";

/// The current and non-current block of a reclassified year, as read or derived.
struct Block {
    fixed_assets: Partial,
    current_assets: Partial,
    inventories: Partial,
    cash: Partial,
    total_assets: Partial,
    current_liabilities: Partial,
    non_current_liabilities: Partial,
}

/// The current and non-current block of a reclassified year (SPEC-0014 R26): each amount as
/// given in `current_non_current`, total assets derived from non-current and current assets
/// when not given and checked against them when given, inventories those of the block or, when
/// it does not give them, of the operating working capital, checked against each other when
/// both are given. Without the block, its outputs other than inventories wait for it: missing
/// at the pointer where the block would go (maintainer decision of 6 December 2026).
fn current_non_current(
    bs: &ReclassifiedBalanceSheet,
    p: &dyn Fn(&str) -> String,
    owc_inventories: Partial,
    checks: &mut Checks,
    year: &str,
    ex: &mut Explain,
) -> Result<Block> {
    let Some(block) = &bs.current_non_current else {
        ex.convention(format!(
            "year {year}: the current and non-current block is not given (`{}`): its outputs \
             other than inventories are not computed; inventories are those of the operating \
             working capital (SPEC-0014 R26)",
            p("current_non_current")
        ));
        let none = Partial::lacking(p("current_non_current"));
        return Ok(Block {
            fixed_assets: none.clone(),
            current_assets: none.clone(),
            inventories: owc_inventories,
            cash: none.clone(),
            total_assets: none.clone(),
            current_liabilities: none.clone(),
            non_current_liabilities: none,
        });
    };
    let at = |k: &str| p(&format!("current_non_current/{k}"));
    let read = |v: Option<Decimal>, k: &str| Partial::of(v, || at(k));
    let fixed_assets = read(block.fixed_assets, "fixed_assets");
    let current_assets = read(block.current_assets, "current_assets");
    let derived = checks.total(
        ex,
        &format!("Total assets, non-current + current ({year})"),
        &[
            (Plus, "non-current assets", &fixed_assets),
            (Plus, "current assets", &current_assets),
        ],
    )?;
    let (total_assets, _) = given_or_derived(
        checks,
        &BY,
        "current_non_current_total_assets_total",
        "total assets",
        (block.total_assets, at("total_assets")),
        &derived,
        vec![at("fixed_assets"), at("current_assets")],
    )?;
    let inventories = match block.inventories {
        Some(v) => {
            checks.equal(
                "current_non_current_inventories",
                Side::new("inventories", vec![at("inventories")], Some(v)),
                Side::of(
                    "inventories of the operating working capital",
                    vec![p("operating_working_capital/inventories")],
                    &owc_inventories,
                ),
                FIX_INVENTORIES,
            )?;
            Partial::Known(v)
        }
        None => {
            // Constitution IX (audit S4): the source of a value the block does not give.
            ex.convention(format!(
                "year {year}: inventories not given in `{}`: those of the operating working \
                 capital, `{}` (SPEC-0014 R26)",
                at("inventories"),
                p("operating_working_capital/inventories")
            ));
            owc_inventories
        }
    };
    ex.convention(format!(
        "year {year}: the amounts given in `{}` are the current and non-current amounts \
         (SPEC-0014 R26); total assets are non-current + current assets",
        p("current_non_current")
    ));
    Ok(Block {
        fixed_assets,
        current_assets,
        inventories,
        cash: read(block.cash, "cash"),
        total_assets,
        current_liabilities: read(block.current_liabilities, "current_liabilities"),
        non_current_liabilities: read(block.non_current_liabilities, "non_current_liabilities"),
    })
}
