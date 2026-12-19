# SPEC-0016 — Plan

Spec: `specs/0016-capital-budgeting-indicators/spec.md` (approved by the maintainer on
2026-12-19). Issue #222. Commit scopes: `tvm` (the four methods), `dcf` (entry price), `specs`,
`docs`, `i18n`. No new scope.

## Design

### Module layout
- **`crates/fairmark-core/src/tvm/capital_budgeting.rs`** (new): the four methods, their input
  and output types, their checks and the four `Method` unit types (`Payback`,
  `ProfitabilityIndex`, `Xmirr`, `EquivalentAnnualAnnuity`, ADR 0009). `tvm.rs` keeps its name
  and declares `mod capital_budgeting;` with a `pub use` of the public types, as
  `present_value.rs` does with `present_value/arithmetic.rs`. Reason: `tvm.rs` is about 3,300
  lines; a sibling file keeps one theme per file without moving existing code.
- **`crates/fairmark-core/src/dcf/acquisition.rs`** (new): the `acquisition` block shared by
  `dcf.fcff` and `dcf.fcfe`: the input fields, the output type, the checks of R17 and R18, the
  flows of R15 and the IRR. `fcff.rs` and `fcfe.rs` each add two optional fields and one output
  field, and call one function after the bridge is computed; `engine.rs` exposes the times and
  the values of the discounted flows it already holds (no recomputation).
- **`crates/fairmark-core/src/registry.rs`**: one line per new method in the registry list; none
  in `AVAILABLE` (the methods are `preview`, ADR 0012).
- **`crates/fairmark-core/src/codes.rs`**: the method lists of `FM-E001`, `FM-E002`,
  `FM-E003`, `FM-E006`, `FM-E008`, `FM-E009` and `FM-E019`; the meaning of `FM-E006` restated
  for `tvm.payback` (spec, Interfaces). No new code, so the catalogue snapshot stays at
  version 1.
- **`python/fairmark/tvm.py`**: `payback`, `profitability_index`, `xmirr`,
  `equivalent_annual_annuity`. **`python/fairmark/dcf.py`**: `entry_price` and
  `entry_price_basis` arguments of the DCF helpers. Function calling and MCP take the methods
  from the registry; no adapter code computes.

### Building blocks reused (no new arithmetic)
| Need | Building block | Where it lives |
| --- | --- | --- |
| Present value of a flow, `CF / (1 + r)^t` (payback, PI, EAA, XMIRR negative flows, acquisition IRR) | `present_value::present_value`, `present_value::value` (solver loop), `CompoundingFactor::periodic` | `present_value.rs` (SPEC-0015 R5) |
| Compounded value of a positive XMIRR flow | `present_value::compounded` with the factor of the year fraction `τ(D_j, D_N)` | `present_value.rs` |
| Year fractions, netting of dated flows, day count and compounding conventions | `tvm::time_axis`, `TimeAxis`, `DatedCashFlow`, the enums of `tvm.xnpv` | `tvm.rs` |
| NPV identical to `tvm.npv` | the same loop as `tvm::npv` over `present_value::present_value`; the plan factors the loop into one `pub(crate)` function if `tvm::npv` does not already expose it, so that the NPV of PI, EAA and payback is the same code | `tvm.rs` |
| Annuity factor of EAA | `tvm::annuity_factor(r, 0, n, AnnuityTiming::Ordinary)` and `tvm::level_factor_steps`, as `loans::level_instalment` uses them | `tvm.rs` |
| EAA quotient | `num::div(npv, factor)`, the division of `loans::level_instalment` (rounded once on the values shown, spec R20) | `num.rs` |
| XMIRR root and logarithm | `rates::rate_from_growth`, generalised (below) | `rates.rs`, `wide.rs` |
| Acquisition IRR | `tvm::solve_rate`, `tvm::solver_grid`, `tvm::sign_changes`, `tvm::require_sign_change`, `Solution::location_steps`, `tvm::solver_conventions` | `tvm.rs` |
| Mid-period times of the DCF in the IRR | `present_value::Curve` with one rate and `FlowTime::Mid` (class 2, correctly rounded), the same factors the DCF uses | `present_value.rs` |
| Not computed, defaults, choices | `NotComputedEntry`, `Permitted`, `meta.defaults_applied` helpers of the DCF | `not_computed.rs`, `dcf/engine.rs` |
| Located `FM-E008` | `error::beyond_range` | `error.rs` |

