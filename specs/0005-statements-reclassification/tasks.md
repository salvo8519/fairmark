# SPEC-0005 — Tasks

Status: active (SPEC-0005 approved on 2026-11-08). Implementation starts after the rebase on
main (see `plan.md`, "Dependency on main").

Rules: test first; one task per commit; `[P]` tasks touch disjoint files and can run in
parallel; tick a task only when `just check` passes. Golden files are written once, in the pull
request where every output they assert exists (`plan.md`, "Test strategy").

## Project (before PR 1)
- [x] T1 Roadmap: the coordinator adds the task for PR 2 under epic #34 (referred to here as
  "#236", to be replaced with its number), retitles #35 and #36 and removes
  `needs-methodology` from #35; check that `python scripts/roadmap.py` passes
- [x] T2 Spec status `Implementing` when PR 1 opens

## PR 1: input schema and balance sheet (closes #35)

### Tests (write first, they must fail)
- [x] T3 Reference `scripts/reference_statements.py` (50 digits, local context), written by
  `test-engineer` from Appendices A.1, B.1, C and the requirements without reading the Rust
  code: validation, best effort, input checks, balance sheet, net financial position,
  `current_non_current`; self-tests [R2 to R15, R22]
- [x] T4 [P] Golden value cases `tests/golden/statements.reorganise/`:
  `balance-sheet-ordinary.yaml` and `balance-sheet-abridged.yaml` (same company, AC1 balance
  sheet part), `missing-treatment.yaml` (AC2), `treatment-once-three-years.yaml` and
  `override-financial-fixed-assets.yaml` (AC7), one file per balance sheet adjustment kind
  (`non_operating_asset`, `financial_receivable`, `operating_cash`, `accrued_interest`,
  `tax_instalments`, `non_current_trade_payables`, `debt_like_provision`, `dividends_declared`)
  (AC7), `subscribed-capital-unpaid.yaml` and `dividends-declared.yaml` (AC12),
  `leap-year-dates.yaml` (29 February 2024, 28 February 2025) and `end-of-month-dates.yaml`
  (28 February 2023, 29 February 2024 consecutive; AC6 date part), each asserting balance sheet
  outputs and the `meta.defaults_applied` entries of its defaults; source: T3
- [x] T5 [P] Golden error and not-checked cases: one `FM-E026` file per R7 relation of the
  statutory form and of the reclassified balance sheet, each with a passing twin that removes one
  side and asserts `not_checked` (AC4); every `FM-E001` and `FM-E009` case of AC5, and
  27 February 2023 followed by 29 February 2024 (`FM-E001`, AC6); an adjustment
  larger than its source (AC7) [R2, R3, R5, R7, R9, R10, R24]
- [x] T6 [P] Contract tests: Rust tests through `registry::evaluate` passing the returned net
  financial position, non-operating assets and debt-like items to `dcf.fcff`, and
  `current_non_current` to `ratios.liquidity` and `ratios.capital_structure` (AC9 balance sheet
  part); `tests/contracts/statements.reorganise.yaml` for extreme amounts (`FM-E008`)

### Implementation
- [x] T7 Error variant `FM-E026` `StatementsDoNotReconcile` (free on main), code test, row in
  `docs/en/reference/errors.md` [R7, R24]
- [x] T8 Commit scope `statements` in `scripts/conventions.py` and
  `docs/en/project/conventions.md`
- [x] T9 `statements/input.rs`: every input type of version 1, both forms and both statements,
  `Serialize + Deserialize + JsonSchema`, `deny_unknown_fields`, units on every field,
  enumerations only; one constant table for Appendix A; `Reorganise::apply_defaults` listing in
  `meta.defaults_applied` the default `write_downs_of_receivables` and every `default`
  destination applied to a given aggregate, with input pointer, destination and reason
  [R1 to R5, R8, R9, R10, R17 input, R24]
- [x] T10 `statements/partial.rs` and `statements/validate.rs`: `Partial` with missing pointers,
  `not_computed` per block, signs, forms, dates with the end-of-month rule, adjustment lists,
  overrides, permitted destinations [R2, R3, R6, R8 to R10]
- [x] T11 `statements/checks.rs`: the relations of R7 on the statutory inputs of both statements
  and on the reclassified balance sheet, `checks` output [R7]
- [x] T12 `statements/balance_sheet.rs`: assignments with origin, treatments, overrides, balance
  sheet adjustments, B.1 blocks, identity of R12, net financial position as
  `ratios::NetFinancialPosition` with composition and current and non-current parts, bridge items
  as `tv::Line` and the `dcf.fcff` debt-like type with `MeasurementBasis`, `current_non_current`,
  explain steps and conventions [R8 to R15, R22]
