# SPEC-0014 — Tasks

Status: active (SPEC-0014 approved on 2026-11-28, amended the same day by decision 20 of the
spec). Issues #352, #266, #263. Plan: `plan.md`; the maintainer's answers to its open points are
in its section "Decisions of 2026-11-28", cited below as "decision P<n>".

Rules: test first (a test task is committed failing, or shown to fail on a mutation when the
property already holds, before the task that makes it pass); one task per commit; `[P]` tasks
touch files disjoint from every other task open at the same time and can run in parallel; tick a
task only when `uv run just check` passes. At most three agents at once: one per lane.

Gates:

- **G0, before PR 2 is opened.** Issue references follow decision P15: PR 1 closes #352, PR 2
  references #266, PR 3 closes #266, PR 4 closes #263 and references #352 and #266; no new issue.
  Read the body rule of `scripts/conventions.py` first: if it requires `Closes #<issue>`, ask the
  maintainer how PR 2 passes it before opening it.
- **G1, golden files.** No golden file is edited before the maintainer has approved, by name, the
  list of `golden-impact.md` produced by T1 (decision 15 of the spec). If `main` gains or changes
  a golden file after the approval, T1 `golden` runs again; a different list is approved again.
- **Snapshots.** PRs 1 to 3 change no method or envelope snapshot: their verification task shows
  that `git diff origin/main -- schemas/` holds only `schemas/codes/` (PR 1) or nothing (PRs 2
  and 3). The single version bump is T35, the second commit of PR 4.

## PR 1 — `feat(errors): one code catalogue, exposed on every channel` (closes #352)
Branch `feat/352-code-catalogue`. Tier: Substantial. Lanes, after T4:
A core (`crates/fairmark-core/src/codes.rs`, `error.rs`, `diagnostics.rs`, `lib.rs`,
`crates/fairmark-core/tests/`); B adapters (`crates/fairmark-cli/`, `crates/fairmark-py/`,
`python/fairmark/`, `python/tests/test_codes_channels.py`, `AGENTS.md`); C generation and
documentation (`scripts/`, `schemas/codes/`, `i18n/`, `docs/`, `justfile`, `changes/`).

