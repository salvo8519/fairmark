# SPEC-0003 — Plan

## Design
- One module, `coc.rs`, with five methods. All formulas are rational, so results are exact to
  28 significant digits and golden cases use closed forms written out in the file, checkable by
  hand (tolerance zero where the value terminates).
- `BetaFormula` carries the leverage factor ((1 − t) D/E for Hamada, D/E for Harris-Pringle) and
  both directions, so relevering and unlevering share one definition and round-trip exactly.
- `coc.cost_of_equity` accepts either a levered beta or an unlevered beta to relever, so an
  agent can go from comparables to the cost of equity in two calls (`coc.beta_peers`, then
  `coc.cost_of_equity`) without computing anything itself.
- Mutually exclusive inputs (levered beta or relever; pre-tax rate or rate plus spread; D/E or
  D/V) are validated explicitly: both or neither is `FM-E001`.
- Defaults (premia 0, country exposure 1, debt beta 0) are documented in the schema and
  reported as "(default)" in `explain.conventions`.

## Schema changes
Additive: five new method schemas.

## Risks
- Analysts may expect the WACC to accept market-value weights computed from prices: out of
  scope; weights are target weights given as D/E or D/V.

## Amendment of 2026-12-29 (issue #577): plan

For the amendment of the same date in `spec.md`, approved by the maintainer on 2026-12-29 with
the decisions recorded there.

### Design
- **One definition of the declarations.** In `coc.rs`: the enums `RatioBasis` (`market_value`,
  `book_value`), `CapitalStructureReference` (six values) and `DebtDefinition` (`gross`,
  `net`), each value with a doc comment (the schema descriptions of R11). The fields keep their
  decided names (`weight_basis` in `coc.wacc`, `debt_to_equity_basis` elsewhere, decision Q10)
  through serde names on the input types; the enum type is one. One function checks a
  declaration set into the `Found` of the method (the justification of R12, the
  `prescribed_reference` of R13: trimmed, blank as absent where required; any text refused with
  `requires` where the declaration does not use it), given the pointer prefix of the set
  (empty or `/relever`) and the name of its basis field; one function writes the conventions
  of R14 and raises `FM-W023` through the warning API of `diagnostics.rs`. The four methods call
  the same two functions; no copy per method. The justification check reuses the pattern of
  `specific_risk_justification`; if the two can share one helper without changing the existing
  messages, they do.
- **Unused fields of `coc.cost_of_equity`.** `check_cost_of_equity` adds the two `requires`
  checks of R13a to its `Found`; the convention "specific risk justification given with a zero
  premium (recorded, not used)" is removed from version 4, since that input is now refused.
- **One reason per condition.** `Reason::Requires` for every field the choice made does not use
  (justification, `prescribed_reference`, the fields of the other procedure, the companions of
  R13a); `Reason::Conflict` only for two forms of one value.
- **Where the set lives.** At the input root of `coc.wacc`, `coc.beta_relever` and
  `coc.beta_peers` (ADR 0014 G6: flat); inside `Relever` in `coc.cost_of_equity`, required
  when `relever` is given.
- **Declarations never reach the arithmetic.** The compute paths take the same arguments as
  in version 3; the declarations are read only by the check and the convention writer. AC9
  then holds by construction and its property test guards it.
- **Peer procedure.** `PeerProcedure` (two values) and `SectorDebtToEquityMeasure` (two
  values, `aggregate` and `median`). `beta_peers` splits into one shared head (conventions,
  debt beta, the levered-beta statistics, both procedures) and two arms; the relevering at the
  target is one shared tail. The median of R10 becomes one private function over a sorted
  slice, used for the unlevered betas, the levered betas and the D/E (today it is written
  inline once); the mean of the betas likewise (`num::total` then `div`). The D/E of a
  comparable given as amounts is `quotient` of the two
  exact values, rounded once.
- **Not computed.** The outputs of the other procedure are `Option` in the output type and are
  listed with `reason_code` `not_applicable` through `not_computed.rs`, as the existing methods
  that report `not_applicable` do.
- **Checks.** `check_beta_peers` keeps its order and adds, per comparable, the form of the D/E
  (ratio or amounts) and the tax rate against `procedure`, then the sector fields against
  `procedure` (refused in the other procedure, decision Q4), each through `Found` (ADR 0014 G5:
  every error, canonical order; a check that depends on a refused `procedure` is skipped).
- **Codes.** `FM-W023` is one line in `warning_codes!` (`diagnostics.rs`), its entry in
  `codes.rs` (methods, root, fix, `added_in` 0.1.0), and the counts of the catalogue tests;
  `FM-W018` gains `coc.beta_peers` from the amount annotation of `debt` and `equity`.
- **Reference script.** `scripts/reference_coc.py` gains `aggregate_then_unlever` with Python
  `fractions` and the same "rounded once from the value shown" rule, written from R17 only.

### Schema changes
Breaking, four methods, version 4 (R20): new required input fields (at the root, or inside
`relever` in `coc.cost_of_equity`); `coc.beta_peers` also conditional comparable fields and
nullable output fields. Additive inside version 4: the new output fields of `coc.beta_peers`.
Snapshots of versions 1 to 3 untouched; `uv run just generate` writes `v4.json`,
`v4.output.json` and the history.

### Risks
- **Golden inputs.** The 20 golden files of the spec's migration section are authorised for an
  input-only change (2026-12-29); until T12 applies it, their runs fail on version 4 by
  construction, so T12 comes before the core tasks are ticked.
- **Codes.** `FM-W023` is this amendment's by the maintainer's assignment; #580 takes
  `FM-W024`. A rebase checks that `main` has not changed the catalogue meanwhile.
- **Downstream clients.** A version 3 request is refused by version 4; the migration guide and
  the fix of each `FM-E001` must say exactly which field to add.
- **Sourced statements only.** Items 7 and 8 of R21 are verified (D-CH8 printed pp. 42, 39,
  56) and go on the pages through T18a in the source's words; procedure 1 is presented without
  a source claim (R21 item 9); the review checks both (AC22).
- **Promotion checker.** The four methods stay `available` during the work: the spec must not
  gain `- [ ]` items or an open-question section (`scripts/method_status.py`).