- [x] T13 Reclassified form for the balance sheet: totals derived by B.1, given against derived
  [R5]
- [x] T14 Property tests AC7 and AC8; unit tests AC13 for the balance sheet, including every
  balance sheet `default` destination in `meta.defaults_applied` and none for `fixed` ones;
  exhaustiveness of
  `not_computed` for `missing-treatment.yaml`; income statement kinds refused with `FM-E001`
  until PR 2 (`plan.md`, "Behaviour between pull requests")
- [x] T15 Registry line `statements::Reorganise` (preview); `uv run just generate` writes
  `schemas/statements.reorganise/v1.json`, `schemas/index.json`, `docs/en/reference/methods.md`
  [R1]

### Adapters and docs
- [x] T16 [P] Python helper `python/fairmark/statements.py` (`reorganise`), export, docstring
  with a runnable example; `python/tests/test_reference_statements.py` against T3 on seeded
  random balance sheets in both forms
- [x] T17 [P] Methodology page `docs/en/methods/statements-reorganise.md` (forms, best effort,
  A.1, B.1, balance sheet kinds of C, `FM-E026`), nav in `zensical.toml`, row in
  `docs/en/methods/index.md`; entry `"0005"` in `specs/method-evidence.yaml` (methods
  `[statements.reorganise]`, `numerical_audit: T41`, `code_review: T41`)
- [x] T18 [P] Glossary terms of the balance sheet in `i18n/glossary.yaml`; Italian edition by
  `translator`; release note `changes/35.feature.md`

### Verification
- [ ] T19 `code-reviewer` review of the PR 1 diff and `numerical-auditor` recomputation of the
  PR 1 golden cases from T3 and of determinism; findings applied

## PR 2: income statement (closes #236; part of #36)

### Tests (write first, they must fail)
- [x] T20 Reference: A.2, B.2, income statement adjustments, the `lease` double entry (R21),
  reconciliations (R19) and the reclassified income statement added to
  `scripts/reference_statements.py` [R16 to R21]
- [x] T21 [P] Golden cases: `ordinary-aggregates.yaml` and `abridged-aggregates.yaml` (AC1),
  `few-totals.yaml` (AC2), income statement relations with not-checked twins (AC4), one file per
  kind `investing`, `non_recurring`, `lease` (AC7), layer cases (AC10), `write-downs.yaml` and
  `write-downs-operating.yaml`, error `non_recurring` on D19 (AC11), `lease-restatement.yaml`
  (AC12); source: T20
- [x] T22 [P] Contract tests: `operating_profit` and `depreciation_and_amortisation` accepted as
  `FreeCashFlowLines` fields; `revenue`, `ebitda`, `net_income`, `purchases`,
  `invested_capital` accepted by the `ratios.*` groups; no `cost_of_sales` (AC9, R20)

### Implementation
- [x] T23 `statements/income_statement.rs` (R19 identities as internal invariants, `FM-E012`;
  plan step 6): assignments of A.2, layers of B.2, write-downs and the
  `operating` option, A5 and B14 core, `ebitda_definition`, reconciliations with A − B, checks
  of profit before tax and net income [R16 to R20]
- [x] T24 Adjustments `investing` and `non_recurring` (D18 and D19 refused); `lease` on both
  statements with its equity effect; removal of the PR 1 refusal [R18, R21]
- [x] T25 Reclassified form for the income statement [R5]
- [x] T26 Property tests AC10; unit tests AC11 and AC13 for the income statement, including the
  `default` destinations of A5, B14 and B10 d in `meta.defaults_applied`; exhaustiveness
  of `not_computed` for `few-totals.yaml`
- [x] T27 `uv run just generate`; `schemas/statements.reorganise/v1.json` changed only by the two
  additive fields deferred by D4 (`external_costs`, `other_charges_below_ebitda`), defined by E1
  and E2 of 2026-11-09
- [x] T27a Review round 1 (2026-11-09): E1, E2, E4 to E7; B10 c larger than its group is
  `FM-E026`; pointers of the items read; lease convention when B8 is missing;
  `related_non_operating_asset` reported; sources; reference and golden cases updated
- [x] T27b E3 (default `operating` for B10 d) and audit F1 (input default listed only when B10 d
  is given), under the approval of 2026-11-09 for 18 named golden files on main; P1 (B10 c
  operating by default), P3 (lease liability in gross debt), P4 and P5 (documentation)
- [x] T27c P2 (income and costs follow the classification of the related balance sheet item), as
  approved on 2026-11-09: C15 to `income_from_operating_investments` when B.III is `operating`;
  `interest_cost` on `debt_like_provision` of the employee severance indemnity; computability
  table of the income statement in spec.md
