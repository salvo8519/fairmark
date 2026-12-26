# SPEC-0007 — Tasks

Status: active (SPEC-0007 approved on 2026-11-07). Issue #114.

Rules: test first; one task per commit; `[P]` tasks touch disjoint files and can run in
parallel; tick a task only when `just check` passes.

## Tests (write first, they must fail)
- [x] T1 [P] Reference functions in `scripts/reference_ratios.py` (Python `decimal`, 50 digits,
  local context, written from the formulas) [AC1 to AC4]
- [x] T2 [P] Golden cases `tests/golden/ratios.profitability/` [R1, R2, R3; AC1, AC2, AC3]
- [x] T3 [P] Golden cases `tests/golden/ratios.capital_structure/` [R1, R2, R3, R6; AC1, AC2, AC3]
- [x] T4 [P] Golden cases `tests/golden/ratios.liquidity/` [R1, R3; AC1, AC3]
- [x] T5 [P] Golden cases `tests/golden/ratios.working_capital/` [R1, R2, R3; AC1, AC2, AC3]
- [x] T6 [P] Golden cases `tests/golden/ratios.debt_service/` [R1, R3, R4, R6; AC1, AC3, AC4]
- [x] T7 [P] Contract cases `tests/contracts/ratios.*.yaml` (extreme inputs, conventions)

## Implementation
- [x] T8 `ratios/mod.rs`: `Balances`, `DayBasis`, `RatioValue`, `Ratio` trait with `Quotient`
  and `DayRatio`, balance resolver, `NetFinancialPosition`, with unit tests [R2, R3, R6]
- [x] T9 `ratios.profitability` with explain and conventions [R1, R2, R3]
- [x] T10 `ratios.capital_structure` [R1, R2, R3, R6]
- [x] T11 `ratios.liquidity` [R1, R2, R3]
- [x] T12 `ratios.working_capital` [R1, R2, R3]
- [x] T13 `ratios.debt_service` [R1, R2, R3, R4, R6]
- [x] T14 Registry entries, `uv run just generate` (schemas v1, index, methods reference)

## Adapters and docs
- [x] T15 [P] Python helpers `python/fairmark/ratios.py` with docstrings
- [x] T16 [P] Methodology pages `docs/en/methods/ratios-*.md`, nav entries, index rows
- [x] T17 [P] Release note fragment `changes/114.feature.md`
- [x] T18 Italian edition (`docs/it/methods/ratios-*.md`, index) with the glossary, stamped
- [x] T19 `uv run just check` green

