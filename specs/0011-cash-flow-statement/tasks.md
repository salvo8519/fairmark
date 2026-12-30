# SPEC-0011 — Tasks

Draft of 2026-12-27 for issue #253. Open questions 17 to 25 were answered by the maintainer on
2026-12-27; the maintainer approved the spec on 2026-12-27. T0 waits for pull request #570.

Rules: test first; one task per commit; `[P]` tasks touch disjoint files and can run in
parallel; tick a task only when `just check` passes. Test first across tasks (AGENTS.md,
maintainer decision of 2026-12-16): T1 to T5 fail by design until T6 to T10; each of them is
ticked when its own done condition holds and `just lint` and `just check-generated` pass; the
full `just check` is the condition of T14. Commits cite the requirement ids, for example
`feat(statements): operating activities of the cash flow statement [SPEC-0011 R12-R13]`.
Tier of the pull request: Substantial (a new method and its contract).

Amendment A of 2026-12-30 (spec, section "Amendment A") defines every line (A.8), adds AC22 and
rewrites AC5 and R11; T1 to T14 follow it. AC22 is covered in T4.

## Before the work
- [x] T0 The spec is `Approved` and pull request #570 (issue #561) is merged (Open question
      25). Done: the status line of `spec.md` says so and `statements.reorganise` is at
      version 6 on `main`.

## Tests (write first, they must fail)
- [x] T1 Independent reference `scripts/reference_cash_flows.py`: Python `fractions` and
      `decimal` at 50 digits, written from the requirements and Appendices A and B of the
      spec, never from the Rust code. It holds the synthetic two-year company once (ordinary
      layout, on the structure of OIC 10 Schema 1 of December 2016, every number its own, both
      balance sheets balanced, every movement of R9) and derives from it every golden input
      and its expected values. The labels of Schema 1 are checked against the file of the
      standard ([S1]) before they are written. Done: the script runs and its output is
      recorded in the pull request.
- [x] T2 [P] Golden cases in `tests/golden/statements.cash_flows/`, each with its `source:`
      line (the structure followed, the statement that the numbers are synthetic, the
      reference of T1): `synthetic-ordinary.yaml` (AC1), `synthetic-by-source.yaml` (AC2),
      `totals-only-abridged.yaml` (AC4), `reclassified-totals.yaml` (AC5), `three-years.yaml`
      (AC6), `lease-restatement.yaml` (AC7), `revaluation.yaml` (AC8). New files only.
- [ ] T3 [P] Golden chain `chain-dcf-free-cash-flows.yaml` (AC11): the free cash flow lines of
      AC1 passed unchanged to `dcf.free_cash_flows`; the case without `free_cash_flow_taxes`.
- [ ] T4 [P] Rust tests `crates/fairmark-core/tests/cash_flows.rs`: the contract test of AC3;
      the floor and the error cases (AC12, AC13); one case per row of the computability table
      and per documented default (AC14); explain, conventions and recomputation of every step
      (AC15); zero, absent and leases not restated (AC18); the exchange warning with C17-bis
      given, derived, zero and absent (AC19); a negative depreciation or interest expense as
      reorganised (AC20); the ESMA inputs accepted with no effect on any line (AC21).
- [ ] T5 [P] Rust tests `crates/fairmark-core/tests/cash_flows_exact.rs` (AC16, AC17), expected
      values from Python `fractions` recorded in the test; properties in
      `crates/fairmark-core/tests/properties.rs` (AC2, AC6, AC9, AC10).

## Implementation
- [ ] T6 Input and output types in `crates/fairmark-core/src/statements/cash_flows.rs`
      (`JsonSchema`, `deny_unknown_fields`, units on every field; the reorganisation input
      reused, not copied); the floor of R4 (`FM-E027`); validation of `movements` (R9).
- [ ] T7 Sections A, B and C from one table of lines; residual lines; subtotals and totals with
      `num::total`; explain steps and conventions (R5 to R15, R20, R23). The rule of an amount
      not computed is reused from `statements/changes.rs` (R21).
- [ ] T8 Cash, the reconciliation with the net financial position and the checks through
      `statements/checks.rs`, on exact values (R16, R17, R23 item 4); values beyond the range
      (R24); zero and absent (R25); the exchange warning (R26).
- [ ] T9 Free cash flow lines and, with a tax basis, FCFF and FCFE through the typed function
      of `dcf.free_cash_flows` (R18, R19).
- [ ] T10 Registry entry (preview), `specs/method-evidence.yaml` entry `"0011"`,
      `tests/tool_examples/statements.cash_flows.yaml`, the four warning codes;
      `uv run just generate`. Done: the golden cases of T2 and T3 and the tests of T4 and T5
      pass.

## Adapters and docs
- [ ] T11 [P] Python helper `cash_flows` in `python/fairmark/statements.py` with its tests; the
      golden cases run in the Python suite.
- [ ] T12 [P] Methodology page `docs/en/methods/statements-cash-flows.md`, navigation entry,
      index row, `docs/en/reference/warnings.md`, the row of `FM-E027` in
      `docs/en/reference/errors.md`; release note fragment in `changes/`; `/translate` for
      the Italian edition.
- [ ] T13 `uv run just generate` and the documentation coverage green (`uv run just docs`).

## Verification
- [ ] T14 `uv run just check` green; one `code-reviewer` pass on the whole branch; the
      `numerical-auditor` recomputes the golden cases from the spec with its own script (a new
      method with golden cases); every finding fixed in the same pull request; every AC of
      `spec.md` covered by a test named in the pull request.