- [x] T27d Round 2 of 2026-11-09: A1 (AC11 rewritten), A2 (reclassified
  `income_from_operating_investments`), A3 (C15 waits only when given and not zero), A4 (write-down
  treatment defaults listed whenever a statutory year gives an income statement, golden approval
  for the files on main that give one, `expect_meta` only); corrections D1-IS (B10 c derived from
  the group), D2-IS (no operating investment without B.III), D3-IS (financing result without
  B9); spec text and schema descriptions (S1, S2); practice basis of D1, D2, M2 (S3)

### Adapters and docs
- [x] T28 [P] `python/tests/test_reference_statements.py` extended to income statements
- [x] T29 [P] Methodology page: A.2, B.2, write-down rule, R20 table "which output feeds which
  method"
- [x] T30 [P] Glossary terms of the income statement; Italian edition by `translator`; release
  note for #236

### Verification
- [ ] T31 `code-reviewer` review of the PR 2 diff and `numerical-auditor` recomputation of the
  PR 2 golden cases; findings applied

## PR 3: years, changes and independent sources (closes #36; amendment I, version 4)
Refreshed on 2026-12-21 for amendment I (spec.md, R23 rewritten, R37 to R42; plan.md,
"Amendment I"). Branch `feat/36-statements-changes`; tier Numerical change (version bumped).
Test first across tasks: T32 to T36 fail by design until T37; each is ticked when its own done
condition holds and `just lint` and `just check-generated` pass, and the full `just check` is the
condition of T41 (maintainer decision of 2026-12-16). Amendment I is fully approved (2026-12-21,
decisions I1 to I8).

### Tests (write first, they must fail)
- [x] T32 Reference `scripts/reference_statements.py`, by `test-engineer` without reading the
  Rust code: pairs in chronological order with dates and labels; the eleven changes of R37 as
  later − earlier of the year amounts; the entries not computed of R38 (copy of one side;
  precedence and cross product of both sides; `permitted` once per pointer); the relation of R39;
  which of K1 to K7 apply; self-tests with the hand figures of AC6, AC27 and AC29 item 3
  [R23, R37 to R41]
- [x] T33 [P] Golden cases, source T32 and the expected values on `origin/main` they difference:
  `three-years.yaml` and `one-year-no-date.yaml` (AC6); `changes-two-years.yaml` (AC27);
  `changes-best-effort.yaml`, `changes-choice-required.yaml`, `changes-year-without-form.yaml`
  (AC28 items 1 to 3); `reclassified.yaml` with the AC1 company (AC3), `changes-mixed-forms.yaml`,
  `changes-layouts.yaml`, `changes-adjustment-one-year.yaml` (AC29). New files only
- [x] T34 [P] Golden cases, one balance sheet and one income statement, from a synthetic example
  built on the structure of an accredited source, every number changed, re-derived by hand in
  the file and by T32, with edition and chapter or page (AC14 as amended by I3). Source of I8: an
  Italian textbook with a worked OIC reclassification, read and recorded with edition and page
  before the file cites it, with Koller et al. (V25) for the operating and financing split; does
  not wait for V27 or for a source supplied by the maintainer
- [x] T35 [P] Golden `synthetic-oic10-two-years.yaml` (AC34): a synthetic two-year company on the
  structure of OIC 10 (December 2016), Appendix A, Schema 1, every number changed and the balance
  sheets balanced; replaces the anonymised practitioner case (I3)
