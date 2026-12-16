# The audit trail

Every result is an envelope with five parts, in this order (ADR 0014 G4; envelope version 2):

```json
{
  "method": "dcf.fcff",
  "value":   { "value_of_operations": "1421.48…", "equity_value": "1221.48…", "...": "..." },
  "explain": {
    "formula": "Value of operations = Σ FCFF_k × DF_k + TV_N × DF_TV; ...",
    "conventions": ["timing: end of period (flow k discounted at t = k)", "..."],
    "steps": [ { "label": "Period 1: discount factor", "formula": "1 / (1 + 0.1)", "value": "0.909…" } ]
  },
  "diagnostics": { "not_computed": [], "warnings": [], "checks": [] },
  "meta": { "engine_version": "…", "envelope_version": 2, "method_version": "4", "method_status": "preview",
            "input_hash": "b963…", "number_format": "standard", "arithmetic": "decimal…",
            "defaults_applied": [] }
}
```

- **`value`** holds the results, exact, as decimal strings, each in its
  [canonical text](#one-text-for-a-decimal). Its JSON Schema documents every
  field with its unit (`fairmark schema <method> --output`, `fm.output_schema(method)`); in
  Python, `result.value` is decoded by it: each decimal becomes a `Decimal`, and labels, ids,
  versions, pointers and messages stay text even when they look like numbers.
- **`explain.steps`** lists each intermediate calculation with the actual numbers substituted.
  An analyst can recompute any step by hand; an agent cites them instead of recomputing.
- **`explain.conventions`** states every choice that changes the number (timing, terminal
  value discounting). Conventions are never implicit.
- **`diagnostics`** says what the result does not contain, what the reader could miss and what
  was verified, in three lists that are always present, empty when there is nothing to report:
  - `not_computed`: one entry per output not computed, `{pointer, reason_code, reason,
    missing_any_of, permitted}`. `pointer` is the output from the envelope root
    (`/value/...`); `reason_code` is `missing_input` (the inputs that would make it computable
    are in `missing_any_of`, alternative sets of input pointers), `choice_required` (a
    treatment to give, with its permitted values in `permitted`), `not_defined` (a given term
    makes a ratio not defined, for example a negative equity), `not_applicable` (no input
    could supply it in the form given) or `out_of_range` (its value exceeds the decimal range,
    about 7.9 × 10^28, while the other outputs fit). An `out_of_range` entry, and only such an
    entry, carries `inputs_to_change_pointers`: the inputs given, from the root of the input
    sent, whose change can bring the value into the range. Ordered by pointer.
  - `warnings`: `{code, pointer, message}`, with a stable code `FM-Wnnn` documented in the
    [warning codes](../reference/warnings.md); each is echoed in `explain.conventions` as
    `warning FM-Wnnn: <message>`. The schema constrains `code` to `^FM-W[0-9]{3}$` and names
    the code catalogue with `x-fairmark-codes`; it does not enumerate the codes, so a client
    accepts a code a later release adds.
  - `checks`: every relation the method verified, `{id, status, pointer, pointers}`, `status`
    `reconciled` or `not_checked` (a relation that fails is an error, `FM-E026`, never a
    check).
- **`meta`** makes the result reproducible: the same `input_hash` with the same versions
  always yields the same value. `meta.method_status` states whether the method was
  `available` or `preview` when it ran (see
  [method status](../project/releases.md#method-status)); report a preview result as such.
- **`meta.envelope_version`** is the version of this envelope: a change of `explain`,
  `diagnostics` or `meta` follows the versioning rules against it, not against the method
  version (snapshot `schemas/envelope/v2.json`). Version 2 added `meta.number_format` and the
  pattern of every error and warning code; version 1, published with 0.1.0-alpha.1, is kept in
  `schemas/envelope/v1.json` (see [migration](../reference/migration.md)).
- **`meta.number_format`** is the format the decimal strings of the input were read in,
  `standard` or `it`, always present, `standard` when the run option is not given (see
  [number formats](../reference/number-formats.md)). It is not an input field: it is not in
  `meta.defaults_applied` and does not change `meta.input_hash`.
- **`meta.defaults_applied`** lists the documented defaults the engine filled in because their
  fields were not given, in input order (a depth-first walk of the input, objects in the
  property order of the method's input schema, arrays by index, the same for every method):
  for each, `pointer` (its JSON pointer, for example
  `/timing`), `value` (the value filled in, as it would be written in the input) and `reason`
  (one line). Each is also the first entries of `explain.conventions`, starting with
  "default:". The list is empty when no default applies, as for every method without
  documented defaults; a field given explicitly always prevails and is never listed. The DCF
  methods use it for their minimal input (SPEC-0001 Decision 24, see
  [`dcf.fcff`](../methods/dcf-fcff.md#minimal-input)); `dcf.fcff` also lists a net financial
  position not given, subtracted as zero with a warning (Decision 25): for this entry `value`
  (`"0"`) is the amount subtracted, not a value to write in the field, which is a structure,
  and the default is not part of `meta.input_hash`. A method that maps input items to
  destinations also lists there each item given whose destination is a documented default:
  `pointer` is the pointer of the item, `value` the destination, and the convention says
  "assigned to" instead of "not given, set to" (SPEC-0005 R8, see
  [`statements.reorganise`](../methods/statements-reorganise.md#defaults)).

In Python, `result.steps`, `result.conventions`, `result.diagnostics` and `result.meta` hold the
same trail as data, with `result.not_computed`, `result.warnings`, `result.checks` and
`result.defaults_applied` as lists.

## One text for a decimal

Every decimal the engine writes, in a result or in an error report, has one canonical text
(ADR 0019):

- no trailing zeros after the decimal point: `906.25`, never `906.250000`;
- no decimal point for a whole number: `96`, never `96.0`;
- zero is `0`, without a sign, whatever the calculation that produced it;
- a leading zero before the point (`0.5`, never `.5`) and never an exponent, a `+`, a
  thousands separator or a currency symbol.

As a pattern: `^-?(0|[1-9]\d*)(\.\d*[1-9])?$`. Two equal numbers have the same text and two
different texts are two different numbers, so two results can be compared as text: in a
snapshot test, in a hash of the JSON, in a textual diff of an audit file.

The rule holds everywhere in the output: `value`, the `value`, `formula` and `label` of every
step, `explain.formula`, `explain.conventions`, `diagnostics`, `meta.defaults_applied`, the cells
of an analysis, and the `message`, `expected` and `fix` of an error report. What follows from
it:

- **The scale carries no information.** An amount rounded to the cent is written `100.5`, not
  `100.50`. That it was rounded, and how, is told by the convention and by the input that asked
  for it. Presentation with a fixed number of decimals belongs to the client.
- **Decimal or integer is told by the schema, never by the text.** A decimal field is a string,
  also when its value is whole (`"96"`); a count of periods or of iterations is a JSON number.
- **An input shown again is the number read.** A rate sent as `"0.050"` appears as `0.05` in a
  formula, in an output that repeats it and in a message. The text the caller sent appears only
  as a quotation, between double quotes and character for character, where a message reports
  what was sent: the value given of warning `FM-W001`, the string of `FM-W018`, a string that
  is refused. The engine writes double quotes of its own in two places, and the decimal
  between them is canonical like any other: a documented default shown as it would be written
  in the input (`set to "0"`), and the example of a decimal string in an `expected` entry
  (`a string such as "0.1"`).
- **No number changes.** The canonical text is applied as the result leaves the engine, never
  to a value inside a calculation.

One limit. `solved_input` of [`analysis.goal_seek`](../methods/analysis-goal-seek.md) is an
input to run again, not a result, and it is not rewritten: the decimals of `base_input` keep
the digits the caller wrote (a JSON number becomes a string of the same digits), and the
solved variable has the scale the search produced, so it may read `"0.1000"` where `solution`,
the same number in canonical text, reads `"0.1"`.

`fairmark verify` compares the stored `value` in its canonical text: a result stored by
0.1.0-alpha.1, whose decimals had trailing zeros, verifies when its numbers are the same.