### Preparation
- [x] T1 `scripts/contract_window.py` (read-only) with `inventory`, `golden` and `values`, run on
  `main`; commits `inventory.md` (with the candidate amount fields of every method, from the unit
  stated in each decimal field's description), `golden-impact.md`, `golden-impact.json` and
  `values-before.json` in this folder. Any row of the R30 table the script does not confirm, any
  field where `null` means something other than "not given" outside the statements `amounts`,
  and any golden file of categories 4 to 6 of the plan are reported to the maintainer before T2
  [R6, R7, R29, R30; decision 15; Numerical change points 1 to 3]

### Tests (lane A)
- [x] T2 Catalogue tests in `codes.rs`: one entry per `FairmarkError` variant (exhaustive
  helper) and per warning declaration, no entry without one, identical codes, order by code,
  `Every` for `FM-E001`, `FM-W001` and `FM-W017` [R9, R10, R11; AC7]
- [x] T3 Response tests: `codes()` without filter, by kind, by code; `FM-E999` gives `FM-E028`,
  `reason` `enum`, every known code in `expected`, `pointer` `null`; an unknown `kind` gives
  `FM-E001` `enum` with `["error", "warning"]` (decision P4) [R15, R16; AC10]

### Implementation (lane A)
- [x] T4 `codes.rs`: `CodeEntry`, `CodeKind`, `Methods`, the table of the 44 codes (`added_in`
  `0.1.0-alpha.1`, decision P6), `codes()`; `FairmarkError::UnknownCode` (`FM-E028`, `added_in`
  the milestone's release); exports in `lib.rs` [R9, R10, R15, R16]
- [x] T5 Coverage test `crates/fairmark-core/tests/codes_coverage.rs` over golden inputs,
  contract cases and the spec's fixtures (decision P8), and the `unobserved` reasons of the
  table [R11; AC8]

### Adapters (lane B, after T4)
- [x] T6 Cross-channel test `python/tests/test_codes_channels.py`, failing: CLI, `fairmark.codes`,
  MCP tool, the four MCP resource URIs (decision P5), function-calling tool, each without filter,
  by kind, by code and with `FM-E999`; canonical JSON identical [R12 to R16; AC9, AC10]
- [x] T7 [P] CLI `fairmark codes [--errors | --warnings] [CODE]` and its tests in
  `crates/fairmark-cli/tests/` [R12]
- [x] T8 [P] PyO3 `codes(arguments_json)` and `codes_request_schema()` (as built: the engine
  reads the filters of every channel, review of PR 1); `fairmark.codes` in `_core.py` and
  `__init__.py`; `AGENTS.md` repository map (PyO3 functions) [R13]
- [x] T9 Function-calling `fairmark_codes` in every builder and in `dispatch`, listed whatever
  `areas` selects (decision P14); MCP tool and resources in `mcp_server.py` [R14]

### Generation and documentation (lane C, after T4)
- [x] T10 [P] `schemas/codes/v1.json`: `codes::CODES_SCHEMA_VERSION`, entry `codes` in
  `scripts/schema_snapshots.py` (write, check, diff, stamp), test that the enums equal the
  catalogue; `uv run just generate` [R18; AC12 in part]
- [x] T11 [P] `scripts/codes_reference.py`: generated regions of the "Codes" and "Catalogue"
  tables in `docs/en/reference/errors.md`, `warnings.md` and their Italian editions, with
  `i18n/codes.it.yaml`, without the "Message pattern" column (decision P7); check mode in
  `scripts/docs_sync.py`; completeness of `i18n/codes.it.yaml` in `scripts/i18n.py check`;
  `just generate` runs it; the hand-maintained catalogue test of SPEC-0012 R16 replaced [R17;
  AC11]
- [x] T12 Prose: catalogue channels in `errors.md` and `warnings.md` ("How the catalogue is
  kept"), the CLI, Python, MCP and function-calling references, `skills/fairmark/SKILL.md`;
  release fragment; Italian edition through `/translate` [R12 to R17]

### Verification
- [x] T13 `uv run just check`, `uv run just docs`; `schemas/` differs from `main` only by
  `schemas/codes/`; `contract_window.py compare` identical to `values-before.json`; one
  `code-reviewer` pass, every finding fixed; AC7 to AC11 ticked in `spec.md`

## PR 2 — `feat(schemas): null equals absent, one number grammar, floats warned on every channel` (references #266)
Branch `feat/266-null-grammar-floats`, after PR 1 is merged and G0. Tier: Substantial. Lanes:
A core (`crates/fairmark-core/src/reading.rs`, `registry.rs`, `diagnostics.rs`, `codes.rs`, and
the input types of every theme module for the amount marks); B Python (`python/fairmark/_core.py`,
`tools.py`, `python/tests/test_floats.py`, `test_golden.py`, `test_golden_conformance.py`);
C documentation (`docs/`, `i18n/`, `changes/`).

### Tests
- [x] T14 [P] Lane A, `registry.rs` tests: each optional field of every golden input set to
  `null` gives the envelope of the input without the key, defaults applied included; equal
  `meta.input_hash`; a required field `null` is `FM-E001` `missing` at its pointer; a `null`
  array element is `type` at its pointer in every method with an array input except
  `statements.reorganise` v2 (decision P11) [R1 to R5; AC1 to AC4]
- [x] T15 Lane A, `registry.rs` tests of the amount classification: every decimal field whose
  description states a currency amount is marked `x-fairmark-unit: "amount"` in the internal
  input schema and no other field is; the published `input_schema` carries no mark until PR 4
  [R29; AC34 in part]
- [x] T16 Lane A, `reading.rs` tests: `"1.000,5"` and `"1.000.000"` are `type` with a fix naming
  `number_format` `it`; `"12.500"` and `"1.000"` read as 12.5 and 1 with `FM-W018` at their
  pointer, in a statements amount and in an amount field of another method, under `/base_input`
  in an analysis, not for the variable of a goal seek; `"1.150"` as a beta, `"8.500"` as a
  multiple, `"1.025"` as a rate, `"0.095"`, `"1.5"`, `"12.5000"` and the JSON number `12.500`
  raise nothing; over the golden inputs, FM-W018 only at marked fields [R28, R29; AC20, AC34 in
  part]
- [x] T17 [P] Lane B, `python/tests/test_floats.py`: a nested float and an array element through
  `fairmark.run`, `fairmark.run_json` and a helper raise one `FM-W017` at their pointer; `int`,
  `Decimal` and `str` raise nothing; same `value` and `meta.input_hash` as the shortest decimal
  text; identical warnings and conventions through the SDK, function calling, MCP and LangChain
  [R33; AC22 to AC25]

### Implementation
- [x] T18 [P] Lane B: the Python golden runner loads YAML decimals as `Decimal`; the order rule
  of `test_golden_conformance.py` places `FM-W018` after `FM-W001` and before `FM-W017`
  (decision P9). No golden file changes [R29, R33]
- [x] T19 Lane A: `reading::normalise`, one pass for `Source::Caller`: `null` members of
  properties not required removed at every depth, `base_input` with the schema of its method; a
  required `null` reported as `missing`; `plain_exponents` folded into the pass [R1 to R5]
- [x] T20 Lane A: the amount marks, `#[schemars(extend("x-fairmark-unit" = "amount"))]` on every
  amount field of the list reviewed in T1; `reading::is_amount`; `registry::published()` removing
  the marks from the published input schema; `schemas/` unchanged [R29; AC34 in part]
- [x] T21 Lane A: the fix of R28 in `grammar_error`; `FM-W018` declared in `diagnostics.rs`, its
  catalogue entry in `codes.rs`, emitted by `registry::read_findings` beside `FM-W001` at amount
  fields only, in the order of decision P9 [R28, R29]
- [x] T22 Lane B: `float_pointers` moved to `_core.py`; `_run_text` passes the pointers of every
  float of a mapping input, merged with `binary_floats`; `tools.dispatch` reuses it [R33]

### Documentation (lane C, after T21 and T22)
- [x] T23 `warnings.md`: "Floats and the limit of FM-W017" rewritten, order of the warnings,
  generated `FM-W017` and `FM-W018` rows (FM-W018: amount fields only); `errors.md`: required
  `null`, comma and several points; release fragments (null, floats, FM-W018 on amounts);
  `/translate` [R3, R28, R29, R33]

### Verification
- [x] T24 `uv run just check`, `uv run just docs`; `schemas/` identical to `main`;
  `contract_window.py compare`: identical values, diagnostics differ only as T1 predicted; one
  `code-reviewer` pass, every finding fixed; AC1 to AC4 (outside statements), AC22 to AC25
  ticked; AC20 and AC34 in part (the rewritten value of AC20 and `number_format` come with PR 3)

## PR 3 — `feat(schemas): declared number format through every channel` (closes #266)
Branch `feat/266-number-format`, after PR 2 is merged. Tier: Substantial. Lanes: A core
(`crates/fairmark-core/src/number_format.rs`, `reading.rs`, `registry.rs`, `lib.rs`);
B adapters (`crates/fairmark-cli/`, `crates/fairmark-py/`, `python/fairmark/`,
`python/tests/test_number_grammar.py`, `test_number_format_channels.py`, `test_tools.py`,
`AGENTS.md`); C documentation.

### Tests
- [x] T25 Lane A, `number_format.rs` and `registry.rs` tests: the Italian corpus of AC26 read
  without warning and the refusals with a fix; `fr` is `FM-E001` `enum`, `pointer` `null`,
  `expected` `["standard", "it"]`; JSON numbers under `it` read as under `standard`; every golden
  input rewritten in the Italian grammar gives the same `value` and `meta.input_hash` under `it`;
  no FM-W018 under `it`; the fix of R28 carries the rewritten value; `is_decimal_text` equals
  `DECIMAL_PATTERN` on the corpus and on generated strings [R7, R8, R28, R34, R35, R37; AC26,
  AC27 and AC28 except `meta.number_format`, AC29 core]
- [x] T26 [P] Lane B, `python/tests/test_number_grammar.py`: the AC6 corpus checked with a JSON
  Schema validator against the engine's pattern and through the core, CLI, MCP and function
  calling, same verdict; the Italian pattern of AC31 [R7, R8, R35; AC6, AC31 in part]
- [x] T27 [P] Lane B, `test_number_format_channels.py` and `test_tools.py`: AC29 on every
  channel; AC30 with `standard` and `it` (stdio and HTTP for MCP); full tool profile with the
  pattern of the format, portable profile without pattern and with the format in the tool and
  field descriptions (decision P12); no `number_format` argument; `dispatch` and `toolset` bound
  to the format (decision P13) [R34, R38; AC29, AC30, AC31 to AC33]

### Implementation
- [x] T28 Lane A: `number_format.rs` (`NumberFormat`, `DECIMAL_PATTERN` and the Italian pattern,
  `to_standard`, `from_option`, `number_formats()`); `RunOptions::new`; step 4 of `normalise`;
  the Italian refusal and the rewritten value in fixes; the convention line [R7, R8, R28, R34,
  R35, R37]
- [x] T29 [P] Lane B: CLI `--number-format` on `run`, passed as text to the core [R34]
- [x] T30 [P] Lane B: PyO3 `run(..., number_format=None)` and `number_formats()`; Python `run`,
  `run_json` and every helper through `_run_text`; `_DECIMAL_PATTERNS` read from the engine;
  `AGENTS.md` repository map [R7, R34]
- [x] T31 Lane B, after T30: tool builders and LangChain take `number_format`; patterns and
  descriptions from `number_formats()`, the copy `tools.DECIMAL_PATTERN` removed; portable
  profile per decision P12; `dispatch` keyword and `toolset` (decision P13); MCP
  `--number-format` in stdio and HTTP [R7, R38]

### Documentation (lane C, after T28)
- [x] T32 `docs/en/reference/number-formats.md` and nav entry (FM-W018 on amount fields); the
  CLI, Python, function-calling and MCP references; release fragment; Italian edition through
  `/translate`, glossary terms [R29, R34 to R38]

### Verification
- [x] T33 `uv run just check`, `uv run just docs`; `schemas/` identical to `main`;
  `contract_window.py compare` identical; one `code-reviewer` pass, every finding fixed; AC6,
  AC26, AC29 to AC33 ticked, AC27 and AC28 in part

## PR 4 — `feat(statements)!: statements v3 and the contract window version bump` (closes #263, references #352 and #266)
Branch `feat/263-statements-v3-window`, after PR 3 is merged and G1 approved. Tier: numerical
change (decision P16): `code-reviewer` and `numerical-auditor` before merge. T34 and T35 first,
alone; then three lanes: V versioning and schema (`crates/fairmark-core/src/schema.rs`,
`registry.rs`, `reading.rs`, `explain.rs`, `diagnostics.rs`, `error.rs`, `analysis/`,
`crates/fairmark-cli/`, `python/fairmark/_core.py`, `python/fairmark/tools.py`,
`python/tests/test_schema_contract.py`); S statements (`crates/fairmark-core/src/statements/`,
`python/fairmark/statements.py`, `tests/golden/statements.reorganise/`, statements cases of
`tests/contracts/`); D documentation (`docs/`, `i18n/`, `changes/`). Generated files (`schemas/`,
`docs/en/reference/methods.md`, `python/fairmark/tool_examples.json`) are regenerated after every
rebase, never merged by hand.

### The bump
- [x] T34 `scripts/contract_window.py versions` (AC21: one new version for each method of the R30
  table, none for `dates.schedule` and `dates.year_fraction`, envelope 1 to 2, `codes` at 1) and
  its test, failing against `main` [R30, R31; AC21]
- [x] T35 One mechanical commit: the `VERSION` constant of the 42 methods of the R30 table
  (`statements.reorganise` "3" included) and `ENVELOPE_VERSION = 2`; `uv run just generate`
  writes `v<N+1>.json`, `v<N+1>.output.json`, `envelope/v2.json` and the index; unit tests that
  pin a version updated; commit body with one `Breaking-change:` line per method [R30, R31; AC21]

### Lane V
- [x] T36 Tests, failing: every property not required admits `null` and every default is a
  non-`null` `default` keyword (statements items taken as zero included, decision P18); every
  amount field carries `x-fairmark-unit: "amount"` in the published schemas and no other field
  does; code patterns and the `x-fairmark-codes` annotation in envelope v2 and in
  `analysis.sensitivity` v3 and `analysis.scenarios` v3; `codes/v1.json` lists every code and
  nothing else; `meta.number_format` `standard` without the option and `it` with it;
  `meta.envelope_version` 2 [R6, R18, R29, R31, R36; AC5, AC12, AC28, AC34]
- [x] T37 `schema.rs`: `schema::input`, `output`, `result`; transforms for the G7 pattern from
  `number_format::DECIMAL_PATTERN`, nullable properties not required, no `null` defaults;
  `published()` stops removing `x-fairmark-unit`; `registry` and `reading` share one generator
  and one cache; `is_decimal` on the constant; test that every method with a decimal field has
  one recognised; full tool profile keeps the mark, portable profile removes it; `uv run just
  generate` [R6, R7, R8, R29]
- [x] T38 Code constraints on `WarningCode`, the error report `code` and the analysis cells
  (annotation `x-fairmark-codes`, decision P3); `Meta.number_format`; CLI `verify` re-runs with
  the saved `meta.number_format` (decision P17); AC27, AC30 and AC32 extended to
  `meta.number_format`; `uv run just generate` [R18, R31, R34, R36, R37; AC12, AC27, AC28, AC30,
  AC32]

### Lane S
- [x] T39 [P] Tests, failing: undated year among several is `missing`, a single undated year
  accepted; permutations of a dated input give the same `value` but `input_pointer` and the order
  line; equal dates `conflict`; flat adjustments, unknown date `enum` with the year dates,
  repeated entry `duplicate`; shorthand and `{"total": ...}` give the same envelope and hash, an
  error about the total names the node; each `amounts_unit` gives the same numbers, echoed;
  reclassified block computed, or `not_computed` with `missing_input`; schema default
  `operating` for both treatments; the fields with `"default": "0"` are exactly the keys of
  `TAKEN_AS_ZERO`; a `null` array element is `type` [R4, R6, R19 to R27; AC3, AC5 in part, AC13
  to AC19]
- [x] T40 Input v3 types in `statements/input.rs`: `date` rules, flat adjustment entries from the
  `adjustment!` macro, `TotalOrParts<T>` for the nine node types, `amounts_unit`, reclassified
  `current_non_current`, treatment defaults, `"default": "0"` on the items of `TAKEN_AS_ZERO` with
  their own types for the two nodes that share `WithMaturity` (decision P18), amount marks on the
  new amount fields; Python helper `statements.py`; `uv run just generate` [R6, R22, R24 to R27,
  R29]
- [x] T41 Validation and computation in `statements/`: chronological order and its convention,
  `conflict`, one financial year apart on the sorted order, adjustments keyed by date, `enum` and
  `duplicate`, `YearOutput.input_pointer`, `AppliedAdjustment.input_pointer` replacing `index`,
  source pointers of flat entries, node pointers for a shorthand total, the reclassified block,
  the unit echo; `uv run just generate` [R19 to R26]. Done with T39 and T40; the statements
  golden cases, and the tests that read them, fail until their inputs are restated in T42
- [x] T42 Golden restatement, files approved under G1 only: `contract_window.py restate`
  (dates added, flat adjustments, expected pointers remapped through `golden-impact.json`) and
  `compare` on each file, in the same commit; statements contract cases restated [R19, R22, R23;
  AC15; decision 15]
- [x] T43 New golden cases for R19 to R29, each naming its independent source (the v2 case of the
  same data), with `expect_counts` where entries are asserted; one FM-W018 case at an amount field
  and one beta given as `"1.150"` without it [R19 to R29]

### Lane D
- [x] T44 [P] Migration page for the window and nav entry: per method, old and new version and
  every client change, the `x-fairmark-unit` annotation included [R29, R32; AC21]
- [x] T45 [P] Methodology page of `statements.reorganise`; `errors.md` "Number grammar"
  paragraph; `number-formats.md` and the envelope reference (`meta.number_format`, envelope v2,
  `x-fairmark-unit`); ADR 0014 Context note on the pattern [R19 to R27, R29, R31, R36]
- [x] T46 Release fragment `breaking` (statements v3, the window, one migration); regenerated
  `docs/en/reference/methods.md`, `tool_examples.json` and the Python API reference; Italian
  edition of every page through `/translate` [R30 to R32]
  - [x] English: fragment `changes/263.breaking.md`
  - [x] Regenerated references, checked by T47
  - [x] Italian edition through `/translate`

### Verification
- [x] T47 `uv run just generate`, `uv run just check`, `uv run just docs`;
  `schema_snapshots.py --diff-against` the schemas of `origin/main`: new versions only, no
  earlier file changed; `contract_window.py versions` and `compare` (every case, statements
  matched by date); every AC ticked in `spec.md`
- [x] T48 `code-reviewer` pass on the branch and `numerical-auditor` (decision P16): every golden
  value identical to `values-before.json`, the restated statements cases reproducing their v2
  values, the Italian rewrite giving the same values and hashes; every finding fixed
