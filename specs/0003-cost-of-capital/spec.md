# SPEC-0003 — Cost of capital: CAPM, beta, cost of debt and WACC

| | |
| --- | --- |
| Status | Implementing — approved by the maintainer on 2026-11-07 |
| Milestone | M1 |
| Owner | @salvo8519 |
| Formula basis | Commonly adopted CAPM, Hamada and Harris-Pringle relevering, WACC; cross-checked against widely used implementations and published worked examples |
| Related | ADR 0008; SPEC-0002 (rates); used by SPEC-0001 and SPEC-0004 |

## Problem
The discount rate drives every income-based valuation and is the input most often assembled
by hand. For private companies, practice adds premia (size, company-specific, country) and
relevers comparable betas to a target capital structure. Each choice must be visible and
reproducible.

## Scope
**In scope:** cost of equity by CAPM with explicit premia; unlevering and relevering beta
(Hamada, Harris-Pringle, with optional debt beta); cost of debt before and after tax; WACC with
target weights; beta statistics from a peer list (mean, median).
**Out of scope:** estimating betas from price series; market data retrieval; build-up models
without CAPM (possible later spec).

## Requirements (EARS)
- **R1** — WHEN given risk-free rate, levered beta and equity risk premium, THE ENGINE SHALL
  return ke = rf + β_L × ERP + CRP × λ + size premium + specific premium, each premium an
  explicit input reported in `explain` (zero only when given as zero or documented as default).
- **R2** — WHEN given an unlevered beta, a target D/E and a tax rate, THE ENGINE SHALL relever by
  the selected formula: Hamada β_L = β_U [1 + (1 − t) D/E]; Harris-Pringle β_L = β_U (1 + D/E);
  with debt beta β_D: β_L = β_U + (β_U − β_D)(1 − t) D/E (Hamada) or (β_U − β_D) D/E
  (Harris-Pringle). The inverse SHALL unlever a levered beta.
- **R3** — WHEN given a list of peer betas with their D/E and tax rates, THE ENGINE SHALL
  unlever each, return mean and median, and relever the selected statistic to the target D/E.
- **R4** — THE ENGINE SHALL compute the pre-tax cost of debt either directly or as risk-free
  rate plus spread, and the after-tax cost of debt as kd × (1 − t).
- **R5** — WHEN given ke, kd, tax rate and target weights (D/E or D/(D+E)), THE ENGINE SHALL
  return WACC = E/V × ke + D/V × kd × (1 − t) with weights reported.
- **R6** — IF a weight is negative, D/(D+E) ≥ 1 (or a D/E so large that the equity weight
  rounds to zero), a country risk premium or country exposure is negative, or a beta formula is
  not one of the listed ones, THEN THE ENGINE SHALL return a typed error.
- **R7** — Every result that contains rates SHALL report that they are annual effective rates,
  and every beta conversion SHALL report its formula, in `explain.conventions`.

## Conventions and parameters
| Convention | Options | Default | Source |
| --- | --- | --- | --- |
| Relevering formula | hamada, harris_pringle | required | Damodaran; Koller |
| Debt beta | value or omitted | omitted means 0, documented | Koller |
| Tax rate for the tax shield | input | required | PIV |
| Premia (size, specific, country × λ) | inputs | 0 when omitted, documented in the schema | PIV; Damodaran |
| Peer statistic | mean, median | required | practice |

## Acceptance criteria
- **AC1** (R1, R2, R5) — Published worked examples (Damodaran's public lecture slides: Hamada
  relevering and unlevering) match at their published precision; cost of equity and WACC
  examples whose expected values are closed forms written out in the golden file match to the
  28th significant digit.
- **AC2** (R2) — Unlever then relever at the same D/E returns the original beta (property test),
  for both formulas, with and without debt beta.
- **AC3** (R3) — Peer table of five comparables matches the 50-digit reference for mean and
  median.
- **AC4** (R6) — Each invalid input returns its documented error code.

## Interfaces
- Method ids: `coc.cost_of_equity`, `coc.beta_relever`, `coc.beta_peers`, `coc.cost_of_debt`,
  `coc.wacc`.