**One extension of a building block.** `rates::rate_from_growth(growth, periods, per_year)`
takes a whole number of periods; XMIRR needs the root over the horizon year fraction
`T = τ(D_0, D_N)`, an exact ratio of the day count. The function is generalised to take the
exponent as an exact value (`1 / (m T)`, or `1 / T` for the logarithm under continuous
compounding), with the existing signature kept as a thin call for whole periods. It stays the
one implementation of the root (ADR 0019 P2, decision D13); its proof of the bound (comment of
`rate_from_growth`) is extended to the rational exponent, whose logarithm stays far within the
`2^32` that `wide::pow` requires. `tvm.mirr`, `loans.number_of_instalments` and `series.project`
must give the same digits after the change: their golden cases are the regression test.

## Schema changes
| Method | Change | Classification | Version |
| --- | --- | --- | --- |
| `tvm.payback` | new method: `cash_flows`, `interpolation` (required, `linear` / `whole_period`), `rate` (optional) | new | 1, `preview` |
| `tvm.profitability_index` | new method: `rate`, `cash_flows` | new | 1, `preview` |
| `tvm.xmirr` | new method: `cash_flows` (`DatedCashFlow`), `finance_rate`, `reinvest_rate`, `day_count` (default `act_365_fixed`), `compounding` (default `annual`) | new | 1, `preview` |
| `tvm.equivalent_annual_annuity` | new method: `rate`, `cash_flows` | new | 1, `preview` |
| `dcf.fcff` | input: `entry_price`, `entry_price_basis` (optional); output: `acquisition` (nullable) | additive (ADR 0014 G8) | stays 5 |
| `dcf.fcfe` | input: `entry_price`, `entry_price_basis` (optional, default `equity`); output: `acquisition` (nullable) | additive | stays 3 |

Every new input type: `Serialize + Deserialize + JsonSchema`, `#[serde(deny_unknown_fields)]`,
a doc comment with the unit on every field, the G1 minimal and maximal examples, `null` read as
not given (G3). `uv run just generate` writes `schemas/<method>/v1.json` and `v1.output.json`
for the new methods and rewrites `schemas/dcf.fcff/v5*.json` and `schemas/dcf.fcfe/v3*.json`
additively; `scripts/schema_snapshots.py --diff-against` the base must report no breaking
change and no history rewrite.

**Is the entry price a numerical change?** No. No existing output of `dcf.fcff` or `dcf.fcfe`
changes for any input: without `entry_price` the result is identical, digit for digit, and the
existing golden cases are untouched (spec R14, R19). The new numbers live in a new field.
There is no method version bump, no `Numerical-change:` trailer and no `numerical-change`
label. The pull request is in the "Substantial" tier (contracts and method logic); the
`numerical-auditor` still runs (task T15) because four new methods compute new numbers and
`specs/method-evidence.yaml` needs the audit for their later promotion.

## Numerical approach
In implementation order.

1. **Payback** (R1 to R5). Cumulative sums `C_k` by `num::add` on the flows as given (exact
   while they fit; beyond the range `FM-E008` at `/cash_flows/k`). Recovery period `k` found by
   a scan. Linear: `(k − 1) + num::div(−C_(k−1), CF_k)`, one rounding. Discounted: the present
   values of the shared function, the cumulative sums of the values shown, the same scan.
   `cumulative_negative_again`: the scan continues after `k`. No power except inside the shared
   function.
2. **Profitability index** (R6, R7). Present values by the shared function; `PV_(1..n)` the sum
   of the values shown; `PI = num::div(PV_(1..n), −CF_0)`; `NPV = PV_(1..n) + CF_0`, equal to the
   `npv` of `tvm.npv` because it is the same sum of the same values.