- [x] T36 Rust tests: property tests of AC6 (sums over pairs, identities of R37 item 3); unit
  tests of AC28 item 4, AC30 and AC31 (and the final AC13 for the method); contract test AC33;
  regression test AC32, which first lists the golden files on `origin/main` with two or more
  years that assert a count of `diagnostics.not_computed` or `diagnostics.checks` (if one would
  change, stop and report to the orchestrator for the maintainer's approval) [R20, R37 to R42]

### Implementation
- [x] T37 `statements/changes.rs` (new module, one table of R37) and `statements/mod.rs`:
  `YearChange` and `ReorganiseOutput.changes`; entries not computed of each year kept until the
  changes are computed; changes, entries of R38, relation of R39, steps and conventions K1 to K7
  (K7 by I7, no warning); `FM-E012` for the invariant and for a null without its entry;
  `VERSION` `"4"`; module comment updated. Commit trailer
  `Numerical-change: statements.reorganise v3 -> v4` [R23, R37 to R42]
- [x] T38 `uv run just generate`: `schemas/statements.reorganise/v4.json` (content of `v3.json`),
  `v4.output.json` (additive against `v3.output.json`), `history.json` with version 4
  `unreleased`; `v3.json` and `v3.output.json` unchanged; `scripts/schema_snapshots.py` green
  [R42]

- [x] T38a Audit of #519 (2026-12-21): F1, overrides of a pair compared by value (K7);
  F2, a change beyond the decimal range is `out_of_range`, never `FM-E008` (decided on
  2026-12-21: R37 item 2, R38 item 4, AC35); spec, reference, tests and pages
  [R37, R38, R40, R42]

### Adapters and docs
- [x] T39 [P] `python/tests/test_reference_statements.py` extended to several years, mixed forms
  and the changes, against T32 on seeded calls; Python helper docstring of `reorganise` mentions
  `changes`; concept page `docs/en/concepts/financial-statements.md`
- [x] T40 [P] Methodology page `docs/en/methods/statements-reorganise.md`: section "Changes
  between years", outputs, conventions, checks, R20 row, limitation of R40 item 4, "Method
  version: 4", "Verified against" (AC6, AC14, AC27 to AC29, AC34), sources of "Sources to verify"
  resolved or marked; `docs/en/reference/migration.md` section "`statements.reorganise` version
  4"; glossary entries of amendment I in `i18n/glossary.yaml`; release note `changes/36.feature.md`
  and `changes/it/36.feature.md`; Italian edition by `translator`; `uv run just i18n` clean

### Verification
- [x] T41 `uv run just check` green; independent `numerical-auditor` audit of every golden case
  of `statements.reorganise` and of determinism, and full `code-reviewer` review of the method;
  findings applied; every AC ticked in spec.md (AC27 to AC34 included); tier and the reasoning
  of R42 stated in the description of the PR 3 pull request. Done: promotion numerical audit by
  `numerical-auditor` and full code review by `code-reviewer` of 2026-12-23 on c17b4d2; final
  `numerical-auditor` audit and `code-reviewer` review of pull request #545 on 2026-12-24 (head
  5624b16); every finding fixed in pull request #545 (merged as 39f5479, amendment L, version
  5); gates of #545 green on 27b800c; every AC ticked; tier and the R42 reasoning in #519
- [ ] T60 Roadmap after the merge: #35, #36 and #236 done; `python scripts/roadmap.py render`
  (formerly T40)

## Amendment H of 2026-12-19: intercompany financing, exchange losses, ESMA view (closes #245, #251, #267)
Approved on 2026-12-19. One pull request, tier Substantial (`plan.md`, "Amendment H"). Test
first across tasks: T46 to T49 fail by design until T50 to T53; each of them is ticked when its
own done condition holds and `just lint` and `just check-generated` pass, and the full
`just check` is the condition of T58 (maintainer decision of 2026-12-16).

### Project and tooling
- [x] T42 Roadmap: #245, #251 and #267 carry `spec: "0005"` (already true on 2026-12-19); spec
  status line names the amendment as implementing when the pull request opens;
  `python scripts/roadmap.py check`
- [x] T43 `scripts/schema_snapshots.py`: a `oneOf` whose members are objects tagged by the same
  `const` property is compared as an enumeration of the tags (member added: additive; removed or
  retagged: breaking); every other comparison unchanged. Test first in
  `python/tests/scripts/`: untagged `oneOf` unchanged, tagged member added, removed and
  retagged (AC24) [R34]

### Verification of sources (do not block the merge; rule of R30)
- [x] T44 ESMA placements of Open question 6 (derivative liabilities, accrued interest,
  shareholder loans, tax instalments): closed on 2026-12-19 by the maintainer's decision, from
  ESMA32-382-1138 of 4 March 2021, section V.9, Guideline 39, paragraphs 175 to 189 (read on
  the ESMA site) and Consob, Richiamo di attenzione n. 5/21 of 29 April 2021: the text places
  interest-bearing debt in financial debt (180) and non-interest-bearing loans in K (183) and
  does not address the other three items, so the analyst declares the four placements in
  `esma_placements` (R30 as amended, Appendix D). The Italian row labels stay in English until
  the official Italian edition is verified (Open question 10); the numbering D.9 to D.11-bis
  stays to verify
- [ ] T45 Published ESMA example (Open question 9): the maintainer names an Italian issuer's
  prospectus or annual report with the ESMA table and its OIC accounts; the case is re-derived
  as a golden file with edition and page. Waits for the maintainer; not cited before it is
  verified

