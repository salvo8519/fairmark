# SPEC-0011 — Plan

Written on 2026-12-27 for issue #253; binding since the maintainer approved the spec on
2026-12-27. Method code starts after pull request #570 is merged (Open question 25).
It follows the answers of the maintainer of 2026-12-27 to Open questions 17 to 25 of the spec,
and Amendment A of 2026-12-30 (decisions A1 to A7), whose section A.8 defines every line.

## Amendment A (2026-12-30)
- The balance sheet amounts of a statutory year are read from the `assignments` and
  `adjustments_applied` of the reorganisation (A.3), so that every amount the statement uses is
  the one the reorganisation read; the income statement items that the reorganisation does not
  return on their own line (C15, C16, C17, B10 a to c, total D) are read from the input of the
  later year.
- Hedging derivatives: one line `hedging_derivatives` in the section given by
  `classification.hedging_derivatives` (A4); `choice_required` when it is needed and not given.
- The lines of each section are a list (id, label, OIC 10 line, value), with the detail lines in
  a second list; the residual lines and the equity lines follow A.4 to A.6.
- Warnings: the four new codes are the next free `FM-W` codes on `main` at the time of the
  implementation (`FM-W024` to `FM-W027` on 2026-12-30, after `FM-W023`).

## Design
One new module in `crates/fairmark-core/src/statements/`, `cash_flows.rs`, beside the
reorganisation it reads. No financial logic outside the core (constitution IV).

- **Input.** `CashFlowsInput`: the fields of `ReorganiseInput` reused by composition, not copied
  (ADR 0014 G9; Open question 24), plus `classification`, `movements` and
  `free_cash_flow_taxes`. Every new type derives `Serialize`, `Deserialize` and `JsonSchema`,
  has `#[serde(deny_unknown_fields)]` and a doc comment with units on every field. Choices are
  enumerations (`operating`, `by_source`; `notional_rate`, `amounts`), never booleans.
- **Reorganised amounts.** One call of the typed function `statements::reorganise` (ADR 0009)
  on the same `years`, `treatments` and `adjustments`. Its `value.years`, `value.changes`,
  `diagnostics` and conventions are the only source of every reorganised amount (R1, AC3). The
  method never reads a statutory item twice with a rule of its own, except the items of the
  later year that the reorganisation does not return on their own line (item 20, C15, C16, C17,
  B10 c, D18, D19), read through the same reading functions.
- **Lines.** One table of lines per section, in the order of Appendix A of the spec: each row
  holds the field name, the label, the OIC 10 reference, its terms with their signs and the
  section total it enters. Adding a line later is one row. The three sections, the subtotals
  1 to 3 and the reconciliation are built by one function over that table.
- **Amounts not computed.** A line with a null term takes the entry of that term by the rule
  of SPEC-0005 R38 items 1 and 2. The function that merges two entries lives in
  `statements/changes.rs`; it is made callable from `cash_flows.rs` (visibility only), not
  written again (R21).
- **Checks.** `statements/checks.rs` provides `Check`, `Side` and the statuses `reconciled` and
  `not_checked`. The five relations of this method are added through it, with the pointer of
  the pair, in the shared order of SPEC-0013 R9. A difference between two computed sides is
  `FM-E012` for the two reconciliations and `FM-E026` for the two relations of R10, which
  compare amounts the user gave.
- **Free cash flows.** `FreeCashFlowLines` of `dcf/free_cash_flows.rs` is built per pair and
  passed to the typed function `dcf::free_cash_flows` when `free_cash_flow_taxes` is given
  (R19). The method checks the lines before the call: a line that must be zero or more and is
  negative gives the free cash flows as not computed with `not_applicable` (Open question
  23), and a free cash flow beyond the range gives `out_of_range`; an error of that function
  is never returned.
- **Registry.** One line in `registry.rs`: `statements.cash_flows`, version 1, preview (ADR
  0012). Entry `"0011"` in `specs/method-evidence.yaml`.
- **Adapters.** Python helper `cash_flows` in `python/fairmark/statements.py`; the CLI, the MCP
  server and the function-calling tools read the registry and need no code of their own.

## Schema changes
Additive: one new method. `uv run just generate` writes
`schemas/statements.cash_flows/v1.json`, `v1.output.json` and `history.json`, and
`python/fairmark/tool_examples/statements.cash_flows.json` from
`tests/tool_examples/statements.cash_flows.yaml` (ADR 0020). Nothing changes in
`statements.reorganise` or `dcf.free_cash_flows`: no field, no version, no golden case. The
envelope stays at its version: no new reason code and no new error code. Four warning codes are
new (the next free `FM-W` codes), an additive change of the envelope
(`docs/en/reference/warnings.md`). The commit scope is `statements`, already in
`scripts/conventions.py`.

## Numerical approach
In implementation order, every value by R23 of the spec.

1. Reorganise the years; sort the pairs as `value.changes` does (R3).
2. Cash at the start and at the end, and `change_in_cash`, one exact subtraction (R16; Open
   question 22).
