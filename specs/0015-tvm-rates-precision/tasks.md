# SPEC-0015 — Tasks

Status: active (SPEC-0015 approved on 2026-12-13, amended the same day by decisions D5 to D8 and
the corrections after T1). Issues #217, #175, #302, #189. Plan: `plan.md`; its one open question
is cited below as Q5.

Rules: test first (a test task is committed failing, or shown to fail on a mutation when the
property already holds, before the task that makes it pass); one task per commit; `[P]` tasks
touch files disjoint from every other task open at the same time and can run in parallel; tick a
task only when `uv run just check` passes. At most three agents at once.

One branch, `fix/217-tvm-rates-precision`, one pull request, tier Numerical change.

Gates:

- **G1, existing golden files.** No existing golden file is edited by any task. A difference
  found by T1, or by the `compare` run that ends each of T9 to T13, stops the work: the agent
  reports the file name, the old value and the new value to the orchestrator, who asks the
  maintainer for the named files (AGENTS.md, "How an approved golden change is made").
- **G2, open question Q5 (text of a decimal output).** T8 to T13 follow rule 8 of plan section B
  (the quotient as the division gives it, no padding). T14 and T15 write no sentence on the
  text of outputs, and the test `present_value_steps_show_the_numbers` keeps a comparison of
  numbers, until Q5 is answered. The blocks on Q1 to Q4 are lifted by decisions D5 to D8.
- **G3, snapshots.** Earlier snapshots are never edited. Each bump is made once, in the task
  named below, with `uv run just generate` and the trailer
  `Numerical-change: <method> v<N> -> v<N+1>` in that commit.

## Preparation
- [x] T1 Golden impact run, before any other task [Golden impact; D4; AC5 baseline].
  Role: `core-engineer`.
  Files: `scripts/golden_impact.py` (read-only, reuses `collect_values` of
  `scripts/contract_window.py`), `python/tests/scripts/test_golden_impact.py`,
  `specs/0015-tvm-rates-precision/values-before.json`,
  `specs/0015-tvm-rates-precision/golden-impact.md`, the table "Current outcome of the AC5
  inputs" of `plan.md`.
  Steps: baseline on unchanged code; spike of the arithmetic of plan sections B and C on the
  call sites (no explain text, no version bump, no error report change); run
  `tv.limited_horizon/horizon-600-near-perpetuity` first, then every golden case of the methods
  of the version table, of `tv.compare`, `series.project`, `loans.number_of_instalments` and
  `analysis.*`, with the Rust and Python runners and `golden_impact.py compare`; measure the
  AC5 inputs (rates -100 and -65) on the baseline; revert the spike commit.
  Done when: `golden-impact.md` lists every file run with its tolerance and outcome and every
  digit that moved inside a tolerance; the AC5 table is filled; `loans.number_of_instalments`
  shows no changed digit; the spike is reverted. Any value outside its tolerance or any changed
  error: stop under G1, nothing else starts.
  Result (2026-12-13): 316 files in scope, 0 outside tolerance; AC5 measured at -100, -65 and
  -66; four statements of the spec contradicted and corrected in the spec the same day.

## Tests (write first, they must fail)
Role for T2 to T7: `test-engineer`. Each new golden file names its independent source (the
50-digit reference script and the closed form).

- [ ] T2 [P] Rate domain and conversion errors [R1, R2, R4; AC1, AC2, AC5].
  Files: tests in `crates/fairmark-core/src/rates.rs` (domain helper),
  `crates/fairmark-core/tests/rate_errors.rs`.
  Done when: the tests assert the verdict of the exact comparison for every compounding with
  m > 1, and `FM-E008` at `/rate` with the `pointers`, `expected` and texts of plan section A
  for `rates.convert`, `tvm.xnpv` and `loans.instalment` form (a); for AC5, continuous rates of
  -66 and -100 give the R4 report in `rates.convert` and `loans.instalment`, never `FM-E012`
  and never a boundary rate, and -65 gives the value of the plan's AC5 table in `rates.convert`
  and neither the R4 report nor `FM-E012` in `loans.instalment`; they fail on the baseline
  (the -65 case of `rates.convert` holds today and is shown to fail on a mutation).
