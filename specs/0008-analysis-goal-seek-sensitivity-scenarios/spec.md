# SPEC-0008 — Analysis: goal seek, sensitivity tables, scenarios and tornado

| | |
| --- | --- |
| Status | Approved — 2026-11-07, maintainer decisions recorded below |
| Milestone | M2 (issue #45, WACC × g sensitivity grid); scenarios brought forward from M6 (part of issue #88) |
| Owner | @salvo8519 |
| Formula basis | Brent's root-finding method (bisection, secant, inverse quadratic interpolation) as commonly implemented; one- and two-way data tables, scenario analysis and tornado charts as practised in spreadsheet models; cross-checked against Brent's method written from its textbook formulation, bisection at 50 digits, `tvm.irr` and `pyxirr`, direct recomputation with numpy-financial and a hand-built spreadsheet data table |
| Related | ADR 0009 (themed methods, registry); ADR 0010 to be written (composition through the registry on JSON values, see Plan); SPEC-0002 (`tvm`), SPEC-0003 (`coc`), `dcf.fcff`; issues #45, #88 |

## Problem
A valuation is a point estimate built on assumptions the analyst is unsure of. Reviewers ask
the same questions every time: which discount rate gives this price (break-even), how the value
moves across a range of WACC and growth (data table), what the value is under a downside and an
upside case (scenarios), and which assumption matters most (tornado). Analysts answer them in
spreadsheets by hand, outside any audit trail. Fairmark can answer them deterministically by
running any registered method repeatedly, with every evaluation reproducible and every
convention reported.

## Scope
**In scope:** four methods in a new theme `analysis`, each generic over any registered method
that is not itself an analysis method: goal seek on one decimal input (`analysis.goal_seek`);
one-way and two-way sensitivity tables (`analysis.sensitivity`); named scenarios with deltas
against the base case (`analysis.scenarios`); tornado ranking of one output by swing
(`analysis.tornado`). Shared rules for JSON Pointers, evaluation caps, determinism and versioning.
**Out of scope:** Monte Carlo simulation (follow-up spec, see open question d); automatic bracket
expansion in goal seek (open question a); variables that are not decimals (integers such as
`periods`, enumerations, whole arrays); analysis of an analysis method; parallel evaluation;
pinning an inner method version in the input; charts (the output is data; rendering belongs to
adapters and reports).

## User stories
- As an analyst, I want the discount rate at which the DCF enterprise value equals an offer
  price, so that I can state the implied return of the offer.
- As an analyst, I want a WACC × g table of enterprise values in which invalid combinations
  (g ≥ WACC) are marked rather than aborting the table, so that I can paste it into a report.
- As an analyst, I want base, downside and upside scenarios with their deltas, so that the
  committee sees the range and its drivers in one result.
- As an AI agent, I want one generic contract for all four analyses, with typed errors for
  wrong pointers and caps, so that I can build requests from the method schema without guessing.

## Requirements (EARS)

### Common to all analysis methods
- **R1** — WHEN an analysis method runs, THE ENGINE SHALL evaluate the inner method named by
  `method` through the registry inside `fairmark-core`, at its current version, and SHALL record
  the inner method id and version in the result (`inner_method.id`, `inner_method.version`).
- **R2** — IF `method` names an analysis method, THEN THE ENGINE SHALL return `FM-E017`
  (nested analysis not supported); IF it names no registered method, THEN `FM-E007`.
- **R3** — THE ENGINE SHALL interpret every `variable`, override `pointer` and `output` as an
  RFC 6901 JSON Pointer. A variable or override pointer SHALL resolve, in `base_input`, to an
  existing member whose value is a decimal (a JSON number or a string that parses as a
  decimal); an output pointer SHALL resolve, in the `value` of the inner result, to a decimal.
  IF a pointer does not resolve, uses the `-` array token, or resolves to a non-decimal value,
  THEN THE ENGINE SHALL return `FM-E015` naming the pointer. Variable and override pointers are
  checked before any evaluation; output pointers on the first evaluation.
- **R4** — WHEN the engine sets a variable, THE ENGINE SHALL write the decimal as a JSON string
  at the pointer and leave every other member of `base_input` unchanged; the inner method
  validates each resulting input and its errors keep their own codes.
- **R5** — THE ENGINE SHALL bound the number of inner evaluations of one request by 10,000,
  and the evaluations × values of `base_input` by 1,000,000 (amended at implementation after the
  numerical audit: the cost of an evaluation grows with the input, so the first bound alone did
  not make the cost predictable).
  IF the evaluations a request needs (for goal seek: 2 + `max_iterations`) exceed this cap,
  THEN THE ENGINE SHALL return `FM-E016` before the first evaluation. `max_iterations` above
  1,000 or below 1 is `FM-E001`.
- **R6** — THE ENGINE SHALL evaluate sequentially in a fixed, documented order (bracket ends
  then iterations; table rows then columns; scenarios and tornado variables in declaration
  order, low before high), so that the same input and versions produce the same output bit for
  bit, including the order of `explain.steps`.
- **R7** — THE ENGINE SHALL compute `meta.input_hash` over the whole analysis input, with
  `base_input` in canonical form (object keys sorted recursively), so that requests differing
  only in key order hash identically.
- **R8** — THE ENGINE SHALL publish the input schema of each analysis method with `base_input`
  as a free JSON object; the analysis schema SHALL NOT depend on the schema of any inner method.
- **R9** — WHEN running `analysis.sensitivity`, `analysis.scenarios` or `analysis.tornado`,
  THE ENGINE SHALL first evaluate `base_input` unchanged and report its outputs as the base
  case; IF that evaluation fails, THEN THE ENGINE SHALL return its error unchanged.

### Goal seek
- **R10** — WHEN given `method`, `base_input`, `variable`, `output`, `target` and
  `bracket` [low, high], THE ENGINE SHALL find x in [low, high] such that
  |output(x) − target| ≤ `tolerance` by Brent's method, and return the solution, the achieved
  output, the residual (achieved − target), the iterations, the solved input and the full
  inner result at the solution. IF an end of the bracket already satisfies the tolerance,
  THEN THE ENGINE SHALL return it with zero iterations (low first).
- **R11** — IF low ≥ high or `tolerance` ≤ 0, THEN THE ENGINE SHALL return `FM-E001`; IF
  output(low) − target and output(high) − target have the same strict sign and neither end
  satisfies the tolerance, THEN THE ENGINE SHALL return `FM-E013` (target not bracketed)
  reporting both values.
- **R12** — IF the tolerance is not met within `max_iterations`, THEN THE ENGINE SHALL return
  `FM-E014` (goal seek did not converge) reporting the best x and its residual.
- **R13** — THE ENGINE SHALL report one explain step per evaluation (bracket low, bracket high,
  then each iteration with its step type: bisection, secant or inverse quadratic
  interpolation, and the output and residual in the formula), and in `explain.conventions` the
  algorithm, the tolerance and its units, the iteration cap, the bracket and the minimum step.
- **R14** — IF an inner evaluation fails during goal seek, THEN THE ENGINE SHALL return that
  error unchanged (a root search over a partly undefined function is not defined).

### Sensitivity
- **R15** — WHEN given `rows` (a variable and a list of values) and optionally `columns`
  (another variable and values), THE ENGINE SHALL evaluate the inner method once per cell with
  both variables set, in row-major order, and return the selected `output` per cell, the axes
  and the base case. Row and column variables SHALL differ (`FM-E001` otherwise).
- **R16** — IF the evaluation of a cell fails with any code other than `FM-E012`, THEN THE
  ENGINE SHALL record that code and message in the cell and continue; `FM-E012` (a defect)
  SHALL abort the request. The number of failed cells SHALL be reported.
- **R17** — THE ENGINE SHALL report one explain step per successful cell (variable values in the
  label, output value as the step value) and in `explain.conventions` the inner method and
  version, the output pointer, the evaluation order and the per-cell error rule.

### Scenarios
- **R18** — WHEN given named scenarios, each a list of overrides (pointer, decimal value), and a
  list of `outputs`, THE ENGINE SHALL evaluate each scenario on `base_input` with its overrides
  applied and return, per scenario and per output, the value, the delta (scenario − base) and
  the relative delta (delta / base, `null` when the base output is zero). Scenario names SHALL
  be unique, non-empty and without leading or trailing spaces; pointers within one scenario SHALL be unique (`FM-E001` otherwise).
- **R19** — IF a scenario fails, or its deltas overflow the decimal range, THEN THE ENGINE SHALL
  record the error in that scenario under the rule of R16 and continue.

### Tornado
- **R20** — WHEN given a list of variables, each with `low` < `high`, and one `output`, THE
  ENGINE SHALL evaluate the output with each variable set to its low and to its high value, the
  others at base, and return per variable the two outputs, the swing (output at high − output
  at low) and its absolute value, ranked by absolute swing in descending order, ties kept in
  declaration order.
- **R21** — IF variables repeat or `low` ≥ `high`, THEN THE ENGINE SHALL return `FM-E001`; IF
  any evaluation fails, THEN THE ENGINE SHALL return its error unchanged (a ranking with
  missing swings is not defined).

### Budget and errors
- **R22** — THE ENGINE SHALL complete a 21 × 21 sensitivity table on `dcf.fcff` with ten
  forecast years within the budget stated in the acceptance criteria.
- **R23** — THE ENGINE SHALL document the new error codes in `docs/en/reference/errors.md`.

## Conventions and parameters
| Convention | Options | Default | Source |
| --- | --- | --- | --- |
| Root-finding algorithm | Brent's method | fixed in v1 | common practice; textbook formulation (Numerical Recipes `zbrent`), as in `scipy.optimize.brentq` |
| Bracket | explicit [low, high] | required | explicit and auditable; no automatic search in v1 |
| Tolerance | absolute, on the output, in output units | 0.000000001 | stated on the output so it reads in the analyst's units (currency, rate); documented in the schema |
| Iteration cap | 1 to 1,000 | 100 | fixed bound, reported |
| Minimum step on the variable | 10^-24 × max(1, \|x\|) | fixed in v1 | keeps Brent's step above decimal resolution; reported |
| Evaluation cap per request | 10,000 evaluations, and 1,000,000 evaluations × values of `base_input` | fixed | predictable cost |
| Failed table cells and scenarios | recorded per cell (R16) | recorded | spreadsheet data tables show an error per cell; open question b |
| Tornado shocks | explicit low and high | required | open question c |
| Relative delta when the base output is zero | `null` | fixed | no silent defaults |
| Override encoding | decimal written as a JSON string | fixed | keeps exactness |

## Acceptance criteria
- **AC1** (R10) — Goal seek on `tvm.npv` (`/rate`, output `/npv`, target 0, bracket [0, 1],
  tolerance 1e-18) for flows [-1000, 300, 400, 500] matches `tvm.irr` within 1e-15 and
  `pyxirr.irr` within a relative 1e-9; the engine reproduces the iteration count and solution
  (within 1e-24) of Brent's method written independently from its textbook formulation in
  `scripts/reference_analysis.py`. (Amended at implementation: `pyxirr` is already a test
  oracle; `scipy` would be a new, heavy dependency for the same evidence.)
- **AC2** (R10) — Goal seek on `dcf.fcff` for `/discount_rate` such that `/enterprise_value`
  equals a target matches the reference script (Python `decimal`, 50 digits, bisection to
  1e-30) within 1e-12 and reproduces the textbook Brent path; the residual is at most the
  tolerance; `solved_input` at `/discount_rate` is a JSON string.
- **AC3** (R11) — A bracket that does not contain the target returns `FM-E013`; low ≥ high and
  tolerance 0 return `FM-E001`; a bracket end that meets the target returns it with 0
  iterations.
- **AC4** (R12) — The case of AC2 with `max_iterations` 1 returns `FM-E014`; a step-function
  output (discontinuous at the target) returns `FM-E014`, never a false solution.
- **AC5** (R13) — The explain of AC1 has 2 + iterations evaluation steps in order, then one
  solution step; each iteration is labelled with one of the three step types; the conventions name the algorithm,
  tolerance, cap, bracket and minimum step.
- **AC6** (R15, R17) — A 5 × 5 WACC × g table on `dcf.fcff` matches the reference script within
  1e-9 currency units and numpy-financial recomputation within a relative 1e-9. (Amended at
  implementation: the hand-built spreadsheet table is replaced by the property test of AC8,
  which compares every cell with a direct run; a spreadsheet adds no independent evidence
  beyond the 50-digit reference.)
- **AC7** (R16) — In the table of AC6, cells with g ≥ WACC carry `FM-E004` and every other cell
  equals its value in a table without those cells; the failed-cell count is correct; an
  injected `FM-E012` aborts the request (unit test).
- **AC8** (R4, R15) — Property: every cell equals `registry::run` on the inner method with the
  overridden input; a one-way table equals the corresponding column of a two-way table.
- **AC9** (R18, R19) — Three scenarios on `dcf.fcff` match the reference script; deltas equal
  scenario − base exactly; relative delta is `null` where the base output is zero; a scenario
  with an invalid override records its error and the others are returned.
- **AC10** (R20) — A tornado on `dcf.fcff` with four variables matches the reference ranking and
  swings; on `tvm.npv` at rate 0 two cash flows shocked by ±1 tie and keep declaration order.
- **AC11** (R3) — Each returns `FM-E015`: missing member, array index out of range, `-` token,
  pointer without leading `/`, variable pointing to a non-decimal (`/timing`), output pointing
  to an array (`/present_values`).
- **AC12** (R2) — `method: "analysis.sensitivity"` returns `FM-E017`; `method: "x.y"` returns
  `FM-E007`.
- **AC13** (R5) — A 101 × 100 table returns `FM-E016` without evaluating the inner method;
  `max_iterations` 1001 returns `FM-E001`.
- **AC14** (R6, R7) — Running each golden request twice yields byte-identical JSON; permuting
  the keys of `base_input` leaves `meta.input_hash` and `value` unchanged.
- **AC15** (R4) — Base inputs giving a value as the number `0.1` or the string `"0.1"` produce
  identical analysis values.
- **AC16** (R8) — `schemas/analysis.*/v1.json` describe `base_input` as an object with no inner
  schema; contract cases in `tests/contracts/analysis.*.yaml` pass.
- **AC17** (R22) — A test runs the 21 × 21 table of R22 in the test profile on CI and asserts
  442 evaluations and a wall time below 10 seconds; an ignored release-mode test records the
  target of 250 milliseconds on the reference CI runner (not gating, so the gate cannot flake).
- **AC18** (R9) — A base input that the inner method rejects returns the inner error code.
- **AC19** (R14) — A bracket end at which the inner method fails returns that inner code.
- **AC20** (R1) — Every analysis result reports `inner_method` equal to the registry catalogue
  entry of the inner method.
- **AC21** (R23) — `docs/en/reference/errors.md` lists the new codes; `scripts/docs_sync.py`
  passes.

## Interfaces
- Method ids: `analysis.goal_seek`, `analysis.sensitivity`, `analysis.scenarios`,
  `analysis.tornado`, all version 1.
- Input schema changes: additive (four new methods; no existing schema changes).
- Common input fields: `method` (id), `base_input` (object). Goal seek: `variable`, `output`,
  `target`, `bracket` [low, high], `tolerance`, `max_iterations`. Sensitivity: `output`,
  `rows {variable, values}`, `columns {variable, values}` (optional). Scenarios: `outputs`,
  `scenarios [{name, overrides [{pointer, value}]}]`. Tornado: `output`,
  `variables [{variable, low, high}]`.
- Output fields: all carry `inner_method {id, version}`. Goal seek: `solution`, `achieved`,
  `residual`, `iterations`, `tolerance`, `solved_input`, `inner_value` (the `value` of the inner
  result; running the inner method on `solved_input` reproduces it with its full explain). Sensitivity: `base`,
  `rows`, `columns`, `cells` (each `{value}` or `{error {code, message}}`), `failed_cells`.
  Scenarios: `base [{output, value}]`, `scenarios [{name, value [{output, value, delta,
  relative_delta}] | error}]`, `failed_scenarios`. Tornado: `output`, `base`, `ranking
  [{variable, low, high, output_low, output_high, swing, abs_swing}]`. (Aligned with the
  implementation: `failed_scenarios` and the tornado `output` were added; empty axes, outputs,
  scenarios or variables and repeated outputs are `FM-E001`.)
- New error codes (provisional, next free at implementation): `FM-E013` target not bracketed,
  `FM-E014` goal seek did not converge, `FM-E015` invalid analysis pointer, `FM-E016`
  evaluation cap exceeded, `FM-E017` nested analysis not supported. `FM-E005` is not reused:
  its documented meaning is the IRR and XIRR solver, and codes never change meaning. `FM-E001`
  is not reused for pointers: the inner method already reports invalid inputs as `FM-E001`, and
  an agent must be able to tell a wrong pointer from a wrong base input.
- Schema versioning: an inner method version bump does not change any analysis schema; the
  analysis result records the inner version actually run, and reproduction needs the engine
  version in `meta`.

## Decisions
The maintainer accepted every recommendation on 2026-11-07: explicit bracket, per-cell
errors, explicit tornado shocks, Monte Carlo in a follow-up spec, and composition through the
registry for the analysis theme (ADR 0010). Results must never be ambiguous: agents combine and
interpret them, the engine guarantees that each one is exact, validated and verified.

Amendments made at implementation (AC1, AC2, AC5, AC6, R5, R18, R19, interfaces), approved
by the maintainer on 2026-11-08: the work bound of R5, overflowing deltas recorded in their
scenario (R19), and the spreadsheet table of AC6 replaced by the property test of AC8.

### Questions as asked
- [x] **a. Automatic bracket expansion in goal seek v1?** Recommended: no. An explicit bracket is
  auditable and fails loudly with `FM-E013`; expansion adds a second convention (growth factor,
  limits) for little gain. Revisit with user feedback; it can be added as an optional field.
- [x] **b. Per-cell errors or fail-fast in tables and scenarios?** Recommended: per-cell (R16).
  A WACC × g table naturally contains g ≥ WACC cells, and spreadsheet data tables show an error
  per cell. Defects (`FM-E012`) still abort. An `on_error: "fail"` option can be added later.
- [x] **c. Symmetric percentage shocks in tornado as a convenience?** Recommended: explicit low
  and high only. "±10% on a 9% rate" is ambiguous (8.1–9.9% or 8–10%); explicit values remove
  the ambiguity and an adapter can still offer a helper that writes them.
- [x] **d. Monte Carlo with a seeded generator in a follow-up spec?** Recommended: yes, a
  separate spec with a named generator (PCG64), the seed and the generator name in the input
  and in `explain.conventions`, and distributions sampled in decimal arithmetic.

## Amendment A of 2026-12-23 — Where the errors and warnings of the evaluated method point (issue #200)

Status: **Approved** by the maintainer on 2026-12-23 (in chat): every open question decided as recommended (A1 to A7). The base text above stays Approved. This
amendment rewrites R9, R14, R16, R19 and R21 where they say that an inner error is returned or
recorded "unchanged" (their new wording is given below, the rest of each requirement is
unchanged), adds R24 to R30 and acceptance criteria AC22 to AC33. It is written against the
released versions `analysis.goal_seek` 3, `analysis.sensitivity` 3, `analysis.scenarios` 3 and
`analysis.tornado` 3, and the field names of those versions (`variable_pointer`,
`output_pointer`, `output_pointers`). Commit scope: `analysis`. Roadmap task: issue #200 in the
M2 epic "Analysis" (`roadmap/roadmap.yaml`), which gains `spec: "0008"` with this amendment.

### What is on main today
Read on 2026-12-23 in `crates/fairmark-core/src/analysis/mod.rs`, `goal_seek.rs`,
`error.rs`, `diagnostics.rs` and `registry.rs`:

- Every error of the evaluated method already leaves the analysis with its `pointer`,
  `pointers` and `missing_any_of` prefixed by `/base_input` (`Inner::evaluate`,
  `Inner::evaluate_reported`, `Inner::check_input`, through `FairmarkError::under`), as ADR 0014
  G5 requires since the review of #279. Golden case
  `tests/golden/analysis.goal_seek/error-report-inner-pointer.yaml` asserts it.
- The warnings, `not_computed` entries and checks of the reported evaluation (the base case;
  for goal seek the solved evaluation) carry their input pointers under `/base_input`
  (`Warning::nested`, `NotComputed::nested`, `Check::nested`, SPEC-0012 R14).
- Pull request #516 gives warning `FM-W001` on a value of `base_input` the fix of the evaluated
  method (`registry::base_input_reading_fix`): the pointer of the warning is under
  `/base_input`, and the fix is looked up with that prefix removed. The fix text names the
  fields in the terms of the evaluated method (for example `principal`).

So the literal request of #200 holds for the pointer fields of a report. Four defects remain:

1. **The spec says "unchanged".** R9, R14 and R21 say the inner error is returned unchanged;
   the engine prefixes its pointers. Two readings of one rule (constitution IX).
2. **A value the analysis wrote is located where it was not given.** When the inner method
   refuses a value the analysis set (an axis value, an override, the `low` or `high` of a
   tornado variable, the point goal seek evaluates), the report names `/base_input/<p>`, whose
   value in the input sent is not the value refused. Example: goal seek on `tvm.npv` with
   `variable_pointer` `/rate`, `base_input.rate` 0.1 and `bracket` [−2, 0.5]: the first
   evaluation, with the rate at −2, is refused with `FM-E003` at `/base_input/rate`, whose value
   in the request is 0.1 and valid; the field to correct is `/bracket/0`. A tornado whose growth
   variable has `high` 0.12 above a `wacc` of 0.09 is refused at
   `/base_input/terminal/tv.gordon/growth`, which holds 0.02. The fix the pointer implies is the
   opposite of the right one: an agent edits `base_input` and the request fails again.
3. **Messages do not say which input they speak of.** The message and the fix of an inner error
   keep the pointers within `base_input` (ADR 0014 G5), and nothing in the text says so. The
   analysis has its own fields with plain names (`/method`, `/target`, `/tolerance`,
   `/bracket`, `/rows`); an inner field with the same name reads the same, with an opposite fix.
4. **Errors recorded in a cell or a scenario have no pointer.** A cell of a table or a scenario
   that fails holds `{code, message}` only (`CompactErrorReport`): an agent can locate the
   field only by parsing the message, which is not part of the contract (G5: "its wording may
   change between releases").

### User stories
- As an analyst, I want the error of a goal seek or a tornado to name the bracket end or the
  shock I typed, so that I correct that value and not the base case.
- As an AI agent, I want every pointer of an error or a warning to resolve in the request I
  sent, at the value that was refused, so that I map it back to the field I wrote without
  parsing a message.
- As an AI agent reading a sensitivity table, I want each failed cell to carry the pointer of
  the axis value that caused it, so that I can report "growth 0.08 is not below WACC 0.07"
  from fields, not from text.

### Requirements (EARS)
Rewritten requirements (the text in force after approval):

- **R9** (rewritten) — WHEN running `analysis.sensitivity`, `analysis.scenarios` or
  `analysis.tornado`, THE ENGINE SHALL first evaluate `base_input` unchanged and report its
  outputs as the base case; IF that evaluation fails, THEN THE ENGINE SHALL return the error of
  the evaluated method with its code, `reason` and `expected` unchanged, its pointers located by
  R24 and its message and fix scoped by R26.
- **R14** (rewritten) — IF an inner evaluation fails during goal seek, THEN THE ENGINE SHALL
  return that error with its code, `reason` and `expected` unchanged, located by R24 and scoped
  by R26 (a root search over a partly undefined function is not defined).
- **R16** (rewritten) — IF the evaluation of a cell fails with any code other than `FM-E012`,
  THEN THE ENGINE SHALL record that error in the cell as R27 states and continue; `FM-E012` (a
  defect) SHALL abort the request. The number of failed cells SHALL be reported.
- **R19** (rewritten) — IF a scenario fails, or its deltas overflow the decimal range, THEN THE
  ENGINE SHALL record the error in that scenario as R27 states and continue.
- **R21** (rewritten) — IF variables repeat or `low` ≥ `high`, THEN THE ENGINE SHALL return
  `FM-E001`; IF any evaluation fails, THEN THE ENGINE SHALL return its error with its code,
  `reason` and `expected` unchanged, located by R24 and scoped by R26 (a ranking with missing
  swings is not defined).

New requirements:

- **R24** — Location of an inner pointer. For every evaluation of the inner method, and for the
  validation of the input it evaluates first, THE ENGINE SHALL keep the list of the values it
  wrote into `base_input`, as pairs (inner pointer p, analysis field f that supplied the value):
  | Evaluation | Pairs (p, f) |
  | --- | --- |
  | Base case of sensitivity, scenarios, tornado | none |
  | Goal seek, the variable at `low` (its validation and its evaluation) | (`variable_pointer`, `/bracket/0`) |
  | Goal seek, the variable at `high` | (`variable_pointer`, `/bracket/1`) |
  | Goal seek, any other point, the solved evaluation included | (`variable_pointer`, `/bracket`) |
  | Sensitivity, cell (i, j) | (`rows.variable_pointer`, `/rows/values/i`), and (`columns.variable_pointer`, `/columns/values/j`) when columns are given |
  | Scenario k | (`overrides[m].pointer`, `/scenarios/k/overrides/m/value`) for every override m |
  | Tornado, variable k at its low or high value | (`variables[k].variable_pointer`, `/variables/k/low` or `/variables/k/high`) |

  The solved evaluation of goal seek uses the row of the point it solved at: `/bracket/0` or
  `/bracket/1` when the solution is a bracket end, `/bracket` otherwise.
  THE ENGINE SHALL write every input pointer q of what the evaluated method reports as f when q
  is equal to p of a pair (RFC 6901 gives each location one text, so equality is equality of
  the strings), and as `/base_input` followed by q otherwise; the empty pointer, the inner input
  as a whole, becomes `/base_input`. This applies to the error report (`pointer`, `pointers`,
  `missing_any_of`), to the pointer of a warning whose root is the input, and to the input
  pointers of `not_computed` (`missing_any_of`, `permitted[].pointer`,
  `inputs_to_change_pointers`) and of checks (`pointers`). Result pointers keep the rule of
  SPEC-0012 R14 (under `/value/inner_value` for goal seek, `null` otherwise). A pointer that
  names an object holding a written value, rather than the value, is not equal to p and is
  written under `/base_input` (variables and overrides are decimals, so no pointer lies below
  p). Each pair is a function: R15 keeps the row and column variables apart, R18 the pointers
  within a scenario, and a tornado evaluation sets one variable.
- **R25** — THE ENGINE SHALL return an error report rewritten by R24 in the canonical order of
  ADR 0014 (maintainer decision of 2026-11-17) of the rewritten pointers, the top level equal to
  the first entry, and SHALL merge two entries that R24 makes identical into one.
- **R26** — Scope of the text. THE ENGINE SHALL keep the message and the fix of an error, and
  the message of a warning, of the evaluated method as that method wrote them (their pointers
  within its input), and SHALL put before each one scope clause that names the input they
  refer to: `<method id> on base_input: ` for an evaluation that writes no value, and
  `<method id> on base_input with <p1> = <v1>, <p2> = <v2>: ` otherwise, the pairs in the order
  of R24 (rows before columns, overrides in the order given), each value in the canonical text
  of a decimal (ADR 0019 C6). A fix that is `null` stays `null`. `expected` is unchanged: it
  holds literal values (the values of an enumeration, or the keys an object accepts, relative
  to the object at `pointer`) or descriptions in plain words, never a pointer (ADR 0014 G5), so
  it needs no clause. (Clarified on 2026-12-23, see the clarification below: one `expected`
  quotes a pointer, that of `FM-E004` for a growth not below the rate of a terminal value or a
  perpetuity; inside an analysis it is written in words, in a direct call it is unchanged.)
  The fix can name fields, in the terms of the evaluated method (for example the fix of #516
  names `principal`), hence the clause. The wording is guidance, not
  contract (ADR 0014 G5); the clause is what makes the text unambiguous to a human reader, the
  pointers of R24 are what an agent reads.
- **R27** — Error recorded in a cell or a scenario. THE ENGINE SHALL record, for a cell or a
  scenario that fails, the top-level entry of the inner report after R24 and R25:
  `{code, message, pointer, pointers, reason}`, with `code` and `reason` of the inner error, the
  message scoped by R26, `pointer` and `pointers` located by R24; `pointer` is `null` and
  `pointers` empty when the inner error locates no field, and `reason` is `null` when the code
  has one meaning only. An error of the analysis itself recorded in a scenario (deltas beyond
  the decimal range, R19) has `pointer` `null`, `pointers` empty and the `reason` of its code.
  `expected`, `fix` and `missing_any_of` are not recorded (Open question A4).
- **R28** — Warnings of the reported evaluation. THE ENGINE SHALL locate the input pointer of
  every warning an analysis reports for the evaluation it reports (the base case; for goal seek
  the solved evaluation) by R24, and scope its message by R26. In goal seek a warning of the
  solved evaluation at the variable (for example `FM-W004` when the variable is the perpetual
  growth) is located at the bracket field of R24, never at `/base_input/<variable>`, whose value
  goal seek does not use. The reading warnings (`FM-W001`, `FM-W017`, `FM-W018`) of the values
  of `base_input` keep their pointers under `/base_input` and the exclusion of the value goal
  seek replaces (`registry::replaced_value`); the fix that #516 adds to `FM-W001` from the
  evaluated method is preceded by the clause `<method id> on base_input: ` (Open question A6).
- **R29** — Versions. THE ENGINE SHALL publish `analysis.goal_seek` and `analysis.tornado` as
  version 4: the `pointer` and `pointers` of a report are stable between releases (ADR 0014 G5,
  `docs/en/reference/errors.md`), and R24 changes them for the same input in these two methods.
  Their input and output schemas are those of version 3, except descriptions that state the
  rules of this amendment. `analysis.sensitivity` and `analysis.scenarios` SHALL also be
  published as version 4 (clarification of 2026-12-23, below): their top-level pointers do not
  change, but the error recorded in a cell or a scenario gains three properties, and one method
  version gives the same output, bit for bit, in every release (constitution I); their v3
  snapshots are not edited. No input changes and no number changes in any of the four (Open
  question A3, extended by the maintainer).
- **R30** — Documentation. THE ENGINE's documentation SHALL state R24 to R28 where today it
  says "under `/base_input`": `docs/en/reference/errors.md` (introduction and the `pointer`
  row), `docs/en/reference/warnings.md` ("Warnings inside an analysis"), the four methodology
  pages, the concept page of the analyses, `docs/en/reference/migration.md` (a section for this
  change) and ADR 0014 G5, whose sentence "an error of the method evaluated by an analysis is
  located under `/base_input`" is amended by a maintainer decision recorded in the ADR (Open
  question A7). The Italian edition follows through `/translate`.

### Conventions and parameters (additions)
| Convention | Options | Default | Source |
| --- | --- | --- | --- |
| Location of an inner pointer | (a) always `/base_input` + p; (b) the analysis field that supplied the value, otherwise `/base_input` + p | (b), fixed | ADR 0014 G5 ("`pointer` is the field to correct"); constitution IX; Open question A1 |
| Goal seek variable | `/bracket/0`, `/bracket/1` at an end, `/bracket` inside | fixed | R24; Open question A2 |
| Scope clause of messages and fixes | `<method id> on base_input[ with <p> = <v>, ...]: ` | fixed, guidance | R26 |
| Error of a cell or a scenario | `{code, message, pointer, pointers, reason}`, top-level entry | fixed | R27; Open questions A4, A5 |

These are rules of the report, not conventions that change a number: no `explain.conventions`
entry is added. The per-cell error rule already reported by sensitivity (R17) gains "with the
pointer of the axis value that caused it".

### Computability, defaults and checks (additions)
| Output | Inputs it needs | When an input is missing | Checks it takes part in |
| --- | --- | --- | --- |
| `cells[i][j].error.pointer`, `.pointers`, `.reason` (sensitivity) | the inner error of that cell | not applicable: present exactly when the cell holds an error; `pointer` `null` and `pointers` `[]` when the inner error names no field; `reason` `null` when the code has one meaning | none |
| `scenarios[k].error.pointer`, `.pointers`, `.reason` (scenarios) | the inner error of that scenario, or the overflow of its deltas | as above; the overflow of R19 has `pointer` `null` | none |
| `pointer`, `pointers`, `missing_any_of` of a top-level error of an analysis | the inner report and the pairs of R24 | not applicable: no default, no missing input | the property of AC31: every pointer resolves in the request sent |

No output becomes not computable and no default is added. Best effort is unchanged: a table or
a set of scenarios with failed entries still returns every entry it can.

### Acceptance criteria (continued)
Expected values are written from R24 to R27 and from the input schemas, not from the engine's
output, as for `error-report-inner-pointer.yaml`. The inner code and `reason` of each case are
those a direct run of the inner method on the evaluated input returns (that direct run is the
independent check of the code).

- **AC22** (R14, R24) — Golden `tests/golden/analysis.goal_seek/error-bracket-end-refused.yaml`:
  `tvm.npv`, `base_input` `{rate: "0.1", cash_flows: ["-100", "60", "60"]}`, `variable_pointer`
  `/rate`, `output_pointer` `/npv`, `target` 0, `bracket` ["-2", "0.5"]. Expected `FM-E003`,
  `pointer` `/bracket/0`; no entry names `/base_input/rate`; the same input with
  `bracket` ["0.01", "0.5"] is solved (unchanged behaviour).
- **AC23** (R21, R24) — Golden `tests/golden/analysis.tornado/error-variable-high-refused.yaml`:
  the input of `dcf-four-drivers.yaml` with the growth variable's `high` "0.12" (above `wacc`
  0.09). Expected `FM-E004` with `pointer` `/variables/2/high` and `pointers`
  [`/variables/2/high`, `/base_input/wacc`] (the growth, then the rate it must stay below, as
  `dcf.fcff` orders them).
