//! `ratios.liquidity`: can the company pay in the short term? (SPEC-0007)

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    amounts_given, combine, over_positive, ratio_conventions, BalanceBasis, Balances,
    NotComputedList, Ratio, RatioValue, MISSING_CONVENTION,
};
use crate::error::{amount_beyond, Result};
use crate::explain::Explain;
use crate::method::Method;

/// Balance-sheet amounts at one date, in currency units. Every amount is optional: absent or
/// null means not given, and the outputs that need it are not computed (never taken as zero).
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LiquidityBalances {
    /// Current assets, inventories and cash included, in currency units. Used as given, with its
    /// sign: zero gives a current ratio of 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub current_assets: Option<Decimal>,
    /// Inventories (part of current assets), in currency units. Used as given, with its sign,
    /// subtracted from current assets in the quick ratio and the treasury margin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub inventories: Option<Decimal>,
    /// Cash and cash equivalents (part of current assets), in currency units. Used as given,
    /// with its sign: zero gives a cash ratio of 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub cash: Option<Decimal>,
    /// Current liabilities, in currency units. Positive by nature: zero or negative leaves the
    /// three ratios not defined (the margins are computed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-fairmark-unit" = "amount"))]
    pub current_liabilities: Option<Decimal>,
}

/// Input of `ratios.liquidity`. Only `balances` is required; each output is computed when its
/// own amounts are given (SPEC-0007 R7).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LiquidityInput {
    /// Balances used by the ratios: `closing`, or `average` of opening and closing.
    pub balances: Balances,
    /// Balance sheet at the end of the period. Absent or null: no amount given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closing: Option<LiquidityBalances>,
    /// Balance sheet at the start of the period, used with average balances; not used with
    /// closing balances. Absent with average balances: every output needs it, so the input is
    /// refused (`FM-E027`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening: Option<LiquidityBalances>,
}

/// Output of `ratios.liquidity`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct LiquidityOutput {
    /// Current assets / current liabilities, multiple.
    pub current_ratio: RatioValue,
    /// (Current assets − inventories) / current liabilities, multiple.
    pub quick_ratio: RatioValue,
    /// Cash / current liabilities, multiple.
    pub cash_ratio: RatioValue,
    /// Current assets − current liabilities, in currency units; null when not computed.
    pub net_working_capital: Option<Decimal>,
    /// Current assets − inventories − current liabilities, in currency units; null when not
    /// computed.
    pub treasury_margin: Option<Decimal>,
}

pub fn liquidity(input: &LiquidityInput) -> Result<(LiquidityOutput, Explain)> {
    let mut ex = Explain::new(
        "current ratio = current assets / current liabilities; quick ratio = (current assets − \
         inventories) / current liabilities; cash ratio = cash / current liabilities; net \
         working capital = current assets − current liabilities; treasury margin = current \
         assets − inventories − current liabilities",
    );
    let basis = BalanceBasis::new(input.balances, input.opening.is_some(), &mut ex);
    ratio_conventions(&mut ex, &["current liabilities"], &[]);
    ex.convention(MISSING_CONVENTION);

    let empty = LiquidityBalances::default();
    let (close, open) = basis.sheets(input.closing.as_ref(), input.opening.as_ref(), &empty);
    let amount = |ex: &mut Explain, name, path, f: fn(&LiquidityBalances) -> Option<Decimal>| {
        basis.amount(ex, name, path, f(close), open.and_then(f))
    };
    let ca = amount(&mut ex, "current assets", "current_assets", |b| {
        b.current_assets
    })?;
    let inv = amount(&mut ex, "inventories", "inventories", |b| b.inventories)?;
    let cash = amount(&mut ex, "cash", "cash", |b| b.cash)?;
    let cl = amount(&mut ex, "current liabilities", "current_liabilities", |b| {
        b.current_liabilities
    })?;

    let current_ratio = over_positive(
        "Current ratio",
        "current assets / current liabilities",
        &ca,
        &cl,
    )
    .evaluate(&mut ex)?;
    // Exact sums, rounded once (R17).
    let quick_assets = combine(
        &mut ex,
        (
            "quick assets",
            "Quick assets",
            "current assets − inventories",
        ),
        [&ca, &inv],
        ["", "−"],
        |x| x[0].sub(&x[1]),
        amount_beyond!("quick assets"),
    )?;
    let quick_ratio = over_positive(
        "Quick ratio",
        "(current assets − inventories) / current liabilities",
        &quick_assets,
        &cl,
    )
    .evaluate(&mut ex)?;
    let cash_ratio =
        over_positive("Cash ratio", "cash / current liabilities", &cash, &cl).evaluate(&mut ex)?;
    let nwc = combine(
        &mut ex,
        (
            "net working capital",
            "Net working capital",
            "current assets − current liabilities",
        ),
        [&ca, &cl],
        ["", "−"],
        |x| x[0].sub(&x[1]),
        amount_beyond!("net working capital"),
    )?;
    let treasury = combine(
        &mut ex,
        (
            "treasury margin",
            "Treasury margin",
            "current assets − inventories − current liabilities",
        ),
        [&ca, &inv, &cl],
        ["", "−", "−"],
        |x| x[0].sub(&x[1]).sub(&x[2]),
        amount_beyond!("treasury margin"),
    )?;

    let mut nc = NotComputedList::default();
    let output = LiquidityOutput {
        current_ratio: nc.ratio("/current_ratio", current_ratio),
        quick_ratio: nc.ratio("/quick_ratio", quick_ratio),
        cash_ratio: nc.ratio("/cash_ratio", cash_ratio),
        net_working_capital: nc.amount("/net_working_capital", &nwc)?,
        treasury_margin: nc.amount("/treasury_margin", &treasury)?,
    };
    nc.report(&mut ex, Liquidity::ID, amounts_given(input))?;
    Ok((output, ex))
}

