# Warning codes

--8<-- "docs/_includes/development-version.md"

A warning tells the reader of a result something they could miss: a value the engine used as
given although it looks wrong, a default that decided an amount, a convention that moves a
value. A warning never stops the calculation and never changes a number: the result is complete
and exact. Conditions that make a result impossible are errors, with their own codes (see
[error codes](errors.md)).

Every warning is an entry of `diagnostics.warnings` in the result envelope:

```json
{"code": "FM-W012", "pointer": "/net_financial_position",
 "message": "no net financial position given (`/net_financial_position`): zero is subtracted, ..."}
```

- **`code`** is stable: `FM-W` and three digits. A code is never reused or renumbered; a new
  condition takes the next free code, which is an additive change of the envelope. A client
  accepts codes it does not know.
- **`pointer`** is an RFC 6901 JSON pointer to the field the warning concerns, from the root
  the table below states: the **input** the client sent (inside an analysis, the field of the
  analysis that gave the value, otherwise under `/base_input`, [below](#warnings-inside-an-analysis)),
  or the **envelope** of the result (it is then `/value` or a pointer starting
  with `/value/`). It is
  `null` only where the table says so.
- **`message`** is one sentence in English. It is guidance, not contract: its wording may
  change between releases; `code` and `pointer` do not.

Each warning is also echoed once in `explain.conventions`, as `warning FM-Wnnn: <message>`, in
the same order as `diagnostics.warnings`. No convention starts with `warning` without its
entry. Read `diagnostics.warnings` rather than parsing the conventions.

## Order of the warnings

`diagnostics.warnings` lists the warnings in the order the engine writes them, the same order
as their echo in `explain.conventions`. The warnings of the method come first, in the order of
its computation; in an analysis these are its own `FM-W016`, then the warnings of the
evaluation of `base_input` (or, for goal seek, of the solved evaluation). The warnings about the
input as it was read come last: every `FM-W001` (a decimal rounded on reading) ordered by
pointer, then every `FM-W018` (an amount written as an Italian thousands group), then every
`FM-W017` (a value that arrived as a binary float), each kind ordered by pointer, array indices
compared as numbers. The order does not depend on the order of the keys of the
input.

## Catalogue

The engine serves these entries on every channel, with the error codes, as the
[code catalogue](errors.md#the-code-catalogue).

<!-- generated:codes:start (scripts/codes_reference.py) -->
| Code | Meaning | Methods | Pointer root | Fix | Added in |
| --- | --- | --- | --- | --- | --- |
| `FM-W001` | A decimal of the input has more digits than a decimal holds and is rounded as it is read (ADR 0014 G7) | every method | `input` | Give the value with at most 28 decimal places and 28 significant digits, or use the rounded value the warning reports | 0.1.0-alpha.1 |
| `FM-W002` | The base value is negative, so a positive growth makes the values more negative | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `series.project` | `input` | Check the sign of `base_value`: a negative base is projected as given | 0.1.0-alpha.1 |
| `FM-W003` | A growth is applied to a negative flow, once per period | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `input` | Check the sign of the projection; give the flows of the stage explicitly with `projection` `given` when a growth of a negative flow is not intended | 0.1.0-alpha.1 |
| `FM-W004` | The nominal perpetual growth is below the expected inflation of the terminal phase | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `input` | Raise the perpetual growth to at least the expected inflation, or keep it to value a decline in real terms after the horizon | 0.1.0-alpha.1 |
| `FM-W005` | No terminal value is included, given or by default | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `input` | Give a terminal value in `terminal` (`given`, or a `tv.*` technique), or include an exit value in the last flow | 0.1.0-alpha.1 |
| `FM-W006` | A given terminal value is negative | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `input` | Check the sign of the given terminal value; keep it negative for a cost at the horizon, such as a decommissioning cost | 0.1.0-alpha.1 |
| `FM-W007` | The terminal value is negative, or its weight falls outside 0 to 1, so the weight is not meaningful as a share of the value; inside an analysis other than goal seek the pointer is `null`, because the result it names is not returned | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `envelope` | Nothing to correct: read the terminal value weight as not meaningful; the terminal value and the value are reported as computed. With a terminal value of zero or more, a weight outside 0 to 1 comes from a negative present value of the explicit flows: check their signs | 0.1.0-alpha.1 |
| `FM-W008` | The growth of a generated last stage differs from the perpetual growth | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `input` | Align the growth of the last explicit period with the perpetual growth, or extend the explicit horizon until the growth is steady | 0.1.0-alpha.1 |
| `FM-W009` | A price at a date (exit multiple, liquidation, residual value, given value) is discounted at N − 0.5 | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `input` | Give `terminal_discount_time` `horizon` for a price at a date, unless discounting it half a period earlier is intended | 0.1.0-alpha.1 |
| `FM-W010` | Under mid-period timing a perpetuity-growth terminal value is discounted at N | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `input` | Give `terminal_discount_time` `mid_period` for a perpetuity-growth terminal value under mid-period timing, unless discounting it at the horizon is intended | 0.1.0-alpha.1 |
| `FM-W011` | The equity value is negative; inside an analysis other than goal seek the pointer is `null`, because the result it names is not returned | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `envelope` | Check the net financial position, the bridge items and the flows; a negative equity value is reported as computed, not floored at zero | 0.1.0-alpha.1 |
| `FM-W012` | No net financial position given: zero is subtracted | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcff` | `input` | Give `net_financial_position` to value the equity, with zero amounts when there is no debt and no cash | 0.1.0-alpha.1 |
| `FM-W013` | No other items of a net financial position given: the default `[]` is applied, so no other item enters the net financial position | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `ratios.capital_structure`, `ratios.debt_service` | `input` | List the other items of the net financial position in `other_items`, or give `[]` for none | 0.1.0-alpha.1 |
| `FM-W014` | No reserve balance given: the LLCR assumes no reserve account; when the LLCR is not defined (debt outstanding zero or negative) the message says that the assumption changes no number | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `ratios.debt_service` | `input` | Give the reserve balance in `/debt_schedule/reserve_balance`, or 0 for none | 0.1.0-alpha.1 |
| `FM-W015` | A non-zero B10 c or B10 d is placed below EBITDA by the default treatment `operating` | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `statements.reorganise` | `input` | Give the treatment of the write-down in `treatments` (`write_downs_of_fixed_assets` or `write_downs_of_receivables`), `operating` or `investing`, to confirm or change its place | 0.1.0-alpha.1 |
| `FM-W016` | The method an analysis evaluates is `preview` (ADR 0012) | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado` | `input` | Read the results as not independently verified, or evaluate a method whose status is `available` | 0.1.0-alpha.1 |
| `FM-W017` | A value of the input arrived at the adapter as a binary floating-point number: a Python `float` given to the SDK, or a JSON number a client library read as a float, so digits beyond about 17 may be lost; reported on every Python channel given Python values (the SDK, function calling given a mapping, and LangChain); the MCP server reads its arguments from the request text and never receives a float (ADR 0022) | every method | `input` | Send decimals as strings, or as JSON numbers that no library converts to floats; in Python use `Decimal` or strings | 0.1.0-alpha.1 |
| `FM-W018` | A decimal string of an amount field is written as one Italian thousands group (for example `12.500`): it is read with the point as the decimal separator (12.5), as the standard number format reads it, and the warning gives the value an Italian reading would give (12500); rates, betas, multiples, factors and counts never raise it | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `coc.beta_peers`, `dcf.fcfe`, `dcf.fcff`, `dcf.free_cash_flows`, `loans.amortisation_schedule`, `loans.instalment`, `loans.number_of_instalments`, `ratios.capital_structure`, `ratios.covenants`, `ratios.debt_service`, `ratios.liquidity`, `ratios.profitability`, `ratios.working_capital`, `statements.cash_flows`, `statements.reorganise`, `tv.compare`, `tv.exit_multiple`, `tv.gordon`, `tv.h_model`, `tv.limited_horizon`, `tv.liquidation`, `tv.normalised_income`, `tv.value_driver`, `tvm.annuity`, `tvm.equivalent_annual_annuity`, `tvm.future_value`, `tvm.irr`, `tvm.mirr`, `tvm.npv`, `tvm.payback`, `tvm.perpetuity`, `tvm.present_value`, `tvm.profitability_index`, `tvm.xirr`, `tvm.xmirr`, `tvm.xnpv` | `input` | Write the amount without a thousands separator (12500), or, when it is meant as written, with the decimals it has (12.5); or declare the number format `number_format` `it` to read numbers written in the Italian format | 0.1.0-alpha.2 |
| `FM-W019` | The flows of the first or the last date of `tvm.xmirr` net to zero: the date still sets the time origin or the horizon, as a leading or trailing zero period does in `tvm.mirr`, and lengthens the time over which the rate is measured, which moves the XMIRR towards the finance rate (an earlier origin) or the reinvestment rate (a later horizon) | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `tvm.xmirr` | `input` | Remove the date whose flows net to zero to measure from the first and to the last non-zero flow, or keep it when the investment period really starts or ends on it | 0.1.0 |
| `FM-W020` | Under the `zero` treatment the interest tax shield of a period is below t × interest expense (EBIT below the interest, or negative), while a discount rate built with a full shield (Kd × (1 − t), a beta relevered with (1 − t)) assumes it in every period | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.free_cash_flows` | `input` | Give the discount rates per period (`cost_of_equity_per_period` in `dcf.fcfe`, which discounts these flows), each reflecting the shield applied in its period, for example built with the effective tax rate on interest of that period: the warning is then not raised and a convention of each period named states the shield applied and the full shield; use `credit` when the tax saving of a loss is available (methodology: consistency with the discount rate) | 0.1.0 |
| `FM-W021` | A `linear_decline` stage has a growth that rises (`to_growth` above `from_growth`): it is computed as given | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `dcf.fcfe`, `dcf.fcff` | `input` | Correct `to_growth` or `from_growth` of the stage so that the growth declines (`to_growth` at or below `from_growth`), or use `constant_growth`; a growth meant to rise is computed as given | 0.1.0 |
| `FM-W022` | The number of instalments of `loans.number_of_instalments` depends on the last digit of the instalment: the instalments within one unit of its last nonzero decimal place and the rates the rate given allows repay the loan in a fractional number of instalments whose interval holds more than one whole number (n_hi above n_lo). Or the interval cannot decide it: its slow corner does not repay the loan, or needs more than the instalments allowed. No final adjustment is made | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `loans.number_of_instalments` | `input` | The result stands for the instalment as given: its number of instalments is the first whose amount owed does not exceed the instalment, with no final adjustment. To decide the number of instalments of the loan meant, give `instalment` with more significant decimal places, or give the number of instalments to `loans.instalment` and use the instalment it returns | 0.1.0 |
| `FM-W023` | The capital structure is declared at book values (`weight_basis` or `debt_to_equity_basis` `book_value`): the sources of the methodology recommend the weights and the D/E at market values, so the result rests on the convention that the justification states | `analysis.goal_seek`, `analysis.scenarios`, `analysis.sensitivity`, `analysis.tornado`, `coc.beta_peers`, `coc.beta_relever`, `coc.cost_of_equity`, `coc.wacc` | `input` | Give the ratios at market values and declare `market_value`; keep `book_value` only where a convention prescribes it, as the justification says | 0.1.0 |
| `FM-W024` | `classification.interest_and_dividends` is not given: the default `operating` of OIC 10 (December 2016) decides the totals of operating, investing and financing activities | `statements.cash_flows` | `input` | Give `classification.interest_and_dividends`, `operating` (OIC 10, the text in force) or `by_source` (IAS 7 as amended by IFRS 18), to confirm or change where interest and dividends are presented | 0.1.0 |
| `FM-W025` | No disposals are given for a pair: the default none leaves any gain or loss on disposals in operating activities and the disposals within the net investment of investing activities; the change in cash is exact | `statements.cash_flows` | `envelope` | Give `disposals` (proceeds and carrying amount) in the movements of the year to present the disposals at the price realised and take their gain or loss out of operating activities | 0.1.0 |
| `FM-W026` | The revaluation reserves (A.III) are given in both years of a pair and rise while no revaluation is given: the default none reads the increase as an investment and an equity movement | `statements.cash_flows` | `input` | Give `revaluations` in the movements of the year, the revaluation credited to equity, to exclude it from investing activities and the equity movements as a non-cash transaction | 0.1.0 |
| `FM-W027` | Exchange gains and losses (C17-bis) of the later year of a pair, given or derived, are not zero: the effect of exchange rates on cash is not separated and stays within the flows | `statements.cash_flows` | `envelope` | Nothing to correct: read the flows as including the effect of exchange rates on cash, which two balance sheets do not separate | 0.1.0 |
<!-- generated:codes:end -->

## Where each warning points

The table gives the root of each pointer; the field it names is:

| Code | Pointer |
| --- | --- |
| `FM-W001` | input: the field |
| `FM-W002` | input: `/base_value` |
| `FM-W003` | input: `/stages/{i}`, the generated stage |
| `FM-W004` | input: the growth of the technique, `/terminal/{id}/growth` or `/terminal/tv.h_model/long_term_growth` |
| `FM-W005` | input: `/terminal` |
| `FM-W006` | input: `/terminal/given/value` |
| `FM-W007` | envelope: `/value/terminal_value_weight`; inside an analysis other than goal seek, `null` (the inner result is not returned) |
| `FM-W008` | input: the growth of the technique, as for `FM-W004` |
| `FM-W009` | input: `/terminal_discount_time` |
| `FM-W010` | input: `/terminal_discount_time` |
| `FM-W011` | envelope: `/value/equity_value`; inside an analysis other than goal seek, `null` |
| `FM-W012` | input: `/net_financial_position` |
| `FM-W013` | input: `/{closing,opening}/net_financial_position/other_items` |
| `FM-W014` | input: `/debt_schedule/reserve_balance` |
| `FM-W015` | input: `/treatments/write_downs_of_fixed_assets` or `/treatments/write_downs_of_receivables` |
| `FM-W016` | input: `/method` |
| `FM-W017` | input: the field |
| `FM-W018` | input: the field |
| `FM-W019` | input: the first flow of the date whose flows net to zero, `/cash_flows/k` |
| `FM-W020` | input: the EBIT of the period, `/periods/{k}/ebit` in `dcf.free_cash_flows`, `/stages/{i}/lines/{k}/ebit` in `dcf.fcfe`; one warning per period |
| `FM-W021` | input: `/stages/{i}/to_growth` of the `linear_decline` stage whose growth rises; one warning per stage |
| `FM-W022` | input: `/instalment` |
| `FM-W023` | input: the basis field of the declaration set, `/weight_basis` in `coc.wacc`, `/debt_to_equity_basis` in `coc.beta_relever` and `coc.beta_peers`, `/relever/debt_to_equity_basis` in `coc.cost_of_equity` |
| `FM-W024` | input: `/classification/interest_and_dividends`, filled in with its default |
| `FM-W025` | envelope: `/value/pairs/{p}`, the pair whose movements give no `disposals`; one warning per pair |
| `FM-W026` | input: `/years/{i}/statutory/balance_sheet/equity/revaluation_reserves` of the later year of the pair; one warning per pair |
| `FM-W027` | envelope: `/value/pairs/{p}`, the pair whose later year has C17-bis not zero; one warning per pair |

## Floats on every Python channel (FM-W017)

A Python `float` keeps about 17 significant digits and may carry binary artifacts: `0.1 + 0.2`
is `0.30000000000000004`. Every Python channel reports each float of the input as warning
`FM-W017` at its pointer: the SDK (`fairmark.run`, `fairmark.run_json` given a mapping, the
method helpers), function calling given a mapping (`fairmark.tools.dispatch`) and LangChain. The
MCP server never receives a float: it gives the engine the text of the arguments as the client
sent it, so a JSON number is read exactly, as on the CLI, and raises no `FM-W017` (ADR 0022). The
value is read from the shortest decimal text of the float, the literal the analyst typed
(`0.095` stays `0.095`), so the result and `meta.input_hash` are those of the same input written
as text; the warning says that the digits beyond those of a float could not be checked. An
`int`, a `Decimal` or a string raises nothing: pass `Decimal` or strings for amounts and rates,
above all for computed values. A NaN or an infinite float is not a number: it is refused with
`FM-E001` `type` at its pointer. An infinity is sent to the engine as a number beyond the
decimal range (10^400), so the report is the engine's own for such a number; a NaN is sent as
the text `"nan"`, refused as a value outside the number grammar.

## Italian thousands groups on amounts (FM-W018)

The standard number format reads the point as the decimal separator. A decimal string written
as one Italian thousands group, one to three digits not starting with zero, a point and
exactly three digits (`"12.500"`, `"-1.500"`, not `"0.500"`), is
valid, so it is read as written (12.5); when the field is an amount, the engine adds warning
`FM-W018` with the value an Italian reading would give (12500). `"12.500"` and `"12.5"`
are the same number, and the result shows it in one
[canonical text](../concepts/audit-trail.md#one-text-for-a-decimal), `12.5`, either way;
`meta.input_hash` differs, because the hash covers each decimal as read, with its scale. Rates, betas, multiples, factors
and counts never raise it: a beta of `"1.150"` or a growth factor of `"1.025"` is an ordinary
decimal. Amount fields are
the fields whose description states currency units; every input schema marks them with the
annotation `x-fairmark-unit: "amount"`, so a client can see in advance where the warning can
be raised. A string with a decimal comma or with several points (`"1.000,5"`,
`"1.000.000"`) is not a number of the standard format and is refused with `FM-E001` `type`.

To read numbers written in the Italian format, declare the run option `number_format` `it`:
see [number formats](number-formats.md).

## Warnings inside an analysis

An analysis (`analysis.*`) reports the warnings of the evaluation of `base_input` once, whatever
the number of cells, scenarios or bars, with their input pointers under `/base_input`, after
its own `FM-W016`. `analysis.goal_seek` reports the warnings of the solved evaluation instead,
with the pointers into its result under `/value/inner_value`; a warning at the variable it
solved for is located at the bracket field that gave the value (`/bracket` for a solution
inside the bracket, `/bracket/0` or `/bracket/1` at an end), never at `/base_input/<variable>`,
whose value goal seek does not use (SPEC-0008 R28). For example, a perpetual growth solved below
the inflation raises `FM-W004` at `/bracket`. The same rule locates the input pointers of the
`not_computed` entries and the checks of the solved evaluation. Each message of a warning of the
evaluated method starts with a clause that names the input it refers to,
`<method> on base_input: ` or `<method> on base_input with <p> = <v>: `, as for errors
([error codes](errors.md#errors-of-the-method-an-analysis-evaluates)). A cell or scenario that
fails keeps its compact `{code, message, pointer, pointers, reason}` error and adds no warning; a
tornado bar that fails ends the request with its error.

The warnings about the input as it was read (`FM-W001`, `FM-W018`, `FM-W017`) name the values of
`base_input` with their pointers, except the value that goal seek replaces with its variable:
that value is never used, so it carries no warning. The fix of the evaluated method that
`FM-W001` adds for a field of `base_input` starts with `<method> on base_input: `, since it names
the field in the terms of that method. The values an analysis gives for another
field (`rows` and `columns` values, override values, the `low` and `high` of tornado, the
`target` and the `bracket` of goal seek) take the unit of that field and are not classified as
amounts: they never raise `FM-W018`.

## How the catalogue is kept

The codes are declared once in the core (`crates/fairmark-core/src/diagnostics.rs`) and written
only through its warning API. A test fails when a code the engine declares is missing from this
page, when a code of this page is not declared or has no emission site, or when production code
writes a convention starting with `warning` outside the API.