- [ ] T3 [P] Solver domain [R3; AC3, AC4].
  Files: tests in `crates/fairmark-core/src/tvm.rs` (solver),
  `tests/golden/tvm.xirr/monthly-rate-below-minus-one.yaml`, `scripts/reference_time.py` if the
  closed form needs a function.
  Done when: the unit test fails on the baseline; the golden value is reproduced by the
  reference at 50 digits, tolerance 1e-17.
- [ ] T4 [P] Present values rounded once [R5 to R10; AC6 to AC9, AC11, AC12].
  Files: `tests/golden/tvm.npv/rounded-once-15-percent.yaml`,
  `tests/golden/tvm.npv/negative-rate-five-periods.yaml`,
  `tests/golden/tvm.present_value/long-horizon-300-periods.yaml`,
  `tests/golden/dcf.fcff/flows-only-rounded-once-15-percent.yaml`,
  `tests/golden/tvm.xnpv/continuous-rate-10-from-1900-to-2199.yaml`,
  `crates/fairmark-core/tests/present_value_single_source.rs`,
  `crates/fairmark-core/tests/properties.rs`,
  `python/tests/test_reference_present_value.py`, `scripts/reference_npv_irr.py`,
  `scripts/reference_time.py`, `scripts/reference_dcf.py`.
  Done when: every expected value comes from a reference script; the property test is seeded
  and covers rates in [-0.9, 1], horizons 1 to 10,000, amounts 1e-6 to 1e12, and the signed
  error at a fixed negative rate; it also measures fractional times, mid-period timing and
  continuous compounding and records the bound found in `golden-impact.md` (decision D8); the
  three reported discount factors of `dcf.fcff` named in `golden-impact.md` are asserted at
  their last digit and a seeded property checks R8 as decision D7 reads it; the tests fail on
  the baseline or on a mutation.
- [ ] T5 [P] Annuity, future value and limited horizon at the limits [R8, R11, R12; AC10, AC13,
  AC14].
  Files: `tests/golden/tvm.future_value/small-payment-6600-periods.yaml`,
  `tests/golden/tvm.future_value/power-near-the-range.yaml`,
  `tests/golden/tvm.future_value/negative-rate-53-periods.yaml`,
  `tests/golden/tvm.annuity/future-value-near-the-range.yaml`,
  `tests/golden/tvm.annuity/due-negative-rate-20-periods.yaml`,
  `tests/golden/tv.limited_horizon/rate-close-to-growth.yaml`,
  `tests/golden/tv.limited_horizon/horizon-6600-discount-factor.yaml`,
  `python/tests/test_reference_tv.py`, `python/tests/test_reference_loans.py`,
  `scripts/reference_tv.py`, `scripts/reference_loans.py`.
  Done when: the references compute the annuity and the future value at 50 digits; the two
  cases near the range use rate 0.93 and 100 periods (1.93^100, about 3.60 × 10^28) and are
  shown to fail on a mutation, because the code before the change returns them; a seeded
  property covers negative rates and values of |r − g| on both sides of the direct-sum rule of
  the plan and prints the bound found; AC10 asserts that the two steps are equal and are 0; the
  other tests fail on the baseline.
- [ ] T6 [P] Results beyond the range, error report [R13; AC15].
  Files: `crates/fairmark-core/tests/error_reports.rs`,
  `tests/golden/tvm.future_value/error-result-beyond-the-range.yaml`.
  Done when: the tests assert `reason` `range`, `pointer` `/periods`, the other size inputs
  given in `pointers`, the limit in `expected` and a fix naming the fields, for `tvm.annuity`
  (present value beyond the range), `tvm.future_value` and `tv.limited_horizon`; the golden
  case is `tvm.future_value` with present value 1, rate 0.9458 and 100 periods (1.9458^100,
  about 8.12 × 10^28); they fail on the baseline, where the report has no pointer.
