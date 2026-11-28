//! The catalogue of error and warning codes (SPEC-0014 R9 to R16): one entry per code, the only
//! place where the meaning, the reasons, the fix, the methods and the version of a code are
//! written.
//!
//! The codes stay where their conditions are defined: an error code in
//! [`FairmarkError::code`](crate::FairmarkError::code), a warning code in its declaration in
//! `diagnostics.rs`, which also holds the meaning and the pointer root of the warning. The tests
//! of this module check that both agree with the table (R10).

use schemars::JsonSchema;
use serde::{Serialize, Serializer};

use crate::diagnostics::{PointerRoot, WarningCode};
use crate::error::{FairmarkError, Reason, Result};

/// The kind of a code: `FM-Ennn` for an error, `FM-Wnnn` for a warning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CodeKind {
    /// A refusal: the method returns an error report, no result.
    Error,
    /// An entry of `diagnostics.warnings` in a result.
    Warning,
}

/// The methods that can emit a code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Methods {
    /// Every method, for a code raised as any input is read or by any computation; written
    /// `"every"`.
    Every,
    /// The method ids that can emit it, in alphabetical order; empty for a code no method emits.
    Listed(&'static [&'static str]),
}

/// One code of the catalogue.
#[derive(Debug, Clone, Copy, Serialize, JsonSchema)]
pub struct CodeEntry {
    /// The stable code, `FM-E` or `FM-W` and three digits.
    pub code: &'static str,
    /// `error` or `warning`.
    pub kind: CodeKind,
    /// What the code means, in English.
    pub meaning: &'static str,
    /// The `reason` values the error can carry in its report; empty for a warning, and for an
    /// error whose report has `reason` `null`.
    pub reasons: &'static [Reason],
    /// The root a warning pointer is written from, `input` or `envelope`; `null` for an error.
    pub pointer_root: Option<PointerRoot>,
    /// How to resolve the condition, in English; guidance, not contract.
    pub fix: &'static str,
    /// The method ids that can emit the code, or `"every"`.
    pub methods: Methods,
    /// The engine version that introduced the code.
    pub added_in: &'static str,
    /// The declared pairs of method and code that no test case observes, each with its reason
    /// (R11): a method id, `analysis.*` for every analysis method declared, or `*` for every
    /// method of an entry declared for every method. Not part of the response.
    #[serde(skip)]
    pub unobserved: &'static [(&'static str, &'static str)],
}

/// The engine version that introduced the codes published with it.
const FIRST_ALPHA: &str = "0.1.0-alpha.1";

/// The release of milestone M3, which introduces the codes of SPEC-0014 (decision P6); the
/// release task corrects it if the release takes another name.
const MILESTONE_RELEASE: &str = "0.1.0";

/// The reason of a code an analysis reports for the method it evaluates and no case observes.
const INHERITED: &str = "an analysis reports the codes of the method it evaluates (the check of \
    `base_input`, a cell, a scenario, a bar or the solved evaluation); no golden, contract or \
    fixture case of this analysis evaluates an input that raises it";

/// The reason of a reading code for a method whose input has no decimal field.
const NO_DECIMAL: &str = "its input has no decimal field (dates, whole numbers and choices only), \
    so no value of it is read as a decimal";

/// The base of an error entry: its code, added in the first alpha; the entry gives the rest.
const fn error(code: &'static str) -> CodeEntry {
    CodeEntry {
        code,
        kind: CodeKind::Error,
        meaning: "",
        reasons: &[],
        pointer_root: None,
        fix: "",
        methods: Methods::Listed(&[]),
        added_in: FIRST_ALPHA,
        unobserved: &[],
    }
}

/// The base of a warning entry, from its declaration: the code, the meaning and the pointer root
/// are those of the declaration, added in the first alpha; the entry gives the rest.
const fn warning(code: WarningCode) -> CodeEntry {
    CodeEntry {
        code: code.code(),
        kind: CodeKind::Warning,
        meaning: code.meaning(),
        reasons: &[],
        pointer_root: Some(code.root()),
        fix: "",
        methods: Methods::Listed(&[]),
        added_in: FIRST_ALPHA,
        unobserved: &[],
    }
}

/// `methods!(every)`, `methods!("a.b", ...)`, or `methods!(analyses, "a.b", ...)` for a code of
/// methods an analysis can evaluate, which every analysis method then reports too. Ids in
/// alphabetical order, the analyses first.
macro_rules! methods {
    (every) => {
        Methods::Every
    };
    (analyses $(, $id:literal)*) => {
        Methods::Listed(&[
            "analysis.goal_seek",
            "analysis.scenarios",
            "analysis.sensitivity",
            "analysis.tornado"
            $(, $id)*
        ])
    };
    ($($id:literal),+) => {
        Methods::Listed(&[$($id),+])
    };
}