### Tests (write first, they must fail)
- [x] T46 Reference `scripts/reference_statements.py`, by `test-engineer` without reading the
  Rust code: R25 to R27 (lines, intercompany move, checks), R28 and R35 (signed C17-bis part,
  parts and their derivation), R29 to R33 and R36 (ESMA lines, `not_separable`, rule of
  unverified placements, reconciliation, hedging component); self-tests with the hand figures
  of AC15, AC18, AC20, AC21, AC25
- [x] T47 [P] Golden cases H1 and H2: `adjustment-intercompany-financing.yaml` (AC15), its error
  and not-checked cases (AC16), `non-recurring-exchange-loss.yaml` and its error cases (AC18,
  AC19), `non-recurring-exchange-loss-within-net-gain.yaml` and its derived and error cases
  (AC25); source: T46
- [x] T48 [P] Golden cases H3: `esma-view.yaml` (AC20), `esma-view-reconciling-items.yaml` and
  the intercompany and non-current trade payables case (AC21), the best-effort, unverified
  placement, reclassified, not-requested and `FM-E001` cases (AC22), the hedging error cases
  (AC26); source: T46
- [x] T49 Rust property tests AC17 and AC23; unit tests: every new convention when it applies,
  new checks listed only for a year that uses their input, `esma_view` absent when not
  requested; the regression test of R34 (every golden case on `origin/main` and every seeded
  reference call without the new inputs gives the same value, checks, `not_computed`, defaults
  and warnings) [R34]

### Implementation
- [x] T50 `statements/input.rs` and `statements/validate.rs`: the new input fields and the
  `intercompany_financing` variant with `Counterparty`, doc comments with units, `deny_unknown_fields`;
  the signed rule in the `amount` doc comment of `non_recurring`; refusals `sign`, `missing`,
  `enum`, `duplicate` [R25, R26, R28, R29, R35, R36]
- [x] T51 H1 in `statements/balance_sheet.rs` and `statements/checks.rs`: the move from the
  remainder of payables D and the named line to gross debt with its maturity, composition
  component, `adjustments_applied`, explain step and conventions, the payables convention, the
  checks of R25 and R26 [R25 to R27]
- [x] T52 H2 in `statements/income_statement.rs` and `statements/checks.rs`: signed C17-bis part
  checked by sign and size (R28) or against the parts (R35); derivation of the third of C17-bis,
  its step and convention; check `exchange_gains_and_losses_of_which`; the convention of E7
  replaced [R28, R35]
- [x] T53 H3 in new `statements/esma.rs` and `statements/balance_sheet.rs`: the hedging component
  (R36), the ESMA lines from tagged components, `not_separable`, best effort line by line, the
  table of unverified placements, the reconciliation with its internal invariant (`FM-E012`),
  explain steps and conventions; reclassified year `not_applicable` [R29 to R33, R36]
- [x] T54 `uv run just generate`: `schemas/statements.reorganise/v3.json` and `v3.output.json`
  regenerated, reported additive by the script of T43; `schemas/index.json` `current` 3;
  `docs/en/reference/methods.md` [R34]

### Adapters and docs
- [x] T55 [P] Python helper `python/fairmark/statements.py`: keyword `net_financial_position_views`
  passed through, docstring example; `python/tests/test_reference_statements.py` extended to the
  new inputs, kinds and the ESMA view on seeded calls
- [x] T56 [P] Methodology page `docs/en/methods/statements-reorganise.md`: limitations "Payables to
  group companies" (D6) and "Exchange differences" (E7) removed and replaced by the new rules;
  "Against the ESMA table" rewritten with the ESMA view, Appendix D, the reconciliation and the
  limits that remain (line B zero, E and F, I and J as sums, unverified placements); rows of
  inputs, adjustments, outputs, conventions, checks and errors; one example per issue;
  "Verified against"; `docs/en/reference/errors.md` situations under `FM-E001` and `FM-E026`;
  glossary entries (indebitamento finanziario netto and the line names) in `i18n/glossary.yaml`
- [x] T57 [P] Release note fragments `changes/245.feature.md`, `changes/251.feature.md`,
  `changes/267.feature.md`, written for analysts, each with its Italian translation in
  `changes/it/`; Italian edition of the pages of T56 by `translator`; `uv run just i18n` clean

### Verification
- [x] T58 `uv run just check` green; one `code-reviewer` pass on the whole branch, every finding
  fixed. No `numerical-auditor`: no computed value of an existing input changes (R34), proven by
  the regression test of T49; if it fails, stop and take the numerical-change path. Every AC15
  to AC26 ticked in spec.md; tier and this reasoning stated in the pull request
- [x] T59 Roadmap: #245, #251 and #267 done after the merge; `python scripts/roadmap.py render`