- **AC24** (R16, R24, R27) — Golden `tests/golden/analysis.sensitivity/cell-error-pointers.yaml`:
  the input of `wacc-g-5x5.yaml`. Cell (0, 4) holds `FM-E004` with `pointer`
  `/columns/values/4`, `pointers` [`/columns/values/4`, `/rows/values/0`] and the `reason` of a
  direct run; every value of the table equals `wacc-g-5x5.yaml`.
- **AC25** (R19, R24, R27) — Golden
  `tests/golden/analysis.scenarios/scenario-error-pointers.yaml`: the input of
  `dcf-three-cases.yaml`. Scenario 2 (`impossible`) holds `FM-E004` with `pointer`
  `/scenarios/2/overrides/0/value` and `pointers`
  [`/scenarios/2/overrides/0/value`, `/base_input/wacc`].
- **AC26** (R24) — A field the evaluation did not write stays under `/base_input`: a one-way
  table on the input of `wacc-one-way.yaml` with a row value of `wacc` 0.01, below the growth
  0.02, records in that cell `FM-E004` with `pointer` `/base_input/terminal/tv.gordon/growth`
  and `pointers` [`/base_input/terminal/tv.gordon/growth`, `/rows/values/k`] (unit test or
  golden).
- **AC27** (R9, R24) — The base case writes nothing: a sensitivity whose `base_input` has a
  growth of 0.2 (above `wacc` 0.09) and whose rows vary `/wacc` returns `FM-E004` with
  `pointer` `/base_input/terminal/tv.gordon/growth` and `pointers` containing
  `/base_input/wacc`, not `/rows/values/k`. `error-report-inner-pointer.yaml` passes unchanged.
