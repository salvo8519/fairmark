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
