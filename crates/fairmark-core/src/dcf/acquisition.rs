//! The entry price of `dcf.fcff` and `dcf.fcfe` (SPEC-0016 R14 to R18): the NPV and the IRR of
//! an acquisition at a stated price, beside the value of the DCF and never in place of it.
//!
//! The IRR is that of the flows of the DCF as computed: at t = 0 the price paid and the bridge
//! lines (the value compared less the value of the discounted flows), each flow at its
//! discounting time, and the terminal value at its discounting time as a fixed inflow, computed
//! at the discount rate of the DCF and never recomputed at a trial rate (R15, decision Q1). At
//! end of period the flows are those of `tvm.irr` and its solution is taken as it is; at mid
//! period every factor is a factor of the shared present value function at the trial rate.

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::bridge::GivenLines;
use super::engine::{PeriodRow, Terms};
use super::terminal::TerminalOutput;
use crate::diagnostics::{NotComputed, Permitted};
use crate::error::{FairmarkError, Found, Reason, Result};
use crate::explain::{DefaultApplied, Explain};
use crate::num::{self, text};
use crate::present_value::{self as shared, Curve, FlowTime};
use crate::rates::Compounding;
use crate::tvm::{
    fixed_guess_convention, require_sign_change, sign_changes, solve_irr, solve_rate,
    solver_conventions, solver_grid, sum_formula, IrrSolver, PresentValueSum, Solution,
    DEFAULT_GUESS, IRR_TOLERANCE, SOLVED_NPV,
};
use crate::types::Timing;

/// JSON pointer of the entry price.
pub(crate) const ENTRY_PRICE: &str = "/entry_price";
/// JSON pointer of the basis of the entry price.
pub(crate) const ENTRY_PRICE_BASIS: &str = "/entry_price_basis";

/// The value an entry price is compared with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EntryPriceBasis {
    /// The price of the enterprise, compared with the enterprise value.
    Enterprise,
    /// The price of the equity, compared with the equity value.
    Equity,
}

impl EntryPriceBasis {
    fn value_name(self) -> &'static str {
        match self {
            Self::Enterprise => "enterprise value",
            Self::Equity => "equity value",
        }
    }
}

/// `equity`, the only basis of `dcf.fcfe`, its documented default.
pub(crate) fn equity_basis() -> Option<EntryPriceBasis> {
    Some(EntryPriceBasis::Equity)
}

/// The NPV and the IRR of an acquisition at the entry price. Every field but `entry_price` is
/// `null` when it is not computed, listed in `diagnostics.not_computed` with its reason.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Acquisition {
    /// The entry price, in currency units, as given.
    pub entry_price: Decimal,
    /// The basis of the price, `enterprise` or `equity`; `null` when not given to `dcf.fcff`.
    pub basis: Option<EntryPriceBasis>,
    /// The value the price is compared with, in currency units: the `enterprise_value` or the
    /// `equity_value` of the same result.
    pub value_compared: Option<Decimal>,
    /// NPV of the acquisition, in currency units: the value compared minus the entry price.
    pub npv: Option<Decimal>,
    /// IRR of the acquisition, decimal fraction per period in the terms of the cash flows (real or
    /// nominal, as `cash_flow_terms`): the rate at which the flows of the DCF, the price
    /// included and the terminal value a fixed inflow, have a value of zero.
    pub irr: Option<Decimal>,
    /// True when no other rate can solve the equation (see `explain.conventions`).
    pub uniqueness_verified: Option<bool>,
    /// Value of the flows of the acquisition at the IRR, in currency units (about zero).
    pub npv_at_irr: Option<Decimal>,
    /// The solver that produced the IRR: `newton`, `bisection` or `grid_exact_root`.
    pub solver: Option<IrrSolver>,
    /// Iterations of the solver that produced the rate (0 for an exact grid root).
    pub iterations: Option<u32>,
    /// Stopping tolerance on the rate step, decimal fraction (1e-18).
    pub tolerance: Option<Decimal>,
}

/// The solver fields of [`Acquisition`], `null` with the IRR.
const SOLVER_FIELDS: [&str; 5] = [
    "uniqueness_verified",
    "npv_at_irr",
    "solver",
    "iterations",
    "tolerance",
];