- **AC28** (R26) — Unit tests: the message of AC22 starts with
  `tvm.npv on base_input with /rate = -2: ` and the rest equals the message of a direct run of
  `tvm.npv` with `rate` −2; the message of AC27 starts with `dcf.fcff on base_input: `; a cell
  message of AC24 starts with `dcf.fcff on base_input with /wacc = 0.07,
  /terminal/tv.gordon/growth = 0.08: ` (the values of that cell); a `null` fix stays `null`.
- **AC29** (R25) — Property, on every golden and contract input of the four analyses with one
  field changed in turn: every error report is in the canonical order of its pointers after
  R24, the top level equals the first entry, and no two entries are equal.
- **AC30** (R28) — Golden `tests/golden/analysis.goal_seek/solved-warning-at-variable.yaml`:
  goal seek on `dcf.fcff` with `variable_pointer` `/terminal/tv.gordon/growth`, nominal terms
  and `inflation` given, and a target whose solution lies inside the bracket and below the
  inflation, so that the solved evaluation raises `FM-W004`. Expected: `FM-W004` at `/bracket`;
  no warning names `/base_input/terminal/tv.gordon/growth`. The solution comes from the
  reference script (`scripts/reference_analysis.py`), as AC2.
- **AC31** (R24) — Property, the agent's view: for random cells, scenarios, tornado shocks and
  goal seek brackets built on the golden inputs, every input pointer of every error, recorded
  error and warning an analysis reports resolves in the request sent (RFC 6901), and, when it
  names a value the analysis wrote, the decimal there equals the decimal the inner method
  refused at the inner pointer of the evaluated input.
