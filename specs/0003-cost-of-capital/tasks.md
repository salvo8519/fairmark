# SPEC-0003 — Tasks

- [x] T1 Golden cases in closed form and the peer-beta reference `scripts/reference_coc.py` (AC1, AC3, AC4)
- [x] T2 `coc.rs`: beta formulas, cost of equity, peers, cost of debt, WACC (R1 to R7)
- [x] T3 Property and unit tests: round trip, equivalent weights, even peer count, invalid inputs (AC2, AC4)
- [x] T4 Registry, schemas, extreme-input and conventions tests; Python helpers `fairmark.coc`
- [x] T5 Methodology pages (docs-writer) and Italian edition (translator)
- [x] T6 Independent numerical audit (`numerical-auditor`) and code review (`code-reviewer`),
      findings fixed: published Damodaran examples, error cases for every R6 input, grid
      property test, explain with substituted values, WACC equity-weight guard,
      order-independent peer mean, renamed fields

## Amendment of 2026-12-24 (issue #553)
- [x] T7 Tests first: AC5 and AC6 (unit tests, seeded comparison), failing on version 2
- [x] T8 `coc.wacc` version 3: R8, R9; schemas, migration and release notes

## Amendment of 2026-12-26 (issue #561)
- [x] T9 Tests first: AC7 in `crates/fairmark-core/tests/exact_values.rs` [AC7]
- [x] T10 The exact betas, median and cost of equity (`num::total`, `num::once`), the
  conventions; versions 3; `uv run just generate` [R10]
- [x] T11 Methodology pages, migration guide and release notes in English and Italian [R10]

## Amendment of 2026-12-29 (issue #577)
Approved by the maintainer on 2026-12-29. One commit per task; tests first across tasks, so
T12 to T14 are ticked when their own done condition holds and `just lint` and
`just check-generated` pass; the full `just check` is the condition of T19.

- [x] T11a ADR 0014 amended with required declarations (maintainer decision of 2026-12-29,
  below G2; G1 and G2 reworded; status line). Done when the ADR text matches decision Q1 of
  the spec and `uv run just docs` builds [Q1]
- [x] T12 Orchestrator only, never a subagent: add with git exactly the fields of the 20 rows
  of "Golden cases on main" to the inputs of those files (authorised by the maintainer on
  2026-12-29), expected values, descriptions and names unchanged; authorisation (files, date)
  in the commit message. If the source of `damodaran-tata-motors.yaml` states net debt, stop
  and report to the maintainer. Done when `git diff` touches only the listed input keys of the
  20 files [R11, R15]
- [x] T13 (test-engineer) Tests first: the four golden cases of AC17, the declaration cases of
  AC10 to AC13b and AC24 for each method, the error cases of AC18; `scripts/reference_coc.py`
  extended with `aggregate_then_unlever` (Python `fractions`, from R17 only) and its test
  confirming cases A, B and D of AC17. Done when the reference script reproduces every computed
  AC17 value and the new golden cases fail on version 3 for the expected reason [AC10 to AC13b,
  AC17, AC18, AC24]
- [x] T14 (test-engineer) Unit and property tests: AC8, AC9 (24 combinations on every golden
  input), AC14 to AC16, AC19, AC21 catalogue expectations, AC23. Done when they compile and fail
  only for the missing version 4 behaviour [AC8, AC9, AC14 to AC16, AC19, AC21, AC23]
- [x] T15 (core-engineer) Shared declarations in `coc.rs` (enums, set check with prefix,
  justification, `prescribed_reference`, conventions, refusal of unused companions), `FM-W023` in
  `diagnostics.rs` and `codes.rs`; `coc.wacc`, `coc.beta_relever` and `coc.cost_of_equity`
  version 4, with the two `requires` checks of R13a in `coc.cost_of_equity`. Done when AC8 to
  AC14 (AC13a and AC13b included), AC21, AC23 and AC24 pass for these three methods [R11 to
  R14, R13a, R19, R20]
- [x] T16 (core-engineer) `coc.beta_peers` version 4: declarations, `procedure`, comparable
  amounts, sector measures, shared mean and median, nullable outputs with `not_applicable`;
  `uv run just generate`. Done when AC15 to AC20 pass and the version 1 to 3 snapshots are
  unchanged [R11, R15 to R18, R20]
- [x] T17 (core-engineer) Adapters and existing tests: Python helpers `fairmark.coc` (new
  keyword arguments), tool examples, `tests/contracts/coc.*.yaml`, the Rust tests and fixtures
  and Python tests listed under "Migration impact", including the inputs of `error_reports.rs`,
  `exact_values.rs`, `mutants_errors.rs` and `fixtures/resolved_checks.json` that R13a refuses
  (each reported to the orchestrator, never silently rewritten). Done when
  `cargo test --workspace` and `uv run pytest` pass with no expected number changed [R11, R15, R20]
- [x] T18 (docs-writer, then translator) Methodology pages of `coc.wacc`, `coc.beta_relever`,
  `coc.beta_peers`, `coc.cost_of_equity` and `coc.cost_of_debt` with items 1 to 6 and 9 to 12
  of R21; `warnings.md` pointer row; migration guide section; release note fragment; glossary
  terms; Italian edition. Done when AC22 passes and `scripts/i18n.py check` is clean [R21, AC22]
- [x] T18a Verify the source first: the source verification of 2026-12-29 found both sources
  (D-CH8 printed p. 42 for item 7; printed pp. 39 and 56 for item 8, in the source's words,
  without "long term"). The docs-writer re-reads the two passages, then adds items 7 and 8 to
  the pages of `coc.wacc` and `coc.cost_of_debt`, in both editions, with exactly those
  citations. Done when both statements are on the pages with their citations and match the
  source's words [R21.7, R21.8, Q12]
  Ticked on 2026-12-29: the source verification of that date (independent agent) read D-CH8
  printed pp. 42, 56 and 39 and recorded the words the pages use; the wording of the pages
  matches it.
- [ ] T19 Review by tier: `code-reviewer` and `numerical-auditor` (independent recomputation of
  AC17 and of the no-number property), every finding fixed; full `uv run just check` green.
  Done when both reports are closed in the pull request [all]
