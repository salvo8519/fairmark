# SPEC-0002 — Tasks

- [x] T1 Reference implementation `scripts/reference_time.py` and golden cases with sources (AC1–AC10)
- [x] T2 Golden runners: `source`, `expect_error`, conventions present (AC11); guard requires a source on new cases
- [x] T3 `dates.rs`: `Date`, `DayCount`, `dates.year_fraction`, error `FM-E009` (R1, R2)
- [x] T4 `rates.rs`: compounding, discount factors, `rates.convert`, `rates.real_nominal` (R3, R4)
- [x] T5 `tvm.rs`: solver with uniqueness check, `tvm.irr` v2, error `FM-E011` (R9)
- [x] T6 `tvm.present_value` with constant or per-period rates and three timings (R5)
- [x] T7 `tvm.xnpv`, `tvm.xirr`, error `FM-E010` (R6, R7, R8)
- [x] T8 `tvm.mirr`, `tvm.annuity`, `tvm.perpetuity` (R10, R11, R12)
- [x] T9 Registry, schemas, generated reference; Python helpers `dates`, `rates`, `tvm`
- [x] T10 Portable tool schema handles optional values
- [x] T11 Methodology pages, methods index, error catalogue (docs-writer)
- [x] T12 Italian edition (translator)
- [x] T13 Independent numerical audit (numerical-auditor) and fixes: reciprocal discount factors,
      parity uniqueness rule with `uniqueness_verified`, effective-rate grid for XIRR, stable
      near-equal annuities, perpetuity growth bound, validation order, defaults in conventions
- [x] T14 Cross-check tests against pyxirr and numpy-financial (`oracles` group, CI matrix)
- [x] T15 Code review (code-reviewer) and fixes, issue #176: error messages that name the field
      and the fix, Fisher round-trip property (AC3), MIRR and IRR explain detail, 30/360 day
      adjustments in explain, checked arithmetic, annuity future-value convention and long-horizon
      note; no number changes
- [x] T16 code-reviewer review of `tvm.irr` v3 / `tvm.xirr` v2, PR #203, maintainer-approved
      contract change of 2026-11-08 (guess domain, issue #190)

## Amendment of 2026-12-24 (issue #553)
- [x] T17 Tests first: AC12, failing on `tvm.irr` version 5
- [x] T18 `IrrSolver` moved beside the rate solver; `tvm.irr` version 6, `tvm.xirr` version 5 (R14);
      schemas, migration and release notes

## Amendment of 2026-12-26 (issue #561)
- [x] T19 Tests first: AC13 and AC14 in `crates/fairmark-core/tests/exact_values.rs` [AC13, AC14]
- [x] T20 The exact perpetuity and Fisher relation, the exact netting of `tvm.xirr`, the
  conventions; `tvm.perpetuity` 3, `rates.real_nominal` 3, `tvm.xirr` 6;
  `uv run just generate` [R15, R16]
- [x] T21 Methodology pages, migration guide and release notes in English and Italian [R15, R16]