## Verification
- [x] T20 `numerical-auditor` review, `code-reviewer` review, AC ticked in spec.md by the
  maintainer. Done: promotion numerical audit by `numerical-auditor` and promotion review by
  `code-reviewer` of 2026-12-24 on 8acb85f: the expected values of every golden case of the six
  methods are confirmed by the independent reference of the audit (no golden file edited);
  every finding fixed by the amendment of 2026-12-24 (issue #552, T48 to T60). Final
  `numerical-auditor` audit and `code-reviewer` review of pull request #555 on 2026-12-25
  (T61, T62); second round of the `numerical-auditor` audit and the `code-reviewer` review of
  2026-12-25 on the totals rule (T63) and its third round (T64). Every finding of every round
  fixed in pull request #555 (merged as 9587088). The acceptance criteria of spec.md are a
  list, not checkboxes, so nothing is left to tick there; their tests pass on main at 9587088
  and in the gates of the promotion (issue #568)

## Maintainer decisions of 2026-11-08 (spec.md)
- [x] T21 Leverage form of the ROE decomposition, optional `leverage` block, `debt` in the
  balance sheets [decision 2]
- [x] T22 ROA = EBIT / total assets [decision 3]
- [x] T23 Not-meaningful rules with a golden case each [decision 7]
- [x] T24 Optional `debt_schedule`; `reserve_balance` in the LLCR [decisions 8, 9]
- [x] T25 Golden tolerance 1e-20 for every `ratios.*` case [decision 10]
- [x] T26 Reference script, docs (English and Italian), glossary, release note, schemas v1
- [x] T27 `ratios.covenants` [R5; AC5]: separate method and issue #147 (decision 1), broken
  down in T28 to T35

## Covenants, issue #147 (plan.md, "Covenants")
- [x] T28 Reference function `covenants` in `scripts/reference_ratios.py` [R5; AC5]
- [x] T29 Golden cases `tests/golden/ratios.covenants/` and contract cases
  `tests/contracts/ratios.covenants.yaml` [R5; AC5; decision 1]
- [x] T30 `ratios/covenants.rs`: input, outcome, headroom, not-tested rule, explain and
  conventions, unit tests [R5; decision 1]
- [x] T31 Registry entry, `uv run just generate` (schema v1, index, methods reference)
- [x] T32 [P] Python helper `fairmark.ratios.covenants`
- [x] T33 [P] Methodology page `docs/en/methods/ratios-covenants.md`, nav entry, index row;
  Italian edition with the glossary, stamped
- [x] T34 [P] Release note fragment `changes/147.feature.md`; roadmap #147 done
- [x] T35 `uv run just check` green

## Partial input, issue #262 (amendment of 2026-11-09)
- [x] T36 Reference `scripts/reference_ratios_partial.py` (Python `decimal`, written from the
  formulas, no shared code) [R7, R10, R11; AC7, AC8]
- [x] T37 Golden cases with partial inputs for each method; the three approved version 1
  error cases of `ratios.profitability` replaced by their partial results [AC7, AC8, AC9,
  AC10]
- [x] T38 Engine test removing each input of the computability table [AC6]
- [x] T39 Shared `NotComputedEntry` with an optional `reason`; `statements.reorganise` output
  unchanged
- [x] T40 Every `ratios.*` method: optional amounts, `not_computed`, version 2, schemas v2
  [R7 to R11]
- [x] T41 Python helpers, methodology pages (English and Italian), release note
  `changes/262.feature.md`; roadmap #262 done

## Review of 2026-11-09 (issue #262)
- [x] T42 The floor (R12): `FM-E027` with the alternative sets, a golden case and an engine
  test per method; spec, errors page and method pages in English and Italian
- [x] T43 The two documented defaults (R13) in `meta.defaults_applied` with their warnings and
  their admission tests; `reserve_balance` reported, not written into the input
- [x] T44 The discount rate checked whenever given (R14)
- [x] T45 One net financial position formula and audit trail; no default value for a missing
  term; pointers sorted with array indices as numbers; covenant reason wording
- [x] T46 AC6 rows for the other items and the opening net financial position; `expect_length`
  in the new golden cases
- [x] T47 Minimal tool examples from the partial golden cases (`scripts/tool_examples.py`)

## Promotion review and audit, issue #552 (amendment of 2026-12-24)
Test first across tasks: T48 to T50 fail by design until T51 to T56 (maintainer decision of
2026-12-16); the full `just check` is the condition of T60.
- [x] T48 Engine tests `crates/fairmark-core/tests/ratios_promotion.rs` for AC14, AC16, AC17,
  AC19 to AC22 and AC24 [R15 to R21, R24]
- [x] T49 New golden cases with the hand derivation in their source: a negative denominator per
  method, the exact three-factor ROE, the DSO of 10^27, a ratio beyond the range, a covenant
  whose tested value overflows [AC15, AC17, AC18, AC19, AC20]
- [x] T50 The independent reference `scripts/reference_ratios_partial.py` follows R15, R16 and
  R19 [AC26]
- [x] T51 `ratios/mod.rs`: exact quotients, day ratios, averages and composites; the range
  report of R18 for every ratio; positive denominators; the shared helpers of R24 [R15, R17, R18,
  R24]
- [x] T52 The five groups on the shared pieces; `debt_basis_to_equity`; exact products of the
  decompositions [R15 to R18]
- [x] T53 `ratios.covenants`: every null output listed, relative headroom out of range, fix of
  the rounding error [R19, R24]
- [x] T54 `FM-E027` endings, `FM-E002` naming the periods, `FM-W014` when the LLCR is not
  defined [R21, R24]
- [x] T55 Schema descriptions, valuation date, Python docstrings [R20, R23]
- [x] T56 Versions 5 (`ratios.debt_service` 6), `uv run just generate`, migration notes [R15 to
  R24]
- [x] T57 Methodology pages, Accuracy sections, concept pages, errors and warnings pages,
  glossary, in English and Italian; release notes [R20, R22, R23, R25]
- [x] T58 `specs/method-evidence.yaml` and this file record the independent audit reference
  [R25]
- [x] T59 The golden changes of the amendment, made by the orchestrator after the maintainer's
  approval by name [AC27]. Done: 15 files approved on 2026-12-24, commit 7357db1
- [x] T60 `uv run just check` green; every golden case and the random comparison rerun. Done on
  2026-12-25 after the merge of `main` and decisions (c) and (d): 15233 Python tests and the Rust
  workspace passed
- [x] T61 Final review and audit of 2026-12-25: decisions (a) and (b), audit 1 to 4, review S1
  to S10 and N1 to N5 [R15, R17, R18, R19, R20]
- [x] T62 The golden changes of the final round (`ratios.profitability/zero-revenue.yaml`,
  `ratios.debt_service/no-debt-schedule.yaml`), made by the orchestrator after the maintainer's
  approval by name [AC27]. Done: approved on 2026-12-25, commit 4604cb4
- [x] T63 Second round of 2026-12-25: decisions (e) and (f), audit D2 and D3 and its nit, review
  C3 to C11; the totals rule in the present value of CFADS and the headroom, the present value
  building block without an exact accessor, tests with independent expected values
  and the `not_tested_code` `not_representable` [R15, R17, R19, R20, AC28, AC29]
- [x] T64 Third round of 2026-12-25: decision (g), the shared reason code `not_representable`
  (SPEC-0012 decision 16); audit S1, S2, N1 to N3 and review 1 to 5 with the nits; tests with
  independent expected values (Python `fractions` and `decimal`, by hand) [R15, R17, R19,
  AC28, AC29, AC30]

## Promotion (issue #568)
- [x] T65 Promotion of `ratios.profitability`, `ratios.capital_structure`, `ratios.liquidity`,
  `ratios.working_capital`, `ratios.covenants` (version 5) and `ratios.debt_service` (version
  6) to available (ADR 0012), maintainer decision of 2026-12-26 on the evidence of T20: one
  line each in `AVAILABLE` of `crates/fairmark-core/src/registry.rs`, issue #568
