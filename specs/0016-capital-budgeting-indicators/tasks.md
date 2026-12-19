# SPEC-0016 — Tasks

Rules: test first; one task per commit; `[P]` tasks touch disjoint files and can run in
parallel; tick a task only when `just check` passes. Test first across tasks (AGENTS.md,
maintainer decision of 2026-12-16): T1 to T5 fail by design until T6 to T9; each of them is
ticked when its own done condition holds and `just lint` and `just check-generated` pass; the
full `just check` is the condition of T13. Commits cite the requirement ids, for example
`feat(tvm): payback and discounted payback [SPEC-0016 R1-R5]`.

## Tests (write first, they must fail)
- [ ] T1 Independent reference `scripts/reference_capital_budgeting.py`: Python `decimal` at 50
      digits, written from the formulas of the spec (R1 to R15), never from the engine; prints
      the expected value of every golden case of the plan's table, the DCF values through
      `scripts/reference_dcf.py`. Done: the script runs and its output is recorded in the PR.
- [ ] T2 [P] Golden cases of `tvm.payback`, `tvm.profitability_index` and
      `tvm.equivalent_annual_annuity` (AC1 to AC4, AC6, AC7, AC8, AC13, AC14), each with its
      `source:` line (arithmetic written out, the reference of T1, the chained method, the
      `numpy-financial` cross-check); `interpolation` given in every payback case. Python tests
      that compare AC7 and AC13 with `numpy_financial.npv` and `numpy_financial.pmt`.
- [ ] T3 [P] Golden cases of `tvm.xmirr` (AC9 to AC11a): the three ECMA-376 MIRR examples
      re-dated under `thirty_360`, irregular dates under `act_365_fixed`, the end-of-month case
      of R9, monthly and continuous compounding, the netted date.
- [ ] T4 [P] Golden cases of the entry price (AC15 to AC18) in `tests/golden/dcf.fcff/` and
      `tests/golden/dcf.fcfe/`: enterprise and equity basis, mid period, an IRR not defined, the
      default basis of `dcf.fcfe`; `numpy_financial.irr` cross-check of AC15. New files only:
      no existing golden file is edited.
- [ ] T5 Rust tests `crates/fairmark-core/tests/capital_budgeting.rs`: every error case (AC1a,
      AC5, AC8, AC12, AC18, AC19), one case per row of the computability table (AC24), the
      identity property of R14 over every existing golden input of `dcf.fcff` and `dcf.fcfe`
      with a price added, the chain equalities with `tvm.npv`, `tvm.mirr`, `tvm.annuity` and
      `tvm.irr` (AC3, AC7, AC9, AC13, AC15), AC15a with `analysis.goal_seek`; fixtures of
      `codes_coverage.yaml` for each code and method (AC23); `present_value_single_source.rs`
      and `wide_single_source.rs` extended to the new files (AC21).

## Implementation
- [ ] T6 `tvm.payback`, `tvm.profitability_index`, `tvm.equivalent_annual_annuity` in
      `crates/fairmark-core/src/tvm/capital_budgeting.rs` (declared from `tvm.rs`): types with
      `JsonSchema`, unit doc comments and G1 examples; checks reporting every error (G5);
      computation through the shared present value function, the NPV loop of `tvm.npv`,
      `tvm::annuity_factor` and `num::div` (plan, numerical approach 1 to 3); explain steps and
      conventions (R21, AC22 unit tests); `not_computed` entries of R3, R5 and the missing rate;
      three registry lines; `uv run just generate`. Done: T2 and the matching parts of T5 pass.
- [ ] T7 `tvm.xmirr`: generalise `rates::rate_from_growth` to an exact exponent, the
      whole-period path unchanged (its proof comment extended); run the golden cases of
      `tvm.mirr`, `loans.number_of_instalments` and `series.project` first (any moved digit
      stops the task and goes to the maintainer); then the method in `capital_budgeting.rs`
      with `tvm::time_axis`, the netting steps of R8a, `τ(D_j, D_N)` of R9, the registry line,
      `uv run just generate`. Done: T3 and its part of T5 pass.
- [ ] T8 Entry price: `crates/fairmark-core/src/dcf/acquisition.rs` (input fields, output type,
      checks of R17 and R18, flows of R15, IRR through `tvm::solve_rate`, `not_defined` and
      `choice_required` entries, the convention line naming `analysis.goal_seek`), the two
      optional fields and the `acquisition` output in `fcff.rs` and `fcfe.rs`, the times and
      values exposed by `engine.rs`; `uv run just generate`;
      `scripts/schema_snapshots.py --diff-against` the base reports additive changes only and
      no version moves (AC20). Done: T4 and its part of T5 pass; every existing DCF golden case
      passes unchanged.
- [ ] T9 Code catalogue and error reference: method lists of `FM-E001`, `FM-E002`, `FM-E003`,
      `FM-E006`, `FM-E008`, `FM-E009`, `FM-E019` in `codes.rs`; the meaning of `FM-E006`
      restated for `tvm.payback`; `docs/en/reference/errors.md` regenerated
      (`scripts/codes_reference.py`) and its prose updated for the located `FM-E008` of the new
      methods. Done: `codes_coverage.rs` and `scripts/codes_reference.py --check` pass.

## Adapters and docs
- [ ] T10 [P] Python helpers `payback`, `profitability_index`, `xmirr`,
      `equivalent_annual_annuity` in `python/fairmark/tvm.py`, `entry_price` and
      `entry_price_basis` in `python/fairmark/dcf.py`, with docstrings and `Decimal` or strings
      for every amount and rate; Python tests.
- [ ] T11 [P] English documentation (`docs-writer`): the four methodology pages, the section
      "Entry price and the return of an acquisition" in `dcf-fcff.md` and `dcf-fcfe.md`, the
      navigation in `zensical.toml` and `docs/en/methods/index.md`, `skills/fairmark/SKILL.md`
      if it lists methods, the terms of the spec in `i18n/glossary.yaml`, the entry `"0016"` in
      `specs/method-evidence.yaml` (four methods, `numerical_audit: T15`, `code_review: T14`),
      the release note fragment `changes/222.feature.md`. Done: `scripts/docs_sync.py coverage`
      and `impact` pass, `uv run just docs` builds.
- [ ] T12 Italian edition (`translator`): the four pages, the DCF sections, the index, the
      fragment `changes/it/222.feature.md`, with `i18n/glossary.yaml`. Done:
      `uv run just i18n` reports nothing stale or missing.

## Verification
- [ ] T13 Full gate: `uv run just check`, `cargo test --workspace`, `uv run pytest`,
      `uv run --no-sync python scripts/roadmap.py check`, `scripts/method_status.py`; every
      acceptance criterion mapped to a passing test in the pull request body; tier
      "Substantial" stated (the entry price is additive, not a numerical change: no version
      bump, no existing golden value moves).
- [ ] T14 `code-reviewer` pass on the whole branch: constitution, decimal-only arithmetic, no
      arithmetic outside the building blocks, explain completeness, schema docs, no adapter
      logic, a test for every acceptance criterion. Every finding fixed in the branch.
- [ ] T15 `numerical-auditor`: recompute every new golden case from an independent reference
      of its own, a seeded random sample of each new method and of the acquisition IRR at end of
      period and mid period, the equalities of R10 and R14, and confirm that no digit of
      `tvm.mirr`, `loans.number_of_instalments`, `series.project`, `dcf.fcff` or `dcf.fcfe`
      moved. Every finding fixed in the branch.
- [ ] T16 Tick every acceptance criterion in `spec.md`; status moves to `Implementing` at the
      start of T6 and the maintainer sets `Done` after the merge.