## Amendment J of 2026-12-22: a zero amount needs no maturity split (closes #503)
Approved by the maintainer on 2026-12-22 with Open questions 16 to 20 decided (spec.md);
implementing in pull request #525, ready for review. One pull request, tier Numerical change
(`plan.md`, "Amendment J"), branch
`feat/503-zero-debt-no-split`. Test first across tasks: T62 to T64 fail by design until T66;
each is ticked when its own done condition holds and `just lint` and `just check-generated`
pass, and the full `just check` is the condition of T71 (maintainer decision of 2026-12-16).

### Project
- [x] T61 Spec status line names amendment J as implementing when the pull request opens; roadmap
  task #503 keeps `spec: "0005"`; `python scripts/roadmap.py check`

### Tests (write first, they must fail)
- [x] T62 Reference `scripts/reference_statements.py`, by `test-engineer` without reading the Rust
  code: R43 for the nine nodes, the conventions of R46, the unchanged relations of R44;
  self-tests with the hand figures of AC36 and AC37; confirm the counts of R47 item 7 (44 to 40,
  52 unchanged) and report them to the orchestrator [R43 to R46]
- [x] T63 [P] Golden cases, new files only, source T62: `zero-shareholder-loans-without-split.yaml`
  (AC36, with the CNDCEC lines as the second source), `zero-financial-debt-esma-view.yaml`
  (AC37), the error cases of AC38 [R43, R44, R45]
- [x] T64 [P] Rust tests in `crates/fairmark-core/tests/statements_v4.rs`: unit tests of AC38
  (the functional entries of a non-zero debt without split) and AC39, properties of AC40; amend
  `test_version_4_snapshots_are_those_of_r42` as AC41 says [R43 to R47]
- [x] T65 Golden files on `origin/main` (R47 item 7): the orchestrator asks the maintainer for
  `synthetic-oic10-two-years.yaml` (count 44 to 40) and `synthetic-company-one-year.yaml` (comment,
  and the two expected values if approved), with the reason and the effect; on each yes, the
  orchestrator makes exactly that change with git and records the authorisation in the commit
  and the pull request. A subagent stops and reports instead

### Implementation
- [x] T66 `statements/balance_sheet.rs`: one helper, `beyond_one_year`, for the split read by
  `Reader::beyond`, `Reader::beyond_or` and `shares_of`; the conventions of R46 in place of those
  of R15 for a zero node; nothing else in the method changes. Commit trailer
  `Numerical-change: statements.reorganise v3 -> v4` [R43, R45, R46]
- [x] T67 Doc comments of the nine `beyond_one_year` inputs and of the `current`, `non_current`
  outputs; `uv run just generate`: `v4.json` and `v4.output.json` regenerated in place,
  `v3.json` and `v3.output.json` unchanged, `history.json` version 4 `unreleased`;
  `scripts/schema_snapshots.py` green [R47 items 4, 5]

### Adapters and docs
- [x] T68 [P] Methodology page `docs/en/methods/statements-reorganise.md` (best effort, inputs,
  conventions, net financial position) and `docs/en/reference/migration.md`, section
  "`statements.reorganise` version 4" (R47 item 8), by `docs-writer`; Italian edition by
  `translator`; `uv run just i18n` clean
- [x] T69 [P] Release note `changes/503.numerical.md` (type per Open question 20) and
  `changes/it/503.numerical.md`

### Verification
- [x] T70 `numerical-auditor`: independent recomputation of AC36 to AC38 and of the two golden
  files of T65; check that no other golden file of `statements.reorganise` changes and that two
  runs give identical output; findings fixed in the pull request
- [x] T71 `uv run just check` green; one `code-reviewer` pass on the whole branch, every finding
  fixed; every AC36 to AC41 ticked in spec.md; tier, the reasoning of R47 and the authorisations
  of T65 stated in the pull request
- [x] T72 Roadmap: task #503 set to `done` in this pull request, which closes the issue on merge
  (`Closes #503`); `python scripts/roadmap.py check` green

## Amendment K of 2026-12-22: "of which" parts of payables given as zero (#503)
New scope approved by the maintainer in chat on 2026-12-22, in pull request #525 with amendment J
(`plan.md`, "Amendment K"). Test first: T74 to T76 fail until T77.

- [x] T73 Spec: amendment K (R48 to R50, AC42 to AC45, Open question 21), with the search of
  golden files on `origin/main` (none changes); plan and tasks
- [x] T74 Reference `scripts/reference_statements.py`: `of_which_node`, `zero_payables_parts`,
  the convention of R50, the side of `shareholder_loans_split`; self-tests of AC42 to AC44
  [R48 to R50]
