# SPEC-0001 — Tasks

Status: active (SPEC-0001 approved on 2026-11-08). This list covers issue #110 (shared engine,
`dcf.fcff` version 3 with stages); the other issues of the spec (#38, #165, #166, #43, #44)
add their own sections.

Rules: test first; one task per commit; `[P]` tasks touch disjoint files and can run in
parallel; tick a task only when `just check` passes. Every task id is unique in this file
(`scripts/method_status.py` refuses a repeated id): on 2026-12-23 (issue #539) the tasks of
issue #197 were renamed from F1 to F10 to V1 to V10, and the second H5 to H10, with what is
ticked unchanged.

## Issue #110 — Parametric stages on the shared DCF engine

### Tests (write first, they must fail)
- [x] T1 [P] Independent reference `scripts/reference_dcf.py` (50 digits, local context) and
  `python/tests/test_reference_dcf.py` [R6 to R13, R21 to R23; AC4, AC5, AC7, AC12]
- [x] T2 [P] Golden cases `tests/golden/dcf.fcff/`: three-stage, two-stage from a base flow,
  mid-period terminal, bridge, Damodaran Illustration 15.3 (Amgen) at published and reference
  precision, errors [R6 to R15, R19 to R23; AC4, AC6, AC7, AC8, AC12]
- [x] T3 [P] Cross-check against numpy-financial in `python/tests/test_cross_check.py`
  (agreement of conventions only)

### Implementation
- [x] T4 Error variants `FM-E024`, `FM-E025` and pointer-carrying variants of `FM-E003` and
  `FM-E004`, with `docs/en/reference/errors.md` [R7, R8, R12, R13, R15, R27]
- [x] T5 `dcf/engine.rs`: stages and projection, rate schedule, terms check, timing and
  terminal discounting time, discount factors through `tvm`, `tv.gordon` hookup, period table
  and explain [R6 to R15, R19 to R22, R27 to R29]
- [x] T6 `dcf/fcff.rs`: version 3 input and output, value of operations, enterprise value and
  equity value with the net financial position and non-operating assets [R1, R22, R23, R25]
- [x] T7 Registry at version 3, contract cases, `uv run just generate` (schema `v3.json`,
  index, methods reference)
- [x] T8 Version 2 golden cases re-expressed in version 3 with identical expected values,
  version 2 files retired; analysis golden cases with `dcf.fcff` inner inputs re-expressed;
  commit with `Numerical-change: dcf.fcff v2 -> v3` [R30; AC15]. Analysis cases approved by
  the maintainer on 2026-11-08 and recorded in spec.md

### Adapters and docs
- [x] T9 [P] Python helper `python/fairmark/dcf.py` for version 3
- [x] T10 [P] Methodology page `docs/en/methods/dcf-fcff.md`, examples in guides, concepts and
  analysis pages, README quickstart
- [x] T11 [P] Release notes `changes/110.breaking.md`, `changes/110.feature.md`
- [x] T12 Italian edition (`docs/it/`, `README.it.md`), stamped with `scripts/i18n.py`;
  roadmap #110 done; `uv run just check`

### Verification
- [x] T14 Findings of the code review and the numerical audit applied: present values by
  division at long horizons (golden cases X12, X13), mid-period Gordon warning, R26 warning,
  schema bounds of `terminal`, explain substitutions, docs; open question on R11 in plan.md
- [x] T13 `numerical-auditor` review, `code-reviewer` review, acceptance criteria of #110
  ticked in spec.md (maintainer). Superseded on 2026-12-23 (issue #539): the reviews per issue
  are replaced by one promotion audit and one promotion review of the three methods, T26 and
  T27, which cover the acceptance criteria of #110

## Issue #38: free cash flow build-up (`dcf.free_cash_flows`)

### Tests (write first, they must fail)
- [x] F1 Reference functions `scripts/reference_free_cash_flows.py` (50 digits, local
  context): taxes on EBIT in both forms, negative EBIT under `credit` and `zero`, FCFF, FCFE
  [R2, R3, R4]
- [x] F2 [P] Golden cases `tests/golden/dcf.free_cash_flows/`: Damodaran Illustration 15.7
  (Boeing) with the recorded discrepancy, multi-period FCFF and FCFE in both tax forms,
  negative EBIT under each treatment, adjustments, errors [AC1, AC3]
- [x] F3 [P] Contract cases `tests/contracts/dcf.free_cash_flows.yaml` [R28]

### Implementation
- [x] F4 `src/dcf/free_cash_flows.rs`: input and output types, tax-form validation, build-up
  with explain and conventions, unit type `FreeCashFlows`; `build_up` with a `Location` for
  reuse by the shared engine; unit tests for AC2, AC14 (JSON pointers in the validation errors
  of the build-up, conventions) and every error [R2 to R5, R27 for validation errors, R28,
  R29]. Deserialisation errors (an unknown or missing field) come from the shared serde path
  of the registry and carry no JSON pointer: follow-up issue for `serde_path_to_error`
- [x] F5 Registry line `dcf::FreeCashFlows`, `uv run just generate` [R1]

### Adapters and docs
- [x] F6 [P] Python helper `fm.dcf.free_cash_flows`; seeded comparison with the reference and
  the AC2 property [AC1, AC2]
- [x] F7 [P] Methodology page `dcf-free-cash-flows.md`, nav, index (preview); Italian edition;
  release note `changes/38.feature.md`
- [x] F8 Roadmap: issue #38 done

- [x] F10 Amendment 14 (maintainer, 2026-11-08): no interest tax shield in a period where the
  `zero` treatment applies; reference, golden cases (net-income route, positive EBIT below the
  interest), unit and property tests, conventions, docs in English and Italian; R29
  interpretation of the presence-based tax form recorded in the spec [R3, R4, R29]
- [x] F11 R7 extension point of #110: `lines` on `given` stages of the shared engine,
  `notional_tax_rate` and `negative_ebit` on `dcf.fcff` (additive to version 3), golden and
  error cases from the composed references, unit test, Python `given_lines`, `dcf-fcff`
  pages in English and Italian [R7, AC6]
- [x] F12 Decision 22 (maintainer, 2026-11-08, issue #198): under `zero` the interest tax
  shield is t × min(interest, max(EBIT, 0)); `dcf.free_cash_flows` version 2 with its schema
  snapshot; reference (build-up and net-income route), new golden cases under both treatments
  (EBIT negative, below, equal to and above the interest, EBIT zero, interest zero), the one
  approved golden case updated, unit and property tests, explain step "Interest tax shield"
  and output `interest_tax_shield`, conventions, docs in English and Italian, release note
  `changes/198.numerical.md` [R3, AC1, AC3]

### Verification
- [ ] F9 `uv run just check` green (done); `numerical-auditor` and `code-reviewer` reviews
  (pending, to be run by the orchestrating session); AC1, AC2 and AC3 ticked in spec.md (by
  the maintainer: spec.md is not changed on this branch)

## Issue #43 — Terminal value technique and discounting time in the DCF

Plan: `plan.md`, section "Issue #43". The terminal discounting time of Decision 6 and
`tv.gordon` are already in version 3 (#110); this issue adds the other techniques as optional
properties of the `terminal` object (additive to version 3).

### Tests (write first, they must fail)
- [x] T15 [P] Reference `scripts/reference_dcf.py` extended with every technique wired in the
  DCF, restated from SPEC-0006 R2 to R5 and R7 (the limited horizon by explicit summation, not
  by the annuity closed form) [R19, R21, R22; AC11, AC12]
- [x] T16 [P] Golden cases `tests/golden/dcf.fcff/terminal-*.yaml` (one per technique, each
  timing and discounting time) and `error-terminal-*.yaml` (`FM-E019` for P/E, P/BV and an
  equity liquidation with FCFF; two techniques; growth not below the rate) [R19, R21; AC11,
  AC12]
- [x] T17 [P] Python: engine against the reference for every technique and timing; property
  AC11, the terminal value inside the DCF equals the `tv.*` method run alone on the same terms,
  and its present value equals that value discounted at the terminal discounting time
  [R19, R22; AC11]

### Implementation
- [x] T18 `dcf/terminal.rs`: terms of `tv.h_model`, `tv.value_driver`, `tv.exit_multiple`,
  `tv.limited_horizon`, `tv.liquidation`; exactly one technique; basis check (`FM-E019`);
  first terminal flow (R20); typed calls; technique id and version; discounting warnings of
  Decision 6; errors with JSON pointers; unit tests [R19 to R22, R27 to R29; AC11, AC12, AC14]
- [x] T19 `uv run just generate`: schema `dcf.fcff/v3.json` changed additively only
  (`scripts/schema_snapshots.py`), methods reference

### Adapters and docs
- [x] T20 [P] Python helpers `h_model`, `value_driver`, `exit_multiple`, `limited_horizon`,
  `liquidation` in `python/fairmark/dcf.py`
- [x] T21 [P] Methodology page `docs/en/methods/dcf-fcff.md` (terminal techniques, warnings,
  errors), `docs/en/reference/errors.md` (`FM-E019` widened), release note
  `changes/43.feature.md`
- [x] T22 Italian edition; roadmap #43 done; `uv run just check`
- [x] T24 Review findings: `tv.normalised_income` at the terminal rate (R19, Decision 13),
  golden case and AC11 property; term checks reported by the `tv.*` methods with their field
  (`tv::FieldError`) instead of repeated in the DCF; documentation nits; tolerances of the new
  golden cases at 1e-20
- [x] T25 Decisions 15 to 17: normalised base flow at N for `tv.h_model`, half-period shift at
  the terminal rate, warning for `tv.limited_horizon` at N − 0.5; reference, tests and
  documentation; no expected value of any golden case changes (every case at N − 0.5 uses one
  rate)

### Verification
- [x] T23 `numerical-auditor` review, `code-reviewer` review, open questions of plan.md
  (issue #43) answered, acceptance criteria AC11 and AC12 ticked in spec.md (maintainer).
  Superseded on 2026-12-23 (issue #539) by T26 and T27, which cover AC11 and AC12

## Issue #166 — Nominal and real terms: basis check and rate conversion

Plan: `plan.md`, section "Issue #166". Additive to `dcf.fcff` version 3.

### Tests (write first, they must fail)
- [x] N1 [P] Reference `scripts/reference_dcf.py` extended with the rate conversion (R16), the
  perpetual growth in the other terms (R17) and the inflated-flows restatement for AC9
  [R16, R17; AC9]
- [x] N2 [P] Golden cases `tests/golden/dcf.fcff/terms-*.yaml` and `error-terms-*.yaml`: real
  flows with a nominal rate, nominal flows with a real rate, inflation per period, equal terms
  with inflation, a converted rate equal to the rate given directly, errors [R13, R15 to R18;
  AC6, AC8, AC9]
- [x] N3 [P] Python: grid against the reference with conversion, AC9 exact equality and the
  inflated-flows equivalence [AC9]

### Implementation
- [x] N4 `dcf/engine.rs`: inflation forms, conversion through `rates::real_nominal`,
  `rate_used`, `inflation` per period, `terms` output, R17 restatement and warning, `FM-E024`
  message with both fixes; `dcf/fcff.rs`: the three optional fields; unit tests
  [R13 to R18, R27, R28; AC8, AC10, AC14]
- [x] N5 `uv run just generate`: `dcf.fcff/v3.json` changed additively only
  (`scripts/schema_snapshots.py --diff-against` the schemas of main), methods reference

### Adapters and docs
- [x] N6 [P] Python helper: `inflation`, `inflation_per_period`, `terminal_inflation` on
  `fm.dcf.fcff`
- [x] N7 [P] Methodology page `docs/en/methods/dcf-fcff.md` (terms and inflation),
  `docs/en/reference/errors.md` (`FM-E024` fixes), release note `changes/166.feature.md`
- [x] N8 Italian edition; roadmap #166 done; `uv run just check`

### Verification
- [x] N9 `numerical-auditor` (numerically sound) and `code-reviewer` (approve) reviews, their
  findings applied; open questions of plan.md (issue #166) resolved by Decisions 18 to 20;
  AC8 and AC9 ticked in spec.md (maintainer, 2026-11-08)

## Issue #44 — From value of operations to equity value

Plan: `plan.md`, section "Issue #44". Additive to `dcf.fcff` version 3; edits in
`src/dcf/fcff.rs` only on the engine side.

### Tests (write first, they must fail)
- [x] B1 [P] Reference `scripts/reference_dcf.py`: debt-like items and non-controlling
  interests subtracted from enterprise value [R23, R25; AC13]
- [x] B2 [P] Golden cases (new files): a bridge with every kind of line, a negative equity
  value, Damodaran Illustration 16.6 (Segovia, consolidated approach), error cases
  [R23, R25, R26, R27; AC13]
- [x] B3 [P] Python: engine against the reference on random bridges; property EV − NFP −
  Σ debt-like items − Σ non-controlling interests = equity value [R23, R25; AC13]

### Implementation
- [x] B4 `dcf/fcff.rs`: `BridgeClaim`, `debt_like_items`, `non_controlling_interests`, checks
  with JSON pointers, explain steps and conventions, bridge output; unit tests; contract
  cases [R23, R25 to R28; AC13, AC14]
- [x] B5 `uv run just generate`: schema `dcf.fcff/v3.json` changed additively only
  (`scripts/schema_snapshots.py --diff-against` the schemas of main), methods reference

### Adapters and docs
- [x] B6 [P] Python helper `fcff(debt_like_items=..., non_controlling_interests=...)`
- [x] B7 [P] Methodology page `docs/en/methods/dcf-fcff.md`, release note
  `changes/44.feature.md`; Italian edition (glossary: "partecipazioni di minoranza")
- [x] B8 Roadmap #44 done; `uv run just check`

- [x] B10 Decision 21: `MeasurementBasis` enumeration and `basis_note` for debt-like items and
  non-controlling interests, test first (unit, golden, contract and Python tests; error case
  for `other` without a note), helper `bridge_claim`, docs and glossary; measurement basis of
  non-operating assets pending (schema v3 constraint) [R25, R27, R28; AC13]

### Verification
- [x] B9 `numerical-auditor` review, `code-reviewer` review, AC13 (enterprise part) ticked in
  spec.md (maintainer)

## Issue #165 — Equity DCF on the shared engine (`dcf.fcfe`)

Plan: `plan.md`, section "Issue #165". New method `dcf.fcfe` version 1 (preview); `dcf.fcff`
version 3 unchanged.

### Tests (write first, they must fail)
- [x] E1 [P] Reference `scripts/reference_dcf.py`: `dcf_fcfe` [R22, R24, R25; AC13]
- [x] E2 [P] Golden cases `tests/golden/dcf.fcfe/` from the reference, and error cases
  (`FM-E019` for a net financial position and for enterprise-basis terminal techniques, rate
  forms, lines) [R19, R24, R25, R27; AC11, AC13]
- [x] E3 [P] Python: golden values equal the reference, engine against the reference, the
  consistency property with `dcf.fcff` without debt [R24; AC13]
- [x] E4 [P] Contract cases `tests/contracts/dcf.fcfe.yaml` [R28]

### Implementation
- [x] E5 `dcf/bridge.rs`: bridge types and checks moved from `fcff.rs`, `dcf.fcff` results
  and schema identical [R25, R26]
- [x] E6 `dcf/fcfe.rs`: input, output, equity bridge, `FM-E019` for a net financial position,
  conventions; engine build-up text on the equity basis; unit tests; registry line,
  `uv run just generate` [R1, R3, R7, R19, R22, R24 to R29; AC13, AC14]

### Adapters and docs
- [x] E7 [P] Python helper `fm.dcf.fcfe`
- [x] E8 [P] Methodology page `docs/en/methods/dcf-fcfe.md`, nav, index, errors reference,
  release note `changes/165.feature.md`, method evidence, Italian method title
- [x] E9 Italian edition; `uv run just check`; roadmap #165 done after Decision 23 (value
  driver on the equity basis) was recorded

### Verification
- [x] E10 Damodaran FCFE illustration re-derived as a golden case (pending the source text,
  plan.md open questions). Closed on 2026-12-23 (issue #539) as not needed for the evidence:
  `dcf.fcfe` is verified against the independent 50-digit reference (`scripts/reference_dcf.py`,
  `dcf_fcfe`) in every golden case of `tests/golden/dcf.fcfe/`, and its FCFE build-up against
  the net-income route of the CFA Institute curriculum and of Damodaran, *Investment
  Valuation*, chapter 14 (golden cases of `tests/golden/dcf.free_cash_flows/`); constitution VI
  is met. A published FCFE illustration can be added later as a further golden case
- [x] E12 Findings of the code review and the numerical audit applied: shared input
  declaration (`dcf_input!`), terminal value weight and output fields, Python payload builder,
  equity-basis AC11 test, pointers and documentation nits; `dcf.fcff` v3 changed in
  descriptions only, its output byte-identical [R19, R21, R27, R29; AC11]
- [x] E13 Decision 23 (maintainer, 2026-11-08): `tv.value_driver` refused on the equity basis
  with `FM-E019`, R19 and AC11 amended; code comments, schema description and documentation
  cite the decision; `bridge.pv_explicit_and_terminal` confirmed [R19; AC11]
- [x] E11 `numerical-auditor` review, `code-reviewer` review, open questions of plan.md
  (issue #165) answered, the FCFE part of AC13 ticked in spec.md (maintainer). Superseded on
  2026-12-23 (issue #539) by T26 and T27; AC13 records the FCFE part as met

## Issue #197 — DCF from a vector of cash flows, with documented defaults

Decision 24 (maintainer, 2026-11-08). Additive to `dcf.fcff` version 3 and `dcf.fcfe`
version 1: required fields become optional; every earlier input gives a byte-identical result.

### Tests (write first, they must fail)
- [x] V1 [P] Reference `scripts/reference_dcf.py`: `with_defaults`, terminal options `given`
  and `none` [R6, R14, R19, R21, R31]
- [x] V2 [P] Golden cases from the reference: minimal input (FCFF and FCFE), its explicit
  equivalent, each default overridden, terminal value given (end of period, N − 0.5 with rates
  per period, negative, equity basis); `tvm.npv` cross-check; error cases; the approved
  replacement of `error-timing-missing.yaml`; `error-explicit-null-timing.yaml` [R6, R12,
  R15, R19, R21; AC16]
- [x] V3 [P] `crates/fairmark-core/tests/dcf_defaults.rs`: `meta.defaults_applied`, conventions,
  warning, hash of the explicit equivalent, explicit fields prevail, `FM-E024` message, schema;
  `python/tests/test_dcf_defaults.py`; the typed call, explicit `null`, the messages of the
  review [R31; AC14, AC16]

### Implementation
- [x] V4 `Method::apply_defaults` and `Method::compute_with_defaults`; `meta.defaults_applied`,
  omitted when empty; `meta.input_hash` on the input with its defaults [R31]
- [x] V5 `dcf_input!` and engine: optional fields with the schema of v3 kept (additive),
  `apply_defaults` once in the engine, terminal options `given` and `none`, the terminal rate
  only when used [R6, R12, R14, R19, R21, R29]

### Adapters and docs
- [x] V6 [P] Python `fm.dcf.fcff(flows=..., wacc=...)`, `fcfe(flows=...)`, `given_terminal`,
  `no_terminal`
- [x] V7 [P] Methodology pages ("Minimal input"), audit trail, determinism, errors reference,
  Italian edition, release note, roadmap #197 done

### Verification
- [x] V8 Every golden input of main gives a byte-identical result except the approved case;
  schema snapshots additive against main
- [x] V9 `code-reviewer` review (no blocking items) and `numerical-auditor` audit
  (numerically sound), 2026-11-08; their fixes applied
- [x] V10 Follow-up issue: refuse an explicit `null` for the other optional fields of the DCF
  inputs (listed in the pull request). Superseded by SPEC-0014 R1 and R2 (2026-11-28): an
  explicit `null` reads as absent in every field of every method, so no field refuses it and no
  follow-up is needed (closed on 2026-12-23, issue #539)

## Issue #261 — Net financial position default reported, with a warning

Decision 25 (maintainer, 2026-11-09). Additive to `dcf.fcff` version 3: no number changes;
`meta.defaults_applied` and `explain.conventions` report the default of zero and a warning.

### Tests (write first, they must fail)
- [x] G1 [P] Unit tests in `fcff.rs` and `crates/fairmark-core/tests/dcf_defaults.rs`: the
  default entry and its convention, the warning, a given zero without either, the hash
  unchanged; `python/tests/test_dcf_defaults.py` [R23, R31]
- [x] G2 [P] Golden cases with `expect_meta`: no net financial position (default and value
  equal to the existing case), a net financial position of zero given (no default) [R23]

### Implementation
- [x] G3 `Fcff::apply_defaults` lists the default without rewriting the input; the bridge
  writes the warning instead of "net financial position: none given"; field description [R23]

### Adapters and docs
- [x] G4 [P] Methodology page `dcf-fcff` (English and Italian), Python helper docstring,
  release note `changes/261.fix.md`, roadmap #261 done

### Verification
- [x] G5 Every golden case unchanged; schema snapshots additive against main

## Issue #216 — Warning when the interest tax shield is limited

Status: Approved on 2026-12-23 with the amendment (R32 to R36; R36 by the maintainer's decision
of 2026-12-23, Decision 26: rates per period). Tier:
substantial (the envelope gains a warning code; no number, schema of a method or version
changes); one `code-reviewer` pass. Test first across tasks: H1 to H3 fail by design until H5;
ticked when their own done condition holds and `just lint` and `just check-generated` pass.

### Tests (write first, they must fail)
- [x] H1 [P] Golden cases `dcf.free_cash_flows/warning-shield-limited-zero.yaml` and
  `dcf.fcfe/warning-shield-limited-zero.yaml`, with their source lines (`test-engineer`)
  [R32, R34; AC17, AC18]
- [x] H2 [P] Unit tests: no warning in the cases of AC19; conventions of AC21; the analysis
  case of AC22 [R32, R33]
- [x] H3 [P] Verification: comparison of every golden case of `dcf.free_cash_flows`,
  `dcf.fcfe`, `dcf.fcff` and `analysis.*` with a CLI built from `main` (`value`,
  `meta.input_hash`, the envelope but warnings and conventions), result recorded in the pull
  request [AC20]

### Implementation
- [x] H4 `FM-W020` declared in `diagnostics.rs` and `codes.rs`; `uv run just generate`
  (`schemas/codes/v2.json`, catalogue table of `warnings.md`) [R35; AC23]
- [x] H5 `build_up` emits `FM-W020` per period and drops the two per-period conventions; the
  `dcf.fcfe` engine carries the warnings of each stage once [R32, R33, R34]
- [x] H10 Tests first, then `build_up` takes the field of the rates per period from the engine:
  with `cost_of_equity_per_period` one convention per limited period instead of `FM-W020`;
  message and fix of `FM-W020` name the rates per period; methodology pages [R36; AC25]

### Adapters and docs
- [x] H6 [P] `docs/en/methods/dcf-fcfe.md` (new section), `dcf-free-cash-flows.md`,
  `dcf-fcff.md`, `docs/en/reference/warnings.md` pointer row (`docs-writer`) [AC24]
- [x] H7 [P] Release note `changes/216.improvement.md` and `changes/it/216.improvement.md`;
  roadmap task #216 gains `spec: "0001"` (proposed with `/roadmap-update`)
- [x] H8 `/translate` for the Italian edition; `uv run just docs`

### Verification
- [x] H9 `uv run just check`; every golden case unchanged; `code-reviewer` pass; every AC of
  the amendment ticked

## Issue #539 — Ready for promotion: findings of the promotion review and audit

Status: Approved on 2026-12-23 with the amendment (R37 to R54, Decisions 27 to 32). Tier:
numerical change (`dcf.fcff` 6, `dcf.fcfe` 4, `dcf.free_cash_flows` 4); `code-reviewer` and
`numerical-auditor` before merge. Test first across tasks: J1 and J2 fail by design until J3 to
J8; ticked when their own done condition holds and `just lint` and `just check-generated` pass.

### Tests (write first, they must fail)
- [x] J1 Approved golden changes of Decisions 27 and 30 and of R46, made by the orchestrator in
  commit a4d29d7 [AC26, AC30, AC35]
- [x] J2 `crates/fairmark-core/tests/dcf_promotion.rs`: one test per acceptance criterion and per
  defect (AC27 to AC41); `free_cash_flows.rs` unit tests of R37 [R37 to R52]

### Implementation
- [x] J3 Decision 27 in `free_cash_flows.rs`; R44 overflow at `/periods`; R45 hint; R46 entries
  of the build-up [R37, R44, R45, R46]
- [x] J4 `FM-W021` declared and emitted (Decision 28); `FM-W007` widened (Decision 29);
  catalogue and `schemas/codes/v2.json` [R38, R39]
- [x] J5 Engine: one resolver for the rate and the inflation lists (`engine.rs`), `FM-E027`
  for no rate (Decision 30), the terminal rate only when used (R42), stages kept with a
  misplaced base flow (R43), implied growth of the last given period (R40), nits of the review
  [R40 to R43]
- [x] J6 Terminal: enumerations and discriminant (R48), diagnostics of the technique carried
  (R51), `null` fields with their entries (R46), no hidden default of the H-model base flow
  [R42, R46, R48, R51]
- [x] J7 One equity bridge in `bridge.rs` for both bases, with the net financial position of
  `dcf.fcfe` in the one-pass validation and the defaults of the bridge lists (R43, R47); rate
  field of the acquisition (R49); solver enumeration (R48) [R43, R47, R48, R49]
- [x] J8 Versions `dcf.fcff` 6, `dcf.fcfe` 4, `dcf.free_cash_flows` 4; schema descriptions
  without versions and without the default of the projection (R50); `uv run just generate`
  [R50, R52; AC39, AC42]

### Adapters and docs
- [x] J9 Python: one definition of `Number`, `Metric` and `Basis`; `dcf.py` docstring names
  `diagnostics.warnings`; Python tests follow R42 and R48 [AC31, AC37]
- [x] J10 Methodology pages `dcf-fcff.md`, `dcf-fcfe.md`, `dcf-free-cash-flows.md` (AC13
  example true to the last digit, warnings in `diagnostics.warnings`, the implied growth, the
  refused financing lines), `errors.md`, `warnings.md`, `migration.md`; release note
  `changes/539.numerical.md` and its Italian translation; `/translate` for the Italian edition
  [AC33, AC41, AC42]
- [x] J11 `specs/method-evidence.yaml`: entry `"0001"` with the three methods, T26 and T27
  [AC45]

### Maintainer decisions of 2026-12-23 (Decisions 31 and 32)
- [x] J13 Tests first: `dcf_promotion.rs` tests of R53 and R54, the description check of AC39
  extended to the net financial position [AC46 to AC49]
- [x] J14 `other_adjustments` and the `other_items` of the net financial position as reported
  defaults `[]` in `dcf.free_cash_flows`, `dcf.fcff`, `dcf.fcfe` (lines) and
  `statements.reorganise`; `uv run just generate` [R53, R54]
- [x] J15 The declared deviation from ADR 0014 G3 test 4 and the limit of the interest tax
  shield (article 96 TUIR, tax loss carry-forwards) in this spec, the methodology pages and the
  Italian edition [Decisions 31, 32]

### Verification
- [x] J12 Every golden case and the seeded random comparisons with the references pass;
  `uv run just check` [AC43, AC44]
- [x] T26 Promotion audit by `numerical-auditor` of `dcf.fcff` 6, `dcf.fcfe` 4 and
  `dcf.free_cash_flows` 4: every golden case against the independent references, a seeded
  random sample, the conventions and determinism; its findings fixed in the same pull request.
  Done by `numerical-auditor` on 2026-12-24 at cc886e4: 163 golden cases and 3150 seeded
  requests passed, every difference from `main` explained; its two findings (the `added_in` of
  `FM-W021`, one wording of its message) fixed in the same pull request
- [x] T27 Promotion review by `code-reviewer` of the whole branch of issue #539 against
  AGENTS.md and the constitution; its findings fixed in the same pull request. Done by
  `code-reviewer` on 2026-12-24 at cc886e4: no blocking defect; every should-fix and nit fixed
  in the same pull request

### Promotion (issue #548)
- [x] T28 Promotion of `dcf.fcff`, `dcf.fcfe` and `dcf.free_cash_flows` to available (ADR 0012),
  maintainer decision of 2026-12-24 on the evidence of T26 and T27: one line each in `AVAILABLE`
  of `crates/fairmark-core/src/registry.rs`, pull request #549

### The exact net financial position and the totals rule (amendment of 2026-12-25, issue #552)
Done in pull request #555 with SPEC-0007, amendment of 2026-12-24; tier: numerical change.
- [x] T29 Unit test of the exact sum on amounts with more than 28 significant digits, expected
  value from Python `decimal` at 60 digits; it gives the version 6 value on `main` [AC50]
- [x] T30 `dcf.fcff` version 7, `uv run just generate`, migration guide, methodology pages and
  release note in English and Italian [R55]
- [x] T31 Tests first of the totals rule: reproducers A and B of the audit, the equity value of
  `dcf.fcfe` and the FCFF of a period, expected values from Python `decimal` at 60 digits; the
  convention of the totals asserted in the test of AC50 [AC50, AC51, AC52]
- [x] T32 The exact sum of the exact fraction (`wide::Exact::sum`, `num::total`) and the shared
  operand of a formula (`num::operand`); every total of R56 computed with it in the engine, the
  bridge, `dcf.fcff`, `dcf.fcfe` and the build-up; the conventions; `dcf.fcfe` and
  `dcf.free_cash_flows` version 5, `uv run just generate` [R56, Decisions 34, 35]
- [x] T33 The "Totals" bullet of `docs/en/concepts/determinism.md`, the migration guide, the
  methodology pages and the release note in English and Italian [R56]

## Amendment of 2026-12-26 (issue #561)
- [x] T34 Tests first: AC53 in `crates/fairmark-core/tests/exact_values.rs`, failing on the
  versions before [AC53]
- [x] T35 `num::linear_step`, `num::grown`, the exact implied growth, the flow at t = 0 of an
  acquisition with `num::total`, the conventions; `dcf.fcff` 9, `dcf.fcfe` 7;
  `uv run just generate` [R57]
- [x] T36 Methodology pages, migration guide and release notes in English and Italian [R57]