/// The checks of R17 and R18 for the method of `basis` (the basis of the DCF), pushed into
/// `found` with the other checks of the DCF.
pub(crate) fn check(
    found: &mut Found,
    price: Option<Decimal>,
    basis: Option<EntryPriceBasis>,
    dcf_basis: crate::tv::TerminalBasis,
) {
    if let Some(p) = price {
        if p <= Decimal::ZERO {
            found.push(
                FairmarkError::InvalidInput(format!(
                    "`{ENTRY_PRICE}` is {}: a price paid is greater than 0",
                    text(p)
                ))
                .at(ENTRY_PRICE, Reason::Range)
                .expected(["an amount greater than 0"]),
            );
        }
    }
    if basis.is_some() && price.is_none() {
        found.push(
            FairmarkError::InvalidInput(format!(
                "`{ENTRY_PRICE_BASIS}` is given without `{ENTRY_PRICE}`: give the price, or \
                 remove its basis"
            ))
            .at(ENTRY_PRICE_BASIS, Reason::Requires)
            .between([ENTRY_PRICE_BASIS, ENTRY_PRICE]),
        );
    }
    if dcf_basis == crate::tv::TerminalBasis::Equity && basis == Some(EntryPriceBasis::Enterprise) {
        found.push(
            FairmarkError::MixedBasis(
                "`/entry_price_basis` is `enterprise`, but dcf.fcfe values the equity only: its \
                 value cannot be compared with the price of the enterprise; give the price of \
                 the equity, or value the enterprise with dcf.fcff"
                    .to_owned(),
            )
            .at(ENTRY_PRICE_BASIS, Reason::Conflict)
            .expected(["equity"])
            .fix("set `entry_price_basis` to `equity`, or leave it out"),
        );
    }
}

/// What the DCF computed, for the acquisition.
pub(crate) struct Dcf<'a> {
    /// The discount rate field given, for example `/wacc` or `/wacc_per_period`: the rate of
    /// the other reading (R15, SPEC-0001 R49).
    pub rate_field: &'a str,
    pub enterprise_value: Option<Decimal>,
    pub equity_value: Decimal,
    /// Present value of the explicit flows plus that of the terminal value.
    pub discounted: Decimal,
    pub periods: &'a [PeriodRow],
    pub terminal: &'a TerminalOutput,
    pub timing: Timing,
    /// The terms of the cash flows and of the discount rates (R15, code review S6).
    pub cash_flow_terms: Terms,
    pub discount_rate_terms: Terms,
    /// The bridge lines given, which move the value compared on each basis from the value of
    /// the discounted flows: the lines of the flow at t = 0 (B1).
    pub lines: GivenLines,
}

/// The flows of R15, in time order: at t = 0, each period, and the terminal value; a terminal
/// value at the time of the last flow is added to it.
struct Flows {
    at_zero: Decimal,
    /// The flow of each period, the terminal value added to the last one when they share its
    /// time.
    periods: Vec<Decimal>,
    /// The terminal value at the horizon N, after a last flow at N − 0.5 (mid period).
    at_horizon: Option<Decimal>,
    mid_period: bool,
}

impl Flows {
    /// The amounts in time order, for the count of sign changes.
    fn amounts(&self) -> Vec<Decimal> {
        std::iter::once(self.at_zero)
            .chain(self.periods.iter().copied())
            .chain(self.at_horizon)
            .collect()
    }

    /// The value of the flows at `rate` and, when asked, `Σ t · PV_t` for the slope: each
    /// present value by the shared function, flow k at k (end of period) or k − 0.5 (mid
    /// period, the half period at the trial rate), the terminal value at N.
    fn value(&self, rate: Decimal, slope: bool) -> Result<PresentValueSum> {
        let n = self.periods.len();
        let curve = Curve::new(
            &vec![rate; n],
            if self.mid_period {
                FlowTime::Mid
            } else {
                FlowTime::End
            },
        )?;
        let mut sum = PresentValueSum::default();
        sum.add(self.at_zero, Decimal::ZERO, slope)?;
        let half = if self.mid_period {
            Decimal::new(5, 1)
        } else {
            Decimal::ZERO
        };
        for (k, (cf, factor)) in self.periods.iter().zip(curve.factors()).enumerate() {
            let t = num::sub(Decimal::from(k as u64 + 1), half)?;
            sum.add(shared::value(*cf, factor)?, t, slope)?;
        }
        if let Some(tv) = self.at_horizon {
            sum.add(
                shared::value(tv, curve.end())?,
                Decimal::from(n as u64),
                slope,
            )?;
        }
        Ok(sum)
    }
}