## Decisions (maintainer, 2026-11-07)
- The tax rate of the tax shield is an explicit input; the engine has no IRAP logic. Analysts
  who include or exclude IRAP do so in the rate they pass, and the rate is echoed in `explain`.
- The specific risk premium is a free input; when it is not zero, a written justification is
  required and echoed in `explain.conventions`.

## Amendment of 2026-12-24 — The WACC repeats the ratio given and is rounded once (issue #553)

Approved by the maintainer on 2026-12-24 (issue #553): an output correction of an available
method, with a new method version.

### Problem
`coc.wacc` version 2 reports `debt_to_equity` as the quotient of the two weights it rounded
first, `D/V ÷ E/V`. When the input gives the ratio, the output does not repeat it: 0.7 reads
0.6999999999999999999999999999, in 54 of 150 random cases of the SPEC-0001 promotion audit. The
WACC itself is computed from the same rounded weights, `E/V × ke + D/V × kd × (1 − t)` with each
product rounded: on 150 inputs drawn with the seed 553 (ke from 0.05 to 0.20, kd from 0.01 to
0.09, t from 0 to 0.40, D/E from 0 to 3, each at four or two decimal places), 36 results differ
from the closed form rounded once by one unit of their last decimal place, the 28th, which AC1
does not allow. The golden case `target-debt-to-equity.yaml` passed only through its tolerance
of 2 × 10^-28.

One term. A decimal holds at most 28 decimal places, so a WACC below 0.1 has at most 27
significant digits and "to the 28th significant digit" of AC1 cannot be read literally for it.
This amendment reads AC1 as "equal to the closed form rounded once to a decimal (at most 28
decimal places)" and counts digits in decimal places only.

### Requirements (EARS)
- **R8** (R5) — WHEN the input gives `debt_to_equity`, THE ENGINE SHALL report in the output field
  `debt_to_equity` the value given, unchanged. WHEN the input gives `debt_weight` w, it SHALL
  report the ratio that weight implies, w / (1 − w), computed exactly and rounded once.
- **R9** (R5, AC1; ADR 0019) — THE ENGINE SHALL compute the WACC exactly from the inputs and round
  it once to a decimal (half to even, `wide::ROUNDING_CONVENTION`), never from weights or an
  after-tax cost of debt already rounded: with D/E given,
  WACC = (ke + D/E × kd × (1 − t)) / (1 + D/E); with w = D/(D + E) given,
  WACC = (1 − w) × ke + w × kd × (1 − t). The after-tax cost of debt is kd × (1 − t) rounded
  once. The reported weights are unchanged: E/V = 1 / (1 + D/E) computed exactly and rounded
  once (`wide::Exact`, as the WACC) and D/V = 1 − E/V
  (which equals D/E / (1 + D/E) rounded once, ties included, since the two exact values sum to 1
  on the same grid of 28 decimal places), or w and 1 − w as given. The rounding is listed in
  `explain.conventions`, and the WACC step writes the formula with the inputs substituted.

### Acceptance criteria (continued)
- **AC5** (R8) — Unit test: D/E 0.7, 0.25 and 1.3 (with ke 0.10, kd 0.05, t 0.24) give back
  `debt_to_equity` 0.7, 0.25 and 1.3; D/(D + E) 0.3 gives 0.3 / 0.7 rounded once,
  0.4285714285714285714285714286. A seeded comparison over 150 random D/E finds every output
  ratio equal to the input.
- **AC6** (R9) — Unit test: ke 0.1, kd 0.05, t 0.24, D/E 0.7 gives
  0.0744705882352941176470588235, the closed form 0.1266 / 1.7 rounded once (version 2 gave
  ...236). The seeded comparison of AC5 finds every WACC equal to the closed form computed with
  Python `fractions` and rounded once half to even. A unit test on the input of
  `target-debt-to-equity.yaml`, whose tolerance of 2 × 10^-28 does not prove exactness, asserts
  0.0707333333333333333333333333 with no tolerance (1061 / 15000 rounded once, derivation in the
  test); `wacc_rate` gives exactly 0.0814 for ke 0.1, kd 0.05, t 0.24, D/(D + E) 0.3.

