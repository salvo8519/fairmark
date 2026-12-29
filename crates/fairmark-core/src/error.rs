//! Typed errors with stable, documented codes.
//!
//! Codes never change meaning once released: agents and integrations can
//! match on them. The meaning, reasons and fix of every code are written once, in the code
//! catalogue (`codes.rs`), which checks the codes of this file against its table.

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::Serialize;

use crate::diagnostics::pointer_cmp;
use crate::num::text;
use crate::rates::Compounding;

/// Every failure the engine can report. Nothing is ever silently defaulted.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FairmarkError {
    #[error("invalid input: {0}")]
    InvalidInput(String),

    #[error("the cash flow series is empty")]
    EmptyCashFlows,

    /// A list of periods that must hold at least one is empty, the condition of
    /// `EmptyCashFlows` (one code, `FM-E002`) for a list that the message names, for example
    /// the periods of a debt schedule (SPEC-0007 R24).
    #[error("{0}")]
    EmptyPeriods(&'static str),

    #[error(
        "rate out of range (got {}): one plus the rate per period, or per compounding period, \
         must be positive",
        text(.0)
    )]
    RateOutOfRange(Decimal),

    #[error(
        "terminal growth ({}) must be lower than the discount rate ({})",
        text(.growth),
        text(.rate)
    )]
    GrowthNotBelowRate { growth: Decimal, rate: Decimal },

    #[error(
        "the {solver} solver did not converge after {iterations} iterations: {}",
        .cause.as_deref().unwrap_or(
            "the rate may lie outside the decimal range or far from `guess`; give a `guess` \
             near the expected rate"
        )
    )]
    NoConvergence {
        /// `IRR` or `XIRR`.
        solver: &'static str,
        iterations: u32,
        /// Why it did not converge, when the engine knows it (SPEC-0016 R49): a flow whose
        /// present value leaves the decimal range at the trial rates. `None` gives the general
        /// reason. The same condition and code; the cause only locates it.
        cause: Option<String>,
    },

    #[error(
        "`cash_flows` needs at least one positive and one negative amount{}",
        if *netted {
            " after the flows of one instant under the day count are netted"
        } else {
            ""
        }
    )]
    NoSignChange {
        /// True when the check is made after netting the flows of one instant under the day
        /// count (`tvm.xirr`, `tvm.xmirr`).
        netted: bool,
    },

    /// The condition of `FM-E006` for `tvm.payback`, which needs an investment only: no
    /// negative amount (SPEC-0016 R4). Same code as [`FairmarkError::NoSignChange`], its own
    /// message.
    #[error(
        "nothing to recover: `cash_flows` holds no negative amount, so there is no investment \
         for the payback to recover"
    )]
    NothingToRecover,

    #[error("unknown method '{0}'")]
    UnknownMethod(String),

    #[error("arithmetic overflow while computing {0}")]
    Overflow(&'static str),

    #[error("invalid date: {0}")]
    InvalidDate(String),

    #[error("a cash flow dated {date} precedes the valuation date {valuation_date}")]
    FlowBeforeValuationDate {
        date: String,
        valuation_date: String,
    },

    #[error(
        "no single rate can be isolated: {0}; use `tvm.npv` at the cost of capital or \
         `tvm.mirr` with explicit rates"
    )]
    MultipleRates(String),

    #[error(
        "internal error ({0}); this is a defect in Fairmark, please report it with the input hash"
    )]
    Internal(&'static str),

    #[error("the target is not bracketed: {0}")]
    TargetNotBracketed(String),

    #[error("goal seek did not reach the tolerance after {iterations} iterations: {detail}")]
    GoalSeekNoConvergence { iterations: u32, detail: String },

    #[error("invalid analysis pointer '{pointer}': {reason}")]
    InvalidPointer { pointer: String, reason: String },

    #[error("evaluation limit exceeded: {0}")]
    EvaluationLimit(String),

    #[error("'{0}' is an analysis method; an analysis cannot evaluate another analysis")]
    NestedAnalysis(String),

    #[error("terminal value input outside its domain: {0}")]
    TerminalValueDomain(String),

    #[error("enterprise and equity measures are mixed: {0}")]
    MixedBasis(String),

    #[error("balloon amount out of range: {0}")]
    BalloonOutOfRange(String),

    #[error(
        "`instalment` ({}) never repays the loan: it must be greater than 0 and must exceed \
         {}, the interest of the first period, periodic rate × b_1 / (1 + periodic rate), \
         computed exactly and rounded towards zero, where b_1 is the first amount owed: \
         principal × (1 + periodic rate) for payments in arrears, the principal for payments \
         in advance; raise `instalment` above {}",
        text(.instalment),
        text(.interest),
        text(never_repaid_floor(*.interest))
    )]
    LoanNeverRepaid {
        /// The instalment given, in currency units.
        instalment: Decimal,
        /// The amount the instalment must exceed, in currency units: the interest of the
        /// first period on the exact condition of the balance recurrence, periodic rate ×
        /// b_1 / (1 + periodic rate), computed exactly and rounded towards zero, so that one
        /// unit of its last digit more repays the loan (SPEC-0009 R36).
        interest: Decimal,
    },

    #[error("principal grace period out of range: {0}")]
    GracePeriodOutOfRange(String),

    #[error("rounding too coarse for the loan: {0}")]
    RoundingTooCoarse(String),

    #[error(
        "`{field}`{} is {}: a rate must be greater than -1 (-100%); rates are decimal \
         fractions, 10% is 0.1{}",
        converted_note(.converted_with),
        text(.rate),
        inflation_fix(.converted_with)
    )]
    DiscountRateOutOfRange {
        /// JSON pointer of the rate as given.
        field: String,
        rate: Decimal,
        /// JSON pointer of the expected inflation the rate was converted with, if it was
        /// (SPEC-0001 R16); `None` for a rate used as given.
        converted_with: Option<Box<str>>,
    },

    /// A nominal rate whose rate per compounding period is −100% or lower, named by its JSON
    /// pointer (issue #174). With one compounding period a year it is `DiscountRateOutOfRange`.
    #[error(
        "`{field}` is {rate}: with {periods_per_year} compounding periods a year, the rate per \
         compounding period ({rate} / {periods_per_year}) must be greater than -1 (-100%), so \
         the rate must be greater than -{periods_per_year}; rates are decimal fractions, 10% is \
         0.1",
        rate = text(.rate)
    )]
    CompoundedRateOutOfRange {
        /// JSON pointer of the rate as given.
        field: String,
        rate: Decimal,
        /// Compounding periods a year, 2 or more.
        periods_per_year: u32,
    },

    /// A rate inside its domain that a decimal cannot carry (SPEC-0015 R2, R4, decision D19):
    /// the base of a compounded rate, or the growth over one year of a rate given to a
    /// conversion, is below the precision of a decimal, or that growth exceeds the decimal
    /// range. The condition of `Overflow` (`FM-E008`, the limits of a decimal), located at the
    /// rate by its JSON pointer and quoting it, so it keeps that code (one condition, one code).
    #[error("{}", rate_limit_message(.field, *.rate, .limit))]
    RateNotRepresentable {
        /// JSON pointer of the rate as given.
        field: String,
        /// The rate as given, a decimal fraction a year.
        rate: Decimal,
        /// Which quantity of the rate a decimal cannot hold.
        limit: RateLimit,
    },

    /// A `guess` of `tvm.irr` or `tvm.xirr` outside the domain of the rate (issue #190): the
    /// rule of the rate, then how to correct the guess.
    #[error(
        "{}; give a `guess` near the expected rate, or leave out `guess` to use the default 0.1",
        guess_rule(*.guess, *.periods_per_year)
    )]
    GuessOutOfRange {
        guess: Decimal,
        /// Compounding periods a year of the rate, 1 for `tvm.irr`.
        periods_per_year: u32,
    },

    #[error(
        "`{growth_field}` ({}) must be lower than the discount rate `{rate_field}`{} \
         ({}): a perpetual growth at or above the rate has no finite value; lower the \
         growth or check the rate{}",
        text(.growth),
        converted_note(.converted_with),
        text(.rate),
        inflation_fix(.converted_with)
    )]
    GrowthNotBelowTerminalRate {
        growth_field: String,
        growth: Decimal,
        /// JSON pointer of the rate as given.
        rate_field: String,
        rate: Decimal,
        /// JSON pointer of the expected inflation the rate was converted with, if it was
        /// (SPEC-0001 R16); `None` for a rate used as given.
        converted_with: Option<Box<str>>,
    },

    /// An input that cannot be read, located by the JSON pointer of the field (issue #174):
    /// a missing or unknown field, a wrong type or an unknown enumeration value.
    #[error("invalid input at `{pointer}`: {detail}")]
    InvalidInputAt {
        /// JSON pointer (RFC 6901) of the field, never empty.
        pointer: String,
        /// What is wrong, the values expected where they are known, and the fix.
        detail: String,
    },

    /// A date that cannot be read, located by the JSON pointer of the field (issue #174).
    #[error("invalid date at `{pointer}`: {detail}")]
    InvalidDateAt {
        /// JSON pointer (RFC 6901) of the date, never empty.
        pointer: String,
        /// What is wrong with the date.
        detail: String,
    },

    #[error("terms of cash flows and discount rates differ: {0}")]
    TermsMismatch(String),

    #[error("count inconsistent with the stages: {0}")]
    CountMismatch(String),

    /// Two sides of a relation of the financial statements differ (SPEC-0005 R7, R10, R12): a
    /// total and its components, a split and its aggregate, an adjustment and what remains in
    /// its source. Each side is named with its JSON pointers; the comparison is exact. Boxed,
    /// so that every `Result` of the engine stays small.
    #[error(
        "statements do not reconcile: {} is {}, while {} is {} (difference {}); {}",
        .0.left_name, .0.left, .0.right_name, .0.right, .0.difference, .0.fix
    )]
    StatementsDoNotReconcile(Box<Reconciliation>),

    /// The input is below the minimum of the method (ADR 0014 G10.1, SPEC-0007 R12): no output
    /// has every input it needs, so the result would be made of nulls only. The message lists
    /// the alternative sets of inputs, any one of which lifts the input above the floor. Boxed,
    /// so that every `Result` of the engine stays small.
    #[error(
        "below the minimum input of `{}`: no output has every input it needs; give at least one \
         of these sets of inputs: {}; {}",
        .0.method,
        .0.sets(),
        .0.ending()
    )]
    BelowMinimumInput(Box<MinimumInput>),

    /// An error with the details of its report (ADR 0014 G5): the field to correct, the
    /// sub-kind, the accepted values and the fix. The code and the message are those of the
    /// error it carries, unchanged; only the report gains fields. Built with
    /// [`FairmarkError::at`] and the other builders, never directly.
    #[error(
        "{}{}{}",
        .0.details.scope.as_deref().unwrap_or_default(),
        .0.error,
        .0.details.note.as_deref().unwrap_or_default()
    )]
    Detailed(Box<Detailed>),

    /// Every input error a validation found (ADR 0014 G5), in the order it checks the input
    /// within the engine and in the canonical order ([`FairmarkError::canonical`]) once it
    /// leaves the engine. The code and the message are those of the first, so a client that
    /// reads only `code` and `message` sees the top level of the report; the report lists all
    /// of them in `errors`. Built only by [`Found`], with two or more errors.
    #[error("{}", .0.first())]
    Several(Box<Several>),

    /// A single code was requested from the code catalogue that it does not hold (SPEC-0014
    /// R16); the argument is not part of an input, so the report has no pointer.
    #[error("unknown catalogue code '{0}'")]
    UnknownCode(String),

    /// A tool call reached the MCP server through a transport that does not deliver the text
    /// of the request, such as the in-memory transport of the MCP SDK (ADR 0022): the
    /// transport is not supported and nothing was computed. Raised by the MCP adapter, never
    /// by a method; the call is not part of an input, so the report has no pointer. The text
    /// says what the transport did not deliver.
    #[error("unsupported MCP transport: {0}")]
    UnsupportedTransport(String),
}

/// An error and the details of its report (`FairmarkError::Detailed`).
#[derive(Debug, Clone, PartialEq)]
pub struct Detailed {
    /// The error, which gives the code and the message.
    pub error: FairmarkError,
    /// What the report adds.
    pub details: Details,
}

/// Two or more input errors found by one validation (`FairmarkError::Several`).
#[derive(Debug, Clone, PartialEq)]
pub struct Several(Vec<FairmarkError>);

impl Several {
    /// The first error found: its code and message are those of the whole.
    pub fn first(&self) -> &FairmarkError {
        &self.0[0]
    }

    /// Every error found: in the order of the validation within the engine, in the canonical
    /// order once it leaves it.
    pub fn errors(&self) -> &[FairmarkError] {
        &self.0
    }
}

