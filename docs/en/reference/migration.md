# Migration from 0.1.0-alpha.1

--8<-- "docs/_includes/development-version.md"

Version 0.1.0-alpha.1 published the first contracts of Fairmark: an input and an output schema
for every method version, and version 1 of the result envelope. Three contract changes were
collected after it into one window, so that a client migrates once: `null` read as "not given"
with one number grammar, one catalogue of error and warning codes, and the statements contract
of `statements.reorganise` version 3. A fourth change, the
[precision of present values and powers](#precision-of-present-values-and-powers), moves the
last digits of the methods that discount or compound.

Apart from those last digits, no computed number changes. The same values, given in a form both
versions accept, give the same `value` in both versions. What changes is what an input may
contain, how the result describes itself and the shape of `statements.reorganise`.

The published snapshots of 0.1.0-alpha.1 are immutable, so every method whose input or output
schema changes takes exactly one new version, and that version carries every change of the
window. The earlier snapshots stay in `schemas/`, listed in the schema history: in
`schemas/index.json` of the tag `v0.1.0-alpha.2`, and from the next release in
`schema-history.json`, published on the documentation site and with each release, in the same
format (ADR 0020). `schemas/index.json` is no longer kept on `main`.

## Versions

| Method | 0.1.0-alpha.1 | Now | Input | Output |
| --- | --- | --- | --- | --- |
| `analysis.goal_seek` | 2 | 3 (4 after 0.1.0-alpha.2, [below](#analyses-where-the-errors-of-the-evaluated-method-point)) | changed | unchanged |
| `analysis.scenarios` | 2 | 3 (4 after 0.1.0-alpha.2, [below](#analyses-where-the-errors-of-the-evaluated-method-point)) | changed | changed (code constraint) |
| `analysis.sensitivity` | 2 | 3 (4 after 0.1.0-alpha.2, [below](#analyses-where-the-errors-of-the-evaluated-method-point)) | changed | changed (code constraint) |
| `analysis.tornado` | 2 | 3 (4 after 0.1.0-alpha.2, [below](#analyses-where-the-errors-of-the-evaluated-method-point)) | changed | unchanged |
| `coc.beta_peers`, `coc.beta_relever`, `coc.cost_of_debt`, `coc.cost_of_equity` | 1 | 2 (3 for `coc.beta_peers`, `coc.beta_relever` and `coc.cost_of_equity` with [every value exact](#every-shown-value-exact-and-rounded-once); 4 for the same three with the [declared capital structure](#declared-capital-structure-and-two-peer-beta-procedures)) | changed | unchanged (`coc.beta_peers` 4: three fields nullable, three new) |
| `coc.wacc` | 1 | 2 (3 after 0.1.0-alpha.2, [below](#the-ratio-given-and-one-name-per-solver); 4 with the [declared capital structure](#declared-capital-structure-and-two-peer-beta-procedures)) | changed | unchanged |
| `dates.schedule` | 1 | 2 | unchanged | unchanged |
| `dates.year_fraction` | 1 | 2 | unchanged | unchanged |
| `dcf.fcfe` | 1 | 3 (4 after 0.1.0-alpha.2, [below](#dcf-methods-ready-for-promotion); 5 with the [totals rule](#the-totals-rule); 6 with [the IRR of the totals rule](#the-irr-of-the-totals-rule); 7 with [every value exact](#every-shown-value-exact-and-rounded-once)) | changed | changed (`discount_factor` of a period nullable) |
| `dcf.fcff` | 3 | 5 (6 after 0.1.0-alpha.2, [below](#dcf-methods-ready-for-promotion); 7 with the [exact net financial position and the totals rule](#the-totals-rule); 8 with [the IRR of the totals rule](#the-irr-of-the-totals-rule); 9 with [every value exact](#every-shown-value-exact-and-rounded-once)) | changed | changed (`discount_factor` of a period nullable) |
| `dcf.free_cash_flows` | 2 | 3 (4 after 0.1.0-alpha.2, [below](#dcf-methods-ready-for-promotion); 5 with the [totals rule](#the-totals-rule)) | changed | unchanged |
| `loans.amortisation_schedule` | 1 | 4 (5 with [every value exact](#every-shown-value-exact-and-rounded-once); 6 with [loan regimes](#loan-regimes-contractual-and-analytical)) | changed | descriptions corrected; additive in version 6: `regime`, `scale`, a maturity row in advance |
| `loans.instalment` | 1 | 4 (5 with [every value exact](#every-shown-value-exact-and-rounded-once); 6 with [loan regimes](#loan-regimes-contractual-and-analytical)) | changed | additive in version 6: `regime`, `scale` |
| `loans.number_of_instalments` | 1 | 3 (4 with [every value exact](#every-shown-value-exact-and-rounded-once); 5 with [loan regimes](#loan-regimes-contractual-and-analytical)) | changed | additive in version 5: `regime`, `scale` |
| `rates.convert` | 1 | 3 (4 with [every value exact](#every-shown-value-exact-and-rounded-once)) | changed | changed (`annual_growth_factor` nullable) |
| `rates.real_nominal` | 1 | 2 (3 with [every value exact](#every-shown-value-exact-and-rounded-once)) | changed | unchanged |
| `ratios.capital_structure`, `ratios.covenants`, `ratios.liquidity`, `ratios.profitability`, `ratios.working_capital` | 3 | 4 (5 after 0.1.0-alpha.2, [below](#ratio-methods-ready-for-promotion)) | changed | unchanged |
| `ratios.debt_service` | 3 | 5 (6 after 0.1.0-alpha.2, [below](#ratio-methods-ready-for-promotion)) | changed | unchanged |
| `series.project` | 1 | 3 (4 with [every value exact](#every-shown-value-exact-and-rounded-once)) | changed | unchanged |
| `statements.reorganise` | 2 | 3 (5 after 0.1.0-alpha.2, [below](#statementsreorganise-version-5); 4 never released; 6 with [every value exact](#every-shown-value-exact-and-rounded-once)) | changed (breaking) | changed (breaking) |
| `tv.compare` | 2 | 4 (5 with [every value exact](#every-shown-value-exact-and-rounded-once)) | changed | unchanged |
| `tv.exit_multiple`, `tv.gordon`, `tv.h_model`, `tv.liquidation`, `tv.normalised_income`, `tv.value_driver` | 1 | 2 (3 except `tv.exit_multiple`, with [every value exact](#every-shown-value-exact-and-rounded-once)) | changed | unchanged |
| `tv.limited_horizon` | 1 | 3 | changed | unchanged |
| `tvm.annuity` | 1 | 3 | changed | changed (`future_value` nullable) |
| `tvm.future_value` | 1 | 3 | changed | unchanged |
| `tvm.mirr` | 1 | 3 (4 after 0.1.0-alpha.2, [below](#tvmmirr-version-4)) | changed | unchanged |
| `tvm.perpetuity` | 1 | 2 (3 with [every value exact](#every-shown-value-exact-and-rounded-once)) | changed | unchanged |
| `tvm.present_value` | 1 | 3 (4 after 0.1.0-alpha.2, [below](#tvmpresent_value-version-4)) | changed | changed (items of `discount_factors` nullable) |
| `tvm.xnpv` | 1 | 3 (4 after 0.1.0-alpha.2, [below](#tvmnpv-version-5-and-tvmxnpv-version-4)) | changed | changed (`discount_factor` of a flow nullable) |
| `tvm.irr` | 3 | 5 (6 after 0.1.0-alpha.2, [below](#the-ratio-given-and-one-name-per-solver); 7 with [the IRR of the totals rule](#the-irr-of-the-totals-rule)) | changed | unchanged |
| `tvm.npv` | 2 | 4 (5 after 0.1.0-alpha.2, [below](#tvmnpv-version-5-and-tvmxnpv-version-4)) | changed | unchanged |
| `tvm.xirr` | 2 | 4 (5 after 0.1.0-alpha.2, [below](#the-ratio-given-and-one-name-per-solver); 6 with [the IRR of the totals rule](#the-irr-of-the-totals-rule)) | changed | unchanged |
| Result envelope | 1 | 2 | not applicable | changed |
| Code catalogue schema, `schemas/codes/v1.json` | none | 1 | not applicable | new |

The eighteen methods that discount or compound took two versions in the window: one for the
contract changes and one for the precision of present values and powers. The input change of
every method except `statements.reorganise` widens what the schema accepts: an input valid in the earlier version is valid in the new one and gives the same
value. `dates.schedule` and `dates.year_fraction` have no decimal field, and the optional
fields of `dates.schedule` already admitted `null`, so their contract is unchanged; they move
to version 2 for the precision of the year fraction alone (see below).

The method version of a result is in `meta.method_version`; `fm.methods()` and
`fairmark methods` list the current version of every method.

## Changes for every method

### `null` is the same as absent

- An optional field given as `null` is read as not given, at every depth. A field with a
  documented default takes it and is listed in `meta.defaults_applied`, as for an absent key.
- A required field given as `null` is `FM-E001` with `reason` `missing` at its pointer, not
  `type`.
- An element of an array given as `null` is `FM-E001` with `reason` `type` at the element's
  pointer: a position in a list cannot be "not given". This applies to
  `statements.reorganise` too, whose `null` per-year amounts are replaced by dated entries (see
  [below](#statementsreorganise-version-3)).
- `meta.input_hash` is the same for an input with a `null` member and for the same input
  without the key.

What to change: nothing, if the client already omits optional fields. A client that sends
`null` for every optional field, as the strict tool modes of several providers do, no longer
needs to remove them.

### One number grammar

- Every decimal field of every new input schema publishes the `pattern`
  `^-?\d+(\.\d+)?([eE][+-]?\d+)?$`, the grammar the engine reads (ADR 0014 G7). The earlier
  snapshots published `[eE]\d+`, without the sign of the exponent, although the engine accepted
  it: a client validating against the new schemas and the engine now accept the same strings.
- Under the standard format, a decimal string with a comma or with more than one point
  (`"1.000,5"`, `"1.000.000"`) is `FM-E001` `type` at its pointer. The `fix` gives the value
  rewritten (`write 1000.5 for "1.000,5"`) and names the Italian number format.
- Under the standard format, a decimal string of an amount field written as one Italian
  thousands group (`"12.500"`, `"1.000"`) is read as written (12.5, 1) and raises the new
  warning `FM-W018`, which gives the Italian reading (12500, 1000). A rate, a beta, a multiple,
  a factor or a count never raises it, and neither does a JSON number.

What to change: write decimals with a point and no thousands separator, or declare the number
format (next section). Treat `FM-W018` as a prompt to check the amount.

### Declared number format

`number_format` is a run option, not a field of any method schema: `standard` (the default)
or `it`. It is passed per call in Python (`number_format="it"`) and on the command line
(`--number-format it`), and fixed at configuration for the function-calling tools and the MCP
server. Under `it`, `"12.500"` is 12500 and `"1.000,5"` is 1000.5. The values read, the result
and `meta.input_hash` are the same as for the same values written in the standard format.
Results are always written in the standard format. See [number formats](number-formats.md).

What to change: nothing, unless the client copies figures written in the Italian format; then
declare `it` instead of rewriting them.

### Input schemas: nullable fields, defaults and amount fields

Every new input schema:

- admits `null` in the type of every property that is not required;
- carries the `default` keyword with the real default of every defaulted field, and never a
  `default` that holds `null`. For example `timing` of `dcf.fcff` and `dcf.fcfe` now publishes
  `"default": "end_of_period"`, and `reserve_balance` of `ratios.debt_service` publishes
  `"default": "0"`. Two defaults depend on the input and are stated in the field's description
  instead: `periods` of a stage of `dcf.fcff` and `dcf.fcfe`, and `net_financial_position` of
  `dcf.fcff`, whose default is the amount zero while the field is an object;
- marks every decimal field whose unit is a currency amount with the annotation
  `x-fairmark-unit: "amount"`. It constrains nothing; it tells a client or an agent which fields
  are amounts, the same fields on which `FM-W018` can be raised. The function-calling tools keep
  the mark in the default profile and remove it in the portable profile, where the field
  description states the unit.

What to change: a client that generates forms or tool schemas from the input schemas can read
the defaults and the amount marks from them. A client that rejected unknown schema keywords
must accept `x-fairmark-unit`.

### Python floats

A Python `float` given to `fairmark.run`, `fairmark.run_json` or a method helper raises warning
`FM-W017` at its pointer, as function calling, the MCP server and LangChain already did. The
value is still read from its shortest decimal text, so no number changes.

What to change: pass `Decimal` values or strings for amounts and rates. See
[warning codes](warnings.md).

### Result envelope version 2

- `meta.envelope_version` is `2`.
- `meta.number_format` is new and always present: the format the input was read in,
  `standard` when the option is not given. It is not an input field, so it is not in
  `meta.defaults_applied` and does not enter `meta.input_hash`.
- Every error and warning `code` is constrained by its pattern, `^FM-E[0-9]{3}$` or
  `^FM-W[0-9]{3}$`, and annotated with `x-fairmark-codes: "urn:fairmark:schema:codes"`, which
  names the code catalogue. The same constraint applies to the `{code, message}` cells of
  `analysis.sensitivity` and `analysis.scenarios`. The enumeration of every code is in
  `schemas/codes/v1.json`; the envelope does not refer to a fixed list, so a client still
  accepts a code it does not know.
- Every decimal of a result and of an error report has one
  [canonical text](../concepts/audit-trail.md#one-text-for-a-decimal): no trailing zeros, no
  decimal point for a whole number, zero written `0`. A result of envelope version 1 wrote the
  scale its last operation left (`906.250000`, `0.090`, `71.00`); the numbers are the same. No
  schema and no method version changes for it: the canonical text matches the pattern every
  output schema already publishes. Warning `FM-W001` and the fix of a refused decimal string
  now quote the text sent between double quotes.
- `diagnostics.not_computed[].reason_code` gains `not_representable`, an additive value (ADR
  0014 G8; SPEC-0012 R21): an output whose value fits the decimal range but whose rounding as
  requested is not exactly representable in the decimal type (28 to 29 significant digits).
  Today only `ratios.covenants` writes it, for a covenant whose tested value rounded as the
  agreement states needs more digits than the type holds. The entry names no input to change
  and has no `inputs_to_change_pointers`.

What to change: a client that checks `meta.envelope_version` accepts `2`. A client that
validates results uses `schemas/envelope/v2.json`. A client that compares results as text (a
snapshot, a hash of the JSON) stores its results again once; `fairmark verify` needs nothing,
because it compares a stored value in its canonical text. A client that shows amounts with a
fixed number of decimals formats them itself.

### Code catalogue

Every error and warning code has one entry in a catalogue that the engine provides:
`fairmark codes`, `fairmark.codes()`, the tool `fairmark_codes` and the MCP resources
`fairmark://codes`. Two codes are new: error `FM-E028` (a catalogue code that does not exist)
and warning `FM-W018`. See [error codes](errors.md#the-code-catalogue).

### Input hash of an analysis

The `base_input` of `analysis.goal_seek`, `analysis.sensitivity`, `analysis.scenarios` and
`analysis.tornado` is read with the schema of its method before hashing, as every other input
is. The same values written as JSON numbers or strings, in either number format, give one
`meta.input_hash`. The hash of an analysis therefore differs from the one 0.1.0-alpha.1 gave
for the same input; its values do not.

### Verifying a saved result

`fairmark verify` re-reads the input in the format that the saved result records in
`meta.number_format`. A result of envelope version 1 records none and is read in the standard
format. A result of an analysis or of `statements.reorganise` saved with 0.1.0-alpha.1 does
not verify against the new versions, because its hash, and for statements its input shape,
changed: verify it with the release that produced it.

## Precision of present values and powers

Every present value, discount factor, compounding factor, annuity factor and future value is
now one expression of the inputs, computed exactly and rounded once
([precision of computed values](../concepts/determinism.md#precision-of-computed-values)). The
methods that discount or compound move one version for it: `tvm.npv`, `tvm.present_value`,
`tvm.xnpv`, `tvm.irr`, `tvm.xirr`, `tvm.mirr`, `tvm.annuity`, `tvm.future_value`,
`tv.limited_horizon`, `tv.compare`, `dcf.fcff`, `dcf.fcfe`, `ratios.debt_service`,
`loans.instalment`, `loans.amortisation_schedule`, `loans.number_of_instalments`,
`rates.convert` and `series.project`.

A year fraction is one exact rational of its day count, rounded once. Under Actual/Actual
(ISDA) across years, the two partial-year fractions and the whole years between them are added
exactly before that one rounding, instead of being rounded and then added: a year fraction can
move by one unit of its last digit, to the correctly rounded value. `dates.year_fraction` and
`dates.schedule` move to version 2 for it; the `year_fraction` reported by `tvm.xnpv` and
`series.project` follows, within the versions above.

- **Last digits.** Results can change in their last decimal places, towards the exact value:
  at long horizons, at negative rates, with a rate close to the growth of an annuity, with
  fractional times and continuous compounding. A value that was exact stays the same. The golden
  cases of every method pass within their tolerance.
- **Results that fit are returned.** A result inside the decimal range is returned even when an
  intermediate power or product is not, and a present value below the decimal precision is 0
  with an explain step, also with continuous compounding, instead of `FM-E008`.
- **Rates near their bound.** A rate is checked against its domain on the rate as given
  ($r > -m$ with $m$ compounding periods a year), so a rate just above $-m$ is no longer refused
  with `FM-E003`. The solver of `tvm.xirr` accepts every iterate inside that domain, so a rate
  between $-m$ and −1 can be found. A rate inside its domain that a decimal cannot hold is
  `FM-E008` at the rate.
- **Outputs that can be `null`.** `future_value` of `tvm.annuity`, `annual_growth_factor` of
  `rates.convert` (same compounding on both sides), the items of `discount_factors` of
  `tvm.present_value`, `discount_factor` of a flow of `tvm.xnpv` and of a period of `dcf.fcff`
  and `dcf.fcfe` are `null` when their value exceeds the decimal range, with a
  `diagnostics.not_computed` entry of the reason code `out_of_range`. Such an entry also carries
  `inputs_to_change_pointers`, the inputs whose change brings the value into the range; an
  entry of another reason code does not have the key. Both are additive changes of envelope
  version 2.
- **Errors name the field to change.** An `FM-E008` of these methods has `reason` `range`, a
  `pointer` at the input that drives the value, the other inputs in `pointers`, the limit in
  `expected` and a `fix` (see [error codes](errors.md)).
- **The explain** shows each present value as the division performed, and the explain of a
  curve of different rates is a chain of cumulative growths
  ([the explain of a curve](../concepts/audit-trail.md#the-explain-of-a-curve)).
  `meta.arithmetic` states the arithmetic used.

What to change: a client that reads one of the outputs above accepts `null` and reads the
`not_computed` entry. A client that stores results of these methods to compare them later
stores them again once. A result of these methods saved with 0.1.0-alpha.1 whose last digits
moved does not pass `fairmark verify` against the new versions: verify it with the release that
produced it.

## DCF methods ready for promotion

`dcf.fcff` version 6, `dcf.fcfe` version 4 and `dcf.free_cash_flows` version 4 (SPEC-0001,
amendment of 2026-12-23, issue #539) fix every finding of the promotion review and audit, so
that the three methods can leave preview. One output value changes; the
other changes are contract changes, listed with what a client changes. The three methods
became available with issue #548 (maintainer decision of 2026-12-24).

- **Rate of the interest tax shield per period (numerical).** In `dcf.free_cash_flows`,
  `periods[].interest_tax_rate` now repeats the rate t given in every period (the tax rate on
  EBIT, or `interest_tax_rate` with the amounts form). Version 3 wrote 0 in a period where the
  `zero` treatment applies to a negative EBIT. The shield applied is `interest_tax_shield`, as
  before; no FCFF or FCFE changes. What to change: read the shield applied in
  `interest_tax_shield`, not from the rate.
- **No discount rate: `FM-E027`.** `dcf.fcff` without `wacc` and `wacc_per_period`, and
  `dcf.fcfe` without `cost_of_equity` and `cost_of_equity_per_period`, return `FM-E027` with
  `missing_any_of` (the list per period with its terminal rate when the terminal value uses
  one), in place of `FM-E001` at `/wacc` or `/cost_of_equity`. What to change: a client that
  matched `FM-E001` for a missing rate matches `FM-E027`.
- **Terminal rate only when used.** `tv.liquidation`, and `tv.exit_multiple` without
  `next_flow`, take no rate: discounted at the horizon N, they no longer require, and now refuse
  (`FM-E001` at `/terminal_wacc` or `/terminal_cost_of_equity`), a terminal rate next to the
  rates per period, and `terminal.rate`, `terms.terminal_rate_given`,
  `terms.terminal_rate_used` and `terms.terminal_inflation` are `null`, also with one rate.
  Discounted at N − 0.5 the half-period shift uses the terminal rate, which stays required.
  What to change: remove the terminal rate from such an input.
- **Enumerations.** `terminal.technique` and `acquisition.solver` are enumerations; the value
  "grid (exact root)" of the solver is written `grid_exact_root`. `terminal.output` gains the
  key `technique`, the method id of the technique. What to change: a client comparing the
  solver text reads `grid_exact_root`; a client comparing `terminal.output` with the output of
  the `tv.*` method run alone drops the key `technique` first.
- **Null outputs explained.** `diagnostics.not_computed` gains an entry for each `null` field of
  `terminal` (`not_applicable`), for a `terminal_value_weight` with a zero denominator
  (`not_defined`) and, in `dcf.free_cash_flows` without the financing lines, for each FCFE
  output (`missing_input`, naming the interest expense and the net borrowing of every period).
- **Bridge lists not given.** `non_operating_assets`, `debt_like_items` and
  `non_controlling_interests` not given are the documented default `[]`, listed in
  `meta.defaults_applied`; `meta.input_hash` and `value` are unchanged. The schema of
  `stages[].projection` no longer states `default`, because its default applies only to a stage
  with `flows` or `lines`.
- **Other lists not given.** `other_adjustments` not given, in the lines of a stage and in the
  periods of `dcf.free_cash_flows`, and the `other_items` of a net financial position given
  without them are the documented default `[]`, listed in `meta.defaults_applied` with no
  warning; `meta.input_hash` and `value` are unchanged. The same `other_items` entry appears in
  `statements.reorganise` for the `position` of a reclassified year.
- **Warnings.** `FM-W021` for a `linear_decline` stage whose growth rises; `FM-W007` also for a
  negative terminal value of any option and a terminal value weight outside 0 to 1, with the
  terminal value and the weight in its message. `FM-W008` still compares the perpetual growth
  only with a generated last stage; for given flows the explain reports the implied growth of
  the last given period as a step.
- **Validation in one pass.** A net financial position given to `dcf.fcfe` (`FM-E019`) and a
  base flow given with a `given` first stage (`FM-E025`) are reported with every other refusal
  of the input.
- **Overflow located.** A value of `dcf.free_cash_flows` beyond the decimal range is `FM-E008`
  at `/periods`, with `expected` and a fix.

Results saved with the earlier versions keep their own `meta.method_version`; verify them with
the release that produced them.

## Ratio methods ready for promotion

`ratios.profitability`, `ratios.capital_structure`, `ratios.liquidity`,
`ratios.working_capital` and `ratios.covenants` version 5, and `ratios.debt_service` version 6
(SPEC-0007, amendment of 2026-12-24, issue #552), fix every finding of the promotion review and
audit. The results of realistic inputs do not change, except the last digits of the decomposed
ROE and of the exact sums, and the ratios on a denominator or numerator positive by nature that
is given zero or negative.
Their promotion was a separate decision: the six methods became available with issue #568
(maintainer decision of 2026-12-26).

- **Amounts positive by nature (numerical).** A ratio whose denominator or numerator is
  positive by nature and is given zero or negative is `null` with a `not_defined` entry, for
  example "revenue is negative (-1000)". New in these versions: the denominators revenue, total
  assets, invested capital in the capital turnover, D of the leverage form (the cost of debt),
  fixed assets, current liabilities, cost of sales and purchases, which version 4 divided with
  their sign (a DSO of −438 days on a revenue of −1000); and the numerators revenue in the
  capital turnover and the asset turnover and total assets in the equity multiplier, which
  version 4 used with their sign (a zero revenue gave a turnover of 0). Unchanged: equity,
  invested capital in ROI, interest, EBITDA in NFP / EBITDA, debt service and debt outstanding
  as denominators, and EBIT and EBITDA as numerators of the interest covers. Every other
  numerator, a balance item or an income amount, keeps its sign: a balance item that can
  legitimately be zero (current assets, cash, inventories, receivables, payables, gross debt,
  equity as a numerator, D in D / equity, the net financial position) gives a ratio of 0, never
  a ratio not defined. The table of SPEC-0007 R15 lists every
  ratio; each field states its rule in its schema description. What to change: read such a ratio
  from `diagnostics.not_computed`, not as a number.
- **`roe_leverage.debt_basis_to_equity` (breaking).** The D / equity of the leverage form of
  `ratios.profitability` was `roe_leverage.debt_to_equity`; it is now
  `roe_leverage.debt_basis_to_equity`, because D is on the basis of `leverage.debt_basis` and
  differs from `debt_to_equity` of `ratios.capital_structure`, always on gross debt. What to
  change: read the new key.
- **Exact decompositions (numerical, last digits).** The three-factor ROE and the leverage effect,
  the pre-tax ROE and the ROE of the leverage form are computed from the exact values of their parts
  and rounded once: the three-factor ROE now equals `roe` exactly, and the leverage form equals it
  when the operating return base is equity + D, the pre-tax income is EBIT − financial charges and
  the net income is the pre-tax income − taxes. Every ratio is one exact fraction rounded once, as
  the division of a decimal gives it; a day ratio n × days / d no longer overflows when n × days
  does and the ratio fits. Averages, margins, the net financial position and the cash conversion
  cycle are computed exactly and rounded once; the present value of CFADS is the exact sum of the
  present values of the periods shown and the headroom of a covenant the exact difference of the
  threshold and the tested value shown, each rounded once ([the totals rule](#the-totals-rule)):
  10000000000 / 3 at least 3333333333 has the headroom 0.3333333333333333333, the tested value shown
  3333333333.3333333333333333333 minus the threshold, not 0.333… to 28 decimal places. Their last
  digit can differ from version 4. A step writes an operand whose value is not exact (an average of
  10^-28 and 0 shown as 0) as its expression with the amounts substituted, between parentheses, so
  recomputing the step gives its value, and a negative operand after an operator between parentheses
  (`100 − (-1)`).
- **A ratio beyond the decimal range.** In the five ratio groups, a ratio beyond the decimal
  range is `null` with an `out_of_range` entry whose `inputs_to_change_pointers` lists its
  inputs, and the other ratios are returned (as in `ratios.debt_service` since version 5); a
  margin or a sum beyond the range is `FM-E008` with its fields. Version 4 refused the whole
  input with an `FM-E008` that named no field. A ratio built on a ratio beyond the range is
  computed from its exact value and is `null` only when it exceeds the range itself. The
  `FM-E008` of the net financial position names it and its gross debt, cash and other items.
  What to change: read the entry in place of the error.
- **Covenants: every null output listed.** `value`, `headroom` and `headroom_relative`, and
  `value_unrounded` with `rounding`, are listed in `diagnostics.not_computed` whenever they are
  `null`: `not_defined` with the reason of the denominator for a covenant decided by
  `if_denominator_not_positive`, `out_of_range` with the amounts (and the threshold for the
  headroom, and for every output when the headroom overflows) for a covenant not tested with
  `overflow`. A relative headroom beyond the range is `out_of_range`, no longer
  `not_defined`. A covenant whose tested value rounded as the agreement states is not exactly
  representable in the decimal type (28 to 29 significant digits) is not tested with the new
  `not_tested_code` `not_representable` (version 4 used `overflow`), with that reason, also
  when the value is inside the range (6990003850776256989461337740.94 needs 30 digits): its
  `value`, `headroom` and `headroom_relative` are listed with the new reason code
  `not_representable`, with no input to change, and its `value_unrounded`, which fits, is
  returned (version 4 returned it `null`). A rounded value the type holds with fewer decimal
  places, such as −8697957 × 10^21 at 6 places, is tested. `overflow` and `out_of_range` now
  mean only a value beyond the range. What to change: a client that matched `overflow` or
  `out_of_range` for a rounded value matches `not_representable`.
- **Messages.** `FM-E027` ends with "the inputs given compute no output" when the input gives
  amounts, and with "the method choices alone compute nothing" otherwise (also in `dcf.fcff`
  and `dcf.fcfe`); an empty `debt_schedule.periods` is still `FM-E002`, with a message that
  names the periods; a covenant rounding with too many decimal places has a fix; `FM-W014`
  says when the LLCR is not defined that the assumption changes no number.
- **Descriptions.** The schema descriptions name no version, state the sign rule of each
  amount, say "not computed" for an absent debt schedule or leverage block, say when an input
  is refused for lack of the opening balance sheet, and use one term,
  the valuation date (the start of the first period), for `pv_cfads`, `reserve_balance` and
  `debt_outstanding`.

Results saved with the earlier versions keep their own `meta.method_version`; verify them with
the release that produced them.

## Timeline and series methods available

`dates.schedule` version 2 and `series.project` version 4 became available with issue #600
(maintainer decision of 2026-12-29), after the numerical audit of 2026-12-29 and the code review
of pull request #601. No result, input or output changes: the review round changes only the
texts of error reports and adds a step to the explain of `series.project` under `period_1`.
An analysis that evaluates them no longer raises `FM-W016`.

## The totals rule

`dcf.fcff` version 7, `dcf.fcfe` and `dcf.free_cash_flows` version 5 (numerical, last digits;
SPEC-0001 Decisions 33 to 35, maintainer decision of 2026-12-25). A total that the explain
shows line by line is the exact sum of the values shown on its lines, rounded once. The rule
covers exactly these totals: in `dcf.fcff` the net financial position, which shares the exact
sum of the ratio methods; in the three methods the present value of the explicit flows, the
value of operations (or the present value of the explicit FCFE and the terminal value), the
total of the non-operating assets, the enterprise value, the totals of the debt-like items and
of the non-controlling interests, the equity value and, in each period of a build-up, the EBIT
after taxes, the adjustments, the FCFF, the interest after taxes and the FCFE (SPEC-0001 R56);
and the ratio totals of [the ratio methods](#ratio-methods-ready-for-promotion) (SPEC-0007:
the margins, the sum of equity and non-current liabilities, the net financial position, the
present value of CFADS and the headroom of a covenant). The rule was extended to every method
by [the next change](#every-shown-value-exact-and-rounded-once).

- **Values.** A reader who adds the lines shown exactly and rounds once gets the same digits.
  A value changes only where the earlier versions rounded a partial sum: amounts that together
  need more than the 28 to 29 significant digits of the decimal type. For example gross debt
  10^19, cash 0 and two other items of −0.0000000004 give a net financial position of
  9999999999999999999.999999999, where version 6 gave 10000000000000000000; an equity value of
  100 − 0.0000000000000000000000110166 − 47.1460073663 is 52.853992633699999999999988983,
  where the bridge that rounded after each subtraction gave 52.85399263369999999999998898. A
  partial sum beyond the decimal range no longer raises `FM-E008` when the total fits. No
  realistic input and no golden case changes; the contracts are unchanged.
- **Explain.** The total of the non-operating assets, when any is given, is a step of its own,
  "Non-operating assets, total", in `dcf.fcff` and `dcf.fcfe`. In `dcf.fcfe` version 5 a new
  step, "Present value of the explicit FCFE and the terminal value, plus non-operating assets",
  precedes the claims, and the step "Equity value" writes that gross value − the debt-like
  items − the non-controlling interests.
- **What to change.** Nothing; a result of an earlier version is verified with the release
  that produced it.

## Every shown value exact and rounded once

Issue #561, maintainer decisions of 2026-12-25 and 2026-12-26 (numerical, last digits;
SPEC-0001, SPEC-0002, SPEC-0003, SPEC-0005, SPEC-0006, SPEC-0009 and SPEC-0010, amendments of
2026-12-26). The [totals rule](#the-totals-rule) now holds for every method, with one more
rule beside it: a closed formula is computed exactly from the values its step writes and
rounded once. A step of one operation was already rounded once; a step of several operations,
such as CF_{N+1} / (r − g) or (1 + r) / (1 + i) − 1, rounded each operation in the earlier
versions. Recomputing any step from what it writes now gives its value.

| Method | Version | What is now exact |
| --- | --- | --- |
| `tv.gordon`, `tv.value_driver`, `tv.normalised_income` | 3 | the flow at N + 1 and the terminal value, r − g or i − g not rounded first |
| `tv.h_model` | 3 | the value at stable growth and the value of the extra growth; their sum with the totals rule |
| `tv.liquidation` | 3 | the totals of the lines and the net liquidation value, with the totals rule |
| `tv.compare` | 5 | runs the techniques above |
| `dcf.fcff`, `dcf.fcfe` | 9, 7 | the nested terminal value, the growth of a `linear_decline` period, a flow grown from the one before it, the implied growth of the last given period, the flow at t = 0 of an acquisition |
| `tvm.perpetuity` | 3 | P / (r − g) and PV × (1 + r) |
| `rates.real_nominal` | 3 | (1 + r) / (1 + i) − 1 and (1 + r) × (1 + i) − 1 |
| `rates.convert` | 4 | the equivalent rate of a pair without a whole ratio, from the rate given, never from the rounded growth over one year |
| `series.project` | 4 | the value of each period, the stated growth of a linear rule, a converted growth and the effective annual growth |
| `loans.instalment` | 5 | the total paid n × A + B; the periodic rate of rate form (a), from the rate given |
| `loans.number_of_instalments` | 4 | the exact number of periods and the final instalment; the periodic rate of rate form (a), from the rate given |
| `loans.amortisation_schedule` | 5 | each closing balance, P less the principal portions so far; the totals and the final adjustment; the periodic rate of rate form (a), from the rate given |
| `coc.cost_of_equity` | 3 | the cost of equity, one exact sum |
| `coc.beta_relever`, `coc.beta_peers` | 3 | the leverage factor, the levered and unlevered betas, the median and the sum of the betas |
| `statements.reorganise` | 6 | every aggregate and subtotal; what remains of a source after the adjustments; every relation and identity checked on exact values, the exact sums of the amounts given |

- **Values, last digit.** Most values change only in their last digit, where the earlier
  versions rounded inside a formula or a partial sum. For example a Gordon terminal value with a
  flow of 69772.755671500000000000000007, a rate of 9 and a growth of 10^-28 is
  7752.5284079444444444444444461, where version 2 gave 7752.528407944444444444444446; a monthly
  growth of 0.198 has the effective annual growth 7.7394040104568885961612677274, where version 3
  gave 7.739404010456888596161267727. A partial result beyond the decimal range no longer raises
  `FM-E008` when the value fits. `coc.cost_of_debt`, `coc.wacc`, `tv.exit_multiple`,
  `tv.limited_horizon` and `dcf.free_cash_flows` do not change. One golden case
  pins a version and moves with it; no expected value changes. The contracts are unchanged,
  except for two output fields added to `statements.reorganise`. The
  loans and the statements change more than that, as follows.
- **`loans.number_of_instalments`: the final instalment and the number of instalments.** Version
  3 rounded every amount owed of its balance recurrence; version 4 holds each exactly. The final
  instalment can differ from about the 20th significant digit (48310.1 at
  0.001739192908556241331787973 repaid by 212.2480531: 2.6896843895113554987789211189, where
  version 3 gave 2.6896843895113554987789155555; 2.6896843895113554987789218262 since the first
  amount owed P (1 + i) is held exactly, decision of 2026-12-28). The number of instalments
  itself can change:
  20,000 at 5% a period repaid by 1000.0000235424873127452507414 takes 360 instalments, the last
  of 1000.0000235424873127106412629, where version 3 gave 361, the last of about 10^-15. `FM-E021`
  is decided on the exact condition of the balance recurrence, A × (1 + i) > i × b_1 with b_1
  the first amount owed (A > i × P / (1 + i) in advance): an instalment that satisfies it is
  accepted also when the interest shown rounds up to the instalment, where version 3 refused
  it (1000 at 0.05 in advance repaid by 47.61904761904761904761904762: 1355 instalments).
- **`loans.number_of_instalments`: no tolerance, the interval of the number of instalments, a
  final adjustment (decisions of 2026-12-28).** Version 4 decides the number of instalments on
  exact values with no tolerance: version 3 took an n* within 10^-20 of a whole number as that
  number and accepted an amount owed above the instalment by up to 10^-20 of the principal,
  which with a negative rate and a tiny instalment stopped the search too early (1000 at −5%
  repaid by 10^-28: 898 instalments, the last of 9.9 × 10^-18, now 1334 with `FM-W022`). The
  instalment is known to one unit of its last nonzero decimal place and a converted rate to the
  roundings of its conversion; when the fractional number of instalments of that box holds one
  whole number, that number is the result and the final instalment is the exact amount owed
  there, above or below the instalment (1016 at 5% repaid by 131.57: 10 instalments, the last
  of 131.65361990372115234375). An instalment of `loans.instalment` rounded in any way to the
  units digit or to a decimal place gives back its number of instalments, or the result carries
  the new warning `FM-W022`, which means the number of instalments depends on the last digit of
  the instalment; the result then stands for the instalment as given. An instalment rounded to
  tens, hundreds or thousands is the exact amount it states (decision of 2026-12-29): the
  result is the exact plan for that amount, whose last instalment is shorter or carries the
  final adjustment (424,002 at 0.717% repaid by 20,900: 23 instalments, the last of
  40.147121276861403264287323931). A result can have one instalment fewer than version 3 gave
  (150,000 at 0.0034469485218691528261124614 repaid by 517.04227828037353247786336849: 9990,
  was 9991). Trailing zeros of the instalment change nothing: its uncertainty is one unit of
  its last nonzero decimal place, the units for a whole number, whose zeros before the decimal
  point are significant, plus half a unit when its digits fill a decimal. The interval decides
  before the limit of 10000 instalments: 150,000 at 0.01% repaid by 23.730341 takes 10000
  instalments with the final adjustment, and `FM-E001` applies only when the interval does not
  decide (repaid by 23.73).
- **A converted rate from the rate given (defect D-R of the final audit, SPEC-0015 decision
  D34).** For a pair of compoundings whose source frequency is not a whole multiple of the
  target, `rates.convert` version 3 took the root or the logarithm of the growth over one year
  as rounded to 28 places, and the rate form (a) of `loans.*` divided that nominal rate by the
  payments a year. When the growth is tiny its rounding is far from the exact growth: −64.5
  compounded continuously to monthly gave −11.944300933996646653291079084, the exact rate is
  −11.944428975197601046887750884, and every continuous rate from −64.2 to −64.5 gave the same
  monthly rate. The rate is now computed from the rate given and rounded once:
  $m' ((1 + r/m)^{m/m'} - 1)$, $m' (e^{r/m'} - 1)$ or $m \ln(1 + r/m)$, and the rate per
  payment period of `loans.*` and of `series.project` without the factor $m'$. 1000 at −64.5
  compounded continuously with monthly instalments has the periodic rate
  −0.9953690812664667539073125737, where version 3 of `loans.number_of_instalments` gave
  −0.9953584111663872211075899237. Ordinary rates move at most in their last digit, where the
  nominal rate divided by the payments a year was rounded twice. The growth over one year is
  still shown and still refused when it is 0 as a decimal or beyond the range. No golden case
  changes. The release 0.1.0-alpha.2 has the same defect.
- **`loans.amortisation_schedule`: the balances, the final adjustment and the range.** Each
  closing balance is the principal less the principal portions so far, held exactly and rounded
  once; version 4 rounded each balance from the one before it. The principal portions add up to
  the principal within the margin of SPEC-0009 AC14, not always exactly: on 512 seeded schedules
  their exact sum differs from the principal in 118, by at most 2.2 × 10^-27 of the principal
  (version 4: in 246). The final adjustment changes where (1 + i)^n is large: for 150,000 at 5%
  a period over 1,200 periods it is about −11, where version 4 gave 397. The totals are exact
  sums rounded once, so a schedule at the top of the decimal range that version 4 returned,
  because it added the rows one at a time with a rounding each, can now be `FM-E008`: a
  principal of 50080293103587675113970109883 at 0.01% a period over 10,000 periods. The
  final adjustment of a fixed principal schedule is now its definition, the last instalment
  less the balloon amount less the regular instalment of the period, one exact sum rounded
  once; it differs from the earlier value when the last instalment is rounded
  (999999999999999999999999999.7 at 0.0123456789 over 2 periods: 0.0019, was 0).
- **`statements.reorganise`: every check on exact values.** Each side of a relation, of the
  identity of the funds invested against the sources and of every other check is the exact sum of
  the amounts given. A consistent statement is never refused: version 5 failed with `FM-E012`, or
  refused it with `FM-E026`, when its amounts needed more than 28 digits together. A statement
  whose sides differ is always refused with `FM-E026`: version 5 accepted a difference below the
  last digit that a sum of 29 digits holds (for example 0.02 on totals of 2 × 10^27). The refusal
  shows each side and the difference exactly, with every digit, never 0, also when a side is
  beyond the range of a decimal, in the statutory and in the reclassified form; `FM-E008` is
  returned only for a consistent statement with an amount that cannot be shown. The amounts shown
  follow the totals rule. A total of the sources given in the reclassified form is shown as total
  funds invested, to which it is equal on exact values.
  Two fields are added, `income_statement.rounding_difference` and
  `balance_sheet.sources.rounding_difference`: always present, 0 for any statement whose sums a
  decimal holds exactly, and otherwise the amount that makes net income shown equal item 21 and
  total sources shown equal total funds invested shown, to the last digit, as Italian practice
  does with the rounding differences of statements in units of euro
  ([Accuracy](../methods/statements-reorganise.md#accuracy)). A client that reads the result
  with a closed list of fields must admit them.
- **Errors: values rounded on reading.** An error whose report names a field that was rounded as
  the input was read (warning `FM-W001` in a result) ends its message with `; warning FM-W001: `
  and the text of that warning, the value given and the value used; an error that names no field
  says it of every field rounded. This holds for every method; the report has no new field.
- **Rust callers (breaking).** For Rust callers of `fairmark-core`: the fields `left`, `right`
  and `difference` of `error::Reconciliation` (the details of `FM-E026`) are `String`, the exact
  decimal text of each amount, where they were `Decimal`; parse them to compute with them, and
  expect more digits than a `Decimal` holds. `error::Details` has a new public field, `note`:
  build it with `..Default::default()`. The JSON report of an error is unchanged in shape.
- **`series.project`: the field of a growth beyond the range.** With `annual_compound` and periods
  that divide a year, a stated growth g whose 1 + g exceeds the decimal range is `FM-E008` at the
  stated growth, with `/growth_basis` and `/timeline` in `pointers`; version 3 reported it at
  `/rate`, a field of `rates.convert`.
- **Explain.** Each method names its closed formulas and totals in `explain.conventions`, with
  the rounding of the exact fraction. `series.project` replaces the convention "values: computed
  with 28 to 29 significant digits, not rounded" with that line. In the methods of this section a
  negative value written after an operator is written between parentheses, for example
  `100 / (0.09 − (-0.02))`.
- **What to change.** Nothing; a result of an earlier version is verified with the release
  that produced it. `tvm.npv`, `tvm.xnpv`, `tvm.present_value` and the capital budgeting
  indicators follow the totals rule with their own versions
  ([below](#tvmnpv-version-5-and-tvmxnpv-version-4)).

## The ratio given and one name per solver

`coc.wacc` version 3, `tvm.irr` version 6 and `tvm.xirr` version 5 (SPEC-0003 and SPEC-0002,
amendments of 2026-12-24, issue #553) correct two outputs of available methods. Their inputs
are unchanged.

- **`coc.wacc`: the ratio you give is the ratio you read back (numerical).** With
  `debt_to_equity` given, the output `debt_to_equity` is that value, unchanged; version 2
  recomputed it from the rounded weights, so 0.7 could read 0.6999999999999999999999999999. With
  `debt_weight` w given, it is w / (1 − w) rounded once, as before. The WACC is computed exactly
  from the inputs and rounded once: with D/E, (ke + D/E × kd × (1 − t)) / (1 + D/E). Version 2
  added the products of rounded weights, so its last digit could be one unit off: ke 0.1, kd
  0.05, t 0.24 and D/E 0.7 give 0.0744705882352941176470588235, where version 2 gave ...236.
  `equity_weight`, `debt_weight` and `after_tax_cost_of_debt` keep their values, and the step
  "Debt-to-equity ratio" (given) or "Implied debt-to-equity ratio" (from the debt weight) and
  the WACC step, written with the inputs substituted, change in `explain`, with the rounding
  convention. What to change: nothing; a client that rounded `debt_to_equity` to compare it
  with the ratio given can compare it directly. Results saved with version 2 whose
  `debt_to_equity` or `wacc` changes do not pass `fairmark verify` against version 3. A D/E
  at the largest decimal, which version 2 refused with `FM-E008` (1 + D/E overflowed), is
  refused with `FM-E001` like any D/E whose equity weight rounds to zero.
- **`tvm.irr` and `tvm.xirr`: the solver is named the same way everywhere.** `solver` is a
  fixed list of values, `newton`, `bisection` and `grid_exact_root`, the type `acquisition.solver`
  of `dcf.fcff` and `dcf.fcfe` already uses, published in the output schema; versions 5 and 4
  wrote the free text "grid (exact root)" for a root exactly on a grid point. The step "Internal
  rate of return" writes the same value. No number changes. What to change: a client comparing
  the solver text reads `grid_exact_root`; `newton` and `bisection` are unchanged. The step of
  the IRR of an acquisition in `dcf.fcff` and `dcf.fcfe` writes `grid_exact_root` too. A
  result saved with version 5 of `tvm.irr` or version 4 of `tvm.xirr` whose `solver` reads
  "grid (exact root)" does not pass `fairmark verify` against the new version: verify it with
  the release that produced it.
- **Analyses.** `analysis.goal_seek`, `analysis.sensitivity`, `analysis.scenarios` and
  `analysis.tornado` keep their versions; when they evaluate one of these methods, the
  convention "inner method ... version ..." names the new version.

## `loans.amortisation_schedule` version 4

Version 4 adds `rounding.applies_to` ([methodology](../methods/loans-amortisation-schedule.md)):
`every_amount` also rounds the interest portion of each period; `constant_amount`, the default
when `rounding` is given, keeps the values of version 3, except the numerical change below.

- **Refusal of a rounding too coarse for the loan.** With `rounding`, also without
  `applies_to`, a schedule whose principal portion is zero or negative in a period after the
  grace period and before the last one is refused with `FM-E023`, naming the period. Version 3
  returned such a schedule, with the whole principal left to the last instalment (or, when the
  balance grew beyond the decimal range, `FM-E008` at `/rounding`). Every other input gives the
  same `value`, except the numerical change below.
- **Input hash.** When `rounding` is given without `applies_to`, the default
  `constant_amount` is written into the input that `meta.input_hash` covers and listed in
  `meta.defaults_applied`: the hash differs from the one of version 3, the `value` does not.
  `meta.method_version` and the rounding convention of `explain.conventions` change too.
- **Rust callers.** The type of `AmortisationScheduleInput.rounding` is now
  `ScheduleRounding`, with the field `applies_to`; `loans.instalment` keeps `Rounding`.

What to change: a client that relied on such a schedule rounds to more decimal places or uses
fewer instalments. A result saved with version 3 that gives `rounding` does not pass
`fairmark verify` against version 4, because its hash changed: verify it with the release that
produced it.

## Exact instalments: `loans.instalment` version 4

The level instalment (`loans.instalment`, and the French schedule) is one exact rational,
$(P (1 + i)^n - B)\,i / ((1 + i)^n - 1)$, rounded once; version 3 divided the amount financed by
the rounded annuity factor. A rounded instalment, or a rounded principal portion of a fixed
amortisation schedule ($(P - B) / (n - g)$), is that exact value rounded once to the places
chosen, no longer a 28-digit decimal rounded again. An unrounded instalment can move in its last
digit; a rounded one by one unit of the last place chosen when its exact value lies next to a
half: 1.0099999999999999999999999999 over 2 instalments at a rate of zero, rounded half up to the
cent, gives 0.50, where version 3 gave 0.51. `loans.instalment` moves to version 4 for it;
`loans.amortisation_schedule` version 4 includes it. What to change: nothing; results saved with
version 3 that change do not pass `fairmark verify`.

## Loan regimes, contractual and analytical

`loans.instalment` version 6, `loans.amortisation_schedule` version 6 and
`loans.number_of_instalments` version 5 take a required field `regime`, with no default
(SPEC-0009, Amendment B). `contractual` rounds every amount to the `decimal_places` and `mode` of
`rounding`, as the contract does; `analytical` refuses `rounding` and rounds every amount, half
even, to one common scale of s decimal places derived from the loan
([methodology](../methods/loans-instalment.md#regimes)). An input without `regime` is refused with
`FM-E001` at `/regime`, whose fix names both values: nothing changes silently, but every client,
notebook and tool call adds the field.

- **Mapping of the earlier inputs.** An input that gave `rounding` becomes `contractual`, with
  the same `rounding`; in the schedule `rounding.applies_to` is now required, so write
  `constant_amount` where the earlier version applied its default. The values are identical. An
  input without `rounding` becomes `analytical`, and its values change: every amount is rounded
  to s places, with s = max(0, 28 − q) and q the number of digits of the integer part of
  X = n × P × max(1 + max(i, 0), |w|), w = i / (1 + i), raised to the places of the principal,
  the balloon and the instalment when they have more. A long loan has fewer places than the
  earlier version gave its smaller values: 150000 at 0.5% over 360 periods has s = 20 and the
  instalment 899.32578772912859188719. The row identities, the sum of the principal portions
  and the totals become exact; the final adjustment becomes a multiple of one unit of the scale
  and can be larger than before on long loans at high rates.
- **Contractual without `rounding`, analytical with `rounding`.** Both are refused with
  `FM-E001`: the first at `/rounding`, which the contractual regime needs, the second at
  `/rounding`, naming `/regime`, because the analytical regime fixes its own scale.
- **Payments in advance in the schedule.** `timing: due`, refused with `FM-E001` before, is
  accepted: instalment k falls at time k − 1, the first amortising row pays no interest, an
  interest-only row (grace, bullet) pays w × D in advance, and the maturity row of a balloon or
  bullet loan is period n + 1 at time n
  ([methodology](../methods/loans-amortisation-schedule.md#payments-in-advance)).
- **Negative rates.** A negative periodic rate adds the warning `FM-W024` in the three methods,
  also on inputs that the earlier versions returned without a warning.
- **Result.** The output gains `regime` and `scale`: the decimal places of every amount, d under
  `contractual` and s under `analytical`; in the schedule `scale` is `null` under
  `constant_amount`, whose interest portions are not rounded. `meta.method_version`, the
  conventions and `meta.input_hash` change, since the input gains `regime`.

### The count of `loans.number_of_instalments` version 5

Version 5 takes `regime` and, under `contractual`, the `rounding` of the instalment
(`decimal_places` and `mode`); an `instalment` with more places than `decimal_places` is
refused with `FM-E001` at `/instalment`. It always returns the mathematical count N0, the first
k whose amount owed does not exceed the instalment, and the exact amount owed there, at most
the instalment ([methodology](../methods/loans-number-of-instalments.md)). Three consequences:

- **The count can grow by one, with `FM-W025`.** When version 4 returned n instalments and a
  final instalment b_n above the instalment (the final adjustment), version 5 returns n + 1, a
  final instalment of (b_n − A) × (1 + i) (in advance, b_n − A), and `FM-W025`, which states
  that with the final adjustment the contract has n instalments, the last of b_n. This is the
  case of every instalment of `loans.instalment` rounded down: 1000 at 10% over 3 periods has
  the instalment 402.11 rounded half up to the cent, and version 5 gives back 4 instalments,
  the last of 0.01749, with `FM-W025`. A client that reads `number_of_instalments` as the number of payments of the
  contract reads `FM-W025`, or uses `loans.amortisation_schedule`.
- **`FM-W022` with the uncertainty of the declaration.** The warning keeps its trigger, the
  interval of the instalment does not determine the count, with e_A = 10^−d / 2 under
  `contractual` and 10^−s / 2 under `analytical`. Version 4 took e_A from the last digit
  written (131.50 had e_A = 0.1); version 5 takes it from the declaration (0.005 with 2
  places), so some loans gain the warning and others lose it.
- **The limit of 10000 instalments applies to N0.** A loan that version 4 answered with 10000
  instalments and a final adjustment has N0 = 10001 and is refused with `FM-E001` at
  `/instalment`: 150000 at 0.01% repaid by 23.730341, whose message names the 10000
  instalments of the contractual reading, the last of 23.732051547395352725505443541.

A final instalment below the precision of a decimal is 0, with an explain step, as in version 4
(1000 at −5% repaid by 10^−28: 1334 instalments in both versions); the final instalment is
rounded once to a decimal, not to the grid.

What to change: add `regime` to every input of the three methods (and `applies_to` to the
`rounding` of the schedule), add `rounding` to the contractual inputs of the number of
instalments, and read `FM-W024` and `FM-W025`. Results saved with the earlier versions do not
pass `fairmark verify` against the new ones: verify them with the release that produced them.

## `statements.reorganise` version 3

This is the one breaking change of the window. Each point below lists what a client must
change. The [methodology page](../methods/statements-reorganise.md) describes version 3 in
full.

### Years: dated, in any order

- With more than one year, every year gives its `date` (the balance sheet date, ISO 8601).
  An undated year is `FM-E001` `missing` at `/years/<i>/date`. A single year may omit it.
- The years may be given in any order, for example current year first as a filing prints
  them. The engine sorts them by date; two years with the same date are `FM-E001` `conflict`.
  Consecutive years in date order must still be one financial year apart.
- `value.years` is in chronological order. Each year carries the new field `input_pointer`,
  its position in the input (`/years/<i>`). Pointers into the input keep the positions given;
  pointers into the result (`/value/years/<k>`) use the chronological positions.
- One line of `explain.conventions` lists the dates in order with their input positions.

What to change: add `date` to every year of a multi-year input. Read the years of the result
in order, or match them by `date` or `input_pointer`, not by the position given.

### Adjustments: one flat entry per adjustment and year

Version 2 gave each adjustment once, with `amounts`, a list aligned by position with `years`,
`null` where it did not apply. Version 3 gives one entry per adjustment and year, keyed by the
year's `date`:

```json
"adjustments": [
  {"kind": "operating_cash", "date": "2024-12-31", "label": "Till cash",
   "reason": "Cash needed to run the business", "amount": "40"},
  {"kind": "operating_cash", "date": "2023-12-31", "label": "Till cash",
   "reason": "Cash needed to run the business", "amount": "30"}
]
```

- `amount` replaces `amounts`. A year with no entry has no such adjustment.
- A `lease` gives its seven amounts (`asset`, `liability`, `liability_current`, `prepayment`,
  `payments`, `depreciation`, `interest`) as fields of the entry, not as one object per year.
- `interest_cost` of a `debt_like_provision` is one optional amount of the entry, not a second
  list.
- `label` and `reason` are repeated in the entry of each year.
- An entry whose `date` matches no year is `FM-E001` `enum`, with the dates of the years in
  `expected`. Two entries with the same `kind`, `label` and `date` are `FM-E001` `duplicate`.
  With dated years, an entry without `date` is `FM-E001` `missing`; with a single undated year,
  entries omit `date`, and an entry with one is `FM-E001` `conflict`.

What to change: write one entry per year in place of each `amounts` list, and drop the years
whose amount was `null`.

### Applied adjustments: `input_pointer` replaces `index`

Each entry of `adjustments_applied` names its adjustment by `input_pointer`
(`/adjustments/<k>`) instead of `index`. A pointer to an amount of an adjustment, in the
`source_pointers` of the reconciliations and in error reports, names the field of the entry:
`/adjustments/<k>/amount`, `/adjustments/<k>/<lease field>` or
`/adjustments/<k>/interest_cost`, in place of `/adjustments/<k>/amounts/<i>` and
`/adjustments/<k>/interest_cost/<i>`.

What to change: read `input_pointer` where the client read `index`, and the new source
pointers in the reconciliations.

### A total written as one number

A node with a total and parts may be given as one decimal, read as `{"total": <decimal>}`:
`"receivables": "950000"`. The nodes are `intangible_assets`, `tangible_assets`,
`receivables`, `prepayments_and_accrued_income`, `equity`, `provisions`,
`employee_severance_indemnity`, `payables` with its `financial_debt` and `shareholder_loans`,
and `accruals_and_deferred_income` of the statutory balance sheet;
`depreciation_and_write_downs` of the statutory income statement; `operating_working_capital`
and `net_financial_position` of the reclassified balance sheet. Errors,
diagnostics and `aggregate_pointer` then name the node as sent (`/.../receivables`), not
`/.../receivables/total`. Both spellings give the same `meta.input_hash`. A part of a node
given as one decimal is still named by its pointer inside the node, in `meta.defaults_applied`
and in `missing_any_of` (`/.../receivables/beyond_one_year`); to give that part, write the node
as an object.

What to change: nothing; the object form is still accepted.

### `amounts_unit`

The optional root field `amounts_unit` (`units`, `thousands` or `millions`) states the unit of
every amount of the input and the result. It is echoed in `value.amounts_unit`, `null` when not
given, and in one line of `explain.conventions`. No amount is ever scaled.

What to change: nothing; give it when the statements are presented in thousands or millions.

### Reclassified years: the current and non-current block

A reclassified balance sheet accepts the optional block `current_non_current`, with the fields
of the result's block (`fixed_assets`, `current_assets`, `inventories`, `cash`, `total_assets`,
`current_liabilities`, `non_current_liabilities`), each zero or more. The block is computed
from the amounts given, and its total assets and inventories are checked. Without the block,
its outputs are listed in `diagnostics.not_computed` with `reason_code` `missing_input` and the
pointer of the block, where version 2 listed them as `not_applicable`: the reclassified form
can now supply them. The composition of the net financial position stays `not_applicable` in a
reclassified year.

What to change: a client that read `not_applicable` as "never available" for these outputs
reads `missing_input` and may give the block.

### Defaults published in the schema

`treatments.write_downs_of_receivables` and `treatments.write_downs_of_fixed_assets` publish
`"default": "operating"`. The items taken as zero when not given (subscribed capital unpaid,
the "of which" parts, and the separate lines D and E presented within another aggregate)
publish `"default": "0"`. When each default applies, and how it is reported, does not change.

## `statements.reorganise` version 4

Version 4 follows 0.1.0-alpha.2 and was never released: version 5 replaces it before any
release, so 0.1.0 goes from version 3 to version 5, and a client of 0.1.0 reads this section and
the [next](#statementsreorganise-version-5) together. Version 4 adds the exact changes between consecutive years (SPEC-0005, amendment I),
and computes the parts of an amount given as zero without its maturity split (amendment J,
issue #503) and the "of which" parts not given within receivables or payables given as zero
(amendment K, issue #503). No input or output field breaks; amendments J and K are a
numerical change against version 3 for the inputs they apply to, carried by this unreleased
version.

- **Input: unchanged.** `schemas/statements.reorganise/v4.json` has the content of `v3.json`
  except descriptions: the nine `beyond_one_year` fields, `financial_debt` and
  `shareholder_loans` say that the part beyond one year is not needed when the amount is zero,
  and `financial_debt`, `shareholder_loans` and the two `trade` fields that they are zero when
  not given within an aggregate given as zero. No field, type, constraint, enumeration or default
  changes.
- **Output: additive.** One new field, `value.changes`, always present: a list with one entry
  per pair of consecutive years in chronological order, empty for one year. Each entry has
  `from_date`, `to_date`, `from_label`, `to_label` and eleven changes in currency units, each
  the amount of the later year − the amount of the earlier year, `null` when not computed (see
  [Changes between years](../methods/statements-reorganise.md#changes-between-years)). Nothing is
  removed, renamed, retyped or made nullable. The descriptions of `current` and `non_current` of
  the net financial position and of its components say "null when the maturity split is not
  given and the amount is not zero".
- **Values: unchanged, with one exception.** For every input valid in version 3,
  `value.years`, `value.amounts_unit`, `meta.defaults_applied`, and the checks and outputs not
  computed of each year are those of version 3, except where an amount is given as zero
  without its `beyond_one_year` (amendment J): financial debt, shareholder loans treated
  `financial_debt` or a `financial_debt` part of their split, C.II or D. Version 3 left the
  outputs that read its parts `null` and listed them in `diagnostics.not_computed`; version 4
  computes them with both parts zero and drops those entries. For B, C, assets D and
  liabilities E given as zero no value changes. Where payables D are given as zero without
  financial debt, shareholder loans or trade payables, or receivables C.II are given as zero
  without trade receivables (amendment K), version 3 left the net financial position, operating
  working capital or trade working capital `null`, waiting for those parts; version 4 takes the
  parts as zero and computes them. `meta.defaults_applied` and the checks do not
  change.
- **What else a client sees.** `meta.method_version` is `"4"`. With two or more years,
  `diagnostics.checks` gains one entry per pair
  (`change_in_funds_invested_equals_change_in_sources` at `/value/changes/<p>`), before the
  checks of the years (pointer order), and `diagnostics.not_computed` gains one entry per change
  not computed, at `/value/changes/<p>/<field>`; a client that counts these lists counts them
  again. `explain` gains one step per change computed and the conventions of
  the changes (with one year, one line saying that `changes` is empty). For each node given as
  zero without its part beyond one year, one convention per year says that both parts are
  zero; for B, C, assets D and liabilities E it replaces the line that read the amount as
  non-current or current. For each "of which" part taken as zero, one convention per year
  says so, and no assignment step is written for it.
- **Snapshots.** `v3.json` and `v3.output.json` are not edited; the schema history records
  version 4 as `unreleased`.

What to change: nothing, unless a client counts the entries of `diagnostics.checks` or
`diagnostics.not_computed` of a call with two or more years or of a call with a zero amount
without its split, or compares `explain` line by line. A client that asked the user for the
part beyond one year of a zero loan or debt, or for the parts of zero receivables or payables,
no longer needs to. A client that computed the changes from `value.years` can
read `value.changes` instead.

## `statements.reorganise` version 5

Version 5 follows 0.1.0-alpha.2 and is not yet released (`introduced_in` `unreleased` in the
schema history). It carries the findings of the promotion review and audit (SPEC-0005,
amendment L, issue #543). Version 4 was never released, so 0.1.0 goes from version 3 to
version 5: the changes of [version 4](#statementsreorganise-version-4) and those below apply
together (maintainer decision of 2026-12-24). No input or output field is removed or renamed;
amendment L is a numerical change against version 4 for the inputs it applies to. The method
became available with issue #550 (maintainer decision of 2026-12-24).

- **Input: one keyword removed, two inputs refused.** `schemas/statements.reorganise/v5.json`
  has the content of `v4.json` except descriptions and the `"default": "0"` of the seven items
  taken as zero when not given (`subscribed_capital_unpaid`, the "of which" parts
  `receivables.subscribed_capital_unpaid`, `receivables.prepayments_and_accrued_income`,
  `provisions.of_which_derivative_liabilities`, `payables.accruals_and_deferred_income`, and
  the totals of the separate lines D and E): an item not given is still taken as zero, now
  stated in the conventions. A year `label` that is blank, or that names a year already named
  (two labels equal once the spaces around them are removed, or a label equal to the date that
  names another year), and `treatment_overrides` for a year with neither form, are refused with
  `FM-E001`. No field or type changes.
- **Output: closed lists documented.** `adjustments_applied[*].kind` and `line`, and
  `esma_view.not_separable[*].esma_lines` and `reported_in`, are documented enumerations; the
  values written are those of version 4. Nothing is removed, renamed or made nullable.
- **Values.** A year without an income statement returns `income_from_operating_investments`
  `null`, listed in `diagnostics.not_computed` with the pointer of the statement, where
  version 4 gave zero. A year without a balance sheet returns the non-operating assets,
  quasi-equity items, debt-like items, their totals and line B of the ESMA view `null`, listed
  likewise, where version 4 gave zero or an empty list, and the changes that read them are
  `null`. C17-bis not given with both `exchange_gains` and `exchange_losses` given is derived
  and enters the financing result, profit before tax and net income, which version 4 left
  `null`. A part beyond one year of B, C, assets D or liabilities E given without the total of
  its node now gives the non-current amounts. The items taken as zero leave
  `meta.defaults_applied` and are stated in the conventions instead. An input with several
  inconsistencies between totals and parts is refused with every `FM-E026` in one report,
  where version 4 gave the first.
- **What else a client sees.** `meta.method_version` is `"5"`. A convention of an adjustment
  not applied says whether its source is not given or not computed, and names the inputs it
  lacks. Requirements of SPEC-0014 in the conventions are written `SPEC-0014 Rnn`.
- **Snapshots.** `v4.json` and `v4.output.json` are not edited; the schema history records
  version 5 as `unreleased`.

What to change: nothing, unless a client reads the items taken as zero in
`meta.defaults_applied`, counts the entries of `diagnostics.not_computed` of a call with a
statement not given, reads only the first entry of an error report, gives a blank or repeated
year label, or compares `explain` line by line.

## `tvm.xmirr` version 2

`tvm.xmirr` is new after 0.1.0-alpha.2 and in preview; version 1 was never released, and its
snapshots `v1.json` and `v1.output.json` are not edited (SPEC-0016 R34, R37; issue #556).

- **Output.** Each entry of `flows` replaces `value` with `present_value_at_origin` (the present
  value at the earliest date of a negative net amount) and `value_at_horizon` (the value at the
  latest date of a positive net amount); the field that does not apply is `null` and listed in
  `diagnostics.not_computed` as not applicable.
- **Values.** The flows of one instant under the day count are netted, each net the exact sum of
  its amounts rounded once; the growth comes from the sums before their rounding, as in
  `tvm.mirr` version 4; the sums shown are the exact sums rounded once.
- **Explain and errors.** The rate step writes the sums shown only when they give the rate within
  one unit of its last digit; every input error of the flows, the horizon and the rates comes in
  one report.

What to change: read `present_value_at_origin` or `value_at_horizon` instead of `value`.

## `tvm.mirr` version 4

Version 4 follows 0.1.0-alpha.2 and is not yet released (`introduced_in` `unreleased` in the
schema history). It carries the fix of the precision defect found by the promotion audit of the
capital budgeting indicators (SPEC-0015, amendment of 2026-12-25, issue #556). No input or output
field is added, removed, renamed or retyped; `v3.json` and `v3.output.json` are not edited.

- **Values.** The rate is the $n$-th root of the quotient of the two sums before their
  rounding, no longer of the sums shown. Each discounted and compounded flow is rounded once, as
  in version 3. `pv_negative_flows` and `fv_positive_flows` are the exact sums rounded once, the
  correctly rounded values, where version 3 showed the decimal sums of the rounded values: they
  can move by one unit of their last digit (flows −10^-28, −10^-28, 1 at a finance rate of 1
  show −0.0000000000000000000000000002, where version 3 showed −0.0000000000000000000000000001).
  The rate moves only where a sum shown kept few significant digits: for
  flows 0, 0, −100, 50, 60 at a finance rate of $10^{14}$ and a reinvestment rate of 0.1, the
  present value of the outflow is shown as −0.00000000000000000000000001, and version 4 returns
  10355579.763416272802888176849, within one unit of its last digit, where version 3 was wrong
  from the fourth significant digit. The three ECMA-376 golden cases are unchanged.
- **Errors.** A sum below the decimal precision, shown as 0, no longer gives `FM-E008`: the rate
  is computed. A rate below the precision is 0, its explain step marked and one convention line
  added. `FM-E008` remains for a rate that no decimal holds, and its message names the modified
  internal rate of return.
- **What else a client sees.** `meta.method_version` is `"4"`; two more lines in
  `explain.conventions` say that each sum shown is the exact sum rounded once and that the
  growth comes from the sums before their rounding, with the guarantee of the rate.

What to change: nothing, unless a client compares the last digits of `mirr`,
`pv_negative_flows` or `fv_positive_flows` with a result of version 3, or relies on `FM-E008`
for a sum below the precision.

## `tvm.npv` version 5 and `tvm.xnpv` version 4

Both follow 0.1.0-alpha.2 and are not yet released. No input field or output field changes;
`v4.json` of `tvm.npv` and `v3.json` of `tvm.xnpv`, with their output snapshots, are not edited
(SPEC-0016 amendment A, R39 to R42; issue #556).

- **Values (the totals rule).** The net present value is the exact sum of the present values
  shown, rounded once, half to even, where versions 4 and 3 added them one at a time in decimal
  arithmetic, each addition rounded to 28 or 29 significant digits. It can move in its last
  digits (by up to 45 units of the last digit in a seeded sample of 300 series): −1000, 1, 1, 1
  at 10% give −997.5131480090157776108189331, where version 4
  gave −997.5131480090157776108189332; `tvm.xnpv` gives the same on dates one year apart. A
  partial sum beyond the decimal range is no longer `FM-E008` when the total fits: only the
  total can exceed the range. Every golden case keeps its digits. The NPV of
  `tvm.profitability_index` and `tvm.equivalent_annual_annuity`, still at version 1, is the same
  number, and the function that `tvm.irr`, `tvm.xirr` and the acquisition IRR of `dcf.fcff` and
  `dcf.fcfe` set to zero is this sum, so `npv_at_irr` stays the `npv` of `tvm.npv` at the rate
  returned.
- **`tvm.npv` version 5.** The explain step "Net present value" writes the present values it
  adds, for example, for −1000, 300, 400 at 10%,
  `-1000 + 272.72727272727272727272727273 + 330.57851239669421487603305785`, where version 4 wrote
  `Σ present values`, and
  one line of `explain.conventions`, the line of the totals rule that the DCF methods write,
  states how the NPV is formed.
- **`tvm.xnpv` version 4.** The description of `year_fraction` in `v4.output.json` reads "the
  exact ratio of the day count rounded once to a decimal (at most 28 decimal places and a
  96-bit mantissa, so fewer decimal places above about 7.92 years)": version 3 said "rounded
  once to 28 decimal places", which is not true above about 7.92 years. The explain step "Net
  present value" writes the present values it adds through the same helper as `tvm.npv`, a
  payment after the first flow as a subtraction: at 10%, −1000 on 1 January 2024, 300 on
  1 January 2025, −50 on 1 July 2025 and 800 on 1 January 2026 give
  `-1000 + 272.65606644806214710081159459 − 43.344867420469736865782250032 +
  660.98440351045368994136144144`, where version 3 wrote `Σ present values`, and the line of the
  totals rule states how
  the XNPV is formed.

What to change: nothing, unless a client compares the last digit of `npv` or `xnpv` with a
result of the earlier version, relies on `FM-E008` for a partial sum, compares `explain` line by
line or checks `meta.method_version`.

## `tvm.present_value` version 4

Version 4 follows 0.1.0-alpha.2 and is not yet released (SPEC-0016 R42, SPEC-0002 R15; issue
#556). No input field or output field changes; `v3.json` and `v3.output.json` are not edited.

- **Values.** `present_value` is the exact sum of `present_values`, rounded once (the totals
  rule), where version 3 added them one at a time in decimal arithmetic: it can move in its last
  digits. 100, 1, 1, 1 at 10%, end of period, give 93.16986544634929308107369715,
  where version 3 gave 93.16986544634929308107369714. A partial sum beyond the decimal range is
  no longer `FM-E008` when the total fits. Every golden case keeps its digits.
- **Explain.** One line of `explain.conventions` states the totals rule; the step "Present
  value" keeps `Σ present values` over the present values of the steps above.

What to change: nothing, unless a client compares the last digit of `present_value` with a
result of version 3, relies on `FM-E008` for a partial sum or compares `explain` line by line.

## The IRR of the totals rule

`tvm.irr` version 7, `tvm.xirr` version 6, `dcf.fcff` version 8 and `dcf.fcfe` version 6 follow
0.1.0-alpha.2 and are not yet released (SPEC-0016 R42 to R44; issue #556; versions confirmed by
the maintainer on 2026-12-26). `tvm.irr` and `tvm.xirr` change because SPEC-0015 R10 requires
their solvers to set to zero the NPV of `tvm.npv` and the XNPV of `tvm.xnpv`; the DCF methods
change because the solver of the IRR of an acquisition takes its function from the same sum
(`PresentValueSum::total`). No input field or output field changes; the earlier snapshots are
not edited.

- **Values.** The function that each solver sets to zero is the net present value of `tvm.npv`
  version 5 (or of `tvm.xnpv` version 4), the exact sum of the present values rounded once,
  where the earlier versions added them one at a time in decimal arithmetic. `npv_at_irr` and
  `xnpv_at_xirr` stay the `npv` of `tvm.npv` and the `xnpv` of `tvm.xnpv` at the rate returned,
  and can move in their last digits; the rate can move in its last digits. On a
  seeded sample of 300 series, `irr` moved in 21 and `npv_at_irr` in 152, `xirr` in 38 and
  `xnpv_at_xirr` in 151; the rest kept every digit. In `dcf.fcff` and `dcf.fcfe` only the IRR
  of the acquisition and its net present value at that rate can move, when `entry_price` is
  given. Every golden case keeps its digits.
- **Exact nets (`tvm.xirr` version 6).** The flows of one instant under the day count are
  netted as the exact sum of their amounts rounded once, where version 5 added them one at a
  time, each addition rounded: a net that is not zero keeps the sign of the exact net. The sign
  changes and the proof of uniqueness read these nets: −5; 10^28, 0.4, −10^28 and −0.3 on one
  date; −1; 10 now has three sign changes and `uniqueness_verified` false, where version 5 read
  the net −0.3 and proved a unique rate. A net that fits the decimal range is no longer
  `FM-E008` because a partial sum did not.
- **Flows that lose a sign when netted.** `FM-E006` reads "after the flows of one instant under
  the day count are netted"; `pointers` names the dates of the flows netted together and
  `/day_count` when given, and the `fix` names those dates.
- **A flow beyond the range at the trial rates (`tvm.xirr` version 6).** The solver still sets
  to zero the XNPV of the flows as given. When it does not converge because a flow of an
  instant of several flows has a present value beyond the decimal range at the trial rates,
  `FM-E005` names that flow at its amount and the fix asks for the flows of that instant
  netted in one amount; version 5 gave the general message with no pointer.
- **The last flow of an acquisition (`dcf.fcff` version 8, `dcf.fcfe` version 6).** When the
  last explicit flow and the terminal value fall at one time, they form one flow, their exact
  sum rounded once, which one convention line states.
- **What else a client sees.** `meta.method_version` is the new version, and one line of
  `explain.conventions` states the function the solver sets to zero.

What to change: nothing, unless a client compares the last digits of an IRR or of the value at
the IRR with a result of the earlier version, reads `uniqueness_verified` for flows of one
instant that cancel at the scale of 10^28, or matches the text of `FM-E006`.

## Analyses: where the errors of the evaluated method point

This change follows 0.1.0-alpha.2 and is not yet released (issue #200, SPEC-0008 Amendment A).
The four analyses move to version 4 (`introduced_in` `unreleased`): one method version always
gives the same output, bit for bit, in every release (maintainer decision of 2026-12-23). No
computed value changes: it is not a numerical change. Their v4 input schemas equal those of
version 3 except descriptions; `v3.json` and `v3.output.json` are not edited.

- **Pointers of an inner error (goal seek and tornado version 4).** An error or a warning of the
  evaluated method at a value the analysis wrote now points at the field of the request that
  gave the value: `/bracket/0`, `/bracket/1` or `/bracket` for the goal seek variable,
  `/variables/k/low` or `/variables/k/high` for a tornado shock. Version 3 named
  `/base_input/<variable>`, whose value in the request was not the value refused. Every other
  field stays under `/base_input`. For example, goal seek on `tvm.npv` with `bracket`
  `["-2", "0.5"]` on `/rate` is refused with `FM-E003` at `/bracket/0`, where version 3 said
  `/base_input/rate`. The `pointer` and `pointers` of a report are stable between releases
  (ADR 0014 G5). The v4 output schemas of these two equal those of version 3 except
  descriptions.
- **Recorded errors (sensitivity and scenarios version 4).** The error held by a failed cell or
  scenario gains `pointer`, `pointers` and `reason` beside `code` and `message`: the first entry
  of the report of the evaluated method, its pointers located the same way (`/rows/values/i`,
  `/columns/values/j`, `/scenarios/k/overrides/m/value`, otherwise under `/base_input`). When
  a cell or a scenario has several inner errors, the one recorded is the first in the canonical
  order of the located pointers (R25, R27), so the recorded error, its code included, can differ
  from version 3, which recorded the first in the order of the pointers within `base_input`. The
  order follows the request: entries are ordered by their located pointer, so an error at a
  field under `/base_input` comes before one at a value the analysis wrote, the overrides of a
  scenario in the order given, and in a table the column value (`/columns/values/j`) before the
  row value (`/rows/values/i`); which variable is on the rows and which on the columns decides
  which error is recorded. For example, `tvm.perpetuity` with `base_input`
  `{payment: 100, rate: 0.05, growth: 0.01, timing: ordinary}`, rows `/growth` `["-1"]` and
  columns `/rate` `["-1"]`: both values are refused; version 3 recorded `FM-E001` (the growth),
  version 4 records `FM-E003` at `/columns/values/0` (the rate). Only the first error is
  recorded; the others are one direct run of the method away. The top-level errors of these two methods come from the base input and the
  base case, which write no value, so their pointers do not change. The v4 output schemas gain
  the three properties (and the definition of `reason`); the output of version 3 stays as it
  was published.
- **Messages.** The message and the fix of an inner error, and the message of a warning of the
  evaluated method, start with a clause that names the input they refer to:
  `<method> on base_input: `, or `<method> on base_input with <p> = <v>, ...: ` with the values
  the analysis wrote; the rest is unchanged. The fix that `FM-W001` adds from the evaluated
  method for a field of `base_input` starts with `<method> on base_input: `. Messages and fixes
  are guidance, not contract.
- **`expected` inside an analysis.** An `expected` of the evaluated method that quotes a field
  by its pointer is written in words inside the four analyses, where that pointer would not
  resolve in the request: the `FM-E004` of `dcf.fcff`, `dcf.fcfe` and `tvm.perpetuity` reads "a
  growth lower than the discount rate" there; a direct call of any method is unchanged.
- **Conventions.** The per-cell rule of sensitivity and the per-scenario rule of scenarios say
  that a failed entry holds its code, message, reason and the pointer of the value that caused
  it.

What to change: a client that read the pointer of an inner error of goal seek or tornado as a
field of `base_input` reads it as a field of the request, which is what `pointer` always
meant: the bracket end or the shock to correct. A client that parsed the message of a failed
cell or scenario to find the field reads `pointer` instead. `fairmark verify`: a result of
`analysis.sensitivity` or `analysis.scenarios` saved before this change with at least one failed
cell or scenario does not pass against the new engine, because its recorded error gains fields
and its message the clause; its report names the stored and current method versions, says
which fields of `value` differ, and gives the release to install to verify it
([command line](../guides/cli.md#verifying-a-saved-result)). Results without failed entries,
and every result of goal seek and tornado, keep their `value` and `meta.input_hash`, so they
pass `fairmark verify` against the new engine; the report still says that the method version
changed.

## Declared capital structure and two peer beta procedures

`coc.wacc`, `coc.beta_relever`, `coc.beta_peers` and `coc.cost_of_equity` version 4 (SPEC-0003,
amendment of 2026-12-29, issue #577). A ratio of debt to equity now states on which basis it is
measured, which structure it describes and what counts as debt; `coc.beta_peers` also states the
order in which it unlevers and aggregates. The declarations change no number. A request of
version 3 is refused by version 4 with `FM-E001`, reason `missing`, whose fix names the field
to add.

- **Three required declarations.** In `coc.wacc` add `weight_basis`; in `coc.beta_relever` and
  `coc.beta_peers` add `debt_to_equity_basis`, at the input root; in `coc.cost_of_equity` add
  `debt_to_equity_basis` inside `relever` (it is refused at the root). Each method also takes
  `capital_structure_reference` and `debt_definition` in the same place. The values are:
  basis `market_value` or `book_value`; reference `current`, `target`, `industry`,
  `planned_by_buyer`, `implied_by_valuation` or `prescribed`; debt `gross` or `net`. A request
  that gave the target structure at market values with gross debt adds
  `weight_basis: market_value` (or `debt_to_equity_basis`), `capital_structure_reference:
  target` and `debt_definition: gross`. `coc.cost_of_equity` with `levered_beta` needs no
  declaration.
- **Companion texts.** `book_value` requires `weight_basis_justification` or
  `debt_to_equity_basis_justification`, the convention that prescribes book values, and raises
  warning `FM-W023`; `prescribed` requires `prescribed_reference`. Given with another value,
  either text is refused (`FM-E001`, reason `requires`): remove the field, or change the
  declaration.
- **What the result says.** Each declaration is echoed in `explain.conventions` as
  `<name>: <value>, declared (changes no number)` (prefixed `relever: ` in
  `coc.cost_of_equity`); values and steps are those of version 3, and `coc.beta_peers` with
`unlever_each_then_aggregate` adds the steps of its new outputs after them. The convention
  "target weights from ..." of `coc.wacc` reads "weights from ...". `meta.input_hash` differs,
  since the input differs: a result saved with version 3 does not pass `fairmark verify`
  against version 4; verify it with the release that produced it.
- **`coc.beta_peers`: `procedure`, required.** `unlever_each_then_aggregate` is the procedure
  of version 3, with its numbers, and its steps in their order followed by `Sum of levered
  betas`, `Mean levered beta` and `Median levered beta`; `aggregate_then_unlever` takes the mean or the median
  of the levered betas and unlevers it at the sector D/E, which requires
  `sector_debt_to_equity_measure` (`aggregate` or `median`) and `sector_tax_rate`, and refuses
  the `tax_rate` of each comparable. The sector fields are refused with
  `unlever_each_then_aggregate`. A comparable may give `debt` and `equity`, in one currency and
  unit for all, instead of `debt_to_equity`; `aggregate` requires them. What to change: add
  `procedure: unlever_each_then_aggregate` to keep the results of version 3.
- **`coc.beta_peers` outputs.** `mean_levered_beta`, `median_levered_beta` and
  `sector_debt_to_equity` are new; `unlevered_betas`, `mean_unlevered_beta` and
  `median_unlevered_beta` are `null` with `aggregate_then_unlever`, and `sector_debt_to_equity`
  is `null` with `unlever_each_then_aggregate`, each listed in `diagnostics.not_computed` with
  the reason code `not_applicable`. A client reading these fields accepts `null`.
- **`coc.cost_of_equity`: no input without effect.** A `specific_risk_justification` given
  while `specific_risk_premium` is absent or zero, and a `country_exposure` given while
  `country_risk_premium` is absent or zero, are refused (`FM-E001`, reason `requires`); version 3
  recorded the first in the conventions as "recorded, not used" and ignored the second. What to
  change: remove the field, or give the premium.
- **Python SDK.** `fm.coc.wacc` takes the required keyword arguments `weight_basis`,
  `capital_structure_reference` and `debt_definition`, and the optional
  `weight_basis_justification` and `prescribed_reference`; `fm.coc.beta_relever` and
  `fm.coc.beta_peers` the same with `debt_to_equity_basis` and
  `debt_to_equity_basis_justification`; `fm.coc.beta_peers` also `procedure` (required),
  `sector_debt_to_equity_measure` and `sector_tax_rate`. The `relever` mapping of
  `fm.coc.cost_of_equity` carries the declarations. A call written for version 3 raises a
  `TypeError` for the missing keyword arguments.
- **Analyses.** `analysis.goal_seek`, `analysis.sensitivity`, `analysis.scenarios` and
  `analysis.tornado` keep their versions; a `base_input` for one of the four methods carries the
  new fields, and the convention "inner method ... version ..." names version 4.
