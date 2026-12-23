# SPEC-0005 — Plan

Status: active (SPEC-0005 approved on 2026-11-08); changes to the spec are reflected here first.
One method, `statements.reorganise` version 1, status preview (ADR 0012), delivered in three
implementation pull requests (see "Delivery in three pull requests").

**Dependency on main.** This plan is written on a branch based on an older main. Three building
blocks it reuses are on main and not on this branch: `MeasurementBasis` and the debt-like item
type of the `dcf.fcff` bridge (SPEC-0001 Decision 21, issue #44), and the defaults mechanism
`Method::apply_defaults` with `meta.defaults_applied` (pull request #221). Implementation starts
after the rebase on main; the exact type paths are taken from main at that point, never copied.

## Design

### Module layout in `crates/fairmark-core`
| File | Content |
| --- | --- |
| `src/statements/mod.rs` (new, theme `statements`) | Unit type `Reorganise` implementing `Method` (`ID = "statements.reorganise"`, `VERSION = "1"`); the loop over `years`; assembly of the output; `apply_defaults` |
| `src/statements/input.rs` | Every input type of version 1: `ReorganiseInput`, `Year`, `Statutory`, `Reclassified`, `StatutoryBalanceSheet`, `StatutoryIncomeStatement`, the nodes of Appendix A, `Treatments`, `TreatmentOverride`, `Adjustment` (one variant per kind of Appendix C) |
| `src/statements/partial.rs` | `Partial`: an amount or the set of missing input pointers (R6); checked addition and subtraction that carry the missing pointers |
| `src/statements/validate.rs` | Signs (R3), forms (R2), dates (R2), adjustment lists (R10), overrides (R9), permitted destinations (R8) |
| `src/statements/checks.rs` | The relations of R7 and the identity of R12, each `reconciled` or `not_checked`, `FM-E026` on a difference |
| `src/statements/balance_sheet.rs` | Appendix A.1 and B.1: assignments, treatments, balance sheet adjustments, net financial position, bridge items, `current_non_current` |
| `src/statements/income_statement.rs` | Appendix A.2 and B.2: layers, write-downs (R17), reconciliations (R19), income statement adjustments, the income statement side of `lease` |
| `src/statements/changes.rs` | Changes between consecutive entries (R23) |
| `src/error.rs` | Variant `StatementsDoNotReconcile`, code `FM-E026` |
| `src/registry.rs` | One line `statements::Reorganise`, in a new `statements` group placed before `ratios` |
| `src/lib.rs` | `pub mod statements;` |

The type path `fairmark_core::statements::Reorganise` satisfies the ADR 0009 test.

### Reuse, no duplication
- **Net financial position (R13).** The output holds the SPEC-0007 type itself:
  `net_financial_position: { position: ratios::NetFinancialPosition, total, composition,
  current, non_current }`. `position` is built from the assignments (C.IV and financial debt
  into `cash` and `gross_debt`; C.III, financial receivables, derivatives, accrued interest,
  non-current trade payables and lease liabilities into `other_items` as `NfpItem` with their
  signs). `total` is computed only by `NetFinancialPosition::total`, whose steps are copied into
  the explain, so AC8 holds by construction. The reclassified form takes the same type:
  `net_financial_position: { total?, position? }`, where `position` is a
  `ratios::NetFinancialPosition`; nothing is redefined.
- **Bridge items (R14).** `non_operating_assets` is a list of `tv::Line`, the type `dcf.fcff`
  takes; `debt_like_items` uses the debt-like item type of the `dcf.fcff` bridge, with
  `MeasurementBasis` set to the carrying amount (Decision 15). The same values are returned once,
  in the shapes `dcf.fcff` accepts; the balance sheet block refers to them, it does not repeat
  them under other types.
- **Field names (R15, R20).** `current_non_current` uses the field names of the inputs of
  `ratios.liquidity` and `ratios.capital_structure`; income statement outputs use the names of
  `FreeCashFlowLines` (`depreciation_and_amortisation`) and of the SPEC-0007 inputs (`revenue`,
  `ebitda`, `net_income`, `purchases`, `invested_capital`). A Rust test feeds them to those
  methods through `registry::evaluate` (AC9).
- **Dates (R2).** The date type and parser of `crate::dates` (`FM-E009`); no new parser.
- **Arithmetic.** `crate::num` checked `add` and `sub` only (`FM-E008` on overflow); no
  multiplication, division or rounding anywhere in the method (R24).
- **Explain.** `Explain::step` and `Explain::convention`; no new explain type.

### Input
- `years`: list, oldest first, of `Year { label?, date?, statutory?, reclassified?,
  treatment_overrides? }`. Exactly one form; both is `FM-E001` (R2). An entry with neither form
  is valid and computes nothing: every output is listed in `not_computed`.
- **Nodes (R4).** A leaf aggregate is a decimal. An aggregate with components is an object with
  an optional `total` and optional component fields, for example `equity: { total?,
  share_capital?, ..., profit_or_loss_for_the_year? }` and `receivables: { total?,
  beyond_one_year?, trade? }`. One shape per node, never "a number or an object": untagged
  unions give poor error messages and do not combine with `deny_unknown_fields`.
- **Signs (R3).** A constant table lists the signed fields (A2, A3, B11, C17-bis, 20, 21, A.VI to
  A.X and the signed totals of Appendix B); every other amount below zero is `FM-E001` naming its
  pointer.
- **Choices.** `treatments` (once): one enumeration per aggregate with choice R
  (`financial_fixed_assets`, `shareholder_loans`, `derivative_liabilities`), each a destination
  or a split by labelled amounts; `write_downs_of_receivables`: `investing` or `operating`.
  `adjustments` (once): a list of objects tagged by `kind` (Appendix C), each with `label`,
  `reason`, `amounts` (one entry per year or null) and the fields of its kind. No booleans
  anywhere (R24, AC13).
- **The input schema is complete in the first pull request.** `schemas/statements.reorganise/
  v1.json` is generated once, with every field of the spec, so later pull requests change the
  computation and the output but never the input schema (its hash in `schemas/index.json` stays
  the same). Exception, D4 of 2026-11-08: `external_costs` and `other_charges_below_ebitda` of
  the reclassified income statement come with the second pull request, an additive change of
  version 1 before the first release.

### Defaults (`Method::apply_defaults`, `meta.defaults_applied`)
Every default is read in one place, `meta.defaults_applied` (R8 as clarified on 2026-11-08,
consistent with SPEC-0001 Decision 24). Two kinds exist:
1. **Input default** documented in the schema: `treatments.write_downs_of_receivables =
   investing` (R17). `Reorganise::apply_defaults` fills it when it is missing; it is listed in
   `meta.defaults_applied`, enters the canonical input of `meta.input_hash` and is stated in
   `explain.conventions`.
2. **Mapping defaults** of Appendix A (choice D: provisions and the TFR as operating provisions,
   A5 and B14 core, C.III and C.IV in the net financial position, prepayments and accruals in
   operating working capital, B10 d in the investing result, and the other D rows). For each
   given aggregate whose `default` destination is applied, `apply_defaults` adds an entry to
   `meta.defaults_applied` with the pointer of the input item (for example
   `/years/1/statutory/balance_sheet/provisions`), the destination as value and the reason (the
   Appendix A row and its decision). The same assignment appears in `assignments` (origin
   `mapping`) and in `explain.conventions`. A default destination is listed only when the
   aggregate is given; a `fixed` destination is not a default and is not listed.
   Because the mapping defaults depend on which aggregates are given and on the adjustments,
   they are derived in `apply_defaults` from the parsed input, before `compute`; `compute` uses
   the same mapping table, so the two cannot drift (one constant table for Appendix A).
3. **Value defaults** (D1, D2 of 2026-11-08): item A not given is zero, and an "of which" part
   not given (A and D within C.II, E within D, derivatives within B) is none. For each statutory
   year with a balance sheet, every such item not given is listed in `meta.defaults_applied`
   with its pointer, the value `"0"` and the reason, also when its parent node is absent; the
   computation uses the same zero everywhere.
The mapping defaults of the income statement (A5, B14, B10 d) are listed from the second pull
request, which assigns them; the first lists only the input default of
`write_downs_of_receivables`. Order of the list: mapping destinations by year, then the input
default, then the value defaults by year. Both tables are typed (one function per row returning
the amount given), so a misspelt key cannot drop a default.
The conventions of R2 (order assumed when a date is missing) and R15 (twelve-month reading,
provisions non-current) remain conventions, not defaults.

### Output (per year, then once)
- `form`: `statutory` or `reclassified` (R6: every output states its form).
- `balance_sheet`: `operating` block (`operating_fixed_assets`, `operating_working_capital`,
  `trade_working_capital`, `operating_provisions`, `invested_capital`), `non_operating_assets`,
  `total_funds_invested`, `sources` (`equity`, `quasi_equity_items`, `net_financial_position`,
  `debt_like_items`, `total_sources`), `excess_cash`.
- `income_statement`: the layers of Appendix B.2 in order, `ebitda_definition` (words, R18),
  `materials_consumed`, `purchases`, `reconciliations` (R19).
- `current_non_current` (R15).
- `assignments` (aggregate, pointer, amount, destination, origin) and `adjustments_applied`
  (kind, label, amount, reason, source, target) (R11).
- `checks`: each relation of R7 and R12 with status `reconciled` or `not_checked` and its
  pointers. An enumeration, not a boolean.
- `not_computed`: an object with one list per block (`balance_sheet`, `income_statement`,
  `current_non_current`), each entry `{ output, missing, permitted? }` with JSON pointers,
  sorted by output pointer. Per-block lists keep the pointers of a block stable when another
  block gains outputs, which the golden cases rely on (see "Test strategy").
- Once: `changes`, one entry per pair of consecutive years, with the dates and labels of the
  pair and the changes of R37 (amendment I; its outputs not computed are entries of
  `diagnostics.not_computed`, see "Amendment I").
- Every computed amount is a decimal; every amount that cannot be computed is null and listed
  (R6). A null is never replaced by zero.

### Error codes
| Code | Variant | Requirement |
| --- | --- | --- |
| `FM-E001` | `InvalidInput` (reused) | R2, R3, R5, R8, R9, R10, R18 |
| `FM-E008` | reused (overflow) | R24 |
| `FM-E009` | `InvalidDate` (reused) | R2 |
| `FM-E012` | `Internal` (reused): a broken identity of R12 in the statutory form with every item given is a defect; with separate-line items taken as zero it is `FM-E026` naming them (M1) | R12 |
| `FM-E026` | `StatementsDoNotReconcile` (new): both amounts, difference, pointers, fix | R7, R10, R12 |

`FM-E026` is the next free code, on this branch and on main (`FM-E025` is the last used,
confirmed by the coordinator on 2026-11-08).

## Schema changes
Additive: one new method, `statements.reorganise` version 1, preview; snapshot
`schemas/statements.reorganise/v1.json` and one entry in `schemas/index.json` with
`introduced_in: unreleased`. No existing method, schema, golden case or number changes.

| Part | Required | Optional (default) |
| --- | --- | --- |
| Top level | `years` (one or more) | `treatments` (`write_downs_of_receivables`: `investing`), `adjustments` (none) |
| `years[]` | none | `label`, `date`, `statutory` or `reclassified`, `treatment_overrides` |
| `statutory` | none | `layout` (echoed only), `balance_sheet`, `income_statement` |
| Every node | none | `total` and components |

## Numerical approach
1. **Validation, before any computation**: forms, dates (same month and day one calendar year
   later; 28 February after 29 February; or both month ends, one calendar year apart, as the
   end-of-month rule of SPEC-0010, so 29 February 2024 follows 28 February 2023), signs, adjustment lists and reasons, overrides,
   permitted destinations and sources. Every error names a JSON pointer and states the fix.
2. **Input checks (R7)**, per year: totals against components, net = gross − accumulated,
   total assets = total liabilities and equity, A.IX against item 21, splits against their
   aggregate. Exact comparison of decimals; a relation with a side missing is `not_checked`.
3. **Assignments**: each given aggregate to its destination (fixed, default, treatment or
   override), with origin `mapping` or `analyst`. A required treatment that is missing makes the
   dependent outputs `Partial::Missing` with the treatment pointer and the permitted
   destinations.
4. **Adjustments**, in the order given, per year: amount at most what remains in the source
   (`FM-E026` otherwise); source reduced, target increased, step recorded.
5. **Balance sheet (B.1)**, then the identity of R12, then `current_non_current`.
6. **Income statement (B.2)**: value of production, external costs, value added, EBITDA, other
   charges below EBITDA, operating profit, investing result, profit before financing and taxes,
   non-recurring result, financing result, profit before tax, net income; reconciliations with
   A − B. The identities of R19 (profit before tax = A − B ± C ± D, net income = item 21, apart
   from the lease difference of E4) and the reconciliations are internal invariants, `FM-E012`
   on a difference: they follow from the relations of R7, so they are not new relations in
   `checks`. B10 c larger than the B10 a to c group it belongs to is `FM-E026`.
7. **Reclassified form**: every total of Appendix B derivable from what is given; a given total
   that differs from its derived value is `FM-E026`.
8. **Changes (R23, R37 to R41)**: later minus earlier for each pair; missing on either side is
   not computed, with the entries of the year amounts (R38); the relation of R39.

Additions and subtractions of `rust_decimal` values are exact within 28 significant digits;
statutory amounts in currency units are far inside that range, and an overflow is `FM-E008`.
`Partial` keeps the missing pointers in a `BTreeSet`, so the order of `not_computed` is
deterministic (AC13).

## Test strategy
- **Reference** `scripts/reference_statements.py`: independent of the Rust code, written by the
  `test-engineer` from Appendices A to C and the requirements, 50 significant digits in a local
  `decimal` context (pattern of `scripts/reference_loans.py`). It builds its own best-effort
  logic from the requirements, so a defect in `Partial` is not mirrored. Extended in each pull
  request (balance sheet; income statement; changes).
- **Golden cases** `tests/golden/statements.reorganise/`, tolerance 0, each with its source
  (reference script, published example with edition and page, or anonymised practitioner case):
  - **Rule for the three pull requests**: a golden file is written once, in the pull request
    where every output it asserts exists; it asserts pointers of the blocks implemented there.
    Golden files are never edited afterwards (`tests/golden/` protection). The files named by
    AC1 to AC3, which assert both statements or changes, are written in the second and third
    pull requests; the first pull request uses its own files for the balance sheet.
  - Balance sheet (PR 1): AC1 (balance sheet part), AC2 `missing-treatment.yaml`, AC4 balance
    sheet relations, AC5, AC7 balance sheet kinds and overrides, AC12 subscribed capital unpaid
    and dividends declared.
  - Income statement (PR 2): AC1 `ordinary-aggregates.yaml` and `abridged-aggregates.yaml`, AC2
    `few-totals.yaml`, AC4 income statement relations, AC7 income statement kinds, AC10, AC11
    `write-downs.yaml` and the `operating` variant, AC12 `lease-restatement.yaml`.
  - Years and sources (PR 3): AC3 `reclassified.yaml`, AC6 `three-years.yaml` and
    `one-year-no-date.yaml`, AC14 published examples, the anonymised practitioner case.
- **Properties** (Rust, `proptest`, random valid inputs): AC7 (assigned amounts sum to their
  aggregate), AC8 (identity, no non-operating asset in invested capital, net financial position
  total), AC10 (layer identities), AC6 (sum of changes equals last minus first).
- **Unit tests**: AC13 (every convention when it applies, every error has a pointer, no boolean
  in the generated schema, two runs give identical output), exhaustiveness of `not_computed`
  for AC2 (golden files cannot assert the length of a list).
- **Contract tests** (Rust, through `registry::evaluate`): AC9; and
  `tests/contracts/statements.reorganise.yaml` for extreme amounts (`FM-E008`) and the date
  edge cases.
- **Python**: `python/tests/test_reference_statements.py` compares the engine with the reference
  on seeded random statements in both forms.

## Documentation
- Methodology page `docs/en/methods/statements-reorganise.md`: the two forms, best-effort rules,
  Appendices A to C as tables, the write-down rule and the `operating` option, which output
  feeds which method (R20), an example from a filed abridged statement, "Verified against".
  Grown in each pull request; nav entry in `zensical.toml` and row in `docs/en/methods/index.md`
  in the first.
- Concept page `docs/en/concepts/financial-statements.md` (PR 3).
- `docs/en/reference/errors.md` row for `FM-E026` (PR 1).
- `uv run just generate` for the schema snapshot and `docs/en/reference/methods.md`.
- Italian edition of every page through the `translator` agent, with the terms of the spec's
  "Terminology and sources" added to `i18n/glossary.yaml`.
- Python helper `python/fairmark/statements.py`: `reorganise(years, treatments=None,
  adjustments=None)`, passing amounts as strings; no default values beyond the engine's.
- Release note fragments: `changes/35.feature.md` (PR 1), one for #236, and
  `changes/36.feature.md` (PR 3).
- Commit scope `statements` in `scripts/conventions.py` and `docs/en/project/conventions.md`.

## Delivery in three pull requests
Each pull request leaves `uv run just check` green, keeps the method preview and is reviewed on
its own. The method is not released until the third is merged (`scripts/release.py ready`
checks the evidence of `specs/method-evidence.yaml`).

| Pull request | Content | Requirements | Closes | Tasks |
| --- | --- | --- | --- | --- |
| PR 1: input schema and balance sheet | Complete input schema; validation; best effort; checks; balance sheet in both forms; net financial position; bridge items; `current_non_current`; balance sheet adjustments; registry; Python helper; page and glossary for the balance sheet | R1 to R15, R22, R24 | #35 | T1 to T19 |
| PR 2: income statement | Layers of B.2; write-downs and the `operating` option; A5 and B14; non-recurring and investing adjustments; `lease` (both statements); reclassified income statement; reconciliations | R16 to R21 | #236 | T20 to T31 |
| PR 3: years, changes and independent sources | Changes between years with the additions of amendment I; mixed forms; synthetic golden cases from accredited sources (I3); version 4; concept page; final audit and review | R20 (amended), R23, R37 to R42; AC3, AC6, AC14 (amended), AC27 to AC34 | #36 | T32 to T41, T60 (see "Amendment I") |

**Behaviour between pull requests (unreleased).** After PR 1 the income statement inputs are
parsed, validated and checked (R3, R7), and the output has no income statement block; a
convention states that the reorganisation of the income statement is not implemented in this
build. An adjustment of an income statement kind (`investing`, `non_recurring`, `lease`) is
refused with `FM-E001` stating the same, never ignored. PR 2 removes both. Both states exist only
on main between merges and never in a release.

## Risks and alternatives
- **Size of the change.** Splitting by statement rather than by layer keeps each pull request
  near one area of the spec. Alternative rejected: one pull request (too large to review);
  registering the method only in PR 3 (no golden cases through the registry until the end, and
  the documentation coverage check could not run on PR 1 and PR 2).
- **Golden files across pull requests.** Pointers into a single `not_computed` list would shift
  when PR 2 adds outputs, and golden files cannot be edited. Per-block lists and the rule
  "written once, where every asserted output exists" remove the risk.
- **Schema snapshot across pull requests.** The input schema is completed in PR 1, so the hash
  in `schemas/index.json` does not change in PR 2 and PR 3; T27 and T37 check it.
- **Building blocks on main.** `MeasurementBasis`, the debt-like item type and
  `apply_defaults` are taken after the rebase; if their shape differs from what this plan
  assumes, the plan is updated before T9.
- **Exact checks on filed statements.** Statutory statements in euro units carry a rounding
  reserve in equity (art. 2423, V1); with it given as part of A.VI the checks reconcile exactly.
  A filing that does not balance is reported as `FM-E026`, by design (Decision 2).
- **Defaults in `apply_defaults`.** Mapping defaults depend on the parsed input; if the
  signature of `Method::apply_defaults` on main cannot express a default that depends on other
  fields, the plan is updated before T9, keeping one constant table for Appendix A.

## Amendments of 2026-11-09 (E1 to E7)
The fields of E1 and E2 are added to the reclassified income statement (an additive change of
version 1, recorded in `schemas/index.json`) and returned for statutory years; the relations
`value_added_total` and `operating_profit_total` join the reclassified checks. E3 waits for the
maintainer to extend the approval to the 18 golden cases on main that list the default of
`write_downs_of_receivables` (AGENTS.md); until then the default stays `investing`.

## Decisions of 2026-11-09, second set (golden approval, P1 to P5)
E3 and F1 are applied under the approval extended to 18 golden files on main (`expect_meta`
entries of `/treatments/write_downs_of_receivables` only; their own commit, with the trailer
`Numerical-change: none (...)`). P1 adds the treatment `write_downs_of_fixed_assets` (an
additive input change of version 1) with the default `operating`: B10 c joins depreciation and
amortisation below EBITDA; its input default is listed only when a statutory year gives B10 c,
as F1 does for B10 d. P3 moves restated lease liabilities into gross debt. P4 and P5 are
documentation. P2, approved on 2026-11-09 as proposed, adds the output
`income_from_operating_investments` and the optional `interest_cost` of `debt_like_provision`
(an additive input change of version 1); task T27c.

## Amendment H of 2026-12-19 (H1 to H3; issues #245, #251, #267)
Approved by the maintainer on 2026-12-19 (spec.md, History and R25 to R36). One pull request on
branch `feat/245-statements-amendments`, body `Closes #245`, `Closes #251`, `Closes #267`; tier
**Substantial** (contracts change: input and output schemas; no computed value of an existing
input changes, R34). Commit scopes, all existing in `scripts/conventions.py`: `statements` for
the method, `scripts` for the snapshot script, `schemas` for the regenerated snapshots, `specs`
for the spec.

### Design
- **Where the code goes.** No new module. `statements/input.rs`: the four "of which" lines of
  payables (R25), the variant `Adjustment::IntercompanyFinancing` with `Counterparty` (four
  values) and the existing `Maturity` (R26), `exchange_gains` and `exchange_losses` (R35),
  `hedging_derivative_assets_within_current_financial_assets` (R36), the root
  `net_financial_position_views` with an enumeration `NetFinancialPositionView` (one value,
  `esma`; R29); the doc comment of `amount` of the `non_recurring` kind states the signed rule
  (R28). `statements/validate.rs`: signs, `missing`, `enum`, `duplicate`. `statements/checks.rs`:
  the new relations, each listed only for a year that uses its input (R26, R35, R36, R34).
  `statements/balance_sheet.rs`: the intercompany move (source `PayablesRemainder` and the named
  line, destination gross debt), the hedging component of the composition, and the ESMA view.
  `statements/income_statement.rs`: the signed C17-bis rule and the parts of R35, in the existing
  loop of `adjustments` (what remains, checks), not beside it.
- **ESMA view in one place.** A new file `statements/esma.rs` builds `esma_view` from the
  components the balance sheet already computes (one internal tag per component naming its
  Appendix D line, set where the component is created), so the functional and ESMA views read
  the same amounts and cannot drift. It holds the constant table of Appendix D and the table of
  unverified placements (R30): an item in that table is never placed; the lines it could enter
  and the reconciliation are `not_applicable` for a year where it is not zero. Verifying a
  placement (T44) moves one row from the second table to the first; no other code changes.
- **Reconciliation.** The shape of the income statement reconciliations (R19) is reused; the
  identity `start` + Σ `lines` = `end` is an internal invariant, `FM-E012`.
- **Output.** `esma_view` is an `Option` skipped when not requested (R29, absent, not null);
  `NetFinancialPositionBlock` gains it. `not_separable` is a fixed list of two entries.
- **Reuse.** `Partial` for best effort line by line; `crate::num` add and sub; `Explain`; the
  `CustomRefusal` texts for the new refusals; no new error code.

### Schema changes
Additive, version 3 kept (R34): new optional input fields and one new member of the tagged
`oneOf` of `Adjustment`; new optional output field `esma_view`; new composition component and
destination value. `schemas/statements.reorganise/v3.json` and `v3.output.json` regenerated in
place; `schemas/index.json` keeps `current` 3 with new hashes. Prerequisite: the fix of
`scripts/schema_snapshots.py` (T43), without which the check reports the new `oneOf` member as
breaking.

### Test strategy
- **Reference first.** `scripts/reference_statements.py` is extended by the `test-engineer` from
  R25 to R36 and Appendix D, without reading the Rust code, before any engine change (T46).
- **Golden cases** (new files only; no file on `origin/main` is edited): AC15, AC16, AC18,
  AC19, AC25 (T47); AC20 to AC22, AC26 (T48). Golden cases that would need a placement of Open
  question 6 assert `not_applicable` with its reason while it is unverified (R30). If T44
  verifies a placement before these files reach main, they are written with the values; after
  that, a change needs the maintainer's approval of a golden change (AGENTS.md).
- **Existing results unchanged (R34, AC17, AC24).** A test runs every golden case of the method
  on `origin/main` and every seeded call of `python/tests/test_reference_statements.py` without
  the new inputs, and compares value, checks, `not_computed`, defaults and warnings with the
  base. Only two lines of `explain.conventions` may differ (R27, R28).
- **Properties** (Rust, `proptest`): AC17 (intercompany move), AC23 (ESMA identities, functional
  block identical with and without `esma` and with and without the hedging input).

### Review tier and audit
Substantial: one `code-reviewer` pass on the whole branch. The `numerical-auditor` is **not**
run: no computed value of an existing input can change (R34), which T49 tests directly. If that
test finds any difference for an existing input, work stops and the change goes through the
numerical-change path (its own approval, version bump, audit). The new values are verified by
the independent reference (T46) and are covered by the next scheduled audit of `main`.

### Risks
- **Unverified ESMA placements (Open question 6).** Mitigated by R30: no value depends on them,
  and the cases say so. T44 may close them during the pull request.
- **No published ESMA example yet (Open question 9).** The golden cases rest on the reference
  script and the hand figures of the spec; T45 adds the published case when the maintainer
  names it, without blocking the merge.
- **Snapshot script.** The fix must keep every other `oneOf` comparison as strict as today; its
  test covers an untagged `oneOf` (unchanged) and a tagged one (member added, removed, retagged).

## Amendment I of 2026-12-21 (changes between years; issue #36; version 4)
Approved by the maintainer on 2026-12-21 (spec.md, History, decisions I1 to I4; R23, R37 to
R42), in full: Open questions 12 to 15 were decided the same day (I5 to I8): the three changes
of non-operating assets, quasi-equity and debt-like items are returned; no detail of the net
financial position or of trade working capital; a difference between the years of a pair is
declared in K7 with no warning; T34 follows an Italian textbook with Koller et al. for the split.
One pull request on branch
`feat/36-statements-changes`, body `Closes #36`. Tier **Numerical change**: a method version is
bumped (AGENTS.md), so `code-reviewer` and `numerical-auditor` both run before merge (T41). No
computed value of an existing input changes (R42 item 3); the commit that sets the version
carries the trailer `Numerical-change: statements.reorganise v3 -> v4`, and the pull request is
labelled `numerical-change` only if a golden file on `origin/main` changes under R42 item 6, with
the maintainer's approval. Commit scopes, all existing: `statements` for the method and its
tests, `specs` for the spec, `schemas` for the snapshots, `docs` for the pages. #503 follows in
its own pull request on version 4 (R42 item 5).

### Design
- **Where the code goes.** The module `statements/changes.rs` (already in the module layout
  above) holds the whole amendment: the output type `YearChange`, one constant table of R37
  (field name, words for the explain step, accessor of the year amount, pointer suffix below
  `balance_sheet`), the pairing, the subtraction, the entries not computed of R38, the relation
  of R39, the steps and the conventions K1 to K7. A later field of R37 is one row of that table
  and one field of `YearChange`.
- **Output.** `ReorganiseOutput` gains `changes: Vec<YearChange>`, serialized always (never
  skipped), between `years` and `amounts_unit`. `YearChange` derives `Serialize` and
  `JsonSchema`, every amount `Option<Decimal>` serialized as null when not computed, with a doc
  comment stating its unit and the amount it is the change of; `from_date` and `to_date` are
  `Date` (never null: R23); `from_label` and `to_label` `Option<String>`.
- **Inputs of the module.** The finished `YearOutput`s in chronological order and, per year, the
  `NotComputedEntry` list of its balance sheet block before it becomes diagnostics. Today
  `years()` in `statements/mod.rs` converts those entries at once; it keeps them per year (keyed
  by their output pointer relative to the year) until `changes::compute` has read them, then
  converts both. No year computation changes, so R42 item 3 holds by construction.
- **Best effort (R38).** A change reads its two `Option<Decimal>`. With one null, it copies the
  entry of that amount; with two, it combines them as R38 item 2 says. A null without an entry
  is `FM-E012` (`Internal`). `reason` stays `None`, so `into_diagnostic` uses the reason of the
  code (I4). The combined `missing_any_of` uses `NotComputedEntry::missing` and `alternatives`
  as they are: the first set of the change is the union of the two first sets.
- **Relation (R39).** A `diagnostics::Check` with id
  `change_in_funds_invested_equals_change_in_sources`, `pointer` `/value/changes/<p>`, empty
  `pointers`, placed before the checks of the years by the pointer order of SPEC-0013 R9
  (decided on 2026-12-21). A difference is `FM-E012`.
- **Explain (R41).** Steps through `Explain::step`, after the loop over the years; year names
  through `year_name`; conventions through `Explain::convention` (K1 to K4 once per call, K5 to K7
  once per pair). K7 compares, for the two years of a pair, the set of `(kind, label)` of the
  adjustment entries of each year and the `treatment_overrides` of each year.
- **Version (R42).** `Reorganise::VERSION` becomes `"4"`; the module comment of
  `statements/mod.rs` no longer says that the changes come later. `uv run just generate` writes
  `schemas/statements.reorganise/v4.json` (content of `v3.json`), `v4.output.json` and the
  history entry; nothing else that another method shares (ADR 0020).
- **Reuse.** `crate::num` checked subtraction (`FM-E008`); `Explain`; `NotComputedEntry`;
  `diagnostics::Check`; `year_name`; no new building block, no new error variant.

### Schema changes
Input: none (R42 item 1). Output: additive, one field `changes` and its item type (R42 item 2).
Version 4, new snapshots; version 3 snapshots untouched; history entry `unreleased`.

### Test strategy
- **Reference first.** `scripts/reference_statements.py` is extended by the `test-engineer` from
  R23 and R37 to R41, without reading the Rust code (T32): pairs, changes, the entries not
  computed with the cross product and the precedence of R38, the relation of R39 and which
  conventions apply.
- **Golden cases** (new files only; none on `origin/main` is edited): AC6, AC27 to AC29 (T33);
  AC14 as amended (T34); AC34 (T35). Their inputs reuse inputs already on main, so their expected
  values are differences of expected values already audited.
- **Existing results unchanged (AC32).** A test runs every golden case of the method on
  `origin/main` and every seeded call of the Python reference test under version 4, and compares
  `value.years`, `value.amounts_unit`, `meta.defaults_applied` and the per-year diagnostics with
  version 3; it lists the golden files with two or more years that assert a count of
  `diagnostics.not_computed` or `diagnostics.checks` (R42 item 6). If any such count changes, work
  stops and the orchestrator asks the maintainer for that golden change.
- **Properties** (Rust, `proptest`): AC6 (sum over pairs; the identities of R37 item 3).
- **Unit and contract tests**: AC28 item 4, AC30, AC31; AC33 through `registry::evaluate`.

### Risks
- **Counts asserted by golden files.** Multi-year golden files that count `diagnostics` entries
  would change; mitigated by the scan of AC32 before any code (T36), and by the approval path of
  AGENTS.md if one is found.
- **Source of T34 not yet read.** I8 names the kind of source; T34 cannot cite it until its
  edition and page are recorded, which may delay T34, not the other tasks.
- **Version 4 shared with #503.** If a release ships between the two pull requests, #503 opens
  version 5 (R42 item 5); the release manager checks it.

## Amendment J of 2026-12-22 (a zero amount needs no maturity split; issue #503; version 4)
Written with the spec amendment at the orchestrator's request; approved by the maintainer on
2026-12-22 with Open questions 16 to 20 decided (spec.md); implementing in pull request #525,
ready for review. One pull request
on branch `feat/503-zero-debt-no-split`, body `Closes #503`. Tier **Numerical change**: the same
input of version 3 gives values where it gave none (R47 item 6), so `code-reviewer` and
`numerical-auditor` both run before merge, and the pull request is labelled `numerical-change`
(two golden files on `origin/main` change, each with the maintainer's yes). Commit scopes, all
existing: `specs`, `statements`, `schemas`, `docs`.

### Design
- **One helper for the nine splits.** The split is read in three places of
  `statements/balance_sheet.rs`: `Reader::beyond` (C.II, D, financial debt and shareholder
  loans), `Reader::beyond_or` (B, C, assets D, liabilities E) and `shares_of` (the parts of a
  split of shareholder loans). Each calls one private function,
  `beyond_one_year(split: WithMaturity, absent) -> Partial`, which returns the part beyond one
  year as given, zero when the amount is given as zero without it
  (`WithMaturity::zero_without_split`, in `statements/input.rs`), or `absent()` (the missing
  pointer, or the rule of R15) otherwise. No other copy of the rule exists, and a later split is
  one call. Every node with a split, the parts of a split of shareholder loans included
  (`ShareholderLoansPart`), gives its `WithMaturity` through the trait `Maturing`.
- **Conventions.** `statutory_conventions` states the convention of R46 in the order of the
  table of R43, and that of R15 only for a non-zero node without its split. It reads the
  shareholder loans from their resolved shares (`shares_of`), so the destination is decided in
  one place: the whole loans when their share is `financial_debt`, and each `financial_debt`
  part of a split whose amount is known. Year names through `year_name`.
- **Checks unchanged.** `statements/checks.rs` is not edited: the relations of R44 already
  return `FM-E026` when a given part exceeds a zero total and `not_checked` when the part is
  absent.
- **ESMA view.** `statements/esma.rs` reads the parts of the tagged components, so financial
  debt given as zero follows without change; the test of AC37 proves it. A zero shareholder loan
  has no row in the ESMA view already in version 4 (R30: `pieces` gives a loan of zero no
  piece), so nothing changes there for it and no convention is due.
- **Doc comments.** The nine `beyond_one_year` fields in `statements/input.rs` and the
  `current`, `non_current` fields of `NfpComponent` and of the net financial position in
  `statements/mod.rs` state the rule (R47 items 4 and 5); `uv run just generate` regenerates
  `v4.json` and `v4.output.json` in place.
- **Reuse.** `Partial`, `Component::split`, `Explain::convention`, `year_name`; no new error
  variant, reason code, check or building block.

### Schema changes
Input and output: descriptions only (R47 items 4 and 5); version 4 snapshots regenerated in
place while `history.json` lists version 4 `unreleased`; `v3.json` and `v3.output.json`
untouched. `test_version_4_snapshots_are_those_of_r42` compares `v3.json` and `v4.json`
without descriptions (AC41).

### Test strategy
- **Reference first.** `scripts/reference_statements.py` is extended by the `test-engineer` from
  R43 to R46, without reading the Rust code: the rule for the nine nodes, the conventions, the
  unchanged checks; self-tests with the hand figures of AC36 and AC37.
- **Golden cases** (new files only): AC36, AC37, AC38. The two files of R47 item 7 are changed by
  the orchestrator only after the maintainer's yes for each (AGENTS.md); until then the tests
  that read them fail by design, and the task that needs them waits.
- **Unit and property tests**: AC39 and AC40 in `crates/fairmark-core/tests/statements_v4.rs`.
- **Regression (AC41).** `python/tests/test_statements_regression.py` runs unchanged against its
  base; only its snapshot test is amended. A difference in the base is a stop, never a rewrite.

### Review tier and audit
Numerical change: one `code-reviewer` pass on the whole branch and the `numerical-auditor`
recomputing AC36 to AC38 and the two changed golden files from the reference and by hand, and
checking that no other golden file of the method changes (determinism and the search of R47
item 7). Both before merge.

### Risks
- **A release ships version 4 first.** Then R47 item 3 applies: version 5, its snapshots and its
  migration section; the release manager checks it before any release.
- **A seeded call reaches R43.** Unlikely (an exact zero drawn); if it happens, the regression
  test fails and the orchestrator reports it before anything else changes.
- **Conventions compared line by line.** The regression test compares conventions; no base input
  has a zero node without its split (search of 2026-12-22), so the replaced R15 conventions of
  R43 items 6 to 9 do not reach it.

## Amendment K of 2026-12-22 ("of which" parts of receivables and payables given as zero; issue #503; version 4)
New scope approved by the maintainer in chat on 2026-12-22, in the same pull request #525 and
tier as amendment J (Numerical change). No golden file on `origin/main` changes (R50 item 5).

### Design
- **One reading of the parts.** The trait `OfWhich` (`statements/input.rs`), implemented by
  `Receivables` and `Payables`, holds the one rule of R48: `zero_without` (the aggregate given
  as zero and the part not given), `of_which_amount` for an amount part (the trade parts) and
  `of_which` for a part with its split (financial debt, shareholder loans: a `WithMaturity` of
  total zero without its split, whose parts `beyond_one_year` of amendment J reads as zero).
  The balance sheet reads every part through it, and so does the convention of R8 in
  `statements/mod.rs`; no copy of the rule exists.
- **Checks unchanged.** `statements/checks.rs` reads the input as given: `payables_of_which`
  counts the parts given, and the relations of the parts beyond one year stay `not_checked` for a
  part not given (R49 item 3). The one change is the side of the aggregate of
  `shareholder_loans_split` for loans taken as zero, which names `payables/total` (R48 item 3).
- **Conventions.** `statutory_conventions` states the convention of R50 item 2 in the place of
  items 1 and 2 of the table of R43, and that of a trade part just after item 4 or 5; no
  assignment step for a part not given (R50 item 3).
- **Reuse.** `beyond_one_year`, `WithMaturity::zero_without_split`, `shares_of`, `Partial`; no
  new error variant, reason code, check or building block.

### Test strategy
- Reference first: `scripts/reference_statements.py` reads the parts through one rule
  (`zero_aggregate_without`, used by `of_which_node` and `of_which_part`) and lists the
  conventions of R50 (`zero_of_which_parts`); self-tests with the figures of AC42 to AC44 and
  AC46.
- Golden cases, new files only: AC42, AC43 and AC46. Rust unit tests of AC43 and AC44 in
  `crates/fairmark-core/tests/statements_v4.rs`; the random comparison of amendment J reaches
  R48 and compares the conventions of R50 (AC45).

## Decisions on the plan (maintainer, 2026-11-08)
1. Mapping defaults of Appendix A are listed in `meta.defaults_applied` with pointer,
   destination and reason, besides `assignments` and conventions (R8 clarified).
2. Month-end closings one year apart are consecutive, including 28 February 2023 followed by
   29 February 2024 (R2 clarified; AC6 `end-of-month-dates.yaml`).
3. `FM-E026` is free on main and kept.
4. Roadmap: the coordinator adds the task for PR 2 and retitles #35 and #36; `tasks.md` refers
   to the new task as "#236" until it is replaced.
