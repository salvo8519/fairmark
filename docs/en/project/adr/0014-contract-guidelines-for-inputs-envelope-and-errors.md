# ADR 0014 — Contract guidelines for inputs, the result envelope and errors

Status: accepted · 2026-11-16 (proposed 2026-11-09, #257; accepted by the maintainer on 2026-11-16; maintainer decisions of 2026-11-09 and 2026-11-16 recorded below; G4 amended on 2026-11-16; G7.1 added by the maintainer decision of 2026-11-28; G7 amended by ADR 0019 on 2026-12-13; G1 and G2 amended on 2026-12-29, required declarations)

## Context
Fairmark is used mainly by AI agents, which fill an input from a document, read the result
and correct their input from the error. The contract audit of 2026-11-09 (issue #257) found
that each method answers the same questions in its own way:

- **Missing data.** `dcf.fcff` takes an absent net financial position as zero and returns an
  equity value equal to the enterprise value, but reports it only as a convention, not in
  `meta.defaults_applied`.
  `statements.reorganise` never takes a missing input as zero. The ratios require every
  amount, so an agent that lacks one tends to invent it.
- **What the result does not contain.** Only `statements.reorganise` lists outputs not
  computed, inside each year and without a reason; the ratios use `not_defined` strings;
  warnings are free text in `explain.conventions`; checks exist only for statements; pointer
  fields are called `field`, `pointer`, `output`, `missing`, `aggregate` or `pointers`.
- **Errors.** The report carries only `code` and `message`; the location is inside the
  English text; validation stops at the first error; `FM-E001` covers both schema errors and
  business-rule conflicts.
- **Shapes.** Four encodings of a choice (single-key object, externally tagged, internally
  tagged, untagged); labelled amounts named `label` + `value`, `name` + `amount` or
  `label` + `amount`; `periods` is a count, an array of lines or an object; adjustment
  amounts of the statements align with the years by position, and years without a date are
  taken as oldest first although Italian statements print the current year first.
- **Versions.** ADR 0009 bumps a method version on a numerical or breaking input change; it
  says nothing on outputs, and the envelope has no version.
- **Null.** `dcf.*` refuses `null` for defaulted fields and accepts it for others;
  `statements.reorganise` accepts it everywhere; the strict tool modes of several providers
  make every field required and express optional as nullable, so models send `null`.
- **Numbers.** The schema pattern refuses `"1e-5"`; the Python layer accepts it.

Note, added with SPEC-0014: the method versions of that window publish the G7 grammar
`^-?\d+(\.\d+)?([eE][+-]?\d+)?$` as the `pattern` of every decimal field of their input
schemas, taken from the one definition the core reads with. The published pattern and the
engine now accept the same strings; the snapshots of 0.1.0-alpha.1 keep `[eE]\d+`.

Every method version in `schemas/index.json` is `unreleased`: no contract has reached a user.
A breaking change now costs one method version and one snapshot; after v0.1 it costs a
deprecation. Three options were considered:

1. **Fix each method when its next spec touches it**, additively where possible. Rejected:
   the inconsistencies would ship in v0.1 and each later fix would be a deprecation.
2. **Guidelines plus one batched version bump per affected method before v0.1.** Chosen.
3. **Guidelines for new specs only**, existing methods unchanged. Rejected: agents would
   have to learn two contracts, and the `dcf.fcff` default would stay unreported.

## Decision
The guidelines G1 to G10 below are the contract of every method. Every new spec applies them;
`specs/_templates/spec.md` points to this ADR. A spec that departs from one states the
departure and the reason in its Interfaces section, for the maintainer's approval. No
principle of the constitution changes: G2 and G3 make principles II and III operational,
and the diagnostics are produced in the core, so adapters still only translate (IV).

### Maintainer decisions of 2026-11-09
1. **One batch before v0.1.** Every contract change, breaking ones included, is made before
   the v0.1 release, with one version bump per method: `statements.reorganise` v2,
   `dcf.fcff` v4, `dcf.fcfe` v2, `dcf.free_cash_flows` v3, and v2 of each `ratios.*` method
   whose input or output changes shape (the list is fixed by the implementing spec).
2. **Equity value from the enterprise value when no net financial position is given.** The
   DCF is always computed (best effort). In `dcf.fcff`, an absent `net_financial_position` is
   a documented default of zero: the schema states it, `meta.defaults_applied` lists it, and
   `diagnostics.warnings` says that the equity value equals the enterprise value because no
   net financial position was given. A net financial position given as zero is a true zero
   and carries no warning.
3. **Dated years.** A multi-year `statements.reorganise` input requires a closing `date` for
   each year; the engine sorts the years by date and reports the order in
   `explain.conventions`. Amounts that refer to years are keyed by date or id, not by
   position.
4. **Null equals absent, everywhere** (G3).
5. **A missing input is never zero**, unless a documented default applies, and every default
   applied is reported in `meta.defaults_applied` (G3).
6. **One envelope with a diagnostics block** and `meta.envelope_version` (G4).
7. **Structured errors**, and validation reports every error it finds (G5).
8. **Shapes that language models fill well** (G6), **one number grammar** (G7) and an
   **output versioning rule** (G8).

### Maintainer decision of 2026-11-16
Recorded with SPEC-0012 (#259), which implements G4.

1. **Singular pointer fields (amends G4).** A field that holds one pointer may end in
   `_pointer`, as a field that holds a list of pointers ends in `_pointers`. The suffix
   names the content, so `aggregate_pointer` and `source_pointer` read as one pointer and
   `source_pointers` as a list. G4 above states the rule as amended.

### G1. Minimal input first
Each spec states a minimal input and a maximal input, and the schema carries both as
`examples`. A field is required only when the method cannot produce any output without it, or
when it is a required declaration (maintainer decision of 2026-12-29, below G2).

### G2. Best effort
A method computes every output its inputs allow. Where practice accepts a default for a
missing input, the method applies it as a documented default (G3) and computes the output;
where the result rests on that default in a way the reader could miss, it also adds a
warning. Only where no accepted default exists is the output `null`, with an entry in
`diagnostics.not_computed`. Missing data is never an error and never a silent zero.
An error is raised only for an input that is present and invalid, for a choice that the
method cannot make for the analyst and without which no output can be computed, or for a
required declaration that is missing.

#### Maintainer decision of 2026-12-29
Recorded with issue #577 (SPEC-0003, amendment of 2026-12-29, open question Q1).

**Required declarations (amends G1 and G2).** A required declaration is an input field that
records a methodological assumption the engine cannot infer or verify, such as the basis on
which a debt-to-equity ratio is measured. It follows these rules:

1. **Required, no default.** It is required in the schema and has no default, because any
   default would be a guess about the analyst's assumption (constitution III). A missing
   declaration is refused with `FM-E001`, reason `missing`, at its pointer, with the accepted
   values in `expected` (G5).
2. **Changes no number.** For the same other inputs, every output value and every step of
   `explain.steps` is the same whatever the declaration; a property test in the spec that
   introduces it proves this. The declaration is echoed in `explain.conventions` (rule 3), so
   the conventions, any warning of rule 5 and `meta.input_hash` do differ: it changes what the
   result says about its assumptions, never a number. A field whose value changes a number is a
   choice (G2), not a declaration.
3. **Echoed.** Its value is written in `explain.conventions` as
   `<name>: <value>, declared (changes no number)`, so that the assumption travels with the
   result (constitution II and IX).
4. **Closed values, companion text.** It is an enumeration with a description for each value
   (G6). A value may require a companion text field (a justification, a reference to the rule
   that prescribes it); the companion is then required for that value, refused as missing when
   absent or blank, and echoed with the declaration. Given with any other value, the companion
   is refused (`FM-E001`, reason `requires`, the reason of a field the choice made does not
   use, fix "remove the field, or change the declaration"): no input is accepted without
   effect.
5. **Warning where practice departs.** A value that the sources of the methodology do not
   recommend (for example a book-value basis where every source read recommends market values,
   although some firms use book weights) is accepted with its companion text and a warning
   (G7.1, case 2).
6. **Listed.** The spec lists each declaration in its conventions table, with its options and
   sources, and marks it "changes no number".

Adding a required declaration to an existing method is a breaking input change (G8): it takes
a new method version. The first required declarations are `weight_basis`,
`debt_to_equity_basis`, `capital_structure_reference` and `debt_definition` of the cost of
capital methods (SPEC-0003). G1 and G2 above state the rules as amended.

### G3. Not given, none, zero
Absent and `null` mean "not given", in every method and every field. `[]` means "none"; `0`
means zero. A defaulted field given as `null` takes its default. A default exists only when
the field description and the schema `default` keyword state it (the keyword is the real
default or is absent), and every default applied is listed in `meta.defaults_applied` as
`{pointer, value, reason}`, which replaces the current `field` key. An absent input enters a
total as zero only as such a documented and reported default.

A default is admitted only when it passes all four tests, recorded in the spec's computability
table:

1. **Practice.** An accounting rule or a published practice source supports it, and the spec
   cites it.
2. **Acceptance.** A credit analyst or a valuer would accept it without discussion. A default
   that is merely convenient fails this test.
3. **Reported.** It is stated in the schema and listed in `meta.defaults_applied` every time it
   is applied.
4. **Warned.** When it determines a headline result (an enterprise or equity value, a net
   financial position, a subtotal of the income statement, a ratio), `diagnostics.warnings`
   says so in one line.

A default that fails any test is not introduced: the output is not computed and names the
missing input.

### G4. One envelope
Every method returns:

```
{ method, value,
  explain     { formula, steps, conventions },
  diagnostics { not_computed, warnings, checks },
  meta        { engine_version, envelope_version, method_version, method_status,
                input_hash, arithmetic, defaults_applied } }
```

- `not_computed[]`: `{pointer, reason_code, reason, missing_any_of, permitted}`. `pointer`
  locates the output in the envelope (`/value/...`); `reason_code` is a documented enum
  (initially `missing_input`, `choice_required`, `not_defined`, `not_applicable`; values are
  added, never renamed); `reason` is one sentence; `missing_any_of` is a list of alternative
  sets of input pointers, any one of which makes the output computable ("the total, or all
  its components"); `permitted[]` is `{pointer, values}` for a choice the analyst must make.
- `warnings[]`: `{code, pointer, message}`, with a stable, documented code.
- `checks[]`: `{id, status, pointers}`, with `status` from a documented enum.
- Nothing method-specific lives outside `value`. Ratios keep `value: null` for a ratio that
  is not defined and give the reason in `not_computed` with `reason_code: not_defined`.
- Pointers follow RFC 6901. A pointer into the result starts at the envelope root; a pointer
  into the input starts at the input root. Every field that holds pointers is named
  `pointer` or `pointers`, or ends in `_pointer` (one pointer) or `_pointers` (a list),
  except `missing_any_of`, which is defined here (`_pointer` admitted by the maintainer
  decision of 2026-11-16 above).
- `explain.conventions` stays human text and may echo defaults and warnings; agents read
  `diagnostics` and `meta`.
- `meta.envelope_version` is an integer, 1 for the envelope defined here. A change to `meta`,
  `explain` or `diagnostics` follows G8 against the envelope version, not the method version.

### G5. Errors
Every refusal is reported as `{code, message, pointer, pointers, reason, expected, fix}`,
with `missing_any_of` for `FM-E027` and `errors` at the top level:

- `pointer` is the field to correct, always from the root of the input the client sent: an
  error of the method evaluated by an analysis is located by SPEC-0008 R24: at the field of the
  analysis that supplied the value refused, otherwise under `/base_input`; its message keeps the
  pointer within `base_input` after a clause that names that input (maintainer decision of
  2026-12-23 below). The input as a whole is the empty pointer
  `""`. `pointer` is `null` only for a text that is not JSON (`reason` `syntax`, the message
  keeps the line and column), for an error raised during the computation that no single field
  causes, for `FM-E027`, whose inputs are in `missing_any_of`, and for `FM-E007` when the
  method id is an argument rather than part of the input.
- `pointers` lists every field of a relation (both sides of an `FM-E026` reconciliation, both
  fields of a conflict, a growth and the rate it must stay below, a value and the field its
  domain depends on: a nominal rate and its compounding, a technique of another basis and the
  basis of the comparison, the value of an exit multiple's metric and the metric); empty when
  the error concerns one field. Every field `pointer` and `pointers` name is one the client can
  act on: it is in the input sent, or it is a field to give (`reason` `missing` or `requires`,
  such as the expected inflation of `FM-E024`), defined by the input schema, and a `requires`
  entry is located at a field given. A field left to its default is read, never named (a
  compounding, timing, terminal or terms field not given, an item of the statements taken as
  zero), though the message may say which default was used, and a conflict names only the
  fields given. A property test
  checks this on golden inputs with every field changed or left out in turn.
- `reason` is a sub-kind: `syntax`, `missing`, `unknown_field`, `duplicate`, `type`, `enum`,
  `conflict`, `requires`, `sign`, `blank`, `range`, `length` (a list with the wrong number of
  entries, or a choice written as an object with no key or two), `reconcile`. Values are
  added, never renamed or removed; clients accept a value they do not know. `reason` separates
  the meanings now grouped under `FM-E001` without new codes; `syntax` is used only for a text
  that is not JSON.
- `expected` is a list of strings: the literal accepted values when they form a closed list
  (the values of an enumeration, the method ids of `FM-E007`, the fields an object accepts,
  the keys of a single-key choice), short descriptions of the accepted form in plain words
  otherwise (for example "an amount greater than 0", "a whole number of 0 or more", never a
  Rust type name); empty when not known. When a message also quotes accepted values,
  `expected`, not the message, is the complete list.
- `fix` is one sentence that resolves the error, or `null`; its wording is guidance, not part
  of the contract. For an unknown key it names the closest accepted field (an edit distance of
  at most 2, ignoring case).
- `errors` lists every error found, at least one, the first equal to the top level. Every
  method validates its whole input before computing and reports every error it finds, in the
  canonical order of the maintainer decision of 2026-11-17 below; a check is skipped only when
  it needs an input already refused. An
  analysis checks its own fields and its `base_input` in the same pass; `base_input` is
  checked by the validation alone of the method it names (the `validate` of the `Method`
  trait: every input check, nothing computed), so checking it adds no evaluation. Reading the
  input reports the first field `serde` cannot read as `serde` reports it (ADR 0013), and
  every other wrong type, missing field and unknown enumeration value, each as `serde` would
  report it alone; a decimal string outside the number grammar of G7 is a wrong type. The
  input is also walked against the method's schema, and every unknown key, every key repeated
  in an object and every object given as a positional array is reported. The method's own
  checks still run on the fields that were read. Each refused value is replaced by a value its
  schema accepts, only so that the input can be read, and no such value ever decides an error
  that is reported: every error declares the fields it depends on (its `pointer`, its
  `pointers`, and the fields it otherwise read, such as the projection that decides which
  fields a stage takes; these are not part of the report), and an error is reported only when
  none of them is a refused field, a field within one or a field that holds one (an error that
  declares no field is not reported beside reading errors). A key with a
  rename suggestion stands for the field it names: that field counts as refused, and its own
  missing entry has `pointers` `[field, key]` and the rename as its fix. The declarations are
  complete, which a property test checks on golden inputs: an error that does not declare a
  field is the same whatever value that field has, refused by the method or not, or whether it
  is left out. A check therefore never stops at a refusal before an independent check: the
  form of a group of fields and the range of each field given are checked apart. An analysis
  does not check a variable or override pointer (`FM-E015`) against a value of `base_input`
  that reading refuses, at the pointer or above it; that refusal is reported under
  `/base_input`. A misspelt key that is the only key of a single-key choice is one entry,
  `unknown_field` at the key, without a `length` entry for the choice it leaves empty.
  One condition is one entry: an object given as an array is one error at the object, a
  condition met again is not repeated, and a refused tag is the only entry of its object. A
  repeated key and a positional array are refused in every method, never read with the last
  value or by position. An error of the computation (an overflow, a solver that does not
  converge, a defect) never sits in `errors` next to input errors: it is reached only by an
  input without errors, and it stops the computation and is reported alone. When an input
  error and a computation error met earlier coexist, the input error is reported, so the
  top-level error of such an input differs from the one reported before this rule.
  The few input conditions that only the computation can find (listed in the error reference)
  are reported alone, like a computation error.

#### Maintainer decision of 2026-11-17
Recorded with issue #370. Item 1 replaces the rule that `errors` follows the order of the
checks; item 2 was approved later the same day, with the review of the pull request.

1. **Canonical order of the report (amends G5).** The entries of `errors` are in a canonical
   order, which the order of the keys of the input does not change (principle I): the entries
   without a `pointer` first; then by `pointer`, token by token as RFC 6901 writes it, an array
   index compared as a number and before a name (`/periods/2` before `/periods/10`; `01` is a
   name, not an index); then by `code`; then by `message`. Entries equal on these three are
   ordered by `reason`, then `pointers`, `expected`, `fix` and `missing_any_of`, so the order is
   total. The top level equals the first entry. The order of the checks still decides which errors are found, never where they are
   listed, so the first entry is no longer the error a single report would give. G5 above
   states the rule as amended.
2. **Single-key choices given two keys, and replaced values (amends G5).** A choice written as
   an object with one key (an object of optional fields with `maxProperties` 1, such as the DCF
   `terminal`, or an externally tagged choice, such as the techniques of `tv.compare`, `growth`
   and `timeline` of `series.project`, `destination` and `split` of `statements.reorganise`)
   that is given two keys or more of the choice is one entry, `length` at the choice, whose
   message names the keys found in alphabetical order, with the choices in `expected`, whatever
   the keys hold. The choice is refused as a whole: nothing within it is reported. Each key that
   is not one of the choices is its own `unknown_field` entry at the key, with the message of
   any unknown field. The same in every method and in any order of the keys; the DCF `terminal`
   reported `conflict` before. Every location where the reading puts a value in place of a
   refused one counts as refused, also when the error is located elsewhere; an error found
   before the reading knows that its object is refused is dropped like one found after. A check
   that compares a field with a refused one is skipped, also when the refusal comes from another
   check of the same method (the shared rate of `tv.compare`).

#### Maintainer decision of 2026-12-23
Recorded with issue #200 (SPEC-0008 Amendment A, open question A7, decided as recommended).

**Where an error of the evaluated method points (amends G5).** An analysis writes values into
`base_input` (the goal seek variable at each point, the axis values of a table cell, the
overrides of a scenario, the low or high value of a tornado variable). An input pointer that
the evaluated method reports at a value the analysis wrote names the field of the analysis
that supplied it (`/bracket/0`, `/bracket/1` or `/bracket`; `/rows/values/i`,
`/columns/values/j`; `/scenarios/k/overrides/m/value`; `/variables/k/low` or
`/variables/k/high`); any other pointer is under `/base_input`. The rule applies to the
report (`pointer`, `pointers`, `missing_any_of`), to warnings, `not_computed` and checks; the
report keeps the canonical order of item 1 of the decision of 2026-11-17 on the located
pointers, two entries made equal
being one. The message and the fix keep the pointers within `base_input` after the clause
`<method> on base_input: ` or `<method> on base_input with <p> = <v>, ...: `. The structure of
the report does not change, so no new ADR. The four analyses take version 4 (SPEC-0008 R29,
clarified on 2026-12-23): goal seek and tornado because their pointers change for the same
input, sensitivity and scenarios because the error recorded in a cell or a scenario gains
fields; one method version gives the same output in every release.

A new meaning gets a new code; a new location keeps the code of its condition (ADR 0013).
Python, the CLI, MCP and function calling pass the whole report. The cells of an analysis table
and the scenarios keep their compact `{code, message, pointer, pointers, reason}`, the first
entry of the located report, which is part of the output of the analysis methods.

### G6. Shapes that language models fill well
Flat objects, at most four levels below the root. A choice among options is an enum field
(`kind`) plus optional fields validated at run time, not a `oneOf` of objects. No positional
alignment between arrays: entries are keyed by date or id. Enum values are `snake_case`
English, each with a description that tool definitions keep. One name per concept across
methods: `label` + `value` for a labelled amount, `periods` only for a count, `date` as ISO
8601 `YYYY-MM-DD`. Every input schema carries the examples of G1.

### G7. Units and one number grammar
Every description states the unit: currency amounts with their sign rule, rates as decimal
fractions per period with an example (0.09 = 9%), counts with their range. A decimal is a
JSON number or a string matching `^-?\d+(\.\d+)?([eE][+-]?\d+)?$`, in the schema, the core
and every adapter alike: decimal point, no thousands separators, no currency symbols.
Decimals are returned as strings. Each decimal the engine writes has one canonical text: no
trailing zeros, no decimal point for a whole number, zero written `0` without a sign, never an
exponent (ADR 0019). A decimal with more digits than the engine's decimal holds
(more than 28 decimal places, or 28 to 29 significant digits) is accepted and rounded as it is
read, half away from zero at the first digit that does not fit (the rule of the parser), once
for every method and adapter, and reported as a warning naming the field, the value given and
the value used (maintainer decision of 2026-11-10, #279). Until the envelope gains
`diagnostics.warnings` (#259), the warning is a `warning: ` convention, as every other warning.
Note of 2026-11-17: #259 (SPEC-0012) delivered `diagnostics.warnings`; the rounding is warning
`FM-W001`, echoed in the conventions as `warning FM-W001: ...` (see the warning codes).
A value too large for a decimal is refused. A number the engine outputs always fits, so a
result fed back as an input is read unchanged.

### G7.1 Refuse, warn or accept
Maintainer decision of 2026-11-28, recorded with SPEC-0014. The engine treats a value it reads
in one of three ways:

1. **Certainly wrong: refused.** The error names the field and says how to fix it.
2. **Valid, but possibly not what the caller meant: accepted and warned.** The warning names the
   value read and the alternative reading, for example `"12.500"` read as 12.5, where an Italian
   reading gives 12500 (`FM-W018`).
3. **Certainly right: accepted silently.**

A local format is never guessed: it is declared. The run option `number_format` (`standard`,
the default, or `it`) states how decimal strings are written, and the result records it in
`meta.number_format` (constitution VII, practice that varies across jurisdictions is an explicit
profile; IX, no value interpreted by guesswork). New profiles are new values of the option. G10.3
and G10.5 apply this rule to the domain of a value; G7.1 applies it to how the value is written.

### G8. Versioning of inputs and outputs
The method version is bumped on a numerical change, on a breaking input change, and on an
output field that is removed, renamed, retyped or becomes nullable. A new optional input
field and a new output field are additive. Input and output schemas are both snapshotted
(`schemas/<method>/v<N>.json` and `v<N>.output.json`); the immutability rules of ADR 0009
apply to both. The MCP `_meta` of each tool reports the method version beside its status.
A value added to an output enumeration is additive and a value removed is breaking, so
clients accept enumeration values they do not know (maintainer decision of 2026-11-09).

### G9. Interoperability between methods
When a method produces what another consumes, the producing spec names the consuming field,
the type is reused rather than copied, and a golden case chains the two methods.

### G10. The floor: what is never accepted
Best effort has a floor. Below it the method refuses with an error instead of returning a
result that looks complete and is not.

1. **Minimum input.** Each spec states the minimum input of the method's headline output (for
   example: `dcf.fcff`, the flows and a discount rate; `statements.reorganise`, one year with
   at least one amount of the balance sheet or the income statement; a `ratios.*` method, its
   method choices and the terms of at least one ratio). An input below that minimum is refused
   with a dedicated stable error code (the next free one) that lists the alternative minimum
   sets (`missing_any_of`) and states the fix. A result made only of `null` values is never
   returned.
2. **No headline from defaults alone.** A headline result that no value given by the user
   influences is refused in the same way: defaults complete an input, they never replace it.
3. **Present and invalid is an error, never a repair.** A value outside the domain of its
   formula (a rate at or below −100%, a growth rate at or above the discount rate in a
   perpetuity, a negative amount where the field is unsigned), totals that contradict their
   parts, an unknown field, an Italian thousands separator or a binary float in a money field:
   each is refused with its code, its pointer and the fix. The engine never clamps, rounds
   away or reinterprets such a value. Digits beyond the precision of a decimal (G7) are not
   such a value: the number is inside its domain, and its rounding is reported, never silent.
4. **Order and units are never guessed.** Several years without their closing dates, and
   amounts whose unit (units, thousands, millions) is ambiguous, are refused rather than
   ordered or scaled by assumption.
5. **Plausible but unusual is a warning, not a refusal.** A value inside the domain of the
   formula but outside common practice (for example a discount rate above 50%, a terminal
   value above 90% of the enterprise value) is accepted with a warning: the analyst decides.

### Not decided here
A version pin supplied by the client (`expect_version`, with a new error code), the handling
of a Python `float` by the SDK, and a default for `balances` in the ratios are left to the
follow-up specs and to the maintainer.

Note of 2026-11-28: the handling of a Python `float` is decided by SPEC-0014 R33 (warning
`FM-W017` on every channel, the value read from its shortest decimal text). The declared number
format is decided by SPEC-0014 R34 to R37, and the tools generated per number format by R38
(see G7.1).

## Consequences
+ An agent learns one contract: where a result says what it does not contain and why, which
  defaults were applied, and which field to correct, without parsing English.
+ No hidden assumption: an equity value computed without a net financial position says so in
  `meta.defaults_applied` and in a warning.
+ A floor that every method shares: an input too thin to support the headline result is
  refused with the minimum set and the fix, never answered with a plausible-looking number.
+ Statements copied from a filing in its printed order are valued correctly.
+ The breaking changes cost nothing to users, because no contract has been released.
− Five or more method versions and their schemas are added in one batch, and every adapter
  changes its result and error decoding at once.
− Golden cases whose expected output changes shape are protected: the approval of each version bump must name
  the cases it covers before they are added or changed.
− Run-time validation of `kind` fields replaces part of what `oneOf` expressed in the schema,
  so the core carries more validation code and tests.
− Earlier method versions keep their shapes; the guidelines bind only new versions.
