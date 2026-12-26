# SPEC-0016 — Tasks

Rules: test first; one task per commit; `[P]` tasks touch disjoint files and can run in
parallel; tick a task only when `just check` passes. Test first across tasks (AGENTS.md,
maintainer decision of 2026-12-16): T1 to T5 fail by design until T6 to T9; each of them is
ticked when its own done condition holds and `just lint` and `just check-generated` pass; the
full `just check` is the condition of T13. Commits cite the requirement ids, for example
`feat(tvm): payback and discounted payback [SPEC-0016 R1-R5]`.

## Tests (write first, they must fail)
- [x] T1 Independent reference `scripts/reference_capital_budgeting.py`: Python `decimal` at 50
      digits, written from the formulas of the spec (R1 to R15), never from the engine; prints
      the expected value of every golden case of the plan's table, the DCF values through
      `scripts/reference_dcf.py`. Done: the script runs and its output is recorded in the PR.
- [x] T2 [P] Golden cases of `tvm.payback`, `tvm.profitability_index` and
      `tvm.equivalent_annual_annuity` (AC1 to AC4, AC6, AC7, AC8, AC13, AC14), each with its
      `source:` line (arithmetic written out, the reference of T1, the chained method, the
      `numpy-financial` cross-check); `interpolation` given in every payback case. Python tests
      that compare AC7 and AC13 with `numpy_financial.npv` and `numpy_financial.pmt`.
- [x] T3 [P] Golden cases of `tvm.xmirr` (AC9 to AC11a): the three ECMA-376 MIRR examples
      re-dated under `thirty_360`, irregular dates under `act_365_fixed`, the end-of-month case
      of R9, monthly and continuous compounding, the netted date.
- [x] T4 [P] Golden cases of the entry price (AC15 to AC18) in `tests/golden/dcf.fcff/` and
      `tests/golden/dcf.fcfe/`: enterprise and equity basis, mid period, an IRR not defined, the
      default basis of `dcf.fcfe`; `numpy_financial.irr` cross-check of AC15. New files only:
      no existing golden file is edited.
- [x] T5 Rust tests `crates/fairmark-core/tests/capital_budgeting.rs`: every error case (AC1a,
      AC5, AC8, AC12, AC18, AC19), one case per row of the computability table (AC24), the
      identity property of R14 over every existing golden input of `dcf.fcff` and `dcf.fcfe`
      with a price added, the chain equalities with `tvm.npv`, `tvm.mirr`, `tvm.annuity` and
      `tvm.irr` (AC3, AC7, AC9, AC13, AC15), AC15a with `analysis.goal_seek`; fixtures of
      `codes_coverage.yaml` for each code and method (AC23); `present_value_single_source.rs`
      and `wide_single_source.rs` extended to the new files (AC21).

## Implementation
- [x] T6 `tvm.payback`, `tvm.profitability_index`, `tvm.equivalent_annual_annuity` in
      `crates/fairmark-core/src/tvm/capital_budgeting.rs` (declared from `tvm.rs`): types with
      `JsonSchema`, unit doc comments and G1 examples; checks reporting every error (G5);
      computation through the shared present value function, the NPV loop of `tvm.npv`,
      `tvm::annuity_factor` and `num::div` (plan, numerical approach 1 to 3); explain steps and
      conventions (R21, AC22 unit tests); `not_computed` entries of R3, R5 and the missing rate;
      three registry lines; `uv run just generate`. Done: T2 and the matching parts of T5 pass.
- [x] T7 `tvm.xmirr`: generalise `rates::rate_from_growth` to an exact exponent, the
      whole-period path unchanged (its proof comment extended); run the golden cases of
      `tvm.mirr`, `loans.number_of_instalments` and `series.project` first (any moved digit
      stops the task and goes to the maintainer); then the method in `capital_budgeting.rs`
      with `tvm::time_axis`, the netting steps of R8a, `τ(D_j, D_N)` of R9, the registry line,
      `uv run just generate`. Done: T3 and its part of T5 pass.