/// The canonical order of the entries of an error report (maintainer decision of 2026-11-17, ADR
/// 0014): by `pointer`, the entries without one first, then token by token as RFC 6901 writes them,
/// array indices compared as numbers and before names ([`pointer_cmp`], where `01` is a name); then
/// by code; then by message; then, so that the order is total, by reason, pointers, expected, fix
/// and alternative sets. The order of the keys of the input therefore changes nothing in the report
/// (principle I).
pub(crate) fn entry_cmp(a: &ErrorEntry, b: &ErrorEntry) -> std::cmp::Ordering {
    fn optional(a: Option<&str>, b: Option<&str>) -> std::cmp::Ordering {
        match (a, b) {
            (None, None) => std::cmp::Ordering::Equal,
            (None, Some(_)) => std::cmp::Ordering::Less,
            (Some(_), None) => std::cmp::Ordering::Greater,
            (Some(x), Some(y)) => pointer_cmp(x, y),
        }
    }
    fn pointers(a: &[String], b: &[String]) -> std::cmp::Ordering {
        a.iter()
            .zip(b)
            .map(|(x, y)| pointer_cmp(x, y))
            .find(|o| o.is_ne())
            .unwrap_or_else(|| a.len().cmp(&b.len()))
    }
    let reason = |e: &ErrorEntry| e.reason.map(|r| format!("{r:?}"));
    optional(a.pointer.as_deref(), b.pointer.as_deref())
        .then_with(|| a.code.cmp(b.code))
        .then_with(|| a.message.cmp(&b.message))
        .then_with(|| reason(a).cmp(&reason(b)))
        .then_with(|| pointers(&a.pointers, &b.pointers))
        .then_with(|| a.expected.cmp(&b.expected))
        .then_with(|| a.fix.cmp(&b.fix))
        .then_with(|| a.missing_any_of.cmp(&b.missing_any_of))
}

/// `errors` in the canonical order of a report ([`entry_cmp`]).
fn in_canonical_order(errors: Vec<FairmarkError>) -> Vec<FairmarkError> {
    let mut keyed: Vec<(ErrorEntry, FairmarkError)> =
        errors.into_iter().map(|e| (e.entry(), e)).collect();
    keyed.sort_by(|a, b| entry_cmp(&a.0, &b.0));
    // The order is total over the fields of an entry: equal entries are adjacent, and one is
    // kept (SPEC-0008 R25). Equal entries have equal messages, so equal scopes (the scope is
    // part of the message); the fields the dropped one read are added to those of the one kept,
    // so that a check that skips an error depending on a refused field sees them all.
    keyed.dedup_by(|later, kept| {
        if entry_cmp(&kept.0, &later.0).is_ne() {
            return false;
        }
        let reads = later.1.details().reads;
        let error = std::mem::replace(&mut kept.1, FairmarkError::Internal("merged"));
        kept.1 = error.reads(reads);
        true
    });
    keyed.into_iter().map(|(_, e)| e).collect()
}

/// The sub-kind of an error (ADR 0014 G5): it tells apart the conditions that share a code,
/// above all `FM-E001`, without new codes. Values are added, never renamed or removed; a
/// client accepts a value it does not know.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "FairmarkErrorReason")]
pub enum Reason {
    /// The text is not JSON (a syntax error, a truncated input, trailing characters): there
    /// is no field to name, and the message keeps the line and column.
    Syntax,
    /// A required field, or one required by the other fields given, is absent.
    Missing,
    /// A field the input does not define.
    UnknownField,
    /// A field given twice in the same object.
    Duplicate,
    /// A value of the wrong type: a text where a number is expected, an object where a list
    /// is expected, a date that is not a calendar date.
    Type,
    /// A value outside a closed list of values; `expected` lists them.
    Enum,
    /// Fields that exclude each other are given together, or contradict each other.
    Conflict,
    /// A field is given without the field it needs, or is not used by the choice made.
    Requires,
    /// An amount with the wrong sign for its field.
    Sign,
    /// A text that must say something is empty or blank.
    Blank,
    /// A number outside the domain of its field.
    Range,
    /// A list with the wrong number of entries: empty, too long, or not one entry per period
    /// or year.
    Length,
    /// Two sides of a relation that must agree differ: a total and its parts (`FM-E026`).
    Reconcile,
}

/// What an error report says beyond its code and message (ADR 0014 G5). Every field is
/// optional: a report says what is known about the error, nothing more.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Details {
    /// JSON pointer (RFC 6901) of the field to correct, from the root of the input.
    pub pointer: Option<String>,
    /// JSON pointers of every field of a relation: both sides of a reconciliation, both
    /// fields of a conflict. Empty when the error concerns one field.
    pub pointers: Vec<String>,
    /// The sub-kind of the error.
    pub reason: Option<Reason>,
    /// The accepted values, or a short description of the accepted form.
    pub expected: Vec<String>,
    /// One sentence that resolves the error.
    pub fix: Option<String>,
    /// `FM-E027` only: alternative sets of input pointers, any one of which is enough.
    pub missing_any_of: Vec<Vec<String>>,
    /// Fields the check read that are neither the field to correct nor a side of its
    /// relation (a label or a choice quoted in the message, a field that decides whether the
    /// check applies). Not part of the report: with `pointer` and `pointers`, the complete
    /// list of what the error depends on, by which the reading skips an error that depends on
    /// a refused field (ADR 0014 G5, review round 6).
    pub reads: Vec<String>,
    /// The clause that names the input the message and the fix refer to, put before them when
    /// an analysis reports an error of the method it evaluated (SPEC-0008 R26), for example
    /// `dcf.fcff on base_input with /wacc = 0.07: `. Not a field of the report: it is part of
    /// the message (the fix gains it when it is set).
    pub scope: Option<String>,
    /// What the message says after its own text: the fields of the error that were rounded as
    /// the input was read, each with the text of its warning `FM-W001`
    /// ([`FairmarkError::rounded_on_reading`]). Not a field of the report: it is part of the
    /// message.
    pub note: Option<String>,
}

impl Details {
    /// Every field the error depends on: its pointer, the fields of its relation and the
    /// fields it otherwise read.
    pub fn declared(&self) -> Vec<String> {
        self.pointer
            .iter()
            .chain(&self.pointers)
            .chain(&self.reads)
            .cloned()
            .collect()
    }
}

/// Collects the input errors of a validation pass (ADR 0014 G5): the validation goes on after
/// a refusal, so that the report lists every input error it can find, in the order it checks
/// them. A computation error met during the pass (an overflow, a defect) is kept apart: it is
/// reported, alone, only when the input has no error.
#[derive(Debug, Default)]
pub(crate) struct Found {
    input: Vec<FairmarkError>,
    computation: Option<FairmarkError>,
}

impl Found {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Records the error of a check, if any; returns true when the check passed.
    pub(crate) fn check(&mut self, result: Result<()>) -> bool {
        self.take(result).is_some()
    }

    /// The value of a check that passed, or `None` after recording its error.
    pub(crate) fn take<T>(&mut self, result: Result<T>) -> Option<T> {
        match result {
            Ok(v) => Some(v),
            Err(e) => {
                self.push(e);
                None
            }
        }
    }

    /// Records an error; the errors of a nested validation are kept in their order. An error
    /// equal to one already recorded (same code, message and pointer: one condition met again,
    /// for example a constant growth checked once per period) is recorded once.
    pub(crate) fn push(&mut self, error: FairmarkError) {
        match error {
            FairmarkError::Several(several) => several.0.into_iter().for_each(|e| self.push(e)),
            e if e.is_input_error() => {
                let pointer = e.details().pointer;
                let message = e.to_string();
                if !self.input.iter().any(|x| {
                    x.code() == e.code()
                        && x.details().pointer == pointer
                        && x.to_string() == message
                }) {
                    self.input.push(e);
                }
            }
            e => {
                self.computation.get_or_insert(e);
            }
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.input.is_empty() && self.computation.is_none()
    }

    /// The error of a validation that cannot go on: what was found, never empty when called
    /// after a refusal (an empty collection is a defect, `FM-E012`).
    pub(crate) fn into_error(self) -> FairmarkError {
        match self.finish() {
            Err(e) => e,
            Ok(()) => FairmarkError::Internal("a refused check recorded no error"),
        }
    }

    /// `Ok` when nothing was found; the input errors when there are any (one, or `Several`);
    /// otherwise the computation error, alone.
    pub(crate) fn finish(mut self) -> Result<()> {
        match self.input.len() {
            0 => self.computation.map_or(Ok(()), Err),
            1 => Err(self.input.remove(0)),
            // Canonical when built (code review of #371, S5): the code, the message and the
            // details of the error start from the first entry of its report.
            _ => Err(FairmarkError::Several(Box::new(Several(
                in_canonical_order(self.input),
            )))),
        }
    }
}

/// What an input below the floor lacks (`FM-E027`).
#[derive(Debug, Clone, PartialEq)]
pub struct MinimumInput {
    /// The method id, for example `ratios.liquidity`.
    pub method: &'static str,
    /// Alternative sets of JSON pointers of the input, shortest first; giving every input of
    /// any one set lifts the input above the floor.
    pub missing_any_of: Vec<Vec<String>>,
    /// Whether the input gives more than the method choices (SPEC-0007 R21): the message then
    /// says that the inputs given compute no output, otherwise that the method choices alone
    /// compute nothing.
    pub amounts_given: bool,
}

impl MinimumInput {
    /// The last clause of the message (SPEC-0007 R21).
    fn ending(&self) -> &'static str {
        if self.amounts_given {
            "the inputs given compute no output"
        } else {
            "the method choices alone compute nothing"
        }
    }

    /// "[`/a`, `/b`] or [`/c`]".
    fn sets(&self) -> String {
        self.missing_any_of
            .iter()
            .map(|set| {
                let names: Vec<String> = set.iter().map(|p| format!("`{p}`")).collect();
                format!("[{}]", names.join(", "))
            })
            .collect::<Vec<_>>()
            .join(" or ")
    }
}

/// The amount an instalment must be above to repay a loan (`FM-E021`): the interest of the
/// first period, or zero when that interest is negative (a negative rate).
fn never_repaid_floor(interest: Decimal) -> Decimal {
    interest.max(Decimal::ZERO)
}

/// The two sides of a relation of the financial statements that differ (`FM-E026`).
#[derive(Debug, Clone, PartialEq)]
pub struct Reconciliation {
    /// The first side, with its JSON pointers and the year, for example "total B, fixed
    /// assets (`/years/0/statutory/balance_sheet/fixed_assets`, 2024)".
    pub left_name: String,
    /// The amount of the first side, in the currency units of the statements: its exact value
    /// as canonical decimal text, with every digit, also beyond the range of a decimal.
    pub left: String,
    /// The second side, with the pointers of its components.
    pub right_name: String,
    /// The amount of the second side, in the currency units of the statements, as exact
    /// canonical decimal text.
    pub right: String,
    /// `left − right`, in the currency units of the statements, as exact canonical decimal
    /// text: never 0 when the sides differ.
    pub difference: String,
    /// How to correct the input.
    pub fix: String,
    /// JSON pointers of the fields of both sides, the first side first (the error report's
    /// `pointers`).
    pub pointers: Vec<String>,
}

/// The quantity of a rate inside its domain that a decimal cannot hold
/// (`FairmarkError::RateNotRepresentable`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateLimit {
    /// `1 + rate / m` rounds to 0 while `rate > -m` (SPEC-0015 R2).
    Base {
        /// Compounding periods a year of the rate, 2 or more.
        periods_per_year: u32,
    },
    /// The growth over one year of the rate given to a conversion is 0 as a decimal: rounded
    /// to 0, or too small for the exponential (SPEC-0015 R4, decision D3).
    GrowthBelowPrecision {
        /// Compounding of the rate given.
        from: Compounding,
        /// Compounding of the equivalent rate asked for.
        to: Compounding,
    },
    /// `1 + rate / m` exceeds the decimal range, about 7.9 × 10^28: a rate so large that the
    /// base of its compounding period cannot be held (SPEC-0015 decision D27).
    BaseBeyondRange {
        /// Compounding periods a year of the rate, 1 or more.
        periods_per_year: u32,
    },
    /// The growth over one year of the rate given to a conversion exceeds the decimal range,
    /// about 7.9 × 10^28 (SPEC-0015 decision D19).
    GrowthBeyondRange {
        /// Compounding of the rate given.
        from: Compounding,
        /// The largest rate with `from` compounding whose growth over one year a decimal
        /// holds, computed by the engine (`rates::largest_convertible_rate`).
        largest: Decimal,
    },
}

/// The largest decimal, 2^96 − 1 = 79228162514264337593543950335, as every message writes
/// it: `7.9 × 10^28`. A macro that expands to a literal, so that `concat!` builds the
/// `&'static str` of a message from it: the one source of the wording.
macro_rules! largest_decimal {
    () => {
        "7.9 × 10^28"
    };
}

/// The decimal range as every message states it, "about 7.9 × 10^28": [`largest_decimal`]
/// with "about", a literal for `concat!`.
macro_rules! decimal_range {
    () => {
        concat!("about ", $crate::error::largest_decimal!())
    };
}

pub(crate) use {decimal_range, largest_decimal};

/// The decimal range as every report and reason states it, for `format!`.
pub(crate) const DECIMAL_RANGE: &str = decimal_range!();

/// The message of the `FM-E008` of an amount of a `ratios.*` method beyond the decimal range
/// (SPEC-0007 R18): it names the amount and the range.
macro_rules! amount_beyond {
    ($name:literal) => {
        concat!(
            "the ",
            $name,
            ": it exceeds the decimal range, ",
            $crate::error::decimal_range!()
        )
    };
}