### Golden cases on `main`
No golden file changes. `target-debt-to-equity.yaml` expects 0.0707333333333333333333333333,
which is the closed form rounded once (version 2 gave the same digits); `target-debt-weight.yaml`
is exact in both versions; the four error cases are unchanged. No golden case of another method
evaluates `coc.wacc`.

### Interfaces (changes)
- `coc.wacc` 2 → 3: an output value changes (R8, R9: a numerical change). Input and output
  schemas keep their fields and types; the description of `debt_to_equity` states R8. The
  version 2 snapshots are not edited.
- Errors: no new code. With every value exact, `coc.wacc` can no longer reach `FM-E008` (the
  WACC lies between ke and kd × (1 − t), the weights in [0, 1], the implied D/E of a weight below 1
  at most 10^28); a D/E at the largest decimal, which version 2 refused with `FM-E008` when
  1 + D/E overflowed, gets the `FM-E001` of R6 (the equity weight rounds to zero). The catalogue
  records the reason (`codes.rs`, `unobserved`).
- The analyses that evaluate `coc.wacc` report its version in their conventions
  ("inner method coc.wacc version 3"); their own versions do not change.

## Amendment of 2026-12-26 — Exact betas and one exact cost of equity (issue #561)

Status: **Approved by the maintainer on 2026-12-25 and 2026-12-26** (issue #561). The text above
stays Approved. Tier: numerical change. Commit scope: `coc`.

The rule, as decided by the maintainer on 2026-12-25 (ADR 0019 decision 8 and the totals rule
of SPEC-0001 Decision 34): every closed formula is computed exactly and rounded once, and every
total that the explain shows line by line is the exact sum of the values shown on its lines,
rounded once, half to even, through the shared implementation (`num::total`,
`wide::Exact::sum`, `num::once`, `rates::pow`), never a new one. A step of one decimal operation
on the values it writes is already rounded once (the addition, subtraction, multiplication and
division of `Decimal` are correctly rounded: `crates/fairmark-core/tests/wide.rs`); a chain of
operations is computed exactly. Each step can be recomputed from what it writes.

### Problem
`coc.cost_of_equity` added rf, β × ERP, CRP × λ, the size premium and the specific premium one
at a time: 10^28 + 0.4 + 0.4 + 0.4 gave 10^28. The relevering and unlevering of a beta rounded
inside their formulas (β_U − β_D, the product with k, 1 + k), and the median of an even number
of peers rounded the sum of the two central values before halving it. `coc.cost_of_debt`
computes kd × (1 − t) with 1 − t exact for a tax rate from 0 to below 1, so its results do not
change; it now uses the after-tax cost of debt of `coc.wacc`, one implementation.

### Requirements (EARS)
- **R10** — THE ENGINE SHALL compute the cost of equity as the exact sum of the five terms its
  step writes, rounded once (the totals rule, β × ERP and CRP × λ rounded once as their steps
  show them); the leverage factor (1 − t) × D/E, the levered beta β_U + (β_U − β_D) × k and the
  unlevered beta (β_L + β_D × k) / (1 + k), from k as its step shows it, and the median
  (a + b) / 2, each exactly and rounded once; the sum of the unlevered betas of `coc.beta_peers`
  with the totals rule. The conventions name them.

### Acceptance criteria (continued)
- **AC7** (R10) — `crates/fairmark-core/tests/exact_values.rs`, expected values from Python
  `fractions`: rf 10^28 and three terms of 0.4 give a cost of equity of
  10000000000000000000000000001 (version 2: 10^28); the unlevered beta of
  2.3655013684484818272535965069 with D/E 0.918427792133772205 and β_D
  0.194300500222108289168 (Harris-Pringle) is 1.3260610372248871956981190557 (version 2: …556);
  the median of 3.9313032270699183587305429686 and 3.997981972217636842493550458 is
  3.9646425996437776006120467133 (version 2: …135).

### Interfaces (changes)
`coc.cost_of_equity`, `coc.beta_relever` and `coc.beta_peers` 2 → 3. `coc.cost_of_debt` and
`coc.wacc` do not change. No input or output field changes. No golden case changes.
