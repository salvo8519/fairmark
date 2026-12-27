# SPEC-0001 — Discounted cash flow: free cash flow build-up, parametric stages, nominal and real terms, equity bridge

| | |
| --- | --- |
| Status | Approved — 2026-11-08, maintainer decisions recorded below |
| Milestone | M2 (the previous header said M1; the roadmap places this spec in M2) |
| Owner | @salvo8519 |
| Formula basis | Commonly adopted enterprise DCF (FCFF at the WACC) and equity DCF (FCFE at the cost of equity) with an explicit forecast period, a transition stage and a terminal value; exact Fisher relation for nominal and real rates; verified against an independent 50-digit reference and the published worked examples of Damodaran, *Investment Valuation*, 2nd edition, chapter 15, Illustrations 15.3 (Amgen) and 15.7 (Boeing) (Decision 12) |
| Related | ADR 0008, ADR 0009 (typed calls between methods), ADR 0010 (evaluation inside the core); SPEC-0002 (time model, `rates.real_nominal`), SPEC-0003 (`coc.*`), SPEC-0006 (`tv.*`), SPEC-0007 (net financial position), SPEC-0008 (`analysis.sensitivity`); statements reclassification in SPEC-0005 |

Changes in this revision are marked "Revised 2026-11-08" in each section heading. Requirements
are renumbered; the table in "Analysis" maps the previous numbers to the new ones. The
maintainer's decisions of 2026-11-08 are recorded in "Decisions (maintainer, 2026-11-08)";
references to "Decision N" point there.

## Analysis (Revised 2026-11-08)

### What is on main today
`dcf.fcff` is registered at **method version 2** (version 1 is the schema snapshot before the
negative-rate change of SPEC-0002; both are unreleased). It takes a list of FCFF for years 1..n,
one discount rate, one terminal growth, `timing` (default `end_of_period`), `net_debt`
(default 0) and `non_operating_assets` (default 0). It returns enterprise value, equity value,
the present values, the Gordon terminal value on FCFF_n × (1 + g), its present value and the
terminal value weight. The terminal value is always discounted at t = n, also under mid-period
timing. Its methodology page and the README quickstart use it; its status was Preview
then; issue #548 promoted it to available (maintainer decision of 2026-12-24).

The building blocks it does not use yet are on main: `tv.*` (SPEC-0006, approved, all seven
techniques plus `tv.compare`, with basis checks `FM-E019` and growth-cap reporting),
`tvm.present_value` (one rate or one rate per period, end, mid or beginning of period),
`rates.real_nominal` (exact Fisher), `coc.*` (cost of equity, WACC), the net financial position
type of SPEC-0007 (`gross_debt`, `cash`, signed `other_items`) and `analysis.sensitivity`
(generic tables over any decimal input, SPEC-0008).

### Previous requirements against main