/// The table: one entry per code, ordered by code, errors first. The meaning and the fix of an
/// error, and the fix of a warning, are written only here; the meaning of a warning only in its
/// declaration (`diagnostics.rs`).
pub const CATALOGUE: &[CodeEntry] = &[
    CodeEntry {
        meaning: "Invalid input: wrong type, missing required field, unknown field, a field \
            given twice, unknown value of a choice; the message names the field by its JSON \
            pointer and keeps the values expected, for example ``invalid input at \
            `/terminal/tv.gordon/first_flow`: missing required field `first_flow`; add it`` or \
            ``invalid input at `/stages/0/projection`: unknown variant `constant`, expected one \
            of `given`, `constant_growth`, `linear_decline` ``; only a malformed JSON text (a \
            syntax error, a truncated input) gives the line and column instead. Also: in \
            `dates.schedule` and the timelines of `series.project`, both of `frequency` and \
            `period_months` (in `dates.schedule` also neither; the message names both pointers), \
            a `period_months` of 0, or a `number_of_periods` outside 1 to 10000; in \
            `series.project`, a growth rate of −1 or lower as given or after conversion (named \
            by its pointer, for example `/growth/per_period/growth_rates/1`), a `per_period` \
            list without one rate per growth step, a missing or inapplicable `growth_basis`, and \
            a `timing` missing with a `schedule` timeline or given with a `periods` timeline",
        reasons: &[Reason::Syntax, Reason::Missing, Reason::UnknownField, Reason::Duplicate, Reason::Type, Reason::Enum, Reason::Conflict, Reason::Requires, Reason::Sign, Reason::Blank, Reason::Range, Reason::Length],
        fix: "Correct the field the pointer names: add a missing field, remove or rename an \
            unknown one, use one of the values listed; give exactly one of `frequency` and \
            `period_months`; `fairmark schema <method>` gives the full input",
        methods: methods!(every),
        ..error("FM-E001")
    },
    CodeEntry {
        meaning: "Empty cash flow series",
        reasons: &[Reason::Length],
        fix: "Provide at least one cash flow",
        methods: methods!(analyses, "ratios.debt_service", "tvm.irr", "tvm.npv", "tvm.present_value", "tvm.xirr", "tvm.xnpv"),
        unobserved: &[("analysis.*", INHERITED)],
        ..error("FM-E002")
    },
    CodeEntry {
        meaning: "Rate out of range: the rate per period, or per compounding period, is at or \
            below −100%; the message names the rate by its JSON pointer, for example \
            `/wacc_per_period/3` or `/inflation` in the DCF or `/finance_rate` in `tvm.mirr`; in \
            the DCF a rate converted with expected inflation that reaches −100% (possible only \
            at the edge of the decimal range) keeps the pointer of the rate as given and adds \
            the inflation it was converted with; for a nominal rate with $m$ compounding periods \
            a year (`rates.convert`, `tvm.xnpv`, `loans.*`) the message names the rate, for \
            example `/rate`, and states the rule that applies: the rate per compounding period \
            $r/m$ must be greater than −1, so the rate must be greater than $-m$; `tvm.irr` and \
            `tvm.xirr` apply the same rule to `guess`, before any iteration, and name `/guess`",
        reasons: &[Reason::Range],
        fix: "Rates are decimal fractions: 10% is `0.10`; a nominal rate with compounding is \
            checked per compounding period ($r/m$)",
        methods: methods!(analyses, "dcf.fcfe", "dcf.fcff", "loans.amortisation_schedule", "loans.instalment", "loans.number_of_instalments", "rates.convert", "rates.real_nominal", "ratios.debt_service", "tv.compare", "tv.limited_horizon", "tvm.annuity", "tvm.future_value", "tvm.irr", "tvm.mirr", "tvm.npv", "tvm.perpetuity", "tvm.present_value", "tvm.xirr", "tvm.xnpv"),
        ..error("FM-E003")
    },
    CodeEntry {
        meaning: "Growth ≥ discount rate (terminal value, perpetuity); in the DCF and in \
            `tvm.perpetuity` the message names the growth and the rate by their JSON pointers; \
            in the DCF, when the terminal rate was converted with expected inflation, it also \
            names the inflation field",
        reasons: &[Reason::Range],
        fix: "The Gordon model needs g < r; for a converted terminal rate, also check the \
            expected inflation",
        methods: methods!(analyses, "dcf.fcfe", "dcf.fcff", "tv.compare", "tv.gordon", "tv.h_model", "tv.normalised_income", "tv.value_driver", "tvm.perpetuity"),
        unobserved: &[("analysis.*", INHERITED)],
        ..error("FM-E004")
    },
    CodeEntry {
        meaning: "IRR or XIRR solver did not converge; the message names the solver",
        reasons: &[],
        fix: "The rate may lie outside the decimal range or far from `guess`: give a `guess` \
            near the expected rate",
        methods: methods!(analyses, "tvm.irr", "tvm.xirr"),
        unobserved: &[("analysis.*", INHERITED)],
        ..error("FM-E005")
    },
    CodeEntry {
        meaning: "`cash_flows` has no positive or no negative amount",
        reasons: &[Reason::Sign],
        fix: "IRR, XIRR and MIRR need both outflows and inflows",
        methods: methods!(analyses, "tvm.irr", "tvm.mirr", "tvm.xirr"),
        unobserved: &[("analysis.*", INHERITED)],
        ..error("FM-E006")
    },
    CodeEntry {
        meaning: "Unknown method or tool",
        reasons: &[Reason::Enum],
        fix: "See `fairmark methods`",
        methods: methods!(analyses),
        ..error("FM-E007")
    },
    CodeEntry {
        meaning: "Arithmetic overflow",
        reasons: &[],
        fix: "Inputs out of a realistic range",
        methods: methods!(every),
        unobserved: &[("*", "an overflow needs inputs at the edge of the decimal range: the extreme contract cases reach it in most methods; every other method computes with checked arithmetic, which reports any overflow as this code")],
        ..error("FM-E008")
    },
    CodeEntry {
        meaning: "Invalid date: malformed, impossible (`2023-02-29`) or outside 1900-01-01 to \
            2199-12-31; a date read from the input is named by its JSON pointer, for example \
            `/cash_flows/1/date`; a schedule (`dates.schedule`, or the `schedule` timeline of \
            `series.project` at `/timeline/schedule/number_of_periods`) whose generated end date \
            falls after 2199-12-31 is named at `/number_of_periods`, with the first date out of \
            range and the last period that fits",
        reasons: &[Reason::Type, Reason::Range],
        fix: "Write dates as ISO 8601 `YYYY-MM-DD` within the supported range; for a schedule, \
            give fewer periods or a shorter period length",
        methods: methods!(analyses, "dates.schedule", "dates.year_fraction", "ratios.covenants", "series.project", "statements.reorganise", "tvm.xirr", "tvm.xnpv"),
        unobserved: &[("analysis.*", INHERITED)],
        ..error("FM-E009")
    },
    CodeEntry {
        meaning: "A cash flow is dated before the valuation date",
        reasons: &[Reason::Range],
        fix: "Move the valuation date to or before the earliest flow, or omit it to use the \
            earliest flow date",
        methods: methods!(analyses, "tvm.xnpv"),
        unobserved: &[("analysis.*", INHERITED)],
        ..error("FM-E010")
    },
    CodeEntry {
        meaning: "No single rate can be isolated: more than one rate sets the present value to \
            zero, a repeated root is possible, or the sign changes of the flows show that \
            another rate exists; the message lists the intervals",
        reasons: &[],
        fix: "The IRR is ambiguous: use `tvm.npv` at the cost of capital, or `tvm.mirr` with \
            explicit rates",
        methods: methods!(analyses, "tvm.irr", "tvm.xirr"),
        unobserved: &[("analysis.*", INHERITED)],
        ..error("FM-E011")
    },
    CodeEntry {
        meaning: "Internal error: a defect in Fairmark, not in the input",
        reasons: &[],
        fix: "Report it with the `input_hash`; the input is never needed",
        methods: methods!(every),
        unobserved: &[("*", "a defect of the engine, not a condition of the input: no valid case raises it, and a case that did would be a defect to fix")],
        ..error("FM-E012")
    },
    CodeEntry {
        meaning: "Goal seek: the output minus the target has the same sign at both ends of the \
            bracket",
        reasons: &[],
        fix: "Widen the bracket so that the target lies between the outputs at its two ends",
        methods: methods!("analysis.goal_seek"),
        ..error("FM-E013")
    },
    CodeEntry {
        meaning: "Goal seek did not reach the tolerance within `max_iterations`; also returned \
            when the output jumps across the target (discontinuity)",
        reasons: &[],
        fix: "Raise `max_iterations` or the tolerance; check that the output is continuous in \
            the variable",
        methods: methods!("analysis.goal_seek"),
        ..error("FM-E014")
    },
    CodeEntry {
        meaning: "An analysis pointer (`variable`, override `pointer`, `output`) does not \
            resolve to a decimal",
        reasons: &[],
        fix: "Use an RFC 6901 pointer to an existing decimal field, for example `/discount_rate`",
        methods: methods!(analyses),
        ..error("FM-E015")
    },
    CodeEntry {
        meaning: "The analysis needs more than 10,000 evaluations of the inner method, or more \
            than 1,000,000 evaluations × values in `base_input`",
        reasons: &[],
        fix: "Split the request into smaller tables, or shorten the inner input",
        methods: methods!(analyses),
        ..error("FM-E016")
    },
    CodeEntry {
        meaning: "An analysis method was asked to evaluate another analysis method",
        reasons: &[Reason::Conflict],
        fix: "Run the inner analysis directly; analyses do not nest",
        methods: methods!(analyses),
        ..error("FM-E017")
    },
    CodeEntry {
        meaning: "A terminal value input is outside its economic domain: a return on new \
            invested capital or a capitalisation rate of zero or below, a multiple or metric of \
            zero or below, a finite horizon outside 1 to 10,000 periods, a negative half-life, \
            or a negative asset value, liability, liquidation cost or tax on gains",
        reasons: &[Reason::Range],
        fix: "Check the sign and the unit of the field named in the message; obligations belong \
            in `liabilities`, not as negative assets",
        methods: methods!(analyses, "dcf.fcfe", "dcf.fcff", "tv.compare", "tv.exit_multiple", "tv.h_model", "tv.limited_horizon", "tv.liquidation", "tv.normalised_income", "tv.value_driver"),
        unobserved: &[("analysis.*", INHERITED)],
        ..error("FM-E018")
    },
    CodeEntry {
        meaning: "Enterprise and equity measures are mixed: a comparison of terminal values \
            declared on one basis contains an exit multiple, a normalised income or a \
            liquidation of the other basis, or the terminal technique of a DCF is an exit \
            multiple, a normalised income or a liquidation of the other basis (P/E and P/BV are \
            equity; EV/EBITDA, EV/EBIT, EV/Sales are enterprise; `dcf.fcff` is enterprise, \
            `dcf.fcfe` is equity); `tv.value_driver` inside `dcf.fcfe` (its terms, NOPAT and \
            RONIC, are firm-level quantities, SPEC-0001 Decision 23); a net financial position \
            given to `dcf.fcfe`, whose FCFE already include the debt",
        reasons: &[Reason::Conflict],
        fix: "Use one basis throughout: an enterprise multiple with an enterprise comparison or \
            `dcf.fcff`, P/E or P/BV with an equity comparison or `dcf.fcfe`, and declare a \
            normalised income or a liquidation on the basis of the comparison or of the DCF; \
            with `dcf.fcfe`, remove the net financial position and give cash that the FCFE do \
            not reflect in `non_operating_assets`, or value the enterprise with `dcf.fcff`",
        methods: methods!(analyses, "dcf.fcfe", "dcf.fcff", "tv.compare"),
        unobserved: &[("analysis.*", INHERITED)],
        ..error("FM-E019")
    },
    CodeEntry {
        meaning: "Balloon amount out of range: negative, not lower than the principal, or given \
            with a `bullet` schedule",
        reasons: &[Reason::Requires, Reason::Range],
        fix: "Give a balloon amount of at least 0 and lower than the principal; omit it for \
            `bullet`",
        methods: methods!(analyses, "loans.amortisation_schedule", "loans.instalment"),
        unobserved: &[("analysis.*", INHERITED)],
        ..error("FM-E020")
    },
    CodeEntry {
        meaning: "The instalment never repays the loan: it is 0 or below, or it does not exceed \
            the interest of the first period, whatever the sign of the rate",
        reasons: &[Reason::Range],
        fix: "Raise `instalment` above 0 and above periodic rate × principal (for payments in \
            advance, periodic rate × principal / (1 + periodic rate))",
        methods: methods!(analyses, "loans.number_of_instalments"),
        unobserved: &[("analysis.*", INHERITED)],
        ..error("FM-E021")
    },
    CodeEntry {
        meaning: "Principal grace period not lower than the number of instalments, or given with \
            a `bullet` schedule",
        reasons: &[Reason::Requires, Reason::Range],
        fix: "Give fewer grace periods than instalments; omit them for `bullet`, which is \
            interest only until the last instalment",
        methods: methods!(analyses, "loans.amortisation_schedule"),
        unobserved: &[("analysis.*", INHERITED)],
        ..error("FM-E022")
    },
    CodeEntry {
        meaning: "With rounding, the outstanding balance would become negative before the last \
            period, or the final-period adjustment would make the last principal portion or \
            instalment negative",
        reasons: &[Reason::Range],
        fix: "Round to more decimal places, or check that the loan is large enough for the \
            rounding chosen",
        methods: methods!(analyses, "loans.amortisation_schedule"),
        unobserved: &[("analysis.*", INHERITED)],
        ..error("FM-E023")
    },
    CodeEntry {
        meaning: "The cash flows and the discount rates of a DCF are declared in different terms \
            (`nominal` and `real`) and no expected inflation is given",
        reasons: &[Reason::Requires],
        fix: "Give expected inflation (`inflation`, or `inflation_per_period` with \
            `terminal_inflation`), so that the discount rates are converted to the terms of the \
            cash flows by the exact Fisher relation; or restate the discount rates or the cash \
            flows in the same terms, so that `cash_flow_terms` equals `discount_rate_terms`. \
            When one of the two was not given, it defaults to `nominal`; the message names it \
            and the value to give",
        methods: methods!(analyses, "dcf.fcfe", "dcf.fcff"),
        unobserved: &[("analysis.*", INHERITED)],
        ..error("FM-E024")
    },
    CodeEntry {
        meaning: "A count of a DCF does not match its stages: a `given` stage with more or fewer \
            flows than its `periods`, rates or expected inflation per period not one per period \
            of the explicit horizon, a base flow missing for a generated first stage, or a base \
            flow given when the first stage is `given`",
        reasons: &[Reason::Missing, Reason::Requires, Reason::Length],
        fix: "Give exactly one flow, rate or inflation per period, as the message states; give \
            `base_flow` only when the first stage is `constant_growth` or `linear_decline`",
        methods: methods!(analyses, "dcf.fcfe", "dcf.fcff"),
        unobserved: &[("analysis.*", INHERITED)],
        ..error("FM-E025")
    },
    CodeEntry {
        meaning: "The financial statements do not reconcile (`statements.reorganise`): a total \
            given differs from the sum of its components, a net amount from gross less \
            accumulated, total assets from total liabilities and equity, the profit of equity \
            item A.IX from item 21 of the income statement, an \"of which\" part (B10 c, or B10 \
            a and b without it, within B10 a to c included) or an amount beyond one year exceeds \
            its aggregate, a split of an override does not sum to the year's aggregate, the \
            amounts beyond one year of the parts of a split of shareholder loans exceed a part \
            or differ from the loans', a total of the reclassified form differs from its value \
            derived by Appendix B, total funds invested differ from the sources of a \
            reclassified balance sheet, or of a statutory one once the separate lines taken as \
            zero are counted (item A, and lines D and E presented within C.II or D; the message \
            names them, while with every item given the difference is `FM-E012`), an adjustment \
            (or the interest cost of the employee severance indemnity) exceeds what remains in \
            its source, or the current part of a lease liability exceeds the liability; the \
            message names both sides by the JSON pointers of the items read and gives both \
            amounts and the difference. The comparison is exact, with no tolerance, and uses \
            only items given (a part presented within C.II or D counts as given): a relation \
            with a side missing, or resting on item A or an \"of which\" part taken as zero, is \
            not checked and reported as `not_checked`",
        reasons: &[Reason::Reconcile],
        fix: "Correct the amount the message names, give the item taken as zero that is not \
            zero, or leave out one side of the relation to have it reported as not checked; for \
            statements filed in euro units, give the rounding reserve within other reserves \
            (A.VI) so that the totals reconcile",
        methods: methods!(analyses, "statements.reorganise"),
        unobserved: &[("analysis.*", INHERITED)],
        ..error("FM-E026")
    },
    CodeEntry {
        meaning: "Below the minimum input of a method (ADR 0014 G10.1; `ratios.*`, SPEC-0007 \
            R12): no output has every input it needs (for `ratios.covenants`, no covenant can be \
            tested or decided by its rule), so the result would be made only of nulls; the \
            message names the method and lists the alternative sets of inputs, any one of which \
            is enough, for example ``give at least one of these sets of inputs: \
            [`/closing/cash`] or [`/closing/current_assets`]``",
        reasons: &[Reason::Missing],
        fix: "Give every input of one of the sets listed; the method choices alone compute \
            nothing",
        methods: methods!(analyses, "ratios.capital_structure", "ratios.covenants", "ratios.debt_service", "ratios.liquidity", "ratios.profitability", "ratios.working_capital"),
        unobserved: &[("analysis.*", INHERITED)],
        ..error("FM-E027")
    },
    CodeEntry {
        meaning: "Unknown catalogue code: a single code was requested that the catalogue does \
            not hold; the codes it holds are listed in `expected`",
        reasons: &[Reason::Enum],
        fix: "Use one of the codes listed in `expected`, or leave out the code to read the \
            whole catalogue",
        // Raised by the catalogue channels, never by a method.
        methods: Methods::Listed(&[]),
        added_in: MILESTONE_RELEASE,
        ..error("FM-E028")
    },
    CodeEntry {
        fix: "Give the value with at most 28 decimal places and 28 significant digits, or use \
            the rounded value the warning reports",
        methods: methods!(every),
        unobserved: &[
            ("dates.schedule", NO_DECIMAL),
            ("dates.year_fraction", NO_DECIMAL),
        ],
        ..warning(WarningCode::RoundedOnReading)
    },
    CodeEntry {
        fix: "Check the sign of `base_value`: a negative base is projected as given",
        methods: methods!(analyses, "series.project"),
        unobserved: &[("analysis.*", INHERITED)],
        ..warning(WarningCode::NegativeBaseValue)
    },
    CodeEntry {
        fix: "Check the sign of the projection; give the flows of the stage explicitly with \
            `projection` `given` when a growth of a negative flow is not intended",
        methods: methods!(analyses, "dcf.fcfe", "dcf.fcff"),
        unobserved: &[("analysis.*", INHERITED)],
        ..warning(WarningCode::GrowthOnNegativeFlow)
    },
    CodeEntry {
        fix: "Raise the perpetual growth to at least the expected inflation, or keep it to value \
            a decline in real terms after the horizon",
        methods: methods!(analyses, "dcf.fcfe", "dcf.fcff"),
        unobserved: &[("analysis.*", INHERITED)],
        ..warning(WarningCode::PerpetualGrowthBelowInflation)
    },
    CodeEntry {
        fix: "Give a terminal value in `terminal` (`given`, or a `tv.*` technique), or include \
            an exit value in the last flow",
        methods: methods!(analyses, "dcf.fcfe", "dcf.fcff"),
        unobserved: &[("analysis.*", INHERITED)],
        ..warning(WarningCode::NoTerminalValue)
    },
    CodeEntry {
        fix: "Check the sign of the given terminal value; keep it negative for a cost at the \
            horizon, such as a decommissioning cost",
        methods: methods!(analyses, "dcf.fcfe", "dcf.fcff"),
        unobserved: &[("analysis.*", INHERITED)],
        ..warning(WarningCode::NegativeGivenTerminalValue)
    },
    CodeEntry {
        fix: "Read the terminal value weight as not meaningful; the terminal value and the value \
            are reported as computed",
        methods: methods!(analyses, "dcf.fcfe", "dcf.fcff"),
        unobserved: &[("analysis.*", INHERITED)],
        ..warning(WarningCode::TerminalValueWeightNotMeaningful)
    },
    CodeEntry {
        fix: "Align the growth of the last explicit period with the perpetual growth, or extend \
            the explicit horizon until the growth is steady",
        methods: methods!(analyses, "dcf.fcfe", "dcf.fcff"),
        unobserved: &[("analysis.*", INHERITED)],
        ..warning(WarningCode::LastGrowthDiffersFromPerpetualGrowth)
    },
    CodeEntry {
        fix: "Give `terminal_discount_time` `horizon` for a price at a date, unless discounting \
            it half a period earlier is intended",
        methods: methods!(analyses, "dcf.fcfe", "dcf.fcff"),
        unobserved: &[("analysis.*", INHERITED)],
        ..warning(WarningCode::PriceAtDateDiscountedAtHalfPeriod)
    },
    CodeEntry {
        fix: "Give `terminal_discount_time` `mid_period` for a perpetuity-growth terminal value \
            under mid-period timing, unless discounting it at the horizon is intended",
        methods: methods!(analyses, "dcf.fcfe", "dcf.fcff"),
        unobserved: &[("analysis.*", INHERITED)],
        ..warning(WarningCode::PerpetuityDiscountedAtHorizon)
    },
    CodeEntry {
        fix: "Check the net financial position, the bridge items and the flows; a negative \
            equity value is reported as computed, not floored at zero",
        methods: methods!(analyses, "dcf.fcfe", "dcf.fcff"),
        unobserved: &[("analysis.*", INHERITED)],
        ..warning(WarningCode::NegativeEquityValue)
    },
    CodeEntry {
        fix: "Give `net_financial_position` to value the equity",
        methods: methods!(analyses, "dcf.fcff"),
        unobserved: &[("analysis.*", INHERITED)],
        ..warning(WarningCode::NoNetFinancialPosition)
    },
    CodeEntry {
        fix: "List the other items of the net financial position in `other_items`, or give `[]` \
            for none",
        methods: methods!(analyses, "ratios.capital_structure", "ratios.debt_service"),
        unobserved: &[("analysis.*", INHERITED)],
        ..warning(WarningCode::NoOtherItemsOfNetFinancialPosition)
    },
    CodeEntry {
        fix: "Give the reserve balance in `debt_schedule.reserve_balance`, or 0 for none",
        methods: methods!(analyses, "ratios.debt_service"),
        unobserved: &[("analysis.*", INHERITED)],
        ..warning(WarningCode::NoReserveBalance)
    },
    CodeEntry {
        fix: "Give the treatment of the write-down in `treatments`, `operating` or `investing`, \
            to confirm or change its place",
        methods: methods!(analyses, "statements.reorganise"),
        unobserved: &[("analysis.*", INHERITED)],
        ..warning(WarningCode::WriteDownBelowEbitdaByDefault)
    },
    CodeEntry {
        fix: "Read the results as not independently verified, or evaluate a method whose status \
            is `available`",
        methods: methods!(analyses),
        ..warning(WarningCode::EvaluatedMethodPreview)
    },
    CodeEntry {
        fix: "Send decimals as strings, or as JSON numbers that no library converts to floats; \
            in Python use `Decimal` or strings",
        methods: methods!(every),
        unobserved: &[(
            "dates.year_fraction",
            "its input holds dates and choices only, no number, so no value of it can arrive as \
             a binary float",
        )],
        ..warning(WarningCode::ArrivedAsBinaryFloat)
    },
];

