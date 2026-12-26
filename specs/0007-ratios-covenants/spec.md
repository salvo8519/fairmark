# SPEC-0007 — Financial ratios and covenants, organised by analytical question

| | |
| --- | --- |
| Status | Approved — 2026-11-07, maintainer decisions recorded below. Amendment of 2026-12-24 (decisions D1 to D3, R15 to R25, AC14 to AC27; issue #552): approved by the maintainer on 2026-12-24. Promoted from preview to available by the maintainer on 2026-12-26 (issue #568, T20) |
| Milestone | M2 |
| Owner | @salvo8519 |
| Formula basis | Ratios commonly used in Italian and international credit and equity analysis; covenant definitions as written in loan agreements (each covenant states its own definition); verified on closed forms and published worked examples |
| Related | SPEC-0005 (reclassified statements feed the inputs), SPEC-0002 (LLCR discounting) |

## Problem
Analysts compute the same ratios in every engagement, each time in a slightly different way:
average or closing balances, 360 or 365 days, which debt is in the net financial position. A
lender reads a covenant breach from the same numbers. A library of ratios is useful only if
every definition is explicit and every ratio says how it was computed, and if the ratios are
organised by the question the analyst asks, not as a flat list of formulas.

## Scope
**In scope:** six method groups, each answering one question; explicit definitions and
conventions; ratios that cannot be computed (zero denominator) reported as not defined, with the
reason, without failing the whole group; covenant testing with headroom.
**Out of scope:** reclassification of statutory accounts (SPEC-0005 produces the inputs);
sector benchmarks; scoring models (for example Altman Z), possible later.

## Structure

| Question | Method id | Ratios |
| --- | --- | --- |
| Does it earn enough on what it uses? | `ratios.profitability` | ROE, ROI (operating), ROA, ROS, EBITDA margin, EBIT margin, capital turnover, ROE decomposition (ROI, leverage effect, tax and non-operating effects) |
| Is it financed soundly? | `ratios.capital_structure` | D/E, net financial position / equity, equity ratio, primary and secondary structure margin, fixed-asset coverage |
| Can it pay in the short term? | `ratios.liquidity` | current ratio, quick ratio, cash ratio, net working capital, treasury margin |
| How much does working capital tie up? | `ratios.working_capital` | days sales outstanding, days payable outstanding, days inventory outstanding, cash conversion cycle |
| Can it service its debt? | `ratios.debt_service` | interest cover (EBIT and EBITDA), net financial position / EBITDA, DSCR, LLCR |
| Does it respect its covenants? | `ratios.covenants` | any of the above against thresholds, with headroom |

## Requirements (EARS)
- **R1** — Each group SHALL take named aggregates (revenue, EBITDA, EBIT, net income, equity,
  invested capital, net financial position, current assets and liabilities, inventories,
  receivables, payables, interest, debt service, cash flow available for debt service) and return
  every ratio of the group with its formula and the numbers substituted in `explain`.
- **R2** — Balance-sheet denominators SHALL be computed on closing or average balances as an
  explicit choice; day-based ratios SHALL use an explicit day basis (360 or 365).
- **R3** — WHEN a denominator is zero or a ratio is not meaningful (for example negative equity
  in ROE), THE ENGINE SHALL report the ratio as not defined with the reason, and compute the
  others.
- **R4** — `ratios.debt_service` SHALL compute DSCR = CFADS / debt service per period and LLCR =
  present value of CFADS over the loan life / debt outstanding, with the discount rate explicit
  (SPEC-0002 for discounting).
- **R5** — `ratios.covenants` SHALL test a list of covenants, each with ratio, operator (≤, ≥),
  threshold and test date, and return for each the value, pass or breach, and headroom (absolute
  and as a percentage of the threshold).
- **R6** — The net financial position SHALL be an input with its composition stated (gross debt,
  cash, other items) and echoed in `explain`; Fairmark does not choose which items it includes.

## Conventions and parameters
| Convention | Options | Default |
| --- | --- | --- |
| Balances | closing, average of opening and closing | required |
| Day basis | 360, 365 | required |
| Operating return base | invested capital (operating) or total assets | required for ROI |
| EBITDA definition | as given (the analyst states adjustments) | input |

## Acceptance criteria
- **AC1** (R1) — Each group on one closed-form example written out in the golden file.
- **AC2** (R2) — The same inputs with average and closing balances give the documented results.
- **AC3** (R3) — Zero denominators and negative equity produce not-defined ratios with reasons.
- **AC4** (R4) — DSCR and LLCR on a loan schedule match a closed-form computation.
- **AC5** (R5) — A covenant set with one breach reports the breach and the headroom of the others.

## Interfaces
- Method ids: as in the structure table.

## Decisions (maintainer, 2026-11-07)
- [x] Italian crisis indicators (CNDCEC: negative equity, six-month DSCR, sector indices):
      deferred. After Legislative Decree 83/2022 the sector indices are no longer mandatory and
      remain a professional reference; they are implemented only after verifying the current
      official text on Normattiva and the current CNDCEC document, as a separate method
      `ratios.crisis_indicators`.
- [x] ROE decomposition: both forms, as two outputs of the same method, so the analyst reads
      either without ambiguity: the leverage formula ROE = [ROI + (ROI − i) × D/E] × (1 − t)
      and the three-factor decomposition (margin × turnover × equity multiplier).

## Decisions (maintainer, 2026-11-08)
Recorded amendment, approved by the maintainer on 2026-11-08 on the open questions of
`plan.md`. Covenants remain a separate method and a separate issue.

- [x] Covenants (future `ratios.covenants`, not in this issue): the tested value comes from the
      numerator and denominator defined by the loan agreement; a ratio that cannot be computed
      is "not tested" with the reason, never a breach; the test date refers to the period ending
      on that date.
- [x] Leverage form of the ROE decomposition, a second output of `ratios.profitability`:
      ROE = [ROI + (ROI − i) × D/E] × (1 − t). The basis of D is a required input choice,
      `gross_financial_debt` or `net_financial_position`, with no default; i = financial
      charges / D; t = effective tax rate = taxes / pre-tax income. Its inputs (financial
      charges, taxes, pre-tax income, D on the chosen basis) form an optional block: without
      them the leverage form is not defined, with the reason. All conventions are stated.
- [x] ROA = operating income (EBIT) / total assets.
- [x] ROS = EBIT / revenue (confirmed).
- [x] Structure margins and fixed-asset coverage: primary and secondary, both (confirmed).
- [x] Average balances apply to every balance-sheet amount, numerator included (confirmed).
- [x] Not meaningful (value null with the reason): NFP / EBITDA when EBITDA ≤ 0; an interest
      cover when its numerator (EBITDA or EBIT) ≤ 0 or interest ≤ 0; ROI when invested capital
      ≤ 0; DSCR when debt service ≤ 0; LLCR when debt outstanding ≤ 0. Golden cases for each.
- [x] `debt_schedule` is optional in `ratios.debt_service`: without it DSCR and LLCR are not
      defined ("no debt schedule given") and the other ratios are computed.
- [x] LLCR: an optional `reserve_balance` (debt service reserve account) is added to the
      numerator, undiscounted at the valuation date: LLCR = (PV of CFADS + reserve balance) /
      debt outstanding. The discount rate is the cost of debt per period chosen by the analyst.
- [x] Golden tolerance: 1e-20 for every `ratios.*` golden case.

## Decisions (maintainer, 2026-11-08, covenant tests)
Recorded amendment, approved by the maintainer on 2026-11-08 on the open questions of the
covenant section of `plan.md` (issue #147). Principle: the engine never decides what the loan
agreement decides; such a choice is an explicit required input, so every outcome traces back to
a clause of the agreement (lender practice, LMA-style agreements).

- [x] Zero or negative denominator: a required per-covenant input `if_denominator_not_positive`
      with values `breached`, `passed` or `not_tested`, no default. The outcome follows it;
      value and headroom are null; when the outcome is `not_tested` the code is
      `denominator_not_positive` and the reason says whether the denominator is zero or
      negative. Explain and conventions state the rule applied and that it comes from the input.
- [x] Negative numerator: compared as computed (confirmed), stated as a convention.
- [x] Strict operators: `less_than` and `greater_than` are confirmed, an extension of R5 (which
      names ≤ and ≥) approved by the maintainer.
- [x] Contractual rounding: an optional per-covenant input `rounding` with `decimal_places`
      (0 to 6) and `mode` (`half_up` or `half_even`), both required when `rounding` is given,
      no default. When given, the tested value is rounded as the agreement states before the
      comparison and the outcome is decided exactly on the rounded value; explain shows the
      unrounded and the rounded value. Without it the outcome is decided exactly on the
      unrounded value.
- [x] Covenants on a single amount (minimum net worth, maximum capital expenditure): out of
      scope of `ratios.covenants`; a separate roadmap task.
- [x] Equity cure: out of scope in version 1. Step-downs are expressed as one covenant per test
      date, each with its own threshold.

## Amendment of 2026-11-09: ratios computed from partial input (issue #262)
Recorded amendment, approved by the maintainer on 2026-11-09 through the contract batch of
ADR 0014 (issue #262; decisions G, Q1 to Q5 of 2026-11-09), completed after the review of
2026-11-09 with the floor (G10, approved by the maintainer in ADR 0014 on 2026-11-09) and the
default admission tests (G3). It applies guidelines G1 to G3 and G10 of ADR 0014 to every
`ratios.*` method and bumps each of them to version 2 (G8: output fields become nullable and a
`not_computed` list is added).

### Requirements
- **R7** — Every amount of every `ratios.*` input SHALL be optional. A ratio, margin or
  amount of the output SHALL be computed when every input it needs is given; otherwise it
  SHALL be null and listed in `not_computed` with the input pointers it lacks. A missing
  amount SHALL never be taken as zero.
- **R8** — Required inputs SHALL be only the method choices that change the meaning of the
  ratios: `balances` (every method), `operating_return_base` (`ratios.profitability`),
  `day_basis` (`ratios.working_capital`), `leverage.debt_basis` when `leverage` is given, and,
  for each covenant, `name`, `test_date`, `operator`, `threshold`,
  `if_denominator_not_positive` and the two `definition` texts.
- **R9** — `ebitda_definition` and `interest_definition` SHALL be optional. When an amount is
  given without its definition, the ratios that use it SHALL be not computed, with the pointer
  of the missing definition. A definition given blank SHALL remain `FM-E001`. An amount given
  without its definition is treated as not given (it is reported with the pointer of the
  definition, and with its own pointer when it is also absent) before R10 applies: a zero
  EBITDA without `ebitda_definition` makes no ratio not defined.
- **R10** — A ratio SHALL be reported as not defined (R3, `not_defined` text, unchanged) when
  the terms that are given already make it not defined, whether or not another term is
  missing; otherwise, when a term is missing, it SHALL be not computed. A ratio built from
  other ratios (cash conversion cycle, the ROE decompositions) SHALL be not defined when a
  part is not defined, otherwise not computed when a part is not computed, with the union of
  the missing pointers of those parts.
- **R11** — `ratios.covenants`: a covenant whose denominator amount is missing, or whose
  denominator is positive and numerator amount is missing, SHALL be `not_tested` with
  `not_tested_code` `missing_input`, never breached; a denominator given zero or negative
  SHALL give the outcome of `if_denominator_not_positive` whatever the numerator, also when
  the numerator amount is not given: the loan agreement decides that case without it, so the
  covenant is decided, not listed in `not_computed`.
- **R12** — The floor (ADR 0014 G10.1). The minimum input of each `ratios.*` method SHALL be
  its method choices (R8) plus every input of at least one output: an output computed, or not
  defined by its own inputs all given (a ratio not defined by a given term while another of
  its inputs is missing does not count). For `ratios.covenants` the minimum SHALL be at least
  one covenant that can be tested or decided by `if_denominator_not_positive` (R11). Below the
  minimum THE ENGINE SHALL refuse the input with `FM-E027`, one code shared by the six methods,
  whose message names the method, lists the alternative minimum sets (`missing_any_of`: the
  minimal sets of missing input pointers, any one of which lifts the input above the floor,
  shortest first, without a set that only names a missing block, `/leverage` or
  `/debt_schedule`) and states the fix. A result made only of nulls SHALL never be returned.
- **R13** — Two documented defaults (ADR 0014 G3), the only ones: `other_items` absent from a net
  financial position whose `gross_debt` and `cash` are given means none, and `reserve_balance`
  absent from a debt schedule whose discount rate, every CFADS and debt outstanding are given means
  no debt service reserve account. Each SHALL be listed in `meta.defaults_applied` (pointer, value
  `[]` or `"0"`, reason) when it applies, with a convention starting with "warning:" (*superseded by
  SPEC-0012: the warning is `diagnostics.warnings` `FM-W013` or `FM-W014`, not a convention*); given
  explicitly (`[]`, `"0"`) it is a true value with no default entry and no warning. The
  `other_items` default fills in the empty list in the canonical input, so `meta.input_hash` is the
  same for an absent list and `[]`, as in version 1; the `reserve_balance` default is reported and
  not written into the input, so the hash of an input without a reserve is unchanged and differs
  from a reserve given as zero (as for the net financial position of `dcf.fcff`, SPEC-0001 Decision
  25).
- **R14** — A discount rate given in a debt schedule SHALL be checked (`FM-E003`, pointer
  `/debt_schedule/discount_rate`) whatever else is given, also when the present value of CFADS
  is not computed (ADR 0014 G10.3).

### Interfaces
- `not_computed`: a list at the root of each output value, in the order of the output
  fields, of `{output, missing, reason}`: `output` is the JSON pointer of the output in the
  result value (for a ratio, the ratio object, for example `/roe` or `/dscr/0`; for an amount,
  the amount); `missing` the JSON pointers of the inputs it lacks, sorted token by token with
  array indices compared as numbers (`/periods/2` before `/periods/10`); `reason` one
  sentence. It is the shape `statements.reorganise` uses (shared type; `reason` is optional
  and omitted when empty, so the `statements.reorganise` output does not change). The later
  envelope task (#259) moves both to `diagnostics.not_computed`.
- `not_computed` lists only outputs null because an input is missing. Ratios not defined by
  their values keep the `not_defined` text of R3 (decision Q4); a ratio not computed has
  `value` and `not_defined` both null, except the two version 1 cases of a missing block
  (`leverage` absent, `debt_schedule` absent), which keep their `not_defined` text and are
  also listed in `not_computed` with the pointer of the block.
- Defaults: the two of R13, in `meta.defaults_applied` with a warning; their admission tests
  are recorded under the computability tables. `opening` is not used with closing balances, as
  in version 1; it is not a default, since nothing is filled in.
- Error: `FM-E027` (R12), next free code, one condition for the six methods.
- G1 examples: the tool examples of #264 come from golden cases
  (`scripts/tool_examples.py`): the minimal example of each method is a minimal partial
  input, `roe-only`, `equity-ratio-only`, `current-ratio-only`, `dso-only`,
  `interest-cover-only`; for `ratios.covenants`, a single covenant (`display-at-threshold`). The
  maximal examples are unchanged.
- Departure from G4 (envelope): `not_computed` stays in `value` until #259. *Superseded:
  SPEC-0012 (#259) moved the list to `diagnostics.not_computed`, with the ratios not defined
  listed there as `not_defined` entries (SPEC-0012 R5, R6).*
- Method versions: `ratios.profitability`, `ratios.capital_structure`, `ratios.liquidity`,
  `ratios.working_capital`, `ratios.debt_service` and `ratios.covenants` v1 -> v2. Inputs are
  relaxed (additive); outputs gain `not_computed`, and amounts that were always present become
  nullable (capital structure margins, liquidity margins, the net financial position).
  *Historical: later specs moved the methods on (version 4, `ratios.debt_service` version 5,
  on `main` at 8acb85f); the amendment of 2026-12-24 moves them to version 5,
  `ratios.debt_service` to version 6.*

### Computability
Balance-sheet amounts: with `balances` `closing` an amount `x` needs `/closing/x`; with
`average` it needs `/closing/x` and `/opening/x`. Below, "equity" stands for those pointers.
"Not computed" means null and listed in `not_computed`. A missing input never raises an error
by itself; an input with no output computable at all is below the floor and refused with
`FM-E027` (R12). The rows with a default are the two of R13.

`ratios.profitability`

| Output | Inputs it needs | When an input is missing |
| --- | --- | --- |
| `roe` | net income, equity | not computed |
| `roi` | EBIT, operating return base (invested capital or total assets) | not computed |
| `roa` | EBIT, total assets | not computed |
| `ros`, `ebit_margin` | EBIT, revenue | not computed |
| `ebitda_margin` | EBITDA, `ebitda_definition`, revenue | not computed |
| `capital_turnover` | revenue, operating return base | not computed |
| `roe_three_factor/net_margin` | net income, revenue | not computed |
| `roe_three_factor/asset_turnover` | revenue, total assets | not computed |
| `roe_three_factor/equity_multiplier` | total assets, equity | not computed |
| `roe_three_factor/roe` | the three factors | not computed (R10) |
| `roe_leverage/*` | `leverage` block | not computed, missing `/leverage`; `not_defined` "leverage inputs not given" as in v1 |
| `roe_leverage/roi` | as `roi` | not computed |
| `roe_leverage/cost_of_debt` | `leverage/financial_charges`, debt | not computed |
| `roe_leverage/debt_to_equity` | debt, equity | not computed |
| `roe_leverage/tax_rate` | `leverage/taxes`, `leverage/pre_tax_income` | not computed |
| `roe_leverage/leverage_effect`, `pre_tax_roe` | ROI, cost of debt, D/E | not computed (R10) |
| `roe_leverage/roe` | pre-tax ROE, tax rate | not computed (R10) |

`ratios.capital_structure` (gross debt and cash are those of `net_financial_position`)

| Output | Inputs it needs | When an input is missing |
| --- | --- | --- |
| `net_financial_position` | gross debt, cash, the amount of each other item given | not computed; `other_items` absent: none, documented default (R13) |
| `debt_to_equity` | gross debt, equity | not computed |
| `nfp_to_equity` | gross debt, cash, equity | not computed |
| `equity_ratio` | equity, total assets | not computed |
| `primary_structure_margin`, `primary_fixed_asset_coverage` | equity, fixed assets | not computed |
| `secondary_structure_margin`, `secondary_fixed_asset_coverage` | equity, non-current liabilities, fixed assets | not computed |

`ratios.liquidity`

| Output | Inputs it needs | When an input is missing |
| --- | --- | --- |
| `current_ratio`, `net_working_capital` | current assets, current liabilities | not computed |
| `quick_ratio`, `treasury_margin` | current assets, inventories, current liabilities | not computed |
| `cash_ratio` | cash, current liabilities | not computed |

`ratios.working_capital`

| Output | Inputs it needs | When an input is missing |
| --- | --- | --- |
| `days_sales_outstanding` | trade receivables, `income_statement/revenue` | not computed |
| `days_inventory_outstanding` | inventories, `income_statement/cost_of_sales` | not computed |
| `days_payable_outstanding` | trade payables, `income_statement/purchases` | not computed |
| `cash_conversion_cycle` | DSO, DIO, DPO | not computed (R10) |

`ratios.debt_service`

| Output | Inputs it needs | When an input is missing |
| --- | --- | --- |
| `net_financial_position` | gross debt, cash, the amount of each other item given | not computed; `other_items` absent: none, documented default (R13) |
| `interest_cover_ebit` | EBIT, interest, `interest_definition` | not computed |
| `interest_cover_ebitda` | EBITDA, `ebitda_definition`, interest, `interest_definition` | not computed |
| `nfp_to_ebitda` | gross debt, cash, EBITDA, `ebitda_definition` | not computed |
| `dscr/t` | `debt_schedule/periods/t/cfads`, `/debt_service` | not computed; without `debt_schedule`, `dscr` is empty as in v1 |
| `pv_cfads` | `debt_schedule/discount_rate`, every `cfads` | not computed (missing `/debt_schedule` when no schedule is given) |
| `llcr` | as `pv_cfads`, `debt_schedule/debt_outstanding` | not computed; without `debt_schedule`, missing `/debt_schedule` and `not_defined` "no debt schedule given" as in v1; `reserve_balance` absent: none, documented default (R13) |

`ratios.covenants`

| Output | Inputs it needs | When an input is missing |
| --- | --- | --- |
| `covenants/i/value`, `headroom`, `headroom_relative` | `covenants/i/numerator/amount`, `covenants/i/denominator/amount` | not tested, code `missing_input` (R11), each output not computed; a denominator given zero or negative decides by `if_denominator_not_positive` without the numerator (R11) |

Admission tests of the two defaults of R13 (ADR 0014 G3):

| Default | Practice | Acceptance | Reported | Warned |
| --- | --- | --- | --- | --- |
| `other_items` absent: none | The net financial position is gross debt less cash plus the items the analyst lists (R6; ESMA32-382-1138, guideline 39, through SPEC-0005 V15): an item not listed is not part of it, so an absent list is the list of no items | A credit analyst reads a position stated as gross debt and cash as having no other items | schema description; `meta.defaults_applied` (`/<sheet>/net_financial_position/other_items`, `[]`) | yes: it determines the net financial position, a headline amount; "warning:" convention naming the pointer |
| `reserve_balance` absent: none | The LLCR is the present value of CFADS over the loan life divided by the debt outstanding; the reserve balance is added only when the agreement provides for a reserve account (maintainer decision of 2026-11-08, above) | A lender reads an LLCR given without a reserve as computed without one | schema description; `meta.defaults_applied` (`/debt_schedule/reserve_balance`, `"0"`) | yes: it determines the LLCR, a headline ratio; "warning:" convention naming the pointer |

The schema carries no `default` keyword for either field, as for the net financial position of
`dcf.fcff` (SPEC-0001 Decision 25), which G3 allows. *Superseded: since the contract window of
SPEC-0014 (#450) the schema publishes `"default": "0"` for `reserve_balance`, and since SPEC-0001
R54 (#541) `"default": []` for `other_items`; the defaults themselves, their reports and the hashes
are those of R13; the "warning:" conventions of the table are the warnings `FM-W013` and `FM-W014`
of `diagnostics.warnings` since SPEC-0012.* G10.2 holds: the LLCR and the net financial position
always rest on amounts given by the analyst.

### Acceptance criteria
- **AC6** (R7, R10) — For every row above, an engine test removes one input of a complete
  input and finds the row's output null and listed with that pointer, and every other output
  unchanged.
- **AC7** (R7) — Golden cases with partial inputs for each method, expected values from an
  independent reference (`scripts/reference_ratios_partial.py`).
- **AC8** (R7; decision G) — The three version 1 error cases
  `ratios.profitability/invested-capital-missing`, `leverage-without-debt` and
  `average-without-opening` return the partial results of the reference.
- **AC9** (R9) — EBITDA without `ebitda_definition` leaves the EBITDA ratios not computed with
  `/ebitda_definition`; a blank definition is `FM-E001`.
- **AC10** (R11) — A covenant without its numerator amount is not tested with code
  `missing_input`; the others are tested; a covenant with a zero denominator and no numerator
  is decided by its rule.
- **AC11** (R12) — For each method, an input below the floor is refused with `FM-E027` and its
  alternative sets (engine test and a golden case `below-minimum` per method), and the method
  choices alone are refused; an input whose only complete output is not defined is accepted.
- **AC12** (R13) — Each default is listed in `meta.defaults_applied` with its warning only when
  it applies; given explicitly it is not; the hashes follow R13.
- **AC13** (R14) — A discount rate of −1 with a CFADS missing is `FM-E003` naming
  `/debt_schedule/discount_rate`.

## Amendment of 2026-12-24 — Ready for promotion: findings of the promotion review and audit (issue #552)

Status: **Approved by the maintainer on 2026-12-24** (issue #552, roadmap task in the M2 epic of
the ratios). The text above stays Approved. This amendment records the maintainer decisions D1
to D3 of 2026-12-24 and the defects found by the promotion review (B1, S1 to S10, N1 to N8) and
the promotion numerical audit (B1 to B3) of `ratios.profitability`, `ratios.capital_structure`,
`ratios.liquidity`, `ratios.working_capital` and `ratios.covenants` version 4 and
`ratios.debt_service` version 5 (commit 8acb85f), so that the six methods can be promoted from
preview to available. Promotion itself is not part of this amendment; issue #568 promoted them
(maintainer decision of 2026-12-26). It
adds R15 to R25 and AC14 to AC27 and amends R3, R10 and R13 where stated. Tier: numerical
change. Commit scope: `ratios`.

### Problem
A denominator that is positive by nature (revenue, total assets, current liabilities) was
used with its sign: a revenue of −1000 gave a DSO of −73 days, a net cash position gave a
negative cost of debt, a negative total assets gave a ROA. The D/E of the leveraged ROE had the
name of the D/E of the capital structure although its debt basis may differ. The two products
of the ROE decompositions were computed from rounded factors, so the decomposed ROE could differ
from the direct ROE in its last digits. A ratio beyond the decimal range in five of the six
methods stopped the whole group with an `FM-E008` that named no field, and a day ratio
multiplied before dividing, so an amount of 10^27 overflowed for a DSO of 365 days. Null
outputs of the covenants were not all listed in `diagnostics.not_computed`, descriptions of the
schemas named versions or stated a behaviour the engine does not have, the Accuracy sections
spoke of significant digits where the type holds 28 decimal places, and helpers were duplicated
across the modules.

### Maintainer decisions of 2026-12-24
- [x] **D1. A denominator positive by nature.** A denominator that is positive by nature and
  is given zero or negative makes that ratio not defined, with `diagnostics.not_computed`
  `reason_code` `not_defined`, a reason naming the amount and its sign, and the other ratios of
  the group still computed. Numerators (net income, EBIT, EBITDA, profit before taxes) may be
  negative. The table of R15 decides field by field; each field states its sign rule in its
  schema description (ADR 0014 G7).
- [x] **D2. Its own name for the D/E of the leverage form.** The ratio D / equity of the
  leverage form of the ROE decomposition is renamed `debt_basis_to_equity`: D on the basis of
  `leverage.debt_basis`, distinct from `debt_to_equity` of `ratios.capital_structure`, which is
  always on gross debt.
- [x] **D3. Exact products of the ROE decompositions.** The products of the three-factor and of
  the leverage form are computed with the exact arithmetic of the building blocks (ADR 0019,
  `crates/fairmark-core/src/wide.rs`) and rounded once, so the three-factor ROE equals the
  direct ROE, and the leverage form equals it under the condition of R22.

### Requirements (EARS)
- **R15** (D1; amends R3) — WHEN a denominator of the table below is given zero or negative,
  THE ENGINE SHALL report that ratio as not defined, with the reason "`<amount>` is zero" or
  "`<amount>` is negative (`<value>`)", and SHALL compute the other ratios of the group. A
  numerator is used with its sign, except the numerators positive by nature listed in the table
  (decision (b)). A ratio built from a ratio not defined is not defined (R10).

  | Method | Ratio | Denominator | Sign rule of the denominator |
  | --- | --- | --- | --- |
  | `ratios.profitability` | `roe`, `roe_three_factor/equity_multiplier`, `roe_leverage/debt_basis_to_equity` | equity | positive (unchanged) |
  | | `roi`, `capital_turnover` | operating return base: invested capital or total assets | positive (total assets and the capital turnover: new) |
  | | `capital_turnover`, `roe_three_factor/asset_turnover` (numerator) | revenue | positive (new, decision (b) of 2026-12-25) |
  | | `roe_three_factor/equity_multiplier` (numerator) | total assets | positive (new, decision (b) of 2026-12-25) |
  | | `roa`, `roe_three_factor/asset_turnover` | total assets | positive (new) |
  | | `ros`, `ebit_margin`, `ebitda_margin`, `roe_three_factor/net_margin` | revenue | positive (new) |
  | | `roe_leverage/cost_of_debt` | D, on the basis of `leverage.debt_basis` | positive (new): a net cash position (D at or below zero on the net financial position basis) gives no cost of debt |
  | | `roe_leverage/tax_rate` | profit before taxes | signed: zero is not defined, a loss before taxes is used with its sign (the leverage identity holds for any non-zero value) |
  | `ratios.capital_structure` | `debt_to_equity`, `nfp_to_equity` | equity | positive (unchanged) |
  | | `equity_ratio` | total assets | positive (new) |
  | | `primary_fixed_asset_coverage`, `secondary_fixed_asset_coverage` | fixed assets | positive (new) |
  | `ratios.liquidity` | `current_ratio`, `quick_ratio`, `cash_ratio` | current liabilities | positive (new) |
  | `ratios.working_capital` | `days_sales_outstanding` | revenue | positive (new) |
  | | `days_inventory_outstanding` | cost of sales | positive (new) |
  | | `days_payable_outstanding` | purchases | positive (new) |
  | `ratios.debt_service` | `interest_cover_ebit`, `interest_cover_ebitda` | interest; numerator EBIT or EBITDA | both positive (unchanged) |
  | | `nfp_to_ebitda` | EBITDA | positive (unchanged) |
  | | `dscr/t` | debt service of the period | positive (unchanged) |
  | | `llcr` | debt outstanding | positive (unchanged) |
  | `ratios.covenants` | tested value | the contractual denominator | decided by `if_denominator_not_positive` (unchanged) |
  | | `headroom_relative` | threshold | positive (unchanged) |

  The reasons keep the text of version 1 ("revenue is negative (-1000)"), so every reason
  already published is unchanged; the conventions of each method list its denominators and
  numerators that are positive by nature. Decision (b) of 2026-12-25: a numerator positive by
  nature follows the rule of a denominator (revenue in the two turnovers, total assets in the
  equity multiplier, EBIT and EBITDA in the interest covers). Income numerators (net income,
  EBIT, EBITDA, profit before taxes, CFADS) keep their sign outside the interest covers.
  Confirmed by the maintainer on 2026-12-25: the interest covers stay not defined with EBIT or
  EBITDA zero or negative.
  Decision (c) of 2026-12-25, the one rule: a ratio is not defined only when an amount of this
  table breaks its sign rule (a denominator that is zero, or negative where the rule says
  positive, or a numerator the table requires positive that is zero or negative); every other
  amount, in particular a balance item that can legitimately be zero (current assets, cash,
  inventories, receivables, payables, gross debt, equity as a numerator, D in D / equity, the
  net financial position), is used with its sign, and a zero numerator gives a ratio of 0.
- **R16** (D2) — The output `roe_leverage/debt_to_equity` of `ratios.profitability` SHALL be
  named `roe_leverage/debt_basis_to_equity`, with the label "D / equity (debt basis), leverage
  form" in the audit trail; its description states the debt basis and that it differs from
  `debt_to_equity` of `ratios.capital_structure`. The glossary has one entry for each.
- **R17** (D3; amends R10) — THE ENGINE SHALL compute every ratio of the five groups as one
  exact fraction rounded once: a quotient n / d, a day ratio n × days / d, and every ratio built
  from other ratios (the three-factor ROE, the leverage effect, the pre-tax ROE and the ROE of
  the leverage form, the cash conversion cycle) from the exact values of its parts, with the
  exact arithmetic of `wide.rs` and its one rounding (half to even, ADR 0019 P1, class 1). The
  average of an opening and a closing balance, the margins, the sum of equity and non-current
  liabilities, the net financial position and the present value of CFADS with the reserve
  balance are exact sums of the exact amounts, rounded once; every later result is computed
  from the exact value, not from the value shown (final audit of 2026-12-25). The present value
  of CFADS is the exact sum of the present values of the periods shown, rounded once, and the
  headroom of a covenant the exact difference of the threshold and the tested value shown (the
  totals rule, SPEC-0001 Decision 34). An operand written in a step is its value when that value
  is exact, otherwise its expression with the amounts substituted, between parentheses, so that
  recomputing a step from what it writes gives the value it shows (final audit of 2026-12-25,
  finding D3). A part
  beyond the decimal range enters its composite with its exact value. A value
  whose exact quotient is nearer to zero than half of 10^-28 is 0, as the division of `Decimal`
  gives it.
- **R18** (review B1) — WHEN a ratio of `ratios.profitability`, `ratios.capital_structure`,
  `ratios.liquidity`, `ratios.working_capital` or `ratios.debt_service` exceeds the decimal
  range, THE ENGINE SHALL return it null with one `diagnostics.not_computed` entry
  `out_of_range` whose `inputs_to_change_pointers` lists the inputs of its numerator, then of
  its denominator (for a ratio built from other ratios, those of its parts), and one convention
  counting such ratios, and SHALL return every other output (SPEC-0015 decision D27, extended
  from `ratios.debt_service` to the five groups; one implementation in `ratios/mod.rs`). A
  ratio built from other ratios is null only when its own value exceeds the range. WHEN an
  output amount (a margin, the net financial position, the present value of CFADS) exceeds the
  decimal range, THE ENGINE SHALL refuse the input with `FM-E008` whose message names the
  amount, located at its input amounts (`pointer`, `pointers`, a fix that names them; for the
  net financial position its gross debt, cash and other items), never an `FM-E008` without a
  field.
- **R19** (review S1, N6; audit D2 and S1 of 2026-12-25; amends R11) — For each covenant, THE
  ENGINE SHALL list in `diagnostics.not_computed` every one of `value`, `headroom` and
  `headroom_relative` that is null, and `value_unrounded` when `rounding` is given and it is
  null: `missing_input` with the amounts lacking (R11); `not_defined` with the reason of the
  denominator when the covenant is decided by `if_denominator_not_positive`; `out_of_range`
  with the inputs to change when the tested value, the headroom or the relative headroom
  exceeds the decimal range (the two amounts, and the threshold for the headroom and the
  relative headroom, and for every output when the headroom is what exceeds the range), the
  covenant not tested with `not_tested_code` `overflow` unless only the relative headroom
  exceeds it. WHEN the tested value rounded as the agreement states is not exactly
  representable in the decimal type (28 to 29 significant digits), THE ENGINE SHALL not test
  the covenant, with `not_tested_code` `not_representable` and a reason that says so without a
  magnitude, SHALL list `value`, `headroom` and `headroom_relative` with the shared reason code
  `not_representable` (SPEC-0012 decision 16, R21), with no input to change, and SHALL return
  `value_unrounded`, the quotient to the precision of the decimal type, which fits. A relative
  headroom beyond the range no longer is `not_defined`. The headroom is the exact difference of
  the tested value as shown (rounded when `rounding` is given) and the threshold, rounded once
  (the totals rule, R17), and the conventions and the methodology page say so.
- **R20** (review S2, S3, S7, N3, N5) — The schema descriptions SHALL state the behaviour of
  the engine and name no method version: the opening balance sheet says that with average
  balances the outputs that need it are not computed and that the input is refused with
  `FM-E027` when none can be computed without it; `other_items` says that the default applies
  when `gross_debt` and `cash` are given; `roe_three_factor/roe` says it equals `roe`; an absent
  `debt_schedule` is "not given" in every description, convention and page. The docstrings of
  `python/fairmark/ratios.py` name no version and document `number_format`.
- **R21** (review S4) — The message of `FM-E027` SHALL end with "the method choices alone
  compute nothing" only when the input gives nothing but the method choices, and with "the
  inputs given compute no output" otherwise.
- **R22** (review S6) — The pages SHALL state completely when the leverage form equals the
  direct ROE: the operating return base equals equity plus D, the profit before taxes equals
  EBIT minus the financial charges, and the net income equals the profit before taxes minus the
  taxes, every balance on the same convention (closing, or the average of opening and closing,
  which is linear).
- **R23** (review S5) — One term, "valuation date", SHALL name the date of `pv_cfads`, of
  `reserve_balance` and of `debt_outstanding`: the start of the first period of the schedule.
- **R24** (review S10, N1, N2, N4, N8) — The shared pieces SHALL live once in `ratios/mod.rs`:
  the net financial position of a balance sheet, the ratio over a positive denominator (no
  alias), the ratio under a label built at run time, the reading of the two balance sheets, the
  conventions of the denominators, and the range report of R18. An empty `debt_schedule.periods`
  is `FM-E002` with a message that names the periods; a rounding of a covenant with too many
  decimal places has a fix; every explain step of a sum or a margin writes the words of its
  formula before the numbers; `FM-W014` says, when the LLCR is not defined, that the assumption
  changes no number.
- **R25** (audit B1, B2, B3) — The Accuracy sections of the six pages, in English and in
  Italian, SHALL speak of 28 decimal places (the scale of the decimal type, within its 96-bit
  mantissa), not of significant digits. The concept pages SHALL list `reserve_balance` of
  `ratios.debt_service` among the defaults reported and not written into the input, and SHALL
  state that a number and a string of the same decimal hash alike while `"2500.00"` and
  `"2500"` do not. `specs/method-evidence.yaml` and `tasks.md` SHALL record that the values of
  the golden cases of the six methods were confirmed by the independent reference of the
  promotion audit.

### Acceptance criteria (continued)
- **AC14** (R15) — For each new row of the table of R15, an engine test gives the denominator
  zero and then negative and finds the ratio not defined with the reason, every other ratio
  unchanged; the reproducers of the review: revenue −1000 leaves the DSO not defined; the net
  financial position basis with D −200 leaves `cost_of_debt` and the leverage form not defined;
  a negative total assets leaves ROA and ROI on total assets not defined.
- **AC15** (R15) — A golden case per method with a negative denominator positive by nature,
  expected values derived by hand in the file.
- **AC16** (R16) — The output schema of `ratios.profitability` has `debt_basis_to_equity` and
  no `debt_to_equity` under `roe_leverage`.
- **AC17** (R17) — The three-factor ROE equals the direct ROE on a seeded sample and on the
  audit reproducer with a positive revenue (revenue 1, net income 69554, equity 894, total
  assets 86368000); the leverage form equals it under the condition of R22.
- **AC18** (R17) — A day ratio whose product n × days exceeds the decimal range while the ratio
  fits is computed (trade receivables and revenue 10^27, basis 365: DSO 365), golden case.
- **AC19** (R18) — For each of the five groups, a ratio beyond the range is null and listed
  `out_of_range` with its inputs, the others computed (reproducer: net income 10^10 over equity
  10^-20); a margin beyond the range is `FM-E008` with its fields.
- **AC20** (R19) — A covenant decided by its rule lists `value` and `headroom` `not_defined`; a
  covenant whose tested value overflows lists its three outputs `out_of_range`; a relative
  headroom beyond the range is `out_of_range`.
- **AC21** (R20) — The schemas of the new versions contain no "version" followed by a number in
  a description.
- **AC22** (R21) — `FM-E027` with amounts given ends with "the inputs given compute no output";
  with the method choices alone, with "the method choices alone compute nothing".
- **AC23** (R23) — "calculation date" appears in no schema description, convention or page of
  `ratios.debt_service`.
- **AC24** (R24) — An empty `periods` gives `FM-E002` at `/debt_schedule/periods` with a
  message naming the periods; the rounding error has a fix; `FM-W014` with debt outstanding
  zero says that the LLCR is not defined.
- **AC25** (R25) — The six Accuracy sections, in both languages, say "28 decimal places".
- **AC26** (R17, R18) — The random comparison with the independent reference
  (`python/tests/test_reference_ratios_partial.py`) passes with the rules of R15.
- **AC27** — Every golden case of the six methods passes; the golden changes the maintainer
  approves are recorded below with their files.
- **AC28** (R19, audit D2 and S1) — Engine tests (`ratios_promotion.rs`): a rounded tested
  value inside the range that needs 30 digits
  (`d2_a_rounded_value_inside_the_range_is_not_representable`) and the audit reproducer
  285826.708870 / 5.15963E-23 at 4 decimal places
  (`s1_a_value_not_representable_is_listed_not_representable`) are not tested with
  `not_representable`, list `value`, `headroom` and `headroom_relative` with the reason code
  `not_representable` and no input to change, and return `value_unrounded`
  (5539674528406106639429571500.3, Python `fractions`); a rounded value the type holds with
  fewer places is tested (`d2_a_rounded_value_held_with_fewer_places_is_tested`).
- **AC29** (R17, audit D3) — Engine tests (`ratios_promotion.rs`): a ratio on an average that
  rounds to 0 writes the average as its expression and never "1 / 0"
  (`d3_a_ratio_on_a_rounded_average_writes_its_exact_operand`); a negative operand after a
  minus is written between parentheses
  (`a_negative_operand_after_a_minus_is_written_in_parentheses`).
- **AC30** (R17, R19, audit S2 and N3) — Engine tests: 10000000000 / 3 at least 3333333333 has
  the headroom 0.3333333333333333333, the tested value as shown minus the threshold, and the
  conventions state the totals rule of the headroom
  (`s2_the_headroom_follows_the_totals_rule_and_the_conventions_say_so`); with `rounding` the
  headroom step names the rounded tested value
  (`n3_the_headroom_formula_names_the_rounded_tested_value`).

### Final review and audit of 2026-12-25
Maintainer decisions of 2026-12-25: (a) ADR 0019 is amended in a separate pull request (the exact
fraction of `wide::Exact` rounded once becomes the third building block); (b) numerators positive by
nature follow the rule of denominators (R15); (c) a balance item that can legitimately be zero keeps
a ratio of 0, and "not defined" applies only to the amounts of the table of R15, which cannot be
zero or negative by nature, or cannot be zero as a denominator (R15, the one rule, stated in the
same sentence in the conventions of every method, in the methodology pages and in
`explain.conventions`); (d) the exact net financial position changes `dcf.fcff` from version 6 to
version 7 (SPEC-0001 Decision 33). Findings fixed: composites from exact parts beyond the range
(R17, R18); exact margins, net financial position and sum of present values (R17); the name of D /
equity in reasons; the rounded covenant value that does not fit; an absent debt schedule or leverage
block is "not computed" everywhere; the sign rule of every amount field; release notes and migration
separating new from existing rules; the rounding convention stated once with its tie rule; the net
financial position located at its amounts; mutation budget documented; the threshold among the
inputs of a headroom overflow. Golden changes needed, approved by name before they are made:
`ratios.profitability/zero-revenue.yaml` (`/capital_turnover/value` and
`/roe_three_factor/asset_turnover/value` `0` → `null`, decision (b)) and
`ratios.debt_service/no-debt-schedule.yaml` (description and source: "not computed").

Second round of 2026-12-25, maintainer decision and findings of the review and the audit of pull
request #555. (e) The totals rule (SPEC-0001 Decision 34): every total that the explain shows
line by line is the exact sum of the values shown on its lines, rounded once; in this spec it
sets the present value of CFADS (the present values of the periods shown) and the headroom of a
covenant, computed with the one exact sum of the exact fraction, and no exact value leaves the
present value building block. (f) The interest covers stay not defined with EBIT or EBITDA zero
or negative (confirmed). Findings fixed: a ratio step writes an operand that is not exact as
its expression, so it never shows "1 / 0" for an average that rounds to 0 (D3); a covenant whose
tested value rounded as the agreement states is not exactly representable in the decimal type
(28 to 29 significant digits) is not tested, with one wording in its reason, its entry, the
conventions and the methodology page (D2), and with its own `not_tested_code`,
`not_representable` (maintainer decision of 2026-12-25, principle IX): `overflow` keeps only
the tested value or the headroom beyond the range; the conventions of `ratios.covenants` state
the one rounding (`wide::ROUNDING_CONVENTION`); a negative operand after an operator is written
between parentheses. No golden file changes.

Third round of 2026-12-25, maintainer decision and the second round of the numerical audit and
the code review of pull request #555. (g) A shared reason code of `diagnostics.not_computed`,
`not_representable` (SPEC-0012 decision 16, R21), additive, used only where a value fits the
range but its rounding as requested is not exactly representable in the decimal type. Findings
fixed: a covenant not tested with `not_representable` lists its outputs with that reason code,
not `out_of_range`, and returns `value_unrounded` (S1, R19, AC28); the conventions state that
the headroom follows the totals rule and say exactly what is rounded once (S2, AC30); the note
on a displayed headroom says that it is exactly 0 (N1); the headroom step names the rounded
tested value (N3); the totals rule is scoped to the totals it covers (SPEC-0001 Decision 34),
and the pages list the balance items of R15 word for word. No golden file changes.

### Golden cases on `main`
The changes needed, to be approved by the maintainer by name before they are made (AGENTS.md,
"How an approved golden change is made"):
- R16: the 14 files of `tests/golden/ratios.profitability/` that name
  `/roe_leverage/debt_to_equity` rename it `/roe_leverage/debt_basis_to_equity` (expected values
  unchanged).
- R15: `ratios.profitability/negative-invested-capital.yaml`, `/capital_turnover/value` `-10`
  becomes `null` (invested capital −500 is a denominator positive by nature), with its source
  note.
- R19: `ratios.covenants/missing-amounts.yaml`, `expect_counts` `not_computed` `7` becomes `9`
  (covenant 2, decided by its rule, lists `value` and `headroom` `not_defined`).
Approved by the maintainer on 2026-12-24 and made by the orchestrator in commit 7357db1. No other
expected value, error code or count of `tests/golden/` changes; the last digits of the
three-factor ROE, the cash conversion cycle and the present value of CFADS move within the
tolerance of 10^-20.

### Interfaces (changes)
- Method versions: `ratios.profitability`, `ratios.capital_structure`, `ratios.liquidity`,
  `ratios.working_capital` and `ratios.covenants` 4 → 5, `ratios.debt_service` 5 → 6: ratios
  become not defined (R15), an output is renamed (R16), last digits move (R17), errors become
  partial results (R18), entries are added to `diagnostics.not_computed` (R19) and
  descriptions change (R20, R23). Earlier schema snapshots are not edited.
- Output enumerations: `covenants[].not_tested_code` gains `not_representable` (R19); the
  reason codes of `diagnostics.not_computed` gain `not_representable` (SPEC-0012 decision 16,
  R21), additive, the envelope stays at version 2.
- Errors: no new code. `FM-E002` gains a variant whose message names the list of periods (one
  condition, one code); the message of `FM-E027` gains its second ending (R21); `FM-E008` of the
  five groups gains its fields (R18).
- Warnings: no new code; the text of `FM-W014` when the LLCR is not defined (R24).
- Exact arithmetic (R17): the ratios use `wide::Exact`, as `ratios.covenants` already does for
  its exact comparison (maintainer decisions D3 and B1 of 2026-12-24); every value that enters
  or leaves the computation is a `Decimal`. ADR 0019 is amended separately (decision (a) of
  2026-12-25). The net financial position of `dcf.fcff` shares the exact sum: its value changes
  only where the sequential decimal sum rounded (more than 28 significant digits), so
  `dcf.fcff` moves from version 6 to version 7 (decision (d), SPEC-0001 Decision 33 and R55).
- Out of scope, proposed to the maintainer as new scope: an `FM-E027` of `ratios.debt_service`
  whose alternative sets propose a debt schedule (today a set that names only the block
  `/debt_schedule` is left out, R12).