/// The flows of R15 from the result of the DCF, with the explain steps of the flow at t = 0
/// and of a terminal value added to a flow.
fn flows(ex: &mut Explain, price: Decimal, compared: Decimal, dcf: &Dcf<'_>) -> Result<Flows> {
    const AT_ZERO: &str = "the flow at t = 0 of the acquisition (the price paid plus the bridge \
        lines)";
    // A total of the values its step writes, the totals rule (`num::total`).
    ex.convention(num::totals_convention(
        "the flow at t = 0 of the acquisition",
    ));
    let at_zero = num::total([-price, compared, -dcf.discounted])
        .map_err(|_| FairmarkError::Overflow(AT_ZERO))?;
    ex.step(
        "Acquisition: flow at t = 0",
        format!(
            "{} + ({} − {})",
            text(-price),
            text(compared),
            crate::num::operand(dcf.discounted)
        ),
        at_zero,
    );
    let mut periods: Vec<Decimal> = dcf.periods.iter().map(|p| p.flow).collect();
    let mid_period = dcf.timing == Timing::MidPeriod;
    let mut at_horizon = None;
    if let (Some(time), Some(last)) = (dcf.terminal.discount_time, periods.last_mut()) {
        let tv = dcf.terminal.terminal_value;
        let n = Decimal::from(dcf.periods.len() as u64);
        // The terminal value shares the time of the last flow at end of period, and under
        // mid-period timing when it is discounted at N − 0.5.
        if !mid_period || time != n {
            // One flow at one time: their exact sum rounded once (the totals rule, R44).
            let combined = num::total([*last, tv]).map_err(|_| {
                FairmarkError::Overflow(
                    "the last flow of the acquisition (the last explicit flow plus the terminal \
                     value)",
                )
            })?;
            ex.step(
                format!("Acquisition: flow at t = {}", text(time)),
                sum_formula(&[*last, tv]),
                combined,
            );
            ex.convention(format!(
                "the last flow of the acquisition is the last explicit flow plus the terminal \
                 value, their exact sum rounded once, one flow at t = {}",
                text(time)
            ));
            *last = combined;
        } else {
            at_horizon = Some(tv);
        }
    }
    Ok(Flows {
        at_zero,
        periods,
        at_horizon,
        mid_period,
    })
}

/// The IRR of the flows: at end of period the solution of `tvm.irr` on the same flows; at mid
/// period the same solver on the value of the flows at their times.
fn solve(flows: &Flows) -> Result<(Solution, Decimal)> {
    let amounts = flows.amounts();
    require_sign_change(amounts.iter(), false)?;
    if !flows.mid_period {
        return solve_irr(&amounts, DEFAULT_GUESS);
    }
    let sol = solve_rate(
        "IRR",
        |r| flows.value(r, false)?.total(),
        |r| {
            let sum = flows.value(r, true)?;
            Ok((sum.total()?, sum.slope(num::one_plus(r)?)?))
        },
        DEFAULT_GUESS,
        Compounding::Annual,
        sign_changes(amounts.iter()),
        &solver_grid(),
    )?;
    let npv_at = flows.value(sol.rate, false)?.total()?;
    Ok((sol, npv_at))
}

/// Why the IRR of the flows is not defined (R16), naming the condition; `None` for an error
/// that is not one of its conditions.
fn not_defined_reason(error: &FairmarkError, at_zero: Decimal) -> Option<String> {
    match error.kind() {
        FairmarkError::NoSignChange { .. } => Some(format!(
            "the flows of the acquisition need a negative and a positive amount: the flow at \
             t = 0 is {} after the bridge lines, and no rate sets the value of flows of one \
             sign to zero",
            text(at_zero)
        )),
        FairmarkError::MultipleRates(detail) => {
            Some(format!("no single rate can be isolated: {detail}"))
        }
        FairmarkError::NoConvergence { iterations, .. } => Some(format!(
            "the solver did not converge after {iterations} iterations"
        )),
        _ => None,
    }
}

/// Why the search for the IRR of the acquisition gave no rate, when that is a result.
#[derive(Debug, PartialEq, Eq)]
enum IrrFailure {
    /// A condition of R16: the IRR is not defined, for this reason.
    NotDefined(String),
    /// A value of the search beyond the decimal range (`FM-E008`): not computed, and never a
    /// refusal of the DCF (code review B1).
    BeyondRange,
}

/// The result an error of the search for the IRR gives; any other error is returned.
fn irr_failure(error: FairmarkError, at_zero: Decimal) -> Result<IrrFailure> {
    match not_defined_reason(&error, at_zero) {
        Some(reason) => Ok(IrrFailure::NotDefined(reason)),
        None if error.code() == "FM-E008" => Ok(IrrFailure::BeyondRange),
        None => Err(error),
    }
}