/// The version of the catalogue schema, snapshotted as `schemas/codes/v<N>.json` (R18, decision
/// 3). A code added to the catalogue after this version is released needs the next version: the
/// snapshot of a released version never changes.
pub const CODES_SCHEMA_VERSION: u32 = 1;

/// The catalogue schema (R18): `$defs/ErrorCode` and `$defs/WarningCode`, each the enum of the
/// codes of that kind in the order of the table, and nothing else. The root states its version,
/// `x-fairmark-codes-version`. The schemas of results do not refer to it with `$ref`, so a
/// client still accepts a code it does not know (ADR 0014 G8).
pub fn codes_schema() -> serde_json::Value {
    let of = |kind: CodeKind| -> Vec<&'static str> {
        CATALOGUE
            .iter()
            .filter(|e| e.kind == kind)
            .map(|e| e.code)
            .collect()
    };
    serde_json::json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "Fairmark error and warning codes",
        "description": "Every code of the catalogue of this version: `ErrorCode` for the code of \
            an error report, `WarningCode` for the code of an entry of `diagnostics.warnings`. A \
            later version may add codes; a client accepts a code it does not know.",
        "x-fairmark-codes-version": CODES_SCHEMA_VERSION,
        "$defs": {
            "ErrorCode": {
                "description": "The stable code of an error, `FM-E` and three digits.",
                "type": "string",
                "enum": of(CodeKind::Error),
            },
            "WarningCode": {
                "description": "The stable code of a warning, `FM-W` and three digits.",
                "type": "string",
                "enum": of(CodeKind::Warning),
            },
        },
    })
}