3. Lines of A, B and C from the table: each line is one `wide::Exact` expression of its terms
   (the changes of SPEC-0005 R37 where one exists, otherwise the two reorganised amounts, the
   items of the later year and the movements), rounded once. The exact value is kept beside
   the rounded one.
4. Residual lines (`other_changes_in_working_capital`, `other_equity_movements`): the exact
   aggregate less the exact sum of what the detail lines and the movements take out (R10, R13,
   R15, R23 item 3).
5. Subtotals 1 to 3, A, B, C, the reconciliation and the total of the non-cash transactions:
   `num::total` over the values shown on their lines (the totals rule).
6. Checks on the exact values kept at steps 3 to 5 (R23 item 4). With pull request #570 merged
   the reorganisation exposes the exact value of its own sums; the method reads them and does
   not recompute them (Open question 25).
7. A value beyond the range at any step: the line is null with `out_of_range`, and the totals
   and checks that read it follow (R24). `num::total` returns the overflow as an error; the
   method turns it into the entry, never into `FM-E008`.
8. Free cash flow lines and, with a tax basis, FCFF and FCFE through `dcf::free_cash_flows`
   (R18, R19). The identity of Appendix B is a property test on exact values.

There is no division, power or solver: every expression is a sum of signed decimals, so
`wide::Exact::sum` and its one rounding are the only arithmetic. Amounts that fit together in
28 significant digits are never rounded.

## Test strategy
Test first. The reference is written before the Rust code and never reads it.

| Test | Source of the expected values | Proves |
| --- | --- | --- |
| `scripts/reference_cash_flows.py` (Python `fractions` and `decimal`, 50 digits) | the formulas of the spec and Appendices A and B | every golden case below |
| `tests/golden/statements.cash_flows/synthetic-ordinary.yaml` | the synthetic two-year company on the structure of OIC 10 Schema 1 (December 2016), every number its own, the balance sheets balanced; the reference script | AC1 |
| `synthetic-by-source.yaml` | the same company, `by_source` | AC2 |
| `totals-only-abridged.yaml`, `reclassified-totals.yaml` | the same company in the abridged layout and in the reclassified form | AC4, AC5 |
| `three-years.yaml` | the company with a third year | AC6 |
| `lease-restatement.yaml`, `revaluation.yaml` | the company with a `lease` adjustment; with a revaluation | AC7, AC8 |
| `chain-dcf-free-cash-flows.yaml` | the lines of AC1 passed to `dcf.free_cash_flows` | AC11 (G9) |
| `crates/fairmark-core/tests/cash_flows.rs` | written out in the test | AC3, AC12, AC13, AC14, AC15, AC18, AC19 |
| `crates/fairmark-core/tests/cash_flows_exact.rs` | Python `fractions`, recorded in the test | AC16, AC17 |
| Properties in `crates/fairmark-core/tests/properties.rs` | the identities themselves | AC2, AC6, AC9, AC10 |

The synthetic company is one fixture, stated once, from which every golden input is derived
(layout, form, movements removed), so that the cases stay consistent with each other. Each
golden file names OIC 10 Schema 1 as the structure followed, states that every number is
synthetic, and names the reference script as the source of the expected values (constitution
VI; maintainer decisions of 2026-11-08 and 2026-12-21, I3). The numbers of the example of OIC
10 are not copied. Every golden file is new: no existing golden file is edited.

## Documentation
- Methodology page `docs/en/methods/statements-cash-flows.md`: formula, conventions, the
  example of AC1, the limits (exchange effect not separated; interest that relates directly to
  investments or financing not identified; results of disposals in operating without the
  movement; leases as restated only), and one line of sources (ADR 0018). Nothing marked "to
  verify" in the spec reaches the page.
- Navigation entry, index row and the Italian edition through `/translate`.
- `docs/en/reference/warnings.md`: the four new codes. `docs/en/reference/errors.md`: no new
  code; the row of `FM-E027` gains the minimum sets of this method.
- Release note fragment in `changes/` with its Italian translation.

## Risks and alternatives
- **The identity A + B + C = change in cash rests on two residual lines.** A term assigned to
  two lines, or to none, breaks it for every input. The property test on random valid inputs
  (AC9) and the table of lines, where each aggregate has exactly one row, are the guard.
- **Version of the reorganisation.** The method is implemented after pull request #570 is
  merged, on version 6 (Open question 25): version 5 does not expose the exact values that the
  checks compare.
- **The consultation draft of OIC 10.** A final text changes the default of R7 (Open question
  21) and adds lines (grants, cash pooling, operating working capital). Each is a later
  version of this method only; the table of lines keeps that change small.
- **Sources read through a fetch service.** The labels of Schema 1 are checked again against
  the file of the standard when the golden cases are written (T1, T2).
- **Rejected: an extension of `statements.reorganise`** (Option A of the spec) and **a method
  on the output of the reorganisation** (Option C); the reasons are in the Analysis.