- **AC32** (R29, clarified on 2026-12-23) — `meta.method_version` is 4 for the four analyses;
  every `schemas/analysis.*/v3*.json` is unchanged from `main`; the `v4.json` of each differs
  from its `v3.json` only in descriptions, the `v4.output.json` of goal seek and tornado from
  their `v3.output.json` only in descriptions, and the `v4.output.json` of sensitivity and
  scenarios from their `v3.output.json` only by the properties `pointer`, `pointers` and
  `reason` of the recorded error and the definition of `reason`; every `value` and
  `meta.input_hash` of the golden cases of the four methods is byte-identical to `main`, except
  the `message` of a recorded error (R26) and the three new properties.
- **AC33** (R30) — `docs/en/reference/errors.md`, `warnings.md`, `migration.md`, the four
  methodology pages and ADR 0014 G5 state R24 to R28; `scripts/docs_sync.py` and
  `scripts/i18n.py check` pass.

### Golden cases on `main` that change
None. Checked on 2026-12-23 in `tests/golden/analysis.*/`:

| File | What it asserts | Effect of the amendment |
| --- | --- | --- |
| `analysis.goal_seek/error-report-inner-pointer.yaml` | `FM-E001` at `/base_input/bogus`, `reason` `unknown_field`, one entry | none: `bogus` is not the variable, so it stays under `/base_input` (R24) |
| `analysis.goal_seek/nested-analysis.yaml`, `variable-not-a-decimal.yaml`, `no-convergence.yaml`, `target-not-bracketed.yaml` | codes `FM-E017`, `FM-E015`, `FM-E014`, `FM-E013`, errors of the analysis itself | none |
| `analysis.sensitivity/wacc-g-5x5.yaml` | `/cells/0/4/error/code` and `/cells/1/4/error/code` `FM-E004` | none asserted; the cells gain `pointer`, `pointers`, `reason` and a scoped message, which no expectation reads |
| `analysis.scenarios/dcf-three-cases.yaml` | `/scenarios/2/error/code` `FM-E004` | as above |
| `analysis.sensitivity/diagnostics-of-the-base-evaluation.yaml` | `FM-W012` at `/base_input/net_financial_position`, `FM-W016` at `/method` | none: base case, no pair |
| the other seven files | values of successful runs | none |