3. **Equivalent annual annuity** (R12, R13). NPV as in 2; `n = len − 1`; the factor of
   `tvm::annuity_factor` (exact, rounded once, the same number as `tvm.annuity`); at `r = 0`,
   `num::div(NPV, n)` with its own step, as `loans::level_instalment` does; otherwise
   `num::div(NPV, AF)`.
4. **XMIRR** (R8 to R11). `tvm::time_axis` nets the flows of each date and gives the year
   fractions; netting steps written in the explain (R8a). Negative flows: present value at the
   finance rate over `τ(D_0, D_j)`. Positive flows: compounded at the reinvestment rate over
   `τ(D_j, D_N)`, computed from the two dates, never by subtraction (R9). Root:
   `rate_from_growth` generalised, from the exact quotient `FV⁺ / (−PV⁻)` of the two sums shown,
   as `tvm.mirr` does. Whole year fractions with annual compounding take the whole-period path,
   which gives the `tvm.mirr` digits (R10).
5. **Acquisition** (R14 to R18). After the bridge: `npv = num::sub(value_compared, price)`.
   Flows: `t = 0`, `−price + (value_compared − value of the discounted flows)`; each period at
   its time; the terminal value at N at its discounting time (`terminal.value`, held fixed).
   IRR: `tvm::solve_rate` with `f(r)` the sum of `present_value::value` at a flat rate `r`
   (end of period: `CompoundingFactor::periodic`; mid period: `Curve` with `FlowTime::Mid`;
   terminal at `N − 0.5` the same), slope as in `tvm::irr`, guess 0.10, grid `solver_grid()`.
   `FM-E005`, `FM-E006`, `FM-E011` of the solver become `null` with a `not_defined` entry
   naming the condition (R16); any other error is returned.

Determinism: integer and decimal operations only, fixed grid, tolerance `10^-18`, at most 200
iterations, all reported. Precision per class of ADR 0019: payback, PI, EAA and the
end-of-period IRR use class 1 (correctly rounded); mid period class 2; XMIRR fractional times
and the root class 3 (within one unit of the last digit). Each methodology page states its
class.

## Test strategy
Test first across tasks (AGENTS.md, maintainer decision of 2026-12-16): T1 to T5 are written
before the code and fail by design until T6 to T9; each is ticked when its own done condition
holds and `just lint` and `just check-generated` pass; the full `just check` closes T13.

- **Independent reference**: `scripts/reference_capital_budgeting.py` (new), Python `decimal`
  at 50 digits, written from the formulas of the spec and not from the engine; it prints the
  expected value of every golden case and is run by T1.
- **Golden cases** (`tests/golden/<method>/`), each with its source line:

| AC | Golden file | Source |
| --- | --- | --- |
| AC1 | `tvm.payback/conventional-linear.yaml`, `conventional-whole-period.yaml` | arithmetic written in the file; reference |
| AC2 | `tvm.payback/zero-at-period-three.yaml`, `investment-over-two-periods.yaml` | arithmetic; reference |
| AC3 | `tvm.payback/discounted-10-percent.yaml` | reference; present values chained with `tvm.npv` |
| AC4 | `tvm.payback/not-recovered.yaml`, `discounted-not-recovered.yaml` | arithmetic |
| AC6 | `tvm.payback/cumulative-negative-again.yaml` | arithmetic |
| AC7 | `tvm.profitability_index/ten-percent.yaml` | reference; `numpy_financial.npv` |
| AC8 | `tvm.profitability_index/later-outflow.yaml` | reference |
| AC9 | `tvm.xmirr/ecma-376-mirr-yearly-dates.yaml` and the two other ECMA-376 MIRR variants | ECMA-376 MIRR, re-dated; equality with `tvm.mirr` |
| AC10 | `tvm.xmirr/irregular-dates-act-365.yaml`, `thirty-360-end-of-month.yaml` | reference |
| AC11 | `tvm.xmirr/monthly-compounding.yaml`, `continuous-compounding.yaml` | reference |
| AC11a | `tvm.xmirr/same-date-flows-netted.yaml` | reference; equality with AC10 netted by hand |
| AC13 | `tvm.equivalent_annual_annuity/ten-percent-four-periods.yaml`, `rate-zero.yaml` | reference; `numpy_financial.pmt` |
| AC14 | `tvm.equivalent_annual_annuity/lives-three-and-five.yaml` (two files) | replacement chain in the reference |
| AC15 | `dcf.fcff/entry-price-enterprise.yaml` | chain with `tvm.irr`; `numpy_financial.irr` |
| AC16 | `dcf.fcff/entry-price-equity.yaml`, `entry-price-mid-period.yaml` | reference (`reference_dcf.py` for the DCF, the new script for the IRR) |
| AC17 | `dcf.fcff/entry-price-irr-not-defined.yaml` | flows built with two rates |
| AC18 | `dcf.fcfe/entry-price-default-basis.yaml` | reference |

