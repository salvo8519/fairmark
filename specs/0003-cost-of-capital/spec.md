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

## Amendment of 2026-12-29 — Declared capital structure and both peer beta procedures (issue #577)

Status: **Approved by the maintainer on 2026-12-29** (issue #577; drafted from the decisions of
2026-12-27, completed with the decisions of 2026-12-29 recorded below). The text above stays as
approved. Tier: numerical change (four method versions are bumped, the inputs of golden cases
change and a new procedure produces new numbers; no existing result changes). Commit scope:
`coc` (existing). Contract basis: ADR 0014, maintainer decision of 2026-12-29, "Required
declarations" (amends G1 and G2).

### Problem
A methodology audit of `coc.wacc` and `coc.beta_peers` (literature review of 2026-12-27, cited
below by the source ids of the Sources table) found three gaps.

1. The inputs `debt_to_equity`, `debt_weight` and `target_debt_to_equity` do not say on which
   basis debt and equity are measured. Every source read recommends market values (D-CH8 pp. 47
   to 50; K-6 pp. 148 to 149; PIV-ED 21.3; BI-04 p. 9, "valore corrente"), although practice
   varies (D-CH8 reports a survey in which 15% of firms used book weights); the field accepts a
   ratio of book values without a word, nor does it say whether debt is gross or net of cash. This conflicts with constitution
   VIII (explicit units) and IX (one meaning).
2. The word "target" names one of several legitimate structures. A valuation of the company as
   it is uses the current structure; a market value a normal or industry structure; an
   investment value the structure a buyer plans; a private company valued by iteration the
   structure its own result implies (F-914 section 2.2; D-A13); a conventional value the one a
   rule prescribes (PIV-ED 5.7). The engine cannot tell which one it was given.
3. `coc.beta_peers` implements one of two documented procedures. Damodaran averages the
   regression betas and unlevers the average at the sector D/E (D-CH8 p. 23; D-10Q question
   5); the method today unlevers each comparable and aggregates the unlevered betas. The two
   give different numbers, the order is not reported (constitution II), and the second cannot
   be reproduced.

None of this makes a number of version 3 wrong: the declarations change no number, and the
first procedure stays as it is.

### Scope of the amendment
**In scope:** `coc.wacc`, `coc.beta_relever`, `coc.beta_peers` and the `relever` object of
`coc.cost_of_equity`, each method in version 4; the second peer procedure; one new warning
code; the methodology pages of these four methods and of `coc.cost_of_debt`, in English and
Italian; the amendment of ADR 0014 (decision Q1).
**Out of scope:** `coc.cost_of_debt` (no input or output change); a `levered_beta` given
directly to `coc.cost_of_equity` (it carries no D/E, so no declaration); the basis of value or
standpoint as an input of any method (the literature review, section E.2, places it in the
valuation methods or the envelope: new scope for the roadmap); solving the circularity of a
private company (possible later scope with the goal seek of SPEC-0008); cash-adjusted betas
and total beta.

### User stories
- As an analyst, I want to state that my D/E is a market-value ratio of gross debt and which
  structure it describes, so that a reviewer reads the assumption in the result instead of
  guessing it.
- As an analyst bound by a shareholders' agreement that fixes book-value weights, I want to give
  book values with my reason and the clause that prescribes them, so that the result shows the
  convention and warns the reader.
- As an analyst following Damodaran's bottom-up beta, I want to average the comparables' betas
  and unlever the average at the median or aggregate sector D/E with a marginal tax rate, so
  that I can reproduce the procedure of his "Ten Questions about Bottom-up Betas" (D-10Q
  question 5). The worked example of his chapter 8 (Vans Shoes, D-CH8 printed pp. 26 to 28)
  unlevers at a simple-average D/E with an effective rate, which version 4 does not offer
  (decision Q2): it cannot be reproduced, and the page says so (R21 item 12).
- As an AI agent, I want every declaration and the procedure as required enum fields, so that
  I never fill a silent default and can report the choice to the user.

### Terms
The declarations of this amendment are **required declarations** in the sense of ADR 0014
(maintainer decision of 2026-12-29): required inputs that record a methodological assumption,
change no number and are echoed in `explain.conventions`. The **declaration set** of a ratio is
the group of fields below; it sits beside the ratio it qualifies:

| Ratio qualified | Where the set sits | Basis field |
| --- | --- | --- |
| `debt_to_equity` or `debt_weight` of `coc.wacc` | input root | `weight_basis` |
| `debt_to_equity` of `coc.beta_relever` | input root | `debt_to_equity_basis` |
| peer D/E and `target_debt_to_equity` of `coc.beta_peers` | input root | `debt_to_equity_basis` |
| `relever.debt_to_equity` of `coc.cost_of_equity` | inside `relever` | `debt_to_equity_basis` |

The name `weight_basis` is used where the input holds weights, `debt_to_equity_basis` where it
holds a D/E (decision Q10); no field is called "value basis", to avoid the IVS term "basis of
value". Below, "the basis field" means the one of this table and `<set>` the pointer prefix of
the set (empty at the root, `/relever` in `coc.cost_of_equity`).

### Requirements (EARS)
- **R11** (R5, R2, R3, R1) — THE ENGINE SHALL require in each declaration set, with no default:
  - the basis field: the basis on which the debt and equity behind every ratio and amount of the
    set are measured, `market_value` or `book_value`; in `coc.beta_peers` one field covers the
    comparables and the target (decision Q8);
  - `capital_structure_reference`: the capital structure that the ratio describes, one of
    `current` (the company's structure at the valuation date), `target` (the structure the
    company is expected to keep over the forecast, from its financing policy or the analyst's
    estimate), `industry` (the structure typical of comparable companies), `planned_by_buyer`
    (the structure a specific buyer plans after the transaction), `implied_by_valuation` (the
    structure implied by the values of debt and equity that the valuation itself produces) and
    `prescribed` (a structure fixed by law, regulation, contract or the terms of the
    engagement); in `coc.beta_relever` it qualifies `debt_to_equity` in both directions, in
    `coc.beta_peers` the `target_debt_to_equity`;
  - `debt_definition`: `gross` (financial debt before subtracting cash and cash equivalents) or
    `net` (financial debt less cash and cash equivalents), to be the same definition as the debt
    subtracted in the bridge to equity (decision Q5).

  A field absent or `null` is refused with `FM-E001`, reason `missing`, at its pointer, with the
  values of the enumeration in `expected`; a value not listed is refused with `FM-E001`, reason
  `enum`. Each enumeration value carries the description above in the schema (ADR 0014 G6).
  In `coc.cost_of_equity` the set is required only when `relever` is given, and its fields are
  refused at the root.
- **R12** — THE ENGINE SHALL accept, in each set, an optional text field named after the basis
  field with the suffix `_justification` (`weight_basis_justification`,
  `debt_to_equity_basis_justification`). IF the basis is `book_value` and the justification is
  absent, `null`, empty or only white space, THEN THE ENGINE SHALL return `FM-E001`, reason
  `missing`, at `<set>/<basis field>_justification`, with `pointers` that field and
  `<set>/<basis field>`, and a fix that names both ways out (write the justification, or give
  the ratios at market values and declare `market_value`), as the specific risk premium does
  (decision of 2026-11-07). WHEN the basis is `book_value` with a justification, THE ENGINE
  SHALL compute as with `market_value`, add warning `FM-W023` at `<set>/<basis field>` (R19)
  and echo the justification, trimmed, in `explain.conventions`. IF the basis is
  `market_value` and the justification is given (any text, blank included; `null` reads as
  absent, ADR 0014 G3), THEN THE ENGINE SHALL return `FM-E001`, reason `requires`, at
  `<set>/<basis field>_justification`, with `pointers` that field and `<set>/<basis field>`,
  and the fix "remove the field, or change the declaration" (maintainer decision of 2026-12-29:
  no input is accepted without effect).