The four new files of AC22 to AC25 and AC30 are added, not edited, so no protected file is
touched. The Rust unit tests and Python tests that compare whole messages of analysis errors
are updated with R26 in the implementation pull request (they are not golden cases).

### Contract consequence and release note
- `analysis.goal_seek` 3 → 4 and `analysis.tornado` 3 → 4 (R29). Not a numerical change: no
  value moves; the commit has no `Numerical-change:` trailer. The CHANGELOG entry and the
  release note state the version bump.
- `analysis.sensitivity` 3 → 4 and `analysis.scenarios` 3 → 4 (clarification of 2026-12-23).
- `fairmark verify`: a result of sensitivity or scenarios saved before this change, with at least
  one failed cell or scenario, does not pass against the new engine (the recorded error gains
  fields and its message the clause); verify it with the release that produced it. Results
  without failed entries, and every goal seek and tornado result, are unaffected in `value`.
- Release note `changes/200.improvement.md` and `changes/it/200.improvement.md`, proposed text:
  "In goal seek, tornado, sensitivity tables and scenarios, an error or warning of the method
  evaluated now names the field of your request that holds the value refused: the bracket end of
  a goal seek, the low or high of a tornado driver, the row or column value of a table cell, the
  override of a scenario; any other field is named under `base_input`. A failed table cell or
  scenario now carries the pointer and the reason of its error beside its message, and every
  message says which input it refers to. `analysis.goal_seek` and `analysis.tornado` move to
  version 4; no value changes."