/// `ratios.liquidity`: see the methodology page.
pub struct Liquidity;

impl Method for Liquidity {
    const ID: &'static str = "ratios.liquidity";
    const TITLE: &'static str = "Ratios — liquidity";
    const DESCRIPTION: &'static str =
        "Current, quick and cash ratios, net working capital and treasury margin, on closing or \
        average balances. Every amount is optional: an output whose amounts are not all given \
        is null and listed in diagnostics.not_computed with the inputs it lacks; a ratio whose \
        current liabilities are zero or negative is null, with the reason in \
        diagnostics.not_computed (not_defined).";
    const VERSION: &'static str = "5";
    type Input = LiquidityInput;
    type Output = LiquidityOutput;

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        liquidity(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(v: i64) -> Option<Decimal> {
        Some(Decimal::from(v))
    }

    fn input(current_liabilities: i64) -> LiquidityInput {
        LiquidityInput {
            balances: Balances::Closing,
            closing: Some(LiquidityBalances {
                current_assets: d(2500),
                inventories: d(900),
                cash: d(200),
                current_liabilities: d(current_liabilities),
            }),
            opening: None,
        }
    }

    #[test]
    fn zero_current_liabilities_leave_margins_defined() {
        let (out, ex) = liquidity(&input(0)).unwrap();
        for r in [&out.current_ratio, &out.quick_ratio, &out.cash_ratio] {
            assert_eq!(r.value, None);
            assert_eq!(
                r.not_defined.as_deref(),
                Some("current liabilities is zero")
            );
        }
        assert_eq!(out.net_working_capital, d(2500));
        assert_eq!(out.treasury_margin, d(1600));
        // The three ratios not defined are listed with their reason (SPEC-0012 R6), nothing
        // else.
        let listed: Vec<_> = ex
            .diagnostics()
            .not_computed
            .iter()
            .map(|e| (e.pointer.as_str(), e.reason_code, e.reason.as_str()))
            .collect();
        let not_defined = crate::diagnostics::ReasonCode::NotDefined;
        assert_eq!(
            listed,
            [
                (
                    "/value/current_ratio",
                    not_defined,
                    "current liabilities is zero"
                ),
                (
                    "/value/quick_ratio",
                    not_defined,
                    "current liabilities is zero"
                ),
                (
                    "/value/cash_ratio",
                    not_defined,
                    "current liabilities is zero"
                ),
            ]
        );
    }

    #[test]
    fn treasury_margin_is_working_capital_less_inventories() {
        let (out, _) = liquidity(&input(2000)).unwrap();
        assert_eq!(
            out.treasury_margin.unwrap(),
            out.net_working_capital.unwrap() - Decimal::from(900)
        );
    }

    #[test]
    fn missing_current_liabilities_are_below_the_floor() {
        // Every output needs current liabilities (R12): FM-E027 names them.
        let mut i = input(2000);
        i.closing.as_mut().unwrap().current_liabilities = None;
        let err = liquidity(&i).unwrap_err();
        assert_eq!(err.code(), "FM-E027");
        assert!(err.to_string().contains("[`/closing/current_liabilities`]"));
    }
}
