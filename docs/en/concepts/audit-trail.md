# The audit trail

--8<-- "docs/_includes/development-version.md"

Every result is an envelope with five parts, in this order (ADR 0014 G4; envelope version 2):

```json
{
  "method": "dcf.fcff",
  "value":   { "value_of_operations": "1421.48…", "equity_value": "1221.48…", "...": "..." },
  "explain": {
    "formula": "Value of operations = Σ FCFF_k × DF_k + TV_N × DF_TV; ...",
    "conventions": ["timing: end of period (flow k discounted at t = k)", "..."],
    "steps": [ { "label": "Period 1: present value", "formula": "120 / (1 + 0.1)", "value": "109.09…" } ]
  },
  "diagnostics": { "not_computed": [], "warnings": [], "checks": [] },
  "meta": { "engine_version": "…", "envelope_version": 2, "method_version": "7", "method_status": "available",
            "input_hash": "b963…", "number_format": "standard", "arithmetic": "decimal, 96-bit mantissa…",
            "defaults_applied": [] }
}
```

- **`value`** holds the results, exact, as decimal strings, each in its
  [canonical text](#one-text-for-a-decimal). Its JSON Schema documents every
  field with its unit (`fairmark schema <method> --output`, `fm.output_schema(method)`); in
  Python, `result.value` is decoded by it: each decimal becomes a `Decimal`, and labels, ids,
  versions, pointers and messages stay text even when they look like numbers.
- **`explain.steps`** lists each intermediate calculation with the actual numbers substituted.
  An analyst can recompute any step by hand; an agent cites them instead of recomputing. A
  present value is shown as the division performed, `120 / (1 + 0.1)`; the explain of a curve
  of period rates is a chain (see [below](#the-explain-of-a-curve)).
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
    could supply it in the form given), `out_of_range` (its value exceeds the decimal range,
    about 7.9 × 10^28, while the other outputs fit) or `not_representable` (its value fits the
    decimal range, but its rounding as requested, for example the rounding a loan agreement
    states for a covenant, is not exactly representable in the decimal type, 28 to 29
    significant digits). An `out_of_range` entry, and only such an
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
- **`meta.arithmetic`** states the arithmetic of the result: decimals with a 96-bit mantissa,
  the building blocks computed exactly and rounded once with ties to the even last digit, and
  the working width and the number of terms of the logarithm and the exponential (the full
  text and the guarantee of each operation are in
  [precision of computed values](determinism.md#precision-of-computed-values)).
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
  and the default is not part of `meta.input_hash`. `ratios.debt_service` likewise lists a
  `reserve_balance` not given, taken as zero with a warning (SPEC-0007 R13): the default is
  reported and not written into the input, so it is not part of `meta.input_hash`, and a
  reserve given as `"0"` has another hash. A method that maps input items to
  destinations also lists there each item given whose destination is a documented default:
  `pointer` is the pointer of the item, `value` the destination, and the convention says
  "assigned to" instead of "not given, set to" (SPEC-0005 R8, see
  [`statements.reorganise`](../methods/statements-reorganise.md#defaults)).

  Every method lists every documented default it applies (issue #604). A default that the
  input schema states with the `default` keyword is written into the input that
  `meta.input_hash` covers. A default that only the field's description states is reported and
  not written into the input, so `meta.input_hash` is the same as when the field was not
  listed: the debt beta of `coc.beta_relever`, `coc.beta_peers` and of `relever` in
  `coc.cost_of_equity` (0); the country risk premium (0), the country exposure (1), the size
  premium (0) and the specific risk premium (0) of `coc.cost_of_equity`; the growth of
  `tvm.annuity` and `tvm.perpetuity` (0); the present value and the payment of
  `tvm.future_value` (0, when the other is given); the guess of `tvm.irr` and `tvm.xirr`
  (0.1); the day count (`act_365_fixed`) and the compounding (`annual`) of `tvm.xnpv` and
  `tvm.xirr`; the valuation date of `tvm.xnpv` (the earliest flow date); the growth and the
  residual value of `tv.limited_horizon` (0), also in `tv.compare`; the balloon amount of
  `loans.instalment` and `loans.amortisation_schedule` and the principal grace periods of the
  latter (0, not with `bullet`, which takes neither). One rule holds for every method: a
  default is listed when the schema states it as a value, with the `default` keyword or as
  "Default: <value>" in the field's description, an empty list included when the description
  states `[]` as the value (the lists of the DCF methods); a default stated as "none" assigns
  nothing and is not listed, because its absence means that the field is not used (a growth
  cap, a rounding, the adjustments of `statements.reorganise`). The method's own conventions
  do not repeat a default: a value not given is reported once, by its "default:" line.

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

## The explain of a curve

With a different rate for each period (`tvm.present_value` with `period_rates`, `dcf.fcff` and
`dcf.fcfe` with a rate per period) the explain is a chain, one step per period, so its length
grows with the horizon and not with its square:

| Step | Formula | Value |
| --- | --- | --- |
| Period 1: cumulative growth G_1 | `1 + 0.1` | `1.1` |
| Period 2: cumulative growth G_2 | `G_1 × (1 + 0.11)` | `1.221` |
| Period 2: discount factor | `1 / G_2` | `0.819000819000819000819000819` |
| Period 2: present value | `135 / G_2` | `110.56511056511056511056511057` |

`G_k` is the cumulative growth to the end of period k. A flow at the end of period k divides by
`G_k`, at the beginning by `G_(k−1)`, at mid period by `G_(k−1) × (1 + r_k)^0.5`. Every value
shown, `G_k` included, is computed from the exact growth and rounded once; the rounded `G`
shown never enters another value. Two consequences, stated in `explain.conventions`:

- recomputing the formulas exactly gives every value shown;
- recomputing a step from the rounded values of the steps it refers to gives its value within
  0.5 + max(5, 4 / G) units of its last digit, where G is the value shown that the step
  divides or multiplies by: 5.5 units when that G is at least 0.8. A growth rounded to the
  decimal grid has a relative error of up to about $6.3 \times 10^{-29}$, which a value of 29
  significant digits turns into a few units.

A `G` beyond the decimal range or below its precision is kept exact: its step says so and shows
the largest decimal (a lower bound) or 0 (its limit), and a step that divides by it says that it
divides by the exact `G`. With one rate for every period the explain keeps the power,
`100 / (1 + 0.1)^3`.
