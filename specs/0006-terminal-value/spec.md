# SPEC-0006 — Terminal value: a family of explicit methods

| | |
| --- | --- |
| Status | Approved — 2026-11-07, maintainer decisions recorded below |
| Milestone | M1 |
| Owner | @salvo8519 |
| Formula basis | The three families used in practice (stable growth, multiples, liquidation) and the Italian finite-horizon and normalised-income forms; value driver tied to reinvestment and return on new capital; verified on published worked examples and closed forms |
| Related | SPEC-0001 (DCF consumes these methods), SPEC-0002 (time model), SPEC-0003 (rates), SPEC-0004 (income-based methods) |

## Problem
The terminal value is often 60 to 80 percent of a DCF value, and it is where most valuation
disputes are decided. Spreadsheets hide its assumptions in one cell. Practice offers several
techniques that rest on different economic assumptions: perpetual growth, growth tied to the
return on new investment, market multiples, liquidation, and the Italian forms with a finite
horizon or a normalised income. An analyst must be able to choose one, see its assumptions, and
compare it with the others on the same inputs.

## Scope
**In scope:** one method per technique, each returning the terminal value at the horizon N
(not discounted) with its implied assumptions; a comparison method that runs several techniques
on consistent inputs; cross-checks that make hidden assumptions visible (implied growth of an
exit multiple, reinvestment rate implied by a growth rate, growth cap).
**Out of scope:** discounting to the valuation date (done by SPEC-0001 with the time model of
SPEC-0002); estimating the inputs (normalised flows, multiples from comparables).

## Taxonomy

| Family | Method id | Economic assumption | Typical use |
| --- | --- | --- | --- |
| Stable growth | `tv.gordon` | Cash flow grows at g forever, g < r | Mature going concern |
| Stable growth, value driver | `tv.value_driver` | Growth is earned by reinvesting g / RONIC of NOPAT | Going concern; makes value creation explicit |
| Declining growth | `tv.h_model` | Growth declines linearly from g_s to g_l over 2H periods | Transition already under way at N |
| Market | `tv.exit_multiple` | The business is sold at a multiple of a metric at N | Transactions, private equity; a relative check |
| Finite horizon (Italian practice) | `tv.limited_horizon` | The flow lasts n more periods, then a residual value | Limited competitive advantage, concessions, licences |
| Normalised income (Italian practice) | `tv.normalised_income` | A normalised income is capitalised, with or without growth | Income-based reasoning at the horizon |
| Liquidation | `tv.liquidation` | Assets are realised and liabilities settled at N | Ventures without continuity, separable assets |
| Comparison | `tv.compare` | Runs several techniques on the same inputs | Sensitivity of the conclusion to the technique |

## Requirements (EARS)
- **R1** — `tv.gordon`: WHEN given r, g < r and either the next flow CF_{N+1} or the last flow
  CF_N, THE ENGINE SHALL return TV_N = CF_{N+1} / (r − g), with CF_{N+1} = CF_N × (1 + g) when
  the last flow is given; the choice SHALL be reported.
- **R2** — `tv.value_driver`: WHEN given NOPAT_{N+1}, g, RONIC and r, THE ENGINE SHALL return
  TV_N = NOPAT_{N+1} × (1 − g / RONIC) / (r − g) and report the reinvestment rate g / RONIC;
  WHEN RONIC equals r it SHALL report that growth creates no value (TV_N = NOPAT_{N+1} / r).
- **R3** — `tv.h_model`: WHEN given CF_N, short-term growth g_s, long-term growth g_l < r and the
  half-life H, THE ENGINE SHALL return TV_N = CF_N × [(1 + g_l) + H × (g_s − g_l)] / (r − g_l)
  and state that it is an approximation of linearly declining growth.
- **R4** — `tv.exit_multiple`: WHEN given a multiple and the metric it applies to (EBITDA, EBIT,
  revenue, earnings, book value of equity as P/BV), THE ENGINE SHALL return TV_N = multiple × metric_N; WHEN also
  given r and the next flow, it SHALL report the implied perpetual growth g = r − CF_{N+1} / TV_N.
- **R5** — `tv.limited_horizon`: WHEN given a flow, r, a number of periods n (and optionally a
  growth and a residual value at N + n), THE ENGINE SHALL return the present value at N of the
  n flows plus the discounted residual value, reusing `tvm.annuity`.