pub(crate) use amount_beyond;

/// The `FM-E008` of an amount beyond the decimal range (SPEC-0007 R18): `message` names it
/// ([`amount_beyond`]), `pointer` is the field to correct and `others` the other inputs of the
/// amount; `expected` and the fix name the range and every field.
pub(crate) fn amount_beyond_range(
    message: &'static str,
    pointer: &str,
    others: &[&str],
) -> FairmarkError {
    range_report(
        message,
        concat!(
            "an amount of at most ",
            decimal_range!(),
            " in absolute value"
        ),
        "the amount",
        pointer,
        others,
    )
}

/// The rate whose growth over one year is the largest decimal, as a formula: the bound of
/// decision D19 in words.
fn bound_of_the_growth(from: Compounding) -> String {
    match from.per_year() {
        Some(1) => format!("{DECIMAL_RANGE} − 1"),
        Some(m) => format!("{m} × (({})^(1/{m}) − 1)", largest_decimal!()),
        None => concat!("its natural logarithm, ln(", largest_decimal!(), ")").to_owned(),
    }
}

/// The growth over one year of a rate with `from` compounding, as a formula of `rate`.
fn growth_over_one_year(from: Compounding) -> String {
    match from.per_year() {
        Some(1) => "1 + rate".to_owned(),
        Some(m) => format!("(1 + rate / {m})^{m}"),
        None => "e^rate".to_owned(),
    }
}

/// The base of a compounding period with `m` periods a year, as a formula of `rate`.
fn base_formula(m: u32) -> String {
    match m {
        1 => "1 + rate".to_owned(),
        m => format!("1 + rate / {m}"),
    }
}

/// The message of `RateNotRepresentable` (plan of SPEC-0015, section A).
fn rate_limit_message(field: &str, rate: Decimal, limit: &RateLimit) -> String {
    let rate = text(rate);
    match *limit {
        RateLimit::Base {
            periods_per_year: m,
        } => format!(
            "`{field}` is {rate}: it is greater than -{m}, as {m} compounding periods a year \
             require, but 1 + rate / {m} is smaller than a decimal can hold (28 decimal places)"
        ),
        RateLimit::BaseBeyondRange {
            periods_per_year: m,
        } => format!(
            "`{field}` is {rate}: the base of its compounding period, {}, exceeds the decimal \
             range ({DECIMAL_RANGE})",
            base_formula(m)
        ),
        RateLimit::GrowthBelowPrecision { from, to } => format!(
            "`{field}` is {rate} with {}: its growth over one year is smaller than a decimal \
             can hold (28 decimal places), so the equivalent rate with {} would reach the bound \
             of its domain only through the finite precision",
            from.label(),
            to.label()
        ),
        RateLimit::GrowthBeyondRange { from, .. } => format!(
            "`{field}` is {rate} with {}: its growth over one year, {}, exceeds the decimal \
             range ({DECIMAL_RANGE}), so no equivalent rate can be computed from it",
            from.label(),
            growth_over_one_year(from)
        ),
    }
}

/// " (converted with `/inflation`)" when the rate was converted with expected inflation.
fn converted_note(converted_with: &Option<Box<str>>) -> String {
    converted_with
        .as_ref()
        .map(|p| format!(" (converted to the terms of the cash flows with `{p}`)"))
        .unwrap_or_default()
}

/// The fix that applies to a converted rate: the expected inflation may be the wrong input.
fn inflation_fix(converted_with: &Option<Box<str>>) -> String {
    converted_with
        .as_ref()
        .map(|p| format!(", or check the expected inflation `{p}`"))
        .unwrap_or_default()
}

/// The rule a guess breaks, worded as the `FM-E003` of any other rate named `/guess`.
fn guess_rule(guess: Decimal, periods_per_year: u32) -> String {
    rate_field("/guess", Some(periods_per_year))(FairmarkError::RateOutOfRange(guess)).to_string()
}

/// Names the rate field in an `FM-E003` raised by a shared helper, which knows only the value
/// (issues #174, #176): the method knows the field and the compounding of the rate.
/// `periods_per_year` is that of the rate's compounding: `None` (continuous) or `Some(1)` gives
/// the rule for a rate per period, more periods the rule per compounding period. Every other
/// error passes unchanged.
pub(crate) fn rate_field(
    field: &str,
    periods_per_year: Option<u32>,
) -> impl Fn(FairmarkError) -> FairmarkError + '_ {
    move |e| match e {
        FairmarkError::RateOutOfRange(rate) => match periods_per_year {
            Some(m) if m > 1 => FairmarkError::CompoundedRateOutOfRange {
                field: field.to_owned(),
                rate,
                periods_per_year: m,
            },
            _ => FairmarkError::DiscountRateOutOfRange {
                field: field.to_owned(),
                rate,
                converted_with: None,
            },
        },
        // The precision limit of a rate inside its domain (SPEC-0015 R2, R4) names the same
        // field.
        FairmarkError::RateNotRepresentable { rate, limit, .. } => {
            FairmarkError::RateNotRepresentable {
                field: field.to_owned(),
                rate,
                limit,
            }
        }
        other => other,
    }
}

/// The `FM-E008` of SPEC-0015 R13: an output beyond the decimal range. `pointer` is the
/// field to correct, `others` the other inputs given that set the size; a field left to its
/// default is not passed (ADR 0014 G5). The condition is the outcome "beyond the range" of
/// the one rounding, so a result is refused for its own size and never for an intermediate.
pub(crate) fn beyond_range(pointer: &str, others: &[&str]) -> FairmarkError {
    range_report(
        concat!(
            "the result: it exceeds the decimal range, ",
            decimal_range!()
        ),
        concat!(
            "a result of at most ",
            decimal_range!(),
            " in absolute value"
        ),
        "the result",
        pointer,
        others,
    )
}

/// The message of an `FM-E008` that names the value beyond the decimal range, a literal:
/// `exceeds!("the annuity factor")` (SPEC-0016 R27, R28).
macro_rules! exceeds {
    ($what:literal) => {
        concat!(
            $what,
            ": it exceeds the decimal range, ",
            $crate::error::decimal_range!()
        )
    };
}

pub(crate) use exceeds;

/// The `FM-E008` of SPEC-0015 R13 for an intermediate value the method names (SPEC-0016 R27,
/// R28): `message` from [`exceeds!`], `quantity` the same value for `expected` and the fix,
/// `pointer` the field to correct and `others` the other inputs given that set the size.
pub(crate) fn named_beyond_range(
    message: &'static str,
    quantity: &str,
    pointer: &str,
    others: &[&str],
) -> FairmarkError {
    range_report(
        message,
        &format!(
            concat!("{} of at most ", decimal_range!(), " in absolute value"),
            quantity
        ),
        quantity,
        pointer,
        others,
    )
}

/// The `FM-E008` of SPEC-0015 decision D27 for `tvm.xirr`: the flows of one time are netted
/// before the rate is solved, and their sum exceeds the decimal range. `pointer` is
/// `/cash_flows`, `others` the day count when given (it decides which dates share a time).
pub(crate) fn net_amount_beyond_range(pointer: &str, others: &[&str]) -> FairmarkError {
    range_report(
        concat!(
            "the sum of the flows of one time: it exceeds the decimal range, ",
            decimal_range!()
        ),
        concat!(
            "flows of one time whose sum is at most ",
            decimal_range!(),
            " in absolute value"
        ),
        "the sum of the flows of one time",
        pointer,
        others,
    )
}

/// The `FM-E008` of SPEC-0015 decision D27 for `tvm.irr` and `tvm.xirr`: the net present
/// value (the XNPV for `tvm.xirr`) at a rate of the search (a trial rate of the bisection, or
/// the rate found, checked) exceeds the decimal range. `pointer` is `/cash_flows`: the flows
/// set both the rate and the size of the value, and the guess moves neither (it only starts
/// Newton's method).
pub(crate) fn npv_beyond_range(pointer: &str, others: &[&str]) -> FairmarkError {
    range_report(
        concat!(
            "the net present value at a rate of the search: it exceeds the decimal range, ",
            decimal_range!()
        ),
        concat!(
            "flows whose net present value at the rates searched is at most ",
            decimal_range!(),
            " in absolute value"
        ),
        "the net present value of the flows",
        pointer,
        others,
    )
}

/// The report shared by R13 and decision D27: `FM-E008` with `reason` `range` at `pointer`,
/// every field in `pointers`, the limit in `expected` and a fix that names the fields.
fn range_report(
    message: &'static str,
    expected: &str,
    quantity: &str,
    pointer: &str,
    others: &[&str],
) -> FairmarkError {
    let fields = range_fields(pointer, others);
    FairmarkError::Overflow(message)
        .at(pointer, Reason::Range)
        .between(fields.iter().copied())
        .expected([expected])
        .fix(format!(
            "change {}: {quantity} must stay within the decimal range",
            quoted(&fields).join(" or ")
        ))
}

/// Gives the bare `FM-E008` of an arithmetic step, which names no field, the report of R13
/// ([`beyond_range`]) at `pointer` with `others` (SPEC-0015 decision D27); every other error,
/// a located `FM-E008` included, is returned unchanged.
pub(crate) fn locate_overflow<'a>(
    pointer: &'a str,
    others: &'a [&'a str],
) -> impl Fn(FairmarkError) -> FairmarkError + 'a {
    move |e| match e {
        FairmarkError::Overflow(_) => beyond_range(pointer, others),
        other => other,
    }
}

/// The `FM-E008` of SPEC-0015 R19 (decision D14): the level instalment of a loan cannot be
/// held because its annuity factor exceeds the decimal range, a periodic rate so close to
/// -100% that each period multiplies the debt by more than a decimal can hold. `rate` is the
/// rate field given (`/rate` in form (a), `/periodic_rate` in form (b)), `others` the fields
/// that set the periodic rate with it (`/compounding` and `/payment_frequency` in form (a))
/// and `/number_of_instalments`, the last of them. `expected` names the quantity the analyst
/// can change (decision D21).
pub(crate) fn instalment_beyond_range(rate: &str, others: &[&str]) -> FairmarkError {
    loan_beyond_range(
        concat!(
            "the annuity factor of the level instalment: at this periodic rate it exceeds the \
             decimal range, ",
            decimal_range!()
        ),
        concat!(
            "a periodic rate whose annuity factor is at most ",
            decimal_range!()
        ),
        "the annuity factor of the instalments",
        rate,
        others,
        1,
    )
}

/// The `FM-E008` of SPEC-0015 decision D26 (a): the present value of the balloon amount of a
/// loan, `B / (1 + i)^n`, exceeds the decimal range, a periodic rate so close to -100% that
/// the balloon is worth more at the start than a decimal can hold. The fields are those of
/// [`instalment_beyond_range`] with `/balloon_amount` last: `others` ends with
/// `/number_of_instalments` and `/balloon_amount`, the two that a smaller value reduces.
pub(crate) fn balloon_beyond_range(rate: &str, others: &[&str]) -> FairmarkError {
    loan_beyond_range(
        concat!(
            "the present value of the balloon amount: at this periodic rate it exceeds the \
             decimal range, ",
            decimal_range!()
        ),
        concat!(
            "a present value of the balloon amount of at most ",
            decimal_range!()
        ),
        "the present value of the balloon amount",
        rate,
        others,
        2,
    )
}

/// The report shared by R19 and decision D26 (a): `FM-E008` at the rate field given, every
/// field in `pointers`, and a fix that asks to raise the periodic rate or to reduce the last
/// `reduce` fields of `others`.
fn loan_beyond_range(
    message: &'static str,
    expected: &str,
    quantity: &str,
    rate: &str,
    others: &[&str],
    reduce: usize,
) -> FairmarkError {
    let fields = range_fields(rate, others);
    let names = quoted(&fields);
    let (rate_names, smaller) = names.split_at(names.len().saturating_sub(reduce));
    FairmarkError::Overflow(message)
        .at(rate, Reason::Range)
        .between(fields.iter().copied())
        .expected([expected])
        .fix(format!(
            "raise the periodic rate (change {}), or reduce {}: at this rate {quantity} \
             exceeds the decimal range",
            rate_names.join(" or "),
            smaller.join(" or ")
        ))
}

