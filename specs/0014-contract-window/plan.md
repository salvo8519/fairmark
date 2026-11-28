# SPEC-0014 — Plan

Status: active (SPEC-0014 approved by the maintainer on 2026-11-28). Issues #352, #266 and #263.
The spec is the source of truth; this plan says how, in which order and in which pull requests.
Points where the spec reads two ways, or does not match the code, are listed in "Open points
for the maintainer" at the end. None of them is resolved silently: each design choice that
depends on one is marked "(proposal, open point Pn)".

## Delivery: four pull requests, one version bump

| PR | Title (Conventional Commits) | Issue | Requirements | Changes a published snapshot | Tier |
| --- | --- | --- | --- | --- | --- |
| 1 | `feat(errors): one code catalogue, exposed on every channel` | #352 | R9 to R17, R18 (the new `schemas/codes/v1.json` only) | No (one new snapshot, additive) | Substantial |
| 2 | `feat(schemas): null equals absent, one number grammar, floats warned on every channel` | #266 (part) | R1 to R5 (run time; R4 outside statements), R8, R28, R29, R33 | No | Substantial |
| 3 | `feat(schemas): declared number format through every channel` | #266 (part) | R34, R35, R37, R38; R7 (single definition) | No | Substantial |
| 4 | `feat(statements)!: statements v3 and the contract window version bump` | #263 | R4 (statements), R6, R7 (published), R18 (wiring), R19 to R27, R30 to R32, R36 | Yes: the single bump | Numerical change (see "Review tier") |

Order: PR 1, then PR 2, then PR 3, then PR 4. PR 2 needs the catalogue of PR 1 (the new warning
`FM-W018` is an entry of the table). PR 3 extends the normalisation pass that PR 2 introduces.
PR 4 is last and is the only pull request that moves a method version or the envelope version.

### Why the bump and statements v3 share the last pull request
`scripts/schema_snapshots.py --diff-against` classifies any change of a constraint keyword
(`pattern`, `type`, `default`, ...) in a version present on `main` as breaking, whether that
version is released or not, and the immutability rule of ADR 0009 refuses a rewrite of an
earlier version. Therefore:

- a pull request that changes a published snapshot without a bump fails CI;
- a bump made first, to "open" the window, would put new versions on `main` that every later
  pull request would then have to change, which the same check refuses.

So every change that alters a snapshot (R6, R7 published pattern, R18 wiring, R31, R36 and the
whole statements v3 contract, a breaking input change) lands in PR 4, together with the single
bump. PRs 1 to 3 deliver everything that changes no snapshot: the catalogue and its channels,
the run-time reading rules and the number format option. A guard task in each of them proves
that `schemas/` is unchanged except for the new `schemas/codes/v1.json` of PR 1.

Consequence, stated for the maintainer (open point P1): between the merge of PR 2 and the merge
of PR 4, `main` reads `null`, warns `FM-W018` and Python floats, and accepts `number_format`
under the current method versions. No number changes and no schema changes, so ADR 0009 does
not require a bump for these changes alone, but no release is cut from `main` until PR 4 is
merged. The release gate already holds: #263, #266 and #352 are open tasks of milestone M3.

## Design

### Preparation: inventory, golden impact and baseline (T1, in PR 1)
One read-only script, `scripts/contract_window.py`, with three subcommands. It writes its
outputs into this folder; nothing else is changed.

- `inventory` reads `schemas/<method>/v<current>.json` and lists, per method: the decimal fields
  (pattern `^-?\d+(\.\d+)?([eE]\d+)?$` today), the properties that are not required and refuse
  `null`, the `default` keywords that hold `null` or are missing for a field the method reports
  in `meta.defaults_applied`, and every array whose items admit `null` (the candidates of R4 and
  of "Numerical change" point 3). It prints the table of R30 as the script derives it and the
  differences from the spec. Output: `inventory.md`.