- **R13** (decision Q7) — THE ENGINE SHALL accept, in each set, an optional text field
  `prescribed_reference`: the law, regulation, contract clause or engagement term that fixes the
  structure. IF `capital_structure_reference` is `prescribed` and `prescribed_reference` is
  absent, `null`, empty or only white space, THEN THE ENGINE SHALL return `FM-E001`, reason
  `missing`, at `<set>/prescribed_reference`, with `pointers` that field and
  `<set>/capital_structure_reference`, and a fix that asks for the reference. WHEN given with
  `prescribed`, the reference, trimmed, is echoed in the conventions. IF it is given (any text,
  blank included) with another reference, THEN THE ENGINE SHALL return `FM-E001`, reason
  `requires`, at `<set>/prescribed_reference`, with `pointers` that field and
  `<set>/capital_structure_reference`, and the fix "remove the field, or change the
  declaration".
- **R13a** (R1; maintainer decision of 2026-12-29, coherence review item 3) — The rule "no
  input is accepted without effect" SHALL hold in the rest of `coc.cost_of_equity` version 4:
  - IF `specific_risk_justification` is given (any text, blank included; `null` reads as
    absent) and `specific_risk_premium` is absent or zero, THEN THE ENGINE SHALL return
    `FM-E001`, reason `requires`, at `/specific_risk_justification`, with `pointers`
    `[/specific_risk_justification, /specific_risk_premium]` and the fix "remove the field, or
    give a specific risk premium other than zero". Version 3 recorded it in the conventions as
    "given with a zero premium (recorded, not used)"; version 4 drops that convention;
  - IF `country_exposure` is given and `country_risk_premium` is absent or zero, THEN THE
    ENGINE SHALL return `FM-E001`, reason `requires`, at `/country_exposure`, with `pointers`
    `[/country_exposure, /country_risk_premium]` and the fix "remove the field, or give a
    country risk premium other than zero".

  Both checks run with the others (ADR 0014 G5). A non-zero premium with its companion, and the
  documented defaults (premia 0, exposure 1, applied when the fields are absent), are unchanged;
  no number changes.
- **R14** — THE ENGINE SHALL echo every declaration in `explain.conventions`, in these words,
  with the basis field named as in the input:
  - `<basis field>: <value>, declared (changes no number)`, followed with `book_value` by
    `; justification: <text>`;
  - `capital structure reference: <value>, declared (changes no number)`, followed with
    `prescribed` by `; prescribed by: <text>`;
  - `debt definition: <value>, declared (changes no number)`.

  In `coc.cost_of_equity` each line starts with `relever: `. For the same other inputs, every
  output value and every step of `explain` SHALL be the same whatever the declarations, and the
  same as in version 3 for an input that version 3 accepts (with `procedure`
  `unlever_each_then_aggregate` in `coc.beta_peers`, whose steps are the steps of version 3, in
  their order, followed by `Sum of levered betas`, `Mean levered beta`, `Median levered beta`,
  the steps of the outputs R18 adds; decision 18): only the conventions, the warnings and
  `meta` (method version, input hash) differ.
- **R15** (R3) — THE ENGINE SHALL require in `coc.beta_peers` version 4 the field `procedure`,
  with no default:
  - `unlever_each_then_aggregate`: R3 as in version 3: each comparable is unlevered at its own
    D/E and tax rate, `statistic` selects the mean or the median of the unlevered betas, and
    that value is relevered at the target structure;
  - `aggregate_then_unlever`: `statistic` selects the mean or the median of the levered betas,
    that value is unlevered at the sector D/E and the sector tax rate (R17), and the result is
    relevered at the target structure.

  THE ENGINE SHALL echo it in `explain.conventions` as `procedure: unlever_each_then_aggregate
  (each comparable unlevered at its own D/E and tax rate, then the statistic of the unlevered
  betas)` or `procedure: aggregate_then_unlever (the statistic of the levered betas, unlevered
  at the sector D/E and the sector tax rate)`. Both procedures use the same `formula` and
  `debt_beta` to unlever and to relever.
- **R16** (R3) — A comparable of `coc.beta_peers` version 4 SHALL take `name` and
  `levered_beta` (required, as today) and exactly one of `debt_to_equity` (decimal, not
  negative) and the pair `debt` and `equity` (amounts in currency units, measured on the
  declared basis and debt definition; `debt` zero or more, `equity` greater than zero). Its
  `tax_rate` (decimal fraction from 0 to below 1) SHALL be required with
  `unlever_each_then_aggregate` and refused with `aggregate_then_unlever` (decision Q4: no
  ignored inputs). WHEN the pair is given, THE ENGINE SHALL compute D/E_i = debt / equity
  exactly, rounded once, in a step `Debt-to-equity ratio, <name>`, and use that value as the
  D/E of the comparable. The amounts of all comparables are in one currency and unit; the
  methodology page states it and no field records it (decision Q9). Errors, each `FM-E001`:
  - both forms given: reason `conflict` at `/peers/i/debt_to_equity`, `pointers` the fields
    given among `/peers/i/debt_to_equity`, `/peers/i/debt` and `/peers/i/equity` (two forms of
    one value, as `both-weights.yaml` of `coc.wacc`: a conflict, not a field the choice does not
    use);
  - neither given: reason `missing` at `/peers/i/debt_to_equity`, `pointers`
    `[/peers/i/debt_to_equity, /peers/i/debt, /peers/i/equity]`;
  - one of the pair without the other: reason `missing` at the absent one, `pointers` both;
  - `debt` negative, or `equity` zero or negative: reason `sign` at the field;
  - `tax_rate` absent with `unlever_each_then_aggregate`: reason `missing` at
    `/peers/i/tax_rate`, `pointers` `[/peers/i/tax_rate, /procedure]`; given with
    `aggregate_then_unlever`: reason `requires`, same `pointers`.

  `debt` and `equity` are amount fields (`x-fairmark-unit: "amount"`), so `FM-W018` applies to
  them and its catalogue entry lists `coc.beta_peers` (SPEC-0014 R29).
