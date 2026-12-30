# Error codes

--8<-- "docs/_includes/development-version.md"

Codes are stable: once released, a code never changes meaning. Every adapter (Python, CLI, MCP,
function calling) reports an error as the same report, described below: the code, the message
and the fields a client needs to correct the input without reading the message. Messages name
the field to correct by its JSON pointer (RFC 6901), for example `/stages/0/flows/1`, and state
the fix. For a method evaluated by an analysis, the `pointer` of the report starts at the root
of the analysis input: at the field of the analysis that gave the value refused (a bracket end,
an axis value, an override, a low or high value), otherwise under `/base_input` (for example
`/base_input/wacc`); the message keeps the pointer within `base_input`, after a clause that
names that input (see [Errors of the method an analysis evaluates](#errors-of-the-method-an-analysis-evaluates)).

## The error report

A refused call returns `{"error": <report>}` (ADR 0014 G5):

```json
{"error": {
  "code": "FM-E001",
  "message": "invalid input: `number_of_instalments` must be between 1 and 10000 (got 0)",
  "pointer": "/number_of_instalments",
  "pointers": [],
  "reason": "range",
  "expected": ["a whole number from 1 to 10000"],
  "fix": null,
  "errors": [
    {"code": "FM-E001",
     "message": "invalid input: `number_of_instalments` must be between 1 and 10000 (got 0)",
     "pointer": "/number_of_instalments", "pointers": [], "reason": "range",
     "expected": ["a whole number from 1 to 10000"], "fix": null},
    {"code": "FM-E001", "message": "invalid input: `principal` must be greater than 0 (got 0)",
     "pointer": "/principal", "pointers": [], "reason": "range",
     "expected": ["an amount greater than 0"], "fix": null}
  ]
}}
```

| Field | Content |
| --- | --- |
| `code` | The stable code of the table below. |
| `message` | What is wrong and, where known, how to fix it, in English. The same text as before the report gained the other fields. |
| `pointer` | JSON pointer of the field to correct, always from the root of the input you sent (inside an analysis, the field of the analysis that gave the value refused, otherwise under `/base_input`, [below](#errors-of-the-method-an-analysis-evaluates)); `""` (the empty pointer) for the input as a whole, for example an input that is not an object. It is `null` only for a text that is not JSON (`reason` `syntax`, the message gives the line and column), for an error raised during the computation that no single field causes (for example `FM-E005`, an `FM-E008` of a value beyond the range in a method that does not locate it (listed under "A value beyond the decimal range" below), `FM-E012`, or an `FM-E026` whose message names only items taken as zero because they are not given), for `FM-E027`, which names its inputs in `missing_any_of` (except when a misspelt key stands for a field that is a set alone: the entry is then at that field and the key, with the rename as its fix, as for a missing field), for an `FM-E001` `duplicate` of a member `params`, `name` or `arguments` written twice in an MCP request (the request is not the input), for `FM-E029`, an MCP transport that does not deliver the request text (the call is not an input), and for `FM-E007` when the method id is not part of the input (the method argument of the CLI, of `fairmark.run` or of a tool call; inside an analysis it is `/method`). |
| `pointers` | Every field of a relation: both sides of an `FM-E026` reconciliation, both fields of a conflict, a value and the field its domain depends on (a nominal `/rate` and its `/compounding`, when given, or `/from`, a technique of another basis and `/basis`, `metric_value` and `metric` of an exit multiple), a missing field and the misspelt key that stands for it; empty when the error concerns one field. Every field that `pointer` and `pointers` name is in the input you sent, or is a field to give (`reason` `missing` or `requires`, for example `/inflation` of `FM-E024`), defined by the input schema; a `requires` entry is located at a field you sent. A field left to its default (a `compounding`, `timing`, `terminal` or terms field not given, an item of the statements taken as zero) is never named, though the message may say which default was used, and a conflict names only the fields given. |
| `reason` | The sub-kind of the error (values below), which tells apart the conditions that share a code, above all `FM-E001`; `null` when the code has one meaning only. |
| `expected` | A list of strings. When the accepted values form a closed list, the literal values: the values of an enumeration (`reason` `enum`, and the method ids of `FM-E007`), the fields an object accepts (`unknown_field`, the tag of an internally tagged object included), the keys of a choice written as an object with one key (`length`, `unknown_field`). Otherwise short descriptions of the accepted form in plain words, for example `"an amount greater than 0"` or `"a whole number of 0 or more"`, never a Rust type name. Empty when not known. When the message also quotes accepted values, `expected`, not the message, is the complete list. |
| `fix` | One sentence that resolves the error; `null` when the message is the only guidance. Its wording is guidance and may change between releases; rely on `code`, `pointer` and `reason`. |
| `missing_any_of` | `FM-E027` only: alternative sets of input pointers, any one of which lifts the input above the minimum of the method, for example `[["/closing/cash"], ["/closing/current_assets"]]`. |
| `errors` | Every error found, at least one (`minItems` 1), in the canonical order below; the first is the top-level report itself. The entries have no `errors` of their own. |

**Order of the entries.** The entries of `errors` are in a canonical order, so that the order
of the keys of the input changes nothing in the report (ADR 0014 G5, maintainer decision of
2026-11-17): the entries without a `pointer` first; then by `pointer`, token by token as RFC
6901 writes it, an array index compared as a number and before a name (`/periods/2` before
`/periods/10` and before `/periods/total`; `01` is a name, not an index); then by `code`; then
by `message`; entries equal on these three by `reason`, then `pointers`, `expected`, `fix` and
`missing_any_of`, so the order is total. The top level is the first entry. The order in which the method checks its input
decides which errors are found, never where they are listed: the first entry is not
necessarily the error a single check would have stopped at.

**Every input error, in one call.** Every method validates its whole input before it computes
anything: the validation goes on after a refusal and reports every error it finds. A check that
needs a refused input is skipped (for example the count of the rates when a DCF stage is refused,
the comparison of a growth with a rate that is itself refused, or the rest of an adjustment whose
amounts are not one per year); a check that does not is still made (a refused `wacc` does not
hide a refused terminal growth, a refused `principal` does not hide a rate out of range).

- **Reading the input.** Every field that cannot be read is reported: the first as `serde`
  reports it (ADR 0013), and every other value of the wrong type, missing required field and
  unknown value of an enumeration, each with the message, pointer, reason, `expected` and `fix`
  it would have if it were the only error. The text is also read as JSON and walked against
  the schema of the method, and every unknown key, every key given twice in one object and
  every object given as a positional array is reported, each with its pointer. An unknown key
  comes with the fields its object accepts in `expected` and a `fix` that names the closest
  accepted field when the key looks like a typing error, ignoring case (for example "rename
  `wac` to `wacc`"). `reason` `syntax` is given only for a text that is not JSON; a value of
  the wrong kind for a choice (`true` for `timing`, or an object for `formula`) is `enum` at
  its field with the values. A field has the same reason and `expected` wherever it is: inside
  a technique of `tv.compare` as in the technique given directly.
- **Reading errors and the checks of the method.** When the input cannot be read, the checks of
  the method still run on the fields that were read, and their errors are reported with the
  reading errors: a `"+0.1"` for one rate does not hide a tax rate of -1. Each refused value is
  replaced by one its schema accepts only so that the input can be read, and that value never
  decides an error that is reported: the value is refused where it is put (a technique of
  `tv.compare` with two keys is replaced as a whole, so nothing within it is reported beside its
  `length` entry). Every error depends on
  known fields: its `pointer`, its
  `pointers` and the fields its check otherwise read (for example the projection of a stage,
  which decides the fields the stage takes). It is reported only when none of these is a
  refused field, a field within one or a field that holds one: with `compounding` refused, the
  rule for `rate`, which depends on it, is not checked; with `stages/0/periods` refused, a
  `cost_of_equity` of -5 is still reported. A check never stops at a refusal before a check
  that does not depend on it.
- **A misspelt key stands for its field.** A key with a rename suggestion (`wac` for `wacc`)
  counts as the field it names: no check that depends on that field is reported, and when the
  field is required, its `missing` entry has `pointers` `[field, key]` (for example
  `["/wacc", "/wac"]`) and the same fix as the key, "rename `wac` to `wacc`".
- **One entry per condition.** An object given as an array is one `type` error at the object,
  with no error for its elements. A condition met more than once (a constant growth checked
  for every period) is reported once. When the tag of an object is refused (the `kind` of an
  adjustment of `statements.reorganise`, missing or unknown), the tag error is the only entry of
  that object, with its unknown keys: its other fields depend on the kind and are not guessed.
  An unknown key of such an object lists in `expected` the fields of every kind.
- **Number grammar.** A decimal is a JSON number or a string with the number grammar of ADR
  0014 G7, `^-?\d+(\.\d+)?([eE][+-]?\d+)?$`: decimal point, digits on both sides of it, an
  optional exponent with an optional sign (`"1E-7"`, `"1e+3"`), no other sign than a leading
  minus, no thousands separators and no currency symbols. A string outside it (`"+0.1"`,
  `".1"`, `"1."`, `"1_000"`, `"1,000"`) is `type` at its field, in every method; for a decimal
  comma or several points (`"1.000,5"`, `"1.000.000"`) the `fix` names the Italian number
  format. The `pattern` of every decimal field of the input schema of each current method
  version is this grammar, taken from the definition the engine reads with, so validating an
  input against its schema accepts exactly the strings the engine accepts; the snapshots of
  0.1.0-alpha.1 publish `[eE]\d+`, without the sign of the exponent (see
  [migration](migration.md)). A string
  written as one Italian thousands group in an amount field (`"12.500"`) is read as written and
  raises warning `FM-W018` (see [warning codes](warnings.md)).
- **`null` is the same as absent.** A `null` member of an object reads as if the field were not
  given, at every depth: an optional field is not given (one with a documented default takes
  it, listed in `meta.defaults_applied`), and a required field given as `null` is `missing` at
  its pointer. An element of an array is not a member: `null` in a list is `type` at the
  element's pointer, in every method. The input schemas admit `null` for every property that is
  not required.
- **Digits beyond what a decimal holds.** A decimal holds 28 decimal places and 28 to 29
  significant digits. A value with more digits, as a string or as a JSON number, is accepted
  and rounded as the input is read: the digits that fit are kept and the first digit dropped
  decides, 5 or more rounding away from zero (round half away from zero, the rule of the
  `rust_decimal` parser). The rounding is never silent: warning
  [`FM-W001`](warnings.md) of `diagnostics.warnings` names the field, the value given and the
  value used, echoed in the conventions as ``warning FM-W001: `/rate` has more digits than a
  decimal holds: given "0.009166666666666666666666666667", used 0.0091666666666666666666666667,
  ...``; for an analysis the field is under `/base_input`, and a fix of the evaluated method
  added to the message starts with `<method> on base_input: `. An error says it too: when a
  field its report names (`pointer` or `pointers`) was rounded as it was read, its message ends
  with `; warning FM-W001: ` and that text, once for each such field, so an error never quotes
  a value the caller did not give without saying so; an error that names no field at all says
  it of every field rounded. The report has no other field for it.
  `meta.input_hash` is computed on the value used. A number Fairmark outputs always fits, so a
  result fed back as an input is read unchanged. A value too large for a decimal (more than 28
  to 29 digits before the point) is not rounded: it is refused as `type` at its field.
- **Ambiguous JSON is refused.** A key given twice in one object (`duplicate`, at the key) and
  an object given as an array of its values (`type`, at the array; `""` for an input that is an
  array) are refused in every method: they would be read with the last value or by position.
- **Choices written as an object with one key** (`terminal` of the DCF, the techniques of
  `tv.compare`, `growth` and `timeline` of `series.project`, `destination` and `split` in the
  `treatment_overrides` of `statements.reorganise`), one rule in every method (maintainer decision
  of 2026-11-17, ADR 0014): a key that is not one of the choices is `unknown_field` at the key, with
  the message of any unknown field, the choices and the closest one, also next to one or two keys of
  the choice; when it is the only key (`{"tv.godon": {...}}`), that is the only entry, with no
  `length` for the choice it leaves empty. No key is `length` at the object, with the choices in
  `expected`. Two keys or more of the choices are one entry, `length` at the object, whose message
  names the keys found in alphabetical order (for example `(got 2 keys: tv.gordon, tv.h_model)`),
  with the choices in `expected`, whatever the keys hold: the choice is refused as a whole and
  nothing within it is reported, in any order of the keys.
- **Analyses.** The fields of the analysis and its `base_input` are checked in one pass:
  `base_input` is checked by the method it names, through the validation alone of that method
  (every check of its input, nothing computed), and its input errors are reported under
  `/base_input` (or at the field that gave a value the analysis wrote, as stated in
  [Errors of the method an analysis evaluates](#errors-of-the-method-an-analysis-evaluates)),
  also when the analysis input itself cannot be read. Checking `base_input`
  adds no evaluation: an analysis evaluates the inner method only for its results.
  `analysis.goal_seek` checks `base_input` with the variable set at the low end of the
  bracket, the first value it evaluates, also when the analysis input itself cannot be read, so
  the value the variable replaces is never refused; an error of the method at that value is
  located at `/bracket/0`. A variable or an override that points to a
  field taking a whole number is `FM-E015` at its own field. A variable or an override that
  points to a value `base_input` refuses as it is read (a value of the wrong type, a missing
  field, a field a misspelt key stands for), or to a field within it, is not checked: the
  refusal is reported under `/base_input`, without an `FM-E015`. An unknown method (`FM-E007`) is
  the only error about it: the variables are not checked against it. The size of the request
  (`FM-E016`, an input error) is checked first: a request over the limits evaluates nothing.
  The inputs an analysis builds for its evaluations from a checked `base_input` are read by
  `serde` alone, not walked against the schema again.
- **Computation errors.** An error of the computation (an overflow, a solver that does not
  converge, a defect) is never listed next to input errors: when the input has errors, they
  are reported; only an input without errors reaches the computation, whose first error stops
  it and is the only entry.
- **Input conditions found by the computation.** A few conditions of the input can only be
  found by computing, so they are not part of the validation (nor of the check of
  `base_input` in an analysis) and are reported alone, once the input has no other error: a
  reconciliation of totals of `statements.reorganise` (`FM-E026`); a rounding too coarse for a
  loan schedule (`FM-E023`, at `/rounding/decimal_places`); for
  `loans.number_of_instalments`, an instalment that never repays the loan (`FM-E021`) and a
  count of instalments solved above the limit (`FM-E001`); a date generated by `dates.schedule`
  after 2199-12-31 (`FM-E009`); an input of a `ratios.*` method below its minimum
  (`FM-E027`).

The schema of the report is part of every result schema (`fairmark schema <method>
--envelope`, `fairmark.result_schema(method)`): `$defs/FairmarkErrorResponse`, named at the
root by `x-fairmark-error`. The cells of an analysis table and the scenarios keep their own compact report,
`{"code", "message", "pointer", "pointers", "reason"}`, which is part of the output of the
analysis methods.

### Errors of the method an analysis evaluates

An analysis (`analysis.*`) evaluates another method on `base_input` with values it writes: the
variable of goal seek at each point, the row and column values of a table cell, the overrides
of a scenario, the low or high value of a tornado variable. An error or a warning of the method
evaluated is located from the root of the request you sent (SPEC-0008 R24 to R28):

- A pointer that names a value the analysis wrote points at the field of the request that gave
  that value, so that you correct the value refused, not the base case:

  | Evaluation | Field named |
  | --- | --- |
  | Goal seek, the variable at the low end of the bracket | `/bracket/0` |
  | Goal seek, the variable at the high end | `/bracket/1` |
  | Goal seek, the variable at a point inside the bracket (the solved evaluation included) | `/bracket` |
  | Sensitivity, cell (i, j) | `/rows/values/i`, `/columns/values/j` |
  | Scenario k, override m | `/scenarios/k/overrides/m/value` |
  | Tornado, variable k at its low or high value | `/variables/k/low`, `/variables/k/high` |

- At a point inside the bracket, the value goal seek evaluated is the iterate of Brent's
  method, a number your request does not contain: the pointer is `/bracket`, and the value
  appears only in the clause of the message (`... with <variable> = <value>: `). The report has
  no other field for it.
- Any other pointer is under `/base_input`, including a pointer to an object that holds a value
  written. The base case of sensitivity, scenarios and tornado writes nothing: its errors and
  warnings are all under `/base_input`.
- Code and `reason` are those of the method evaluated, and so is `expected`, except that an
  `expected` quoting a field by its pointer is written in words, since that pointer would not
  resolve in your request (`FM-E004` of a terminal value or a perpetuity: "a growth lower than
  the discount rate"); a direct call keeps the pointer. The message and the fix keep
  the pointers within `base_input`, after a clause that names the input they refer to:
  `<method> on base_input: ` when no value was written, `<method> on base_input with <p> = <v>, ...: `
  otherwise, the values in canonical decimal text. The clause is guidance, as the message is;
  the pointers are what a client reads.
- The entries are in the canonical order of their located pointers, and two entries that become
  equal are one.

For example, a tornado on `dcf.fcff` whose growth variable (the third) has `high` `0.12`, above
a `wacc` of `0.09`:

```json
{"error": {
  "code": "FM-E004",
  "message": "dcf.fcff on base_input with /terminal/tv.gordon/growth = 0.12: `/terminal/tv.gordon/growth` (0.12) must be lower than the discount rate `/wacc` (0.09): ...",
  "pointer": "/variables/2/high",
  "pointers": ["/variables/2/high", "/base_input/wacc"],
  "reason": "range", ...}}
```

A cell of a table or a scenario that fails records the first entry of that report as
`{code, message, pointer, pointers, reason}`, located the same way; `pointer` is `null` and
`pointers` empty when the error names no field (deltas of a scenario beyond the decimal range).

### Reasons

| `reason` | Meaning | Codes |
| --- | --- | --- |
| `syntax` | The text is not JSON; `pointer` is `null` | `FM-E001` |
| `missing` | A required field, or one required by the other fields given, is absent; for `FM-E027`, no output has every input it needs | `FM-E001`, `FM-E025`, `FM-E027` |
| `unknown_field` | A field the input does not define; `expected` lists the fields accepted | `FM-E001` |
| `duplicate` | A field given twice in the same object, a repeated pointer of an analysis, or a member `params`, `name` or `arguments` written twice in an MCP request (`pointer` `null`) | `FM-E001` |
| `type` | A value of the wrong type, `null` as an element of an array that refuses it, an input that is not an object, an object given as a positional array, or a date that is not a calendar date | `FM-E001`, `FM-E009` |
| `enum` | A value outside a closed list, or a value of another kind for a choice; `expected` lists the values; an unknown method (`expected` lists the method ids); an unknown catalogue code (`expected` lists the codes) | `FM-E001`, `FM-E007`, `FM-E028` |
| `conflict` | Fields that exclude each other are given together, or contradict each other (bases, dates out of order) | `FM-E001`, `FM-E017`, `FM-E019` |
| `requires` | A field is given without the field it needs (cash flows and discount rates in different terms without expected inflation), or is not used by the choice made | `FM-E001`, `FM-E020`, `FM-E022`, `FM-E024`, `FM-E025` |
| `sign` | An amount with the wrong sign for its field | `FM-E001`, `FM-E006` |
| `blank` | A text that must say something is empty or blank | `FM-E001` |
| `range` | A number outside the domain of its field, or a rate inside its domain that a decimal cannot hold (`FM-E008`) | `FM-E001`, `FM-E003`, `FM-E004`, `FM-E008`, `FM-E009`, `FM-E010`, `FM-E018`, `FM-E020` to `FM-E023` |
| `length` | A list with the wrong number of entries (empty, too long, not one entry per period or year), or a choice written as an object with no key or with two | `FM-E001`, `FM-E002`, `FM-E025` |
| `reconcile` | Two sides of a relation that must agree differ | `FM-E026` |

Values are added, never renamed or removed: a client accepts a value it does not know. The
codes raised during the computation (`FM-E005`, `FM-E008`, `FM-E011` to `FM-E014`) have
`reason` `null`, except an `FM-E008` located at an input (below), as do `FM-E015` and
`FM-E016`, which have one meaning each; `FM-E015` still names the field that holds the
analysis pointer (`/variable`, `/output`, `/outputs/k`, an override `pointer`).

**One condition, one text.** A rule that several methods share is checked by one function of
the engine, so it gives the same code, message, `expected` and `fix` in every method; only the
field named and the value given change. The message names the field by its JSON pointer in the
input you sent, also for a technique of terminal value: given alone (`/growth`), inside
`tv.compare` (`/techniques/0/tv.gordon/growth`) or inside `dcf.fcff` and `dcf.fcfe`
(`/terminal/tv.gordon/growth`). The `fix` names no field, except that of `FM-E003`. `loans.*` and `statements.reorganise`
adopt these texts in a later change.

| Condition | Code | Message, for example | `expected` | `fix` |
| --- | --- | --- | --- | --- |
| A number of periods outside 1 to 10000 | `FM-E001` (`FM-E018` in `tv.limited_horizon`) | ``invalid input: `/periods` is 0: a number of periods must be from 1 to 10000, the largest number of periods the engine accepts`` | `a whole number from 1 to 10000` | `give a whole number from 1 to 10000` |
| A rate per period of −100% or lower | `FM-E003` | `` `/rate` is -1: a rate must be greater than -1 (-100%); rates are decimal fractions, 10% is 0.1 `` | `a rate greater than -1 (-100%)` | ``give `/rate` as a decimal fraction greater than -1`` |
| A growth of −100% or lower | `FM-E001` | ``invalid input: `/growth` is -1: a growth must be greater than -1 (-100%); growth rates are decimal fractions, 5% is 0.05`` | `a growth greater than -1 (-100%)` | `give a growth greater than -1 (-100%) as a decimal fraction (5% is 0.05)` |
| A tax rate or a weight outside 0 to below 1 | `FM-E001` | ``invalid input: `/tax_rate` is 1: it must be a decimal fraction at least 0 and below 1`` | `a decimal fraction at least 0 and below 1` | `give a decimal fraction at least 0 and below 1 (24% is 0.24)` |
| An empty list: of an analysis, of `coc.beta_peers`, `dcf.free_cash_flows`, `ratios.covenants`, `tv.compare` or `tv.liquidation` | `FM-E001` (`length`) | ``invalid input: `/scenarios` is empty: give at least one scenario`` | none | `give at least one scenario` |

In `tv.limited_horizon` the message of `FM-E018` starts with "terminal value input outside its
domain:". The upper bound, 10000, is the one maximum of every number of periods: the input
schemas state it as `maximum`.

A whole number that its field cannot hold, below 0 or above 4294967295, or a value of another
kind at a whole-number field, is an error of the reading. When the method's own check of that
field refuses 0 (for a number below 0 or a value of another kind) or 4294967295 there, the
reading states the `expected` and `fix` of that check, so the field states one range: `-1` for
`/periods` of `tvm.annuity` gives `a whole number from 1 to 10000`, as 0 does. A property test
checks it for every whole-number field of the inputs of the golden cases. When the check
accepts that value, `expected` is the range of the input schema, for example
`a whole number from 1 to 4294967295` for a `period_months` of 4294967296, with the fix of the
check of 0 when it has one. The message of an error of the reading quotes the value as written
and ends with `expected` (``invalid value: integer `-1`, expected a whole number from 1 to
10000``); the `fix` says what to give.

**A rate that a decimal cannot hold (`FM-E008` at the rate).** A rate inside its domain can
still be too close to its bound for a decimal, which holds 28 decimal places, or so large that
its growth over one year exceeds the largest decimal. Four conditions give an `FM-E008` with
`reason` `range`, `pointer` the rate given, and its compounding field (`/from`,
`/compounding`) in `pointers` when it was given; `expected` and `fix` state the rate that is
accepted:

- the base of a compounded rate: with m compounding periods a year the rate is greater than
  -m, as its domain requires, but `1 + rate / m` rounds to 0 (a rate within about
  m × 10^-28 of -m). `expected` is `a rate whose base 1 + rate / m is at least 10^-28`. It is
  never the `FM-E003` of a rate out of its domain, which the rate is not;
- the base of a rate per period so large that `1 + rate / m` exceeds the largest decimal, for
  example a rate of 79228162514264337593543950335. `expected` is `a rate
  whose base 1 + rate is at most about 7.9 × 10^28` (`1 + rate / m` with m compounding periods
  a year), and the fix asks to lower the rate and to check that it is a decimal fraction. Every
  method that checks a rate per period reports it at its own rate field (`/rate`,
  `/period_rates/k`, `/finance_rate`, `/debt_schedule/discount_rate`, `/periodic_rate`);
- the growth over one year of a rate given to a conversion (`rates.convert`, the rate form
  (a) of the loans) is 0 as a decimal: rounded to 0, for example a continuous rate of -66, or
  too small for the exponential to be evaluated, for example -100. No equivalent rate can be
  represented: returning one would reach the bound of its domain only through the finite
  precision. `expected` is `a rate whose growth over one year is at least 10^-28`; a growth
  of 10^-28 or more is converted (a continuous rate of -65). The loans never return
  `FM-E012` for it;
- the growth over one year of a rate given to a conversion exceeds the decimal range, about
  7.9 × 10^28: a continuous rate above ln(7.9 × 10^28), about 66.54, or a monthly rate above
  12 × ((7.9 × 10^28)^(1/12) − 1), about 3060. `expected` states the largest rate with the same
  compounding that is converted, computed by the engine, for example `a rate of at most
  66.542129333754749704054283659, whose growth over one year is at most about 7.9 × 10^28`;
  the fix names the growth, `e^rate` or `(1 + rate / m)^m`, and the bound it sets on the rate.

```json
{"code": "FM-E008",
 "message": "`/rate` is -66 with continuous compounding: its growth over one year is smaller than a decimal can hold (28 decimal places), so the equivalent rate with monthly compounding would reach the bound of its domain only through the finite precision",
 "pointer": "/rate", "pointers": ["/rate", "/from"], "reason": "range",
 "expected": ["a rate whose growth over one year is at least 10^-28"],
 "fix": "raise the rate `/rate` until its growth over one year, e^rate, is at least 10^-28: for this rate no equivalent rate with monthly compounding can be represented"}
```

**A result beyond the decimal range (`FM-E008` at `/periods`).** A result of `tvm.annuity`
(its present value or its factor), of `tvm.future_value` or of `tv.limited_horizon` whose value
exceeds the largest decimal, about 7.9 × 10^28, is refused for its own size: each result is one
expression of the inputs, computed exactly and rounded once, so an intermediate power or
product never causes the refusal. The error has `reason` `range`, `pointer` `/periods`, the
other inputs given that set the size in `pointers` (`/rate`, `/growth`, `/payment`,
`/present_value`, `/flow`, `/residual_value`, as the method has them and as they set the value
refused; a field left to its default is not named), `expected` `a result of at most about
7.9 × 10^28 in absolute value`, and a `fix` that names those fields. In `tv.limited_horizon`
the value of the flows and its annuity factor name `/rate`, `/growth` and `/flow`, the discount
factor from N + n to N names `/rate`, the residual value brought to N names `/rate` and
`/residual_value`, and the terminal value names all of them. The future value of
`tvm.annuity` is not refused: beyond the range it is `null` and listed in
`diagnostics.not_computed` with the reason code `out_of_range` (concepts, audit trail).

```json
{"code": "FM-E008",
 "message": "arithmetic overflow while computing the result: it exceeds the decimal range, about 7.9 × 10^28",
 "pointer": "/periods", "pointers": ["/periods", "/rate", "/present_value"], "reason": "range",
 "expected": ["a result of at most about 7.9 × 10^28 in absolute value"],
 "fix": "change `/periods` or `/rate` or `/present_value`: the result must stay within the decimal range"}
```

In `tvm.present_value` the error is located at the flow whose present value exceeds the
largest decimal, `/cash_flows/k`, or at `/cash_flows` when the sum of the present values does,
with the rate field in `pointers` (`/rate`, or `/period_rates`, every rate up to the flow
setting its factor), the same `expected` and a `fix` that names them. A discount factor
beyond the range (a cumulative growth below about 1.26 × 10^-29) is not refused when the
present value of its flow fits: the factor is `null`, listed in `diagnostics.not_computed`
with the reason code `out_of_range` and the rate field in `inputs_to_change_pointers`, and the
present values are returned.

**A value beyond the decimal range (`FM-E008` at the input that drives it).** The methods
below, with those of the paragraphs above, locate a value beyond the decimal range: an
amount is refused at the input that drives it, with the other inputs given that set its size
in `pointers`, `expected` `a result of at most about 7.9 × 10^28 in absolute value` and a `fix`
that names every field; a discount factor, a ratio or an effective growth that can be left out
is not refused but returned as `null`, listed in `diagnostics.not_computed` with the reason
code `out_of_range` and its inputs in `inputs_to_change_pointers`, with one line of
`explain.conventions` that counts them. A field left to its default is never named. A change
between two consecutive years of `statements.reorganise` (from version 4) is never refused:
beyond the range it is `null`, listed at `/value/changes/<p>/<field>` with the reason code
`out_of_range` and the balance sheets of both years (`/years/<i>/statutory/balance_sheet` or
`/years/<i>/reclassified/balance_sheet`) in `inputs_to_change_pointers`, and the rest of the
result is returned.

- `dcf.free_cash_flows` (from version 4): a value of the build-up beyond the range names the
  line items, `/periods`, with `expected` and a fix, as the DCF names the lines of a stage.
- `dcf.fcff` and `dcf.fcfe`: the present value of a flow names the discount rate given first
  (`/wacc`, `/cost_of_equity`, or the list `/wacc_per_period`, `/cost_of_equity_per_period`),
  then the input of the flow (`/stages/i/flows/j`, `/stages/i/lines/j`, or `/stages/i` for a
  projected flow); the present value of the explicit flows, the value of operations (or the
  present value of the FCFE and the terminal value), the enterprise value and the equity value
  name the discount rate, `/stages`, the terminal value when one is included
  (`/terminal/<technique>` or `/terminal/given/value`) and the bridge lines given that they
  add (`/non_operating_assets`, `/net_financial_position`, `/debt_like_items`,
  `/non_controlling_interests`); the present value of the terminal value names the discount
  rate and the terminal value. A terminal value of a technique beyond the range names the
  terminal rate (when the technique uses one), then the fields the technique names, moved to
  their place in the DCF input (`/terminal/tv.limited_horizon/periods`), or the technique and
  the last explicit flow it grows. A projected flow names its stage and `/base_flow`; a flow
  built up from line items names `/stages/i/lines`; a total of the bridge names its lines; a
  rate converted with the exact Fisher relation names the rate and the inflation. A discount
  factor of a period (`/value/periods/k/discount_factor`) or of the terminal value
  (`/value/terminal/discount_factor`) beyond the range while the present value fits is `null`,
  with the discount rate in `inputs_to_change_pointers`.
- `loans.instalment` and `loans.amortisation_schedule`: an instalment, a row of the schedule
  or a total beyond the range is located at `/principal`, with the rate fields,
  `/number_of_instalments` and `/balloon_amount` (when given) in `pointers`. In a schedule with
  `rounding`, when the same schedule without rounding fits, the error is located at
  `/rounding`: a rounded regular amount moves the balance by its rounding error, compounded
  every period. `loans.number_of_instalments` locates the principal one period before the first
  instalment at `/principal` (with the rate fields and `/timing`); an exact number of periods
  beyond the range is the refusal of more than 10000 instalments (`FM-E001` at `/instalment`).
- `tvm.npv`, `tvm.xnpv` and `tvm.mirr`: the present value or the value at t = n of a flow
  names the flow (`/cash_flows/k`, `/cash_flows/k/amount`), a sum names `/cash_flows`, each
  with the rate that moves it; the rate of `tvm.mirr` beyond the range names `/cash_flows` and
  both rates. A discount factor of `tvm.xnpv` beyond the range while the present value fits is
  `null` (`/value/flows/k/discount_factor`). `tvm.xirr` locates the sum of the flows of one
  time at `/cash_flows`, with `/day_count` when given, `expected` `flows of one time whose sum
  is at most about 7.9 × 10^28 in absolute value`. `tvm.irr` and `tvm.xirr` locate the net
  present value (the XNPV for `tvm.xirr`) of their bisection and of the check at the rate found
  at `/cash_flows`, `expected` `flows whose net present value at the rates searched is at most
  about 7.9 × 10^28 in absolute value` (not observed on seeded inputs: the grid and Newton's
  method skip a rate they cannot evaluate). `tvm.perpetuity` locates its value at `/payment`, with `/rate` and `/growth` when
  given.
- `tvm.payback`, `tvm.profitability_index`, `tvm.equivalent_annual_annuity` and `tvm.xmirr`
  (SPEC-0016, amendment A): the message names the value beyond the range, never "the result".
  A present value names its flow (`/cash_flows/k`) with `/rate`, as in `tvm.npv`; a cumulative
  value of `tvm.payback` names the flow of its period, with `/rate` for a cumulative present
  value; the net present value, the present value of the future flows, the profitability index
  and the equivalent annual annuity name `/cash_flows` with `/rate`, an annuity factor beyond
  the range `/rate` with `/cash_flows`. `tvm.xmirr` locates a discounted or compounded value at
  the first flow of its instant (`/cash_flows/k`) with the rate applied, its fix naming the
  amount, the rate and the two dates that set the time; a sum at `/cash_flows` with that rate;
  the XMIRR at `/cash_flows` with the dates of the first and the last date in `pointers`
  (`/cash_flows/i/date`), its fix naming the dates and the horizon, since a short horizon sets
  it; and the net amount of one instant at `/cash_flows`. `tvm.mirr` (version 4) names the
  modified internal rate of return. A value below the decimal precision is never `FM-E008` in
  these methods: it is 0, marked in `explain`.
- `dcf.fcff` and `dcf.fcfe` with an `entry_price`: a value of the acquisition is never an
  error, since the price is optional and never refuses the DCF. An NPV of the acquisition, or a
  flow of its IRR, beyond the decimal range is `null` (`/value/acquisition/npv`,
  `/value/acquisition/irr`), listed in `diagnostics.not_computed` with the reason code
  `out_of_range` and `/entry_price` with the bridge lines given that set its size in
  `inputs_to_change_pointers`; an IRR that cannot be isolated is `null` with the reason code
  `not_defined`. Every other output is that of the input without the price.
- `ratios.debt_service`: a present value of CFADS names its period and the discount rate, their
  sum `/debt_schedule/periods`, the sum with the reserve `/debt_schedule/reserve_balance`, the
  net financial position its balance sheet; a ratio beyond the range (a denominator too small)
  is `null` with its numerator and denominator in `inputs_to_change_pointers`.
- `series.project`: a value names `/base_value`, the stated growth and `/timeline`; a growth
  per period of a period longer than a year names the stated growth, `/growth_basis` and
  `/timeline`; an effective annual growth beyond the range is `null`
  (`/value/periods/k/effective_annual_growth`). A stated growth of its linear rule lies between
  its two ends and is never beyond the range.
- `rates.real_nominal` locates the exact Fisher relation at `/rate`, with `/inflation`.

The other methods return an `FM-E008` without a pointer for a value beyond the range, a known
gap: `coc.*`, `ratios.capital_structure`,
`ratios.liquidity`, `ratios.profitability`, `ratios.working_capital`, `statements.reorganise`,
`tv.exit_multiple`, `tv.gordon`, `tv.h_model`, `tv.liquidation`, `tv.normalised_income`,
`tv.value_driver`, and `analysis.goal_seek` with a target at the edge of the range. Inside the
DCF a terminal technique is located as above.

**A level instalment that cannot be held (`FM-E008` at the rate).** In `loans.instalment` and
`loans.amortisation_schedule` (French type) the instalment divides the amount financed by the
annuity factor of the periodic rate. A periodic rate so close to -100% that the annuity factor
exceeds the largest decimal, for example a continuous rate of -65 in form (a), whose periodic
rate is -0.9999999999999999999999999999, gives an `FM-E008` with `reason` `range`, `pointer`
the rate field given (`/rate` in form (a), `/periodic_rate` in form (b)), the fields that set
the periodic rate (`/compounding` and `/payment_frequency` in form (a)) and
`/number_of_instalments` in `pointers`, `expected` `a periodic rate whose annuity factor is at
most about 7.9 × 10^28`, and a `fix` that names every field. The instalment is never returned
as 0. A balloon amount whose present value, the balloon divided by the growth of the periodic
rate over the instalments, exceeds the largest decimal gives the same report with
`/balloon_amount` last in `pointers`, `expected` `a present value of the balloon amount of at
most about 7.9 × 10^28`, and a `fix` that asks to raise the periodic rate or to reduce
`/number_of_instalments` or `/balloon_amount`.

```json
{"code": "FM-E008",
 "message": "arithmetic overflow while computing the annuity factor of the level instalment: at this periodic rate it exceeds the decimal range, about 7.9 × 10^28",
 "pointer": "/rate", "pointers": ["/rate", "/compounding", "/payment_frequency", "/number_of_instalments"], "reason": "range",
 "expected": ["a periodic rate whose annuity factor is at most about 7.9 × 10^28"],
 "fix": "raise the periodic rate (change `/rate` or `/compounding` or `/payment_frequency`), or reduce `/number_of_instalments`: at this rate the annuity factor of the instalments exceeds the decimal range"}
```

## The code catalogue

The engine holds one catalogue of every error and warning code: its meaning, the `reason`
values it can carry, the fix, the methods that can emit it, the root a warning pointer is
written from and the engine version that introduced it. Every channel reads the same
catalogue: `fairmark codes` on the command line, `fm.codes()` in Python, the tool
`fairmark_codes` in function calling and over MCP, and the MCP resources
`fairmark://codes`, `fairmark://codes/errors`, `fairmark://codes/warnings` and
`fairmark://codes/{code}`. The lists of its codes are published in `schemas/codes/v<N>.json`, one file per version of
the catalogue; `schemas/codes/history.json` names the current version and the release of each.
In the result schemas (envelope version 2), every error `code` has the pattern
`^FM-E[0-9]{3}$` and every warning `code` the pattern `^FM-W[0-9]{3}$`, each with the
annotation `x-fairmark-codes: "urn:fairmark:schema:codes"`, which names the catalogue; so do
the `{code, message}` cells of `analysis.sensitivity` and `analysis.scenarios`. The schemas do
not enumerate the codes, so a client accepts a code a later release adds.

The engine reads the filters on every channel, `kind` (`error` or `warning`) and `code`, both
optional, `null` the same as absent:

- a code the catalogue does not hold is error `FM-E028`, with every known code in `expected`;
- an unknown kind is `FM-E001` `enum`, and a code of the other kind (`kind` `warning` with an
  error code) is `FM-E001` `conflict`: a contradictory request is refused, never answered with
  no entry;
- arguments that are not an object, an unknown argument or a value of the wrong type are
  refused as the input of a method is, with the pointer of the argument.

How the catalogue is kept: the entries are written once, in the core
(`crates/fairmark-core/src/codes.rs`); the meaning of a warning is written in its declaration
(`diagnostics.rs`). Three checks keep it complete and true:

- the tests of the core fail when an error variant or a warning declaration has no entry, when
  an entry has no variant or declaration, when two entries share a code, or when a meaning or a
  fix is empty;
- a coverage test runs every golden case, every contract case, the fixtures of
  `crates/fairmark-core/tests/fixtures/codes_coverage.yaml` and inputs it builds (an input that
  is not an object, a decimal with too many digits, a value reported as a float, a request over
  the evaluation limit). It fails when a code observed has no entry, is observed for a method
  its entry does not list or carries a `reason` its entry does not list; when a method an entry
  lists is never observed and no reason says why (one reason may cover every analysis, or every
  method of an entry declared for every method); and when a reason no longer covers any method;
- `scripts/codes_reference.py --check` (in `just check` and CI) and `scripts/i18n.py check` fail
  when a generated table below or in [warning codes](warnings.md) differs from the catalogue,
  or when the Italian edition (`i18n/codes.it.yaml`) lacks a code, holds an unknown one or
  translates an older English text.

The prose of both pages, including the table "Where each warning points", is written by hand.
Codes are never reused or renumbered.

## Codes

<!-- generated:codes:start (scripts/codes_reference.py) -->
| Code | Meaning | Reasons | Methods | Fix | Added in |
| --- | --- | --- | --- | --- | --- |
| `FM-E001` | Invalid input: wrong type, missing required field, unknown field, a field given twice, unknown value of a choice; the message names the field by its JSON pointer and keeps the values expected, for example ``invalid input at `/terminal/tv.gordon/first_flow`: missing required field `first_flow`; add it`` or ``invalid input at `/stages/0/projection`: unknown variant `constant`, expected one of `given`, `constant_growth`, `linear_decline` ``; a missing field whose value is one of a closed list (for example `/day_count`, `/interpolation`) names those values in `expected`; only a malformed JSON text (a syntax error, a truncated input) gives the line and column instead. Also: in `dates.schedule` and the timelines of `series.project`, both of `frequency` and `period_months` (in `dates.schedule` also neither; the message names both pointers), a `period_months` of 0, or a `number_of_periods` outside 1 to 10000; in `series.project`, a growth rate of −1 or lower as given or after conversion (named by its pointer, for example `/growth/per_period/growth_rates/1`), a `per_period` list without one rate per growth step, a missing or inapplicable `growth_basis`, and a `timing` missing with a `schedule` timeline or given with a `periods` timeline | `syntax`, `missing`, `unknown_field`, `duplicate`, `type`, `enum`, `conflict`, `requires`, `sign`, `blank`, `range`, `length` | every method | Correct the field the pointer names: add a missing field, remove or rename an unknown one, use one of the values listed; give exactly one of `frequency` and `period_months`; `fairmark schema <method>` gives the full input | 0.1.0-alpha.1 |
| `FM-E002` | Empty cash flow series, or a debt schedule with no period (`ratios.debt_service`, the message names `/debt_schedule/periods`) | `length` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `ratios.debt_service`, `tvm.equivalent_annual_annuity`, `tvm.irr`, `tvm.npv`, `tvm.payback`, `tvm.present_value`, `tvm.profitability_index`, `tvm.xirr`, `tvm.xmirr`, `tvm.xnpv` | Provide at least one cash flow, or at least one period of the schedule | 0.1.0-alpha.1 |
| `FM-E003` | Rate out of range: the rate per period, or per compounding period, is at or below −100%; the message names the rate by its JSON pointer, for example `/wacc_per_period/3` or `/inflation` in the DCF or `/finance_rate` in `tvm.mirr`; in the DCF a rate converted with expected inflation that reaches −100% (possible only at the edge of the decimal range) keeps the pointer of the rate as given and adds the inflation it was converted with; for a nominal rate with $m$ compounding periods a year (`rates.convert`, `tvm.xnpv`, `tvm.xmirr`, `loans.*`) the message names the rate, for example `/rate`, and states the rule that applies: the rate per compounding period $r/m$ must be greater than −1, so the rate must be greater than $-m$; `tvm.irr` and `tvm.xirr` apply the same rule to `guess`, before any iteration, and name `/guess` | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff`, `loans.amortisation_schedule`, `loans.instalment`, `loans.number_of_instalments`, `rates.convert`, `rates.real_nominal`, `ratios.debt_service`, `tv.compare`, `tv.limited_horizon`, `tvm.annuity`, `tvm.equivalent_annual_annuity`, `tvm.future_value`, `tvm.irr`, `tvm.mirr`, `tvm.npv`, `tvm.payback`, `tvm.perpetuity`, `tvm.present_value`, `tvm.profitability_index`, `tvm.xirr`, `tvm.xmirr`, `tvm.xnpv` | Rates are decimal fractions: 10% is `0.1`; a nominal rate with compounding is checked per compounding period ($r/m$) | 0.1.0-alpha.1 |
| `FM-E004` | Growth ≥ discount rate (terminal value, perpetuity); in the DCF and in `tvm.perpetuity` the message names the growth and the rate by their JSON pointers; in the DCF, when the terminal rate was converted with expected inflation, it also names the inflation field | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff`, `tv.compare`, `tv.gordon`, `tv.h_model`, `tv.normalised_income`, `tv.value_driver`, `tvm.perpetuity` | The Gordon model needs g < r; for a converted terminal rate, also check the expected inflation | 0.1.0-alpha.1 |
| `FM-E005` | IRR or XIRR solver did not converge; the message names the solver, and for `tvm.xirr` the flow of an instant of several flows whose present value leaves the decimal range at the trial rates, when that is the cause (at its amount) | `null` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `tvm.irr`, `tvm.xirr` | The rate may lie outside the decimal range or far from `guess`: give a `guess` near the expected rate | 0.1.0-alpha.1 |
| `FM-E006` | `cash_flows` lacks the signs the method needs: no positive or no negative amount for `tvm.irr`, `tvm.xirr`, `tvm.mirr` and `tvm.xmirr` (after the flows of one instant under the day count are netted, for `tvm.xirr` and `tvm.xmirr`, and the message says so; `pointers` then names the dates of the flows netted together and `/day_count` when given, and the fix names those dates); no negative amount for `tvm.payback`, which has nothing to recover | `sign` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `tvm.irr`, `tvm.mirr`, `tvm.payback`, `tvm.xirr`, `tvm.xmirr` | IRR, XIRR, MIRR and XMIRR need both outflows and inflows; a payback needs an investment, a negative amount | 0.1.0-alpha.1 |
| `FM-E007` | Unknown method or tool | `enum` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado` | Use one of the method ids in `expected` (`fairmark methods`, `fm.methods()`) | 0.1.0-alpha.1 |
| `FM-E008` | Arithmetic overflow: a value beyond the range of a decimal (about 7.9 × 10^28), or a rate inside its domain that a decimal cannot hold; then the error is located at the rate (`reason` `range`, `pointer` the rate given, its compounding field in `pointers` when given): a compounded rate within m × 10^-28 of -m, whose base 1 + rate / m is below the precision of a decimal (28 decimal places), or a rate given to a conversion whose growth over one year is 0 as a decimal (below 10^-28), for which no equivalent rate can be represented, or exceeds the decimal range, when `expected` states the largest rate that is converted; a result of `tvm.annuity`, `tvm.future_value` or `tv.limited_horizon` beyond the decimal range is located at `/periods` (`reason` `range`), with the other inputs given that set its size in `pointers` and the limit in `expected`; the level instalment of `loans.instalment` or `loans.amortisation_schedule` whose annuity factor exceeds the decimal range is located at the rate given (`reason` `range`), with the fields that set the periodic rate and `/number_of_instalments` in `pointers` and the annuity factor the periodic rate must keep in `expected`, and so is a balloon amount whose present value exceeds the decimal range, with `/balloon_amount` also in `pointers`; a present value of `tvm.present_value` beyond the decimal range is located at its flow (`/cash_flows/k`; `/cash_flows` for their sum), with the rate field in `pointers`; a rate whose base 1 + rate / m exceeds the decimal range is located at the rate; a value of `dcf.fcff` or `dcf.fcfe` beyond the decimal range is located at the discount rate given, with the inputs of the flows, of the terminal value and of the bridge lines it adds in `pointers`; a terminal value of a technique of `tv.compare` beyond the decimal range is located at the shared `/rate` when the technique uses it (`reason` `range`), with the fields the technique names, under `/techniques/k/<id>`, or else the technique itself in `pointers`; an amount of `loans.instalment`, `loans.amortisation_schedule` or `loans.number_of_instalments` is located at `/principal` (at `/rounding` when the same schedule without rounding fits); a value of `tvm.npv`, `tvm.xnpv`, `tvm.irr`, `tvm.xirr`, `tvm.mirr`, `tvm.xmirr`, `tvm.payback`, `tvm.profitability_index`, `tvm.equivalent_annual_annuity`, `tvm.perpetuity`, `rates.real_nominal`, `ratios.capital_structure`, `ratios.liquidity`, `ratios.debt_service` (a margin, a sum, a net financial position) or `series.project` beyond the decimal range is located at the input that drives it (`reason` `range`), with the other inputs given that set its size in `pointers`: the report names the field to change; a discount factor (`tvm.present_value`, `tvm.xnpv`, `dcf.fcff`, `dcf.fcfe`), a ratio (`ratios.profitability`, `ratios.capital_structure`, `ratios.liquidity`, `ratios.working_capital`, `ratios.debt_service`), an effective annual growth (`series.project`) or a change between two consecutive years (`statements.reorganise`, from version 4) beyond the range is `null` instead, listed in `diagnostics.not_computed` with the reason code `out_of_range` and the inputs to change in `inputs_to_change_pointers` (for a change, the balance sheets of both years) | `range` | every method | Check the units and magnitudes of the inputs: rates are decimal fractions and amounts are in currency units; a decimal holds at most about 7.9 × 10^28. For an error located at a rate, change that rate as its `expected` and `fix` state | 0.1.0-alpha.1 |
| `FM-E009` | Invalid date: malformed, impossible (`2023-02-29`) or outside 1900-01-01 to 2199-12-31; a date read from the input is named by its JSON pointer, for example `/cash_flows/1/date`; a schedule (`dates.schedule`, or the `schedule` timeline of `series.project` at `/timeline/schedule/number_of_periods`) whose generated end date falls after 2199-12-31 is named at `/number_of_periods`, with the first date out of range and the last period that fits | `type`, `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dates.schedule`, `dates.year_fraction`, `ratios.covenants`, `series.project`, `statements.cash_flows`, `statements.reorganise`, `tvm.xirr`, `tvm.xmirr`, `tvm.xnpv` | Write dates as ISO 8601 `YYYY-MM-DD` within the supported range; for a schedule, give fewer periods or a shorter period length | 0.1.0-alpha.1 |
| `FM-E010` | A cash flow is dated before the valuation date | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `tvm.xnpv` | Move the valuation date to or before the earliest flow, or omit it to use the earliest flow date | 0.1.0-alpha.1 |
| `FM-E011` | No single rate can be isolated: more than one rate sets the present value to zero, a repeated root is possible, or the sign changes of the flows show that another rate exists; the message lists the intervals | `null` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `tvm.irr`, `tvm.xirr` | The IRR is ambiguous: use `tvm.npv` at the cost of capital, or `tvm.mirr` with explicit rates | 0.1.0-alpha.1 |
| `FM-E012` | Internal error: a defect in Fairmark, not in the input | `null` | every method | Report it with the `input_hash`; the input is never needed | 0.1.0-alpha.1 |
| `FM-E013` | Goal seek: the output minus the target has the same sign at both ends of the bracket | `null` | `analysis.goal_seek` | Widen the bracket so that the target lies between the outputs at its two ends | 0.1.0-alpha.1 |
| `FM-E014` | Goal seek did not reach the tolerance within `max_iterations`; also returned when the output jumps across the target (discontinuity) | `null` | `analysis.goal_seek` | Raise `max_iterations` or the tolerance; check that the output is continuous in the variable | 0.1.0-alpha.1 |
| `FM-E015` | An analysis pointer (`variable`, override `pointer`, `output`) does not resolve to a decimal | `null` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado` | Use an RFC 6901 pointer to an existing decimal field, for example `/discount_rate` | 0.1.0-alpha.1 |
| `FM-E016` | The analysis needs more than 10,000 evaluations of the inner method, or more than 1,000,000 evaluations × values in `base_input` | `null` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado` | Split the request into smaller tables, or shorten the inner input | 0.1.0-alpha.1 |
| `FM-E017` | An analysis method was asked to evaluate another analysis method | `conflict` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado` | Run the inner analysis directly; analyses do not nest | 0.1.0-alpha.1 |
| `FM-E018` | A terminal value input is outside its economic domain: a return on new invested capital or a capitalisation rate of zero or below, a multiple or metric of zero or below, a finite horizon outside 1 to 10,000 periods, a negative half-life, or a negative asset value, liability, liquidation cost or tax on gains | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff`, `tv.compare`, `tv.exit_multiple`, `tv.h_model`, `tv.limited_horizon`, `tv.liquidation`, `tv.normalised_income`, `tv.value_driver` | Check the sign and the unit of the field named in the message; obligations belong in `liabilities`, not as negative assets | 0.1.0-alpha.1 |
| `FM-E019` | Enterprise and equity measures are mixed: a comparison of terminal values declared on one basis contains an exit multiple, a normalised income or a liquidation of the other basis, or the terminal technique of a DCF is an exit multiple, a normalised income or a liquidation of the other basis (P/E and P/BV are equity; EV/EBITDA, EV/EBIT, EV/Sales are enterprise; `dcf.fcff` is enterprise, `dcf.fcfe` is equity); `tv.value_driver` inside `dcf.fcfe` (its terms, NOPAT and RONIC, are firm-level quantities, SPEC-0001 Decision 23); a net financial position given to `dcf.fcfe`, whose FCFE already include the debt; an `entry_price_basis` of `enterprise` given to `dcf.fcfe`, which values the equity only | `conflict` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff`, `tv.compare` | Use one basis throughout: an enterprise multiple with an enterprise comparison or `dcf.fcff`, P/E or P/BV with an equity comparison or `dcf.fcfe`, and declare a normalised income or a liquidation on the basis of the comparison or of the DCF; with `dcf.fcfe`, remove the net financial position and give cash that the FCFE do not reflect in `non_operating_assets`, or value the enterprise with `dcf.fcff`; with `dcf.fcfe`, give the price of the equity | 0.1.0-alpha.1 |
| `FM-E020` | Balloon amount out of range: negative, not lower than the principal, or given with a `bullet` schedule | `requires`, `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `loans.amortisation_schedule`, `loans.instalment` | Give a balloon amount of at least 0 and lower than the principal; omit it for `bullet` | 0.1.0-alpha.1 |
| `FM-E021` | The instalment never repays the loan: it is 0 or below, or it does not exceed the interest of the first period, whatever the sign of the rate | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `loans.number_of_instalments` | Raise `instalment` above 0 and above periodic rate × principal (for payments in advance, periodic rate × principal / (1 + periodic rate)) | 0.1.0-alpha.1 |
| `FM-E022` | Principal grace period not lower than the number of instalments, or given with a `bullet` schedule | `requires`, `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `loans.amortisation_schedule` | Give fewer grace periods than instalments; omit them for `bullet`, which is interest only until the last instalment | 0.1.0-alpha.1 |
| `FM-E023` | With rounding, the outstanding balance would become negative before the last period, the final adjustment would make the last principal portion or instalment negative, or a principal portion after the principal grace period and before the last period would be zero or negative (the rounded instalment does not exceed the interest of that period, or the rounded principal portion is zero), so the schedule would repay its principal only with the last instalment | `range` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `loans.amortisation_schedule` | Round to more decimal places, or use fewer instalments; check that the loan is large enough for the rounding chosen | 0.1.0-alpha.1 |
| `FM-E024` | The cash flows and the discount rates of a DCF are declared in different terms (`nominal` and `real`) and no expected inflation is given | `requires` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | Give expected inflation (`inflation`, or `inflation_per_period` with `terminal_inflation`), so that the discount rates are converted to the terms of the cash flows by the exact Fisher relation; or restate the discount rates or the cash flows in the same terms, so that `cash_flow_terms` equals `discount_rate_terms`. When one of the two was not given, it defaults to `nominal`; the message names it and the value to give | 0.1.0-alpha.1 |
| `FM-E025` | A count of a DCF does not match its stages: a `given` stage with more or fewer flows than its `periods`, rates or expected inflation per period not one per period of the explicit horizon, a base flow missing for a generated first stage, or a base flow given when the first stage is `given` | `missing`, `requires`, `length` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | Give exactly one flow, rate or inflation per period, as the message states; give `base_flow` only when the first stage is `constant_growth` or `linear_decline` | 0.1.0-alpha.1 |
| `FM-E026` | The financial statements do not reconcile (`statements.reorganise`): a total given differs from the sum of its components, a net amount from gross less accumulated, total assets from total liabilities and equity, the profit of equity item A.IX from item 21 of the income statement, an "of which" part (B10 c, or B10 a and b without it, within B10 a to c included) or an amount beyond one year exceeds its aggregate, a split of an override does not sum to the year's aggregate, the amounts beyond one year of the parts of a split of shareholder loans exceed a part or differ from the loans', a total of the reclassified form differs from its value derived by Appendix B, total funds invested differ from the sources of a reclassified balance sheet, or of a statutory one once the separate lines taken as zero are counted (item A, and lines D and E presented within C.II or D; the message names them, while with every item given the difference is `FM-E012`), an adjustment (or the interest cost of the employee severance indemnity) exceeds what remains in its source, an `intercompany_financing` entry exceeds what remains of the line of payables to group companies it names, a non-recurring part of C17-bis has the opposite sign or a larger size than what remains of C17-bis or exceeds what remains of the exchange gains or losses, exchange gains less exchange losses differ from C17-bis or a part derived from them is negative, a non-operating part of C.III exceeds C.III less the hedging derivative assets within it, or the current part of a lease liability exceeds the liability; the message names both sides by the JSON pointers of the items read and gives both amounts and the difference. The comparison is exact, with no tolerance, and uses only items given (a part presented within C.II or D counts as given): a relation with a side missing, or resting on item A or an "of which" part taken as zero, is not checked and reported as `not_checked` | `reconcile` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `statements.cash_flows`, `statements.reorganise` | Correct the amount the message names, give the item taken as zero that is not zero, or leave out one side of the relation to have it reported as not checked; for statements filed in euro units, give the rounding reserve within other reserves (A.VI) so that the totals reconcile | 0.1.0-alpha.1 |
| `FM-E027` | Below the minimum input of a method (ADR 0014 G10.1; `ratios.*`, SPEC-0007 R12; `dcf.fcff` and `dcf.fcfe` without a discount rate, SPEC-0001 Decision 30; `statements.cash_flows` with fewer than two years, or with no pair that has the cash of both years and the net income of the later year, SPEC-0011 R4): no output has every input it needs (for `ratios.covenants`, no covenant can be tested or decided by its rule), so the result would be made only of nulls; the message names the method and lists the alternative sets of inputs, any one of which is enough, for example ``give at least one of these sets of inputs: [`/closing/cash`] or [`/closing/current_assets`]``; it ends with "the inputs given compute no output", or with "the method choices alone compute nothing" when the input gives nothing else (SPEC-0007 R21) | `missing` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff`, `ratios.capital_structure`, `ratios.covenants`, `ratios.debt_service`, `ratios.liquidity`, `ratios.profitability`, `ratios.working_capital`, `statements.cash_flows` | Give every input of one of the sets listed | 0.1.0-alpha.1 |
| `FM-E028` | Unknown catalogue code: a single code was requested that the catalogue does not hold; the codes it holds are listed in `expected` | `enum` | no method | Use one of the codes listed in `expected`, or leave out the code to read the whole catalogue | 0.1.0-alpha.2 |
| `FM-E029` | Unsupported MCP transport: a tool call reached the MCP server through a transport that does not deliver the text of the request (the in-memory transport of the MCP SDK, ADR 0022); nothing was computed | `null` | no method | Call the MCP server over stdio (`fairmark-mcp`) or Streamable HTTP (`fairmark-mcp --http`), or call the Python SDK directly (`fairmark.run`, the same results) | 0.1.0 |
<!-- generated:codes:end -->