- [x] T75 [P] Golden cases, new files only, source T74: `zero-payables-without-financial-parts.yaml`
  (AC42), `error-zero-payables-financial-debt.yaml` (AC43) [R48, R49]
- [x] T76 [P] Rust tests in `crates/fairmark-core/tests/statements_v4.rs` (AC43, AC44) and the
  random comparison in `python/tests/test_reference_statements.py` (AC45) [R48 to R50]
- [x] T77 Engine: `Payables::of_which` and `Payables::zero_without` in `statements/input.rs`, read
  by `statements/balance_sheet.rs` and the convention of R8 in `statements/mod.rs`; the
  conventions of R50; doc comments of `financial_debt` and `shareholder_loans`; `uv run just
  generate`. Commit trailer `Numerical-change: statements.reorganise v3 -> v4` [R48 to R50]
- [x] T78 [P] Methodology page and migration section, English and Italian; release note
  `changes/503.numerical.md` and its Italian translation [R50 item 6]
- [x] T79 `uv run just check` green in pieces; every finding of the review and of the audit of
  amendment J fixed in the same push

### Decisions of 2026-12-22 on amendment K (R48 items 2 and 3, R50 item 3 confirmed; Open question 21)
- [x] T80 Spec: K4, R48 items 4 and 5, R49 and R50 for the trade parts, AC46 and AC47, Open
  question 21 closed; the search of golden files on `origin/main` (none changes); plan
- [x] T81 Reference: `zero_aggregate_without` for every "of which" part, `of_which_part` for the
  trade parts, the conventions in the order of the table of R43; self-tests of AC46 and of the
  refusals [R48 item 5, R49]
- [x] T82 [P] Golden `zero-receivables-and-payables-without-trade.yaml` (AC46); Rust tests of AC46
  and AC47; the random comparison reaches the trade parts (AC45)
- [x] T83 Engine: the trait `OfWhich` for `Receivables` and `Payables` replaces the methods of
  `Payables`; trade parts read through it; conventions; doc comments of the trade fields;
  `uv run just generate` [R48 item 5, R50]
- [x] T84 [P] Methodology page and migration section, English and Italian; release note and its
  translation; `uv run just check` green in pieces

## Amendment L of 2026-12-23: promotion review and audit (#543)
Approved by the maintainer on 2026-12-23 (decisions L1 to L5, spec "Amendment L"). Test first:
T86 to T88 fail until T89 to T93. The same author writes the engine and
`scripts/reference_statements.py` in this amendment, so the independent check is the promotion
audit's reference and the hand derivations of the golden files.

- [x] T85 Spec: amendment L (R51 to R62, AC48 to AC58), Open questions 9 and 10 closed, the
  superseded texts of R1, R10, R28, Interfaces and Appendix C rewritten, Status; tasks
- [x] T86 [P] Golden cases, new files only (AC49 to AC52, AC54), sources noted in each file
  [R52, R53, R54, R55, R57, R58]
- [x] T87 [P] Rust tests in `crates/fairmark-core/tests/statements_promotion.rs` and unit tests (AC48,
  AC51, AC53, AC55) [R51, R54, R56, R59]
- [x] T88 [P] Test of `scripts/method_status.py` for an open question (AC56) [R61]
- [x] T89 Engine, L1: no `default` keyword on the items taken as zero; conventions of R51
  instead of `meta.defaults_applied`; errors still never name them [R51]
- [x] T90 Engine, L2 and L3: statements not given leave every output of the statement null;
  C17-bis derived from its parts used in the layers and the relations [R52, R53]
- [x] T91 Engine, L5: every relation between totals and parts of every year checked before an
  error is returned, every input error of every year in one report [R54]
- [x] T92 Engine, findings: R55 (parts beyond one year without their total), R56 (missing
  source), R57 and R58 (labels, overrides without a form), R59 (enums), R60 (texts, grammar,
  references "SPEC-0014 Rnn", fix of the M1 error, pointers of the split parts),
  `dates::is_month_end` reused, `with_maturity!` built on `maturing!`, long functions split
  without behaviour change; `uv run just generate`. Commit trailer
  `Numerical-change: statements.reorganise v3 -> v4` (superseded by T99) [R51 to R60]
- [x] T93 `scripts/reference_statements.py` follows R51 to R55, so that the random comparison of
  `python/tests/test_reference_statements.py` holds [R51 to R55]
- [x] T94 [P] `scripts/method_status.py`: an open question is missing evidence [R61]
- [x] T95 [P] Methodology page, determinism concept, error reference and migration section,
  English and Italian; glossary; docstrings of `python/fairmark/statements.py`; release note
  `changes/543.numerical.md` and its Italian translation [R60, L1 to L5]