/// The `acquisition` block of R14 to R17, with its conventions, steps and entries of
/// `diagnostics.not_computed`. `price` and `basis` are the input as read, the basis of
/// `dcf.fcfe` already set to its default; `defaults` tells whether it was.
pub(crate) fn evaluate(
    ex: &mut Explain,
    price: Decimal,
    basis: Option<EntryPriceBasis>,
    defaults: &[DefaultApplied],
    dcf: &Dcf<'_>,
) -> Result<Acquisition> {
    let mut out = Acquisition {
        entry_price: price,
        basis,
        value_compared: None,
        npv: None,
        irr: None,
        uniqueness_verified: None,
        npv_at_irr: None,
        solver: None,
        iterations: None,
        tolerance: None,
    };
    let Some(basis) = basis else {
        ex.convention(format!(
            "entry price: {} given without its basis: the NPV and the IRR of the acquisition \
             wait for `entry_price_basis`, enterprise or equity; the value of the DCF is \
             computed",
            text(price)
        ));
        let permitted = || {
            vec![Permitted {
                pointer: ENTRY_PRICE_BASIS.to_owned(),
                values: vec!["enterprise".to_owned(), "equity".to_owned()],
            }]
        };
        let fields = ["basis", "value_compared", "npv", "irr"];
        ex.not_computed(fields.iter().chain(&SOLVER_FIELDS).map(|f| {
            NotComputed::choice_required(
                format!("/value/acquisition/{f}"),
                "the price is compared with the enterprise value or with the equity value: \
                 give `entry_price_basis`; a basis is never assumed",
                permitted(),
            )
        }));
        return Ok(out);
    };
    let defaulted = defaults.iter().any(|d| d.pointer == ENTRY_PRICE_BASIS);
    ex.convention(format!(
        "entry price: {}, compared with the {} (basis {})",
        text(price),
        basis.value_name(),
        if defaulted {
            "equity, default"
        } else {
            "given"
        }
    ));
    let compared = match basis {
        EntryPriceBasis::Enterprise => dcf.enterprise_value.ok_or(FairmarkError::Internal(
            "an enterprise basis without an enterprise value",
        ))?,
        EntryPriceBasis::Equity => dcf.equity_value,
    };
    out.value_compared = Some(compared);
    ex.convention(
        "NPV of the acquisition: the value compared minus the entry price; the price never \
         replaces the value",
    );
    // The inputs that set the size of a value of the acquisition: the price, and the bridge
    // lines that move the value compared from the value of the discounted flows (B1).
    let mut size = vec![ENTRY_PRICE];
    size.extend(match basis {
        EntryPriceBasis::Enterprise => dcf.lines.enterprise(),
        EntryPriceBasis::Equity => dcf.lines.equity(),
    });
    // `what` names the value beyond the range: the NPV, or the flow whose size stops the IRR.
    let beyond = |field: &str, what: &str| {
        NotComputed::out_of_range(
            format!("/value/acquisition/{field}"),
            format!(
                "{what} exceeds the decimal range, {}; the value of the DCF is returned",
                crate::error::decimal_range!()
            ),
            &size,
        )
    };
    let irr_beyond = |ex: &mut Explain, what: &str| {
        ex.convention(format!(
            "IRR of the acquisition not computed: {what} exceeds the decimal range"
        ));
        ex.not_computed([beyond("irr", what)]);
    };
    // An acquisition beyond the decimal range never refuses the DCF (R14, code review B1).
    match num::sub(compared, price) {
        Ok(npv) => {
            ex.step(
                "Acquisition: NPV",
                format!("{} − {}", text(compared), crate::num::operand(price)),
                npv,
            );
            out.npv = Some(npv);
        }
        Err(_) => {
            ex.convention("NPV of the acquisition beyond the decimal range: null");
            ex.not_computed([beyond(
                "npv",
                "the NPV of the acquisition (the value compared minus the entry price)",
            )]);
        }
    }
    let terms = dcf.cash_flow_terms.label();
    let other_terms = if dcf.cash_flow_terms == dcf.discount_rate_terms {
        String::new()
    } else {
        format!(
            "; that analysis gives a rate in {} terms, the terms of discount_rate_terms",
            dcf.discount_rate_terms.label()
        )
    };
    ex.convention(format!(
        "IRR of the acquisition: a rate per period in the terms of the cash flows ({terms}, as \
         cash_flow_terms); the price paid and the bridge lines at t = 0, as stated at the \
         valuation date; each flow at its discounting time; the terminal value enters as a fixed \
         inflow at its discounting time, computed by the DCF at its own rate and never \
         recomputed at a trial rate; the other reading, the discount rate at which the DCF value \
         with its terminal value recomputed equals the price, is analysis.goal_seek on {}{}",
        dcf.rate_field, other_terms
    ));
    // The function the solver sets to zero (SPEC-0016 R44): the NPV of the totals rule.
    if dcf.timing == Timing::MidPeriod {
        ex.convention(
            "IRR of the acquisition under mid-period timing: every factor uses the trial rate, \
             the half periods included",
        );
        ex.convention(
            "IRR of the acquisition: the function set to zero is the NPV of the flows of the \
             acquisition at their times: each present value rounded once, their exact sum \
             rounded once (the totals rule)",
        );
    } else {
        ex.convention(format!(
            "IRR of the acquisition: {SOLVED_NPV} on the flows of the acquisition"
        ));
    }
    let not_applicable = |ex: &mut Explain| {
        ex.not_computed(SOLVER_FIELDS.map(|f| {
            NotComputed::not_applicable(
                format!("/value/acquisition/{f}"),
                "the IRR of the acquisition is not computed, so the solver has no rate to report",
            )
        }));
    };
    let solved = flows(ex, price, compared, dcf).map(|flows| (solve(&flows), flows.at_zero));
    match solved {
        Ok((Ok((sol, npv_at)), _)) => {
            solver_conventions(
                ex,
                "rates per period (the period of the cash flows)",
                Compounding::Annual,
            );
            fixed_guess_convention(ex);
            ex.convention(sol.uniqueness.clone());
            sol.location_steps(ex, "NPV of the acquisition");
            ex.step(
                "Acquisition: internal rate of return",
                format!("{}, {} iterations", sol.solver.name(), sol.iterations),
                sol.rate,
            );
            ex.step(
                "Acquisition: NPV at the IRR (check)",
                format!("NPV({})", text(sol.rate)),
                npv_at,
            );
            out.irr = Some(sol.rate);
            out.uniqueness_verified = Some(sol.unique);
            out.npv_at_irr = Some(npv_at);
            out.solver = Some(sol.solver);
            out.iterations = Some(sol.iterations);
            out.tolerance = Some(IRR_TOLERANCE);
        }
        Ok((Err(e), at_zero)) => match irr_failure(e, at_zero)? {
            IrrFailure::NotDefined(reason) => {
                ex.convention(format!(
                    "IRR of the acquisition not defined: {reason}; the value and the NPV of the \
                     acquisition are returned"
                ));
                ex.not_computed([NotComputed::not_defined("/value/acquisition/irr", reason)]);
                not_applicable(ex);
            }
            IrrFailure::BeyondRange => {
                irr_beyond(
                    ex,
                    "the value of the flows of the acquisition at a rate of the search",
                );
                not_applicable(ex);
            }
        },
        Err(FairmarkError::Overflow(what)) => {
            irr_beyond(ex, what);
            not_applicable(ex);
        }
        Err(e) => return Err(e),
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mutation testing of #496: the slope of the flows at mid period weights each present
    /// value by its time, k − 0.5 for flow k and N for a terminal value at the horizon. At a
    /// rate of zero every present value is its flow, so the slope is `−Σ t · CF_t`:
    /// −(0.5 × 60 + 1.5 × 60 + 2 × 10) = −140.
    #[test]
    fn the_slope_at_mid_period_weights_each_flow_by_its_time() {
        let flows = Flows {
            at_zero: Decimal::from(-100),
            periods: vec![Decimal::from(60), Decimal::from(60)],
            at_horizon: Some(Decimal::from(10)),
            mid_period: true,
        };
        let sum = flows.value(Decimal::ZERO, true).unwrap();
        assert_eq!(sum.total().unwrap(), Decimal::from(30));
        assert_eq!(sum.slope(Decimal::ONE).unwrap(), Decimal::from(-140));
    }

    /// Mutation testing of #496: a value of the search beyond the decimal range is a result
    /// (the IRR not computed), a condition of R16 gives its reason, and any other error is
    /// returned unchanged. No input reaches `FM-E008` in the search itself today (the grid and
    /// Newton's method skip a rate they cannot evaluate), so the classification is checked here.
    #[test]
    fn an_error_of_the_search_is_classified() {
        assert_eq!(
            irr_failure(FairmarkError::Overflow("a value"), Decimal::ZERO),
            Ok(IrrFailure::BeyondRange)
        );
        let reason = irr_failure(
            FairmarkError::NoConvergence {
                solver: "IRR",
                iterations: 200,
                cause: None,
            },
            Decimal::ZERO,
        );
        assert_eq!(
            reason,
            Ok(IrrFailure::NotDefined(
                "the solver did not converge after 200 iterations".to_owned()
            ))
        );
        let other = irr_failure(FairmarkError::Internal("a defect"), Decimal::ZERO);
        assert_eq!(other.map_err(|e| e.code()), Err("FM-E012"));
    }
}