### Interfaces (additions)
- Methods: `analysis.goal_seek` version 4, `analysis.tornado` version 4; `analysis.sensitivity`
  and `analysis.scenarios` version 4 (clarification of 2026-12-23), output gaining the three
  properties of the recorded error.
- Input schemas: unchanged in structure.
- Output schemas: the recorded error (`$defs/ErrorReport` of the sensitivity and scenarios
  output snapshots, Rust `CompactErrorReport`) gains `pointer` (string or `null`), `pointers`
  (list of strings) and `reason` (the `Reason` enumeration or `null`), each with a doc comment.
- Errors: no new code, no code changes meaning; the location rule of R24 adds no condition.
- Building blocks reused: `FairmarkError::map_pointers` (generalised from `under` to take the
  pairs of R24), `Warning::nested`, `NotComputed::nested`, `Check::nested` (same),
  `FairmarkError::canonical`, `registry::base_input_reading_fix` of #516. No second rewriting
  path is added: `under("/base_input")` becomes the case "no pair" of one function.
- Adapters: none change; Python, CLI and MCP pass the report through. The MCP tool descriptions
  of the analyses, generated from the schemas, gain the new descriptions.
- Documentation: R30.

### Sources (amendment)
| Source | Edition, section | Supports | Status |
| --- | --- | --- | --- |
| IETF RFC 6901, *JavaScript Object Notation (JSON) Pointer* | sections 3 and 4 (syntax, one text per location) | R24 equality of pointers | verified (already the basis of R3) |
| ADR 0014 | G5 (pointer is the field to correct, stable between releases), G8 (additive output) | R24, R27, R29 | verified 2026-12-23 in this repository |
| ADR 0020 | additive change of a released version rewrites its hash | R29 | verified 2026-12-23 in this repository |