| Previous | Content | State on main | In this revision |
| --- | --- | --- | --- |
| R1 | One-stage Gordon value | Not in `dcf.*`; equals `tv.gordon` at N = 0 and `tvm.perpetuity` | Dropped from this spec (Decision 11) |
| R2 | Two-stage value | Partly: explicit flows plus Gordon only | R6, R7, R19 |
| R3 | Three-stage with linear decline of growth | Not implemented | R6 to R11 (#110) |
| R4 | Terminal value technique as explicit input | Gordon only, implicit | R19, R20 (#43, reusing `tv.*`) |
| R5 | One rate or one rate per period; explicit terminal rate | One rate only | R12, R13 (#110) |
| R6 | Explicit timing; terminal discounting time under mid-period | Timing with default; terminal at n fixed | R21 (#43) |
| R7 | Valuation date, dated periods, stub period | Not implemented; no issue | Deferred (Decision 11) |
| R8 | Equity bridge with explicit items | `net_debt` and `non_operating_assets` only | R23 to R26 (#44) |
| R9 | r × g sensitivity grid | Covered by `analysis.sensitivity` (#45, #116) | Dropped from this spec |
| R10 | Typed errors; terminal value weight in every result | g ≥ r error and weight exist | R22, R27, R28 |

### What each issue needs
- **#38 FCFF and FCFE build-up.** A method that turns per-period operating line items (EBIT,
  taxes on EBIT, depreciation and amortisation, capital expenditure, change in net working
  capital) into FCFF, and adds the financing items (interest after tax, net borrowing) for
  FCFE; the same lines accepted directly as the flows of an explicit stage. Statutory
  reclassification stays in SPEC-0005: this spec starts from the reclassified lines. Tax form:
  Decision 7; negative EBIT: Decision 8; new equity-basis method: Decision 1.
- **#110 Parametric stages.** An ordered list of stages with an explicit number of periods,
  each with a required projection choice (given flows, constant growth, linear decline);
  per-period discount rates; required declaration of nominal or real terms for flows and for
  rates, refusal of a mismatch without inflation, conversion of the rates by the exact Fisher
  relation when inflation is given. Decisions 2 to 5.
- **#44 EV to equity.** Value of operations, enterprise value and equity value, each with one
  meaning; the net financial position of SPEC-0007, labelled debt-like items, labelled
  non-operating assets and non-controlling interests, every line in `explain`; rules for the
  equity basis (Decision 9, terminology decision c).
- **#43 Exit-multiple terminal value; configurable terminal value timing.** See below.

### Is #43 already covered by SPEC-0006?
Partly. The exit-multiple computation is delivered: `tv.exit_multiple` (SPEC-0006 R4, issue
#115) returns TV_N = multiple × metric_N on a declared enterprise or equity basis, with the
implied perpetual growth and the growth cap. Two things are not covered, because SPEC-0006
places discounting out of its scope: (1) using an exit multiple, or any `tv.*` technique,
inside the DCF, and (2) the time at which the terminal value is discounted under mid-period
timing. Both are in this spec (R19 to R21). Recommendation (a roadmap change, not part of the
spec decisions): keep #43 open, reduce it to "Terminal value technique and discounting time in
the DCF" and link it to SPEC-0001 instead of SPEC-0006; or close it and fold R19 to R21 into
the #110 implementation. A leading exit
multiple (metric at N + 1) is not covered by `tv.exit_multiple` (trailing only) and is not
requested; it stays out of scope.

## Problem
Discounted cash flow is the reference method for going concerns. Analysts build free cash flows
from a business plan, split the forecast into stages of explicit length, choose how flows grow
in each stage, state whether the plan is in nominal or real terms, choose a terminal value and
its timing, and move from the value of operations to enterprise value and equity value. Each
choice changes the value materially, and the most frequent errors (a real plan discounted at a nominal rate, a flow list
shorter than the stated stage, a terminal value discounted one period too many, net debt
subtracted from an equity value) are silent in spreadsheets and in the output of an AI agent.
The engine must make every choice an explicit input, refuse inconsistent combinations with a
typed error that names the field and the fix, and reuse the building blocks already on main.

## Scope (Revised 2026-11-08)
**In scope:** free cash flow build-up from reclassified line items (FCFF; FCFE with financing
items); enterprise DCF (FCFF at the WACC) and equity DCF (FCFE at the cost of equity) on one
engine; one to three explicit stages of explicit length with given flows, constant growth or
linear decline of growth; one discount rate or one per period; declared nominal or real terms with
conversion of rates by the Fisher relation; terminal value by any `tv.*` technique, with a
basis check; end or mid-period timing and an explicit terminal discounting time; equity bridge.

**Out of scope:** reclassification of statutory statements (SPEC-0005); estimating inputs
(WACC: `coc.*`; terminal inputs: `tv.*`); sensitivity tables (`analysis.sensitivity`);
probability-weighted scenarios; real options; sub-annual periods.

**Deferred, input designed to accept them later as additive options:** valuation date with
dated period ends and a stub first period (previous R7); dividend discount basis; linear decline
of the discount rate (expressible today with per-period rates); inflating real line items to
nominal before taxes; a leading exit multiple.

## User stories
- As an analyst, I want to state that stage 1 has 5 periods of given flows and stage 2 has
  5 periods with growth declining in linear increments from 8% to 2%, so that the model
  matches my plan without hidden steps.
- As an analyst with a plan at constant prices, I want to declare it real and give expected
  inflation, so that my nominal WACC is converted instead of mixed.
- As an AI agent, I want a real flow discounted at a nominal rate to be refused with the field
  names and the fix, so that I correct my call instead of reporting a wrong value.
- As an AI agent, I want the per-period table, the terminal technique and every bridge line in
  the result, so that I can cite each number in the report.

## Requirements (EARS) (Revised 2026-11-08)

### Methods and basis
- **R1** — THE ENGINE SHALL provide an enterprise DCF (`dcf.fcff` version 3) that discounts
  FCFF at the WACC and returns value of operations, enterprise value and equity value, an
  equity DCF (`dcf.fcfe` version 1) that discounts FCFE at the cost of equity and returns
  equity value, and the build-up method `dcf.free_cash_flows` version 1 (version 2 since
  Decision 22), all computed by one shared engine; the basis SHALL be reported in
  `explain.conventions` (Decision 1).

### Free cash flow build-up (#38)
- **R2** — WHEN given, for each period, EBIT, depreciation and amortisation, capital
  expenditure, change in net working capital, optional labelled other adjustments and the taxes
  on EBIT, given as exactly one of a tax rate applied to EBIT or per-period tax amounts
  (Decision 7), THE ENGINE SHALL return FCFF_t = EBIT_t − taxes on EBIT_t +
  D&A_t − capex_t − ΔNWC_t + Σ adjustments_t, with every component and the substituted formula
  in `explain`.
- **R3** — WHEN additionally given, for each period, interest expense and net borrowing, THE
  ENGINE SHALL return FCFE_t = FCFF_t − interest expense_t × (1 − t) + net borrowing_t, with t
  the same tax rate as in R2, and SHALL report that the interest tax shield uses that rate.
  WHEN the taxes on EBIT are given as amounts, the tax rate t of the interest tax shield SHALL
  be a required separate input. WHEN the `zero` treatment of R4 applies in a period (EBIT
  negative, taxes from a rate), the interest tax shield of that period SHALL be zero
  (FCFE_t = FCFF_t − interest expense_t + net borrowing_t) and SHALL be reported (amendment 14).
  WHEN the taxes are computed from a rate with the `zero` treatment, the interest tax shield of
  every period SHALL be t × min(interest expense_t, max(EBIT_t, 0)), so that the total taxes
  never fall below zero, and a period where the limit binds SHALL be reported with its values
  (Decision 22).
- **R4** — WHEN EBIT is negative and the taxes are computed from a rate, THE ENGINE SHALL apply
  the required treatment chosen in the input, `credit` (taxes = rate × EBIT, a saving) or
  `zero` (no tax), with no default, and report it; it SHALL NOT model tax loss carry-forwards
  (Decision 8).
- **R5** — IF depreciation and amortisation, capital expenditure or interest expense is
  negative, THEN THE ENGINE SHALL return `FM-E001` naming the field and the period and stating
  the fix (disposals and other inflows go in the labelled adjustments with their sign). The
  sign of ΔNWC (positive for an increase, which absorbs cash), of net borrowing (positive for
  new borrowing) and of each adjustment (positive for an inflow) SHALL be stated in the schema.

### Stages (#110)
- **R6** — THE ENGINE SHALL take an ordered list of one to three explicit stages, each with a
  number of periods (an integer of at least 1) and a projection choice; the explicit horizon N
  SHALL be the sum of the periods, and one period SHALL be one year (rates are annual
  effective, SPEC-0003 R7). WHEN a stage has `flows` or `lines` and no projection, the
  projection SHALL default to `given`; WHEN a `given` stage has no number of periods, it SHALL
  default to the number of its flows or lines; both defaults SHALL be reported (R31). A
  generated stage (`constant_growth`, `linear_decline`) SHALL require both, with no default.
  (Amended 2026-11-08, Decision 24.)
- **R7** — WHEN a stage's projection is `given`, THE ENGINE SHALL take its flows either as
  amounts or as build-up lines (R2, R3); IF the number of flows or lines differs from the
  stage's periods, THEN it SHALL return `FM-E025` naming the stage, the expected and the
  actual count.
- **R8** — WHEN a stage's projection is `constant_growth` with growth g, THE ENGINE SHALL
  project CF_t = CF_{t−1} × (1 + g), starting from the last flow of the previous stage or, for
  the first stage, from a required base flow CF_0; IF the base flow is missing for a generated
  first stage, or given when the first stage is `given`, THEN it SHALL return `FM-E025`.
- **R9** — WHEN a stage's projection is `linear_decline` over m periods from growth g_from to
  growth g_to, THE ENGINE SHALL apply g_k = g_from + (g_to − g_from) × k / m in period k = 1..m
  of the stage, so that g_to is reached in the last period (Decision 4), with the same starting
  flow rule as R8.
- **R10** — THE ENGINE SHALL return, for every period, the stage, the projection, the growth
  applied (when generated), the flow, the discount rate given, the rate used, the discount
  factor and the present value, and SHALL record each in `explain`.
- **R11** — IF a growth is −1 or lower, THEN THE ENGINE SHALL return `FM-E001`. WHEN growth is
  applied to a negative flow, or the growth of the last explicit period differs from the
  perpetual growth of the terminal technique, THE ENGINE SHALL report it in
  `explain.conventions` as a warning, not refuse it.

### Discount rates (#110)
- **R12** — THE ENGINE SHALL take either one discount rate for all explicit periods or one rate
  per period (a list of length N, otherwise `FM-E025`), and SHALL compute discount factors as in
  SPEC-0002 R5 through the `tvm` building block. WHEN one rate is given, the terminal technique
  SHALL use the same rate and the input SHALL NOT carry a separate terminal rate; WHEN rates
  per period are given, a terminal rate SHALL be required (`FM-E001` otherwise) when the
  terminal value uses it: a terminal technique, or a given terminal value discounted at
  N − 0.5. WHEN the terminal rate is not used (no terminal value, or a given terminal value
  discounted at N), a terminal rate or a terminal inflation SHALL be refused (`FM-E001`), and
  the terminal rate and the terminal inflation SHALL be reported as `null`. (Amended
  2026-11-08, Decision 24.)
- **R13** — IF any discount rate, given or converted, is −1 or lower, THEN THE ENGINE SHALL
  return `FM-E003` naming the period.

### Nominal and real terms (#110)
- **R14** — THE ENGINE SHALL take the terms of the cash flows (`nominal` or `real`), which
  apply to every amount and every growth rate of the input, and the terms of the discount rates
  (`nominal` or `real`); each SHALL default to `nominal` when not given, reported as a default
  (R31); both SHALL be reported in `explain.conventions`. (Amended 2026-11-08, Decision 24.)
- **R15** — IF the terms of the cash flows and of the discount rates differ and no inflation is
  given, THEN THE ENGINE SHALL return `FM-E024` naming both fields and stating the two fixes
  (give expected inflation, or restate the rates or the flows in the same terms); WHEN one of
  the two terms was not given and took its default, the message SHALL say so and name the
  field to give. (Amended 2026-11-08, Decision 24.)
- **R16** — WHEN the terms differ and expected inflation is given (one rate, or one per period
  of length N with a required terminal inflation), THE ENGINE SHALL convert every discount rate,
  including the terminal rate, to the terms of the cash flows by the exact Fisher relation
  (1 + nominal) = (1 + real) × (1 + inflation), through the `rates.real_nominal` building block,
  report each converted rate, and SHALL NOT convert any cash flow or growth rate.
- **R17** — WHEN expected inflation is given, THE ENGINE SHALL report the perpetual growth of
  the terminal technique in the other terms (real growth implied by a nominal growth, nominal
  growth implied by a real growth) and, for nominal flows, SHALL report as a warning a perpetual
  growth below expected inflation (a real decline).
- **R18** — WHEN the terms are equal and inflation is given, THE ENGINE SHALL use it only for
  R17 and report that no conversion was made.

### Terminal value (#43, #110)
- **R19** — THE ENGINE SHALL take exactly one terminal option: a terminal technique named by
  its `tv.*` method id with its terms, a terminal value given by the analyst (`given`), or no
  terminal value (`none`); WHEN `terminal` is not given it SHALL default to `none`, reported as
  a default (R31) (Amended 2026-11-08, Decision 24). A technique SHALL be computed through the
  typed `tv` function (ADR 0009) at the terminal rate in the terms of the cash flows, and the
  technique's method version recorded. IF the technique's
  basis differs from the basis of the DCF (enterprise for FCFF, equity for FCFE), THEN it SHALL
  return `FM-E019`; `tv.value_driver`, whose terms NOPAT and RONIC are firm-level quantities, is
  on the enterprise basis and SHALL return `FM-E019` with FCFE (Decision 23). (Amended
  2026-11-08, Decision 23.) WHEN the option is `none`, THE ENGINE SHALL value the explicit
  flows only (a holding period of N periods), return a terminal value and its present value of
  zero, a terminal value weight of zero (or `null` when the value of operations, or on the
  equity basis the present value of the flows, is zero) and a discounting time and factor of
  `null`, and report as a warning that no terminal value is included (an exit value can be
  included in the last flow, or given as a terminal value).
  WHEN the option is `given`, THE ENGINE SHALL take the amount at the horizon N as given, on
  the basis of the DCF (enterprise for FCFF, equity for FCFE) and in the terms of the cash
  flows, of any sign, discount it as a technique's terminal value (R21), report that the amount
  and its basis are the analyst's, and report a negative amount as a warning, with a second
  warning that the terminal value weight is then not meaningful (Decision 24).
- **R20** — WHEN the technique uses the last explicit flow (`tv.gordon`, `tv.h_model`), THE
  ENGINE SHALL require an explicit choice of the first terminal flow: for `tv.gordon`, the last
  explicit flow grown by the perpetual growth, or a given normalised flow at N + 1; for
  `tv.h_model`, the last explicit flow, or a given normalised base flow at N that replaces it,
  with the standard formula and no conversion from N + 1 (Decision 15); amounts in the terminal
  terms SHALL be in the terms of the cash flows. (Amended 2026-11-08, Decision 15.)
- **R21** — THE ENGINE SHALL take the timing (`end_of_period` or `mid_period`), defaulting to
  `end_of_period` when not given, reported as a default (R31) (Amended 2026-11-08, Decision 24).
  WHEN the timing is `mid_period` and a terminal value is discounted (a technique, or `given`),
  it SHALL require the terminal discounting time, `horizon`
  (t = N, factor DF_N) or `mid_period` (t = N − 0.5, factor DF_N × (1 + r_T)^0.5, with r_T the
  terminal rate; identical to (1 + r_N)^0.5 when one rate is given, Decision 16), and report it;
  WHEN `mid_period` is chosen for `tv.exit_multiple`, `tv.liquidation`, `tv.limited_horizon`
  (a price at a date; for the limited horizon, its residual value, Decision 17) or a `given`
  terminal value (the analyst's terminal value at the horizon N, Decision 24), it SHALL report
  a warning. WHEN the timing is `end_of_period`, the terminal discounting time SHALL NOT be given
  (`FM-E001`; when the timing took its default, the message SHALL say so and give both fixes);
  with no terminal value (`none`) it SHALL NOT be given either (`FM-E001`).
  (Amended 2026-11-08, Decisions 16, 17 and 24.)
- **R22** — THE ENGINE SHALL return the terminal value at N, its present value and, in every
  result, the terminal value weight: the present value of the terminal value divided by the
  present value of the explicit flows plus the present value of the terminal value (the value of
  operations on the FCFF basis); it SHALL pass an optional growth cap to the technique
  (SPEC-0006 R8).

### From value of operations to equity value (#44) (Revised 2026-11-08, terminology decision c)
- **R23** — WHEN the basis is FCFF, THE ENGINE SHALL return, each quantity with this one meaning:
  `value_of_operations` = present value of the explicit FCFF + present value of the terminal
  value; `enterprise_value` = `value_of_operations` + Σ non-operating assets;
  `equity_value` = `enterprise_value` − net financial position − Σ debt-like items −
  non-controlling interests; with the net financial position in the structure of SPEC-0007
  (gross debt − cash + signed other items, positive for net debt) and every line labelled in
  `explain`. WHEN no net financial position is given, THE ENGINE SHALL subtract zero as a
  documented default, list it in `meta.defaults_applied` (field `/net_financial_position`,
  value `"0"`) and report a warning in `explain.conventions` that the equity value is not
  reduced by any net financial position; a net financial position given, even zero, SHALL
  produce no default entry and no warning. (Amended 2026-11-09, Decision 25.)
- **R24** — WHEN the basis is FCFE, THE ENGINE SHALL return `equity_value` = present value of
  the explicit FCFE + present value of the terminal value + Σ non-operating assets − Σ
  debt-like items − non-controlling interests, and SHALL NOT return `value_of_operations` or
  `enterprise_value`; IF a net financial position is given, THEN it SHALL return `FM-E019`
  (debt is already in the flows) (Decision 9).
- **R25** — Debt-like items, non-operating assets and non-controlling interests SHALL be
  labelled amounts of zero or more, measured at the valuation date as given; each debt-like
  item and non-controlling interest SHALL state its measurement basis, one of `book_value`,
  `market_value`, `fair_value`, `present_value` or `other`, with an optional `basis_note` that is
  required and not empty with `other`; the engine SHALL NOT choose which items are included or
  how they are measured, and SHALL echo each label, amount, basis and note. No item given means
  none, reported in `explain.conventions`. (Amended 2026-11-08, Decision 21.)
- **R26** — WHEN equity value is negative, THE ENGINE SHALL report it in
  `explain.conventions` as a warning and SHALL NOT floor it at zero (as decided for SPEC-0006 on
  2026-11-08: inconsistent inputs are reported, not refused).

### Errors, outputs and stability
- **R27** — Every error SHALL name the offending field by its JSON pointer and state the fix in
  the message.
- **R28** — THE ENGINE SHALL report in `explain.conventions` every convention that changes a
  number: basis, terms, inflation and conversions, timing, terminal discounting time, terminal
  technique and first terminal flow, tax treatment, sign conventions of the build-up, bridge
  measurement date.
- **R29** — Multi-way choices SHALL be enumerations or tagged objects, never booleans, so that a
  later option is an additive change; every choice of R6 to R21 SHALL be required, with no
  default, except the documented defaults of Decision 24: the projection and the number of
  periods of a stage with flows or lines (R6), the terms (R14), the timing (R21) and the
  terminal option (R19). Each default SHALL be documented in the description of its field in
  the schema. (Amended 2026-11-08, Decision 24.)
- **R30** — WHEN given one `given` stage of n flows, one rate, nominal terms on both sides,
  `tv.gordon` on the last flow grown by g, end-of-period timing (or mid-period with terminal
  discounting at the horizon), a net financial position equal to the previous `net_debt` and
  one non-operating asset equal to the previous `non_operating_assets`, THE ENGINE SHALL
  reproduce the expected values of every `dcf.fcff` version 2 golden case: the version 2
  `enterprise_value` (present values only) as the version 3 `value_of_operations`, and the
  version 2 `equity_value` as the version 3 `equity_value`.
- **R31** — WHEN the engine fills in a documented default (Decision 24), it SHALL do so once,
  before the calculation, in the engine shared by `dcf.fcff` and `dcf.fcfe`; it SHALL report
  each default in `explain.conventions` (starting with "default:") and in
  `meta.defaults_applied` (JSON pointer of the field, value filled in, one-line reason), and
  SHALL compute `meta.input_hash` on the input with the defaults filled in, so that a minimal
  input and its explicit equivalent have the same hash. A field given explicitly SHALL always
  prevail and SHALL produce no default entry. (Added 2026-11-08, Decision 24.) Except the net
  financial position of `dcf.fcff` (Decision 25): reported, not filled in, not part of the
  hash. (Amended 2026-11-09.)

## Conventions and parameters (Revised 2026-11-08)
| Convention | Options | Default | Source |
| --- | --- | --- | --- |
| Basis | FCFF at WACC (enterprise), FCFE at cost of equity (equity) | required (method) | CFA Institute, Free Cash Flow Valuation (Terminology [S1]) |
| Tax on EBIT | rate on EBIT, or per-period amounts; exactly one | required (Decision 7) | Practice varies |
| Negative EBIT (rate form) | `credit` (taxes = rate × EBIT), `zero` | required (Decision 8) | Practice varies |
| Stage projection | `given`, `constant_growth`, `linear_decline` | `given` when the stage has `flows` or `lines`; otherwise required (Decision 24) | Damodaran, three-stage models (Terminology [S2], [S3]) |
| Periods of a stage | integer of at least 1 | the number of flows or lines of a `given` stage; required for a generated stage (Decision 24) | Spec |
| Linear decline step | g_k = g_from + (g_to − g_from) × k / m, g_to reached in the last period | fixed (Decision 4) | Damodaran [S3] Illustration 15.3 (growth 11.46% to 5.00% "in linear increments") |
| Discount rate | one rate, or one per period with an explicit terminal rate when the terminal value uses one (a technique, or the half-period shift of a given value; Decision 24) | required | SPEC-0002 R5 |
| Terms of flows and rates | `nominal`, `real` | `nominal`, each (Decision 24) | Fisher relation, SPEC-0002 R4; plans and discount rates are commonly stated at current prices |
| Conversion when terms differ | rates converted to the terms of the flows; flows never converted | fixed (Decision 5) | Fisher relation |
| Timing | `end_of_period`, `mid_period` | `end_of_period` (Decision 24; also the default of version 2) | Practice varies; end of period is the convention of `tvm.npv` |
| Terminal discounting under mid-period | `horizon` (N), `mid_period` (N − 0.5, half-period shift at the terminal rate) | required when a terminal value is discounted; refused with `none` | Practice varies (Decisions 6, 16) |
| Terminal option | any `tv.*` technique on the basis of the DCF; `given` (an amount at N on the basis of the DCF); `none` | `none`: the given flows only, with a warning (Decision 24) | SPEC-0006 |
| First terminal flow (Gordon, H-model) | last flow grown, or normalised flow (Gordon: at N + 1; H-model: base flow at N, Decision 15) | required | PIV (normalised flow); to verify |
| From value of operations to equity value | non-operating assets added to reach enterprise value (FCFF); net financial position (FCFF only), debt-like items and non-controlling interests subtracted to reach equity value | lists: none given means none, reported; net financial position: zero, reported as a default with a warning (Decision 25) | Koller et al., ch. 16; IVS 200 130 (Terminology [S12], [S5]) |
| Measurement basis of debt-like items and non-controlling interests | `book_value`, `market_value`, `fair_value`, `present_value`, `other` with `basis_note` | required per item (Decision 21) | IFRS 13 (fair value); practice varies |

## Acceptance criteria (Revised 2026-11-08)
- **AC1** (R2, R3, R5) — Build-up golden cases: FCFF and FCFE per period match the 50-digit
  reference to the 28th significant digit; Damodaran, *Investment Valuation*, 2nd edition,
  Illustration 15.7 (Boeing) matches at its published precision, starting from the published
  EBIT (1 − tax rate) of 1,138 and recording in the golden file that 1,753 × 0.65 = 1,139.45
  differs from the printed 1,138 (Decision 12).
- **AC2** (R3) — Property: with zero interest and zero net borrowing, FCFE equals FCFF.
- **AC3** (R3, R4, R5) — Negative EBIT under each treatment matches the reference; each negative
  D&A, capex or interest returns `FM-E001` with the field and the period in the message.
  Under both treatments, golden cases with EBIT negative, EBIT positive below the interest,
  EBIT above the interest and interest zero match the reference, and every FCFE equals the
  net-income route (Decision 22).
- **AC4** (R6, R7, R8, R9, R10, R12) — A three-stage case (given, linear decline, Gordon
  terminal) and a two-stage case generated from a base flow match the reference: every
  projected flow, growth, discount factor and present value. Damodaran, *Investment Valuation*,
  2nd edition, Illustration 15.3 (Amgen, Table 15.6) matches at its published precision
  (given flows, rates per period, Gordon terminal value; Decision 12).
- **AC5** (R8, R9) — Properties: a `constant_growth` stage equals a `given` stage with the same
  flows; a `linear_decline` with g_from = g_to equals `constant_growth` at that rate.
- **AC6** (R7, R8, R12) — Count mismatches (flows, lines, rates, inflation) and a misplaced base
  flow return `FM-E025` naming the stage or field, the expected and the actual count.
- **AC7** (R12, R13) — With rates per period, discount factors equal those of
  `tvm.present_value` for the same rates and timing; a rate of −1 or lower returns `FM-E003`.
- [x] **AC8** (R14, R15) — Real flows with nominal rates and no inflation return `FM-E024`; so do
  nominal flows with real rates.
- [x] **AC9** (R16) — Real flows at nominal rates with inflation give the same result as the same
  flows at real rates computed by `rates.real_nominal` (exact equality); with end-of-period
  timing they equal the independently inflated nominal flows at nominal rates within 1e-20
  relative (50-digit reference).
- **AC10** (R17, R18, R11, R26) — Warnings are reported, never errors: growth below inflation,
  growth on a negative flow, growth discontinuity, negative equity value.
- **AC11** (R19, R20) — For each `tv.*` technique, the terminal value equals the standalone
  method on the same inputs (property); P/E or P/BV with FCFF, and EV/EBITDA or
  `tv.value_driver` with FCFE (Decision 23), return `FM-E019`.
- **AC12** (R21) — Mid-period with terminal discounting at N − 0.5 equals TV × DF_N × (1 + r_T)^0.5,
  r_T the terminal rate (reference, also with rates per period; Decision 16);
  `terminal_discount_time` with end-of-period timing returns `FM-E001`; the warning is reported
  for an exit multiple, a liquidation and a limited horizon (Decision 17).
- **AC13** (R22, R23, R24, R25) — An FCFF golden case with every item type matches the
  reference for `value_of_operations`, `enterprise_value` and `equity_value` and lists every
  label and amount in `explain`; property: `enterprise_value` − `value_of_operations` equals the
  sum of the non-operating assets up to the last digit of `enterprise_value` (each value is
  rounded once to the 28 significant digits of a decimal, `docs/en/concepts/determinism.md`,
  "Totals"; amended 2026-12-23, issue #539), and the terminal value weight is computed on
  `value_of_operations`; an FCFE case returns `equity_value` only; a net financial position with
  FCFE returns `FM-E019`. Status: FCFF part met on 2026-11-08 (issue #44: golden cases
  `bridge-every-line.yaml`, `bridge-negative-equity-value.yaml`,
  `damodaran-segovia-consolidated.yaml`, property tests in `python/tests/test_reference_dcf.py`;
  code review and numerical audit done); FCFE part met with issue #165 (golden cases of
  `tests/golden/dcf.fcfe/`, among them `bridge-negative-equity-value.yaml` and
  `error-net-financial-position.yaml`; property tests in
  `python/tests/test_reference_dcf_fcfe.py`), confirmed by the promotion audit and review of
  issue #539 (tasks T26 and T27).
- **AC14** (R27, R28, R29) — Unit tests: every error message contains a JSON pointer; every
  convention of the table appears in `explain.conventions`; the schema has no boolean choice.
- **AC15** (R30) — Every `dcf.fcff` version 2 golden case, re-expressed in the new input, gives
  identical expected values (version 2 `enterprise_value` compared with version 3
  `value_of_operations`).
- **AC16** (R31, R19 options, R21; Decision 24) — Golden cases from the 50-digit reference,
  which fills in the defaults with its own code: the minimal input of `dcf.fcff` and `dcf.fcfe`
  matches the reference; its explicit equivalent gives the same value and the same
  `meta.input_hash`; each default overridden alone (timing, terms of the flows, terms of the
  rates, terminal technique) matches the reference and removes only its own entry from
  `meta.defaults_applied`; the minimal input of `dcf.fcff` equals `tvm.npv` of the same flows
  with a first flow of zero (to the last digit at the rate of the golden case); a `given`
  terminal value at N, at N − 0.5 with rates per period, negative, and on the equity basis
  matches the reference. Unit tests: every default is reported first in
  `explain.conventions` and in `meta.defaults_applied`, through the registry and through the
  typed Rust call alike; `meta.defaults_applied` is omitted when empty; the warning for no
  terminal value, for a negative given value and for a given value at N − 0.5 is reported; an
  explicit `null` for a defaulted field (superseded by SPEC-0014 R1 and R2, 2026-11-28: it reads
  as absent), a terminal rate or inflation not used, a terminal
  discounting time with no terminal value or with the default timing, and two terminal options
  return `FM-E001` with the pointer and, where a default is involved, a message that says so;
  the schema keeps the version 3 constraints, with the defaults in the descriptions.

## Interfaces (Revised 2026-11-08)
- Method ids (Decision 1): `dcf.fcff` version 3 (enterprise basis, breaking input change),
  `dcf.fcfe` version 1 (equity basis, new), `dcf.free_cash_flows` version 1 (build-up, new;
  version 2 since Decision 22, a numerical change of the `zero` treatment). The ids
  `dcf.value`, `dcf.gordon`, `dcf.terminal_value` and `dcf.sensitivity` of the previous draft
  are withdrawn: they duplicate `dcf.fcff` / `dcf.fcfe`, `tv.gordon`, `tv.*` and
  `analysis.sensitivity`.
- Input schema changes: `dcf.fcff` version 3 is **breaking** (`timing` becomes required;
  `net_debt` becomes the net financial position structure; `non_operating_assets` becomes a
  list of labelled amounts; new required stages, terms and terminal technique). Amended by
  Decision 24, an additive change of `dcf.fcff` version 3 and `dcf.fcfe` version 1: only
  `stages` (and a discount rate) is required; `stages[].projection`, `stages[].periods`,
  `cash_flow_terms`, `discount_rate_terms`, `timing` and `terminal` have documented defaults,
  an explicit `null` for them is refused (superseded by SPEC-0014 R1 and R2, 2026-11-28: it reads
  as absent); `terminal` takes the new options `given` and
  `none`. Output change:
  the version 2 `enterprise_value` (present values only) is the version 3
  `value_of_operations`; the version 3 `enterprise_value` includes the non-operating assets.
  The two new methods are **additive**. Within version 3, new projection kinds, terminal
  techniques, a dated time axis or more than three stages can be added as
  additive options (R29).
- Compatibility plan: `schemas/dcf.fcff/v1.json` and `v2.json` stay unchanged; `v3.json` is
  generated. The version 2 golden cases are re-expressed as new version 3 cases with identical
  expected values (AC15) and the version 2 files are migrated to version 3 or retired in the
  implementation pull request, as approved by the maintainer on 2026-11-08 (see "Recorded
  approval of the numerical change"). The Python helper, the README quickstart and the
  methodology page change in the same release; the CHANGELOG records a `breaking-change` for `dcf.fcff` v2 -> v3.
- Building blocks reused, not duplicated: `tvm` discount factors (R12), `rates.real_nominal`
  (R16), `tv.*` functions and `TerminalBasis` (R19 to R22), `NetFinancialPosition` of SPEC-0007
  (R23), `tv::Line` for the non-operating assets and `BridgeClaim` with `MeasurementBasis` for
  the debt-like items and the non-controlling interests (R25, Decision 21). The WACC and the cost of equity come from
  `coc.*` as inputs; the interest and net borrowing of FCFE can come from
  `loans.amortisation_schedule`.
- New error codes (numbers are the next free ones at implementation): `FM-E024` terms of flows
  and rates differ without inflation; `FM-E025` stage, rate or inflation list inconsistent with
  the number of periods, or a misplaced base flow. `FM-E019` is widened to the bridge (R24).
- Output fields: `periods` table (R10), `terminal` block with the technique output and its
  version (R19 to R22), `bridge` block with every line (R23 to R25), `value_of_operations` and
  `enterprise_value` (FCFF only, R23), `equity_value` (both bases), `terminal_value_weight`
  (R22), converted rates (R16). Each output field has the single meaning stated in R22 to R24.
  Since Decision 24 some output fields are `null` when they do not apply: `terminal.rate`,
  `terminal.technique_version`, `terminal.output`, `terminal.discount_time` and
  `terminal.discount_factor` (`none`; the rate also for a `given` value discounted at N), and
  `terms.terminal_rate_given`, `terms.terminal_rate_used` and `terms.terminal_inflation` when
  no terminal rate is used; `terminal.technique` is `given` or `none` for those options.
  `meta.defaults_applied` is new for every method, omitted when no default applies (R31).

## Terminology and sources (Revised 2026-11-08)
The terms below were checked on 2026-11-08 against the sources listed after the table (keys
[S1] to [S14]). Terms already in `i18n/glossary.yaml` are marked "glossary". "Verified" names
the source and the passage; "to verify" stays where no recognised source could be reached, with
the reason; where a recognised source uses a different term, the replacement is proposed and the
previous term is kept in the note. Names in the interface were not changed by this review; the
maintainer's terminology decisions a to c of 2026-11-08 (see "Decisions") are applied in the
rows below.

| Term | Name in the interface | Italian equivalent | Candidate source | Status |
| --- | --- | --- | --- | --- |
| Free cash flow to the firm (FCFF) | `dcf.fcff` | flusso di cassa operativo disponibile (FCFF) | CFA Institute curriculum (equity valuation); Koller et al., *Valuation* | English verified: [S1] formulas and Summary (FCFF discounted at the weighted average cost of capital); [S3] definition. Italian: glossary; the OIV text [S11] 21.3 says "flussi di cassa di tipo asset side (o unlevered)", the glossary term itself is not found there: to verify on the final PIV |
| Free cash flow to equity (FCFE) | `dcf.fcfe` | flusso di cassa disponibile per gli azionisti (FCFE) | CFA Institute curriculum; Damodaran | English verified: [S1] formulas (FCFE discounted at the required rate of return on equity). Italian: glossary; the OIV text [S11] 21.2 says "flussi di cassa disponibili per i soci": proposed for the maintainer, glossary unchanged |
| Explicit forecast period | `stages` | periodo di previsione esplicita | Koller et al.; OIV, Principi Italiani di Valutazione (PIV) | Verified: [S5] IVS 103 A20.09 "explicit forecast period"; Italian [S11] annex to 20.2 "periodo di previsione esplicita" |
| Stage (high growth, transition, stable growth) | `stages[].periods` | fase (di crescita elevata, di transizione, di crescita stabile) | Damodaran, multi-stage DCF models | English verified: [S2] "three stage FCFE model", [S3] Illustration 15.3, [S4] "high growth", "transition period", "stable growth"; [S1] "Three-stage models". Italian to verify: the OIV text [S11] uses "fasi" only for the stages of the valuation process |
| Constant growth | `constant_growth` | crescita costante | Damodaran | English verified: [S1] "a constant growth rate in each stage"; [S5] IVS 103 A20.22(a) "Gordon growth model/constant growth model". Italian to verify: not found in [S11], which speaks of "tasso di crescita dei flussi oltre l'orizzonte di piano" (16.9) |
| Growth declining in linear increments (transition period) | `linear_decline`, `from_growth`, `to_growth` | riduzione lineare della crescita | Damodaran (transition period) | Verified: [S2] growth "drops in linear increments" (Illustration 14.5); [S3] Illustration 15.3 adjusts growth "to stable growth levels in linear increments"; [S4] uses the same wording for the cost of capital ("drops in linear increments"). Note: previous term "linear fade of growth" (`linear_fade`); "fade" is used by [S4] for excess returns, not for growth. Renamed to `linear_decline` and Italian "riduzione lineare della crescita" by terminology decision a |
| Base-year flow | `base_flow` | flusso dell'anno base | Damodaran | English verified: [S4] chapter 15, Gerdau example, "Base year numbers"; [S2] uses "most recent year". Italian to verify |
| Nominal terms, real terms | `cash_flow_terms`, `discount_rate_terms`: `nominal`, `real` | in termini nominali, in termini reali (a prezzi correnti, a prezzi costanti) | Eurostat (current and constant prices); Koller et al. (inflation) | Verified: [S5] IVS 103 A20.05(c) "real cash flow does not consider inflation whereas nominal cash flows include expectations regarding inflation"; Italian [S11] 16.7 "in termini nominali oppure in termini reali". The parenthesis (prezzi correnti, prezzi costanti) is to verify: no Eurostat glossary page could be reached in this session |
| Expected inflation | `inflation`, `terminal_inflation` | inflazione attesa | European Central Bank | Verified: [S14] "inflation expectations", "expected inflation"; Italian [S13] QEF 578 "l'inflazione attesa"; Banca d'Italia also uses "aspettative di inflazione" [S13] |
| Fisher relation | (conversion) | relazione di Fisher | SPEC-0002 R4 | verified in SPEC-0002 |
| Operating taxes (taxes on EBIT) | `notional_tax_rate`, `operating_taxes` | imposte figurative (teoriche) sul reddito operativo | Koller et al. ("operating taxes"); PIV | To verify. The chapter of Koller et al. that defines operating taxes (ch. 11) is behind a paywall; [S1] and [S3] write the quantity as EBIT × (1 − tax rate) without naming it; "imposte figurative" and "imposte teoriche" are not found in [S11] |
| EBIT | `ebit` | reddito operativo (EBIT) | IFRS practice; CFA Institute curriculum | English verified: [S1] "earnings before interest and taxes (EBIT)". Italian to verify: the closest statutory subtotal is "Differenza tra valore e costi della produzione (A-B)" [S9] para. 41, which is not identical to EBIT |
| Depreciation and amortisation | `depreciation_and_amortisation` | ammortamenti | IAS 16, IAS 38 | Verified: [S8] IAS 16 and IAS 38 amendment "Clarification of Acceptable Methods of Depreciation and Amortisation", Italian "Chiarimento sui metodi di ammortamento accettabili"; [S9] item B10 "Ammortamenti e svalutazioni" (para. 72 to 74) |
| Capital expenditure | `capital_expenditure` | investimenti in immobilizzazioni (capex) | CFA Institute curriculum | English verified: [S3] "FCFF = EBIT (1 - tax rate) + Depreciation - Capital Expenditure - Working Capital"; [S1] uses FCInv (fixed capital investment) for the same quantity. Italian verified: [S10] Appendix A, Schema 1, investing activities "Immobilizzazioni materiali (Investimenti)" |
| Change in net working capital | `change_in_net_working_capital` | variazione del capitale circolante netto | CFA Institute curriculum | glossary (net working capital). English verified: [S3] Illustration 15.7 "Change in Working Capital"; [S1] uses WCInv. Italian verified: [S10] Schema 1 heading "Variazioni del capitale circolante netto" |
| Interest expense | `interest_expense` | oneri finanziari | glossary (financial charges) | Italian verified: [S9] item C17 "Interessi e altri oneri finanziari" (para. 93, 98). English to verify: [S1] shows only the symbol "Int" in "FCFE = FCFF – Int(1 – Tax rate) + Net borrowing"; the spelled-out term is in the full reading, not reachable |
| Net borrowing | `net_borrowing` | variazione netta dei debiti finanziari | CFA Institute curriculum (FCFE) | English verified: [S1] "Net borrowing". Italian to verify: [S10] lists "Accensione finanziamenti" and "Rimborso finanziamenti" separately; no single term found |
| Debt-like items (debt equivalents) | `debt_like_items` | debt-like items (passività assimilabili al debito) | Koller et al. ("debt equivalents") | English verified: [S12] "debt equivalents like unfunded pension liabilities"; [S5] IVS 200 130.10 "debt equivalent securities", 130.13 "debt-like securities". Italian to verify |
| Non-operating assets | `non_operating_assets` | attività non operative (surplus asset) | Koller et al. | glossary. English verified: [S1] Summary "Non-operating assets, such as excess cash and marketable securities"; [S5] IVS 200 120.04; [S12] "nonoperating assets". Italian to verify: not found in [S11] |
| Non-controlling interests (minority interests) | `non_controlling_interests` | partecipazioni di minoranza | IFRS 10, Appendix A | Verified: [S6] IFRS 10 Appendix A "Equity in a subsidiary not attributable, directly or indirectly, to a parent"; Italian [S7] IAS 27 para. 4 (same definition) "La partecipazione di minoranza è il patrimonio netto di una controllata non attribuibile, direttamente o indirettamente, ad una controllante". Note: previous Italian "interessenze di minoranza (patrimonio netto di terzi)"; "patrimonio netto di terzi" is common practice but was not found on an official source. Italian "partecipazioni di minoranza" confirmed by terminology decision b |
| From enterprise value to equity value | `bridge` | passaggio dall'enterprise value all'equity value | Koller et al. | Replacement proposed. [S12] ch. 16 "Moving from Enterprise Value to Value per Share": "subtract all nonequity claims from enterprise value"; [S5] IVS 200 130.01 and 130.05. Note: previous term "equity bridge", not found on a recognised source. In [S12] enterprise value already includes nonoperating assets ("add nonoperating assets to the value of core operations"); by terminology decision c this spec follows [S12]: `value_of_operations` is the value of core operations and `enterprise_value` = `value_of_operations` + non-operating assets (R23). Italian: [S11] 21.3 "capitale investito lordo (enterprise value)" and 16.8 "capitale netto (equity value)"; the phrase itself is to verify |
| Value of operations (value of core operations) | `value_of_operations` | value of operations (valore delle attività operative) | Koller et al. | English: [S12] "add nonoperating assets to the value of core operations" (terminology decision c). Italian: glossary (`i18n/glossary.yaml`, "value of operations (valore delle attività operative)"; "enterprise value" is rendered there as "enterprise value (valore delle attività operative più le attività non operative)", consistent with decision c); updated on 2026-12-23, issue #539 |
| Terminal discounting time | `terminal_discount_time`: `horizon`, `mid_period` | momento di attualizzazione del valore terminale | Practice (mid-year convention) | To verify. [S5] mentions a "mid-period adjustment" only for intangible assets (IVS 210 100.06(g)); no recognised source reached states when the terminal value is discounted under mid-period timing |
| Normalised flow | `normalised_next_flow` | flusso normalizzato | PIV | Partly verified. Italian [S11] 16.3 "risultato economico normalizzato" and 16.4 "normalizzazione dei risultati aziendali attesi" (income method). English: [S5] IVS 103 A20.10 uses "stabilised level of growth and profits", not "normalised". To verify on the final PIV |

Sources consulted on 2026-11-08:
- [S1] CFA Institute, "Free Cash Flow Valuation", Refresher Reading, 2025 curriculum: formulas
  for FCFF and FCFE, discount rates, single-, two- and three-stage models, Summary.
  https://www.cfainstitute.org/insights/professional-learning/refresher-readings/2025/free-cash-flow-valuation
- [S2] A. Damodaran, *Investment Valuation*, 2nd edition, chapter 14 (free cash flow to equity
  models), section "III. The E-Model - A Three Stage FCFE Model", Illustration 14.5 (Tsingtao
  Breweries). https://pages.stern.nyu.edu/~adamodar/pdfiles/valn2ed/ch14d.pdf
- [S3] A. Damodaran, *Investment Valuation*, 2nd edition, chapter 15 "Firm Valuation: Cost of
  Capital and APV Approaches": FCFF definition, Illustration 15.3 (Amgen, Table 15.6),
  Illustration 15.7 (Boeing). https://pages.stern.nyu.edu/~adamodar/pdfiles/valn2ed/ch15.pdf
- [S4] A. Damodaran, *Investment Valuation*, 3rd edition, chapter 15 "Firm Valuation: Cost of
  Capital and Adjusted Present Value Approaches", Illustration 15.3 (Amgen, 2009) and base year
  of Gerdau; and "Closure in Valuation: Estimating Terminal Value" (p. 17 and 18).
  https://pages.stern.nyu.edu/~adamodar/pdfiles/val3ed/c15.pdf,
  https://pages.stern.nyu.edu/~adamodar/pdfiles/papers/termvalue.pdf
- [S5] IVSC, International Valuation Standards effective 31 January 2025 (redline edition
  distributed by ICAEW): IVS 103 Appendix A20 (A20.05, A20.09, A20.10, A20.22, A20.23), IVS 200
  (120.04, 130.01, 130.05, 130.10, 130.13), IVS 210 (100.06).
  https://icaew.com/-/media/corporate/files/technical/corporate-finance/valuation/ivs-effective-31-january-2025-redline-edition.ashx
- [S6] IFRS 10 *Consolidated Financial Statements*, Appendix A, as adopted by Commission
  Regulation (EU) No 1254/2012. https://legislation.gov.uk/eur/2012/1254/annex/2020-01-31
- [S7] Commission Regulation (EC) No 494/2009 (IAS 27 as amended in 2008), Italian text, OJ L 149,
  12.6.2009, paragraph 4. https://fondazioneoic.eu/wp-content/uploads/2024/09/Reg_494_2009.pdf
- [S8] Commission Regulation (EU) 2015/2231 (amendments to IAS 16 and IAS 38), Italian text,
  OJ L 317, 3.12.2015, https://fondazioneoic.eu/wp-content/uploads/2024/09/Reg_2231_20151.pdf;
  IFRS Foundation, project "Clarification of Acceptable Methods of Depreciation and
  Amortisation",
  https://www.ifrs.org/projects/completed-projects/2014/clarification-of-acceptable-methods-of-depreciation-and-amortisation/
- [S9] OIC 12 "Composizione e schemi del bilancio d'esercizio" (December 2016, amended up to
  18 March 2024), paragraphs 41, 72 to 74, 93, 98.
  https://www.fondazioneoic.eu/wp-content/uploads/2026/01/2016-12-OIC-12-Composizione-e-schemi-del-bilancio.pdf
- [S10] OIC 10 "Rendiconto finanziario" (August 2014), Appendix A, Schema 1 (indirect method).
  https://www.fondazioneoic.eu/wp-content/uploads/2024/09/2014-08-05-OIC-10-Rendiconto-finanziario.pdf
- [S11] OIV, Principi Italiani di Valutazione, Parte Prima, exposure draft of 20 March 2013,
  paragraphs 16.3, 16.4, 16.7, 16.8, 16.9, 21.2, 21.3 and annex to 20.2. The final PIV text
  (2015, 2026 edition) is not publicly accessible; terms marked as verified on [S11] should be
  rechecked on the final text.
  https://www.dirittobancario.it/wp-content/uploads/sites/default/files/allegati/principi_italiani_di_valutazione_piv_-_exposure_draft.pdf
- [S12] T. Koller, M. Goedhart, D. Wessels (McKinsey & Company), *Valuation*, 7th edition, Wiley,
  2020, chapter 16 "Moving from Enterprise Value to Value per Share" (publisher preview).
  https://www.oreilly.com/library/view/valuation-7th-edition/9781119610885/c16.xhtml
- [S13] Banca d'Italia, Questioni di Economia e Finanza n. 578, A. Di Iorio and M. Fanari,
  "Tassi di inflazione di break-even: il caso italiano", September 2020,
  https://www.bancaditalia.it/pubblicazioni/qef/2020-0578/index.html; Banca d'Italia, "Indagine
  sulle aspettative di inflazione e crescita, 4° trimestre 2025", 14 January 2026,
  https://www.bancaditalia.it/pubblicazioni/indagine-inflazione/2025-indagine-inflazione/12/index.html
- [S14] ECB Blog, U. Baumann et al., "How euro area firms' inflation expectations affect their
  business decisions", 4 July 2024.
  https://www.ecb.europa.eu/press/blog/date/2024/html/ecb.blog240704~a2363df64d.en.html

## Decisions (maintainer, 2026-11-08)
The maintainer approved this spec on 2026-11-08 and resolved every open question of the draft
with the recommended answer, as recorded below, together with three terminology decisions from
the source verification.

- [x] **1. Method ids and versions.** `dcf.fcff` version 3 (enterprise basis), new `dcf.fcfe`
      version 1 (equity basis) and new `dcf.free_cash_flows` version 1 (build-up), on one shared
      engine. The polymorphic `dcf.value` is not introduced. The `dcf.fcff` version 2 golden
      cases are migrated to version 3 or retired as an approved numerical change (see "Recorded
      approval of the numerical change"). Reasons: one tool per basis gives field names that
      cannot be confused (`wacc` versus `cost_of_equity`) and simpler schemas for agents;
      nothing is released and `dcf.fcff` is Preview.
- [x] **2. Stages.** One to three explicit stages of given length, always followed by a
      terminal value; a finite last phase uses `tv.limited_horizon`. Amended by Decision 24:
      the terminal value may be given as an amount (`given`) or omitted (`none`, the default).
- [x] **3. Growth choice.** A required `projection` per stage (`given`, `constant_growth`,
      `linear_decline`), no default, never a boolean. Amended by Decision 24: `given` is the
      default for a stage with `flows` or `lines`.
- [x] **4. Linear decline step.** g_k = g_from + (g_to − g_from) × k / m: g_from is the growth
      before the stage and g_to is reached in the last period ("from 10% to 3% over 5 years":
      8.6, 7.2, 5.8, 4.4, 3.0), as in [S3] Illustration 15.3.
- [x] **5. Nominal and real.** A mismatch without inflation is refused (`FM-E024`); with
      inflation only the discount rates are converted to the terms of the flows, by the exact
      Fisher relation; flows are never converted.
- [x] **6. Timing.** `timing` is required; under mid-period the terminal discounting time
      (`horizon` or `mid_period`) is required, with a warning for an exit multiple or a
      liquidation discounted at N − 0.5. Amended by Decision 24: `timing` defaults to
      `end_of_period`; the terminal discounting time is required only when a terminal value
      is discounted.
- [x] **7. Taxes on EBIT.** Exactly one of a tax rate on EBIT or per-period tax amounts.
- [x] **8. Negative EBIT.** Required choice: `credit` (taxes = rate × EBIT) or `zero` (no tax);
      no default; tax loss carry-forwards out of scope.
- [x] **9. Equity basis.** `dcf.fcfe` refuses a net financial position (`FM-E019`) and accepts
      non-operating assets, debt-like items and non-controlling interests; the bridge stays a
      reusable type inside the core, and a standalone method is decided with the market
      multiples spec (M4).
- [x] **10. Error codes.** New `FM-E024` (terms of flows and rates differ without inflation) and
      `FM-E025` (counts and base flow); `FM-E019` widened to the equity basis of the bridge.
- [x] **11. Scope.** The one-stage method and the sensitivity grid are dropped (covered by
      `tv.gordon`, `tvm.perpetuity` and `analysis.sensitivity`); dated periods with a stub, the
      dividend basis and the linear decline of the discount rate are deferred as additive
      options of version 3; the stub needs its own roadmap task.
- [x] **12. Golden sources.** Every case uses the 50-digit reference; in addition: Damodaran,
      *Investment Valuation*, 2nd edition, chapter 15, Illustration 15.3 (Amgen, three-stage,
      compared at the published precision) and Illustration 15.7 (Boeing, FCFF build-up,
      starting from the published EBIT (1 − tax rate) and recording the 1,139.45 versus 1,138
      discrepancy in the golden file). The source analysis that supported the choice follows.
      Tolerances accepted by the maintainer on 2026-11-08: the Amgen case is compared within 2
      on the published present value of the explicit period, value of the operating assets and
      equity value (`damodaran-amgen-published-values.yaml`) and within 20 on the published
      terminal value (`damodaran-amgen-published-terminal-value.yaml`), because the published
      figures come from rounded printed inputs; the golden files decompose the differences.
- [x] **13. Terminal rate with one discount rate.** The single discount rate is used for the
      terminal value and no separate terminal rate is accepted; with rates per period, a
      terminal rate is required.
- [x] **14. Amendment to R3 and R4, approved by the maintainer on 2026-11-08 (issue #38).**
      (a) In a period where the `zero` treatment applies (EBIT negative, taxes computed from a
      rate), the interest tax shield is zero: the interest expense is subtracted in full,
      FCFE_t = FCFF_t − interest expense_t + net borrowing_t. This is the net-income route of
      the CFA Institute curriculum and Damodaran (FCFE = net income + D&A − capex − ΔNWC + net
      borrowing, with no tax on a negative pre-tax income), so in those periods the FCFE does
      not depend on the route (clarification of wording, 2026-11-08). With `credit`, and in periods with a positive or zero EBIT, R3 is unchanged: the
      shield is interest expense × t, also when EBIT is lower than the interest expense.
      (b) R29 interpretation: the choice between a tax rate (`notional_tax_rate`) and tax
      amounts (`operating_taxes` in every period) is expressed by which fields are present, as
      the rate forms of `loans.*` and the flow choice of `tv.gordon`. It satisfies R29: the
      choice is explicit (exactly one form, `FM-E001` otherwise), has no default, is not a
      boolean, and a later form can be added as a new field without breaking existing inputs.
- [x] **15. H-model with a normalised flow** (approved by the maintainer on 2026-11-08). The
      normalised flow of `tv.h_model` is given at N: a normalised base flow CF_N replaces the
      last explicit flow and the standard Fuller-Hsia formula applies, with no conversion from
      N + 1. The first terminal flow of the H-model is therefore the last explicit flow
      (`last_flow_grown`) or a normalised base flow at N (`normalised_base_flow`), stated in
      `explain.conventions` and in the schema. Amends R20.
- [x] **16. Rate of the half-period shift** (approved by the maintainer on 2026-11-08). A
      terminal value discounted at N − 0.5 uses the terminal rate r_T for the half period:
      PV_TV = TV × DF_N × (1 + r_T)^0.5. With one discount rate r_T = r_N and nothing changes;
      with rates per period the terminal rate (`terminal_wacc`) applies. Amends R21 and AC12.
- [x] **17. Limited horizon discounted at N − 0.5** (approved by the maintainer on
      2026-11-08). Under mid-period timing, `tv.limited_horizon` discounted at N − 0.5 carries
      the same warning as an exit multiple and a liquidation: its residual value is a price at a
      date. Amends R21.
- [x] **18. Terminal inflation with one inflation** (approved by the maintainer on
      2026-11-08). `terminal_inflation` next to a single `inflation` is refused with `FM-E001`
      naming both fields: one inflation applies to every period and to the terminal phase.
      Consistent with Decision 13 for the terminal discount rate. Applies to R16.
- [x] **19. Inflation at or below -1** (approved by the maintainer on 2026-11-08). An expected
      inflation at or below -1 is `FM-E003` (rate out of range), naming its JSON pointer: the
      same code that `rates.real_nominal` returns for the same value, so that one condition has
      one code across the library. Applies to R16 and R27.
- [x] **20. Readings of R17 confirmed** (approved by the maintainer on 2026-11-08). (a) No
      growth is restated for the terminal techniques that state no perpetual growth
      (`tv.exit_multiple`, `tv.limited_horizon`, `tv.liquidation`); the growth implied by an
      exit multiple is an output of the technique, not restated; a convention says that none is
      restated. (b) The warning for a perpetual growth below inflation uses the inflation of the
      terminal phase (`inflation`, or `terminal_inflation`), since the perpetual growth applies
      after N. (c) No warning is reported with real flows: the restated nominal growth is
      reported only.
- [x] **21. Measurement basis of the bridge claims** (approved by the maintainer on
      2026-11-08, issue #44). (1) Each debt-like item and each non-controlling interest states
      its `measurement_basis`, a required enumeration `MeasurementBasis`: `book_value` (book
      value per the accounts), `market_value` (quoted market price), `fair_value` (fair value as
      defined by IFRS 13), `present_value` (present value of the obligation, such as unfunded
      pensions or provisions), `other`; with an optional free-text `basis_note`; `other` without
      a non-empty `basis_note` is refused (`FM-E001`, pointer to the note, the fix states what
      to write). The basis and the note are echoed in `explain`, never used in the calculation.
      (2) Non-operating assets keep the shape of tv::Line in dcf.fcff version 3; a required
      measurement basis for them is added at the next version of dcf.fcff (planned with dated
      periods, issue #167), because adding it now would break the v3 schema or change the shared
      tv::Line type. Approved by the maintainer on 2026-11-08. (3) Negative non-controlling
      interests stay refused (R25, "zero or more"); no duplicate-label warning between the
      bridge claims and the net financial position: double counting is covered in the
      documentation only (R25, SPEC-0007 R6, the engine does not choose the items). Amends R25 and "Interfaces".
- [x] **22. Interest tax shield limited to the taxable income under `zero`** (approved by the
      maintainer on 2026-11-08, issue #198; amends Decision 14). Under the `zero` treatment the
      interest tax shield is limited to the taxable income available:
      shield_t = t × min(interest expense_t, max(EBIT_t, 0)), so the total taxes,
      t × max(EBIT_t, 0) − shield_t, never fall below zero. Rationale: under `zero` no tax credit
      arises on a pre-tax loss; when EBIT is positive but below the interest, the deduction is
      limited to EBIT, which is the net-income route with no tax on a negative pre-tax income
      (Damodaran, *Investment Valuation*, 2nd edition, chapter 14), consistent with the meaning
      of the `zero` treatment. Under `zero` the FCFE therefore equals the net-income route in
      every period, not only in the periods with a negative EBIT. The `credit` treatment and
      the amounts form are unchanged (shield = t × interest expense). The sentence of Decision 14
      "in periods with a positive or zero EBIT, R3 is unchanged: the shield is interest expense
      × t, also when EBIT is lower than the interest expense" now holds for `credit` only. This
      is a numerical change of `dcf.free_cash_flows`, version 1 to version 2; `dcf.fcff` is
      unaffected because the FCFF excludes the interest. The maintainer approved changing the
      expected values of exactly one existing golden case,
      `tests/golden/dcf.free_cash_flows/positive-ebit-below-interest.yaml` (EBIT 30, interest
      50: interest after taxes 38.00 to 42.80, FCFE −12.20 to −17.00). `dcf.fcfe` applies the
      rule from its first version. Found by the numerical audit of #165.
- [x] **23. Value driver on the equity basis** (approved by the maintainer on 2026-11-08, issue
      #165). NOPAT and RONIC are firm-level (asset side) quantities, so the value driver formula
      TV_N = NOPAT_{N+1} × (1 − g / RONIC) / (r − g) is not accepted practice on the equity
      basis: inside `dcf.fcfe`, `tv.value_driver` is refused with `FM-E019`, naming the field
      and the fix (`tv.gordon` with a normalised next flow, or an exit multiple on earnings or
      book value). An equity variant (net income and return on equity) may be added later as a
      new technique or a new version. Amends R19 and AC11.
- [x] **24. A DCF from a vector of cash flows, with documented defaults** (Approved by the
      maintainer on 2026-11-08, issue #197). `dcf.fcff` and `dcf.fcfe` work with only a vector
      of cash flows and a discount rate, so that an analyst or an agent can pass flows read from
      a document directly: the minimal input is
      `{"stages": [{"flows": [...]}], "wacc": "0.09"}`. Principle: simple and intuitive for
      agents and humans, stable, aligned with financial practice; fewer features done well.
      Documented defaults, resolved once in the shared engine (the `dcf_input!` macro and the
      engine), each reported in `explain.conventions` as a default and listed in
      `meta.defaults_applied` (field pointer, value, one-line reason); explicit inputs always
      prevail and produce no entry (R31):
      (a) the `projection` of a stage with `flows` or `lines`: `given`;
      (b) the `periods` of a `given` stage: the number of its flows or lines (when both are
      given they must match: `FM-E025` as before);
      (c) `cash_flow_terms` and `discount_rate_terms`: `nominal`; when one of them took the
      default and the terms differ without inflation, the `FM-E024` message says so and names
      the field to give;
      (d) `timing`: `end_of_period`;
      (e) `terminal`: `none`, the value covers the given flows only (holding period equal to
      the number of flows; an exit value can be included in the last flow, or given as a
      terminal value), with a warning that no terminal value is included; the terminal value,
      its present value and the terminal value weight are zero.
      Terminal options: a technique (`tv.*`), a terminal value given by the analyst
      (`{"given": {"value": "<amount>"}}`: an amount at N on the basis of the DCF, enterprise
      for `dcf.fcff`, equity for `dcf.fcfe`, in the terms of the cash flows, discounted as a
      technique's value, DF_N or the half-period shift; any sign, a negative amount such as a
      decommissioning cost is reported as a warning), or `none`. The terminal rate is needed
      only when it is used (a technique, or the half-period shift of a given value); otherwise
      a terminal rate and a terminal inflation are refused, and with `none` a terminal
      discounting time too.
      `meta.input_hash` is computed on the input with the defaults filled in, so that equal
      results have equal hashes; `meta.defaults_applied` is omitted when no default applies,
      for every method. The change is additive to `dcf.fcff` version 3 and `dcf.fcfe`
      version 1 (required fields become optional; existing inputs give byte-identical
      results). Amends R6, R12, R14, R15, R19, R21, R29, Decisions 2, 3 and 6, "Interfaces" and
      the conventions table; adds R31 and AC16. The approval extends to exactly one existing
      golden case (see "Recorded approval of the numerical change").
      Recorded with the code review and the numerical audit of #197 (2026-11-08), within the
      decision: an explicit `null` for a field with a default is refused (`FM-E001`, leave the
      field out to use the default, or give a value; superseded by SPEC-0014 R1 and R2,
      2026-11-28: an explicit `null` reads as absent and takes the default); a terminal discounting time with the
      default timing names the default in the message; a `given` terminal value discounted at
      N − 0.5 carries the warning of an amount stated at a date ("given: the analyst's
      terminal value at the horizon N"), as an exit multiple, a liquidation and a limited
      horizon do; with `none` the discounting time and factor are `null`.
- [x] **25. Net financial position not given in `dcf.fcff`** (approved by the maintainer on
      2026-11-09, issue #261; ADR 0014, maintainer decision 2 and guidelines G2, G3 and G10:
      a missing input is never a silent zero). The DCF is always computed, best effort. When
      `net_financial_position` is absent, `dcf.fcff` keeps subtracting zero, but as a
      documented default: (a) the description of the field in the schema states the default;
      (b) `meta.defaults_applied` lists it (field `/net_financial_position`, value `"0"`,
      reason "net financial position not given"), and its "default:" convention comes first,
      as for every default (R31); (c) a convention starting with "warning:" states that no net
      financial position was given, so the equity value equals the enterprise value (less the
      debt-like items and non-controlling interests, when some are given). It replaces the
      convention "net financial position: none given". A net financial position given, even
      with every amount zero, is a true zero: no default entry and no warning. No number
      changes: `equity_value` and `bridge.equity_value` keep their values, and
      `bridge.net_financial_position` stays `null` when none is given (it echoes the input).
      The input is not rewritten with the default, so `meta.input_hash` is unchanged; a given
      zero is not an equivalent of the default, because it carries no warning. The schema
      carries no `default` keyword for the field, as for the other defaults of Decision 24:
      the field is a structure, a `default` of `0` would not validate against it, and a
      client that inserts schema defaults would send a given zero and suppress the warning.
      The schema change is documentation only, additive to `dcf.fcff` version 3
      (`scripts/schema_snapshots.py`); the version stays 3, because neither a number nor the
      input contract changes. `dcf.fcfe` is unaffected: it refuses a net financial position
      (R24, Decision 9) and its equity value comes from the FCFE, which already reflect the
      debt. `dcf.free_cash_flows` has no bridge. No existing golden case changes. Against
      the default admission tests of ADR 0014 G3: practice and acceptance are the maintainer's
      decision 2 of that ADR; the default is reported (schema description and
      `meta.defaults_applied`) and warned, since it determines the equity value. The schema
      `default` keyword is absent, which G3 allows. G10.2 holds: the equity value always rests
      on the flows and the rate given. In `meta.defaults_applied` the `value` of this entry is
      the amount subtracted, not a value to write in the field. Amends R23, R31 and the
      conventions table.

Terminology decisions from the source verification:
- [x] **a.** The projection option `linear_fade` is renamed `linear_decline` everywhere
      (Damodaran: growth declining "in linear increments"); Italian "riduzione lineare della
      crescita".
- [x] **b.** Italian term for non-controlling interests: "partecipazioni di minoranza".
- [x] **c.** Outputs of the FCFF basis: `value_of_operations` (present value of the explicit
      FCFF plus the terminal value), `enterprise_value` = `value_of_operations` + non-operating
      assets (as in Koller et al. [S12]), `equity_value` = `enterprise_value` − net financial
      position − debt-like items − non-controlling interests. FCFE basis: `equity_value` =
      present value of the FCFE and the terminal value + non-operating assets − debt-like items
      − non-controlling interests. Applied in R22 to R24, AC13, AC15 and "Interfaces".

### Recorded approval of the numerical change
The maintainer approved on 2026-11-08 the `numerical-change` and `breaking-change` of `dcf.fcff`
version 2 to version 3: the version 2 golden cases in `tests/golden/dcf.fcff/` are migrated to
the version 3 input (with identical expected values, the version 2 `enterprise_value` compared
with the version 3 `value_of_operations`, AC15) or retired, in the implementation pull request.
Expected values of other golden cases are not changed.

On 2026-11-08 the maintainer also approved the migration of the seven `analysis.*` golden cases
whose inner method is `dcf.fcff`, with every expected number identical:

| File | What changed |
| --- | --- |
| `tests/golden/analysis.goal_seek/dcf-implied-discount-rate.yaml` | inner input in version 3 form; variable `/discount_rate` → `/wacc` |
| `tests/golden/analysis.goal_seek/no-convergence.yaml` | inner input in version 3 form; variable `/discount_rate` → `/wacc` |
| `tests/golden/analysis.goal_seek/target-not-bracketed.yaml` | inner input in version 3 form; variable `/discount_rate` → `/wacc` |
| `tests/golden/analysis.scenarios/dcf-three-cases.yaml` | inner input in version 3 form; override pointers renamed to the version 3 fields |
| `tests/golden/analysis.sensitivity/wacc-g-5x5.yaml` | inner input in version 3 form; rows `/wacc`, columns `/terminal/tv.gordon/growth` |
| `tests/golden/analysis.sensitivity/wacc-one-way.yaml` | inner input in version 3 form; rows `/wacc` |
| `tests/golden/analysis.tornado/dcf-four-drivers.yaml` | inner input in version 3 form; the four variables, and the four expected ranking variables, renamed to `/wacc`, `/terminal/tv.gordon/growth`, `/net_financial_position/gross_debt`, `/stages/0/flows/0` |

In every file the inner input is one given stage, one rate (`wacc`), nominal terms, end-of-period
timing, `tv.gordon` on the last flow grown and a net financial position equal to the previous
`net_debt`; the output pointers are unchanged.

On 2026-11-08 the maintainer approved the `numerical-change` of `dcf.free_cash_flows` version 1
to version 2 (Decision 22, issue #198) and the change of the expected values of exactly one
existing golden case:

| File | What changed |
| --- | --- |
| `tests/golden/dcf.free_cash_flows/positive-ebit-below-interest.yaml` | `interest_after_taxes` 38.00 → 42.80, `free_cash_flow_to_equity` and `free_cash_flows_to_equity/0` −12.20 → −17.00; new expected `interest_tax_shield` 7.20; description and source updated |

On 2026-11-08 the maintainer approved, for Decision 24 (issue #197), the replacement of
exactly one existing golden case, whose input becomes valid under the default timing:

| File | What changed |
| --- | --- |
| `tests/golden/dcf.fcff/error-timing-missing.yaml` (removed) → `tests/golden/dcf.fcff/error-terminal-discount-time-without-timing.yaml` (new) | Old input: one given stage of 2 periods (100, 110), nominal terms, `wacc` 0.10, `tv.gordon` growth 0.02 on the last flow grown, no `timing`; old expected `FM-E001` (timing required). New input: the same with `terminal_discount_time: horizon` and still no `timing`; expected `FM-E001` (the default timing `end_of_period` refuses a terminal discounting time) |

Every other golden case keeps its input and expected values.

### Source analysis for Decision 12
Candidates found on 2026-11-08 and approved as recorded in Decision 12:
- Three-stage model: Damodaran, *Investment Valuation*, 2nd edition, chapter 15,
  Illustration 15.3 (Amgen, May 2001), Table 15.6,
  https://pages.stern.nyu.edu/~adamodar/pdfiles/valn2ed/ch15.pdf. Inputs ($ million):
  adjusted after-tax EBIT 1,454; years 1 to 5 growth 13.08%, reinvestment rate 56.27%, cost
  of capital 10.76%; years 6 to 10 growth 11.46%, 9.85%, 8.23%, 6.62%, 5.00% ("linear
  increments"), reinvestment rate 50.01% down to 25.00%, cost of capital 10.38%, 10.00%,
  9.62%, 9.24%, 8.86%; stable growth 5%, reinvestment rate 25%, cost of capital 8.86%.
  Published results: FCFF years 1 to 10 of 719, 813, 919, 1,040, 1,176, 1,498, 1,851, 2,226,
  2,611, 2,991; FCFF in year 11 of 3,140; terminal value in year 10 of 81,364; value of the
  operating assets 39,161; plus cash and marketable securities 2,029, minus debt 323, equity
  value 40,867. An independent recomputation from the printed rates gives 8,328 for the
  explicit period (published 8,327), 81,368 for the terminal value and 39,168 for the
  operating assets: the differences come from the rounding of the printed rates, so the golden
  case matches at the published precision only. The transition growth rates follow Decision 4.
  The FCFF comes from a reinvestment rate, not from a line build-up, and the cost of capital
  changes every period, so the case exercises `given` flows with rates per period and a Gordon
  terminal value. A second candidate on the equity basis, not required by Decision 12:
  chapter 14, Illustration 14.5 (Tsingtao Breweries, three-stage FCFE, value per share
  CY 7.04), https://pages.stern.nyu.edu/~adamodar/pdfiles/valn2ed/ch14d.pdf.
- FCFF build-up from EBIT: Damodaran, *Investment Valuation*, 2nd edition, chapter 15,
  Illustration 15.7 (Boeing), same URL. Published figures ($ million): EBIT 1,753, tax rate
  35%, EBIT (1 − tax rate) 1,138, plus depreciation and amortisation 1,517, minus capital
  expenditures 1,584, minus change in working capital (105), FCFF 1,176. The arithmetic from
  EBIT (1 − tax rate) to FCFF is exact; 1,753 × 0.65 = 1,139.45, so the printed 1,138 implies
  an EBIT of about 1,751: the golden case starts from the published EBIT (1 − tax rate) and
  records the discrepancy (Decision 12). No CFA Institute worked example with numbers could be
  reached: the public refresher reading [S1] contains formulas only.

## Open questions
None: every question of the draft was resolved by the maintainer on 2026-11-08 (see
"Decisions (maintainer, 2026-11-08)").

## Amendment of 2026-12-23 — Warning when the interest tax shield is limited (issue #216)

Status: **Approved** by the maintainer on 2026-12-23 (in chat), Decision 26: open questions B1 to B5 decided as recommended. The text above stays
Approved. This amendment adds R32 to R36 and acceptance criteria AC17 to AC25 (R36 and AC25 by
the maintainer's decision of 2026-12-23 that Decision 26 includes, "Decision 26: rates per
period" in R36). It changes no
number: no method version changes. It is written against `dcf.fcfe` version 3 and
`dcf.free_cash_flows` version 3 (the build-up of Decision 22). Commit scope: `dcf`. Roadmap
task: issue #216 in the M2 epic "Free cash flows" (issue #37, `roadmap/roadmap.yaml`), which
gains `spec: "0001"` with this amendment.

### Problem
Decision 22 limits the interest tax shield under the `zero` treatment to the taxable income
available: S_t = t × min(I_t, max(EBIT_t, 0)). The numerical audit of #198 found the
consequence: the discount rate an analyst gives usually rests on a full shield in every period.
A WACC with an after-tax cost of debt Kd × (1 − t) (SPEC-0003 R4, R5) and a cost of equity from
a beta relevered with Hamada's formula, β_L = β_U [1 + (1 − t) D/E] (SPEC-0003 R2), both apply
t to the whole interest every year. In a period where the shield is limited, the flows and the
rate rest on two different tax benefits of debt, and the value is overstated for that period.

On `main` the limit is reported only as text in `explain.conventions` ("interest tax shield
limited to the taxable income in period n ..." and "no interest tax shield in period n ...",
`dcf/free_cash_flows.rs`), and the consistency note is on the methodology pages of
`dcf.free_cash_flows` and `dcf.fcff` but not on that of `dcf.fcfe`. An agent that reads
`diagnostics.warnings`, as the warning reference asks, is not told (constitution IX: what the
reader could miss is visible; ADR 0014 G10.5: plausible but unusual is a warning). The engine
does not adjust the rate: the analyst decides.

### Scope
**In scope:** `dcf.free_cash_flows` with the financing lines and the rate form under `zero`;
`dcf.fcfe` with stages built up from lines, rate form, `zero`; every analysis whose reported
evaluation (base case, or the solved evaluation of goal seek) is one of these.
**Out of scope:** `dcf.fcff`, which refuses the financing lines (its methodology note on the
WACC stays as it is); the `credit` treatment (full shield by definition); the amounts form
(the shield is t × interest in every period; when the given taxes are lower than the shield it
implies a tax credit, a different condition, Open question B5); any adjustment of the discount
rate; tax loss carry-forwards (R4).

### User stories
- As an analyst, I want to be warned when the FCFE of a period carries a smaller interest tax
  shield than my cost of capital assumes, so that I adjust the rate of that period or say why I
  keep it.
- As an AI agent, I want the warning in `diagnostics.warnings` with a stable code and a pointer
  to the period's line, so that I report it without reading `explain.conventions`.

### Requirements (EARS)
- **R32** — WHEN the taxes are computed from a rate (`notional_tax_rate`) with the `zero`
  treatment and the financing lines are given, THE ENGINE SHALL add warning `FM-W020` for every
  period in which the interest tax shield applied is below t × interest expense, that is
  t > 0, I_t > 0 and EBIT_t < I_t (a negative or zero EBIT included), in
  `diagnostics.warnings` with its echo in `explain.conventions` (SPEC-0012 R8, R9). The pointer
  is the EBIT of that period's line: `/periods/{k}/ebit` in `dcf.free_cash_flows`,
  `/stages/{i}/lines/{k}/ebit` in `dcf.fcfe`. The message names the period in the numbering of
  the result (the explicit periods 1 to N), the shield applied and the full shield written with
  the given inputs, and the consistency it concerns, for example:
  - "interest tax shield of period 2 limited to the taxable income (treatment zero):
    0.279 × 42.5 (EBIT) instead of 0.279 × 61.75 (interest); a discount rate that assumes the
    full shield in every period, such as a WACC with Kd × (1 − t) or a cost of equity from a beta
    relevered with Hamada's formula, is not consistent with the flow of this period; to resolve
    it, give the discount rates per period (`cost_of_equity_per_period` in `dcf.fcfe`)
    reflecting the shield applied";
  - "no interest tax shield in period 3 (treatment zero, EBIT −40 negative) instead of
    0.24 × 104 (interest); a discount rate that assumes the full shield ...".
  The warnings are in the order of the periods. A period where EBIT ≥ I_t, I_t = 0 or t = 0
  raises none (the shield applied equals t × I_t). No value, step, `not_computed` entry or
  check changes, and `meta.input_hash` is unchanged.
- **R33** — THE ENGINE SHALL replace the per-period conventions "interest tax shield limited
  to the taxable income in period n ..." and "no interest tax shield in period n ..." by the
  warnings of R32, whose echoes carry the same values, and keep the convention that states the
  rule ("interest tax shield at the tax rate on EBIT t, limited to the taxable income available
  (treatment zero) ..."). R3 ("a period where the limit binds SHALL be reported with its
  values") is met by the warning (Open question B2), or by the convention of R36 when the rates
  are given per period. The per-period conventions are dropped in every period, also where R32
  raises no warning (I_t = 0 or t = 0 with a negative EBIT): there the shield applied equals
  t × I_t, and the step of the period and the convention "negative EBIT in period n: treatment
  zero applied" still report the treatment.
- **R34** — `dcf.fcfe` builds the flows of each stage with lines in its own explain and copies
  them (engine, `build_up`): THE ENGINE SHALL carry the warnings of R32 of every stage into the
  result, once each, in the order of the periods, as it carries the steps and conventions today.
- **R35** — THE ENGINE SHALL declare `FM-W020` in the catalogue (`diagnostics.rs`,
  `codes.rs`): meaning "Under the `zero` treatment the interest tax shield of a period is below
  t × interest expense (EBIT below the interest, or negative), while a discount rate built with a
  full shield (Kd × (1 − t), a beta relevered with (1 − t)) assumes it in every period"; pointer
  root `input`; methods `analysis.*`, `dcf.fcfe`, `dcf.free_cash_flows`; fix "Give the discount
  rates per period (`cost_of_equity_per_period` in `dcf.fcfe`, which discounts these flows), each
  reflecting the shield applied in its period, for example built with the effective tax rate on
  interest of that period: the warning is then not raised and a convention of each period named
  states the shield applied and the full shield; use `credit` when the tax saving of a loss is
  available (methodology: consistency with the discount rate)" (text of R36); added in
  0.1.0 (the release of milestone M2). The codes schema version 2, still unreleased, gains the
  code (`CODES_SCHEMA_VERSION` unchanged).
- **R36** (Decision 26: rates per period, maintainer, 2026-12-23) — A warning is never a dead
  end for an agent or an analyst. WHEN the discount rates are given per period
  (`cost_of_equity_per_period` in `dcf.fcfe`, the only method that discounts flows built up with
  the financing lines), THE ENGINE SHALL NOT raise `FM-W020`; for every period where R32 holds it
  SHALL instead add one convention that states the shield applied and the full shield with the
  given inputs only, as the warning does, and takes the rate given for that period as consistent
  with the shield applied there, for example "interest tax shield of period 2 limited to the
  taxable income (treatment zero): 0.24 × 30 (EBIT) instead of 0.24 × 50 (interest); the rate
  of period 2 given in `cost_of_equity_per_period` is taken as consistent with the shield
  applied in that period" (in `dcf.fcfe` prefixed, as every convention of the build-up, by
  "free cash flow build-up (dcf.free_cash_flows v3): "). The deduction stays visible. WHEN the
  rates are not given per period (one `cost_of_equity`, or `dcf.free_cash_flows`, which takes no
  discount rate), `FM-W020` is raised as in R32, and its message and its fix (R35) name the rates
  per period as the way to resolve it. `dcf.fcff` and `wacc_per_period` are not concerned:
  `dcf.fcff` refuses the financing lines, so no shield is computed there. No value, step,
  `not_computed` entry or check changes, and `meta.input_hash` is unchanged.

### Conventions and parameters (additions)
| Convention | Options | Default | Source |
| --- | --- | --- | --- |
| Warning on a limited shield | one `FM-W020` per period where S_t < t × I_t, at the period's EBIT | fixed, under `zero` with the rate form and the financing lines | Decision 22; SPEC-0003 R2, R4, R5; Open questions B1, B3 |
| Rate of a period with a limited shield | rates given per period: one convention per period, the rate taken as consistent with the shield applied, no warning; one rate: the warning | fixed by the form of the rates the analyst gives (R36) | Decision 26: rates per period (maintainer, 2026-12-23) |

The warning reports; it changes no number, so the conventions table of the base text is
unchanged except the per-period texts R33 replaces.

### Computability, defaults and checks (additions)
| Output | Inputs it needs | When an input is missing | Checks it takes part in |
| --- | --- | --- | --- |
| `FM-W020` of period t, or the convention of R36 | `notional_tax_rate`, `negative_ebit` `zero`, `periods[t].ebit` (or the stage line), `interest_expense` and `net_borrowing` of every line | financing lines not given: no FCFE and no warning (not applicable, nothing to compare); amounts form or `credit`: not applicable; no default is involved: `negative_ebit` has none (R4); the rates per period are given or not, never defaulted (R36) | none |

No output becomes not computable and no default is added.

### Acceptance criteria (continued)
Expected values come from the rule of R32 applied to the inputs, written by hand and checked by
`scripts/reference_free_cash_flows.py`, which already computes the shield of each period
(independent of the Rust code).

- **AC17** (R32) — Golden `tests/golden/dcf.free_cash_flows/warning-shield-limited-zero.yaml`:
  three periods under `zero` with t 0.279: EBIT above the interest (no warning), EBIT 42.5
  below the interest 61.75 (warning at `/periods/1/ebit`), EBIT −37.6 with interest 22.4
  (warning at `/periods/2/ebit`). Expected `expect_counts` `warnings` 2,
  `expect_warnings` `FM-W020 /periods/1/ebit` and `FM-W020 /periods/2/ebit`; the values of each
  period equal those of `shield-ebit-above-interest-zero.yaml`,
  `shield-ebit-below-interest-zero.yaml` and `shield-negative-ebit-zero.yaml` (same lines).
- **AC18** (R32, R34) — Golden `tests/golden/dcf.fcfe/warning-shield-limited-zero.yaml`: two
  `given` stages with lines, the limit binding in the second period of the first stage and in
  the first period of the second stage: two `FM-W020`, at `/stages/0/lines/1/ebit` and
  `/stages/1/lines/0/ebit`, the messages naming the periods 2 and 4 of the explicit horizon; no
  duplicate.
- **AC19** (R32) — No warning (unit tests): `credit` with EBIT below the interest; the amounts
  form; EBIT equal to the interest; interest zero; t = 0; `dcf.fcff` with lines under `zero`
  (financing lines refused, so no FCFE); and the inputs of
  `shield-ebit-above-interest-zero.yaml`, `shield-ebit-equal-interest-zero.yaml` and
  `shield-zero-interest-zero.yaml` give no `FM-W020`.
- **AC20** (R32) — Every golden case of `dcf.free_cash_flows`, `dcf.fcfe`, `dcf.fcff` and
  `analysis.*` gives the same `value` and `meta.input_hash` as on `main`, byte for byte; only
  `diagnostics.warnings` and `explain.conventions` differ, and only for the eight inputs listed
  in "Golden cases on main" below, which gain FM-W020, and for
  dcf.free_cash_flows/shield-zero-interest-zero.yaml, whose period 2 (EBIT −20, interest 0)
  loses the per-period convention "no interest tax shield in period 2 (negative EBIT, treatment
  zero)" of R33 and gains no warning (I_t = 0: the shield applied equals t × I_t).
- **AC21** (R33) — Unit tests: under `zero` the conventions no longer contain the per-period
  texts of R33; they contain the rule convention once and one echo `warning FM-W020: ...` per
  period of R32; the existing assertions of `zero_treatment_removes_the_interest_tax_shield`
  and `zero_treatment_limits_the_shield_to_ebit` (`dcf/free_cash_flows.rs`) move to the
  warning.
- **AC22** (R32, SPEC-0008 R28) — An analysis reports the warning of its base case once: a
  one-way sensitivity on `/cost_of_equity` of the input of
  `dcf.fcfe/stage-with-build-up-lines-ebit-below-interest-zero.yaml` reports `FM-W020` at
  `/base_input/stages/0/lines/1/ebit` and `/base_input/stages/0/lines/2/ebit`, whatever the
  number of cells.
- **AC23** (R35) — The catalogue test passes with `FM-W020` declared, emitted and documented;
  `fairmark codes` lists it; `docs/en/reference/warnings.md` shows its generated row and its
  row in "Where each warning points"; `schemas/codes/v2.json` contains it.
- **AC24** (R35) — `docs/en/methods/dcf-fcfe.md` has the section "Consistency with the discount
  rate" (as `dcf-free-cash-flows.md` has), naming `FM-W020`; `dcf-free-cash-flows.md` names the
  code in its note; `scripts/docs_sync.py` and `scripts/i18n.py check` pass.
- **AC25** (R36) — Unit and integration tests: the input of
  `dcf.fcfe/stage-with-build-up-lines-ebit-below-interest-zero.yaml` with
  `cost_of_equity_per_period` 0.12 in each of the five periods and `terminal_cost_of_equity`
  0.12 raises no `FM-W020` and carries one convention for period 2 (0.24 × 60 (EBIT) instead of
  0.24 × 100 (interest)) and one for period 3 (EBIT −40, 0.24 × 104 (interest)), each taking the
  rate of its period as consistent with the shield applied; its equity value equals the one of
  the golden case (one rate 0.12), which keeps its two warnings; `build_up` without rates per
  period raises the warnings with the same steps and flows. No golden input on `main` gives the
  rates per period with lines under `zero` (checked on 2026-12-23), so the list of AC20 is
  unchanged.

### Golden cases on `main`
None changes. No file of `tests/golden/dcf.fcfe/`, `tests/golden/dcf.free_cash_flows/` or
`tests/golden/analysis.*/` asserts `diagnostics.warnings`, `expect_counts` of warnings or
`explain.conventions` for these methods (checked on 2026-12-23), and the golden runner checks
only what a file asserts. The inputs of these eight files meet the condition of R32, so their
results gain `FM-W020` without any expectation changing:

| File | Periods that raise `FM-W020` |
| --- | --- |
| `dcf.free_cash_flows/negative-ebit-zero.yaml` | 1 (EBIT −250, interest 30) |
| `dcf.free_cash_flows/negative-ebit-zero-net-income-route.yaml` | 1 (EBIT −120, interest 50) |
| `dcf.free_cash_flows/positive-ebit-below-interest.yaml` | 1 (EBIT 30, interest 50) |
| `dcf.free_cash_flows/shield-ebit-below-interest-zero.yaml` | 1 (EBIT 42.5, interest 61.75) |
| `dcf.free_cash_flows/shield-ebit-zero-zero.yaml` | 1 (EBIT 0, interest 35) |
| `dcf.free_cash_flows/shield-negative-ebit-zero.yaml` | 1 (EBIT −37.6, interest 22.4) |
| `dcf.fcfe/stage-with-build-up-lines-ebit-below-interest-zero.yaml` | 2 and 3 |
| `dcf.fcfe/stage-with-build-up-lines-interest-and-net-borrowing.yaml` | 2 (EBIT −60, interest 125) |

The per-period conventions are dropped in every period, also where R32 raises no warning
(I_t = 0 or t = 0 with a negative EBIT): there the shield applied equals t × I_t, and the step
of the period and the convention "negative EBIT in period n: treatment zero applied" still
report the treatment. On `main` this concerns `dcf.free_cash_flows/shield-zero-interest-zero.yaml`
(period 2, EBIT −20, interest 0), whose result loses one convention and gains no warning; the
file asserts no convention, so it does not change. None of the eight inputs gives the rates per
period, so R36 changes none of them.

The contract case of `tests/contracts/dcf.fcfe.yaml` with lines under `zero` lists conventions
it must contain, not the whole list, so it passes with the echo added.

### Contract consequence and release note
A new warning code is an additive change of the envelope (ADR 0014 G4 and G8; the warning
reference: "a new condition takes the next free code, which is an additive change of the
envelope"): no method version and no envelope version changes. `value` and `meta.input_hash`
are unchanged, so `fairmark verify` of a saved result still passes. The codes schema version 2
is unreleased and gains the code. Release note `changes/216.improvement.md` and
`changes/it/216.improvement.md`, proposed text: "When the zero treatment of a negative EBIT
limits the interest tax shield of a period, the free cash flow build-up and the equity DCF now
warn for that period (`FM-W020`): a cost of capital built with the after-tax cost of debt
assumes the full shield every year and overstates the tax benefit of debt there. No value
changes; the methodology pages explain how to reflect it."

### Interfaces (additions)
- Methods: `dcf.fcfe` version 3 and `dcf.free_cash_flows` version 3, unchanged; input and output
  schemas unchanged.
- Warnings: `FM-W020`, the next free code after `FM-W019` (`diagnostics.rs`, checked on
  2026-12-23; no other branch or spec names it). No existing code covers this condition:
  `FM-W001` to `FM-W019` concern reading, growth, terminal value, the bridge, statements,
  previews and `tvm.xmirr`.
- Building blocks reused: `Explain::warn`, the `Location` of `build_up` for the pointer, the
  catalogue macros; no new computation.
- Documentation: `docs/en/reference/warnings.md` (generated row, pointer row),
  `docs/en/methods/dcf-fcfe.md` (new section), `docs/en/methods/dcf-free-cash-flows.md` and
  `docs/en/methods/dcf-fcff.md` (name the code where the note already is), Italian editions.

### Sources (amendment)
| Source | Edition, section | Supports | Status |
| --- | --- | --- | --- |
| A. Damodaran, *Investment Valuation*, 2nd edition, chapter 14 [S2] | net-income route, no tax on a negative pre-tax income | the limit of Decision 22, which R32 reports | verified (Decision 22) |
| SPEC-0003 R2, R4, R5 | Hamada relevering with (1 − t); after-tax cost of debt kd × (1 − t); WACC | the full-shield assumption named in the message | verified in this repository (formulas of `coc.*`) |
| A. Damodaran, *Investment Valuation*, 2nd edition, chapter on the cost of capital (after-tax cost of debt and the tax benefit of interest when operating income is below the interest) | section to locate | the statement that the tax benefit of debt is lower when the taxable income does not cover the interest | to verify: not read in this session; the methodology page keeps its present wording, which cites no source, until it is verified |

### Open questions (amendment)

Decided by the maintainer on 2026-12-23: every question as recommended.

- [x] **B1. One warning per period or one per result.** (a) One per period, at the period's
  `ebit` (proposed, R32), as `FM-W003` is raised once per period; (b) one per result at
  `/negative_ebit`, the message listing the periods. Recommendation: (a). The pointer is
  contract and the message is not (warning reference): with (b) an agent learns the periods only
  by parsing text, which is what this issue wants to avoid. The cost is one entry per loss
  period, bounded by the explicit horizon.
- [x] **B2. The per-period conventions.** (a) Replaced by the warnings, the rule convention kept
  (proposed, R33); (b) kept beside the warnings. Recommendation: (a): one condition reported
  once; the echo of each warning is already in `explain.conventions` with the same values.
- [x] **B3. A negative or zero EBIT.** (a) Included: the shield is zero, below t × I_t
  (proposed); (b) only 0 < EBIT < I. Recommendation: (a): Decision 22 is one rule for both
  cases, and the rate is inconsistent with the flow in both.
- [x] **B4. Code.** `FM-W020`, new. Reusing a code was checked and rejected: no warning of the
  catalogue has this meaning, and a code never takes a second meaning.
- [x] **B5. The amounts form.** When the given operating taxes are lower than t × I_t, the full
  shield implies a tax credit (methodology note of `dcf.free_cash_flows`). A warning for it
  would be new scope. Recommendation: not in this amendment; open an issue only if the
  maintainer wants it.

## Amendment of 2026-12-23 — Ready for promotion: findings of the promotion review and audit (issue #539)

Status: **Approved by the maintainer on 2026-12-23** (issue #539, roadmap task in the M2 epic
"Free cash flows"). The text above stays Approved. This amendment records the maintainer
decisions 27 to 32 and the defects found by the promotion review and the promotion audit of
`dcf.fcff` version 5, `dcf.fcfe` version 3 and `dcf.free_cash_flows` version 3 (commit
c17b4d2), so that the three methods can be promoted from preview to available with stable
contracts. It adds R37 to R54 and AC26 to AC49 and amends R3, R9, R11, R12, R19, R25, R29 and
AC13 where stated. Tier: numerical change (the three versions move: `dcf.fcff` 5 → 6,
`dcf.fcfe` 3 → 4, `dcf.free_cash_flows` 3 → 4). Commit scope: `dcf`.

### Problem
The review and the audit found four questions only the maintainer could decide (an output with
two meanings, a projection that contradicts its name, two warnings narrower than their meaning,
a DCF with no discount rate refused as a missing field) and defects of contract and code:
validation that stops at the first error in two places, a terminal rate required where no
technique uses it, a hint that points a negative interest expense to the wrong field, null
outputs without a reason, schema descriptions with a wrong version, a schema default that is
not the real default, choices typed as free text, the acquisition convention naming a field
that was not given, an overflow without its field, a sentence of AC13 stronger than the
arithmetic allows, and code duplicated between the two bases.

### Maintainer decisions of 2026-12-23
- [x] **Decision 27 (D1). One meaning for `periods[].interest_tax_rate`.** The rate of each
  period always repeats the rate t given (the tax rate on EBIT, or `interest_tax_rate` with the
  amounts form); the shield applied stays in `interest_tax_shield`, and the convention of the
  `zero` treatment explains a limited shield. Before this decision the field was 0 in a period
  where the `zero` treatment applies to a negative EBIT, so it meant either the rate given or
  the rate applied. The approved golden change is recorded in commit a4d29d7 (five files of
  `tests/golden/dcf.free_cash_flows/`).
- [x] **Decision 28 (D2). A `linear_decline` whose growth rises.** It is computed as given
  (`to_growth` above `from_growth`), with a warning whose fix names the field to correct. No
  existing code has this meaning, so it takes the next free code, `FM-W021`.
- [x] **Decision 29 (D3, revised by the maintainer on 2026-12-23).** `FM-W007` is raised also
  when the terminal value is negative (any terminal option) or its weight falls outside 0 to 1.
  `FM-W008` is **not** extended to given flows: it still compares the perpetual growth only with
  the growth of a generated last stage. Instead the explain reports the implied growth of the
  last given period, F_N / F_(N−1) − 1, as a step with the numbers substituted, or states why
  it is not defined (a previous flow of zero or below; a single period); the methodology pages
  say where to read it. No golden count changes.
- [x] **Decision 30 (D4). No discount rate.** A DCF with no discount rate is below the minimum
  input of ADR 0014 G10.1 and returns `FM-E027`, whose `missing_any_of` lists the forms of the
  rate: `[["/wacc"], ["/wacc_per_period"]]` for `dcf.fcff` and `[["/cost_of_equity"],
  ["/cost_of_equity_per_period"]]` for `dcf.fcfe`, the second set gaining the terminal rate
  (`/terminal_wacc`, `/terminal_cost_of_equity`) when the terminal value uses one (R42). The
  approved golden change is `tests/golden/dcf.fcfe/error-no-cost-of-equity.yaml` (commit
  a4d29d7).

- [x] **Decision 31 (ADR 0014 G3, test 4). No warning for an absent list.** A bridge list not
  given is reported in `meta.defaults_applied` and raises no warning: an empty list adds and
  subtracts nothing (R47). The deviation is declared under "Interfaces (changes)". The same
  decision sets two defects of G3 to fix in this amendment: `other_adjustments` not given is a
  reported default like the bridge lists (R53), and the `other_items` of the net financial
  position never read "Default: none" (R54).
- [x] **Decision 32. Limits of the interest tax shield stated.** The methodology pages and the
  limits of this spec say that the shield models neither the Italian limit on the deduction of
  net interest expense (article 96 TUIR) nor tax loss carry-forwards.

### Requirements (EARS)
- **R37** (Decision 27; amends R3 and the output of amendment 14) — WHEN the financing lines are
  given, THE ENGINE SHALL report in `periods[].interest_tax_rate` of `dcf.free_cash_flows` the
  rate t of the interest tax shield given (the tax rate on EBIT in the rate form, the given
  `interest_tax_rate` in the amounts form) in every period, the top-level `interest_tax_rate`
  included; the shield applied SHALL be reported only in `periods[].interest_tax_shield`, zero
  under the `zero` treatment with a negative EBIT and t × min(I_t, max(EBIT_t, 0)) otherwise
  under `zero` (Decision 22). No FCFE changes.
- **R38** (Decision 28; amends R9, R11) — WHEN a `linear_decline` stage has `to_growth` greater
  than `from_growth`, THE ENGINE SHALL compute it as given and add warning `FM-W021` at
  `/stages/{i}/to_growth`, with the message naming the stage, both growths and the field to
  correct: "stage {n} (`/stages/{i}`) is `linear_decline` but its growth rises, from {from} to
  {to}; it is computed as given: correct `/stages/{i}/to_growth` (at or below
  `/stages/{i}/from_growth`) for a declining growth, or use `constant_growth`"; equal growths
  raise none (AC5). The catalogue entry: meaning "A `linear_decline` stage has a growth that
  rises (`to_growth` above `from_growth`): it is computed as given", pointer root `input`,
  methods `analysis.*`, `dcf.fcfe`, `dcf.fcff`, fix "Correct `to_growth` or `from_growth` of the
  stage so that the growth declines (`to_growth` at or below `from_growth`), or use
  `constant_growth`; a growth meant to rise is computed as given", added in 0.1.0. The codes
  schema version 2, still unreleased, gains the code.
- **R39** (Decision 29; amends R19) — WHEN the terminal value weight is computed and the terminal
  value is negative, or the weight is below 0 or above 1, THE ENGINE SHALL add warning `FM-W007`
  at `/value/terminal_value_weight`, once, whatever the terminal option; the message states the
  terminal value and the weight. A negative `given` value keeps `FM-W006`. WHEN the weight is
  `null` (R46) no `FM-W007` is raised: the weight is not reported. The catalogue meaning
  becomes "The terminal value is negative, or its weight falls outside 0 to 1, so the weight is
  not meaningful as a share of the value".
- **R40** (Decision 29; amends R11) — `FM-W008` SHALL compare the perpetual growth of the terminal
  technique only with the growth of a generated last stage, as before. WHEN the last explicit
  period is a given flow (`flows` or `lines`) and the terminal technique states a perpetual
  growth (`tv.gordon`, `tv.h_model`, `tv.value_driver`, `tv.normalised_income`), THE ENGINE SHALL
  add the step "Implied growth of the last given period" with formula
  `F_N / F_(N−1) − 1` written with the two flows, and the convention "FM-W008 compares the
  perpetual growth only with a generated last stage; the implied growth of the last given
  period is reported as a step, not compared"; WHEN F_(N−1) is zero or below, or the horizon
  has a single period, or the quotient is beyond the decimal range, it SHALL add instead a
  convention that the implied growth is not defined, with the reason and the flows.
- **R41** (Decision 30; amends R12) — IF neither the single rate nor the rates per period are
  given, THEN THE ENGINE SHALL return `FM-E027` (pointer `null`, `reason` `missing`) with the
  `missing_any_of` of Decision 30, reported with every other refusal of the input in canonical
  order (ADR 0014 G5).
- **R42** (amends R12) — THE ENGINE SHALL use, require and report a terminal rate only when the
  terminal value uses it: a technique that computes with it (every technique but
  `tv.liquidation` and `tv.exit_multiple` without `next_flow`), or the half-period shift of a
  terminal value discounted at N − 0.5 (Decision 16), the given value and the two techniques
  above included. WHEN the terminal rate is not used, `terminal.rate`,
  `terms.terminal_rate_given`, `terms.terminal_rate_used` and `terms.terminal_inflation` SHALL be
  `null`, and a separate terminal rate or terminal inflation SHALL be refused (`FM-E001`), as for
  a given value at N.
- **R43** (validation in one pass; amends R24, R8) — THE ENGINE SHALL report every refusal of the
  input in one pass (ADR 0014 G5): in `dcf.fcfe` a net financial position (`FM-E019`) is reported
  with every other refusal; a base flow given with a `given` first stage, or missing with a
  generated one (`FM-E025`), SHALL keep the horizon of the valid stages, so that the checks that
  need it (the count of the rates and of the inflation per period, the tax fields without
  lines) are made too.
- **R44** (overflow located) — WHEN a value of `dcf.free_cash_flows` exceeds the decimal range,
  THE ENGINE SHALL return `FM-E008` with `reason` `range` at `/periods`, the list of the line
  items, with `expected` and a fix, as the shared engine locates the lines of a stage at
  `/stages/{i}/lines` (SPEC-0015 decision D27).
- **R45** (hint) — IF an interest expense is negative, THEN the message of `FM-E001` SHALL say
  that interest expense is given from zero up and that interest income on cash belongs with
  the cash among the non-operating assets of the DCF; it SHALL NOT suggest `other_adjustments`.
  The hint for D&A and capital expenditure is unchanged.
- **R46** (null outputs; ADR 0014 G2) — Every output of the following that is `null` SHALL have
  one entry in `diagnostics.not_computed` (in the order of their pointers, as every entry):
  - `dcf.free_cash_flows` without the financing lines: `/value/free_cash_flows_to_equity` and
    `/value/interest_tax_rate`, and for every period k `/value/periods/k/interest_tax_rate`,
    `interest_tax_shield`, `interest_after_taxes` and `free_cash_flow_to_equity`, each
    `missing_input` with one set of `missing_any_of` naming `interest_expense` and
    `net_borrowing` of every period, in the order of the periods. The echoes
    `periods[].interest_expense` and `periods[].net_borrowing` are not computed values: `null`
    means not given, with no entry;
  - `terminal_value_weight` when its denominator is zero: `not_defined`, with the reason of R22;
  - the fields of `terminal` that are `null`: under `none`, `technique_version`, `rate`,
    `discount_time`, `discount_factor` and `output` (`not_applicable`: no terminal value); under
    `given`, `technique_version` and `output` (`not_applicable`: the value is the analyst's), and
    `rate` when no terminal rate is used (R42); under a technique that uses no terminal rate,
    `rate` (`not_applicable`). The entry of a discount factor beyond the decimal range
    (`out_of_range`, SPEC-0015 decision D27) is unchanged.
  The other nullable fields keep the meaning stated in their schema description.
- **R47** (Decision 21, R25; ADR 0014 G3) — The bridge lists (`non_operating_assets`,
  `debt_like_items`, `non_controlling_interests`) SHALL be optional with the documented default
  `[]` (none), declared in the schema `default` keyword and, when the list is absent, listed in
  `meta.defaults_applied` (`pointer` the list, `value` `[]`, reason "no item of this kind enters
  the bridge") and in `explain.conventions` ("default: ..."), in input order after
  the defaults of Decision 24 and Decision 25. A list given, even `[]`, SHALL produce no entry.
  `meta.input_hash` SHALL be unchanged: an absent list and `[]` hash alike. G3 test 4 (a warning
  when the default determines a headline result) is not met by these defaults: an empty list adds
  or subtracts nothing, the headline is the value of the inputs given, and the net financial
  position, the one bridge amount whose absence changes the reading of the equity value, keeps
  its warning `FM-W012` (Decision 25). A field with no default SHALL be described "Optional, no
  default" in its schema description, never "Default: none".
- **R48** (R29; ADR 0014 G6, G8) — `terminal.technique` SHALL be an enumeration of the terminal
  options (`tv.gordon`, `tv.h_model`, `tv.value_driver`, `tv.exit_multiple`,
  `tv.limited_horizon`, `tv.normalised_income`, `tv.liquidation`, `given`, `none`), each value
  documented; `acquisition.solver` SHALL be an enumeration of the solvers of the IRR (`newton`,
  `bisection`, `grid_exact_root`, the last renaming the text "grid (exact root)"); values may be
  added later (G8). `terminal.output` SHALL carry the discriminant `technique`, the method id of
  the technique, so that its `oneOf` is decided by one field.
- **R49** (SPEC-0016 R15) — The convention of the IRR of the acquisition SHALL name the discount
  rate field actually given: `/wacc` or `/wacc_per_period` in `dcf.fcff`, `/cost_of_equity` or
  `/cost_of_equity_per_period` in `dcf.fcfe`.
- **R50** (schema descriptions) — No schema description SHALL state a method version. The schema
  of `stages[].projection` SHALL carry no `default` keyword: its default applies only to a stage
  with `flows` or `lines` (R6), which the description states.
- **R51** (R19) — THE ENGINE SHALL carry into the result the diagnostics of the technique's own
  method (`warnings`, `not_computed`, `checks`), as it carries its steps and conventions: an input
  pointer moved to the field of the DCF input (`/terminal/<id>/...`, the terminal rate field for
  the rate), a result pointer moved under `/value/terminal/output`, the message prefixed with
  "terminal value (<id> v<N>): ".
- **R52** (R7) — The schema descriptions of `interest_expense` and `net_borrowing` in the lines,
  and the methodology page of `dcf.fcff`, SHALL say that `dcf.fcff` refuses them (the enterprise
  DCF discounts FCFF, before financing) and that the financing lines belong to `dcf.fcfe`. The
  fields stay in the schema of `dcf.fcff` (maintainer, 2026-12-23: public surface is not
  removed), so that the refusal names the fix.

- **R53** (R2, R4; ADR 0014 G3; Decision 31) — `other_adjustments` of the build-up lines SHALL be
  optional with the documented default `[]` (no adjustment), declared in the schema `default`
  keyword and, when the list is absent, filled in and listed in `meta.defaults_applied`
  (`pointer` the list: `/periods/{i}/other_adjustments` in `dcf.free_cash_flows`,
  `/stages/{s}/lines/{i}/other_adjustments` in `dcf.fcff` and `dcf.fcfe`; `value` `[]`; reason
  "no adjustment, the sum of the adjustments is 0") and in `explain.conventions`, in
  input order, with no warning (Decision 31). A list given, even `[]`, SHALL produce no entry;
  `meta.input_hash` and every value SHALL be those of `[]`.
- **R54** (R23; SPEC-0007 R6, R13; ADR 0014 G3; Decision 31) — The `other_items` of the net
  financial position (the SPEC-0007 type read by `dcf.fcff` and by a reclassified year of
  `statements.reorganise`) SHALL be optional with the documented default `[]` (none), declared in
  the schema `default` keyword and described as such, never "Default: none". WHEN a net
  financial position is given without `other_items`, the method that reads it SHALL list the
  default in `meta.defaults_applied` (`pointer` the list: `/net_financial_position/other_items`
  in `dcf.fcff`, `/years/{i}/reclassified/balance_sheet/net_financial_position/position/other_items`
  in `statements.reorganise`; `value` `[]`; the reason of SPEC-0007 R13, "no other items of the
  net financial position given: none, the net financial position is gross debt less cash") and
  in `explain.conventions`, with no warning (Decision 31). A list given, even `[]`, SHALL
  produce no entry; `meta.input_hash` and every value SHALL be those of `[]`. `dcf.fcfe` refuses
  a net financial position (R43), so it lists no such default. The `ratios.*` methods read their
  own type (`NfpComposition`) and keep `FM-W013` (SPEC-0007 R13): no `ratios.*` schema or result
  changes.

### Conventions and parameters (changes)
| Convention | Options | Default | Source |
| --- | --- | --- | --- |
| Rate of the interest tax shield per period | the rate t given, in every period | fixed (Decision 27) | R3, Decision 22 |
| Linear decline with a rising growth | computed as given, `FM-W021` | fixed (Decision 28) | R9 |
| Implied growth of the last given period | step F_N / F_(N−1) − 1, or a convention that it is not defined | fixed (Decision 29) | R11 |
| Terminal rate | used, required and reported only when the terminal value uses it | fixed (R42) | R12, Decision 16 |
| Bridge lists not given | `[]`, listed in `meta.defaults_applied` | `[]` (R47) | ADR 0014 G3 |
| `other_adjustments` not given | `[]`, listed in `meta.defaults_applied` | `[]` (R53) | ADR 0014 G3 |
| `other_items` of the net financial position not given | `[]`, listed in `meta.defaults_applied` | `[]` (R54) | SPEC-0007 R13; ADR 0014 G3 |

### Computability, defaults and checks (changes)
| Output | Inputs it needs | When an input is missing | Checks it takes part in |
| --- | --- | --- | --- |
| Every output of `dcf.fcff` and `dcf.fcfe` | the stages and a discount rate | no discount rate: `FM-E027` (R41); no stages: refused by the schema | none |
| FCFE of `dcf.free_cash_flows` | `interest_expense` and `net_borrowing` of every period | `null`, `not_computed` `missing_input` (R46) | none |
| `terminal_value_weight` | a non-zero denominator | `null`, `not_computed` `not_defined` (R46) | none |
| `terminal.rate` | a terminal technique or a shift that uses it | `null`, `not_computed` `not_applicable` (R42, R46) | none |
| Bridge totals | the bridge lists | default `[]`, reported (R47) | none |
| FCFF of a period | the lines of the period | `other_adjustments` absent: default `[]`, reported (R53) | none |
| Net financial position of the bridge | gross debt, cash | `other_items` absent: default `[]`, reported (R54) | none |

### Acceptance criteria (continued)
Expected values come from the rules above applied by hand to the inputs, checked against the
independent references `scripts/reference_dcf.py` and `scripts/reference_free_cash_flows.py`,
which share no code with the engine.

- **AC26** (R37) — The five approved golden files of Decision 27 pass;
  `periods[].interest_tax_rate` equals the top-level `interest_tax_rate` in every period of every
  golden case of `dcf.free_cash_flows` with financing lines; FCFE and `interest_tax_shield`
  unchanged.
- **AC27** (R38) — Unit tests: a `linear_decline` from 0.03 to 0.05 over 2 periods on a base flow
  of 100 gives growths 0.04 and 0.05 and flows 104 and 109.2 (hand computation), with one
  `FM-W021` at `/stages/0/to_growth` whose message names `to_growth`; equal growths and a
  declining growth raise none; the catalogue test passes with the code declared, emitted and
  documented.
- **AC28** (R39) — Unit tests: a given terminal value of −100 raises `FM-W006` and one `FM-W007`;
  explicit flows with a negative present value and a positive terminal value give a weight above
  1 and one `FM-W007`; a technique with a negative terminal value (for example `tv.liquidation`
  with liabilities above the assets) raises `FM-W007`; a weight in 0 to 1 raises none.
- **AC29** (R40) — Unit tests: given flows 100 and 110 with `tv.gordon` give the step "Implied
  growth of the last given period" = 0.1 with formula `110 / 100 − 1`; a previous flow of −24
  and a single given flow each give the convention "not defined" with its reason; no `FM-W008`
  in any of them; a generated last stage keeps `FM-W008` when its growth differs.
- **AC30** (R41) — Golden `tests/golden/dcf.fcfe/error-no-cost-of-equity.yaml` returns `FM-E027`;
  unit tests: the report of `dcf.fcff` with no rate has `missing_any_of`
  `[["/wacc"], ["/wacc_per_period", "/terminal_wacc"]]` with a Gordon terminal value and
  `[["/wacc"], ["/wacc_per_period"]]` with no terminal value; a stage error given beside it is
  reported in the same report.
- **AC31** (R42) — Unit tests: `wacc_per_period` with `tv.liquidation` at the horizon and no
  `terminal_wacc` is valued, with `terminal.rate` and the terminal rates of `terms` `null`;
  `terminal_wacc` given there is refused (`FM-E001` at `/terminal_wacc`); `tv.exit_multiple`
  without `next_flow` likewise; under mid-period timing at N − 0.5 the terminal rate is required
  for both; the AC11 property of the Python tests holds with the terminal rate given only when
  used.
- **AC32** (R43) — Unit tests: `dcf.fcfe` with a net financial position and a cost of equity of
  −1 reports `FM-E019` and `FM-E003` in one report; the input
  `{"stages":[{"flows":["10","20"]}],"base_flow":"5","wacc_per_period":["0.1","0.1","0.1"],
  "notional_tax_rate":"0.2","negative_ebit":"zero"}` of `dcf.fcff` reports `FM-E025` at
  `/base_flow`, `FM-E025` at `/wacc_per_period` and `FM-E001` at `/notional_tax_rate` and at
  `/negative_ebit`, through `run` and through `validate` alike.
- **AC33** (R44) — Unit test: EBIT and depreciation of 79228162514264337593543950335 give
  `FM-E008` with `reason` `range`, `pointer` `/periods`, `expected` and `fix`;
  `docs/en/reference/errors.md` lists `dcf.free_cash_flows` among the methods that locate the
  value, no longer among the known gaps.
- **AC34** (R45) — Unit test: the message for a negative interest expense names "from zero up" and
  the non-operating assets and does not contain `other_adjustments`; the message for a negative
  capital expenditure still does.
- **AC35** (R46) — Golden `tests/golden/dcf.fcff/entry-price-irr-two-rates.yaml` counts 11
  entries; unit tests: the five entries under `none` with reason code `not_applicable`; the
  entries under `given` and for `tv.liquidation`; `terminal_value_weight` `null` with
  `not_defined`; `dcf.free_cash_flows` without financing lists the entries of R46 with the
  `missing_any_of` named.
- **AC36** (R47) — Unit tests: with no bridge list the three defaults are listed after the
  defaults of Decisions 24 and 25 in input order, each with value `[]`; a list given as `[]`
  lists none; the hash of an input without the lists equals the hash with `[]`; values unchanged.
- **AC37** (R48) — Schema tests: `terminal.technique` and `acquisition.solver` are enumerations
  with one description per value; every `oneOf` branch of `terminal.output` requires the
  constant `technique`; the AC11 property holds on the output without its discriminant.
- **AC38** (R49) — Unit test: with `wacc_per_period` and an entry price the convention names
  `/wacc_per_period`; with `cost_of_equity_per_period` it names `/cost_of_equity_per_period`.
- **AC39** (R50) — Schema tests: no description of `schemas/dcf.fcff/v6.json`,
  `schemas/dcf.fcfe/v4.json` or `schemas/dcf.free_cash_flows/v4.json` (input and output) matches
  "version [0-9]"; `stages[].projection` has no `default`.
- **AC40** (R51) — Unit test: a warning, a `not_computed` entry and a check in the explain of a
  technique reach the result with their pointers moved and the prefix.
- **AC41** (R52) — The descriptions of `interest_expense` and `net_borrowing` in the three
  schemas name the refusal of `dcf.fcff`; the methodology page says it.
- **AC42** (R1, versions) — The registry gives `dcf.fcff` 6, `dcf.fcfe` 4,
  `dcf.free_cash_flows` 4; `schemas/<method>/history.json` lists the earlier versions unchanged;
  `docs/en/reference/migration.md` gives the migration of each version.
- **AC43** (every golden case) — Every golden case of `dcf.*` and `analysis.*` passes; besides the
  seven files approved in commit a4d29d7, the two descriptions approved in commit 2a2e92e and
  the description and source note of `dcf.fcff/net-financial-position-given-zero.yaml`
  approved on 2026-12-24 in commit c1539de no golden file changes.
- **AC44** (R1) — The seeded random comparison of `python/tests/test_reference_dcf.py`,
  `test_reference_dcf_fcfe.py` and the build-up tests against the references passes.
- **AC45** (evidence) — `specs/method-evidence.yaml` lists `dcf.fcff`, `dcf.fcfe` and
  `dcf.free_cash_flows` under `"0001"` with the task ids of the promotion audit and review;
  `scripts/method_status.py` finds every task id once in `tasks.md`.
- **AC46** (R53) — Unit test: a build-up of two periods without `other_adjustments` lists
  `/periods/0/other_adjustments` and `/periods/1/other_adjustments`, each with value `[]`, and
  no warning; FCFF 70 and 85 (hand computation: 100 − 25 + 10 − 12 − 3 and
  120 − 30 + 10 − 12 − 3); the same input with `[]` in every period lists none and has the same
  value and `meta.input_hash`; a `dcf.fcff` stage of lines lists its defaults in line order.
- **AC47** (R53) — Schema test: `other_adjustments` has the `default` `[]` and a description that
  names `meta.defaults_applied`, in the three schemas that carry the lines.
- **AC48** (R54) — Unit test: `dcf.fcff` with a net financial position of gross debt 50 and cash
  20 and no `other_items` lists `/net_financial_position/other_items` (value `[]`, the reason of
  SPEC-0007 R13) before the bridge lists, with no `FM-W012` and no `FM-W013`, and subtracts 30;
  `[]` given lists none, with the same value and hash; a reclassified year of
  `statements.reorganise` likewise at its pointer.
- **AC49** (R54) — Schema test: in the input schemas of `dcf.fcff`, `dcf.fcfe` and
  `statements.reorganise` and the output schema of `statements.reorganise`, `other_items` has the
  `default` `[]` and a description that names `meta.defaults_applied` and does not contain
  "Default: none".

### Golden cases on `main`
Changed, approved by the maintainer on 2026-12-23 and made by the orchestrator in commit
a4d29d7: `dcf.free_cash_flows/negative-ebit-zero.yaml`, `shield-negative-ebit-zero.yaml`,
`shield-zero-interest-zero.yaml`, `negative-ebit-zero-net-income-route.yaml` and
`warning-shield-limited-zero.yaml` (Decision 27, one value each: the rate given in place of 0);
`dcf.fcfe/error-no-cost-of-equity.yaml` (Decision 30, `FM-E001` → `FM-E027`);
`dcf.fcff/entry-price-irr-two-rates.yaml` (R46, `not_computed` 6 → 11). The descriptions (line
2) of `dcf.fcff/net-financial-position-default-minimal.yaml` and
`net-financial-position-default-explicit.yaml`, approved by the maintainer on 2026-12-23 and
made in commit 2a2e92e (R47: the bridge lists are now listed too). The description and the
source note (lines 2 and 8 to 9) of `dcf.fcff/net-financial-position-given-zero.yaml`, approved
by the maintainer on 2026-12-24 and made in commit c1539de (R47, R54: the empty-list defaults
are listed; the default of zero and `FM-W012` stay absent). No other golden file changes. Every other value, error code and count of `tests/golden/` is unchanged; results gain
only diagnostics (R38 to R40, R46), defaults (R47, R53, R54) and steps (R40).

### Interfaces (changes)
- Method versions: `dcf.fcff` 5 → 6, `dcf.fcfe` 3 → 4, `dcf.free_cash_flows` 3 → 4: an output
  value changes (Decision 27), outputs change type (R48: `terminal.technique` and
  `acquisition.solver` become enumerations, the solver value "grid (exact root)" becomes
  `grid_exact_root`, `terminal.output` gains `technique`), inputs that were accepted are refused
  (R42: a terminal rate that no technique uses) and the error of a missing rate changes code
  (Decision 30). Earlier schema snapshots are not edited.
- Warnings: `FM-W021`, the next free code after `FM-W020` (`diagnostics.rs`, checked on
  2026-12-23); `FM-W007` widened (R39).
- Errors: no new code. `FM-E027` gains `dcf.fcff` and `dcf.fcfe` among its methods;
  `FM-E008` of `dcf.free_cash_flows` gains its pointer.
- **Declared deviation from ADR 0014 G6 (positional lists).** `wacc_per_period`,
  `cost_of_equity_per_period`, `inflation_per_period`, `stages[].flows` and `stages[].lines` are
  aligned with the periods by position, not keyed by date or id. The periods of the explicit
  horizon have no date (one period is one year from the valuation date, R6; dated periods are
  deferred, Decision 11), so a key would be the period number, which the position already is;
  every list is checked against the horizon (`FM-E025`, R7, R12, R16), so a misaligned list is
  refused, never read by guesswork. A dated time axis, when added, keys the periods by date.
- **Declared deviation from ADR 0014 G3, test 4 (Decision 31).** G3 asks for a warning when a
  default determines a headline result. The defaults `[]` of the bridge lists (R47), of
  `other_adjustments` (R53) and of the `other_items` of the net financial position (R54) raise
  none: an empty list adds and subtracts nothing, so the result is the value of the inputs
  given, and the default is reported in `meta.defaults_applied` and in `explain.conventions`.
  The default of zero of a net financial position not given keeps its warning `FM-W012`
  (Decision 25): there the absence changes the reading of the equity value. The `ratios.*`
  methods keep `FM-W013` for their own type (SPEC-0007 R13), unchanged.
- **Known limit of the interest tax shield (Decision 32).** The interest tax shield is t × I_t,
  limited only to the taxable income of the period under the `zero` treatment (Decision 22). It
  does not model the Italian limit of article 96 TUIR (net interest expense deductible up to
  30 percent of the gross operating result, ROL, with carry-forwards of the excess interest and
  of the unused capacity), nor tax loss carry-forwards; the analyst supplies interest expense,
  taxes and rates consistent with them.
- Out of scope: the examples of ADR 0014 G1 in the input schemas (issue #540).

### Sources (amendment)
| Source | Edition, section | Supports | Status |
| --- | --- | --- | --- |
| ADR 0014 G2, G3, G5, G6, G8, G10.1 | this repository | R41, R43, R46, R47, R48 and the declared deviation | verified in this repository |
| SPEC-0015 decision D27 | this repository | R44 | verified in this repository |
| A. Damodaran, *Investment Valuation*, 2nd edition, chapter 15 [S3], Illustration 15.3 | growth adjusted "to stable growth levels in linear increments" | R38: a transition stage declines towards stable growth | verified (Terminology table) |

## Amendment of 2026-12-25 — The exact net financial position and the totals rule (issue #552)

Status: **Approved by the maintainer on 2026-12-25** (issue #552, decided with the final review
and audit of SPEC-0007, amendment of 2026-12-24, decision (d), and by the maintainer decision of
2026-12-25 on totals). The text above stays Approved. This amendment records Decisions 33 to 35
and adds R55, R56 and AC50 to AC52. Tier: numerical change (`dcf.fcff` 6 → 7, `dcf.fcfe` 4 → 5,
`dcf.free_cash_flows` 4 → 5). Commit scope: `dcf`.

### Problem
The net financial position of the bridge (R23; SPEC-0007 R6) was summed one decimal addition
at a time, each rounded to the decimal type. SPEC-0007 R17 makes the same sum, shared with the
ratio methods, one exact sum rounded once (ADR 0019, the exact fraction). Where the amounts
together need more than the 28 to 29 significant digits of the decimal type the two sums differ
in the last digit, so the net financial position and the equity value of `dcf.fcff` can change.

The other totals of the DCF had the same defect. The equity bridge subtracted the net financial
position, the debt-like items and the non-controlling interests one at a time, each difference
rounded: the audit of issue #552 found an equity value one unit off in its last digit, and a
`FM-E008` on a partial difference although the equity value fits (reproducers in AC51). The
present value of the explicit flows, the value of operations, the enterprise value, the totals
of the bridge lines and, in each period of a build-up, the EBIT after taxes, the adjustments,
the FCFF, the interest after taxes and the FCFE were also added one decimal operation at a time.

### Maintainer decisions of 2026-12-25
- [x] **Decision 33. One exact net financial position.** `dcf.fcff` computes gross debt − cash
  + other items with the exact sum of SPEC-0007 R17, rounded once, and moves to version 7. The
  version is bumped although no realistic input and no golden case changes, because an output
  can change (AGENTS.md, method versions).
- [x] **Decision 34. The totals rule.** A total that the explain shows line by line is the
  exact sum of the values shown on its lines, rounded once (`wide::ROUNDING_CONVENTION`): a
  reader who adds the lines shown exactly and rounds once gets the same digits. The rule covers
  exactly two sets of totals: those of R56 in `dcf.fcff`, `dcf.fcfe` and `dcf.free_cash_flows`,
  and the ratio totals of SPEC-0007 (R17 and decision (e) of its second round of 2026-12-25:
  the margins, the sum of equity and non-current liabilities, the net financial position, the
  present value of CFADS and the headroom of a covenant). It is implemented once, as the exact
  sum of the exact fraction (`wide::Exact::sum`, called through `num::total`), and supersedes,
  for these totals, the "Totals" bullet of `docs/en/concepts/determinism.md`. The totals of a
  terminal technique nested in a DCF (for example the total assets of `tv.liquidation`) and the
  formulas of `tv.gordon` and `tv.h_model` follow their technique's own method, not this rule,
  until a separate pull request extends it. `tvm.npv`, `tvm.xnpv`, `tvm.present_value` and the
  net present value of the capital budgeting indicators follow it in pull request #557.
- [x] **Decision 35. `dcf.fcfe` version 5** (records Q1, put to the maintainer in pull request
  #555). `dcf.fcfe` refuses a net financial position (`FM-E019`), so Decision 33 alone changes
  none of its results. Decision 34 does: its present value of the explicit flows, its equity
  bridge and the build-up of its stages with lines follow the totals rule. `dcf.fcfe` moves to
  version 5 and `dcf.free_cash_flows` to version 5.

### Requirements (EARS)
- **R55** (Decision 33; amends R23) — THE ENGINE SHALL compute the net financial position of
  `dcf.fcff` as gross debt − cash + Σ other items exactly, rounded once to the decimal type
  (half to even), with its audit step; a sum beyond the decimal range is `FM-E008`, located as
  in version 6. The equity value is computed from that rounded value.
- **R56** (Decision 34; amends R4, R6, R23, R24, R25) — THE ENGINE SHALL compute, in
  `dcf.fcff`, `dcf.fcfe` and `dcf.free_cash_flows`, every total that the explain shows line by
  line as the exact sum of the values shown on its lines, each with its sign, rounded once to
  the decimal type (half to even): the present value of the explicit flows (the present values
  of the periods), the value of operations or the present value of the explicit FCFE and the
  terminal value, the total of the non-operating assets, the enterprise value, the totals of
  the debt-like items and of the non-controlling interests, the equity value, and in each
  period the EBIT after taxes, the adjustments, the FCFF, the interest after taxes and the
  FCFE. On the equity basis the present value of the explicit FCFE and the terminal value plus
  the non-operating assets is a total of its own, with its step, the counterpart of the
  enterprise value, so that the equity value of `dcf.fcfe` equals that of `dcf.fcff` without a
  net financial position to the last digit (R22 to R24). Only the total can exceed the decimal
  range (`FM-E008`, located as before), never a partial sum. A negative value written after an
  operator is written between parentheses. The totals are named in `explain.conventions` with
  `wide::ROUNDING_CONVENTION` (constitution II). The total of the non-operating assets, when
  any is given, is a step of its own, "Non-operating assets, total", like the totals of the
  claims (numerical audit N2 of pull request #555).

### Acceptance criteria (continued)
- **AC50** (R55) — Unit test (`crates/fairmark-core/tests/dcf_promotion.rs`): gross debt 10^19,
  cash 0 and two other items of −0.0000000004, on a value of operations of 100, give a net
  financial position of 9999999999999999999.999999999 and an equity value of
  −9999999999999999899.999999999, computed independently with Python `decimal` at 60 digits
  (version 6 gave 10000000000000000000); `meta.method_version` is 7; the conventions name the
  net financial position in the totals rule, with `wide::ROUNDING_CONVENTION`. Every golden
  case of the three methods passes unchanged.
- **AC51** (R56) — Unit tests (`dcf_promotion.rs`), expected values from Python `decimal` at 60
  digits: (A) a value of operations of 100, a net financial position of 7.14826E-23 −
  6.04660E-23 and one debt-like item of 47.1460073663 give the equity value
  52.853992633699999999999988983, the exact 52.8539926336999999999999889834 rounded once (the
  bridge rounded after each subtraction gave 52.85399263369999999999998898); (B) a cash of
  79228162514264337593543950300 and one debt-like item of 1000 give
  79228162514264337593543949400, with no `FM-E008`; on the equity basis, 100 +
  9999999999999999999999999900 − 0.4 − 0.4 gives 9999999999999999999999999999 (one claim at a
  time gave 10^28) and `meta.method_version` 5; the Python test of issue #165 (`dcf.fcfe`
  equals `dcf.fcff` without debt to the last digit) passes.
- **AC52** (R56) — Unit test (`dcf_promotion.rs`): the FCFF of a period with EBIT 10^28,
  taxes 0, D&A and capex 0.4 is 10^28 (one decimal operation at a time gave
  9999999999999999999999999999.6); with EBIT 2^96 − 1, D&A and capex 1 it is 2^96 − 1, no
  longer `FM-E008`; `meta.method_version` of `dcf.free_cash_flows` is 5. Every golden case of
  the three methods passes unchanged.

### Interfaces (changes)
- Method versions: `dcf.fcff` 6 → 7, `dcf.fcfe` 4 → 5 and `dcf.free_cash_flows` 4 → 5,
  numerical changes; the input and output contracts are unchanged (each new snapshot differs
  from the one before only in its version).
- Errors and warnings: no change. A partial sum beyond the decimal range no longer raises
  `FM-E008` when the total fits.

### Golden cases on `main`
None changes. No golden case pins the versions of the three methods, and none has amounts that
need more than the 28 to 29 significant digits of the decimal type together.

## Amendment of 2026-12-26 — Exact closed formulas of the projection (issue #561)

Status: **Approved by the maintainer on 2026-12-25 and 2026-12-26** (issue #561). The text above
stays Approved. Tier: numerical change. Commit scope: `dcf`.

The rule, as decided by the maintainer on 2026-12-25 (ADR 0019 decision 8 and the totals rule
of SPEC-0001 Decision 34): every closed formula is computed exactly and rounded once, and every
total that the explain shows line by line is the exact sum of the values shown on its lines,
rounded once, half to even, through the shared implementation (`num::total`,
`wide::Exact::sum`, `num::once`, `rates::pow`), never a new one. A step of one decimal operation
on the values it writes is already rounded once (the addition, subtraction, multiplication and
division of `Decimal` are correctly rounded: `crates/fairmark-core/tests/wide.rs`); a chain of
operations is computed exactly. Each step can be recomputed from what it writes.

### Problem
The DCF nests the terminal techniques of SPEC-0006, whose closed formulas this amendment makes
exact (SPEC-0006 R11, R12). The engine of the DCF also rounded inside three formulas of its
own: the growth of a `linear_decline` period, from + (to − from) × j / m, rounded after each
operation; a flow grown from the one before it, F × (1 + g), with 1 + g rounded first; the
implied growth of the last given period, F_N / F_(N−1) − 1, with the quotient rounded first.
The flow at t = 0 of an acquisition, −price + (value compared − value discounted), added two
differences one at a time.

### Requirements (EARS)
- **R57** (amends R4, R40 and R15 of the acquisition) — THE ENGINE SHALL compute in `dcf.fcff`
  and `dcf.fcfe`, each exactly from the values its step writes and rounded once, the growth of
  a `linear_decline` period (the same function, `num::linear_step`, as the linear rule of
  `series.project`), a flow grown from the flow before it (`num::grown`) and the implied growth
  of the last given period, computed as (F_N − F_(N−1)) / F_(N−1); the flow at t = 0 of an
  acquisition is a total of the totals rule. The terminal value of a nested technique follows
  SPEC-0006 R11 and R12. The closed formulas and the total are named in `explain.conventions`.

### Acceptance criteria (continued)
- **AC53** (R57) — `crates/fairmark-core/tests/exact_values.rs`, expected values from Python
  `fractions`: the growth of period 3 of a `linear_decline` stage from
  0.2664038783778396328781321449 to 0.6 over 4 periods is 0.4332019391889198164390660724
  (version 7: …725); the implied growth of 315.0032526665 after 39.19515986208721 is
  7.0367895876653156838209940254 (version 7: 7.036789587665315683820994025); the reproducer of
  SPEC-0006 AC7 gives the terminal value 7752.5284079444444444444444461 in `dcf.fcfe`;
  `meta.method_version` is 9 for `dcf.fcff` and 7 for `dcf.fcfe`.

### Interfaces (changes)
`dcf.fcff` 8 → 9, `dcf.fcfe` 6 → 7 (versions 8 and 6 are those of SPEC-0016 R42, pull request #557);
`dcf.free_cash_flows` does not change. No input or output
field changes. No golden case changes.