- [ ] T7 Future value not computed, versions [R14, R15; AC16, AC17; D1, D2, D5, D6].
  Files: `tests/golden/tvm.annuity/long-horizon-future-value-not-computed.yaml`,
  `tests/golden/tvm.annuity/future-value-beyond-the-range.yaml`,
  `crates/fairmark-core/tests/diagnostics.rs`, a version test in
  `crates/fairmark-core/src/registry.rs`.
  Done when: each golden case holds the present value of its closed form at 50 digits,
  `future_value` `null`, one `not_computed` entry with `out_of_range`,
  `inputs_to_change_pointers` equal to `["/periods", "/rate", "/payment"]`, `missing_any_of`
  and `permitted` empty, the convention line and no error; a test asserts the entry as nested
  by an analysis, its pointers under `/base_input`; a test asserts that an entry of another
  reason code has no key `inputs_to_change_pointers`; a test pins the fifteen versions of the
  plan's table, `tv.compare` 4 included, and the envelope at version 2 with five reason codes
  and the new property outside `required`.

## Implementation
Role for T8 to T13: `core-engineer`. Each task ends with `golden_impact.py compare` and the
golden runners (G1).

- [ ] T8 Building blocks, no method changed [R1, R5 to R9, R11; D7].
  Files: `crates/fairmark-core/src/present_value.rs` (new), `crates/fairmark-core/src/lib.rs`,
  `crates/fairmark-core/src/rates.rs` (`in_domain`; `pow` stays the one place of the integer
  power, on `Decimal::checked_powi`), `crates/fairmark-core/src/error.rs` (`beyond_range`, the
  precision conditions of R2 and R4 on the existing builders). No power is added to `num.rs`.
  Done when: the module implements rules 1 to 8 of plan section B as written (parts of a
  factor, one rate, rates per period, mid period, reported discount factors, fractional times,
  continuous compounding, text of the quotient), each with a unit test that names its rule; the
  code of the reverted spike may be restored as a start, with rule 5 changed as the plan
  states; no call site is switched; `compare` shows no difference from the baseline; no `f32`
  or `f64`.
- [ ] T9 Rate domains and `rates.convert` v3 [R1 to R4; AC1 to AC5; D3].
  Files: `crates/fairmark-core/src/rates.rs`, `crates/fairmark-core/src/tvm.rs` (`check_guess`,
  `solve_rate`, `newton`), `crates/fairmark-core/src/loans.rs` (form (a) error mapping),
  `crates/fairmark-core/src/codes.rs` (meaning and pointer of `FM-E008`),
  `schemas/rates.convert/`, `schemas/index.json`, generated references.
  Done when: T2 and the unit test of T3 pass; `rates.convert` is version 3 with its snapshots;
  the commit carries `Numerical-change: rates.convert v2 -> v3`; `tvm.xirr` is not bumped yet.
- [ ] T10 Present values of `tvm` through the shared function [R5 to R10; AC4, AC6 to AC9, AC11,
  AC12].
  Files: `crates/fairmark-core/src/tvm.rs` (`npv`, `npv_raw`, `present_value`,
  `period_discount_factors`, `xnpv`, `dated_npv`, `irr`, `xirr`), `schemas/tvm.npv/`,
  `schemas/tvm.present_value/`, `schemas/tvm.xnpv/`, `schemas/tvm.irr/`, `schemas/tvm.xirr/`,
  `schemas/index.json`, `crates/fairmark-core/tests/mutants_tvm.rs`.
  Done when: T3 and the `tvm` part of T4 pass; the reported discount factors of
  `tvm.present_value` do not move from the baseline in `compare` (rule 5); versions `tvm.npv`
  4, `tvm.present_value` 3, `tvm.xnpv` 3, `tvm.irr` 5, `tvm.xirr` 4, with one trailer each.