- **Rust tests** in `crates/fairmark-core/tests/capital_budgeting.rs` (new): error cases (AC1a,
  AC5, AC8, AC12, AC18, AC19), the computability rows (AC24), the identity property of R14 (every
  existing golden input of `dcf.fcff` and `dcf.fcfe` with a price added gives the same outputs
  outside `acquisition`), the chain equalities (AC3, AC7, AC9, AC13, AC15), and AC15a with
  `analysis.goal_seek`. `present_value_single_source.rs` and `wide_single_source.rs` are
  extended to the new files (AC21). Unit tests in the modules for the convention lines and
  explain steps (AC22). `codes_coverage.rs` fixtures for every code and method (AC23).
- **Python tests**: helpers and a docs snippet per page (`uv run pytest`).
- **Oracle**: `numpy-financial` as pinned in `uv.lock`, used in the Python tests only.

## Documentation
- Methodology pages: `docs/en/methods/tvm-payback.md`, `tvm-profitability-index.md`,
  `tvm-xmirr.md`, `tvm-equivalent-annual-annuity.md` (formula, example, inputs, outputs,
  conventions, errors, accuracy, verified against, one line of sources linking the spec).
- `docs/en/methods/dcf-fcff.md` and `dcf-fcfe.md`: a section "Entry price and the return of an
  acquisition", with the reading of R15 and the pointer to `analysis.goal_seek` for the other.
- Navigation (`zensical.toml`, and the Italian site configuration if it has its own nav) and `docs/en/methods/index.md`; `docs/en/reference/methods.md` and
  the schemas regenerated; `docs/en/reference/errors.md` (method lists, `FM-E006` meaning).
- `i18n/glossary.yaml`: the terms of the spec's terminology table.
- `specs/method-evidence.yaml`: entry `"0016"` with the four methods, `numerical_audit: T15`,
  `code_review: T14` (the DCF methods stay in entry `"0001"`).
- Release note fragment `changes/222.feature.md` and `changes/it/222.feature.md`.
- Italian edition through the `translator` agent.
- `skills/fairmark/SKILL.md`: the four methods in the list of what Fairmark computes, if the
  page lists methods.

## Risks and alternatives
- **Generalising `rate_from_growth`** could move a digit of `tvm.mirr`,
  `loans.number_of_instalments` or `series.project`. Mitigation: the whole-period path is kept
  bit for bit (the new entry point calls the same code with an exact `1 / n`); their golden
  cases run in T7; any moved digit stops the work and goes to the maintainer as a numerical
  change. Alternative rejected: a second root function for XMIRR (two implementations of one
  quantity, ADR 0019 P2).
- **Acquisition IRR at mid period** with the half period at the terminal rate: the DCF can
  discount the terminal value with a different rate for its half period; in the IRR every
  factor uses the trial rate. This is the definition of R15 (one rate solves the equation), to
  be stated on the page.
- **Cost**: the IRR adds up to about 200 evaluations of N + 2 present values to a DCF call
  with a price. `analysis_budget.rs` is the check; an analysis over a DCF with a price is
  bounded by the same budget.
- **`tvm.rs` size**: the new sibling module avoids growing it; moving existing code into
  `tvm/` is out of scope.
- **Payback with flows beyond the range**: the cumulative sum may overflow while each flow fits;
  it is `FM-E008` at `/cash_flows/k`, the first period that overflows, with no default.