- **R6** — `tv.normalised_income`: WHEN given a normalised income and a capitalisation rate (and
  optionally a growth), THE ENGINE SHALL return R / i or R / (i − g).
- **R7** — `tv.liquidation`: WHEN given labelled realisable values of assets, labelled
  liabilities, liquidation costs and the tax on gains, THE ENGINE SHALL return the net
  liquidation value with every line in `explain`.
- **R8** — WHEN given a growth cap (for example the risk-free rate or the nominal growth of the
  economy), every growth-based method SHALL report whether g respects it; exceeding the cap SHALL
  be reported, not silently accepted.
- **R9** — `tv.compare` SHALL run the requested techniques on one consistent set of inputs and
  return each terminal value with its implied assumptions side by side.
- **R10** — IF g ≥ r, RONIC ≤ 0, a multiple or a metric is negative where it makes no sense, or
  n < 1, THEN THE ENGINE SHALL return a typed error.

## Conventions and parameters
| Convention | Options | Default |
| --- | --- | --- |
| Flow at N + 1 | given (normalised) or CF_N × (1 + g) | required choice |
| Discount rate in the terminal phase | given, may differ from the explicit phase | required |
| Growth cap | value or none | none (reported as absent) |
| Multiple metric | ebitda, ebit, revenue, earnings, book_value | required |

## Acceptance criteria
- [x] **AC1** (R1, R2) — Published worked examples (Damodaran's public lecture material on stable
  growth and on reinvestment g / ROC) match at their published precision.
- **AC2** (R2) — Property: with RONIC = r, TV does not change with g.
- **AC3** (R3) — With g_s = g_l the H-model equals the Gordon model (property).
- **AC4** (R4) — Implied growth of an exit multiple fed back into `tv.gordon` returns the same TV.
- **AC5** (R5, R6) — Limited horizon with n large converges to the perpetuity; closed forms in
  the golden files.
- **AC6** (R7, R8, R10) — Liquidation example and every invalid input return the documented
  value or error.

## Interfaces
- Method ids: as in the taxonomy. SPEC-0001 `dcf.value` takes a terminal specification that
  names one of these methods and its inputs; the DCF discounts the result.

## Decisions (maintainer, 2026-11-07)
- [x] Finite horizon: the constant flow for n periods first, with n an explicit input; the
      flow declining to zero and the goodwill decay follow as further options.
- [x] Exit multiples: EV/EBITDA, EV/EBIT and EV/Sales on an enterprise basis; P/E is accepted
      only on an equity basis, never mixed with enterprise measures.
- [x] Stage lengths, growth and inflation in multi-stage models are tracked separately in the
      issue on parametric stages (explicit periods per stage, optional growth and inflation
      switches, nominal and real conversions through `rates.real_nominal`).

## Decisions (maintainer, 2026-11-08)
Recorded maintainer amendment, approved on 2026-11-08 before version 1 of the `tv.*` schemas is
published.
- [x] The `book_value` exit metric is P/BV: price to book value of equity, on the equity basis.
- [x] Economically inconsistent inputs (implied growth not below the rate; RONIC below growth)
      are reported in `explain.conventions` as warnings, not refused.
- [x] `tv.normalised_income` takes a required `basis` input (`enterprise` or `equity`, no
      default); `tv.compare` applies its basis check to it as to the multiples (`FM-E019` when
      mixed).
- [x] Liquidation taxes stay a given amount in version 1; jurisdiction profiles come later.
- [x] Golden tolerance: every new `tv.*` case uses the tightest tolerance it supports (1e-20
      where the magnitude of the value allows, otherwise the reason is stated in the case).

Decided under the maintainer's instruction of 2026-11-08 (stability, no silent defaults):
- [x] Inside `tv.compare`, `tv.normalised_income` keeps its own capitalisation rate; it is not
      the shared discount rate, and `explain.conventions` states it.
- [x] `tv.liquidation` takes a required `basis` input (`enterprise` or `equity`, no default),
      reported in the output and in `explain.conventions`; `tv.compare` returns `FM-E019` when
      it differs from the basis of the comparison.
- [x] AC1 needs no second example: the maintainer's session verified the values of slide 203
      (833, 917, 1000, 1122, 1071) against the published PDF; AC1 is satisfied.