/// The field to correct followed by the other fields of a report beyond the range.
fn range_fields<'a>(pointer: &'a str, others: &[&'a str]) -> Vec<&'a str> {
    std::iter::once(pointer)
        .chain(others.iter().copied())
        .collect()
}

/// Each pointer as the fix of a report names it, `` `/rate` ``.
fn quoted(fields: &[&str]) -> Vec<String> {
    fields.iter().map(|f| format!("`{f}`")).collect()
}

/// The `FM-E008` of SPEC-0015 R2: `rate`, inside the domain of `periods_per_year`
/// compounding periods a year, has a base `1 + rate / m` smaller than a decimal can hold.
/// The field is `/rate` until the method names its own ([`rate_field`]); the method adds the
/// field of the compounding to `pointers` when it was given.
pub(crate) fn base_below_precision(rate: Decimal, periods_per_year: u32) -> FairmarkError {
    FairmarkError::RateNotRepresentable {
        field: "/rate".to_owned(),
        rate,
        limit: RateLimit::Base { periods_per_year },
    }
}

/// The `FM-E008` of SPEC-0015 decision D27: `rate`, with `periods_per_year` compounding
/// periods a year, has a base `1 + rate / m` beyond the decimal range. The field is `/rate`
/// until the method names its own ([`rate_field`]).
pub(crate) fn base_beyond_range(rate: Decimal, periods_per_year: u32) -> FairmarkError {
    FairmarkError::RateNotRepresentable {
        field: "/rate".to_owned(),
        rate,
        limit: RateLimit::BaseBeyondRange { periods_per_year },
    }
}

/// The `FM-E008` of SPEC-0015 R4 (decision D3): the growth over one year of `rate`, given
/// with `from` compounding to a conversion to `to`, is 0 as a decimal. The field is `/rate`
/// until the method names its own ([`rate_field`]).
pub(crate) fn growth_below_precision(
    rate: Decimal,
    from: Compounding,
    to: Compounding,
) -> FairmarkError {
    FairmarkError::RateNotRepresentable {
        field: "/rate".to_owned(),
        rate,
        limit: RateLimit::GrowthBelowPrecision { from, to },
    }
}

/// The `FM-E008` of decision D19 of SPEC-0015: the growth over one year of `rate`, given with
/// `from` compounding to a conversion, exceeds the decimal range; `largest` is the largest
/// rate with `from` compounding whose growth a decimal holds. The field is `/rate` until the
/// method names its own ([`rate_field`]).
pub(crate) fn growth_beyond_range(
    rate: Decimal,
    from: Compounding,
    largest: Decimal,
) -> FairmarkError {
    FairmarkError::RateNotRepresentable {
        field: "/rate".to_owned(),
        rate,
        limit: RateLimit::GrowthBeyondRange { from, largest },
    }
}

/// The reason of the `out_of_range` entry of `rates.convert` with the same compounding on
/// both sides (SPEC-0015 decision D22): the rate is returned as given, and its growth over one
/// year exceeds the decimal range; `largest` is the largest rate with `from` compounding whose
/// growth a decimal holds, the number of the report of decision D19.
pub(crate) fn growth_not_computed_reason(
    rate: Decimal,
    from: Compounding,
    largest: Decimal,
) -> String {
    format!(
        "`/rate` is {} with {}: its growth over one year, {}, exceeds the decimal range \
         ({DECIMAL_RANGE}); the rate is returned as given, and the growth is held for a rate of \
         at most {}",
        text(rate),
        from.label(),
        growth_over_one_year(from),
        text(largest)
    )
}

/// The convention line of the same entry (decision D22): which output was left out and why.
pub(crate) fn growth_not_computed_convention(largest: Decimal) -> String {
    format!(
        "annual growth factor not computed: the growth over one year of the rate exceeds the \
         decimal range ({DECIMAL_RANGE}); a rate of at most {} has one",
        text(largest)
    )
}

/// The reason of the `not_computed` entry of the future value of `tvm.annuity` beyond the
/// decimal range (SPEC-0015 R14, decisions D1 and D6): it names the limit and says what is
/// still returned; the inputs to change are in the field of the entry.
pub(crate) fn future_value_not_computed_reason() -> String {
    format!(
        "the value at t = n of the payments exceeds the decimal range ({DECIMAL_RANGE}); the \
         present value and the factor are returned"
    )
}

/// The convention line of the same entry: which output was left out, why, and which inputs
/// bring it into the range (`growth` when it was given).
pub(crate) fn future_value_not_computed_convention(growth_given: bool) -> String {
    format!(
        "future value at t = n not computed: it exceeds the decimal range ({DECIMAL_RANGE}); \
         fewer periods, a lower rate{} or a smaller payment bring it into the range",
        if growth_given { ", a lower growth" } else { "" }
    )
}

/// The reason of the `not_computed` entry of a discount factor beyond the decimal range
/// (SPEC-0015 decisions D26 (b) and D27): the factor of `what` (`period 3`, `the flow of
/// 2035-01-02`, `the terminal value`) divides 1 by a growth below about 1.26 × 10^-29; the
/// present value is computed from the same exact factor and returned.
pub(crate) fn discount_factor_not_computed_reason(what: &str) -> String {
    format!(
        "the discount factor of {what} exceeds the decimal range ({DECIMAL_RANGE}): the \
         cumulative growth it divides 1 by is below about 1.26 × 10^-29; the present value is \
         computed from the exact factor and returned"
    )
}

/// The reason of the `not_computed` entry of a ratio beyond the decimal range (SPEC-0015
/// decision D27): its denominator is so small, against its numerator, that the quotient
/// exceeds it; the other ratios are returned.
pub(crate) fn ratio_not_computed_reason(label: &str) -> String {
    format!(
        "{label} exceeds the decimal range ({DECIMAL_RANGE}): its denominator is too small \
         against its numerator; the other outputs are returned"
    )
}

/// The reason of the `not_computed` entry of a ratio built from other ratios beyond the decimal
/// range (SPEC-0007 R18): a part, or the value built from them, exceeds it.
pub(crate) fn composite_not_computed_reason(label: &str) -> String {
    format!(
        "{label} exceeds the decimal range ({DECIMAL_RANGE}): computed exactly from the ratios it \
         is built from, it is too large; the other outputs are returned"
    )
}

/// The convention line of the same entries: how many ratios were left out and why.
pub(crate) fn ratios_not_computed_convention(count: usize) -> String {
    let ratios = if count == 1 {
        "1 ratio".to_owned()
    } else {
        format!("{count} ratios")
    };
    format!(
        "{ratios} not computed (listed in diagnostics.not_computed): the quotient exceeds the \
         decimal range ({DECIMAL_RANGE}); a larger denominator or a smaller numerator brings it \
         into the range"
    )
}

/// The reason of the `not_computed` entry of an effective annual growth of `series.project`
/// beyond the decimal range (SPEC-0015 decision D27): `(1 + g)^m − 1` of period `period`
/// exceeds it; the value of the period is returned.
pub(crate) fn effective_growth_not_computed_reason(period: u32) -> String {
    format!(
        "the effective annual growth of period {period}, (1 + g)^m − 1, exceeds the decimal \
         range ({DECIMAL_RANGE}); the value of the period is returned"
    )
}

/// The reason of the `not_computed` entry of a change of `statements.reorganise` beyond the
/// decimal range (SPEC-0005 R37 item 2, R38 item 4, decided on 2026-12-21): the amount of the
/// later year − the amount of the earlier year exceeds it; the other outputs are returned.
/// `words` names the amount, for example "equity".
pub(crate) fn change_not_computed_reason(words: &str) -> String {
    format!(
        "the change in {words}, the later amount − the earlier amount, exceeds the decimal range \
         ({DECIMAL_RANGE}); the other outputs are returned"
    )
}

/// The convention line of the same entries: how many were left out and why.
pub(crate) fn effective_growths_not_computed_convention(count: usize) -> String {
    let rates = if count == 1 {
        "1 effective annual growth rate".to_owned()
    } else {
        format!("{count} effective annual growth rates")
    };
    format!(
        "{rates} not computed (listed in diagnostics.not_computed): (1 + g)^m − 1 exceeds the \
         decimal range ({DECIMAL_RANGE}); a lower growth brings it into the range"
    )
}

/// The convention line of the same entries: how many discount factors were left out, why,
/// and which inputs bring them into the range.
pub(crate) fn discount_factors_not_computed_convention(count: usize) -> String {
    let factors = if count == 1 {
        "1 discount factor".to_owned()
    } else {
        format!("{count} discount factors")
    };
    format!(
        "{factors} not computed (listed in diagnostics.not_computed): beyond the decimal range \
         ({DECIMAL_RANGE}), the cumulative growth being below about 1.26 × 10^-29; the present \
         values are computed from the exact factors; higher rates bring the factors into the \
         range"
    )
}

impl FairmarkError {
    /// `FM-E001` with `message`: the one constructor of an input error that the methods state
    /// in their own words (issue #402). Locate it with [`FairmarkError::at`].
    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::InvalidInput(message.into())
    }

    /// Stable machine-readable code, e.g. `FM-E004`.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidInput(_) => "FM-E001",
            Self::EmptyCashFlows | Self::EmptyPeriods(_) => "FM-E002",
            Self::RateOutOfRange(_) => "FM-E003",
            Self::GrowthNotBelowRate { .. } => "FM-E004",
            Self::NoConvergence { .. } => "FM-E005",
            Self::NoSignChange { .. } | Self::NothingToRecover => "FM-E006",
            Self::UnknownMethod(_) => "FM-E007",
            Self::Overflow(_) => "FM-E008",
            Self::InvalidDate(_) => "FM-E009",
            Self::FlowBeforeValuationDate { .. } => "FM-E010",
            Self::MultipleRates(_) => "FM-E011",
            Self::Internal(_) => "FM-E012",
            Self::TargetNotBracketed(_) => "FM-E013",
            Self::GoalSeekNoConvergence { .. } => "FM-E014",
            Self::InvalidPointer { .. } => "FM-E015",
            Self::EvaluationLimit(_) => "FM-E016",
            Self::NestedAnalysis(_) => "FM-E017",
            Self::TerminalValueDomain(_) => "FM-E018",
            Self::MixedBasis(_) => "FM-E019",
            Self::BalloonOutOfRange(_) => "FM-E020",
            Self::LoanNeverRepaid { .. } => "FM-E021",
            Self::GracePeriodOutOfRange(_) => "FM-E022",
            Self::RoundingTooCoarse(_) => "FM-E023",
            // Same meanings as `RateOutOfRange` and `GrowthNotBelowRate`, with the JSON pointer
            // of the field in the message (SPEC-0001 R27).
            Self::DiscountRateOutOfRange { .. } => "FM-E003",
            Self::CompoundedRateOutOfRange { .. } => "FM-E003",
            Self::GuessOutOfRange { .. } => "FM-E003",
            Self::GrowthNotBelowTerminalRate { .. } => "FM-E004",
            // The condition of `Overflow`, the limits of a decimal, at the rate's pointer
            // (SPEC-0015 R2, R4).
            Self::RateNotRepresentable { .. } => "FM-E008",
            // Same meanings as `InvalidInput` and `InvalidDate`, with the JSON pointer of the
            // field that could not be read (issue #174).
            Self::InvalidInputAt { .. } => "FM-E001",
            Self::InvalidDateAt { .. } => "FM-E009",
            Self::TermsMismatch(_) => "FM-E024",
            Self::CountMismatch(_) => "FM-E025",
            Self::StatementsDoNotReconcile(_) => "FM-E026",
            Self::BelowMinimumInput(_) => "FM-E027",
            Self::UnknownCode(_) => "FM-E028",
            Self::UnsupportedTransport(_) => "FM-E029",
            // Carriers: the code of the error carried, of the first error found.
            Self::Detailed(d) => d.error.code(),
            Self::Several(s) => s.first().code(),
        }
    }

    /// True for an error of the input; false for an error of the computation (a solver that
    /// does not converge or cannot isolate a rate, an overflow, a defect), which never sits in
    /// `errors` next to input errors. The size of an analysis request (`FM-E016`) is a
    /// condition of the input, checked before any evaluation.
    pub fn is_input_error(&self) -> bool {
        !matches!(
            self.kind(),
            Self::NoConvergence { .. }
                | Self::Overflow(_)
                | Self::RateNotRepresentable { .. }
                | Self::MultipleRates(_)
                | Self::Internal(_)
                | Self::TargetNotBracketed(_)
                | Self::GoalSeekNoConvergence { .. }
        )
    }

    /// This error with the JSON pointer of the field to correct and the sub-kind; the code and
    /// the message are unchanged (ADR 0014 G5).
    pub(crate) fn at(self, pointer: impl Into<String>, reason: Reason) -> Self {
        self.with(|d| {
            d.pointer = Some(pointer.into());
            d.reason = Some(reason);
        })
    }

    /// This error with the JSON pointer of the field to correct, unless it already has one.
    pub(crate) fn located(self, pointer: impl Into<String>) -> Self {
        if self.details().pointer.is_some() {
            return self;
        }
        let pointer = pointer.into();
        self.with(|d| d.pointer = Some(pointer))
    }

    /// This error with its sub-kind.
    pub(crate) fn because(self, reason: Reason) -> Self {
        self.with(|d| d.reason = Some(reason))
    }

    /// This error with the pointers of every field of the relation it breaks; the first is
    /// also the field to correct when none is set.
    pub(crate) fn between<S: Into<String>>(self, pointers: impl IntoIterator<Item = S>) -> Self {
        let pointers: Vec<String> = pointers.into_iter().map(Into::into).collect();
        self.with(|d| {
            if d.pointer.is_none() {
                d.pointer = pointers.first().cloned();
            }
            d.pointers = pointers;
        })
    }

    /// This error with the accepted values, or a short description of the accepted form.
    pub(crate) fn expected<S: Into<String>>(self, values: impl IntoIterator<Item = S>) -> Self {
        let values: Vec<String> = values.into_iter().map(Into::into).collect();
        self.with(|d| d.expected = values)
    }

    /// This error with the fields its check also read, besides its pointer and pointers (see
    /// [`Details::reads`]).
    /// Every error of `Several` gains them; an error that already declares them all is
    /// returned unchanged.
    pub(crate) fn reads<S: Into<String>>(self, pointers: impl IntoIterator<Item = S>) -> Self {
        let pointers: Vec<String> = pointers.into_iter().map(Into::into).collect();
        self.read_also(&pointers)
    }

    fn read_also(self, pointers: &[String]) -> Self {
        match self {
            Self::Several(several) => Self::Several(Box::new(Several(
                several
                    .0
                    .into_iter()
                    .map(|e| e.read_also(pointers))
                    .collect(),
            ))),
            error => {
                let declared = error.details().declared();
                let new: Vec<String> = pointers
                    .iter()
                    .filter(|p| !declared.contains(p))
                    .cloned()
                    .collect();
                if new.is_empty() {
                    return error;
                }
                error.with(|d| d.reads.extend(new))
            }
        }
    }

    /// This error with its message rewritten by `f` when it is a text the method wrote
    /// (`FM-E001` or `FM-E018`) and `f` gives a new one; the code and the details of the report
    /// are unchanged. Every other error is returned unchanged.
    pub(crate) fn map_message(self, f: &dyn Fn(&str) -> Option<String>) -> Self {
        match self {
            Self::Detailed(mut d) => {
                d.error = d.error.map_message(f);
                Self::Detailed(d)
            }
            Self::InvalidInput(m) => Self::InvalidInput(f(&m).unwrap_or(m)),
            Self::TerminalValueDomain(m) => Self::TerminalValueDomain(f(&m).unwrap_or(m)),
            other => other,
        }
    }

    /// This error with the sentence that resolves it.
    pub(crate) fn fix(self, fix: impl Into<String>) -> Self {
        let fix = fix.into();
        self.with(|d| d.fix = Some(fix))
    }

    /// Applies `f` to the details of this error, which becomes `Detailed` if it was not.
    /// This error, and every error of `Several`, without the fields in `defaulted` among the
    /// fields it names: a field left to its default is read, never named (ADR 0014 G5, final
    /// review of #279). When the field to correct is one of them, the first field named that
    /// was given takes its place.
    pub(crate) fn without_defaulted(self, defaulted: &[String]) -> Self {
        if defaulted.is_empty() {
            return self;
        }
        if let Self::Several(several) = self {
            return Self::Several(Box::new(Several(
                several
                    .0
                    .into_iter()
                    .map(|e| e.without_defaulted(defaulted))
                    .collect(),
            )));
        }
        let details = self.details();
        let named = details.pointer.iter().chain(&details.pointers);
        if !named.into_iter().any(|p| defaulted.contains(p)) {
            return self;
        }
        self.with(|d| {
            let dropped: Vec<String> = d
                .pointer
                .iter()
                .chain(&d.pointers)
                .filter(|p| defaulted.contains(p))
                .cloned()
                .collect();
            d.pointers.retain(|p| !defaulted.contains(p));
            if d.pointer.as_ref().is_some_and(|p| defaulted.contains(p)) {
                d.pointer = d.pointers.first().cloned();
            }
            if d.pointers.len() == 1 {
                d.pointers.clear();
            }
            for p in dropped {
                if !d.reads.contains(&p) {
                    d.reads.push(p);
                }
            }
        })
    }

    /// The error with every text that names a field, its report and its message, rewritten by
    /// `rename`: `statements.reorganise` names a node given as one decimal by the node's own
    /// pointer, never by the pointer of its total (SPEC-0014 R24).
    pub(crate) fn rename_pointers(self, rename: &dyn Fn(&str) -> String) -> Self {
        let all = |v: Vec<String>| v.iter().map(|p| rename(p)).collect::<Vec<_>>();
        match self {
            Self::Several(several) => Self::Several(Box::new(Several(
                several
                    .0
                    .into_iter()
                    .map(|e| e.rename_pointers(rename))
                    .collect(),
            ))),
            Self::Detailed(d) => {
                let Detailed { error, details } = *d;
                Self::Detailed(Box::new(Detailed {
                    error: error.rename_pointers(rename),
                    details: Details {
                        pointer: details.pointer.as_deref().map(rename),
                        pointers: all(details.pointers),
                        reason: details.reason,
                        expected: details.expected,
                        fix: details.fix.as_deref().map(rename),
                        missing_any_of: details.missing_any_of.into_iter().map(all).collect(),
                        reads: all(details.reads),
                        scope: details.scope,
                        note: details.note.as_deref().map(rename),
                    },
                }))
            }
            Self::InvalidInput(message) => Self::InvalidInput(rename(&message)),
            Self::StatementsDoNotReconcile(r) => {
                let r = *r;
                Self::StatementsDoNotReconcile(Box::new(Reconciliation {
                    left_name: rename(&r.left_name),
                    right_name: rename(&r.right_name),
                    fix: rename(&r.fix),
                    pointers: all(r.pointers),
                    ..r
                }))
            }
            other => other,
        }
    }

    fn with(self, f: impl FnOnce(&mut Details)) -> Self {
        match self {
            Self::Detailed(mut d) => {
                f(&mut d.details);
                Self::Detailed(d)
            }
            // Several errors have no details of their own: the details go to the first, whose
            // code and message are those of the whole.
            Self::Several(mut several) => {
                let first = std::mem::replace(&mut several.0[0], Self::Internal("moved"));
                several.0[0] = first.with(f);
                Self::Several(several)
            }
            error => {
                let mut details = error.details();
                f(&mut details);
                Self::Detailed(Box::new(Detailed { error, details }))
            }
        }
    }

    /// The `expected` of this condition written in words, for a condition whose `expected` quotes
    /// a field by its pointer; `None` for every other condition. An analysis reports it in place
    /// of the quoted pointer, which does not resolve in its request (SPEC-0008 R26, maintainer
    /// decision of 2026-12-23): a direct call keeps the pointer, which resolves there.
    fn expected_in_words(&self) -> Option<Vec<String>> {
        match self.kind() {
            Self::GrowthNotBelowTerminalRate { .. } => Some(vec![GROWTH_BELOW_RATE.to_owned()]),
            _ => None,
        }
    }

    /// This error, and every error of `Several`, with its `expected` in words where the condition
    /// quotes a field by its pointer ([`FairmarkError::expected_in_words`]): the `expected` of an
    /// error of the method an analysis evaluates (SPEC-0008 R26).
    pub(crate) fn with_expected_in_words(self) -> Self {
        match self {
            Self::Several(several) => Self::Several(Box::new(Several(
                several
                    .0
                    .into_iter()
                    .map(Self::with_expected_in_words)
                    .collect(),
            ))),
            error => match error.expected_in_words() {
                Some(words) => error.with(|d| d.expected = words),
                None => error,
            },
        }
    }

    /// This error, and every error of `Several`, saying which of the fields its report names
    /// (`pointer` and `pointers`) were rounded as the input was read: after its message, for
    /// each such field in the order of `rounded`, `; warning FM-W001: ` and the text of the
    /// warning a result would carry (`rounded`: pointer and text). A refusal then never shows
    /// an amount the caller did not give without saying so (numerical audit of pull request
    /// #570, S3). An error that names no field at all (an overflow with no location, for
    /// example) says it of every field of `rounded`: any of them may have led to it. An error
    /// that names fields, none of them rounded, is returned unchanged.
    pub(crate) fn rounded_on_reading(self, rounded: &[(String, String)]) -> Self {
        match self {
            Self::Several(several) => Self::Several(Box::new(Several(
                several
                    .0
                    .into_iter()
                    .map(|e| e.rounded_on_reading(rounded))
                    .collect(),
            ))),
            error => {
                let details = error.details();
                let unlocated = details.pointer.is_none() && details.pointers.is_empty();
                let note: String = rounded
                    .iter()
                    .filter(|(pointer, _)| {
                        unlocated
                            || details.pointer.as_ref() == Some(pointer)
                            || details.pointers.contains(pointer)
                    })
                    .map(|(_, text)| format!("; warning FM-W001: {text}"))
                    .collect();
                if note.is_empty() {
                    return error;
                }
                error.with(|d| d.note = Some(note))
            }
        }
    }

    /// This error, and every error of `Several`, with `clause` before its message and before
    /// its fix when it has one (SPEC-0008 R26): the clause names the input the text refers to.
    /// The code, the pointers, the reason and `expected` are unchanged; a fix that is `None`
    /// stays `None`.
    pub(crate) fn scoped(self, clause: &str) -> Self {
        match self {
            Self::Several(several) => Self::Several(Box::new(Several(
                several.0.into_iter().map(|e| e.scoped(clause)).collect(),
            ))),
            error => error.with(|d| {
                d.scope = Some(format!("{clause}{}", d.scope.take().unwrap_or_default()));
                d.fix = d.fix.take().map(|fix| format!("{clause}{fix}"));
            }),
        }
    }

    /// This error with every pointer of its report (pointer, pointers, alternative sets, and
    /// those of every error it carries) rewritten by `f`; its message is unchanged. An analysis
    /// locates an error of the method it evaluated with it (SPEC-0008 R24), so that every
    /// pointer of a report starts at the root of the input the client sent.
    pub(crate) fn map_pointers(self, f: &dyn Fn(&str) -> String) -> Self {
        match self {
            Self::Several(several) => Self::Several(Box::new(Several(
                several.0.into_iter().map(|e| e.map_pointers(f)).collect(),
            ))),
            error => {
                let d = error.details();
                if d.pointer.is_none()
                    && d.pointers.is_empty()
                    && d.missing_any_of.is_empty()
                    && d.reads.is_empty()
                {
                    return error;
                }
                let at = |p: &mut String| *p = f(p);
                error.with(|d| {
                    d.pointer.iter_mut().for_each(at);
                    d.pointers.iter_mut().for_each(at);
                    d.missing_any_of.iter_mut().flatten().for_each(at);
                    d.reads.iter_mut().for_each(at);
                })
            }
        }
    }

    /// This error with the errors of `Several` in the canonical order of a report (see
    /// [`entry_cmp`]), two entries of equal report merged into one (SPEC-0008 R25). `Found`
    /// builds `Several` in that order; this keeps it for an error re-located or merged
    /// afterwards, where an error leaves the engine (the registry's `run`, the validation of an
    /// inner input, an error an analysis records), after every builder: sorting and merging
    /// change no entry, only their order and their number. One entry left is that error alone.
    pub(crate) fn canonical(self) -> Self {
        match self {
            Self::Several(several) => {
                let mut errors = in_canonical_order(several.0);
                if errors.len() == 1 {
                    errors.remove(0)
                } else {
                    Self::Several(Box::new(Several(errors)))
                }
            }
            other => other,
        }
    }

    /// Every error this one carries: the errors of `Several`, or the error itself.
    pub(crate) fn into_errors(self) -> Vec<Self> {
        match self {
            Self::Several(s) => s.0,
            other => vec![other],
        }
    }

    /// The variant that gives the code and the message: the error carried by `Detailed`, the
    /// first of `Several`, the error itself otherwise. For a caller that matches a condition.
    pub fn kind(&self) -> &Self {
        match self {
            Self::Detailed(d) => d.error.kind(),
            Self::Several(s) => s.first().kind(),
            other => other,
        }
    }

    /// This error without the details set by the builders: the variant that gives its code
    /// and message, for a caller that rewrites the message and locates it again.
    pub(crate) fn plain(self) -> Self {
        match self {
            Self::Detailed(d) => d.error,
            other => other,
        }
    }

    /// The details of the report: those set by the builders, or those the variant carries.
    pub fn details(&self) -> Details {
        let range = Reason::Range;
        match self {
            Self::Detailed(d) => d.details.clone(),
            Self::Several(s) => s.first().details(),
            Self::RateOutOfRange(_) => Details {
                reason: Some(range),
                expected: vec!["a rate greater than -1 (-100%)".to_owned()],
                ..Details::default()
            },
            Self::DiscountRateOutOfRange {
                field,
                converted_with,
                ..
            } => Details {
                pointer: Some(field.clone()),
                pointers: converted_with
                    .as_ref()
                    .map(|c| vec![field.clone(), c.to_string()])
                    .unwrap_or_default(),
                reason: Some(range),
                expected: vec!["a rate greater than -1 (-100%)".to_owned()],
                fix: Some(match converted_with {
                    Some(c) => format!(
                        "give `{field}` as a decimal fraction greater than -1, or check the \
                         expected inflation `{c}`"
                    ),
                    None => format!("give `{field}` as a decimal fraction greater than -1"),
                }),
                ..Details::default()
            },
            Self::CompoundedRateOutOfRange {
                field,
                periods_per_year,
                ..
            } => Details {
                pointer: Some(field.clone()),
                reason: Some(range),
                expected: vec![format!("a rate greater than -{periods_per_year}")],
                fix: Some(format!(
                    "give `{field}` as a decimal fraction greater than -{periods_per_year}"
                )),
                ..Details::default()
            },
            Self::RateNotRepresentable { field, limit, .. } => Details {
                pointer: Some(field.clone()),
                reason: Some(range),
                expected: vec![match *limit {
                    RateLimit::Base {
                        periods_per_year: m,
                    } => {
                        format!("a rate whose base 1 + rate / {m} is at least 10^-28")
                    }
                    RateLimit::BaseBeyondRange {
                        periods_per_year: m,
                    } => format!(
                        "a rate whose base {} is at most {DECIMAL_RANGE}",
                        base_formula(m)
                    ),
                    RateLimit::GrowthBelowPrecision { .. } => {
                        "a rate whose growth over one year is at least 10^-28".to_owned()
                    }
                    RateLimit::GrowthBeyondRange { largest, .. } => format!(
                        "a rate of at most {}, whose growth over one year is at most \
                         {DECIMAL_RANGE}",
                        text(largest)
                    ),
                }],
                fix: Some(match *limit {
                    RateLimit::Base {
                        periods_per_year: m,
                    } => format!(
                        "raise the rate `{field}` to at least -{m} + {m} × 10^-28, where \
                         1 + rate / {m} is 10^-28, the smallest positive decimal"
                    ),
                    RateLimit::BaseBeyondRange {
                        periods_per_year: m,
                    } => format!(
                        "lower the rate `{field}`: the base {} must be at most {DECIMAL_RANGE}, \
                         the largest decimal; check that the rate is a decimal fraction (0.05 \
                         for 5%)",
                        base_formula(m)
                    ),
                    RateLimit::GrowthBelowPrecision { from, to } => format!(
                        "raise the rate `{field}` until its growth over one year, {}, is at \
                         least 10^-28: for this rate no equivalent rate with {} can be \
                         represented",
                        growth_over_one_year(from),
                        to.label()
                    ),
                    RateLimit::GrowthBeyondRange { from, largest } => format!(
                        "lower the rate `{field}` to at most {}: its growth over one year, {}, \
                         must be at most {DECIMAL_RANGE}, the largest decimal, so the rate at \
                         most {}",
                        text(largest),
                        growth_over_one_year(from),
                        bound_of_the_growth(from)
                    ),
                }),
                ..Details::default()
            },
            Self::GuessOutOfRange {
                periods_per_year, ..
            } => Details {
                pointer: Some("/guess".to_owned()),
                reason: Some(range),
                expected: vec![format!("a rate greater than -{periods_per_year}")],
                fix: Some("give a `guess` near the expected rate, or leave out `guess`".to_owned()),
                ..Details::default()
            },
            Self::GrowthNotBelowRate { .. } => Details {
                reason: Some(range),
                expected: vec![GROWTH_BELOW_RATE.to_owned()],
                ..Details::default()
            },
            Self::GrowthNotBelowTerminalRate {
                growth_field,
                rate_field,
                converted_with,
                ..
            } => {
                let mut pointers = vec![growth_field.clone(), rate_field.clone()];
                pointers.extend(converted_with.as_ref().map(|c| c.to_string()));
                Details {
                    pointer: Some(growth_field.clone()),
                    pointers,
                    reason: Some(range),
                    // The rate by its pointer, which resolves in a direct request; inside an
                    // analysis it is written in words (`expected_in_words`).
                    expected: vec![format!("a growth lower than `{rate_field}`")],
                    fix: Some(format!(
                        "lower `{growth_field}` below the discount rate, or check `{rate_field}`"
                    )),
                    ..Details::default()
                }
            }
            Self::UnknownCode(_) => Details {
                reason: Some(Reason::Enum),
                expected: crate::codes::CATALOGUE
                    .iter()
                    .map(|e| e.code.to_owned())
                    .collect(),
                // The fix of the catalogue entry, written once (SPEC-0014 R9).
                fix: Some(crate::codes::fix_of("FM-E028").to_owned()),
                ..Details::default()
            },
            Self::UnsupportedTransport(_) => Details {
                // The fix of the catalogue entry names the supported routes (stdio, Streamable
                // HTTP, the Python SDK), written once.
                fix: Some(crate::codes::fix_of("FM-E029").to_owned()),
                ..Details::default()
            },
            Self::UnknownMethod(_) => Details {
                reason: Some(Reason::Enum),
                expected: crate::registry::METHODS
                    .iter()
                    .map(|m| m.id.to_owned())
                    .collect(),
                ..Details::default()
            },
            Self::EmptyPeriods(_) => Details {
                reason: Some(Reason::Length),
                ..Details::default()
            },
            Self::EmptyCashFlows => Details {
                pointer: Some("/cash_flows".to_owned()),
                reason: Some(Reason::Length),
                fix: Some("give at least one cash flow".to_owned()),
                ..Details::default()
            },
            Self::NoSignChange { .. } => Details {
                pointer: Some("/cash_flows".to_owned()),
                reason: Some(Reason::Sign),
                fix: Some("give at least one positive and one negative cash flow".to_owned()),
                ..Details::default()
            },
            Self::NothingToRecover => Details {
                pointer: Some("/cash_flows".to_owned()),
                reason: Some(Reason::Sign),
                fix: Some(
                    "give the investment as a negative amount, before the returns it earns"
                        .to_owned(),
                ),
                ..Details::default()
            },
            Self::InvalidInputAt { pointer, .. } => Details {
                pointer: Some(pointer.clone()),
                ..Details::default()
            },
            Self::InvalidDateAt { pointer, .. } => Details {
                pointer: Some(pointer.clone()),
                reason: Some(Reason::Type),
                expected: vec!["an ISO 8601 calendar date, YYYY-MM-DD".to_owned()],
                ..Details::default()
            },
            Self::InvalidDate(_) => Details {
                reason: Some(Reason::Type),
                expected: vec!["an ISO 8601 calendar date, YYYY-MM-DD".to_owned()],
                ..Details::default()
            },
            Self::StatementsDoNotReconcile(r) => Details {
                pointer: r.pointers.first().cloned(),
                pointers: r.pointers.clone(),
                reason: Some(Reason::Reconcile),
                fix: Some(r.fix.clone()),
                ..Details::default()
            },
            Self::BelowMinimumInput(m) => Details {
                missing_any_of: m.missing_any_of.clone(),
                reason: Some(Reason::Missing),
                fix: Some(
                    "give every input of at least one of the sets in `missing_any_of`".to_owned(),
                ),
                ..Details::default()
            },
            Self::LoanNeverRepaid { interest, .. } => Details {
                pointer: Some("/instalment".to_owned()),
                reason: Some(range),
                fix: Some(format!(
                    "raise `instalment` above {}, the interest of the first period",
                    text(never_repaid_floor(*interest))
                )),
                ..Details::default()
            },
            // The rounding chosen is too coarse for the loan: an input condition, found while the
            // schedule is computed (FM-E023).
            Self::RoundingTooCoarse(_) => Details {
                pointer: Some("/rounding/decimal_places".to_owned()),
                reason: Some(range),
                fix: Some("round to more decimal places".to_owned()),
                ..Details::default()
            },
            Self::TerminalValueDomain(_)
            | Self::BalloonOutOfRange(_)
            | Self::GracePeriodOutOfRange(_) => Details {
                reason: Some(range),
                ..Details::default()
            },
            Self::MixedBasis(_) | Self::TermsMismatch(_) => Details {
                reason: Some(Reason::Conflict),
                ..Details::default()
            },
            Self::CountMismatch(_) => Details {
                reason: Some(Reason::Length),
                ..Details::default()
            },
            _ => Details::default(),
        }
    }

    /// The report of this error alone, without `errors`.
    fn entry(&self) -> ErrorEntry {
        ErrorEntry::new(self.code(), self.to_string(), self.details())
    }

    /// JSON-friendly representation used by every adapter (CLI, Python, MCP): every error found in
    /// `errors`, in the canonical order of [`entry_cmp`] (maintainer decision of 2026-11-17, ADR
    /// 0014), and the first of them at the top level (ADR 0014 G5).
    pub fn to_report(&self) -> ErrorReport {
        let mut errors: Vec<ErrorEntry> = match self {
            Self::Several(s) => s.errors().iter().map(Self::entry).collect(),
            other => vec![other.entry()],
        };
        errors.sort_by(entry_cmp);
        ErrorReport {
            first: errors[0].clone(),
            errors,
        }
    }

    /// The top-level entry of the report, without `expected`, `fix` and `missing_any_of`: the
    /// error recorded in a cell of an analysis table or in a scenario, whose shape is part of
    /// the output of the analysis methods (SPEC-0008 R27).
    pub fn to_compact_report(&self) -> CompactErrorReport {
        let ErrorEntry {
            code,
            message,
            pointer,
            pointers,
            reason,
            ..
        } = self.to_report().first;
        CompactErrorReport {
            code,
            message,
            pointer,
            pointers,
            reason,
        }
    }
}

