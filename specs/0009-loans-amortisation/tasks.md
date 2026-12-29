# SPEC-0009 — Tasks

Status: active (SPEC-0009 approved on 2026-11-08).

Rules: test first; one task per commit; `[P]` tasks touch disjoint files and can run in
parallel; tick a task only when `just check` passes.

## Phase A: instalment, number of instalments, future value (issue #136)

### Tests (write first, they must fail)
- [x] T1 Reference functions `scripts/reference_loans.py` (50 digits, local context):
  periodic rate, instalment, number of instalments, future value, schedules [R1, R6, R8, R10,
  R12 to R20]
- [x] T2 [P] Golden cases `tests/golden/loans.instalment/`: ECMA-376 (AC1), balloon and due
  against the reference, form (b), rate zero, errors [AC1, AC2, AC11, AC12, AC12a]
- [x] T3 [P] Golden cases `tests/golden/loans.number_of_instalments/`: whole and non-integer
  `n*`, final instalment, due, rate zero, errors [AC3, AC11]
- [x] T4 [P] Golden cases `tests/golden/tvm.future_value/`: ECMA-376 (AC4), reference, rate
  zero, errors [AC4, AC11]
- [x] T5 [P] Contract cases for the three methods [R5, R11; AC13]

### Implementation
- [x] T6 Error variants `FM-E020` and `FM-E021`, code tests,
  `docs/en/reference/errors.md` [R7, R9]
- [x] T7 `tvm::annuity_factor` extracted from `tvm.annuity` (refactoring, numbers unchanged)
- [x] T8 `loans.rs`: rate-form helper, `loans.instalment`, `loans.number_of_instalments`
  with explain and conventions; unit tests [R1 to R9]
- [x] T9 `tvm.future_value` with explain and conventions; unit tests [R10, R11]
- [x] T10 Registry entries, `uv run just generate` [R1 to R11]

### Adapters and docs
- [x] T11 [P] Python helpers `fm.loans.instalment`, `fm.loans.number_of_instalments`,
  `fm.tvm.future_value`; cross-check with `numpy_financial` (`pmt`, `nper`, `fv`) [AC3]
- [x] T12 [P] Methodology pages `loans-instalment.md`, `loans-number-of-instalments.md`,
  `tvm-future-value.md`, nav, index; Italian edition; release note `changes/136.feature.md`

## Phase B: amortisation schedules (issue #137)

### Tests (write first, they must fail)
- [x] T13 [P] Golden cases `tests/golden/loans.amortisation_schedule/`: ECMA-376 principal
  portions (AC5), French, fixed amortisation schedule, bullet, grace and balloon, rounding
  `half_up` and `half_even`, textbook worked examples, errors [AC5 to AC10, AC15]
- [x] T14 [P] Contract cases `tests/contracts/loans.amortisation_schedule.yaml` [R5, R19, R22]

### Implementation
- [x] T15 Error variants `FM-E022` and `FM-E023`, code tests, error reference [R15, R16, R21]
- [x] T16 `loans.amortisation_schedule` with rows, totals, final adjustment, bounded explain
  and conventions [R12 to R22]
- [x] T17 Property and unit tests: sums, monotone balances, present value of instalments,
  time k, form (a) equals form (b), explain size [AC8, AC12a, AC13, AC14]
- [x] T18 Registry entry, `uv run just generate`

### Adapters and docs
- [x] T19 [P] Python helper `fm.loans.amortisation_schedule`; reference comparison on random
  loans; cross-check with `numpy_financial` (`ipmt`, `ppmt`)
- [x] T20 [P] Methodology page `loans-amortisation-schedule.md`, nav, index; Italian
  edition; glossary terms; release note `changes/137.feature.md`

## Project
- [x] T21 Conventional Commit scope `loans` (one scope per theme module) in
  `scripts/conventions.py` and `docs/en/project/conventions.md`
- [x] T22 Roadmap: issues #136 and #137 done, page regenerated with `scripts/roadmap.py render`