/// The catalogue response `{engine_version, entries}` (R15), filtered by `kind` (`error` or
/// `warning`) and by `code`, every channel returning it unchanged.
pub fn codes(kind: Option<&str>, code: Option<&str>) -> Result<serde_json::Value> {
    let kind = kind.map(CodeKind::parse).transpose()?;
    if let Some(code) = code {
        if !CATALOGUE.iter().any(|e| e.code == code) {
            return Err(FairmarkError::UnknownCode(code.to_owned()));
        }
    }
    let entries: Vec<&CodeEntry> = CATALOGUE
        .iter()
        .filter(|e| kind.is_none_or(|k| e.kind == k))
        .filter(|e| code.is_none_or(|c| e.code == c))
        .collect();
    serde_json::to_value(CodesResponse {
        engine_version: crate::ENGINE_VERSION,
        entries,
    })
    .map_err(|_| FairmarkError::Internal("the catalogue response is not serialisable"))
}

/// The catalogue response (R15).
#[derive(Debug, Serialize, JsonSchema)]
pub struct CodesResponse {
    /// The version of the engine that holds the catalogue.
    pub engine_version: &'static str,
    /// The entries selected, ordered by code, errors first.
    pub entries: Vec<&'static CodeEntry>,
}

impl CodeKind {
    /// Every kind, as written in a filter.
    const ALL: [(&'static str, CodeKind); 2] =
        [("error", CodeKind::Error), ("warning", CodeKind::Warning)];

    /// The kind written as `text`; an unknown kind is `FM-E001` `enum`, with no pointer because
    /// the filter is not part of an input (decision P4).
    fn parse(text: &str) -> Result<Self> {
        Self::ALL
            .iter()
            .find(|(name, _)| *name == text)
            .map(|(_, kind)| *kind)
            .ok_or_else(|| {
                FairmarkError::InvalidInput(format!(
                    "unknown catalogue kind '{text}', expected `error` or `warning`"
                ))
                .because(Reason::Enum)
                .expected(Self::ALL.iter().map(|(name, _)| *name))
                .fix("give `error` or `warning`, or leave out the kind to read every code")
            })
    }
}

impl Serialize for Methods {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Methods::Every => serializer.serialize_str("every"),
            Methods::Listed(ids) => ids.serialize(serializer),
        }
    }
}