No financial source is involved: the amendment changes where a report points, not what is
computed.

### Open questions (amendment)

Decided by the maintainer on 2026-12-23: every question as recommended.

- [x] **A1. Where a refused value that the analysis wrote is located.** (a) Always
  `/base_input` + p, as `main` does today: no version bump, the amendment reduces to the spec
  text, the clause of R26 and the fields of R27. (b) The analysis field that supplied the
  value, otherwise `/base_input` + p (proposed, R24). Recommendation: (b). G5 defines `pointer`
  as the field to correct; under (a) it names a field whose value in the request is valid,
  and correcting it fails again or breaks the base case: the opposite fix that #200 reports.
  (b) costs one map per evaluation, already known to the analysis, and two version bumps.
- [x] **A2. The goal seek variable.** (a) `/bracket/0`, `/bracket/1` at an end, `/bracket`
  inside (proposed); (b) `/variable_pointer`, whose value is a pointer, not the value refused;
  (c) `/base_input` + p, a value goal seek never uses. Recommendation: (a): the bracket is the
  only field of the request that decides the points evaluated.
- [x] **A3. Versions.** (a) `analysis.goal_seek` and `analysis.tornado` to 4, sensitivity and
  scenarios stay at 3 with an additive output change (proposed, R29); (b) all four to 4, one
  migration line for clients; (c) none, treated as a defect fix of the alpha. Recommendation:
  (a). The rule "code, pointer and reason do not change between releases" makes the pointer
  part of the contract of a released version, and only goal seek and tornado change it;
  bumping the two others would signal a change their top-level reports do not have. (c) would
  break that rule silently. Extended by the maintainer on 2026-12-23: sensitivity and
  scenarios move to version 4 too, since their output changes (see the clarification below).