- [x] T8 Entry price: `crates/fairmark-core/src/dcf/acquisition.rs` (input fields, output type,
      checks of R17 and R18, flows of R15, IRR through `tvm::solve_rate`, `not_defined` and
      `choice_required` entries, the convention line naming `analysis.goal_seek`), the two
      optional fields and the `acquisition` output in `fcff.rs` and `fcfe.rs`, the times and
      values exposed by `engine.rs`; `uv run just generate`;
      `scripts/schema_snapshots.py --diff-against` the base reports additive changes only and
      no version moves (AC20). Done: T4 and its part of T5 pass; every existing DCF golden case
      passes unchanged.
- [x] T9 Code catalogue and error reference: method lists of `FM-E001`, `FM-E002`, `FM-E003`,
      `FM-E006`, `FM-E008`, `FM-E009`, `FM-E019` in `codes.rs`; the meaning of `FM-E006`
      restated for `tvm.payback`; `docs/en/reference/errors.md` regenerated
      (`scripts/codes_reference.py`) and its prose updated for the located `FM-E008` of the new
      methods. Done: `codes_coverage.rs` and `scripts/codes_reference.py --check` pass.

## Adapters and docs
- [x] T10 [P] Python helpers `payback`, `profitability_index`, `xmirr`,
      `equivalent_annual_annuity` in `python/fairmark/tvm.py`, `entry_price` and
      `entry_price_basis` in `python/fairmark/dcf.py`, with docstrings and `Decimal` or strings
      for every amount and rate; Python tests.
- [x] T11 [P] English documentation (`docs-writer`): the four methodology pages, the section
      "Entry price and the return of an acquisition" in `dcf-fcff.md` and `dcf-fcfe.md`, the
      navigation in `zensical.toml` and `docs/en/methods/index.md`, `skills/fairmark/SKILL.md`
      if it lists methods, the terms of the spec in `i18n/glossary.yaml`, the entry `"0016"` in
      `specs/method-evidence.yaml` (four methods, `numerical_audit: T15`, `code_review: T14`),
      the release note fragment `changes/222.feature.md`. Done: `scripts/docs_sync.py coverage`
      and `impact` pass, `uv run just docs` builds.
- [x] T12 Italian edition (`translator`): the four pages, the DCF sections, the index, the
      fragment `changes/it/222.feature.md`, with `i18n/glossary.yaml`. Done:
      `uv run just i18n` reports nothing stale or missing.

## Verification
- [x] T13 Full gate: `uv run just check`, `cargo test --workspace`, `uv run pytest`,
      `uv run --no-sync python scripts/roadmap.py check`, `scripts/method_status.py`; every
      acceptance criterion mapped to a passing test in the pull request body; tier stated. Ticked
      with amendment A, after T27, in pull request #557 (tier "Numerical change": `tvm.mirr`
      version 4).
- [x] T14 `code-reviewer` pass on the whole branch: constitution, decimal-only arithmetic, no
      arithmetic outside the building blocks, explain completeness, schema docs, no adapter
      logic, a test for every acceptance criterion. Done: the promotion review of 2026-12-25 by
      `code-reviewer` (findings B1 to B3, S1 to S4, N1 to N4); the first review of 2026-12-26
      by `code-reviewer` at 684f483 (REQUEST CHANGES, findings 1 to 11, all fixed in fccba08);
      the second review of 2026-12-26 by `code-reviewer` at fccba08 (no blocking finding; S1,
      S2 and the nits, all fixed). Every finding fixed in pull request #557 (issue #556).
- [x] T15 `numerical-auditor`: recompute every new golden case from an independent reference
      of its own, a seeded random sample of each new method and of the acquisition IRR at end of
      period and mid period, the equalities of R10 and R14, and the digits that moved, each by a
      recorded numerical change. Done: the promotion audit of 2026-12-24 by
      `numerical-auditor`, whose independent reference confirms all 26 golden cases of the four
      methods (11 of `tvm.payback`, 2 of `tvm.profitability_index`, 4 of
      `tvm.equivalent_annual_annuity`, 9 of `tvm.xmirr`), findings F1 to F10; the first audit of
      2026-12-26 by `numerical-auditor` at 684f483 (B1 blocking, S1, N1 to N4, all fixed in
      fccba08); the second audit of 2026-12-26 by `numerical-auditor` at fccba08 (A1 and A2,
      should fix, both fixed). Methods whose digits can move in this pull request (the seeded
      comparison of 2026-12-26 saw them move in `tvm.npv`, `tvm.xnpv`, `tvm.present_value`,
      `tvm.irr` and `tvm.xirr`), each with a new version or at an unreleased version 1:
      `tvm.mirr` (version 4), `tvm.xmirr` (2), `tvm.npv` (5), `tvm.xnpv` (4),
      `tvm.present_value` (4), `tvm.irr` (7), `tvm.xirr` (6), `dcf.fcff` (8), `dcf.fcfe` (6) and
      three new methods at version 1 (`tvm.payback`, `tvm.profitability_index`,
      `tvm.equivalent_annual_annuity`); no golden case
      of `main` changed except the four files authorised on 2026-12-25 (commit b3511ee); no digit
      of `loans.number_of_instalments` or `series.project` moved.