- [x] **Technique entries have exactly one key (issue #199).** `tv.compare` refuses a key
      repeated within one technique entry (`{"tv.gordon": A, "tv.gordon": B}`) with `FM-E001`
      at the pointer of the entry ("duplicate key `tv.gordon`; keep one"), and an empty entry,
      before any terms are read. Version 1 accepted a repeated key with its last value; the
      refusal is a contract change, so `tv.compare` version 2. Results for every other input
      are unchanged.

## Amendment of 2026-12-26 — Closed formulas exact, totals rounded once (issue #561)

Status: **Approved by the maintainer on 2026-12-25 and 2026-12-26** (issue #561). The text above
stays Approved. Tier: numerical change. Commit scope: `tv`.

The rule, as decided by the maintainer on 2026-12-25 (ADR 0019 decision 8 and the totals rule
of SPEC-0001 Decision 34): every closed formula is computed exactly and rounded once, and every
total that the explain shows line by line is the exact sum of the values shown on its lines,
rounded once, half to even, through the shared implementation (`num::total`,
`wide::Exact::sum`, `num::once`, `rates::pow`), never a new one. A step of one decimal operation
on the values it writes is already rounded once (the addition, subtraction, multiplication and
division of `Decimal` are correctly rounded: `crates/fairmark-core/tests/wide.rs`); a chain of
operations is computed exactly. Each step can be recomputed from what it writes.

### Problem
`tv.gordon` computed r − g as a decimal before the division, so its terminal value was rounded
twice and its step could not be recomputed from what it writes: the reproducer of the numerical
audit of 2026-12-25 (`dcf.fcfe`, a flow of 69772.755671500000000000000007, a cost of equity of 9,
a growth of 10^-28) gave 7752.528407944444444444444446 for the exact
7752.52840794444444444444444608…. `tv.h_model`, `tv.value_driver` and `tv.normalised_income`
had the same pattern, and `tv.liquidation` added its lines one at a time: assets of 10^28, 0.4
and 0.4 totalled 10^28. `tv.exit_multiple` and `tv.limited_horizon` already compute each step
with one operation on the values shown, and do not change.

### Requirements (EARS)
- **R11** (amends R1, R2, R3, R6) — THE ENGINE SHALL compute, each exactly from the values its
  step writes and rounded once: in `tv.gordon` CF_N × (1 + g) and CF_{N+1} / (r − g); in
  `tv.value_driver` NOPAT_{N+1} × (1 − g / RONIC), from the reinvestment rate shown, and
  FCF_{N+1} / (r − g); in `tv.h_model` CF_N × (1 + g_l) / (r − g_l) and
  CF_N × H × (g_s − g_l) / (r − g_l); in `tv.normalised_income` R / (i − g). The values are
  named in `explain.conventions` with `wide::ROUNDING_CONVENTION`.
- **R12** (amends R3, R7) — THE ENGINE SHALL compute the terminal value of `tv.h_model` and the
  totals of `tv.liquidation` (the total assets, liabilities and liquidation costs and the net
  liquidation value) with the totals rule; a negative value written after an operator is
  written between parentheses; only a total, never a partial sum, can exceed the decimal range
  (`FM-E008`). The totals are named in `explain.conventions`.

### Acceptance criteria (continued)
- **AC7** (R11) — `crates/fairmark-core/tests/exact_values.rs`, expected values from Python
  `fractions`: the reproducer gives 7752.5284079444444444444444461 in `tv.gordon` (version 3),
  `tv.compare` (version 5) and `dcf.fcfe`; `tv.h_model`, `tv.value_driver` and
  `tv.normalised_income` give the values written in their tests, version 3.
- **AC8** (R12) — Assets 10^28, 0.4 and 0.4 total 10000000000000000000000000001 and, less
  liabilities of 0.3 and 0.3, give a net value of 10^28 (version 2: 10^28 and
  9999999999999999999999999999).

### Interfaces (changes)
`tv.gordon`, `tv.h_model`, `tv.value_driver`, `tv.normalised_income` and `tv.liquidation` 2 → 3,
`tv.compare` 4 → 5. No input or output field changes. One golden case pins the version of a
technique in `tv.compare`: `tests/golden/tv.compare/seven-techniques.yaml`,
`/results/0/method_version` 2 → 3, approved by the maintainer on 2026-12-26 (commit e968327).