- [x] **A4. Fields of a recorded error.** (a) `code`, `message`, `pointer`, `pointers`, `reason`
  (proposed); (b) the full entry, adding `expected`, `fix` and `missing_any_of`; (c) code and
  message only (today). Recommendation: (a): enough to locate and classify the error without
  the message; the fix of a refused combination is the table design, and `expected` repeated
  in up to 10,000 cells weighs on the result. (b) is additive later.
- [x] **A5. Several inner errors in one cell.** (a) the top-level entry only, after R24 and R25
  (proposed); (b) the whole `errors` list. Recommendation: (a): a cell holds one outcome; the
  validation of a candidate input rarely finds more than the value the cell set, and the full
  list is one direct run away.
- [x] **A6. Clause on warnings and on the fix of #516.** (a) the clause of R26 also before the
  message of a warning of the reported evaluation and before the fix that #516 appends to
  `FM-W001` (proposed, R28); (b) errors only. Recommendation: (a), so that every text that names
  a field of the evaluated method says so, in errors and warnings alike (constitution IX).
- [x] **A7. ADR 0014 G5.** The sentence "an error of the method evaluated by an analysis is
  located under `/base_input`, while its message keeps the pointer within `base_input`" becomes
  "an error of the method evaluated by an analysis is located by SPEC-0008 R24: at the field of
  the analysis that supplied the value refused, otherwise under `/base_input`; its message keeps
  the pointer within `base_input` after a clause that names that input". Recommendation: record
  it as a maintainer decision in ADR 0014 G5 in the implementation pull request (no new ADR:
  the structure of the report does not change), with a line in SPEC-0012 R14 for the warnings.

### Clarification of 2026-12-23 (maintainer decision on pull request #532)

Decided by the maintainer during the implementation of this amendment.

1. **Versions (A3 extended).** `analysis.sensitivity` and `analysis.scenarios` move to version 4
   with `analysis.goal_seek` and `analysis.tornado`: the output of a failed cell or scenario
   changes (three properties of the recorded error, the clause of its message), and the method
   version always tells the truth: the same version gives the same output, bit for bit, across
   releases (constitution I). The v3 snapshots stay as published; R29 and AC32 above state the
   rule as clarified.
2. **`expected` in words inside an analysis (R26 corrected).** The output of a published
   method version does not change (maintainer decision of 2026-12-23): in a direct call of any
   method `expected` stays as on `main`, and may quote a pointer, which resolves in that request;
   inside the four analyses, at version 4, the relocation of R24 to R27 writes in words an
   `expected` that quotes a pointer, which would not resolve in the request (for `FM-E004`, "a
   growth lower than the discount rate"). Tests: no `expected` of an analysis report names a
   pointer; a pointer quoted by the `expected` of a direct golden error resolves in its request;
   the full `FM-E004` reports of direct calls of `dcf.fcff`, `dcf.fcfe` and `tvm.perpetuity`
   equal those of `main`.
3. **Goal seek inside the bracket.** The value written at a point inside the bracket is the
   iterate of Brent's method, a number the request does not contain: it appears only in the
   clause of R26 (`... with <variable> = <value>: `), and the pointer is `/bracket`. No field is
   added to the report for it.
4. **A verification that explains itself.** New requirement:
   - **R31** — WHEN `fairmark verify` finds that a saved result does not match a new run, THE
     CLI SHALL say why, as comparison and reporting only (no financial value is computed by
     the adapter): whether the input hash and the value match; the stored and current
     `meta.method_version` and `meta.envelope_version` and whether each differs; which leaves
     of `value` differ, are only stored or only current (their JSON pointers); and how to
     verify the result with the release that produced it, read from the stored
     `meta.engine_version` (`pip install fairmark==<version>`,
     `cargo install fairmark-cli --version <version> --locked`). When the stored result records
     no engine version, the report names the field that would be needed, `meta.engine_version`,
     and proposes to keep the full `meta` with every saved result. A matching result gets the
     same report, with the versions and `verified` true. Only the CLI exposes a verification;
     the report is built by one function of the CLI.
   - **AC34** (R31) — CLI tests: a result whose `meta.method_version` is not the current one
     reports both versions, `method_version_differs` true and the install commands of the
     stored engine version; a result with one changed number reports its pointer in
     `value_differences`; a result without `meta.engine_version` names that field in
     `how_to_verify`; a matching result reports `verified` true; `docs/en/guides/cli.md` and its
     Italian edition document the report.