- [ ] T11 DCF engine and debt service through the shared function [R5, R6; AC6, AC7]. After T10.
  Files: `crates/fairmark-core/src/dcf/engine.rs`, `crates/fairmark-core/src/dcf/terminal.rs`,
  `crates/fairmark-core/src/dcf/fcff.rs`, `crates/fairmark-core/src/dcf/fcfe.rs`,
  `crates/fairmark-core/src/ratios/debt_service.rs`, `schemas/dcf.fcff/`, `schemas/dcf.fcfe/`,
  `schemas/ratios.debt_service/`, `crates/fairmark-core/tests/mutants_dcf_engine.rs`.
  Not parallel with T12: both regenerate `schemas/index.json`.
  Done when: the DCF part of T4 passes; the fallback branch and its convention are removed;
  the reported discount factors of the DCF do not move from the baseline in `compare`, the
  three named in `golden-impact.md` included (rule 5); the unit test
  `ratios::debt_service::tests::present_value_steps_show_the_numbers` is updated for the
  explain text of the division (`96` where it read `96.0`; gate G2);
  `long-horizon-400-periods` and `long-horizon-300-periods-mid-period` still pass; versions
  `dcf.fcff` 5, `dcf.fcfe` 3, `ratios.debt_service` 5, with one trailer each.
- [ ] T12 Annuity and future value [R11 to R14; AC13 to AC16; D1, D2, D6].
  Files: `crates/fairmark-core/src/tvm.rs` (`annuity_factor`, `accumulation`, `annuity`,
  `future_value`, `level_factor_steps`), `crates/fairmark-core/src/diagnostics.rs`
  (`ReasonCode::OutOfRange`, the field `inputs_to_change_pointers` with
  `skip_serializing_if`, `NotComputed::out_of_range`, `nested`),
  `crates/fairmark-core/src/not_computed.rs` and `crates/fairmark-core/src/ratios/mod.rs` (the
  three places that build an entry), `crates/fairmark-core/tests/mutants_tvm.rs`,
  `python/fairmark/tvm.py` and `python/fairmark/_core.py` (docstrings only),
  `schemas/tvm.annuity/`, `schemas/tvm.future_value/`, `schemas/envelope/v2.json`,
  `schemas/index.json`.
  Done when: T6 for the two methods, the `tvm` part of T5 and the golden cases of T7 pass;
  `AnnuityOutput.future_value` is nullable with its doc comment and units; the key
  `inputs_to_change_pointers` is written only on `out_of_range` entries and the existing key
  test of `tests/diagnostics.rs` passes unchanged; the test
  `annuity_closed_form_applies_at_a_rate_gap_of_exactly_one_billionth` is rewritten for the
  direct-sum rule of plan section C; `ENVELOPE_VERSION` is 2, `schemas/envelope/v1.json` is
  unchanged and `--diff-against` classes the change of `v2.json` as additive; versions
  `tvm.annuity` 3 and `tvm.future_value` 3, with one trailer each.
- [ ] T13 Limited horizon, `tv.compare` and loans [R5, R8, R12, R13, R15; AC6, AC10, AC14, AC15,
  AC17; D5]. After T10 and T12.
  Files: `crates/fairmark-core/src/tv/limited_horizon.rs`,
  `crates/fairmark-core/src/tv/compare.rs` (`Compare::VERSION` 4 and the pinned versions of its
  test), `crates/fairmark-core/src/loans.rs` (`level_instalment`, the division of
  `number_of_instalments`), `schemas/tv.limited_horizon/`, `schemas/loans.instalment/`,
  `schemas/loans.amortisation_schedule/`, `schemas/tv.compare/`, `schemas/index.json`,
  `docs/en/methods/tv-compare.md` if the page states a version,
  `specs/0015-tvm-rates-precision/golden-impact.md`,
  `crates/fairmark-core/tests/mutants_loans.rs`, `crates/fairmark-core/tests/codes_coverage.rs`.
  Done when: the rest of T5, T6 and T7 pass; `present_value_single_source.rs` passes with
  `tvm.mirr` and the solver derivatives as its only exceptions; versions `tv.limited_horizon`
  3, `tv.compare` 4, `loans.instalment` 3, `loans.amortisation_schedule` 3, with one trailer
  each; `loans.number_of_instalments` stays 2 and its golden outputs are identical to the
  baseline digit for digit; the outcome of `loans.instalment` form (a) at a continuous rate of
  -65 after the change is recorded in `golden-impact.md` (the known gap of the plan);
  `schemas/index.json` matches AC17 with fifteen methods.