impl JsonSchema for Methods {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "CodeMethods".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "The method ids that can emit the code, in alphabetical order, or \
                \"every\" for a code every method can emit.",
            "oneOf": [
                {"type": "string", "const": "every"},
                {"type": "array", "items": {"type": "string"}, "uniqueItems": true}
            ]
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::{json, Value};

    use super::*;
    use crate::diagnostics::WarningCode;
    use crate::error::samples::every_variant;

    const ANALYSIS: &str = "analysis.";

    fn entry(code: &str) -> Option<&'static CodeEntry> {
        CATALOGUE.iter().find(|e| e.code == code)
    }

    fn is_carrier(e: &FairmarkError) -> bool {
        matches!(e, FairmarkError::Detailed(_) | FairmarkError::Several(_))
    }

    /// AC7: every variant of `FairmarkError` has an entry of kind `error` with its code; the
    /// helper fails to compile when a variant has no value.
    #[test]
    fn every_error_variant_has_an_entry_with_its_code() {
        for e in every_variant() {
            let code = e.code();
            let found = entry(code).unwrap_or_else(|| panic!("{code} ({e:?}) has no entry"));
            assert_eq!(found.kind, CodeKind::Error, "{code}");
        }
    }

    /// AC7: every error entry is the code of a variant; no entry without one.
    #[test]
    fn every_error_entry_is_the_code_of_a_variant() {
        let emitted: BTreeSet<&str> = every_variant()
            .iter()
            .filter(|e| !is_carrier(e))
            .map(FairmarkError::code)
            .collect();
        let entries: BTreeSet<&str> = CATALOGUE
            .iter()
            .filter(|e| e.kind == CodeKind::Error)
            .map(|e| e.code)
            .collect();
        assert_eq!(entries, emitted);
    }

    /// AC7: every warning declaration has an entry of kind `warning` with its code and its
    /// pointer root, and every warning entry is a declaration.
    #[test]
    fn warning_entries_are_the_declarations() {
        for code in WarningCode::ALL {
            let found =
                entry(code.code()).unwrap_or_else(|| panic!("{code} ({code:?}) has no entry"));
            assert_eq!(found.kind, CodeKind::Warning, "{code}");
            assert_eq!(found.pointer_root, Some(code.root()), "{code}");
            assert_eq!(found.meaning, code.meaning(), "{code}");
        }
        for e in CATALOGUE.iter().filter(|e| e.kind == CodeKind::Warning) {
            assert!(
                WarningCode::from_code(e.code).is_some(),
                "{} is not declared",
                e.code
            );
        }
    }

    /// R9, R15: one entry per code, ordered by code, so the errors come first.
    #[test]
    fn entries_are_unique_and_ordered_by_code_errors_first() {
        assert!(!CATALOGUE.is_empty());
        for pair in CATALOGUE.windows(2) {
            assert!(
                pair[0].code < pair[1].code,
                "{} {}",
                pair[0].code,
                pair[1].code
            );
        }
        let first_warning = CATALOGUE
            .iter()
            .position(|e| e.kind == CodeKind::Warning)
            .unwrap();
        assert!(CATALOGUE[..first_warning]
            .iter()
            .all(|e| e.kind == CodeKind::Error));
        assert!(CATALOGUE[first_warning..]
            .iter()
            .all(|e| e.kind == CodeKind::Warning));
    }

    /// Decision 13: the codes every method can emit as it reads its input are declared for
    /// every method.
    #[test]
    fn reading_codes_are_declared_for_every_method() {
        for code in ["FM-E001", "FM-W001", "FM-W017"] {
            let found = entry(code).unwrap_or_else(|| panic!("{code} has no entry"));
            assert_eq!(found.methods, Methods::Every, "{code}");
        }
    }

    /// R9: every field of every entry is filled as its kind requires.
    #[test]
    fn entries_are_complete() {
        let ids: BTreeSet<&str> = crate::METHODS.iter().map(|m| m.id).collect();
        for e in CATALOGUE {
            let prefix = match e.kind {
                CodeKind::Error => "FM-E",
                CodeKind::Warning => "FM-W",
            };
            assert!(
                e.code.len() == 7
                    && e.code.starts_with(prefix)
                    && e.code[4..].bytes().all(|b| b.is_ascii_digit()),
                "{}",
                e.code
            );
            assert!(!e.meaning.trim().is_empty(), "{}: meaning", e.code);
            assert!(!e.fix.trim().is_empty(), "{}: fix", e.code);
            assert!(!e.added_in.is_empty(), "{}: added_in", e.code);
            match e.kind {
                CodeKind::Error => assert_eq!(e.pointer_root, None, "{}", e.code),
                CodeKind::Warning => {
                    assert!(e.reasons.is_empty(), "{}: a warning has no reason", e.code);
                    assert!(e.pointer_root.is_some(), "{}", e.code);
                }
            }
            let mut reasons = e.reasons.to_vec();
            reasons.dedup();
            assert_eq!(
                reasons.len(),
                e.reasons.len(),
                "{}: repeated reason",
                e.code
            );
            if let Methods::Listed(listed) = e.methods {
                for pair in listed.windows(2) {
                    assert!(pair[0] < pair[1], "{}: {listed:?} not in order", e.code);
                }
                for id in listed {
                    assert!(ids.contains(id), "{}: unknown method {id}", e.code);
                }
            }
        }
    }

    /// R11: each pair declared and never observed names a declared method and gives a reason.
    #[test]
    fn unobserved_pairs_are_declared_and_explained() {
        for e in CATALOGUE {
            for (method, reason) in e.unobserved {
                assert!(!reason.trim().is_empty(), "{} {method}: no reason", e.code);
                let declared = match (e.methods, *method) {
                    (Methods::Every, "*") => true,
                    (Methods::Every, id) => crate::METHODS.iter().any(|m| m.id == id),
                    (Methods::Listed(listed), "analysis.*") => {
                        listed.iter().any(|m| m.starts_with(ANALYSIS))
                    }
                    (Methods::Listed(listed), id) => listed.contains(&id),
                };
                assert!(declared, "{} {method}: not a declared method", e.code);
            }
        }
    }

    /// Decision P6: the 44 codes of 0.1.0-alpha.1 were added in it.
    #[test]
    fn the_codes_of_the_first_alpha_were_added_in_it() {
        let first: Vec<String> = (1..=27)
            .map(|n| format!("FM-E{n:03}"))
            .chain((1..=17).map(|n| format!("FM-W{n:03}")))
            .collect();
        for code in &first {
            let found = entry(code).unwrap_or_else(|| panic!("{code} has no entry"));
            assert_eq!(found.added_in, "0.1.0-alpha.1", "{code}");
        }
    }

    /// Decision P6: `FM-E028` is added in the release of the milestone; 45 codes in all.
    #[test]
    fn fm_e028_is_added_in_the_milestone_release() {
        let found = entry("FM-E028").unwrap();
        assert_eq!(found.added_in, "0.1.0");
        assert_eq!(found.reasons, [Reason::Enum]);
        assert_eq!(found.methods, Methods::Listed(&[]));
        assert_eq!(CATALOGUE.len(), 45);
    }

    /// The response writes `methods` as `"every"` or a list, and leaves out `unobserved`.
    #[test]
    fn methods_serialise_as_every_or_a_list() {
        assert_eq!(
            serde_json::to_value(Methods::Every).unwrap(),
            serde_json::json!("every")
        );
        assert_eq!(
            serde_json::to_value(Methods::Listed(&["tvm.irr", "tvm.xirr"])).unwrap(),
            serde_json::json!(["tvm.irr", "tvm.xirr"])
        );
        let e = CodeEntry {
            code: "FM-E999",
            kind: CodeKind::Error,
            meaning: "m",
            reasons: &[Reason::Enum],
            pointer_root: None,
            fix: "f",
            methods: Methods::Listed(&[]),
            added_in: "v",
            unobserved: &[("tvm.npv", "r")],
        };
        assert_eq!(
            serde_json::to_value(e).unwrap(),
            serde_json::json!({
                "code": "FM-E999", "kind": "error", "meaning": "m", "reasons": ["enum"],
                "pointer_root": null, "fix": "f", "methods": [], "added_in": "v"
            })
        );
    }

    /// The codes of `kind` in the table, in its order.
    fn codes_of(kind: CodeKind) -> Vec<&'static str> {
        CATALOGUE
            .iter()
            .filter(|e| e.kind == kind)
            .map(|e| e.code)
            .collect()
    }

    /// The enums of `$defs/ErrorCode` and `$defs/WarningCode` of a catalogue schema.
    fn enums(schema: &Value) -> (Vec<&str>, Vec<&str>) {
        let of = |name: &str| -> Vec<&str> {
            schema["$defs"][name]["enum"]
                .as_array()
                .unwrap_or_else(|| panic!("$defs/{name}/enum"))
                .iter()
                .map(|c| c.as_str().unwrap())
                .collect()
        };
        (of("ErrorCode"), of("WarningCode"))
    }

    /// R18, AC12: the catalogue schema lists every code of the table as an enum of its kind,
    /// and nothing else; its root states its version.
    #[test]
    fn the_catalogue_schema_enums_are_the_catalogue() {
        let schema = codes_schema();
        let (errors, warnings) = enums(&schema);
        assert_eq!(errors, codes_of(CodeKind::Error));
        assert_eq!(warnings, codes_of(CodeKind::Warning));
        assert_eq!(errors.len() + warnings.len(), CATALOGUE.len());
        assert_eq!(schema["x-fairmark-codes-version"], CODES_SCHEMA_VERSION);
        let defs: Vec<&String> = schema["$defs"].as_object().unwrap().keys().collect();
        assert_eq!(defs, ["ErrorCode", "WarningCode"]);
    }

    /// R18, decision 3: the snapshot of the current version, `schemas/codes/v<N>.json`, lists
    /// the codes of the table, so a code added without regenerating (or, once the version is
    /// released, without a new version) fails here and in `schema_snapshots.py --check`.
    #[test]
    fn the_catalogue_snapshot_lists_the_catalogue() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../schemas/codes/v{CODES_SCHEMA_VERSION}.json"));
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{}: {e}; run `uv run just generate`", path.display()));
        let snapshot: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            enums(&snapshot),
            enums(&codes_schema()),
            "{} is stale: run `uv run just generate`",
            path.display()
        );
    }

    fn entries(response: &Value) -> &Vec<Value> {
        response["entries"].as_array().expect("entries")
    }

    fn report(error: FairmarkError) -> Value {
        serde_json::to_value(error.to_report()).unwrap()
    }

    /// R15: without a filter, the whole table, in its order, with the engine version; every
    /// entry has the fields of R9 and nothing else.
    #[test]
    fn the_response_without_filter_is_the_whole_catalogue() {
        let response = codes(None, None).unwrap();
        let keys: Vec<&String> = response.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["engine_version", "entries"]);
        assert_eq!(response["engine_version"], crate::ENGINE_VERSION);
        assert_eq!(
            entries(&response),
            &CATALOGUE
                .iter()
                .map(|e| serde_json::to_value(e).unwrap())
                .collect::<Vec<_>>()
        );
        for e in entries(&response) {
            let fields: Vec<&String> = e.as_object().unwrap().keys().collect();
            assert_eq!(
                fields,
                [
                    "code",
                    "kind",
                    "meaning",
                    "reasons",
                    "pointer_root",
                    "fix",
                    "methods",
                    "added_in"
                ]
            );
        }
        assert_eq!(codes(None, None).unwrap(), response, "deterministic");
    }

    /// R12, R15: a kind keeps the entries of that kind, in the order of the table.
    #[test]
    fn the_response_by_kind_keeps_that_kind() {
        let all = codes(None, None).unwrap();
        for kind in ["error", "warning"] {
            let response = codes(Some(kind), None).unwrap();
            let want: Vec<&Value> = entries(&all).iter().filter(|e| e["kind"] == kind).collect();
            assert!(!want.is_empty(), "{kind}");
            assert_eq!(
                entries(&response).iter().collect::<Vec<_>>(),
                want,
                "{kind}"
            );
            assert_eq!(response["engine_version"], crate::ENGINE_VERSION);
        }
    }

    /// R12, R15: a code gives the response with that single entry.
    #[test]
    fn the_response_by_code_is_that_entry() {
        for code in ["FM-E004", "FM-W017"] {
            let response = codes(None, Some(code)).unwrap();
            let found = entries(&response);
            assert_eq!(found.len(), 1, "{code}");
            assert_eq!(found[0]["code"], code);
            assert_eq!(
                found[0],
                serde_json::to_value(entry(code).unwrap()).unwrap()
            );
        }
        // Both filters apply together: a code of the other kind gives no entry.
        assert_eq!(
            entries(&codes(Some("error"), Some("FM-E004")).unwrap()).len(),
            1
        );
        assert!(entries(&codes(Some("warning"), Some("FM-E004")).unwrap()).is_empty());
    }

    /// R16, AC10, decision P4: an unknown code is `FM-E028`, `reason` `enum`, every known code
    /// in `expected`, `pointer` `null`.
    #[test]
    fn an_unknown_code_is_fm_e028_with_the_known_codes() {
        for kind in [None, Some("error"), Some("warning")] {
            let error = codes(kind, Some("FM-E999")).unwrap_err();
            assert_eq!(error.code(), "FM-E028");
            let report = report(error);
            assert_eq!(report["code"], "FM-E028");
            assert_eq!(report["reason"], "enum");
            assert_eq!(report["pointer"], Value::Null);
            assert_eq!(
                report["expected"],
                json!(CATALOGUE.iter().map(|e| e.code).collect::<Vec<_>>())
            );
            assert!(report["message"].as_str().unwrap().contains("FM-E999"));
            assert_eq!(report["errors"].as_array().unwrap().len(), 1);
        }
    }

    /// Decision P4: an unknown kind is `FM-E001`, `reason` `enum`, `expected` the two kinds,
    /// `pointer` `null`.
    #[test]
    fn an_unknown_kind_is_fm_e001_enum_with_the_kinds() {
        for code in [None, Some("FM-E004")] {
            let error = codes(Some("errors"), code).unwrap_err();
            assert_eq!(error.code(), "FM-E001");
            let report = report(error);
            assert_eq!(report["reason"], "enum");
            assert_eq!(report["pointer"], Value::Null);
            assert_eq!(report["expected"], json!(["error", "warning"]));
            assert!(report["message"].as_str().unwrap().contains("errors"));
        }
    }
}
