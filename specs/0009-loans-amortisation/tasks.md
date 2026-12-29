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