- `golden` reads every file of `tests/golden/` and lists, per file, why it is affected (the
  categories below) and the keys or input paths concerned. Output: `golden-impact.md` (for the
  maintainer's named approval) and `golden-impact.json` (read by `restate` in PR 4).
- `values` runs every golden case through the engine built from `main` and writes, per file, the
  decimal leaves of `value` (by pointer), the codes and pointers of `diagnostics` and of the
  error report, and `meta.defaults_applied`. Output: `values-before.json`, the baseline that
  every later pull request compares against (see "Proof that no number changes").

If `inventory` finds a field where `null` has a meaning other than "not given" outside the
statements `amounts` (spec, "Numerical change" point 3), or a row of the R30 table that differs,
work stops and the finding is reported to the maintainer before T2.

### A. Null, absent and one number grammar (R1 to R5, R7, R8, R28, R29, R33)

**One normalisation pass in the core (PR 2, extended in PR 3).** `reading::parse` already
rewrites the text before `serde` reads it (`plain_exponents`, which turns every decimal written
with an exponent into plain digits, recognised by the method's schema). That pass becomes
`reading::normalise`, the single place where an input text is prepared, for `Source::Caller`
only:

1. every object member whose value is `null` and whose property is not `required` by the schema
   is removed, at every depth where the walk knows the schema (the existing `UnknownKeys` walk,
   which follows a choice only where the branch is certain). The key then reads as absent:
   `serde` applies the field's default and `apply_defaults` lists it in
   `meta.defaults_applied`, exactly as for an absent key (R1, R2). No method changes, no field
   gains a custom deserialiser;
2. a `null` at a required property is left in place and recorded; the error `serde` raises there
   is reported as `FM-E001` `missing` with the fix of a missing field, instead of `type` (R3);
3. decimals written with an exponent are rewritten in plain digits (today's `plain_exponents`);
4. (PR 3) under `number_format` `it`, decimal strings are read in the Italian grammar and
   rewritten in G7 digits, or refused (R35).

Pointers are unchanged by the pass: removing a key never shifts another path, and a rewritten
string stays at its place. For an analysis, `base_input` is normalised with the input schema of
the method it names, as `registry::rounded_on_reading` already does, so that the evaluations
(`Source::Engine`, read by `serde` alone) receive an input without `null` members and with G7
digits.

**Hash (R5, R37).** `meta.input_hash` is the hash of the typed input re-serialised after its
defaults are filled in. Because the pass removes `null` members before reading, an input with a
`null` member and the same input without the key read to the same typed value and give the same
hash, by construction; AC4 tests it as a property. The hash of an input that contains no `null`
does not change (open point P2).

**Array elements (R4).** Every `Vec<T>` of a non-optional `T` already refuses a `null` element
with `FM-E001` `type` at the element's pointer. The only arrays whose elements admit `null` are
the statements `amounts` and `interest_cost` of v2 (T1 confirms), where `null` means "does not
apply". R4 therefore lands with statements v3 in PR 4; PR 2 adds the test for every other method
and records statements v2 as the one known exception until then (open point P11).

**Grammar (R7, R8).** One definition, `number_format::DECIMAL_PATTERN`
(`^-?\d+(\.\d+)?([eE][+-]?\d+)?$`), next to the reader `is_decimal_text` that implements it; a
test proves their equivalence on the conformance corpus of AC6 and on generated strings. In PR 4
the central schema generator (below) publishes that constant in every decimal field, and the walk
recognises a decimal field by the same constant, so the schema and the reader cannot diverge.
`python/fairmark/_core.py` (`_DECIMAL_PATTERNS`) and `python/fairmark/tools.py`
(`DECIMAL_PATTERN`) stop holding their own copies: they read the patterns from the engine
(`number_formats()`, PR 3). No adapter parses a number.

**Comma and several points under `standard` (R28).** `reading::grammar_error` keeps `reason`
`type` and `expected`; when the refused string contains a comma or more than one point, its fix
names `number_format` `it` and the rewritten value (`declare number_format it, or write 1000.5
for 1.000,5`). The rewritten value is computed by the Italian reader of PR 3; in PR 2 the fix
names the declaration only, and PR 3 adds the rewritten value.

**One Italian thousands group (R29).** A new warning code, `FM-W018`, declared in
`diagnostics.rs` and in the catalogue. Detection lives beside FM-W001 in
`registry::rounded_on_reading`, renamed `read_findings`: one walk of the input against the
schema yields the FM-W001 and FM-W018 findings, for the input and for `base_input` (pointers
under `/base_input`); the variable replaced by `analysis.goal_seek` is filtered out for both,
as for FM-W001 today. A string at a decimal field matching `^-?[1-9]\d{0,2}\.\d{3}$` raises it;
JSON numbers and strings with integer part `0` never do. Order in `diagnostics.warnings`: the
method's warnings, then FM-W001, then FM-W018, then FM-W017, each of the last three by pointer
(proposal, open point P9; `python/tests/test_golden_conformance.py` encodes the order).

**Python floats on every Python channel (R33).** `tools.float_pointers` moves to
`python/fairmark/_core.py` and `_run_text` calls it whenever the input is a mapping, merging the
pointers with any `binary_floats` passed by `tools.dispatch`. `fairmark.run`, `fairmark.run_json`
and every method helper go through `_run_text`, so one change covers them all. The float is
still sent as its shortest decimal text (`json.dumps`), so `value` and `meta.input_hash` do not
change (AC24). `int`, `Decimal` and `str` are never collected.

### B. One code catalogue (R9 to R18)

**The table (`crates/fairmark-core/src/codes.rs`, new, scope `errors`).**
`pub struct CodeEntry { code, kind, meaning, reasons, pointer_root, fix, methods, added_in,
unobserved }` with `kind: CodeKind` (`error`, `warning`), `pointer_root: Option<PointerRoot>`
(reusing `diagnostics::PointerRoot`), `methods: Methods` (`Every` or `Listed(&[&str])`) and
`unobserved: &[(&str, &str)]`, the declared pairs never observed, each with its reason (R11).
`pub const CATALOGUE: &[CodeEntry]`, one entry per code, ordered by code (errors sort before
warnings). Every field derives `Serialize` and `JsonSchema` with a doc comment.

**Codes stay where they are emitted, checked against the table (R10).**
`FairmarkError::code()` and the `warning_codes!` declarations keep their literals, so a code is
still read where the condition is defined; a test in `codes.rs` fails when a variant or a warning
declaration has a code without an entry, when an entry has no variant or declaration, or when
the two differ (AC7). The test builds one value of every `FairmarkError` variant through an
exhaustive `match` helper, so a new variant without an entry does not compile the test. The
existing test that reads `docs/en/reference/warnings.md` (SPEC-0012 R16) is replaced by the
generation check of R17.

**Observed pairs (R11).** A Rust integration test, `crates/fairmark-core/tests/codes_coverage.rs`,
runs every golden input, every contract case of `tests/contracts/` and the error fixtures of
this spec, records each `(method, code)` it observes in results and error reports (inner method
codes of an analysis attributed to the analysis), and checks that the observed pairs are a subset
of the declared ones and that every declared pair never observed is in `unobserved` with a
reason (AC8). `FM-E001`, `FM-W001` and `FM-W017` are `Every` (decision 13). The recording lives
in the test, not in the core (constitution V). Scope of "the full test suite": open point P8.

**The response (R15, R16).** `pub fn codes(kind: Option<&str>, code: Option<&str>) ->
Result<Value>` in `codes.rs` builds `{engine_version, entries}`. A single unknown code returns
the new variant `FairmarkError::UnknownCode`, code `FM-E028`, `reason` `enum`, every known code
in `expected` (pointer: open point P4). The function is the only producer; every channel returns
its JSON unchanged, so AC9 compares canonical serialisations.

**Channels (R12 to R14).**
- CLI (`crates/fairmark-cli/src/main.rs`): `Command::Codes { code: Option<String>, errors: bool,
  warnings: bool }`, `--errors` and `--warnings` in conflict; prints `fairmark_core::codes(...)`
  through `emit`, errors through `report`.
- PyO3 (`crates/fairmark-py/src/lib.rs`): a sixth function `codes(kind=None, code=None)`;
  Python `fairmark.codes(kind=None, code=None)` in `_core.py`, exported in `__init__.py`.
  `AGENTS.md` ("5 functions") is updated in the same pull request.
- Function calling (`python/fairmark/tools.py`): `definitions()` appends one `fairmark_codes`
  tool (`{kind?, code?}`, both optional) for every provider builder; `dispatch` routes the name
  to `fairmark.codes` before `method_id`, so `FM-E007` stays the error of an unknown method tool.
  Whether `areas` filters it out: open point P14 (proposal: always listed).
- MCP (`python/fairmark/mcp_server.py`): the same tool through `tools.definitions`, and resources
  through `on_list_resources` and `on_read_resource`: `fairmark://codes`, and, so that AC9 can
  apply its filters to the resource, `fairmark://codes/errors`, `fairmark://codes/warnings` and
  `fairmark://codes/{code}` (proposal, open point P5).

**Generated tables (R17).** `scripts/codes_reference.py` reads `fairmark.codes()` and writes the
"Codes" table of `docs/en/reference/errors.md` and the "Catalogue" table of
`docs/en/reference/warnings.md` between generated-region markers, and the same tables of the
Italian pages with `meaning` and `fix` from `i18n/codes.it.yaml` (keyed by code). `uv run just
generate` runs it; `scripts/docs_sync.py` runs it in check mode and fails on a stale table (AC11);
`scripts/i18n.py check` fails when `i18n/codes.it.yaml` lacks a code or holds one the catalogue
does not. The prose of both pages stays hand-written. Columns: open point P7.

**Code constraints in schemas (R18).**
- PR 1: `schemas/codes/v1.json` with `$defs` holding the enum of the error codes and the enum of
  the warning codes, written by `scripts/schema_snapshots.py` like the envelope (index entry
  `codes`, `introduced_in: unreleased`, immutable once on `main`). Its version is
  `codes::CODES_SCHEMA_VERSION`; a test checks that the enums equal the catalogue, so a new code
  without a new catalogue version fails `--check` (decision 3).
- PR 4: the `JsonSchema` of `WarningCode` and of the error report `code`, and the `{code,
  message}` cells of `analysis.sensitivity` and `analysis.scenarios`, gain the patterns
  `^FM-W[0-9]{3}$` and `^FM-E[0-9]{3}$` and the reference to the catalogue schema. A `$ref` to
  the enum would refuse a code the client does not know, contrary to G8, and a versioned
  reference would tie the immutable envelope v2 to `codes/v1` (open point P3). Proposal: the
  annotation `x-fairmark-codes: "urn:fairmark:schema:codes"`, which names the catalogue without
  constraining.

### C. Declared number format (R34 to R38, PR 3; R36 in PR 4)

**Core (`crates/fairmark-core/src/number_format.rs`, new).** `pub enum NumberFormat { Standard,
It }`, `Serialize` lowercase, with `pattern()` (G7, or the Italian
`^-?([1-9]\d{0,2}(\.\d{3})+|\d+)(,\d+)?$`), `description()` and `to_standard(&str) ->
Option<String>` (the Italian reader: drop thousands points, comma to point; exact text, no
arithmetic). `NumberFormat::from_option(Option<&str>) -> Result<Self>`: `None` is `Standard`; an
unknown value is `FM-E001` `enum`, `pointer` `null`, `expected` `["standard", "it"]` (decision
18). `pub fn number_formats() -> Value` lists `{id, pattern, description}` for every value, so
that adapters never hold a pattern of their own.

**One reading, every channel (R34).** `RunOptions` gains `number_format: NumberFormat` next to
`binary_floats`, with `RunOptions::new(binary_floats, number_format: Option<&str>) ->
Result<Self>`, the only parser of the option. Adapters pass text and never validate it. The
normalisation pass (step 4) reads every decimal string of the input, `base_input` included, in
the declared format: a string in the Italian grammar is rewritten in G7 digits and read without
warning; a string outside it is a `Finding::Grammar` whose `expected` states the Italian form
and whose fix rewrites the value (R35). JSON numbers are left as they are. FM-W018 is never
raised under `it`. `registry::execute` adds the convention "numbers read in the Italian format
(number_format it)" once. The rounding of G7 (FM-W001) applies to the value read; its message
quotes the value as given.

**Hash (R37).** The typed input holds the values read, so `"1.000,5"` under `it` and `"1000.5"`
under `standard` give the same canonical input and hash; the option is not part of the input.

**Envelope field (R36, PR 4).** `Meta` gains `number_format: NumberFormat`, always written. It
cannot be added before PR 4 without editing the published envelope v1 snapshot, so PR 3 records
the option in the convention only and PR 4 adds the field with envelope v2.

**Adapters.**
- CLI: `--number-format <TEXT>` on `run`, passed as text to `RunOptions::new`, so an unknown value
  gives the core's `FM-E001` report, the same as on the other channels (AC29), not a `clap`
  usage error. `verify` reads `meta.number_format` of the saved result (open point P17).
- PyO3: `run(method, input_json, binary_floats=None, number_format=None)` and a seventh function
  `number_formats()`.
- Python: `fairmark.run(..., number_format=None)`, `fairmark.run_json(...)` and every method
  helper through the shared `_run_text`; `_DECIMAL_PATTERNS` reads `number_formats()`.
- Function calling: every builder (`definitions`, `anthropic`, `openai`, `openai_responses`,
  `gemini`, `for_provider`, `langchain`) takes `number_format="standard"`. `_decimals_as_strings`
  declares the pattern of the format from `number_formats()`; the tool description and each
  decimal field's description state the format. No schema gains a `number_format` property
  (AC33). The portable profile removes `pattern` today, which AC31 does not allow: open point
  P12. Binding `dispatch` to the format of the tools built: open point P13 (proposal:
  `dispatch(name, arguments, *, number_format="standard")` plus a `Toolset` object returned by
  `fairmark.tools.toolset(number_format=...)` whose builders and `dispatch` share the format;
  LangChain closures bind it, so the model never chooses it).
- MCP: `--number-format` at start, in stdio and HTTP; `_build_server` passes it to
  `tools.definitions` and to `tools.dispatch`. An unknown value stops the server at start with
  the core's report.

### D. Statements contract, `statements.reorganise` v3 (R19 to R27, PR 4)

All in `crates/fairmark-core/src/statements/` (scope `statements`).

- **Years (R19 to R21).** `validate.rs`: with more than one year, each undated year is `FM-E001`
  `missing` at `/years/<i>/date`; equal dates are `conflict` naming both; "one financial year
  apart" is checked on the sorted order. `mod.rs::compute` builds a chronological permutation
  once (`order: Vec<usize>`), computes each year in that order and writes `YearOutput` with a new
  `input_pointer` (`/years/<i>` as given). Result pointers (`/value/years/<k>`, checks,
  `not_computed`) use the chronological position; input pointers keep the given one (decision 7).
  One convention lists the dates in order with their input positions. The convention "no date
  given: the order of `years` is taken as oldest first" is removed.
- **Adjustments (R22, R23).** The `adjustment!` macro now generates one flat entry per adjustment
  and year: `kind`, `date` (optional only with a single undated year), `label`, `reason`, the
  fields of the kind and `amount` (`lease`: its seven amounts as fields; `debt_like_provision`:
  `interest_cost` as one optional amount). `Adjustment::applies_to(i)` becomes a lookup by the
  year's date. Validation: a date matching no year is `enum` with the year dates in `expected`; a
  repeated `kind`, `label` and `date` is `duplicate`. `AppliedAdjustment.index` is replaced by
  `input_pointer` (`/adjustments/<k>`); source pointers become `/adjustments/<k>/amount` (and
  `/adjustments/<k>/<lease field>`, `/adjustments/<k>/interest_cost`).
- **Shorthand (R24).** One generic deserialiser, `TotalOrParts<T>`, used by the nine node types:
  a decimal at the node is read as `{"total": <decimal>}`; the schema of the node is `anyOf`
  decimal or object. The canonical input serialises the object form, so both spellings hash the
  same. Pointers that name the total in errors, diagnostics and `aggregate_pointer` name the node
  as sent: the reader records which nodes were given as shorthand and `Outputs` maps
  `<node>/total` to `<node>` for those.
- **Unit (R25).** Root field `amounts_unit: Option<AmountsUnit>` (`units`, `thousands`,
  `millions`), echoed in `ReorganiseOutput.amounts_unit` (nullable) and one convention line; never
  scales, never in `meta`.
- **Reclassified current and non-current block (R26).** `ReclassifiedBalanceSheet` gains
  `current_non_current: Option<ReclassifiedCurrentNonCurrent>` with the fields of the result's
  `CurrentNonCurrent`; `reclassified.rs` computes the block from the amounts given and lists the
  missing parts in `diagnostics.not_computed` with `missing_input`, reusing `NotComputedEntry`.
- **Treatments (R27).** `#[schemars(default = ...)]` gives `"default": "operating"` to the two
  write-down treatments, and the `Treatments` object loses its `null`-valued default. The
  condition of `apply_defaults` and of FM-W015 does not change.
- **Version.** `Reorganise::VERSION = "3"` in the bump commit (below).

### E. Central schema generator and the single bump (PR 4)

**One generator (`crates/fairmark-core/src/schema.rs`, new, scope `schemas`).** Today the input
schema is built twice, by `registry::schema_of` and by `reading::schema_value`, both with
`schema_for!`. Both call `schema::input::<T>()`, which applies, through a `schemars` transform on
every subschema: the G7 pattern from `number_format::DECIMAL_PATTERN` in place of the pattern
`schemars` writes for `Decimal`; a type admitting `null` for every property that is not required
(R6); removal of every `default` keyword whose value is or contains `null`; and the real
defaults declared on the fields. One cache (`reading::cached_schema`) serves both callers.
`reading::UnknownKeys::is_decimal` compares with the same constant. Output and result schemas go
through `schema::output::<T>()` and `schema::result::<T>()` (today `serialize_schema`), which add
the code constraints of R18.

**Envelope v2 (R31).** `ENVELOPE_VERSION = 2`; `Meta.number_format` (R36); code patterns and the
catalogue reference (R18).

**The bump, once and mechanically (R30).** After its check (T32), the bump is the second commit
of PR 4 (T33), before any other change of the pull request. It changes the `VERSION` constant of
the 42 methods marked "yes" in the R30 table (and only those, as confirmed by T1) and runs
`uv run just generate`. `scripts/schema_snapshots.py write` then:

- writes `schemas/<method>/v<N+1>.json` and `v<N+1>.output.json` for each bumped method, with the
  content of version N and the new `$id` and `x-fairmark-method-version`;
- records each new version in `schemas/index.json` with `introduced_in: unreleased`, its file
  names and hashes, and moves `current`;
- never rewrites a `v<N>` file (it refuses, exit 4, if asked to).

The envelope moves to v2 in the same commit. Every later commit of PR 4 changes only the new,
unreleased files, which are not on `main`, so `--diff-against origin/main` reports new versions
only. A check added to `scripts/contract_window.py` (`versions`) compares `schemas/index.json`
with the base: exactly one new version for each method of the R30 table, none for
`dates.schedule` and `dates.year_fraction`, envelope 1 to 2, `codes` unchanged at 1 (AC21). The
commit body states `Breaking-change: <method> v<N> -> v<N+1>` for each method, as SPEC-0012 did;
no `Numerical-change:` trailer, because no number changes.

Generated files touched by several lanes (`schemas/`, `docs/en/reference/methods.md`,
`python/fairmark/tool_examples.json`) are never merged by hand: after a rebase the lane runs
`uv run just generate` again.

## Schema changes
- **PR 1:** new `schemas/codes/v1.json` and its index entry `codes` (additive). No method or
  envelope snapshot changes.
- **PR 2, PR 3:** none (guard task in each).
- **PR 4:**
  - inputs, 42 methods: G7 pattern on every decimal field; `null` admitted for every property not
    required; real `default` keywords, no `null` defaults. Widening for 41 inputs, breaking for
    `statements.reorganise` (R19, R22, R24 to R27). Each takes a new version (R30, decision 2).
  - outputs: `statements.reorganise` v3 (`years` chronological with `input_pointer`,
    `adjustments_applied[].input_pointer` replacing `index`, `amounts_unit`, source pointers);
    `analysis.sensitivity` v3 and `analysis.scenarios` v3 (code patterns, R18).
  - envelope v2: `meta.number_format`; code patterns and reference on warning and error codes.
  - `dates.schedule` and `dates.year_fraction`: unchanged, no new version.

## Numerical approach
No formula changes. The only arithmetic-adjacent code is text: rewriting an Italian decimal into
G7 digits (`to_standard`) and expanding an exponent (existing). Neither computes; both keep
every digit. The chronological ordering of years and the date lookup of adjustments change which
input feeds which computation, never the computation itself.

### Proof that no number changes
`values-before.json` (T1) holds, for every golden case on `main`, the decimal leaves of `value`,
the codes and pointers of the diagnostics and of the error report, and the defaults applied.
`scripts/contract_window.py compare` reruns every golden case on the branch and compares:

- every case outside statements: identical decimal leaves, identical error codes and pointers;
  diagnostics identical except the FM-W018 entries that T1 predicted (expected count: zero in the
  golden inputs, confirmed by T1);
- statements cases restated in PR 4: decimal leaves matched by the year's date instead of the
  position, adjustment pointers mapped through `golden-impact.json`, `input_pointer` and
  `amounts_unit` ignored as new fields.

Each pull request runs `compare` in its verification task and attaches the output. Any
difference is a stop: a defect to fix, or a `numerical-change` for the maintainer.

## Test strategy
Test first: each test task is committed failing (or, for a property that already holds, with a
mutation shown to fail) before the change that makes it pass.

| Test | File | Proves |
| --- | --- | --- |
| Null equals absent, property over golden inputs | `crates/fairmark-core/src/registry.rs` tests | AC1, AC4 |
| Required field `null` is `missing` | `registry.rs` tests | AC2 |
| `null` array element is `type` | `registry.rs` tests (PR 2), `statements/validate.rs` (PR 4) | AC3 |
| Schema conformance: nullable, real defaults | `python/tests/test_schema_contract.py` (new) | AC5 |
| Grammar corpus, schema validator and every channel | `python/tests/test_number_grammar.py` (new) | AC6, AC31 |
| Catalogue against variants and declarations | `crates/fairmark-core/src/codes.rs` tests | AC7 |
| Observed and declared pairs | `crates/fairmark-core/tests/codes_coverage.rs` (new) | AC8 |
| Catalogue on every channel, every filter, `FM-E999` | `python/tests/test_codes_channels.py` (new) | AC9, AC10 |
| Stale generated table | `python/tests/test_docs_sync.py` (or the existing docs-sync test) | AC11 |
| Code constraints and `codes/v1.json` | `test_schema_contract.py` | AC12 |
| Statements years, adjustments, shorthand, unit, block, treatments | `statements/*.rs` tests and new golden cases | AC13 to AC19 |
| Comma, several points, FM-W018 | `reading.rs`, `registry.rs` tests | AC20 |
| One new version per method | `scripts/contract_window.py versions` in `just check` for PR 4 | AC21 |
| Python floats | `python/tests/test_floats.py` (new) | AC22 to AC25 |
| Italian grammar | `number_format.rs` tests | AC26 |
| Italian rewrite of golden inputs | `registry.rs` tests | AC27 |
| `meta.number_format`, JSON numbers under `it` | `registry.rs` tests (PR 4) | AC28 |
| Unknown `number_format` on every channel | `python/tests/test_number_format_channels.py` (new) | AC29 |
| Same envelope through every channel, `standard` and `it` | `test_number_format_channels.py` | AC30 |
| Tool schemas per format, dispatch bound to the format | `python/tests/test_tools.py` | AC31 to AC33 |

New golden cases (PR 4) for R19 to R29 take as independent source the v2 case of the same data
(decision 15), named in each file. The Python golden runner loads YAML decimals as `Decimal`
(PR 2), so that the golden inputs reach the engine exactly as the Rust runner sends them and do
not raise FM-W017 on the Python side only; no golden file changes for this.

## Golden case impact
No expected number changes. The exhaustive list is produced by T1 (`golden-impact.md`) and
approved by the maintainer by name before any golden file is edited (decision 15; AGENTS.md: an
approval covers only the files it names). This plan was written without running anything, so it
names the categories T1 lists and what is already known:

1. **Statements, undated multi-year inputs (R19).** Dates added to `years`. Known candidates:
   every multi-year case of `tests/golden/statements.reorganise/`, for example
   `treatment-once-three-years.yaml`.
2. **Statements, adjustments (R22).** Inputs restated as flat entries. Known candidates from the
   SPEC-0013 list: `adjustment-accrued-interest.yaml`, `adjustment-debt-like-provision.yaml`,
   `adjustment-dividends-declared.yaml`, `adjustment-financial-receivable.yaml`,
   `adjustment-non-current-trade-payables.yaml`, `adjustment-non-operating-asset.yaml`,
   `adjustment-operating-cash.yaml`, `adjustment-tax-instalments.yaml`, `dividends-declared.yaml`,
   `severance-indemnity-interest-cost-without-personnel-costs.yaml`, and every lease,
   investing and non-recurring case T1 finds.
3. **Statements, expected pointers into adjustments (R22, R23).** Expected text values that are
   input pointers (`/adjustments/<k>/amounts/<i>`, `/adjustments/<k>/interest_cost/<i>`) or the
   `index` of `adjustments_applied`, in `expect`, `expect_checks` and `expect_errors`. These are
   values the user acts on, not numbers; their new text comes from the mapping of category 2.
   They are listed one by one for approval.
4. **Any method, FM-W018 (R29).** A case whose input holds a decimal string matching one Italian
   thousands group and that asserts warnings or their count. Expected: none.
5. **Any method, wording of legacy cases (R3, R28).** A case of the SPEC-0013 list that asserts
   the message, `reason` or fix of a required field given `null` or of a string with a comma.
   Expected: none; if any, the assertion is removed with approval, not updated (tests/README.md).
6. **Any method, `meta` bookkeeping.** `method_version`, `envelope_version` and `input_hash` are
   not assertable (tests/README.md, SPEC-0013), so no case should assert them; T1 confirms zero.
7. **Contract cases (`tests/contracts/`).** Statements inputs there are restated like category
   1 and 2; they are not golden files, but are listed for visibility.

Generated from golden cases, not protected: `python/fairmark/tool_examples.json`, regenerated in
PR 4.

## Review tier
- **PR 1, PR 2, PR 3: Substantial.** One `code-reviewer` pass on the whole branch. No
  `security-reviewer` (no dependency, workflow or permission change; the MCP resources are read
  only). The verification task runs `compare` against `values-before.json` and attaches it; if
  it showed any difference in a number, the pull request would move to the numerical-change
  path.
- **PR 4: Numerical change tier.** The AGENTS.md table places a pull request that bumps a method
  version or changes golden files in this tier, whatever its numbers do, as SPEC-0012 did. Gate:
  `code-reviewer` and `numerical-auditor` before merge. The auditor's task is the proof above:
  `compare` shows identical values for every case and the restated statements cases reproduce
  their v2 values (AC15, AC27). The brief of this plan expected Substantial plus the auditor only
  if a number could change; the tier table of AGENTS.md is stricter for this pull request (open
  point P16).

## Documentation
- PR 1: `docs/en/reference/errors.md` and `warnings.md` (generated tables, catalogue channels,
  "How the catalogue is kept"); the CLI, Python, MCP and function-calling reference pages
  (`codes`); `skills/fairmark/SKILL.md` (read codes from the channel); `AGENTS.md` (PyO3
  functions); `i18n/codes.it.yaml`; Italian editions through `/translate`; release fragment.
- PR 2: `warnings.md` ("Floats and the limit of FM-W017" rewritten, order of the warnings,
  FM-W018 row generated); `errors.md` (`null` on a required field is `missing`; comma and
  several points; the sentence on the pattern gaining the sign stays until PR 4); release
  fragments (floats; `null`); Italian.
- PR 3: `docs/en/reference/number-formats.md` (new, nav entry) and its Italian edition; the CLI,
  Python, MCP and function-calling references (`number_format`); release fragment; Italian.
- PR 4: migration page for the window (new, nav entry: per method, old and new version and every
  client change, R32); methodology page of `statements.reorganise`; `errors.md` "Number grammar"
  (the sentence on issue #266 removed); `number-formats.md` (`meta.number_format`); envelope
  reference (`meta.number_format`, envelope v2); ADR 0014 Context, note that the pattern now
  matches (G7.1 is already in the ADR); regenerated `schemas/`, `docs/en/reference/methods.md`,
  Python API reference; release fragment `breaking` for #263 and the window; Italian.
- Sources marked "to verify" (Unicode CLDR locale `it`; IFRS 18 and IAS 1 paragraphs) are not
  cited on any public page until confirmed (ADR 0018).

## Risks and alternatives
- **Size of PR 4.** Statements v3 and the bump in one pull request. Mitigation: three lanes with
  disjoint files, the bump as one mechanical first commit, transforms and code constraints
  developed and tested in their own commits, the auditor's work reduced to `compare`.
- **The walk stops recognising decimals.** If the generator and `is_decimal` disagreed, the
  grammar, FM-W001 and FM-W018 would silently stop. Mitigation: a test that every method with a
  decimal field has at least one field recognised, and the AC6 corpus through the engine.
- **False positives of FM-W018 (R29).** A three-decimal value with integer part 1 to 999 that is
  not an amount (a beta `"1.150"`, a multiple `"8.500"`, a factor `"1.025"`) is warned in every
  method. The spec decides it for every decimal (decision 16); the risk is noise in agent
  workflows (open point P10).
- **Floats in the Python golden runner.** Without the `Decimal` loader, every Python golden case
  with an unquoted decimal would gain FM-W017. Mitigation: the loader lands before R33 in PR 2.
- **Cross-channel drift.** Every channel transports the core's JSON; the AC9, AC29 and AC30 tests
  compare canonical serialisations, so an adapter that reshapes anything fails.
- **Mid-window state of `main`.** See P1. No release between PR 2 and PR 4.
- **Rejected: bump first.** New versions on `main` would be immutable for the later pull requests
  (see "Why the bump and statements v3 share the last pull request").
- **Rejected: an integration branch with pull requests into it.** It bypasses the squash-merge
  flow, the `Closes #` rule and CI on `main` for weeks.
- **Rejected: per-field deserialisers for `null`.** Forty methods would each change, and a
  forgotten field would break R1; the normalisation pass covers every field of every method in
  one place, reusing the existing walk.
- **Rejected: statements v3 as a second implementation beside v2 until the bump.** Two versions of
  the same method in the core duplicate the statements module for no user benefit.

## Open points for the maintainer
Each is a place where the spec, read against the code, admits two readings or cannot be met as
written. The plan states a proposal; nothing is implemented on a proposal before it is
confirmed.

- **P1. Run-time changes before the bump.** PRs 2 and 3 change reading behaviour (null, FM-W018,
  float warnings, `number_format`) under the current method versions; only snapshots wait for PR
  4. Confirm, with no release until PR 4 is merged.
- **P2. R5 and "Numerical change" point 2.** The spec expects removing `null` members to change
  hashes. With the normalisation pass, hashes change only for statements v3 (its canonical input
  changes); an input without `null` keeps its hash. Confirm that R5 is met by equality, not by a
  new canonical form.
- **P3. R18 "a reference to the catalogue schema".** A `$ref` to the enums refuses unknown codes
  (contrary to G8); a versioned URI binds envelope v2 to `codes/v1` forever. Proposal:
  unversioned annotation `x-fairmark-codes`.
- **P4. Pointer of `FM-E028`, and an unknown `kind` filter.** The spec does not state the
  `pointer` of `FM-E028` (`null`, as for `FM-E007`, or `/code` on tool channels), nor the error of
  an unknown `kind`. Proposal: `null` on every channel, `kind` validated by the core as `FM-E001`
  `enum` with `["error", "warning"]`, a further case of `pointer` `null` like decision 18.
- **P5. MCP resource and filters.** R14 gives the resource no filters; AC9 applies every filter to
  it. Proposal: four resource URIs (above).
- **P6. `added_in` of the 44 existing codes.** `warnings.md` says `0.1.0`; the published release
  is `0.1.0-alpha.1`. And for `FM-E028` and `FM-W018`, the release is not known while the code is
  written. Proposal: `0.1.0-alpha.1` for the existing codes, the milestone's release name for the
  new ones, corrected by the release task if it differs.
- **P7. Columns of the generated warning table.** R9 has no "message pattern" field, which the
  current table shows. Drop the column, or add a field to the entry.
- **P8. "The full test suite" of R11.** The plan observes pairs in one Rust test over golden
  cases, contract cases and the spec's fixtures; pairs met only in Python tests are not
  observed. Confirm the scope.
- **P9. Order of FM-W018.** Not stated by the spec. Proposal: after FM-W001, before FM-W017, by
  pointer.
- **P10. FM-W018 on non-amount fields.** See risks; confirm decision 16 as written.
- **P11. R4 for statements v2.** `null` elements keep their v2 meaning until PR 4; R4 applies to
  statements with v3.
- **P12. Portable tool profile.** `_portable` strips `pattern` (Gemini and the local runtimes),
  which AC31 requires; proposal: keep the pattern of the format in portable schemas too, or
  accept a description-only statement of the format for portable providers.
- **P13. Binding `dispatch` to a format.** `dispatch` is a module function without state;
  "fix the option in `fairmark.tools.dispatch` for those tools" needs either a keyword the
  integrator repeats or a bound object. Proposal above (`toolset`).
- **P14. `fairmark_codes` and `areas`.** Proposal: always listed.
- **P15. Issues and pull requests.** Four pull requests, three issues: PRs 2 and 3 are both under
  #266, and PR 4 also completes R18 of #352 and R36 of #266. A pull request must close a roadmap
  issue, so the plan proposes, through `/roadmap-update`, one issue for PR 3 (declared number
  format) and one for the window bump, or closing #266 with PR 3 and #352 with PR 1 while PR 4
  closes #263 and references the others.
- **P16. Review tier of PR 4.** Numerical-change tier by the AGENTS.md table (version bump, golden
  files edited), not Substantial.
- **P17. `fairmark verify` and the format.** Proposal: `verify` re-runs with the
  `meta.number_format` of the saved result, available from envelope v2.
- **P18. Statements defaults taken as zero (R6).** Items of a statutory balance sheet taken as
  zero (D1, D2) are listed in `meta.defaults_applied` with value `"0"`. R6 asks a `default`
  keyword for every defaulted field: confirm whether these items gain `"default": "0"` in the v3
  schema (and in AC5), or are treated like the destination defaults, which are not field
  defaults.