/// One error of a report (ADR 0014 G5): the stable code, the message in English, and what a
/// client needs to correct the input without reading the message.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(rename = "FairmarkErrorEntry")]
pub struct ErrorEntry {
    /// Stable error code, for example `FM-E004` (see the errors reference).
    #[schemars(schema_with = "crate::codes::error_code_schema")]
    pub code: &'static str,
    /// What is wrong and, where known, how to fix it.
    pub message: String,
    /// JSON pointer (RFC 6901) of the field to correct, always from the root of the input the
    /// client sent: an error of the method evaluated by an analysis is at the field of the
    /// analysis that gave the value refused (a bracket end, an axis value, an override, a low or
    /// high value), otherwise under `/base_input`, while its message keeps the pointer within
    /// `base_input` after a clause that names that input. `null` only for a text that is
    /// not JSON (`reason` `syntax`) and for an error raised during the computation that no
    /// single field causes (and for `FM-E027`, which names its inputs in `missing_any_of`).
    pub pointer: Option<String>,
    /// JSON pointers of every field of a relation (both sides of an `FM-E026`
    /// reconciliation, both fields of a conflict); empty when the error concerns one field.
    pub pointers: Vec<String>,
    /// The sub-kind of the error, which tells apart the conditions that share a code; `null`
    /// when the code has one meaning only.
    pub reason: Option<Reason>,
    /// What the field accepts. With `reason` `enum` or `unknown_field`, the literal values
    /// (the values of the enumeration, the fields of the object); with any other reason, short
    /// descriptions of the accepted form, for example "an amount greater than 0". Empty when
    /// not known.
    pub expected: Vec<String>,
    /// One sentence that resolves the error; `null` when the message is the only guidance.
    /// Its wording may change between releases; `code`, `pointer` and `reason` do not.
    pub fix: Option<String>,
    /// `FM-E027` only: alternative sets of input pointers, any one of which lifts the input
    /// above the minimum of the method. Omitted for every other code.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub missing_any_of: Vec<Vec<String>>,
}