- [x] T96 Verification: every golden case and the audit's random comparison rerun after every fix
  round (AC57); the protected golden files whose expectations change listed for the maintainer,
  approved on 2026-12-24 and applied in commit 7d8073a; `uv run just check` green in pieces
- [x] T97 Regression test: the closed list of the changes of amendment L, written back before
  the comparison with the fixture, which is not rewritten; a test that a difference outside the
  list fails (maintainer decision of 2026-12-24) [AC57]
- [x] T98 The audit's reference in `scripts/audit/statements_reference.py`, with
  `python/tests/test_statements_audit_reference.py` on two ESMA golden cases (decision L4,
  2026-12-24) [AC58]
- [x] T99 Version 5 (L6, maintainer decision of 2026-12-24): `v4.json`, `v4.output.json` and the
  version 4 record of `history.json` restored as on `main`; `Method::VERSION` "5"; `uv run just
  generate`; snapshot tests of v4 against v3 and v5 against v4; migration sections of versions
  4 and 5 (version 4 never released, 0.1.0 from version 3 to version 5), page, release notes,
  English and Italian. Commit trailer `Numerical-change: statements.reorganise v4 -> v5` [R1,
  R51, R59, L6]
- [x] T100 Findings of the second round of #545: the reading of a separate line given without its
  total (M-1, R51 item 1) and the name of a year (R57), each with its test; the R56 convention
  naming what is missing (L-2); the R54 map of the regression test (AC57); the audit's request
  generator `scripts/audit/statements_requests.py` with the seeded comparison of
  `python/tests/test_statements_audit_reference.py` in the default suite (AC58); one function
  for an output of a statement not given; `balance_sheet::statutory`, `mod.rs::years` and
  `esma::statutory` split further without behaviour change [R51, R54, R56, R57, AC52, AC54,
  AC57, AC58]
- [x] T101 The 18 mutants that the advisory mutation run of 138b5d0 missed: tests of the source of
  a part of a C17-bis derived from its parts (negative, positive, zero and minus zero), of the
  interest cost check of two entries with and without B9, and of the pointers of the `FM-E026`
  of R12, each with its value derived by hand; the redundant guard of the interest cost check
  and the second test of a blank label removed, without behaviour change [R28, R51, R53,
  R57, D3-IS]

### Promotion (issue #550)
- [x] T102 Promotion of `statements.reorganise` (version 5) to available (ADR 0012), maintainer
  decision of 2026-12-24 on the evidence of T41: one line in `AVAILABLE` of
  `crates/fairmark-core/src/registry.rs`, issue #550

## Amendment of 2026-12-26 (issue #561)
- [x] T103 Tests first: AC59 [AC59]
- [x] T104 `Partial::sum` and the sums of the checks with `num::total`, the exact residuals of
  the adjustments, the convention; version 6; `uv run just generate` [R63]
- [x] T105 Methodology page, migration guide and release notes in English and Italian [R63]
- [x] T106 Maintainer decision of 2026-12-26: the identities with A − B on exact values (the exact
  value beside each sum, `Partial::Summed`), tests AC60 and the unit test of the statutory
  identity, the methodology page and the migration guide [R64, AC60]
- [x] T107 Numerical audit of pull request #570: every relation of `FM-E026` and the identity of
  R12 on exact values (`Side` and `Read` hold the exact sum of the amounts given; the exact
  remainder is `Partial::less`, one implementation), the refusal with the exact difference,
  tests AC61, the methodology page [R65, AC61]
- [x] T108 Maintainer decision of 2026-12-27: the rounding difference of net income and of the
  sources (`partial::tied_total`, one implementation), the two output fields, the step and the
  convention, the reference script, tests AC62, the pages, the glossary, the migration guide and
  the release notes [R66, AC62]
- [x] T109 Third round of pull request #570: the net financial position on exact values in both
  forms (`NetFinancialPosition::exact_total`), the amounts of a refusal as exact decimal text
  (`Exact::decimal_text`), the rounding difference in the reclassified form, the relation
  between years with its exact totals, the source of R66; tests of AC61 and AC62
  [R65, R66, AC61, AC62]
- [ ] T110 Fourth round of pull request #570: in the reclassified form a total that no decimal
  can show is held exactly until the relations are decided (`Checks::held`, `Partial::Beyond`),
  a refusal names the fields rounded on reading (`FairmarkError::rounded_on_reading`), a total of
  the sources given is shown as total funds invested and its step says so, `tied_total` refuses
  a target that differs (`FM-E012`); tests of AC61 and AC62 for the totals given
  [R65, R66, AC61, AC62]