- [x] T16 Tick every acceptance criterion in `spec.md`; status moves to `Implementing` at the
      start of T6 and the maintainer sets `Done` after the merge. Done on 2026-12-26: AC1 to
      AC49 ticked, each mapped to a passing test in pull request #557.

## Amendment A (issue #556, approved by the maintainer on 2026-12-25)
Test first: T17 is written before T18 to T23 and fails until they are done; each later task is
ticked when its own done condition holds and `just lint` and `just check-generated` pass; the full
gate is T13, ticked last with T14 to T16.

- [x] T17 Tests first, `crates/fairmark-core/tests/capital_budgeting_promotion.rs`: AC25 to
      AC36 (netting by instant, the growth before the rounding, the cumulative values rounded
      once, every error of XMIRR in one report, the located `FM-E008`, the messages of the index
      and the annuity, the bound of R29, the descriptions and fields of R30 and R34, the sums
      with their numbers, the fix of the zero horizon, the conventions of R35); the reproducers
      of `tvm.mirr` version 4 (the amendment of 2026-12-25 of SPEC-0015); expected values from
      `scripts/reference_capital_budgeting.py` and closed forms. Done: the file compiles and its
      tests fail on the engine of `8acb85f`.
- [x] T18 Shared netting by instant in `tvm.rs`, used by `tvm.xirr` (no output change) and
      `tvm.xmirr` (R23); every error of XMIRR in one report and the fix of R32 (R26). Done: AC25,
      AC29 and the `FM-E006` and zero-horizon parts of AC35 pass.
- [x] T19 Sums before their rounding in the shared present value function, `tvm.mirr` version 4
      and `tvm.xmirr` (R24, SPEC-0015 R20, R21); errors of the range located (R27, R28). Done:
      AC26, AC27, AC30, AC31 and the reproducers of SPEC-0015 AC22 to AC24 pass; the golden cases of
      `tvm.mirr` and the R10 equalities pass unchanged.
- [x] T20 Cumulative values of `tvm.payback` rounded once from the exact values, at the fixed
      width with the exact fallback (R25), and the conventions of R35. Done: AC28 (unit test)
      and AC35 pass; the golden files whose values change are listed for the maintainer
      (protected files, never edited by the implementation).
- [x] T21 Explain sums through one helper (R31), the bound of R29 in the convention, the output
      fields of R34 and the descriptions of R30, the defaults of N1 and the unit of N2 (R36);
      `uv run just generate`. Done: AC32, AC33 and AC34 pass.
- [x] T22 Reference script: the reproducers of AC25 to AC27 and of the amendment of 2026-12-25 of
SPEC-0015 and the
      exact cumulative values of AC28 printed by `scripts/reference_capital_budgeting.py`. Done:
      its output agrees with the tests.
- [x] T23 Python helper `xmirr` Examples (N4) and the field names of R34 in
      `python/fairmark/tvm.py`; Python tests. Done: `uv run pytest` passes.
- [x] T24 [P] English pages (`tvm-payback.md`, `tvm-profitability-index.md`,
      `tvm-equivalent-annual-annuity.md`, `tvm-xmirr.md`, `tvm-mirr.md`), the migration guide
      (`tvm.mirr` version 4), the release note fragment `changes/556.numerical.md`; R33 in
      `specs/method-evidence.yaml`. Done: `docs_sync.py coverage` and `impact` pass,
      `uv run just docs` builds.
- [x] T25 [P] Italian edition of T24, with `i18n/glossary.yaml`. Done: `uv run just i18n`
      reports nothing stale or missing.