- **R17** — WHEN `procedure` is `aggregate_then_unlever`, THE ENGINE SHALL require
  `sector_tax_rate`, the tax rate the analyst gives to unlever the sector beta (decimal fraction
  from 0 to below 1; decision Q3), and `sector_debt_to_equity_measure`, one of `aggregate` (the
  sum of the comparables' debt over the sum of their equity) and `median` (of the comparables'
  D/E) (decision Q2 as revised on 2026-12-29: no `mean`, since D-10Q question 5 advises against
  a simple average of D/E), and compute, each value exactly and rounded once, from the values
  the earlier steps show (the rule of R10):
  1. the D/E of each comparable given as amounts (R16);
  2. the sector D/E: `aggregate`, Σ debt / Σ equity, each sum with the totals rule, steps
     `Sum of debt`, `Sum of equity`, `Sector debt-to-equity ratio`; `median`, as the median of
     R10, step `Sector debt-to-equity ratio`;
  3. the mean and the median of the levered betas (sum in sorted order with the totals rule;
     the median as in R10), steps `Sum of levered betas`, `Mean levered beta`,
     `Median levered beta`; `statistic` selects one;
  4. the leverage factor k_s at the sector D/E and `sector_tax_rate`, step
     `Leverage factor, sector`;
  5. the unlevered beta (β_S + β_D × k_s) / (1 + k_s), where β_S is the levered beta that
     `statistic` selects, step `Unlevered beta, sector`, which is `selected_unlevered_beta`;
  6. the leverage factor and the relevered beta at the target structure, as in version 3.

  With `aggregate`, every comparable SHALL give `debt` and `equity`: a comparable with
  `debt_to_equity` only is refused with `FM-E001`, reason `missing`, at `/peers/i/debt`, with
  `pointers` `[/peers/i/debt, /peers/i/equity, /sector_debt_to_equity_measure]`. WHEN
  `procedure` is `unlever_each_then_aggregate`, `sector_tax_rate` and
  `sector_debt_to_equity_measure` SHALL be refused if given: `FM-E001`, reason `requires`, at
  the field, `pointers` `[<field>, /procedure]` (decision Q4). The convention
  `sector D/E: <measure> of the comparables` names the measure (`aggregate (sum of debt / sum
  of equity)`, `median of the D/E`), and `selected statistic: <mean or
  median> of the levered betas` replaces the statistic convention of version 3 in this
  procedure.
- **R18** — The output of `coc.beta_peers` version 4 SHALL be:
  - `unlevered_betas`, `mean_unlevered_beta`, `median_unlevered_beta`: as in version 3 with
    `unlever_each_then_aggregate`; `null` with `aggregate_then_unlever`, each listed in
    `diagnostics.not_computed` with `reason_code` `not_applicable` and the reason "the procedure
    aggregate_then_unlever does not unlever each comparable";
  - `mean_levered_beta`, `median_levered_beta` (new): the mean and the median of the levered
    betas, in both procedures;
  - `sector_debt_to_equity` (new): the sector D/E of R17 with `aggregate_then_unlever`; `null`
    with `unlever_each_then_aggregate`, listed in `not_computed` with `reason_code`
    `not_applicable`;
  - `selected_unlevered_beta`, `relevered_beta`: in both procedures.

  The outputs of `coc.wacc`, `coc.beta_relever` and `coc.cost_of_equity` do not change.
