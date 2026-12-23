# SPEC-0008 — Tasks

Status: active (SPEC-0008 approved on 2026-11-07).

Rules: test first; one task per commit; `[P]` tasks touch disjoint files and can run in
parallel; tick a task only when `just check` passes.

## Decision and tooling
- [x] T1 ADR 0010: composition through the registry on JSON values, analysis theme only, one
  level deep (`architect`; maintainer accepts) [R1, R2]
- [x] T2 Golden runner: accept JSON Pointer keys in `expect`, existing cases unchanged
  (Rust and Python runners) [AC6, AC9, AC10]

## Tests (write first, they must fail)
- [x] T3 [P] Reference functions in `scripts/reference_values.py` and
  `scripts/cross_check_analysis.py` (scipy, numpy-financial) [AC1, AC2, AC6, AC9, AC10]
- [x] T4 [P] Golden cases `tests/golden/analysis.goal_seek/` [R10, R13; AC1, AC2, AC5]
- [x] T5 [P] Golden cases `tests/golden/analysis.sensitivity/`, including the hand-built
  spreadsheet reference [R15, R16, R17; AC6, AC7]
- [x] T6 [P] Golden cases `tests/golden/analysis.scenarios/` [R18, R19; AC9]
- [x] T7 [P] Golden cases `tests/golden/analysis.tornado/` [R20; AC10]
- [x] T8 [P] Contract cases `tests/contracts/analysis.*.yaml` [R2, R5, R8, R9, R14, R21;
  AC12, AC13, AC16, AC18, AC19]
- [x] T9 [P] Budget test `crates/fairmark-core/tests/analysis_budget.rs` [R22; AC17]

## Implementation
- [x] T10 Error variants `FM-E013` to `FM-E017` with code tests and
  `docs/en/reference/errors.md` [R11, R12, R3, R5, R2, R23; AC21]
- [x] T11 `registry::evaluate` internal entry point; test that it equals `run` on every
  existing golden case [R1, R6]
- [x] T12 `analysis/pointer.rs` with its unit tests first [R3, R4; AC11, AC15]
- [x] T13 `solver.rs` Brent's method with its unit tests first [R10, R11, R12; AC3, AC4]
- [x] T14 `analysis/mod.rs`: `BaseInput` (canonical serialisation, object schema),
  `InnerMethod`, nested check, evaluation cap, base evaluation [R1, R2, R5, R7, R8, R9]
- [x] T15 `analysis.goal_seek` with explain and conventions [R10 to R14]
- [x] T16 `analysis.sensitivity` [R15, R16, R17]
- [x] T17 `analysis.scenarios` [R18, R19]
- [x] T18 `analysis.tornado` [R20, R21]
- [x] T19 Registry entries, `uv run just generate` (schemas v1, index, methods reference) [R8]
- [x] T20 Property tests: cell equals direct run; byte-identical reruns; key order and number
  spelling do not change hash or value [AC8, AC14, AC15]

## Adapters and docs
- [x] T21 [P] Python helpers `python/fairmark/analysis.py` with docstrings
- [ ] T22 [P] Methodology pages for the four methods and `docs/en/concepts/analysis.md`, nav
  entries, index rows
- [x] T23 [P] Release note fragment in `changes/`
- [ ] T24 `uv run just docs`, docs coverage green, `/translate` for the Italian edition

## Verification
- [x] T25 `numerical-auditor` review (Brent path, golden sources) and `code-reviewer` review
  done, every blocking and should-fix finding resolved, all AC ticked in spec.md; recorded on
  pull request #129 (https://github.com/salvo8519/fairmark/pull/129#issuecomment-6714463167);
  ticked by maintainer decision of 2026-11-08

## Amendment A: where the errors and warnings of the evaluated method point (issue #200)

Status: Approved on 2026-12-23 with Amendment A. Tier: substantial (contracts: error
reports, output schemas, two method versions); one `code-reviewer` pass, no
`numerical-auditor` (no value changes; AC32 checks it). Test first across tasks: the tests of
A1 to A3 fail by design until A6 to A9; ticked when their own done condition holds and
`just lint` and `just check-generated` pass (maintainer decision of 2026-12-16).

### Tests (write first, they must fail)
- [x] A1 [P] Golden cases `analysis.goal_seek/error-bracket-end-refused.yaml`,
  `analysis.tornado/error-variable-high-refused.yaml`,
  `analysis.sensitivity/cell-error-pointers.yaml`,
  `analysis.scenarios/scenario-error-pointers.yaml`,
  `analysis.goal_seek/solved-warning-at-variable.yaml`, each with its source line (the rules of
  R24 to R28 and the direct run of the inner method) (`test-engineer`) [AC22 to AC25, AC30]
- [x] A2 [P] Unit tests for AC26, AC27, AC28 in `analysis/sensitivity.rs`, `analysis/mod.rs`
  [R9, R24, R26]
- [x] A3 [P] Property tests `crates/fairmark-core/tests/analysis_pointers.rs` [AC29, AC31]

### Implementation
- [x] A4 `Written` (pairs, `locate`, `clause`) with its unit tests first, in
  `analysis/mod.rs` [R24, R26]
- [x] A5 `FairmarkError::scoped`, the merge of identical entries in `canonical`, and
  `map_pointers` driven by `Written`; `under("/base_input")` replaced, not kept beside [R25,
  R26]
- [x] A6 `Inner::evaluate`, `evaluate_reported`, `check_input` take `&Written`; `with_values`
  returns it; goal seek builds its pairs per point [R14, R24]
- [x] A7 Sensitivity, scenarios and tornado pass their pairs; `CompactErrorReport` gains
  `pointer`, `pointers`, `reason` with doc comments [R16, R19, R21, R27]
- [x] A8 `Warning::nested`, `NotComputed::nested`, `Check::nested` take the locating function;
  goal seek solved warnings at `/bracket`; clause on warnings and on the FM-W001 fix of #516
  [R28]
- [x] A9 `analysis.goal_seek` and `analysis.tornado` version 4; `uv run just generate`
  (snapshots, histories, tool examples); `schema_snapshots.py` classifies the sensitivity and
  scenarios output change as additive [R29; AC32]
- [x] A9b Clarification of 2026-12-23: `analysis.sensitivity` and `analysis.scenarios` version
  4 as well, their v3 snapshots restored as on `main` [R29; AC32]

### Adapters and docs
- [x] A10 [P] `docs/en/reference/errors.md`, `warnings.md`, `migration.md`, the four methodology
  pages, ADR 0014 G5 line (after the maintainer's decision A7), SPEC-0012 R14 line
  (`docs-writer`) [R30; AC33]
- [x] A11 [P] Release note `changes/200.improvement.md` and `changes/it/200.improvement.md`;
  roadmap task #200 gains `spec: "0008"` (proposed with `/roadmap-update`)
- [x] A12 `/translate` for the Italian edition; `uv run just docs`

- [ ] A14 `fairmark verify` explains a mismatch (clarification of 2026-12-23): CLI tests first,
  then the report and `docs/en/guides/cli.md` with its Italian edition [R31; AC34]

### Verification
- [ ] A13 `uv run just check`; every existing analysis golden case unchanged; `code-reviewer`
  pass; every AC of Amendment A ticked