## Documentation
- [ ] T14 Methodology pages [Documentation impact; R6, R8, R12; D7, D8]. Role: `docs-writer`.
  Files: `docs/en/methods/tvm-npv.md`, `tvm-present-value.md`, `tvm-xnpv.md`, `tvm-irr.md`,
  `tvm-xirr.md`, `tvm-annuity.md`, `tvm-future-value.md`, `tv-limited-horizon.md`,
  `dcf-fcff.md`, `dcf-fcfe.md`, `ratios-debt-service.md`, `loans-instalment.md`,
  `loans-amortisation-schedule.md`, `loans-number-of-instalments.md`, `rates-convert.md`.
  Done when: each bumped method has its version line and migration note; every bound stated is
  the one recorded by T4 and T5, with the measured bound for fractional times, mid-period
  timing and continuous compounding on the pages of the plan (decision D8) and the accuracy of
  a discount factor worded as decision D7; the limit of rule 3 of plan section B is stated;
  no sentence on the text of outputs before Q5 (gate G2);
  "Long horizons" of `tvm-annuity.md` describes decisions D1 and D6; the
  examples are regenerated from the engine; `uv run just docs` passes.
- [ ] T15 [P] References and release notes [Interfaces; Documentation impact]. Role:
  `docs-writer`.
  Files: `docs/en/reference/errors.md` (prose; generated rows through `uv run just generate`),
  `i18n/codes.it.yaml`, `docs/en/reference/migration.md`, `docs/en/concepts/audit-trail.md`,
  `changes/217.numerical.md`, `changes/189.breaking.md`.
  Done when: `FM-E008` states its conditions and pointer; `out_of_range` is in the list of
  reason codes and `inputs_to_change_pointers` is described as present only with it;
  `scripts/docs_sync.py impact` and `coverage` pass.
- [ ] T16 Italian edition. Role: `translator`. After T14 and T15.
  Files: the pages of T14 and T15 under `docs/it/`, `changes/it/217.numerical.md`,
  `changes/it/189.breaking.md`.
  Done when: `uv run just i18n` reports no stale or missing translation; the terms follow
  `i18n/glossary.yaml`.
- [ ] T17 Regeneration check. Role: `core-engineer`.
  Files: `schemas/`, `docs/en/reference/methods.md`, `.claude/` if touched,
  `specs/method-evidence.yaml` if it names a version.
  Done when: `uv run just generate` leaves no difference;
  `scripts/schema_snapshots.py --check` and `--diff-against` the schemas of `main` report new
  versions and additive changes only.

## Verification
- [ ] T18 Full gate. Role: orchestrator.
  Done when: `uv run just check` passes; `golden_impact.py compare` is attached to the pull
  request with `golden-impact.md`; the pull request body states the tier, the version table and
  one `Numerical-change` trailer per bumped method for the squash commit.
- [ ] T19 [P] Review of the whole branch. Role: `code-reviewer`.
  Done when: every finding is fixed in the branch; the checklist of AC6 (a search for a present
  value computed outside `present_value.rs`) is recorded in the review.
- [ ] T20 [P] Numerical audit. Role: `numerical-auditor`.
  Done when: every new golden case and every existing case listed in "Golden impact" is
  recomputed independently at 50 digits; the bounds of R6, R8 and R12 are confirmed on a seeded
  sample; determinism is checked; every finding is fixed; all AC are ticked in `spec.md` by the
  orchestrator.