/// The report of an error (ADR 0014 G5): the first error found, and every error found.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(rename = "FairmarkErrorReport")]
pub struct ErrorReport {
    /// The first entry of `errors`; its code and message are those of the whole report.
    #[serde(flatten)]
    pub first: ErrorEntry,
    /// Every error found, at least one, the first equal to the top level: the validation of
    /// the input reports all the errors it finds, in a canonical order (by pointer, the entries
    /// without one first and array indices compared as numbers, then by code, then by
    /// message), which the order of the keys of the input does not change; an error raised
    /// during the computation stops it and is the only entry.
    #[schemars(length(min = 1))]
    pub errors: Vec<ErrorEntry>,
}

impl ErrorEntry {
    /// The entry of an error: its code, its message and what its details say. The one place
    /// that fills the fields of an entry, for the engine's errors and for an adapter's own.
    fn new(code: &'static str, message: String, details: Details) -> Self {
        let Details {
            pointer,
            pointers,
            reason,
            expected,
            fix,
            missing_any_of,
            reads: _,
            scope: _,
            note: _,
        } = details;
        Self {
            code,
            message,
            pointer,
            pointers,
            reason,
            expected,
            fix,
            missing_any_of,
        }
    }
}

impl ErrorReport {
    /// The report of an error an adapter raises itself, before or after the engine runs (a
    /// file the CLI cannot read, a saved result that is not JSON): one entry, in the shape of
    /// every report of the engine (ADR 0014 G5), so that a client reads one shape and a new
    /// field of the report is added here only (issue #405). `code` is an error code of the
    /// catalogue; `details.reads` is not part of a report and is ignored.
    pub fn adapter(code: &'static str, message: String, details: Details) -> Self {
        debug_assert!(
            crate::codes::CATALOGUE
                .iter()
                .any(|c| c.code == code && c.kind == crate::codes::CodeKind::Error),
            "{code} is not an error code of the catalogue"
        );
        let entry = ErrorEntry::new(code, message, details);
        Self {
            first: entry.clone(),
            errors: vec![entry],
        }
    }
}

/// What an adapter returns when a method fails: `{"error": <report>}`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(rename = "FairmarkErrorResponse")]
pub struct ErrorResponse {
    /// The report of the error.
    pub error: ErrorReport,
}