## Verification
- [x] T23 `uv run just check` green; `numerical-auditor` and `code-reviewer` reviews done,
  findings applied, all AC ticked in spec.md; recorded in the description of pull request #156
  (https://github.com/salvo8519/fairmark/pull/156, section Verification); ticked by maintainer
  decision of 2026-11-08

## Amendment A: rounding of every amount (issue #498)

Test first: T24 to T26 were written before the engine change and failed on it.

- [x] T24 Exact-rational reference `schedule_every_amount` in `scripts/reference_loans.py`
  (`fractions.Fraction`, R24 to R27, R32), and R32 in the 50-digit `schedule` [R24 to R27, R32]
- [x] T25 Golden cases from the reference: `french-every-amount-watts`,
  `french-every-amount-bank-mortgage` (synthetic, ESIS layout, 144 rows), the tie pairs of AC18
  and AC20, `fixed-grace-balloon-every-amount`, the errors of AC21 and AC26 [AC16 to AC21, AC26]
- [x] T26 `crates/fairmark-core/tests/loans_rounding.rs` (AC19, AC22 to AC27, R31) and contract
  cases of R29 [AC19, AC22 to AC27]
- [x] T27 `loans.rs`: `rounding.applies_to` with its default in `meta.defaults_applied`, interest
  rounded once from the exact product, R26 and R32, conventions and steps of R29; version 4,
  `uv run just generate` [R23 to R32]
- [x] T28 Python helper `rounding_applies_to`; seeded comparison with the exact reference
  (`python/tests/test_reference_loans.py`) [AC24]
- [x] T29 Methodology page (English and Italian), release notes `changes/498.*.md` and their
  translations [R29, Interfaces]

## Amendment of 2026-12-26 (issue #561)
- [x] T30 Tests first: AC28 and AC29 in `crates/fairmark-core/tests/exact_values.rs` [AC28, AC29]
- [x] T31 The exact total paid, totals and final adjustment, the closed form of the recurrence
  (`Owed`), the conventions; versions 5, 5 and 4; `uv run just generate` [R33, R34]
- [x] T32 Methodology pages, migration guide and release notes in English and Italian [R33, R34]
- [x] T33 Maintainer decision of 2026-12-26 (option (b)): exact closing balances with
  `wide::RunningSum`, the convention, test AC30, the methodology page and the migration guide
  [R35, AC30]
- [x] T34 Review round of pull request #570: `FM-E021` on the exact interest and n* at the
  boundary, the bounded search upwards, the tests of the missed mutants (the search downwards,
  a balance of zero under `every_amount`), the sign notation, the pages, the migration guide and
  the release notes with every effect of versions 4 and 5 [R36, AC31]
- [x] T35 Fourth round of pull request #570: `FM-E021` names the exact threshold
  i × b_1 / (1 + i) rounded towards zero, n* from the exact share in every case, the step says
  when the recurrence moved N from ⌈n*⌉, the first period repaid found by bisection on the
  closed form of the amount owed; tests of the boundary loans of AC31 against exact fractions
  in `crates/fairmark-core/tests/mutants_loans.rs` (the 400 seeded boundary loans of the
  fourth round were checked by a script outside the repository, not committed; the seeded
  sample of AC3 in `python/tests/test_reference_loans.py` now covers the boundary) [R36, AC31]
- [x] T36 Maintainer decisions of 2026-12-28: no tolerance; the interval of the fractional
  number of instalments, its fast and slow corners, n_lo and n_hi, the final adjustment and
  `FM-W022`; e_A from the last significant digit of the instalment; the directed interval of a
  converted rate; b_1 exact; the reference of `scripts/reference_loans.py` and the property test of
  AC3 (60 loans, 520 with `FAIRMARK_FULL_LOAN_SAMPLE=1`); the final adjustment of a fixed schedule
  by its definition (AC19); the pages, the migration guide and the release notes [R36, AC3, AC19,
  AC31]
- [x] T37 Final audit of ade1d08, defect D-R: the periodic rate of rate form (a) and the
  equivalent rate of `rates.convert` from the exact quantities of the rate given, rounded once
  (`rates::Direct`); the interval of the gross periodic rate from that one rounding;
  `rates.convert` 3 → 4; tests failing on ade1d08 in
  `crates/fairmark-core/tests/rate_conversion_exact.rs`; SPEC-0015 decision D34, the pages, the
  migration guide and the release notes [R37, AC32]

## Amendment B: contractual and analytical regimes, schedules in advance (issue #580)

Status: active (Amendment B approved on 2026-12-29, with the decisions after the coherence
review of the same day). Test first across tasks: T39 to T41 fail by design until T44 to T46;
they are ticked when their own done condition holds and `just lint` and `just check-generated`
pass, and the full `just check` is the condition of T50 (maintainer decision of 2026-12-16).
One task per commit, scope `loans`.

### Before any test
- [ ] T38 Golden change lists, no file edited (`test-engineer`, reported to the orchestrator;
  decision B1). Two exact lists over every file of `tests/golden/loans.instalment/`,
  `loans.amortisation_schedule/` and `loans.number_of_instalments/`: (1) the files whose inputs
  change (the required `regime` and its value; under `contractual` in the schedule,
  `rounding.applies_to` written explicitly, `constant_amount` where version 5 applied its
  default), and (2) separately, the files whose expected values change, with the old and the new
  value of every changed expectation, computed by the exact reference of T39 (cases without
  `rounding`, which become `analytical`; cases of the number of instalments whose version 4
  result carried a final adjustment, now N0 = n + 1 with `FM-W025` (decision D1: at least
  `recompute-ecma-376.yaml` and `small-negative-rate-minus-1e-9-1200-due.yaml`, and the two
  files the spec leaves to the reference, Migration impact), or whose `FM-W022` moves with the
  e_A of R45; `error-timing-due.yaml`, whose input becomes valid). The files of AC39 and AC49
  are named one by one as unchanged in value. List (1) needs no code; list (2) is completed
  once T39 has its reference. Done when the orchestrator has asked the maintainer and recorded
  the yes or no for each named file in the pull request; no golden file of the three methods is
  touched before [R38, R39, R45, R52, R54]

### Tests (write first, they must fail)
- [x] T39 Exact-rational reference in `scripts/reference_loans.py`, written from R39 to R53
  without reading the Rust code: the scale of R40; the schedule in both regimes, both modes of
  the contractual schedule and both timings, with grace periods, balloon amounts, interest in
  advance (w = i / (1 + i)) and the maturity row (B v and i × B v with a balloon amount, R6);
  the present value of R48 (exact plan and plan returned); the analytical instalment; the number
  of instalments of version 5: N0, its exact final instalment, the interval with e_A from the
  declaration and the conditions of `FM-W025` (with X) and `FM-W022` (R45), the final instalment
  below the precision of a decimal (R54); the condition of `FM-W024`. Done when it reproduces
  the eight hand derivations of Amendment B exactly, present values included, and the values of
  AC56 (a test in `python/tests/test_reference_loans.py` asserts them) [R40 to R50, R54]
- [x] T40 [P] New golden cases from the reference, tolerance 0, each source naming the
  requirement and the hand derivation (and, for the cases in advance with interest in advance,
  "a Fairmark convention, derived from the financial equivalence of R48; readings in Palestini,
  sections 4.3 and 4.5.1, and Pratelli, lecture 12"):
  `analytical-french-3-periods`, `contractual-french-3-periods`,
  `contractual-french-due-3-periods`, `contractual-french-due-negative-rate`,
  `contractual-french-due-grace`, `analytical-french-due-grace`, `contractual-bullet-due`,
  `analytical-bullet-due`, `contractual-french-due-balloon` (schedule); `analytical-arrears`,
  `analytical-advance`, `contractual-advance-balloon` (instalment); `contractual-round-trip`
  (number of instalments: N0 = 4, final 0.01749, `FM-W025`) and `analytical-round-trip` (AC43:
  N0 = 4, final 1.98 × 10^−25, `FM-W025`); the `FM-E001` cases of AC40 in each method, the
  missing `applies_to` under `contractual` included; the final instalment below the precision
  of AC54. Done when every file fails on the current code for the expected reason [AC33 to
  AC36, AC40, AC43 to AC47, AC54]
- [x] T41 [P] `crates/fairmark-core/tests/loans_regimes.rs` (AC37 scale cases, AC38 properties
  with rates down to −90% in advance, AC48 financial equivalence, AC50 zero principal portions,
  AC52 explain size, the measured final adjustment of the analytical regime against
  u × Σ (1 + i)^m, AC9 restated), AC42 in `tests/exact_values.rs`, AC53 (e_A from the
  declaration, `FM-W022` text and fix), AC56 (AC31 restated for version 5) and AC57 (the count
  always N0, `FM-W025` and `FM-W022` exclusive and exact in their conditions) in
  `tests/mutants_loans.rs`, contract cases of AC41 and the text check of AC36 in
  `tests/contracts/loans.*.yaml`, the seeded checks of AC34, AC43, AC48 and AC54 in
  `python/tests/test_reference_loans.py`, and AC55: the shares of `FM-W025` and `FM-W022` and
  the distribution of N0 − n on the 520 seeded loans, per regime, measured and asserted against
  the figures the page will publish (T49). Done when they compile and fail only on the missing
  behaviour [AC34, AC36 to AC38, AC41 to AC43, AC48, AC50, AC52 to AC57]

### Approved golden changes
- [ ] T42 The changes of T38 that the maintainer approved, made by the orchestrator with git
  (never by a subagent), the authorisation (files and date) in the commit message, label
  `numerical-change`. Done when the diff of `tests/golden/` contains exactly the approved files
  [R52]

### Implementation
- [x] T43 `FM-W024` in `diagnostics.rs`, declared for the three loan methods, and `FM-W025`,
  declared for `loans.number_of_instalments`, with their catalogue entries and tests in
  `codes.rs`, the rewritten meaning of `FM-W022`, `docs/en/reference/errors.md` and the Italian
  edition. Done when the code tests pass and `just check-generated` is clean [R45, R51]
- [x] T44 `Regime`, `Grid`, `analytical_scale` (with |w|), the discount rate w and the checks of
  R38 in `loans.rs`; the output fields `regime` and `scale`; `loans.instalment` version 6 (R44,
  R6 unchanged) with its conventions, scale step and `FM-W024` (R43, R50). Done when the
  instalment golden cases of T40 and T42, AC37 and the instalment part of AC36 pass [R38, R40,
  R41, R43, R44, R50]
- [x] T45 `loans.amortisation_schedule` version 6: `every_amount` and the analytical regime on
  the one code path (R41), `constant_amount` unchanged and `applies_to` required under
  `contractual` (R39), rows in advance (R46), interest in advance and the maturity row (R47), R21
  and R32 under `analytical` (R41), a last instalment of 0 refused (R54), `FM-W024` (R50), the
  conventions and steps of R43 and R53. Done when the schedule golden cases, AC38, AC39, AC45 to
  AC50 and AC52 pass [R39, R41, R42, R46 to R50, R53, R54]
- [x] T46 `loans.number_of_instalments` version 5: the regimes, `rounding` under `contractual`,
  the scale with n = 10000, the count always N0 with its exact final instalment rounded once to
  a decimal (R45, decision D1), the interval with e_A from the declaration deciding only
  `FM-W025` (with X) and `FM-W022` (its fix the declaration), the final instalment below the
  precision of a decimal (R54), `FM-W024` (R50); the branch of the final adjustment removed
  from the current version. Done when AC42, AC43, AC44, AC53, AC54, AC56 and AC57 pass and the
  seeded sample of AC3 matches the exact reference of T39 [R45, R50, R54]
- [ ] T47 `uv run just generate`: snapshots v6, v6, v5 and `history.json`; tool examples. Done
  when AC51 holds and CI's immutability check of earlier snapshots passes [R52, AC51]

### Adapters and docs
- [ ] T48 [P] Python helpers: required `regime` in the three helpers, `rounding_applies_to`
  kept, `decimal_places` and `rounding_mode` in the number of instalments helper,
  `timing="due"` with every type in the schedule helper; nothing removed. Done when the helper
  tests and the docs snippets pass [R38, R39, R46]
- [ ] T49 [P] Methodology pages: regimes and the two contractual modes (`constant_amount` does
  not close at exactly zero, `every_amount` does), the scale and its limits, schedules in
  advance with interest in advance as a Fairmark convention and the two textbook readings, the
  maturity row (B v and i × B v), the financial equivalence, the question the number of
  instalments answers (N0, and the contractual reading of `FM-W025`), the round trip with its
  conditions and the shares of `FM-W025` and `FM-W022` measured by AC55, the guarantees at a
  negative rate, the bound of SPEC-0015 D34 as restated (also on `rates-convert.md`), one-line
  verified sources naming the document, only those of the Sources table of Amendment B (no
  "practice"; the Cassazione only through the commentary read, named); the migration guide
  with the three consequences of decision D1 listed in its "Migration impact", the behaviour of
  the number of
  instalments 4 → 5, the error reference (`FM-W022`, `FM-W024`, `FM-W025`), release notes
  `changes/580.*.md`,
  the Italian edition and glossary through `translator`. Done when `docs_sync.py coverage` and
  `impact`, `i18n.py check`, AC41's text check and AC55 pass [R39, R40, R43, R45, R47, R48, R50,
  R52]

### Verification
- [ ] T50 `uv run just check` green; `code-reviewer` and `numerical-auditor` (independent
  recomputation of the golden cases of T40 and T42 and a seeded sample in both regimes), every
  finding fixed in the pull request; every AC of Amendment B ticked. Done when the pull request
  records the reviews and the approved golden files [all of Amendment B]