- [x] T26 Golden changes authorised by the maintainer, applied by the orchestrator with git
      (AGENTS.md, "How an approved golden change is made"). Done: the authorisation (files and
      date) is recorded in the commit and the pull request. Done on 2026-12-25 in commit
      b3511ee (four files, authorised by the maintainer the same day).
- [x] T28 Sums shown rounded once (R38, maintainer answer of 2026-12-25): `ValueSum` in the
      shared present value function, fixed width with the exact fallback by Horner's rule over
      one period base; `pv_negative_flows` and `fv_positive_flows` of `tvm.mirr` and `tvm.xmirr`
      and `pv_future_flows` of `tvm.profitability_index`; the bound of R29 restated; tests AC37
      and the unit tests of the exact route. Done: AC32 and AC37 pass.
- [x] T29 `tvm.npv` version 5 (R39) and `tvm.xnpv` version 4 (R40), `uv run just generate`.
      Done: AC34, AC36 and AC38 pass; no golden case asserts the explain of `tvm.npv`.
- [x] T30 Pages, migration guide and release notes of T28 and T29 in both editions. Done:
      `i18n.py check` and `docs_sync.py impact` pass.
- [x] T31 The sum of `tvm.xnpv` version 4 through the helper of R31 (R41, maintainer decision of
      2026-12-25): test AC39 first in `capital_budgeting_promotion.rs`, then the step and its
      convention in `tvm.rs`; `tvm-xnpv.md`, the migration guide and `changes/556.improvement.md`
      in both editions. Done: AC39 passes and `uv run just check` passes (2026-12-25).
- [x] T32 The totals rule in the time value of money (R42, maintainer decision of 2026-12-25):
      tests AC40 and AC41 first in `crates/fairmark-core/tests/tvm_totals_rule.rs`, expected
      values from exact rationals (Python `fractions`); then `PresentValueSum` holds its terms
      and its total is the shared `num::total`, the convention line `num::totals_convention`
      replaces the decimal sum in `tvm.npv`, `tvm.xnpv`, `tvm.profitability_index` and
      `tvm.equivalent_annual_annuity`, `tvm.present_value` version 4;
      `tvm.irr` 7, `tvm.xirr` 6, `dcf.fcff` 8 and `dcf.fcfe` 6 for their solvers (R37); the bound
      of R29 restated (AC32); the precision page names no method of the time value of money as
      an exception; pages, migration guide and release notes in both editions;
      `uv run just generate`. Done: AC32, AC36, AC39, AC40 and AC41 pass, every golden case
      passes unchanged, and `uv run just check` passes (2026-12-26).
- [x] T33 The audit and the review of 2026-12-26 (R43 to R48): tests AC42 to AC47 first in
      `crates/fairmark-core/tests/tvm_audit_2026_12_26.rs`, expected values from Python
      `fractions` and `decimal` at 60 digits; then the exact nets of `net_by_instant` (R43), the
      conventions of the solvers, of the totals and of the last flow of an acquisition (R44),
      sums written as subtractions in `tvm.payback` and `tvm.mirr` (R45), the root of a MIRR
      over a sum below the precision (R46), the report of flows that lose a sign when netted
      (R47), the records and pages of R48; `ExactCumulative` through `round_with_fallback`.
      Done: AC42 to AC47 pass, every golden case passes unchanged, and `uv run just check`
      passes (fccba08).
- [x] T34 The second review and audit of 2026-12-26 (R46, R47, R49): tests AC48, AC49 and the
      S1 case of AC46 first in `tvm_audit_2026_12_26.rs`, expected values from `decimal` at 60
      digits; then the recomputability rule of the rate step (`RootOperands`), the instants of
      both signs in `netted_sign_change`, the cause of `FM-E005` located at a member flow
      (`member_beyond_range`), the catalogue entry of `FM-E005`, the pages and the records of
      T14 and T15. Done: AC46, AC48 and AC49 pass, every golden case passes unchanged, and
      `uv run just check` passes.
- [x] T27 Gates in pieces: `just lint`, `just check-generated`, `cargo test --workspace`,
      `uv run pytest`, `just docs`, `docs_sync.py impact`, `i18n.py check`,
      `method_status.py check`, `check_style.py`. Then T13 to T16. Done on 2026-12-25, after
      the golden changes of commit b3511ee.