// The error recorded in a cell of an analysis table. Its schema keeps the name `ErrorReport`,
// under which it was published in the output snapshots of the analysis methods before the
// structured report existed; the full report is named `FairmarkErrorReport` in schemas, so the
// two never collide. Renaming it, or changing its doc comment (the schema description), would
// change those snapshots: hence a plain comment here.
/// The report of an error: its stable code and a message in English.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(rename = "ErrorReport")]
pub struct CompactErrorReport {
    /// Stable error code, for example `FM-E004` (see the errors reference).
    #[schemars(schema_with = "crate::codes::error_code_schema")]
    pub code: &'static str,
    /// What is wrong and, where known, how to fix it.
    pub message: String,
    /// JSON pointer (RFC 6901) of the field to correct, from the root of the analysis input:
    /// the axis value or the override that gave the value refused, otherwise a field under
    /// `/base_input` (SPEC-0008 R24). `null` when the error names no field, for example deltas
    /// beyond the decimal range.
    pub pointer: Option<String>,
    /// JSON pointers of every field of a relation, located as `pointer` (for a growth not
    /// below the rate: the growth, then the rate); empty when the error concerns one field.
    pub pointers: Vec<String>,
    /// The sub-kind of the error, which tells apart the conditions that share a code; `null`
    /// when the code has one meaning only.
    pub reason: Option<Reason>,
}

/// A refusal raised by one of the engine's own readers as a `serde` custom error. `serde`
/// carries only text, so the reader recognises the refusal by its fixed text, which the producer
/// writes through [`CustomRefusal::text`] and the reader finds within the message, and reports its sub-kind and fix. A new
/// custom refusal gets a variant here, never a text matched elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CustomRefusal {
    /// A non-recurring adjustment of D18 or D19, which are fixed in the investing result
    /// (SPEC-0005 R17); the producer writes the aggregate before the text.
    FixedAggregate,
    /// A technique of `tv.compare` that is not an object with exactly one key; the producer
    /// adds what it got.
    TechniqueKeys,
    /// A key repeated in an object that its type reads itself (a technique of `tv.compare`);
    /// the producer writes the key after the text.
    DuplicateKey,
}

impl CustomRefusal {
    /// Every refusal, for the registry's lookup.
    pub(crate) const ALL: [Self; 3] = [
        Self::FixedAggregate,
        Self::TechniqueKeys,
        Self::DuplicateKey,
    ];

    /// The fixed text of the refusal, written by its producer.
    pub(crate) const fn text(self) -> &'static str {
        match self {
            Self::FixedAggregate => {
                "cannot be moved by an adjustment: D18 and D19 are fixed in the investing result \
                 (SPEC-0005 R17, Decision 17); remove the adjustment, or name the aggregate of \
                 Appendix A.2 the non-recurring part belongs to"
            }
            Self::TechniqueKeys => {
                "each technique is an object with exactly one key, the method id, for example \
                 {\"tv.gordon\": {...}}"
            }
            Self::DuplicateKey => "duplicate key",
        }
    }

    /// The accepted values the refusal lists, when they are a closed list of its own (the
    /// values of a field are otherwise read from the schema).
    pub(crate) fn expected(self) -> Vec<String> {
        match self {
            Self::TechniqueKeys => crate::tv::compare::TECHNIQUE_IDS
                .iter()
                .map(|id| (*id).to_owned())
                .collect(),
            _ => Vec::new(),
        }
    }

    pub(crate) const fn reason(self) -> Reason {
        match self {
            Self::FixedAggregate => Reason::Enum,
            Self::TechniqueKeys => Reason::Length,
            Self::DuplicateKey => Reason::Duplicate,
        }
    }

    pub(crate) const fn fix(self) -> &'static str {
        match self {
            Self::FixedAggregate => {
                "remove the adjustment, or name the aggregate the non-recurring part belongs to"
            }
            Self::TechniqueKeys => {
                "give each technique as an object with one key, the method id, and add one entry \
                 per technique"
            }
            Self::DuplicateKey => "keep one",
        }
    }
}

pub type Result<T> = std::result::Result<T, FairmarkError>;

/// The `expected` of a growth that must stay below the discount rate, in words.
const GROWTH_BELOW_RATE: &str = "a growth lower than the discount rate";

#[cfg(test)]
pub(crate) mod samples {
    //! One value of every variant of [`FairmarkError`], for the tests that must cover them all
    //! (the class of each variant, the code catalogue of `codes.rs`).

    use super::*;

    /// Declares, for each variant, its pattern and one value of it. The patterns form a `match`
    /// without a wildcard, so a new variant does not compile until it has a value here; each
    /// value is checked against its own pattern.
    macro_rules! every_variant {
        ($($pattern:pat => $sample:expr,)+) => {
            /// One value of every variant, carriers included, in the order of the enum.
            pub(crate) fn every_variant() -> Vec<FairmarkError> {
                fn exhaustive(e: &FairmarkError) {
                    match e {
                        $($pattern => {})+
                    }
                }
                let samples = vec![$($sample),+];
                let mut each = samples.iter();
                $(
                    let sample = each.next();
                    assert!(
                        matches!(sample, Some($pattern)),
                        "{sample:?} is not {}",
                        stringify!($pattern)
                    );
                )+
                samples.iter().for_each(exhaustive);
                samples
            }
        };
    }

    every_variant! {
        FairmarkError::InvalidInput(_) => FairmarkError::InvalidInput(text()),
        FairmarkError::EmptyCashFlows => FairmarkError::EmptyCashFlows,
        FairmarkError::EmptyPeriods(_) => FairmarkError::EmptyPeriods("x"),
        FairmarkError::RateOutOfRange(_) => FairmarkError::RateOutOfRange(Decimal::ONE),
        FairmarkError::GrowthNotBelowRate { .. } => FairmarkError::GrowthNotBelowRate {
            growth: Decimal::ONE,
            rate: Decimal::ONE,
        },
        FairmarkError::NoConvergence { .. } => FairmarkError::NoConvergence {
            solver: "IRR",
            iterations: 1,
            cause: None,
        },
        FairmarkError::NoSignChange { .. } => FairmarkError::NoSignChange { netted: false },
        FairmarkError::NothingToRecover => FairmarkError::NothingToRecover,
        FairmarkError::UnknownMethod(_) => FairmarkError::UnknownMethod(text()),
        FairmarkError::Overflow(_) => FairmarkError::Overflow("x"),
        FairmarkError::InvalidDate(_) => FairmarkError::InvalidDate(text()),
        FairmarkError::FlowBeforeValuationDate { .. } => FairmarkError::FlowBeforeValuationDate {
            date: text(),
            valuation_date: text(),
        },
        FairmarkError::MultipleRates(_) => FairmarkError::MultipleRates(text()),
        FairmarkError::Internal(_) => FairmarkError::Internal("x"),
        FairmarkError::TargetNotBracketed(_) => FairmarkError::TargetNotBracketed(text()),
        FairmarkError::GoalSeekNoConvergence { .. } => FairmarkError::GoalSeekNoConvergence {
            iterations: 1,
            detail: text(),
        },
        FairmarkError::InvalidPointer { .. } => FairmarkError::InvalidPointer {
            pointer: text(),
            reason: text(),
        },
        FairmarkError::EvaluationLimit(_) => FairmarkError::EvaluationLimit(text()),
        FairmarkError::NestedAnalysis(_) => FairmarkError::NestedAnalysis(text()),
        FairmarkError::TerminalValueDomain(_) => FairmarkError::TerminalValueDomain(text()),
        FairmarkError::MixedBasis(_) => FairmarkError::MixedBasis(text()),
        FairmarkError::BalloonOutOfRange(_) => FairmarkError::BalloonOutOfRange(text()),
        FairmarkError::LoanNeverRepaid { .. } => FairmarkError::LoanNeverRepaid {
            instalment: Decimal::ONE,
            interest: Decimal::ONE,
        },
        FairmarkError::GracePeriodOutOfRange(_) => FairmarkError::GracePeriodOutOfRange(text()),
        FairmarkError::RoundingTooCoarse(_) => FairmarkError::RoundingTooCoarse(text()),
        FairmarkError::DiscountRateOutOfRange { .. } => FairmarkError::DiscountRateOutOfRange {
            field: text(),
            rate: Decimal::ONE,
            converted_with: None,
        },
        FairmarkError::CompoundedRateOutOfRange { .. } => {
            FairmarkError::CompoundedRateOutOfRange {
                field: text(),
                rate: Decimal::ONE,
                periods_per_year: 2,
            }
        },
        FairmarkError::RateNotRepresentable { .. } => FairmarkError::RateNotRepresentable {
            field: text(),
            rate: Decimal::ONE,
            limit: RateLimit::Base { periods_per_year: 2 },
        },
        FairmarkError::GuessOutOfRange { .. } => FairmarkError::GuessOutOfRange {
            guess: Decimal::ONE,
            periods_per_year: 1,
        },
        FairmarkError::GrowthNotBelowTerminalRate { .. } => {
            FairmarkError::GrowthNotBelowTerminalRate {
                growth_field: text(),
                growth: Decimal::ONE,
                rate_field: text(),
                rate: Decimal::ONE,
                converted_with: None,
            }
        },
        FairmarkError::InvalidInputAt { .. } => FairmarkError::InvalidInputAt {
            pointer: text(),
            detail: text(),
        },
        FairmarkError::InvalidDateAt { .. } => FairmarkError::InvalidDateAt {
            pointer: text(),
            detail: text(),
        },
        FairmarkError::TermsMismatch(_) => FairmarkError::TermsMismatch(text()),
        FairmarkError::CountMismatch(_) => FairmarkError::CountMismatch(text()),
        FairmarkError::StatementsDoNotReconcile(_) => {
            FairmarkError::StatementsDoNotReconcile(Box::new(Reconciliation {
                left_name: text(),
                left: text(),
                right_name: text(),
                right: text(),
                difference: text(),
                fix: text(),
                pointers: Vec::new(),
            }))
        },
        FairmarkError::BelowMinimumInput(_) => {
            FairmarkError::BelowMinimumInput(Box::new(MinimumInput {
                method: "x",
                missing_any_of: Vec::new(),
                amounts_given: false,
            }))
        },
        FairmarkError::Detailed(_) => FairmarkError::Overflow("x").at("/x", Reason::Range),
        FairmarkError::Several(_) => {
            let mut found = Found::new();
            found.push(FairmarkError::InvalidInput("a".to_owned()));
            found.push(FairmarkError::InvalidInput("b".to_owned()));
            found.into_error()
        },
        FairmarkError::UnknownCode(_) => FairmarkError::UnknownCode(text()),
        FairmarkError::UnsupportedTransport(_) => FairmarkError::UnsupportedTransport(text()),
    }