- **R19** — THE ENGINE SHALL declare the warning `FM-W023`, root `input`, added in 0.1.0, for
  `coc.wacc`, `coc.beta_relever`, `coc.beta_peers`, `coc.cost_of_equity` and the analyses that
  evaluate them, with the pointer of the basis field (`/weight_basis`, `/debt_to_equity_basis`
  or `/relever/debt_to_equity_basis`), the meaning "The capital structure is declared at book
  values (`weight_basis` or `debt_to_equity_basis` `book_value`): the sources of the methodology
  recommend the weights and the D/E at market values, so the result rests on the convention that
  the justification states" and the fix "Give the ratios at market values and declare
  `market_value`; keep `book_value` only where a convention prescribes it, as the justification
  says". The warning changes no number and is echoed in `explain.conventions` through the
  warning API. The number is the maintainer's assignment of 2026-12-29: `FM-W023` for this
  amendment (#577), `FM-W024` for SPEC-0009 (#580).
- **R20** — THE ENGINE SHALL register `coc.wacc`, `coc.beta_relever`, `coc.beta_peers` and
  `coc.cost_of_equity` as version 4, with new snapshots `schemas/<method>/v4.json` and
  `v4.output.json` and version 4 in `history.json`; the snapshots of versions 1 to 3 are not
  edited. `coc.cost_of_debt` (version 2) does not change.
- **R21** — The methodology pages of `coc.wacc`, `coc.beta_relever`, `coc.beta_peers`,
  `coc.cost_of_equity` and `coc.cost_of_debt` (English source, Italian edition) SHALL state,
  each statement with the sources the Sources table marks verified, and nothing a source does
  not support:
  1. the weights are proportions of the market values of equity and debt, as the sources
     recommend; a ratio of book values is a different quantity, given only under a convention and
     declared (D-CH8 printed pp. 47 to 50; K-6 pp. 148 to 149; PIV-ED 21.3; BI-04 p. 9, which
     says "valore corrente", current value; IVS 200 para 130.13 for book debt as a proxy, with a
     rationale);
  2. which structure each basis of value is consistent with: the current structure for a value
     of the company as it is, a normal, target or industry structure for a market value, the
     structure the buyer plans for an investment value, the structure prescribed for a
     conventional value. The page SHALL say that this is the reading of the rule on
     entity-specific factors (IVS 102 paras 30.01 and 30.03; PIV-ED 6.1 to 6.2, 21.3) and of
     Damodaran (D-25; D-CTRL), not a rule that a standard states, and that the engine does not
     choose;
  3. the circularity of a private company: its equity value is the result of the valuation, so
     the ratio either comes from outside (target, industry) or is iterated until the ratio given
     and the ratio implied agree (D-A13; F-914 section 2.2 and footnote 1);
  4. one WACC assumes a constant ratio; when the ratio changes, give a rate per period
     (`wacc_per_period` of `dcf.fcff`) or value the tax shields apart (K-6 pp. 148 to 149;
     F-914 section 2.3);
  5. the WACC discounts flows to all capital providers; flows to equity are discounted at the
     cost of equity (PIV-ED 21.2, p. 52, exposure draft of 20 March 2013; IVS 200 paras 60.03
     to 60.04; IVS 103 A20.30);
  6. debt has the same definition as the debt subtracted in the bridge to equity, declared in
     `debt_definition` (D-CH8 printed pp. 50 to 51 only: gross debt is the safer basis, and net
     debt ratios require consistency);
  7. the tax rate of the tax shield is the marginal rate (D-CH8 printed p. 42, "the right tax
     rate to use is the marginal tax rate"; verified by the source check of 2026-12-29);
  8. the cost of debt is "the market rate at which the firm can borrow" (D-CH8 printed p. 56,
     the source's words; p. 39, "the current cost to the firm of borrowing funds"). The page
     uses these words and does not add "long term", which the source does not say;
  9. on `coc.beta_peers`, a section "Two procedures": the procedure
     `aggregate_then_unlever`, with its source and argument (Damodaran averages first because
     "unlevering an erroneous regression beta is likely to compound the error", D-CH8 printed
     p. 23; "I prefer to average first and then unlever", D-10Q question 5); the procedure
     `unlever_each_then_aggregate`, presented as a procedure Fairmark offers, with no source
     claim and no argument attributed to a source, until a source that states its order is read
     and recorded as verified (K-7C does not state the order); that the two give different
     numbers; that no source read ties the order to the basis of value; that the D/E of each
     comparable is at market value and its tax rate the analyst's choice of marginal or
     effective rate (D-10Q question 5: "to be safe, go with a marginal tax rate"); and that the
     amounts of all comparables are in one currency and unit (decision Q9);
  10. the PIV are cited as the exposure draft, with its paragraph numbers, until the 2026
     volumes are read (decision Q11);
  11. on `coc.cost_of_equity`, the inputs table no longer says that a justification given with a
     zero premium is "recorded in the conventions": it is refused, and so is a country exposure
     without a country risk premium (R13a);
  12. on `coc.beta_peers`, that the worked example of D-CH8 (Vans Shoes, printed pp. 26 to 28)
     unlevers at the simple mean of the comparables' D/E (Table 8.2, "Average (Simple)") with an
     effective tax rate, which Fairmark does not offer, because Damodaran's later advice on the
     Ten Questions page is to use the median or the aggregate D/E, since outliers make simple
     averages "go haywire" (D-10Q question 5); the example therefore cannot be reproduced with
     version 4.

### Conventions and parameters (additions)
| Convention | Options | Default | Source |
| --- | --- | --- | --- |
| Basis of the ratio | `market_value`, `book_value` with justification | required | R11, R12 |
| Capital structure reference | six values; `prescribed` with a reference | required | R11, R13 |
| Debt definition | `gross`, `net` | required | R11 |
| Peer procedure | `unlever_each_then_aggregate`, `aggregate_then_unlever` | required | R15 |
| Sector D/E | `aggregate`, `median` | required | R17 |
| Sector tax rate | input | required | R17 |
| Statistic, procedure 2 | `mean`, `median` of the levered betas | required | R17 |

Sources of the rows: basis D-CH8, K-6, PIV-ED, BI-04, IVS-25; capital structure reference
PIV-ED, IVS-25, D-25, F-914, D-A13, CFA-26; debt definition D-CH8; peer procedure D-CH8 and
D-10Q for `aggregate_then_unlever`, and no source for the order of
`unlever_each_then_aggregate`, a procedure Fairmark offers; sector D/E and sector tax rate D-10Q, D-CH8. The three
declarations change no number; they are listed because they fix the meaning of a number the analyst gives
(constitution II and IX; ADR 0014, required declarations).

### Computability, defaults and checks (additions)
| Output | Inputs it needs | When an input is missing | Checks |
| --- | --- | --- | --- |
| every output of the 4 methods | the declaration set (R11) | `FM-E001` | none |
| same, with `book_value` | the justification | `FM-E001` (R12) | none |
| same, with `prescribed` | `prescribed_reference` | `FM-E001` (R13) | none |
| `coc.beta_peers` every output | `procedure` | `FM-E001` | none |
| `unlevered_betas`, mean, median | procedure 1, peer D/E, peer tax rates | `FM-E001` (R16) | none |
| the same, procedure 2 | none | not computed, `not_applicable` | none |
| `mean_levered_beta`, median | `peers[].levered_beta` | `FM-E001` (unchanged) | none |
| `sector_debt_to_equity` | procedure 2, measure, amounts or D/E | `FM-E001` (R17) | none |
| `sector_debt_to_equity`, proc. 1 | none | not computed, `not_applicable` | none |
| `selected_unlevered_beta` | per procedure, as above | as above | none |

No documented default is added: every new field is a required declaration or a choice that the
engine cannot make for the analyst (ADR 0014 G2 as amended), so no row lists
`meta.defaults_applied`. An output not computed is never an error: in each procedure the
outputs of the other are `null` with their reason, and `not_applicable` names no missing input.
In `coc.cost_of_equity` with `levered_beta` the set is not needed and nothing is missing.

### Acceptance criteria (continued)
Each criterion is a test written before the code (test first). Expected values of AC17 are
derived by hand below and re-derived by the reference script with Python `fractions` (exact
rationals), written from R17 without reading the Rust code; comparison is exact (tolerance 0).
"Rounded once" means rounded to a decimal of at most 28 decimal places, half to even. "The
declarations" below means the basis `market_value`, `capital_structure_reference` `current`
and `debt_definition` `gross`, unless a criterion says otherwise.

- **AC8** (R11, R14) — `coc.wacc` version 4: cost of equity 0.0852, pre-tax cost of debt 0.055,
  tax rate 0.24, D/E 0.5 and the declarations give `wacc` 0.0707333333333333333333333333,
  `equity_weight` 0.6666666666666666666666666667, `debt_weight`
  0.3333333333333333333333333333, `debt_to_equity` 0.5, `after_tax_cost_of_debt` 0.0418 (the
  values of version 3); the conventions contain `weight_basis: market_value, declared (changes
  no number)`, `capital structure reference: current, declared (changes no number)` and
  `debt definition: gross, declared (changes no number)`; no warning.
- **AC9** (R14) — Property test, for each of the four methods and each golden input of the
  method (with the declarations of the migration below): all 24 combinations (six references,
  `prescribed` with a reference; `market_value`, or `book_value` with a justification; `gross`
  or `net`) give the same `value` and the same `explain.steps`, equal to the expected values of
  the golden file, or, for an error case, the same error report.
- **AC10** (R12, R19) — The input of AC8 with `book_value` and the justification
  `"  Weights at book values under the shareholders' agreement, clause 7  "` gives the same
  `value`; `diagnostics.warnings` is one entry, `FM-W023` at `/weight_basis`; the conventions
  contain `weight_basis: book_value, declared (changes no number); justification: Weights at
  book values under the shareholders' agreement, clause 7` and the echo
  `warning FM-W023: ...`. The same for `coc.beta_relever` and `coc.beta_peers` at
  `/debt_to_equity_basis`, and for `coc.cost_of_equity` at `/relever/debt_to_equity_basis`.
- **AC11** (R12) — `book_value` with the justification absent, `null`, `""` and `"   "`: each
  `FM-E001`, reason `missing`, at the justification field, `pointers` that field and the basis
  field. With also a tax rate of -1 the report has two errors (ADR 0014 G5).
- **AC12** (R11) — In each method: a missing basis field gives `FM-E001` `missing` at it,
  `expected` `[market_value, book_value]` in schema order; a missing
  `capital_structure_reference`, `expected` the six values; a missing `debt_definition`,
  `expected` `[gross, net]`; all three missing: three errors; `fair_value`, `optimal` and
  `adjusted` for the three fields: `FM-E001` `enum` at each.
- **AC13** (R12) — In each method, `market_value` with the justification `"checked against
  market data"`, and with `""` and `"   "`: each `FM-E001`, reason `requires`, at the
  justification field (`/weight_basis_justification`, `/debt_to_equity_basis_justification` or
  `/relever/debt_to_equity_basis_justification`), `pointers` that field and the basis field,
  fix "remove the field, or change the declaration"; with `null`, no error and the value of
  AC8. Given together with a missing `debt_definition`, the report has two errors (ADR 0014 G5).
- **AC13a** (R13) — In each method, `current` (and each of the other four values that are not
  `prescribed`) with `prescribed_reference` `"art. 5"`, and with `""`: `FM-E001`, reason
  `requires`, at `<set>/prescribed_reference`, `pointers` that field and
  `<set>/capital_structure_reference`, fix "remove the field, or change the declaration"; with
  `null`, no error.
- **AC13b** (R13a) — `coc.cost_of_equity` version 4, from the input of `capm-basic.yaml`
  (risk-free rate 0.03, levered beta 1.2, equity risk premium 0.05):
  1. with `specific_risk_justification` `"customer concentration"` and no
     `specific_risk_premium`, then with `specific_risk_premium` `"0"`, then with the
     justification `""`: each `FM-E001`, reason `requires`, at `/specific_risk_justification`,
     `pointers` `[/specific_risk_justification, /specific_risk_premium]`;
  2. with `country_exposure` `"0.5"` and no `country_risk_premium`, then with
     `country_risk_premium` `"0"`: each `FM-E001`, reason `requires`, at `/country_exposure`,
     `pointers` `[/country_exposure, /country_risk_premium]`;
  3. both of the above together: two errors, in canonical order `/country_exposure` first;
  4. the input of `capm-with-premia.yaml` (both premia non-zero, with their companions) gives its
     golden value 0.1355, and `capm-basic.yaml` gives 0.09: no error, no number changed.
- **AC14** (R11, R14) — `coc.beta_relever` version 4: beta 0.8, `relever`, D/E 0.5, tax rate
  0.24, `hamada` and the declarations give 1.104 (0.8 × (1 + 0.76 × 0.5)); with `unlever` on
  the input of `damodaran-studio-unlever.yaml`, the golden value.
- **AC15** (R15, R18) — `coc.beta_peers` version 4, `unlever_each_then_aggregate`, on the input
  of `five-peers-median.yaml` with the declarations: the values of version 3
  (`mean_unlevered_beta` 0.8349189472537530893029774557, `median_unlevered_beta`
  0.8260869565217391304347826087, `relevered_beta` 1.14), and `mean_levered_beta` 1.066
  (5.33 / 5), `median_levered_beta` 1.05, `sector_debt_to_equity` `null` with a
  `not_computed` entry at `/value/sector_debt_to_equity`, `reason_code` `not_applicable`. On the
  input of `three-peers-mean-harris-pringle.yaml`: `mean_levered_beta`
  1.0333333333333333333333333333 (3.1 / 3 rounded once), `median_levered_beta` 1.
- **AC16** (R16) — The input of AC15 with Peer A given as `debt` 40 and `equity` 100 instead
  of D/E 0.40 gives the same `value`, with a step `Debt-to-equity ratio, Peer A` of 0.4; Peer A
  with `equity` `"1.500"` raises `FM-W018` at `/peers/0/equity`.
- **AC17** (R17, R18) — Four golden cases in `tests/golden/coc.beta_peers/`, three computed
  (A, B, D) and one error (C). Common input:
  `procedure` `aggregate_then_unlever`, `sector_tax_rate` 0.25, `target_debt_to_equity` 0.5,
  `target_tax_rate` 0.25, `debt_to_equity_basis` `market_value`,
  `capital_structure_reference` `target`, `debt_definition` `gross`, and three comparables:

  | Name | `levered_beta` | `debt` | `equity` | D/E shown |
  | --- | --- | --- | --- | --- |
  | Peer A | 1.2 | 40 | 100 | 0.4 |
  | Peer B | 0.9 | 5 | 50 | 0.1 |
  | Peer C | 1.8 | 150 | 250 | 0.6 |

  Common steps: sum of levered betas 3.9 (sorted 0.9, 1.2, 1.8); mean levered beta 1.3;
  median levered beta 1.2. In every computed case `unlevered_betas`, `mean_unlevered_beta` and
  `median_unlevered_beta` are `null` with `not_applicable` entries (R18).

  **Case A, `aggregate-hamada-mean.yaml`**: `hamada`, `statistic` `mean`, measure `aggregate`.
  1. Sum of debt 40 + 5 + 150 = 195; sum of equity 100 + 50 + 250 = 400.
  2. Sector D/E 195 / 400 = 0.4875 (exact).
  3. k_s = (1 − 0.25) × 0.4875 = 0.365625 (exact).
  4. β_U = 1.3 / 1.365625 = 1.3 × 320 / 437 = 416 / 437 = 0.95194508009153318077803203661…,
     rounded once 0.9519450800915331807780320366.
  5. k* = (1 − 0.25) × 0.5 = 0.375.
  6. β_L = 0.9519450800915331807780320366 × 1.375 = 1.308924485125858123569794050325 (exact
     product of the value shown), rounded once 1.3089244851258581235697940503.

  Expected: `mean_levered_beta` 1.3, `median_levered_beta` 1.2, `sector_debt_to_equity` 0.4875,
  `selected_unlevered_beta` 0.9519450800915331807780320366, `relevered_beta`
  1.3089244851258581235697940503.

  **Case B, `median-hamada-median.yaml`**: `hamada`, `statistic` `median`, measure `median`.
  1. D/E sorted 0.1, 0.4, 0.6: sector D/E 0.4.
  2. k_s = 0.75 × 0.4 = 0.3.
  3. β_U = 1.2 / 1.3 = 12 / 13 = 0.923076923076923076923076923076…, rounded once
     0.9230769230769230769230769231.
  4. β_L = 0.9230769230769230769230769231 × 1.375 = 1.2692307692307692307692307692625, rounded
     once 1.2692307692307692307692307693.

  Expected: `sector_debt_to_equity` 0.4, `selected_unlevered_beta`
  0.9230769230769230769230769231, `relevered_beta` 1.2692307692307692307692307693. The closed
  form from the exact β_U, 33 / 26, would round to …7692: the case shows that the relevering
  starts from the value its step shows (R10).

  **Case C, `mean-measure-refused.yaml`** (error case): the input of Case A with measure
  `mean`: `FM-E001`, reason `enum`, at `/sector_debt_to_equity_measure`, `expected`
  `[aggregate, median]` (R17, decision Q2 as revised: `mean` is not a value of version 4).

  **Case D, `aggregate-harris-pringle-debt-beta-tie.yaml`**: `harris_pringle`, `debt_beta`
  0.1, `statistic` `mean`, measure `aggregate`.
  1. Sector D/E 0.4875; k_s = 0.4875 (Harris-Pringle: the tax rate is not used).
  2. β_U = (1.3 + 0.1 × 0.4875) / 1.4875 = 1.34875 / 1.4875 = 1079 / 1190
     = 0.9 + 4 / 595 = 0.90672268907563025210084033613…, rounded once
     0.9067226890756302521008403361.
  3. k* = 0.5; β_L = β_U + (β_U − 0.1) × 0.5 = 1.5 × 0.9067226890756302521008403361 − 0.05
     = 1.31008403361344537815126050415, a tie at the 29th decimal place, rounded half to even
     1.3100840336134453781512605042.

  Expected: `sector_debt_to_equity` 0.4875, `selected_unlevered_beta`
  0.9067226890756302521008403361, `relevered_beta` 1.3100840336134453781512605042.
- **AC18** (R16, R17) — Error cases, each `FM-E001` with the reason and pointers of R16 and
  R17: both D/E forms on one comparable; neither; `debt` without `equity`; `equity` 0; `debt`
  -1; a missing `tax_rate` in procedure 1; a `tax_rate` in procedure 2; `sector_tax_rate` and
  `sector_debt_to_equity_measure` given in procedure 1 (two errors); either missing in procedure
  2; `aggregate` with a comparable given as D/E only; `procedure` missing or `average_first`.
  Reasons: `conflict` only for both D/E forms; `requires` for every field the procedure or
  measure chosen does not use; `missing` and `sign` as R16 and R17 state.
- **AC19** (R18) — The three computed cases of AC17 (A, B, D) list exactly three
  `not_computed` entries, at `/value/mean_unlevered_beta`, `/value/median_unlevered_beta` and
  `/value/unlevered_betas`, ordered by pointer (SPEC-0012 R13); AC15 lists exactly one.
- **AC20** (R20) — `scripts/schema_snapshots.py` finds versions 1 to 3 of the four methods
  unchanged and reports version 4 as a breaking input change for each and a breaking output
  change for `coc.beta_peers` (fields that become nullable); `coc.wacc`, `coc.beta_relever` and
  `coc.cost_of_equity` keep their output schema; `history.json` lists version 4.
- **AC21** (R19) — `FM-W023` is in the code catalogue with the meaning, fix, root, methods and
  release of R19; `docs/en/reference/warnings.md` has its generated row and a pointer row naming
  the three basis fields; the catalogue tests find its emission site.
- **AC22** (R21) — The Python examples of the five pages run under `uv run pytest` with version
  4 inputs; the review of the documentation checks the twelve items of R21 one by one, that each
  statement cites only verified sources, that item 8 uses the source's words (no "long term"),
  and that no source or argument is attributed to the order of `unlever_each_then_aggregate`.
- **AC23** (R11, R13, R14) — `coc.cost_of_equity` version 4: the input of `relevered-beta.yaml`
  with the declarations inside `relever` gives `cost_of_equity` 0.0852 and `levered_beta`
  1.104, with the three conventions prefixed `relever: `; `relever` without them: three
  `FM-E001` `missing` at `/relever/debt_to_equity_basis`,
  `/relever/capital_structure_reference` and `/relever/debt_definition`; a declaration given at
  the root: `FM-E001` `unknown_field`; the input of `capm-basic.yaml` (levered beta) needs no
  declaration and gives its golden value.
- **AC24** (R13) — `prescribed` with `prescribed_reference` absent, `null`, `""` or `"  "`:
  `FM-E001` `missing` at `<set>/prescribed_reference`, `pointers` that field and
  `<set>/capital_structure_reference`; with `"Shareholders' agreement, clause 7"`: the
  convention `capital structure reference: prescribed, declared (changes no number); prescribed
  by: Shareholders' agreement, clause 7`, no warning.

### Golden cases on `main`: input migration
**Authorised by the maintainer on 2026-12-29** (two relays of the orchestrator of that date,
the second final) for the 20 files below: their **inputs only** change, with exactly the
fields listed; no expected value, expected error, error count, description or name changes.
The orchestrator makes the change with git (AGENTS.md, "How an approved golden change is
made") and records this authorisation, files and date, in the commit message; a subagent never
does (task T12).

The authorisation fixes each value:
1. `debt_definition: gross` in all 18 files of `coc.wacc`, `coc.beta_relever` and
   `coc.beta_peers`. Reason: none of the synthetic files states a definition, the bridge to
   equity is not part of these methods, and gross debt is the basis Damodaran calls the safer
   one (D-CH8 printed pp. 50 to 51); `damodaran-studio-unlever.yaml` states
   "gross D/E" in its own description;
2. `procedure: unlever_each_then_aggregate` in the 3 `coc.beta_peers` files;
3. `capital_structure_reference: target` in `coc.wacc/target-debt-to-equity.yaml` and
   `coc.wacc/target-debt-weight.yaml`, whose names and descriptions say "target";
   `capital_structure_reference: current` in the other 18 files;
4. the same declarations, inside `relever`, in `coc.cost_of_equity/relevered-beta.yaml` and
   `coc.cost_of_equity/both-betas.yaml`.

| Directory | File | Fields added |
| --- | --- | --- |
| `coc.wacc` | `target-debt-to-equity.yaml` | W, T, G |
| `coc.wacc` | `target-debt-weight.yaml` | W, T, G |
| `coc.wacc` | `both-weights.yaml` | W, C, G |
| `coc.wacc` | `negative-debt-weight.yaml` | W, C, G |
| `coc.wacc` | `debt-weight-one.yaml` | W, C, G |
| `coc.wacc` | `error-report-reading-and-method-errors.yaml` | W, C, G |
| `coc.beta_relever` | `hamada-relever.yaml` | B, C, G |
| `coc.beta_relever` | `harris-pringle-debt-beta.yaml` | B, C, G |
| `coc.beta_relever` | `negative-leverage.yaml` | B, C, G |
| `coc.beta_relever` | `unknown-formula.yaml` | B, C, G |
| `coc.beta_relever` | `beta-thousands-pattern-no-warning.yaml` | B, C, G |
| `coc.beta_relever` | `error-report-object-for-a-formula.yaml` | B, C, G |
| `coc.beta_relever` | `damodaran-tata-motors.yaml` | B, C, G |
| `coc.beta_relever` | `damodaran-studio-unlever.yaml` | B, C, G |
| `coc.beta_relever` | `hamada-unlever-debt-beta.yaml` | B, C, G |
| `coc.beta_peers` | `five-peers-median.yaml` | B, C, G, P |
| `coc.beta_peers` | `three-peers-mean-harris-pringle.yaml` | B, C, G, P |
| `coc.beta_peers` | `no-peers.yaml` | B, C, G, P |
| `coc.cost_of_equity` | `relevered-beta.yaml` | inside `relever`: B, C, G |
| `coc.cost_of_equity` | `both-betas.yaml` | inside `relever`: B, C, G |

W: `weight_basis: market_value`. B: `debt_to_equity_basis: market_value`. T:
`capital_structure_reference: target`. C: `capital_structure_reference: current`. G:
`debt_definition: gross`. P: `procedure: unlever_each_then_aggregate`. No file receives a
justification or a `prescribed_reference` (R12, R13: they would be refused).

Every file can be migrated with inputs only: the added fields are valid, so no error case gains
an error, no count of `expect_counts` changes and no warning is added
(`beta-thousands-pattern-no-warning.yaml` stays without warnings); `both-betas.yaml` keeps the
single condition it tests (a levered beta and `relever` together). If the test engineer finds
that the cited source of `damodaran-tata-motors.yaml` states net debt, T12 stops and the
orchestrator reports it to the maintainer: the authorisation names `gross`. The other five files
of `coc.cost_of_equity` have no `relever` and do not change.

R13a (coherence review, decision 16 a) needs no golden change. The two files of
`coc.cost_of_equity` on `main` that give a companion field give it with its premium non-zero:
`capm-with-premia.yaml` (country risk premium 0.02 with `country_exposure` 0.5; specific
premium 0.01 with its justification) and `negative-country-exposure.yaml` (country risk premium
0.02 with `country_exposure` -3, whose expected error is unchanged). No golden file on `main`
gives a justification without a non-zero premium or an exposure without a non-zero country
premium, so no file is listed as not authorised. The Rust tests that build such inputs
(`error_reports.rs`, `exact_values.rs`, `mutants_errors.rs`, `fixtures/resolved_checks.json`)
are checked in T17; they are not golden files. No golden case of another method
evaluates these methods.

### Migration impact
- **Clients**: every request to `coc.wacc`, `coc.beta_relever` and `coc.beta_peers`, and every
  `relever` object of `coc.cost_of_equity`, adds the declaration set; `coc.beta_peers` adds
  `procedure`. A version 3 request is refused by version 4 with `FM-E001` `missing`, whose fix
  names the field.
- **Python SDK**: `fm.coc.wacc` takes the required keyword arguments `weight_basis`,
  `capital_structure_reference` and `debt_definition` and the optional
  `weight_basis_justification` and `prescribed_reference`; `fm.coc.beta_relever` and
  `fm.coc.beta_peers` the same with `debt_to_equity_basis` and
  `debt_to_equity_basis_justification`; `beta_peers` also `procedure` (required),
  `sector_tax_rate` and `sector_debt_to_equity_measure`; the `relever` mapping of
  `fm.coc.cost_of_equity` takes the set. A required keyword is a breaking change of the helper:
  release note and migration guide.
- **Outputs**: `coc.beta_peers` consumers must accept `null` in `unlevered_betas`,
  `mean_unlevered_beta` and `median_unlevered_beta`, and the two new fields.
- **Analyses**: a `base_input` for one of the four methods carries the new fields; the analyses
  keep their versions and report the inner version ("inner method coc.wacc version 4").
- **Repository**: the tool examples, `tests/contracts/coc.*.yaml`, the Rust tests and fixtures
  that build these inputs (`exact_values.rs`, `input_checks.rs`, `error_reports.rs`,
  `error_round5.rs`, `mutants_errors.rs`, `resolved_checks.rs` and its fixture) and the Python
  tests (`test_reference_coc.py`, `test_schema_versions.py`) gain the fields; none of their
  expected numbers changes.
- **Documentation**: a section of `docs/en/reference/migration.md`, a release note fragment in
  `changes/` and its Italian translation.

### Interfaces (changes)
- Methods: `coc.wacc`, `coc.beta_relever`, `coc.beta_peers` and `coc.cost_of_equity` 3 → 4
  (R20).
- Input fields: the declaration set of R11 to R13 (`weight_basis` or `debt_to_equity_basis`,
  `capital_structure_reference`, `debt_definition`: enums, required; the justification and
  `prescribed_reference`: text, optional); in `coc.cost_of_equity` inside `relever`.
  `coc.beta_peers` also: `procedure` (enum, required), `sector_tax_rate` (decimal, procedure
  2), `sector_debt_to_equity_measure` (enum, procedure 2); `peers[]` gains `debt` and `equity`
  (amounts), `peers[].debt_to_equity` and `peers[].tax_rate` become conditional (R16). The
  descriptions of `debt_to_equity`, `debt_weight`, `target_debt_to_equity` and
  `relever.debt_to_equity` drop "target" as the only structure and refer to the set. Breaking
  input change, ADR 0014 G8.
- Output fields: `coc.beta_peers` gains `mean_levered_beta`, `median_levered_beta`,
  `sector_debt_to_equity`; three fields become nullable (breaking output change). Others
  unchanged.
- Minimum input (ADR 0014 G10): `coc.wacc`, the cost of equity, the pre-tax cost of debt, the
  tax rate, one of D/E and D/(D + E) and the declaration set; `coc.beta_relever`, its five
  version 3 fields and the set; `coc.beta_peers`, one comparable, `formula`, `statistic`, the
  target D/E and tax rate, the set, `procedure` and the fields that procedure requires;
  `coc.cost_of_equity`, unchanged with `levered_beta`, plus the set with `relever`.
- Contract: the declarations are required declarations of ADR 0014 G1 and G2 as amended on
  2026-12-29 (decision Q1); no departure.
- Errors: no new code; `FM-E001` with the reasons `missing`, `enum`, `requires` (a field the
  choice made does not use, as `docs/en/reference/errors.md` defines it and `FM-E020` uses it),
  `conflict` (only for two forms of one value: both D/E forms of a comparable), `sign` and
  `unknown_field`.
- Warnings: `FM-W023` new (R19); `FM-W018` lists `coc.beta_peers` (R16). Number: on
  2026-12-29 `main` declares `FM-W001` to `FM-W022`; the maintainer assigned `FM-W023` to this
  amendment and `FM-W024` to SPEC-0009 (#580), whose spec is renumbered in its own branch.
- Building blocks reused: `num::total`, `num::once`, `num::quotient`, `wide::Exact`, the median
  of R10, the warning API of `diagnostics.rs`, `not_computed.rs`, `Found` (ADR 0014 G5).
- Documentation: the five methodology pages and their Italian edition, `warnings.md` (pointer
  row), the migration guide, a release note, the ADR 0014 amendment (English only: the ADRs have
  no Italian edition); `i18n/glossary.yaml` gains the missing terms (basis of value, investment
  value, conventional value, intrinsic value, normal capital structure, required declaration,
  capital structure reference, gross debt, net debt).
- Commit scope: `coc`; the commit of the ADR amendment uses the existing scope `adr`
  (`docs(adr): ...`), in the same pull request.

### Sources (amendment)
Every source below comes from the literature review of 2026-12-27 and was read there, and was
checked again by the source verification of 2026-12-29. Only verified sources are cited
(maintainer instruction of 2026-12-29): a source not verified is not listed. Ids:

- **D-CH8**: A. Damodaran, *Investment Valuation*, chapter 8 "Estimating Risk Parameters and
  Costs of Financing", author's web chapter; the file prints no edition ("2nd edition" rests on
  the literature review); page numbers are the printed page headers.
- **D-10Q**: A. Damodaran, "Ten Questions about Bottom-up Betas", NYU Stern web page.
- **D-A13**: A. Damodaran, valuation questions, answer 13, NYU Stern web page.
- **D-S11**: A. Damodaran, Corporate Finance, spring 2024, session 11 slides.
- **D-25**: A. Damodaran, Figure 25.4 "Valuing an Acquisition" (file `valn2ed/ch25a.pdf`; the
  file prints no book, edition or chapter).
- **D-CTRL**: A. Damodaran, "The Value of Control", slides.
- **K-6**: T. Koller, M. Goedhart, D. Wessels, *Valuation*, 6th edition, chapter 8.
- **K-7C**: T. Koller, M. Goedhart, D. Wessels, *Valuation*, 7th edition (Wiley, 2020),
  Appendix C, opening preview.
- **F-914**: P. Fernandez, "WACC: Definition, Misconceptions and Errors", IESE Business School
  working paper WP-914, March 2011.
- **PIV-ED**: OIV, *Principi Italiani di Valutazione*, Exposure Draft, Parte Prima, Conceptual
  Framework, Milano, 20 March 2013; draft paragraph numbers. Cited as the draft until the 2026
  volumes are read (decision Q11). It speaks of a "normal" structure only.
- **IVS-25**: IVSC, *International Valuation Standards*, effective 31 January 2025.
- **BI-04**: Borsa Italiana, *Guida alla Valutazione* (April 2004 is the date of its working
  group).
- **CFA-26**: CFA Institute, 2026 curriculum refresher readings, public summaries.

| Id | Location | Supports | Status |
| --- | --- | --- | --- |
| D-CH8 | pp. 47 to 50, 56 | recommends market, not book, weights (R11, R21.1) | verified |
| D-CH8 | before p. 55 | survey: 15% of firms use book weights (Problem 1) | verified |
| D-CH8 | pp. 50 to 51 | gross debt safer; net debt needs consistency (R11, R21.6) | verified |
| D-CH8 | p. 23 | average the betas, unlever at the average D/E (R15, R21.9) | verified |
| D-CH8 | p. 26 | simple average of the betas (R17) | verified |
| D-CH8 | pp. 26 to 28 | Vans: simple-average D/E, effective rate (R21.12) | verified |
| D-CH8 | p. 42 | marginal tax rate of the tax shield (R21.7) | verified |
| D-CH8 | pp. 39, 56 | cost of debt: market rate the firm can borrow at (R21.8) | verified |
| D-10Q | question 5 | average first; sector D/E median or aggregate (R15, R17) | verified |
| D-10Q | question 5 | marginal tax rate for unlevering (R21.9) | verified |
| D-A13 | answer 13 | circularity; iterate for a private company (R21.3) | verified |
| D-S11 | slides 205 to 209 | market weights; market value of debt (R21.1) | verified |
| D-25 | Figure 25.4 | status quo, optimal structure, synergy (R21.2) | verified |
| D-CTRL | slides 3, 21, 29, 33 | control value and optimal financing (R21.2) | verified |
| K-6 | printed pp. 148 to 149 | market weights; constant ratio; APV (R21.1, R21.4) | verified |
| K-7C | Appendix C preview | unlevered betas for an industry beta; no order | verified |
| F-914 | sections 1, 2.2, 2.3, fn. 1 | weights from the valuation; WACC per year (R21) | verified |
| PIV-ED | 5.3 to 5.7, 6.1 to 6.2 | bases of value; standpoint (R11, R21.2) | verified, draft |
| PIV-ED | 16.8, pp. 37 to 38 | flows consistent with the rate; APV (B section) | verified, draft |
| PIV-ED | 21.2, p. 52 | flows to equity at the cost of equity (R21.5) | verified, draft |
| PIV-ED | 21.3, pp. 53 to 54 | normal structure at market values (R21.1) | verified, draft |
| IVS-25 | IVS 102 30.01, 30.03 | entity-specific factors (R21.2) | verified |
| IVS-25 | IVS 102 A10, A40 | market value; investment value (R21.2) | verified |
| IVS-25 | IVS 103 A20.13, A20.30 | forecasts by basis; rate per flow (R21.2, R21.5) | verified |
| IVS-25 | IVS 200 60.03, 60.04 | rate consistent with the flow (R21.5) | verified |
| IVS-25 | IVS 200 130.13 | book debt as a proxy, with a reason (R12, R21.1) | verified |
| BI-04 | p. 9 | "valore corrente" or a target optimal ratio (R11, R21.1) | verified |
| BI-04 | p. 10 | beta as the mean of comparables (R15) | verified |
| CFA-26 | Advanced Topics summary | target structure may differ from current (R11) | verified |

"verified, draft": read in the exposure draft only; the final paragraph numbers differ and are
not mapped. "B section": the row supports the literature review, not a page statement of this
amendment. The page of `coc.beta_peers` cites only the "verified" rows; procedure 1 is
presented as a procedure Fairmark offers, with no source and no argument attributed (R21.9).
The worked example of D-CH8 (Vans Shoes, printed pp. 26 to 28, not p. 23) is **not** a golden
source for `aggregate_then_unlever`: it unlevers at a simple-average D/E (Table 8.2,
"Average (Simple)", 75.04%) with an effective tax rate (25.95%), and version 4 offers only
`aggregate` and `median`, so the example cannot be reproduced (R21 item 12). The golden cases
of AC17 are derived by hand in this spec and re-derived by the reference script.

### Decisions of the maintainer of 2026-12-29
Relayed by the orchestrator. They answer the twelve open questions of the draft, which this
section replaces, and approve the amendment.

1. **Q1, contract.** ADR 0014 G1 and G2 are amended with a new category, required
   declarations: a required input that records a methodological assumption, changes no number
   and is echoed in `explain.conventions` (ADR 0014, maintainer decision of 2026-12-29). The
   declarations of R11 are the first.
2. **Q2, sector D/E.** A required choice between `aggregate` (sum of debt over sum of equity)
   and `median`; `mean` removed by the decision of 2026-12-29 (coherence review item 7), since
   D-10Q question 5 advises against a simple average of D/E (R17).
3. **Q3, sector tax rate.** Given by the analyst, `sector_tax_rate`, required in
   `aggregate_then_unlever` (R17).
4. **Q4, fields of the other procedure.** Refused with `FM-E001`: no ignored inputs (R16, R17).
5. **Q5, gross or net debt.** A required declaration `debt_definition` (`gross`, `net`),
   consistent with the bridge to equity and echoed in the conventions (R11, R14).
6. **Q6, `coc.cost_of_equity`.** The same declarations apply to the D/E of its `relever`
   object; `coc.cost_of_equity` takes version 4 (R11, R20).
7. **Q7, `prescribed`.** Requires the text field `prescribed_reference`, citing the rule or
   contract (R13).
8. **Q8, one basis in `coc.beta_peers`.** One field for the comparables and the target (R11).
9. **Q9, currency of the comparables' amounts.** Stated on the page only, no field (R16, R21).
10. **Q10, field names.** `weight_basis` in `coc.wacc`; `debt_to_equity_basis` in the beta
    methods and in the `relever` object of `coc.cost_of_equity`; never "value basis", the IVS
    "basis of value" being a different concept (Terms).
11. **Q11, PIV.** Cited as the exposure draft until the 2026 volumes are read (R21, Sources).
12. **Q12, unsourced statements** (superseded by decision 17 f). The marginal tax rate of the
    tax shield and the cost of debt as the long-term borrowing rate today appear on a page only after their source is verified
    in Damodaran; a task verifies the source first (R21, task T18a). Closed by the source
    verification of 2026-12-29 (decision 17): both are now verified, the second in the source's
    own words.
13. **Golden migration.** Inputs only of the 20 files listed above, with exactly the fields of
    their rows (authorised 2026-12-29): `gross` in all 18 files of three methods, `procedure`
    in the 3 `coc.beta_peers` files, `target` in the two `coc.wacc` `target-*` files and
    `current` elsewhere, the same declarations inside `relever` in the two
    `coc.cost_of_equity` files.
14. **Unused companion inputs are refused.** A justification given with `market_value` (R12)
    and a `prescribed_reference` given with a reference other than `prescribed` (R13) give
    `FM-E001` with the fix "remove the field, or change the declaration": no input is accepted
    without effect (AC13, AC13a).
15. **Warning numbers.** `FM-W023` for this amendment, `FM-W024` for SPEC-0009 (#580) (R19).
16. **Coherence review of 2026-12-29.** (a) "No input accepted without effect" also inside
    `coc.cost_of_equity`: a specific risk justification without a non-zero premium and a country
    exposure without a non-zero country premium are refused (R13a, AC13b); (b) one reason,
    `requires`, for a field the choice made does not use, in this amendment and in ADR 0014;
    `conflict` stays for two forms of one value; (c) `mean` removed from the sector D/E (item 2);
    (d) ADR 0014 rule 2 reworded: a declaration changes no number and is echoed in the
    conventions.
17. **Source verification of 2026-12-29.** (a) Decision Q2 stands (`aggregate` and `median`
    only, after D-10Q); the user story names the D-10Q procedure, and the page states that the
    book example (Vans Shoes, D-CH8 printed pp. 26 to 28) uses the simple mean of D/E, which
    Fairmark does not offer, and why (R21 item 12); the example is not a golden source, the
    golden cases are derived by hand; (b) procedure 1 has no verified source for its order or
    its argument: no attribution on the page (R21 item 9); (c) D-S11 is not cited for the debt
    definition, D-CH8 only (R21 item 6); (d) flows to equity at the cost of equity: PIV-ED 21.2,
    exposure draft of 20 March 2013 (R21 item 5); (e) ADR 0014 rule 5 says "recommends", not
    "uses"; (f) R21 items 7 and 8 verified in D-CH8 (pp. 42 and 56), item 8 in the source's
    words, without "long term"; (g) K-6 pp. 148 to 149; D-CH8 pages are printed pages; BI-04
    says "valore corrente".
18. **Steps of procedure 1 (orchestrator decision of 2026-12-29, code review of #602).** A
    clarification of R14 matching R18: with `unlever_each_then_aggregate` the steps of version 3
    keep their order and are followed by `Sum of levered betas`, `Mean levered beta` and
    `Median levered beta`, the steps of the outputs that version 4 adds. AC19 states the order of
    `diagnostics.not_computed` of the envelope (SPEC-0012 R13).