    fn text() -> String {
        "x".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::{FairmarkError, Reason};

    /// SPEC-0005 R65 (numerical audit of pull request #570, S3): an error says which of the
    /// fields it names were rounded on reading, after its message and in the order given; one
    /// that names no field says it of every field rounded; one that names other fields is
    /// unchanged; every error of several is treated on its own. The code does not change.
    #[test]
    fn an_error_names_the_fields_rounded_on_reading() {
        let rounded = [
            ("/a".to_owned(), "a rounded".to_owned()),
            ("/b".to_owned(), "b rounded".to_owned()),
        ];
        let at = |pointer: &str| FairmarkError::invalid("m").at(pointer, Reason::Range);
        let noted = |error: FairmarkError| error.rounded_on_reading(&rounded).to_string();
        assert_eq!(
            noted(at("/b")),
            format!("{}; warning FM-W001: b rounded", at("/b"))
        );
        assert_eq!(noted(at("/c")), at("/c").to_string());
        assert_eq!(
            noted(FairmarkError::Overflow("addition")),
            format!(
                "{}; warning FM-W001: a rounded; warning FM-W001: b rounded",
                FairmarkError::Overflow("addition")
            )
        );
        let several = FairmarkError::Several(Box::new(super::Several(vec![at("/a"), at("/c")])))
            .rounded_on_reading(&rounded);
        assert_eq!(several.code(), "FM-E001");
        let messages: Vec<String> = several
            .to_report()
            .errors
            .into_iter()
            .map(|entry| entry.message)
            .collect();
        assert_eq!(
            messages,
            [
                format!("{}; warning FM-W001: a rounded", at("/a")),
                at("/c").to_string()
            ]
        );
        assert_eq!(
            FairmarkError::Overflow("addition")
                .rounded_on_reading(&[])
                .to_string(),
            FairmarkError::Overflow("addition").to_string()
        );
    }

    /// SPEC-0008 R26, AC28: the clause goes before the message and the fix of every entry; a
    /// fix that is `None` stays `None`; code, pointers, reason and `expected` do not change.
    #[test]
    fn a_scoped_error_names_its_input_in_its_texts() {
        let clause = "tvm.npv on base_input with /rate = -2: ";
        let with_fix = FairmarkError::InvalidInput("bad".to_owned())
            .at("/rate", Reason::Range)
            .expected(["a rate"])
            .fix("give a rate");
        let without_fix = FairmarkError::Internal("no fix");
        let before = (with_fix.details(), without_fix.to_string());
        let scoped = FairmarkError::Several(Box::new(super::Several(vec![
            with_fix.clone(),
            without_fix.clone(),
        ])))
        .scoped(clause);
        let report = scoped.to_report();
        let first = report
            .errors
            .iter()
            .find(|e| e.pointer.as_deref() == Some("/rate"))
            .unwrap();
        assert_eq!(first.message, format!("{clause}{with_fix}"));
        assert_eq!(first.fix.as_deref(), Some(&*format!("{clause}give a rate")));
        assert_eq!(first.code, "FM-E001");
        assert_eq!(first.reason, Some(Reason::Range));
        assert_eq!(first.expected, before.0.expected);
        let second = report.errors.iter().find(|e| e.pointer.is_none()).unwrap();
        assert_eq!(second.message, format!("{clause}{}", before.1));
        assert_eq!(second.fix, None);
        assert_eq!(scoped.code(), "FM-E001");
    }

    /// Mutation run of #532: the details of a growth not below the rate, as `origin/main`
    /// reports them (its CLI on `tv.gordon` with growth 0.10 above a rate of 0.09) and as the
    /// catalogue declares the reasons of `FM-E004` (`range`): `expected` in words, with no
    /// pointer, the same text that an analysis writes for the condition of a terminal value.
    #[test]
    fn a_growth_not_below_the_rate_has_its_reason_and_expected() {
        let e = FairmarkError::GrowthNotBelowRate {
            growth: rust_decimal::Decimal::ONE,
            rate: rust_decimal::Decimal::ZERO,
        };
        let d = e.details();
        assert_eq!(d.reason, Some(Reason::Range));
        assert_eq!(d.expected, ["a growth lower than the discount rate"]);
        let terminal = FairmarkError::GrowthNotBelowTerminalRate {
            growth: rust_decimal::Decimal::ONE,
            rate: rust_decimal::Decimal::ZERO,
            growth_field: "/terminal/tv.gordon/growth".to_owned(),
            rate_field: "/wacc".to_owned(),
            converted_with: None,
        };
        assert_eq!(terminal.details().expected, ["a growth lower than `/wacc`"]);
        assert_eq!(
            terminal.with_expected_in_words().details().expected,
            d.expected
        );
    }

    /// SPEC-0008 R25: entries that become equal are merged, the rest kept in canonical order;
    /// one entry left is that error alone.
    #[test]
    fn canonical_merges_equal_entries() {
        let at = |p: &str| FairmarkError::InvalidInput("x".to_owned()).at(p, Reason::Range);
        let several =
            |errors: Vec<FairmarkError>| FairmarkError::Several(Box::new(super::Several(errors)));
        let merged = several(vec![at("/b"), at("/a"), at("/b")]).canonical();
        let pointers: Vec<Option<String>> = merged
            .to_report()
            .errors
            .into_iter()
            .map(|e| e.pointer)
            .collect();
        assert_eq!(pointers, [Some("/a".to_owned()), Some("/b".to_owned())]);
        let one = several(vec![at("/a").reads(["/x"]), at("/a").reads(["/y"])]).canonical();
        assert!(!matches!(one, FairmarkError::Several(_)));
        assert_eq!(one.details().pointer.as_deref(), Some("/a"));
        // The fields both entries read are kept.
        let mut reads = one.details().reads;
        reads.sort();
        assert_eq!(reads, ["/x", "/y"]);
    }

    /// SPEC-0014 R24: `rename_pointers` rewrites every text of a reconciliation that can name a
    /// field (both sides, the fix, the pointers), so that a node given as one decimal is never
    /// named by its total (mutants of PR #450).
    #[test]
    fn rename_pointers_rewrites_every_text_of_a_reconciliation() {
        use super::{FairmarkError, Reconciliation};
        let e = FairmarkError::StatementsDoNotReconcile(Box::new(Reconciliation {
            left_name: "left (`/n/total`)".to_owned(),
            left: "1".to_owned(),
            right_name: "right (`/n/total`)".to_owned(),
            right: "0".to_owned(),
            difference: "1".to_owned(),
            fix: "correct `/n/total`".to_owned(),
            pointers: vec!["/n/total".to_owned()],
        }))
        .rename_pointers(&|t: &str| t.replace("/n/total", "/n"));
        let FairmarkError::StatementsDoNotReconcile(r) = e else {
            panic!("a reconciliation")
        };
        assert_eq!(r.left_name, "left (`/n`)");
        assert_eq!(r.right_name, "right (`/n`)");
        assert_eq!(r.fix, "correct `/n`");
        assert_eq!(r.pointers, ["/n"]);
    }

    /// The fix of each custom refusal is its own guidance, never empty (review of SPEC-0014
    /// PR 2: the fixes are read by `refine` and reach the report).
    #[test]
    fn each_custom_refusal_has_its_fix() {
        assert_eq!(
            CustomRefusal::FixedAggregate.fix(),
            "remove the adjustment, or name the aggregate the non-recurring part belongs to"
        );
        assert_eq!(
            CustomRefusal::TechniqueKeys.fix(),
            "give each technique as an object with one key, the method id, and add one entry \
             per technique"
        );
        assert_eq!(CustomRefusal::DuplicateKey.fix(), "keep one");
    }

    use super::*;

    fn entry(pointer: Option<&str>, code: &'static str, message: &str) -> ErrorEntry {
        let details = Details {
            pointer: pointer.map(str::to_owned),
            ..Details::default()
        };
        ErrorEntry::new(code, message.to_owned(), details)
    }

    /// Code review of #524, N1: an adapter cannot report a warning code as an error.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "is not an error code of the catalogue")]
    fn adapter_report_refuses_a_warning_code() {
        let _ = ErrorReport::adapter("FM-W001", "m".to_owned(), Details::default());
    }

    /// Code review of #524, N1: an adapter cannot report a code outside the catalogue.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "is not an error code of the catalogue")]
    fn adapter_report_refuses_a_code_outside_the_catalogue() {
        let _ = ErrorReport::adapter("FM-E999", "m".to_owned(), Details::default());
    }

    /// Issue #405: the report an adapter raises itself is the engine's report of the same
    /// error, field by field and in the same order; `missing_any_of` is omitted when empty.
    #[test]
    fn adapter_report_is_the_engine_report_of_the_same_error() {
        let engine = FairmarkError::InvalidInput("m".to_owned());
        let adapter = ErrorReport::adapter(engine.code(), engine.to_string(), engine.details());
        assert_eq!(
            serde_json::to_string(&adapter).unwrap(),
            serde_json::to_string(&engine.to_report()).unwrap()
        );
        let details = Details {
            reason: Some(Reason::Syntax),
            expected: vec!["a JSON object".to_owned()],
            fix: Some("send one JSON object".to_owned()),
            reads: vec!["/ignored".to_owned()],
            ..Details::default()
        };
        let report =
            serde_json::to_value(ErrorReport::adapter("FM-E001", "m".to_owned(), details)).unwrap();
        let entry = serde_json::json!({
            "code": "FM-E001",
            "message": "m",
            "pointer": null,
            "pointers": [],
            "reason": "syntax",
            "expected": ["a JSON object"],
            "fix": "send one JSON object",
        });
        let mut expected = entry.clone();
        expected["errors"] = serde_json::json!([entry]);
        assert_eq!(report, expected);
    }

    /// Code review of #371, S4: the order of the entries of a report is total. No pointer
    /// first; pointers token by token, indices as numbers and before names, `01` a name; then
    /// code and message; then reason, pointers, expected, fix and alternative sets.
    #[test]
    fn report_entries_are_in_a_total_order() {
        use std::cmp::Ordering::{Equal, Greater, Less};
        let e = |p: Option<&str>| entry(p, "FM-E001", "m");
        assert_eq!(entry_cmp(&e(None), &e(Some(""))), Less);
        assert_eq!(entry_cmp(&e(Some("")), &e(None)), Greater);
        assert_eq!(
            entry_cmp(&e(Some("/periods/2")), &e(Some("/periods/10"))),
            Less
        );
        assert_eq!(
            entry_cmp(&e(Some("/periods/10")), &e(Some("/periods/total"))),
            Less
        );
        assert_eq!(
            entry_cmp(&e(Some("/periods/1")), &e(Some("/periods/01"))),
            Less
        );
        assert_eq!(
            entry_cmp(&e(Some("/periods/01")), &e(Some("/periods/1"))),
            Greater
        );
        assert_eq!(
            entry_cmp(
                &entry(Some("/a"), "FM-E001", "z"),
                &entry(Some("/a"), "FM-E003", "a")
            ),
            Less
        );
        assert_eq!(
            entry_cmp(
                &entry(Some("/a"), "FM-E001", "a"),
                &entry(Some("/a"), "FM-E001", "b")
            ),
            Less
        );
        // Equal on pointer, code and message: the other fields decide, so that no two
        // different entries compare equal.
        let base = e(Some("/a"));
        let mut reason = base.clone();
        reason.reason = Some(Reason::Range);
        let mut pointers = base.clone();
        pointers.pointers = vec!["/a".to_owned(), "/b".to_owned()];
        let mut expected = base.clone();
        expected.expected = vec!["x".to_owned()];
        let mut fix = base.clone();
        fix.fix = Some("f".to_owned());
        let mut sets = base.clone();
        sets.missing_any_of = vec![vec!["/c".to_owned()]];
        for other in [&reason, &pointers, &expected, &fix, &sets] {
            assert_eq!(entry_cmp(&base, other), Less, "{other:?}");
            assert_eq!(entry_cmp(other, &base), Greater, "{other:?}");
        }
        assert_eq!(entry_cmp(&base, &base.clone()), Equal);
        let mut later = base.clone();
        later.pointers = vec!["/a".to_owned(), "/b/10".to_owned()];
        let mut earlier = base.clone();
        earlier.pointers = vec!["/a".to_owned(), "/b/2".to_owned()];
        assert_eq!(entry_cmp(&earlier, &later), Less);
    }

    /// Review of #279, round 3: the class of every variant, input or computation. The match has
    /// no wildcard, so a new variant cannot be added without being classed here.
    #[test]
    fn every_variant_is_classed_as_input_or_computation() {
        fn input_condition(e: &FairmarkError) -> bool {
            match e {
                FairmarkError::NoConvergence { .. }
                | FairmarkError::Overflow(_)
                | FairmarkError::RateNotRepresentable { .. }
                | FairmarkError::MultipleRates(_)
                | FairmarkError::Internal(_)
                | FairmarkError::TargetNotBracketed(_)
                | FairmarkError::GoalSeekNoConvergence { .. } => false,
                FairmarkError::InvalidInput(_)
                | FairmarkError::EmptyCashFlows
                | FairmarkError::EmptyPeriods(_)
                | FairmarkError::RateOutOfRange(_)
                | FairmarkError::GrowthNotBelowRate { .. }
                | FairmarkError::NoSignChange { .. }
                | FairmarkError::NothingToRecover
                | FairmarkError::UnknownMethod(_)
                | FairmarkError::InvalidDate(_)
                | FairmarkError::FlowBeforeValuationDate { .. }
                | FairmarkError::InvalidPointer { .. }
                | FairmarkError::EvaluationLimit(_)
                | FairmarkError::NestedAnalysis(_)
                | FairmarkError::TerminalValueDomain(_)
                | FairmarkError::MixedBasis(_)
                | FairmarkError::BalloonOutOfRange(_)
                | FairmarkError::LoanNeverRepaid { .. }
                | FairmarkError::GracePeriodOutOfRange(_)
                | FairmarkError::RoundingTooCoarse(_)
                | FairmarkError::DiscountRateOutOfRange { .. }
                | FairmarkError::CompoundedRateOutOfRange { .. }
                | FairmarkError::GuessOutOfRange { .. }
                | FairmarkError::GrowthNotBelowTerminalRate { .. }
                | FairmarkError::InvalidInputAt { .. }
                | FairmarkError::InvalidDateAt { .. }
                | FairmarkError::TermsMismatch(_)
                | FairmarkError::CountMismatch(_)
                | FairmarkError::StatementsDoNotReconcile(_)
                | FairmarkError::BelowMinimumInput(_)
                | FairmarkError::UnknownCode(_)
                | FairmarkError::UnsupportedTransport(_) => true,
                FairmarkError::Detailed(d) => input_condition(&d.error),
                FairmarkError::Several(s) => input_condition(s.first()),
            }
        }
        let every = samples::every_variant();
        for e in &every {
            assert_eq!(e.is_input_error(), input_condition(e), "{e:?}");
        }
    }

    /// SPEC-0005 R24: `FM-E026` names both sides, both amounts, the difference and the fix.
    #[test]
    fn statements_do_not_reconcile_is_fm_e026_with_both_sides() {
        let e = FairmarkError::StatementsDoNotReconcile(Box::new(Reconciliation {
            left_name: "`/years/0/statutory/balance_sheet/fixed_assets` (total B, 2024)".into(),
            left: "1170001".into(),
            right_name: "B.I + B.II + B.III".into(),
            right: "1170000".into(),
            difference: "1".into(),
            fix: "correct the total or the items".into(),
            pointers: vec!["/years/0/statutory/balance_sheet/fixed_assets".into()],
        }));
        assert_eq!(e.code(), "FM-E026");
        assert_eq!(
            e.to_string(),
            "statements do not reconcile: `/years/0/statutory/balance_sheet/fixed_assets` \
             (total B, 2024) is 1170001, while B.I + B.II + B.III is 1170000 (difference 1); \
             correct the total or the items"
        );
    }
}
