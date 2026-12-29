# DCF — unlevered free cash flow (`dcf.fcff`)

Values the operating business by discounting free cash flows to the firm (FCFF) at the weighted
average cost of capital (WACC) over one to three explicit stages, adds a terminal value, and
moves from the value of operations to enterprise value and equity value. Every choice that
changes the value is an input: the stages and how their flows are obtained, the terms of the
flows and of the rates, the timing, the terminal value and when it is discounted. A choice not
given takes a documented default, reported in the result.

Method version: 9. Version 9 computes the terminal value of the nested technique, the growth of a
`linear_decline` period, a flow grown from the one before it, the implied growth of the last given
period and the flow at t = 0 of an acquisition, each exactly and rounded once (issue #561; see the
[migration guide](../reference/migration.md#every-shown-value-exact-and-rounded-once)). Version 8
computes the IRR of an acquisition on the net present value of the totals rule, the one of
`tvm.irr` version 7: with `entry_price`, the IRR and the net present value at that rate can move in
their last digits; nothing else changes
([migration](../reference/migration.md#the-irr-of-the-totals-rule)). Version 7
computes the net financial position and the totals of the totals rule (the present value of the
explicit flows, the value of operations, the total of the non-operating assets, the enterprise
value, the totals of the claims, the equity value and the totals of a build-up) each as one exact
sum of the values shown, rounded once: it differs from version 6 only when the amounts of a total
together go beyond the 28 to 29 significant digits of the decimal type (see the [migration
guide](../reference/migration.md#the-totals-rule)). The totals and the formulas of a terminal
technique nested in the method follow the same rule since version 9 (issue #561). Version 6 fixes
the findings of the promotion review and audit: no discount rate is `FM-E027`; a terminal rate is
accepted only when the terminal value uses it; `terminal.technique` and `acquisition.solver` are
enumerations and `terminal.output` names its technique; every `null` field of `terminal` and an
undefined terminal value weight are listed in `diagnostics.not_computed`; bridge lists not given are
reported defaults; new warnings `FM-W021` and a widened `FM-W007` (see the [migration
guide](../reference/migration.md#dcf-methods-ready-for-promotion)). Version 5 computes every present
value and every reported discount factor from the exact compounding factor, rounded once: the
correctly rounded value at every horizon, also where the earlier division lost digits (long
horizons, negative rates, mid-period timing). Results can move in their last digits, towards the
exact value. With a rate per period the explain is a chain of cumulative growths. A discount factor
beyond the decimal range is `null` instead of an error, and a value beyond the range names the
inputs to change. Version 4 changes the contract, not the numbers: `null` is read as not given,
decimal strings follow the number grammar published in the input schema, the input schema publishes
the defaults and it marks the amount fields with `x-fairmark-unit`. See the [migration from
0.1.0-alpha.1](../reference/migration.md). Version 3 replaced the single list of flows of version 2
with stages and renamed the version 2 `enterprise_value` (present values only) to
`value_of_operations`; the version 2 examples give the same numbers in version 3. Since SPEC-0001
Decision 24 (issue #197), only the flows and the WACC are required: an additive change, every
earlier input gives the same result.

## Minimal input

A list of FCFF and one WACC are enough, for example flows read from a business plan or a
document:

```python
import fairmark as fm

r = fm.dcf.fcff(flows=[120, 135, 150, 160, 170], wacc="0.09")
print(r.value_of_operations)  # 563.38243366056148746628356553
print([d["pointer"] for d in r.meta["defaults_applied"]])
```

The same input in JSON, for the CLI, MCP or function calling:

```json
{"stages": [{"flows": ["120", "135", "150", "160", "170"]}], "wacc": "0.09"}
```

The engine fills in each field that is not given with its documented default, once, before the
calculation:

| Field | Default | Why |
| --- | --- | --- |
| `stages[].projection` | `given`, for a stage with `flows` or `lines` | a stage with flows is a stage of given flows |
| `stages[].periods` | the number of `flows` or `lines` of a `given` stage | the flows state the periods; when both are given they must match (`FM-E025`) |
| `cash_flow_terms`, `discount_rate_terms` | `nominal` | plans and discount rates are commonly stated at current prices |
| `timing` | `end_of_period` | each flow at the end of its period, as in [`tvm.npv`](tvm-npv.md) |
| `terminal` | `none`: no terminal value | the value covers the given flows only; give a terminal value to add one |
| `net_financial_position` | zero, with a warning | the valuation is always computed; give the net financial position to value the equity |
| `non_operating_assets`, `debt_like_items`, `non_controlling_interests` | `[]`, none | a list not given has no item; give the items to add or subtract them |
| `net_financial_position.other_items` | `[]`, none | a position given as gross debt and cash has no other item; give the items to add them |
| `stages[].lines[].other_adjustments` | `[]`, no adjustment | a line without adjustments adds none; give them to add them |

Each default applied is listed in `meta.defaults_applied` (the field's JSON pointer, the value
filled in and the reason), in input order (within a stage, `periods` before `projection`), and
stated first in `explain.conventions`, starting with "default:". The defaults `[]` of the lists
raise no warning: an empty list adds and subtracts nothing, so the result is the value of the
inputs given (SPEC-0001 Decision 31); the net financial position not given keeps its warning.
A field given explicitly always prevails and is not listed. A default is asked for by leaving
the field out or by giving it as `null`, which is the same as absent (ADR 0014 G3). With no
terminal value the
valuation covers the given flows only, a holding period equal to their number: the terminal
value, its present value and the terminal value weight are zero, and a warning says that no
terminal value is included. Include an exit value in the last flow, give one as an amount
(`given`), or compute one with a technique. With these defaults the value of operations is the
net present value of the flows at the WACC, the same as `tvm.npv` with a first flow of zero at
t = 0.

Without a net financial position the engine subtracts zero, lists the default in
`meta.defaults_applied` (`/net_financial_position`, `"0"`, "net financial position not given")
and reports warning `FM-W012` in `diagnostics.warnings`: the equity value then equals the enterprise value,
less the debt-like items and non-controlling interests when some are given. The output field
`bridge.net_financial_position` stays `null`, because nothing was given. A net financial
position given with every amount zero is a true zero: it is not listed as a default and carries
no warning.

`meta.input_hash` is computed on the input with its defaults filled in, so the minimal input
and the same input with every default written out have the same hash and the same value. The
default of the net financial position is reported but not written into the input, so a net
financial position given as zero, which carries no warning, has a different hash. When
the terms take their default and only one of them is given as `real`, the input is refused with
`FM-E024`, whose message says which field was defaulted.

## Formula

$$
V_{op} = \sum_{k=1}^{N} FCFF_k \, DF_k + TV_N \, DF_{TV}
\qquad
DF_k = \prod_{i=1}^{k} (1 + r_i)^{-1}
$$

$$
EV = V_{op} + \sum \text{non-operating assets}
$$

$$
Equity = EV - \text{net financial position} - \sum \text{debt-like items} - \sum
\text{non-controlling interests}
$$

The explicit horizon N is the sum of the periods of the stages; one period is one year. The
flows of each stage are:

| Projection | Flow of period k of the stage (m periods) |
| --- | --- |
| `given` | as given in `flows`, one per period, or built up from the line items in `lines` as in [`dcf.free_cash_flows`](dcf-free-cash-flows.md) |
| `constant_growth` | $CF_k = CF_{k-1} (1 + g)$ |
| `linear_decline` | $CF_k = CF_{k-1} (1 + g_k)$, with $g_k = g_{from} + (g_{to} - g_{from}) \, k / m$ |

A generated stage starts from the last flow of the previous stage, or from the base flow
$CF_0$ when it is the first stage. In a linear decline, $g_{from}$ is the growth before the
stage and $g_{to}$ is reached in the last period: "from 10% to 3% over 5 years" gives 8.6%,
7.2%, 5.8%, 4.4% and 3.0%.

A `given` stage can take its flows as line items instead of amounts: `lines` holds one object
per period with `ebit`, `depreciation_and_amortisation`, `capital_expenditure`,
`change_in_net_working_capital`, optional `other_adjustments` (default `[]`, listed in
`meta.defaults_applied`) and, in the amounts form, `operating_taxes`. The FCFF of each period is built up as in
[`dcf.free_cash_flows`](dcf-free-cash-flows.md), with the taxes on EBIT from
`notional_tax_rate` and `negative_ebit`, or from `operating_taxes` in every line. Interest
expense and net borrowing are refused: FCFF is before financing; the equity DCF
[`dcf.fcfe`](dcf-fcfe.md) takes them and discounts the FCFE at the cost of equity. Every step
of the build-up is in the explain, prefixed "Build-up:", and its conventions name the version
of the build-up (`dcf.free_cash_flows v5`). Under `zero`, the build-up limits the interest tax
shield to the taxable income available (since its version 2); the FCFF excludes the interest, so
the flows and values of `dcf.fcff` do not change. The WACC carries the tax benefit of debt
instead: a cost of debt Kd × (1 − t) assumes the full shield every year. In years with a negative
or low EBIT under `zero` the effective tax rate on interest is lower, so give `wacc_per_period`
with a WACC that reflects it in those years, or state why the full shield is assumed; Fairmark
does not adjust the rate. `dcf.fcff` refuses the interest expense, so it cannot see those years
and raises no warning: [`dcf.free_cash_flows`](dcf-free-cash-flows.md) with the financing lines
reports each of them with warning `FM-W020`.

**Limits of the shield.** The interest tax shield does not model the Italian limit of article 96
TUIR (net interest expense deductible up to 30 percent of the gross operating result, ROL, with
carry-forwards) nor tax loss carry-forwards: supply interest expense, taxes and rates consistent
with them.

Under mid-period timing the flow of period k is discounted half a period earlier,
$DF_k = DF_{k-1} (1 + r_k)^{-0.5}$. The terminal value $TV_N$ is computed by the terminal
technique chosen (see "Terminal techniques" below), for example
$TV_N = CF_{N+1} / (r_{TV} - g)$ with [`tv.gordon`](tv-gordon.md), and discounted at the
horizon, $DF_{TV} = DF_N$, or, under mid-period timing when chosen, half a period earlier,
$DF_{TV} = DF_N (1 + r_{TV})^{0.5}$; the half-period shift uses the terminal rate $r_{TV}$,
which with one discount rate is the rate of every period.

Present values are computed by dividing each amount by its compounding factor
$\prod_{i \le k} (1 + r_i)$ (under mid-period timing, $\prod_{i < k} (1 + r_i) \,
(1 + r_k)^{0.5}$), held exactly and rounded once, which is the same quantity as multiplying by
$DF_k$ without the rounding of $DF_k$; each discount factor is the present value of 1 with the
same factor, computed by the same function as [`tvm.present_value`](tvm-present-value.md). The
terminal value discounted at N − 0.5 is divided by the factor at N divided by
$\sqrt{1 + r_{TV}}$, also rounded once. With one rate the explain shows each division,
`120 / (1 + 0.1)^2`; with a rate per period it is a chain of cumulative growths,
`G_2 = G_1 × (1 + 0.11)` and `135 / G_2`
([the explain of a curve](../concepts/audit-trail.md#the-explain-of-a-curve)).

## Terminal techniques

The `terminal` object names exactly one terminal option: a technique by its method id, a
terminal value given by the analyst, or none. Two options or more are one error, `FM-E001`
with reason `length` at `/terminal`, whose message lists the options given in alphabetical
order, whatever they hold; nothing within `terminal` is reported (ADR 0014 G5, maintainer
decision of 2026-11-17).

| Option | Written | Terminal value at N |
| --- | --- | --- |
| A technique | `{"tv.gordon": {...}}` and the others below | computed by the technique |
| Given by the analyst | `{"given": {"value": "2000"}}` | the amount as given: the value of operations at N, on the enterprise basis, in the terms of the cash flows; any sign, a negative amount (for example a decommissioning cost) is reported as a warning (`FM-W006`), with a second warning that the terminal value weight is then not meaningful (`FM-W007`) |
| None | `{"none": {}}`, the default | zero; the value covers the explicit flows only, with a warning; nothing is discounted, so the discounting time and factor are `null` |

A given terminal value is discounted like the value of a technique: with the factor $DF_N$, or
under mid-period timing at N − 0.5 with the half-period shift at the terminal rate when
`terminal_discount_time` is `mid_period`. The terminal rate is therefore needed only by a
technique that computes with it, or by that shift: `tv.liquidation` and `tv.exit_multiple`
without `next_flow` take no rate, like a given value. When no terminal rate is used,
`terminal_wacc` and `terminal_inflation` are refused, and `terminal.rate` and the terminal
rates of `terms` (`terminal_rate_given`, `terminal_rate_used`, `terminal_inflation`) are `null`.
`terminal.rate` is listed in `diagnostics.not_computed` with its reason, and so are the other
fields of `terminal` that do not apply (the version and the output of a given value;
with `none`, also the discounting time and factor). With no terminal value, `terminal_discount_time` is
refused too, since nothing is discounted. A given terminal value discounted at N − 0.5 carries
the same warning as an exit multiple: it is the analyst's terminal value at the horizon N,
brought forward half a period.

Each technique is computed
by its own method, on the same terms, at the terminal rate $r_{TV}$ (`wacc`, or
`terminal_wacc` with rates per period), and the result reports the method id, its version and
its own output in `terminal`. Amounts are in the terms of the cash flows.

| Technique | Terms inside the DCF | Terminal value at N |
| --- | --- | --- |
| [`tv.gordon`](tv-gordon.md) | `growth`, `first_flow`, `normalised_next_flow`, `growth_cap` | $CF_{N+1} / (r_{TV} - g)$, with $CF_{N+1} = CF_N (1 + g)$ or a normalised flow |
| [`tv.h_model`](tv-h-model.md) | `short_term_growth`, `long_term_growth`, `half_life`, `first_flow`, `normalised_base_flow`, `growth_cap` | $CF_N [(1 + g_l) + H (g_s - g_l)] / (r_{TV} - g_l)$ on the last explicit flow or a normalised base flow at N |
| [`tv.value_driver`](tv-value-driver.md) | `nopat_next`, `growth`, `ronic`, `growth_cap` | $NOPAT_{N+1} (1 - g / RONIC) / (r_{TV} - g)$ |
| [`tv.exit_multiple`](tv-exit-multiple.md) | `multiple`, `metric` (`ebitda`, `ebit`, `revenue`), `metric_value`, `next_flow`, `growth_cap` | multiple × metric at N; with `next_flow`, the implied growth $r_{TV} - CF_{N+1} / TV_N$ |
| [`tv.limited_horizon`](tv-limited-horizon.md) | `flow`, `periods`, `growth`, `residual_value`, `growth_cap` | the flows of periods N + 1 to N + n and the residual value at N + n, discounted to N at $r_{TV}$ |
| [`tv.normalised_income`](tv-normalised-income.md) | `income`, `basis` (`enterprise`), `growth`, `growth_cap` | $R / (r_{TV} - g)$: the capitalisation rate is the terminal rate |
| [`tv.liquidation`](tv-liquidation.md) | `assets`, `liabilities`, `liquidation_costs`, `tax_on_gains`, `basis` (`enterprise`) | realisable values − liabilities − liquidation costs − tax on gains |

The technique must be on the enterprise basis of `dcf.fcff`: an exit multiple on earnings
(P/E) or book value (P/BV), or a normalised income or a liquidation declared on the equity
basis, is refused with `FM-E019`. `tv.gordon` and `tv.h_model` grow the last explicit flow, so the first terminal flow
is a required choice: for `tv.gordon`, `last_flow_grown` or a normalised flow at N + 1
(`normalised_next_flow`); for `tv.h_model`, `last_flow_grown` or a normalised base flow at N
(`normalised_base_flow`) that replaces the last explicit flow in the standard formula. Inside the DCF the
`growth` and `residual_value` of `tv.limited_horizon` and the `growth` of
`tv.normalised_income` are required (give 0 for none). `tv.normalised_income` is capitalised at
the terminal rate, as every technique that takes a rate: a separate `capitalisation_rate` is
not accepted inside the DCF.

## Nominal and real terms

`cash_flow_terms` states whether every amount and growth rate of the input is nominal (at
current prices, expected inflation included) or real (at constant prices); `discount_rate_terms`
states the same for the discount rates. Both are required. When they are equal, the rates are
used as given. When they differ:

- without expected inflation the input is refused with `FM-E024`: discounting real flows at a
  nominal rate, or nominal flows at a real rate, misstates the value;
- with expected inflation every discount rate, the terminal rate included, is converted to the
  terms of the cash flows by the exact Fisher relation, computed by
  [`rates.real_nominal`](rates-real-nominal.md):

$$
(1 + r_{nominal}) = (1 + r_{real}) \, (1 + i)
\qquad
r_{real} = \frac{1 + r_{nominal}}{1 + i} - 1
\qquad
r_{nominal} = (1 + r_{real}) (1 + i) - 1
$$

The cash flows and the growth rates are never converted: only the rates move to the terms of
the flows. Expected inflation is one rate for every period and the terminal phase
(`inflation`), or one rate per period of the explicit horizon (`inflation_per_period`) with
the inflation of the terminal phase (`terminal_inflation`); the rate of period k is converted
with the inflation of period k, the terminal rate with the inflation of the terminal phase.
Each period reports the rate given (`discount_rate`), the inflation and the rate used
(`rate_used`), and the explain shows every conversion with its numbers.

Whenever inflation is given, also with equal terms (where it converts nothing), the perpetual
growth of the terminal technique (`growth`, or `long_term_growth` for `tv.h_model`) is restated
in the other terms with the inflation of the terminal phase, in `terms`; with nominal flows, a
perpetual growth below that inflation is reported as a warning, because the flows then decline
in real terms after the horizon. An exit multiple, a limited horizon and a liquidation state no
perpetual growth, and the conventions say that none is restated.

A real plan discounted at a nominal WACC of 10% with expected inflation of 2%:

```python
import fairmark as fm

r = fm.dcf.fcff(
    [fm.dcf.given([100, 104, 108, 112])],
    cash_flow_terms="real",
    discount_rate_terms="nominal",
    wacc="0.10",
    inflation="0.02",
    timing="end_of_period",
    terminal=fm.dcf.gordon("0.01", first_flow="last_flow_grown"),
)
print(r.periods[0]["rate_used"])  # (1 + 0.1) / (1 + 0.02) − 1 = 0.07843137...
print(r.terminal["rate"])  # the same real rate for the terminal value
print(r.value["terms"]["perpetual_growth_other_terms"])  # 1.01 × 1.02 − 1 = 0.0302 nominal
print(r.value_of_operations)  # 1573.18265943050768644554905...
```

The same value follows from the real rate given directly with `discount_rate_terms="real"`.
Real flows are expressed at the prices of the valuation date (t = 0). Under end-of-period
timing the value also equals the flows restated in nominal terms, each real flow times the
cumulated inflation index $\prod_{i \le k} (1 + i_i)$, discounted at the nominal rate with the
nominal growth; under mid-period timing the equivalence holds with the index taken at
t = k − 0.5, $\prod_{i < k} (1 + i_i) \, (1 + i_k)^{0.5}$. When the terminal rate was converted,
the rate convention of the terminal technique says "converted" instead of "given".

Points of practice that the engine does not check:

- A real WACC must be the nominal after-tax WACC deflated by the Fisher relation: the interest
  tax shield is earned on nominal interest, so compute the WACC in nominal terms and let the
  engine convert it (or deflate it yourself), rather than applying the tax rate to a real cost
  of debt.
- With real build-up lines, taxes computed on real EBIT understate the tax actually paid,
  because tax depreciation is on historical cost and is not indexed to inflation; when
  inflation matters, prefer a plan in nominal terms (as Damodaran recommends). This is a
  documentation note: no warning is reported.
- A constant growth perpetuity (`tv.gordon`) gives the same value in real and in nominal
  terms. The H-model approximates a declining growth and the value driver subtracts a
  reinvestment g / RONIC, so a real and a nominal valuation of the same business differ
  slightly with `tv.h_model` and `tv.value_driver`: this is a property of the techniques, not
  of the conversion. Their terms, RONIC included, are in the terms of the cash flows
  (Decision 5).

## From value of operations to enterprise value and equity value

The value of operations is the value of the core operations: the present value of the
explicit FCFF and of the terminal value. Non-operating assets (for example excess cash
invested outside the operations, land held for sale, investments in non-consolidated
companies) are added to reach enterprise value. The claims on the company other than equity
are subtracted to reach equity value:

| Line | Input | Sign |
| --- | --- | --- |
| Non-operating assets | `non_operating_assets`: `{"label", "value"}`, values zero or more | added |
| Net financial position | `net_financial_position`: gross debt − cash + signed other items, as in SPEC-0007, one exact sum rounded once | subtracted; positive for net debt |
| Debt-like items | `debt_like_items`: `{"label", "value", "measurement_basis", "basis_note"}`, values zero or more; for example unfunded pension obligations or provisions | subtracted |
| Non-controlling interests | `non_controlling_interests`: `{"label", "value", "measurement_basis", "basis_note"}`, values zero or more; the share of consolidated subsidiaries that belongs to other shareholders | subtracted |

Every amount is measured at the valuation date and taken as given: Fairmark does not choose
which items are included or how they are measured. How each debt-like item and each
non-controlling interest is measured is a choice of the analyst, stated in the required
`measurement_basis`:

| `measurement_basis` | Meaning |
| --- | --- |
| `book_value` | Book value per the accounts at the valuation date |
| `market_value` | Quoted market price at the valuation date |
| `fair_value` | Fair value as defined by IFRS 13 |
| `present_value` | Present value of the obligation, for example unfunded pensions or provisions |
| `other` | Another basis, described in `basis_note` (required) |

The optional `basis_note` qualifies the basis, for example "net of tax" or "49% of the book
value of equity of the subsidiary"; with `other` it is required. The basis and the note are
reported next to the amount in `explain` and are never used in the calculation. An item
given among the `other_items` of the net financial position (for example lease liabilities) must
not be repeated in `debt_like_items`: the engine does not check for double counting. A list
that is not given takes the documented default `[]`, none, listed in `meta.defaults_applied`
and reported as "none given"; a list given as `[]` is not a default. A net financial position
that is not given is taken as zero, a documented default reported in `meta.defaults_applied`
with a warning (see [Minimal input](#minimal-input)). Each line is an `explain` step with its
label, each list with a line has a total step ("Non-operating assets, total", "Debt-like
items, total", "Non-controlling interests, total"), and the equity value step shows every term
subtracted.

```python
import fairmark as fm

r = fm.dcf.fcff(
    [fm.dcf.given([250, 270, 285, 300])],
    cash_flow_terms="nominal",
    discount_rate_terms="nominal",
    wacc="0.09",
    timing="end_of_period",
    terminal=fm.dcf.gordon("0.02", first_flow="last_flow_grown"),
    net_financial_position={"gross_debt": 900, "cash": 150},
    non_operating_assets=[{"label": "Land held for sale", "value": 80}],
    debt_like_items=[
        fm.dcf.bridge_claim(
            "Unfunded pension obligation",
            95,
            measurement_basis="present_value",
            basis_note="net of plan assets, after tax",
        )
    ],
    non_controlling_interests=[
        fm.dcf.bridge_claim("30% of Subsidiary A", 210, measurement_basis="fair_value")
    ],
)
print(r.bridge["debt_like_items_total"], r.bridge["non_controlling_interests_total"])  # 95 210
assert r.enterprise_value - r.equity_value == 750 + 95 + 210
```

## Entry price and the return of an acquisition

With `entry_price`, the price of the acquisition at the valuation date (greater than 0), the
result adds `acquisition`, beside the value and never in place of it: the value compared, the
NPV of the acquisition (the value compared minus the price) and its IRR. `entry_price_basis` states what the price buys: `enterprise` (compared with `enterprise_value`) or `equity` (compared with `equity_value`). It has no default: a price given without its basis computes every other output and returns the NPV and the IRR of the acquisition as `null`, with an entry of `diagnostics.not_computed` of reason code `choice_required` that lists both values.
Without `entry_price`, `acquisition` is `null` and nothing else changes: every other output is
identical, digit for digit, to the result of the same input without the price.

The IRR is a rate per period in the terms of the cash flows (real or nominal, as
`cash_flow_terms`): the rate at which the flows of the DCF as computed, the price included, have
a value of zero:

- at $t = 0$, the price paid plus the bridge lines, as stated at the valuation date: the value
  compared less the value of the discounted flows;
- each flow of the explicit periods at its discounting time ($k$, or $k - 0.5$ under mid-period
  timing);
- the terminal value at its discounting time ($N$, or $N - 0.5$), as a fixed inflow: the value
  the DCF computed at its own rate, never recomputed at a trial rate. When it shares its time
  with the last explicit flow (end of period, or mid period with the terminal value at
  $N - 0.5$), the two form one flow, their exact sum rounded once, which a convention line
  states.

The function the solver sets to zero is the NPV of these flows under the totals rule: each
present value rounded once and their exact sum rounded once, the NPV of
[`tvm.npv`](tvm-npv.md) at end of period; a convention line states it.

The other reading of the return, the discount rate at which the DCF value with its terminal
value recomputed equals the price, is [`analysis.goal_seek`](analysis-goal-seek.md) on the
discount rate given (`/wacc`, or `/wacc_per_period`, whose periods it then varies one by one);
the conventions name that field, and, when `cash_flow_terms` and `discount_rate_terms`
differ, that it gives a rate in the terms of `discount_rate_terms`. The solver is that of [`tvm.irr`](tvm-irr.md) (fixed grid,
Newton's method, bisection, tolerance $10^{-18}$, 200 iterations, uniqueness rule); at end of
period the IRR equals that of `tvm.irr` on the same flows, digit for digit; its starting point,
0.1, is fixed. Under mid-period
timing every factor uses the trial rate, the half periods included. When the IRR cannot be
isolated (flows of one sign, several rates, a repeated root, no convergence) it is `null` with
an entry of reason code `not_defined` naming the condition, the solver fields are `null` too,
and the value and the NPV are still returned. The price never makes the DCF fail: an NPV or a
flow of the IRR beyond the decimal range is `null`, listed with the reason code `out_of_range`
and `/entry_price` (with the bridge lines that set its size) among the inputs to change.

```python
from decimal import Decimal

import fairmark as fm

r = fm.dcf.fcff(
    [fm.dcf.given([100, 110, 120])],
    wacc="0.10",
    terminal=fm.dcf.gordon("0.02", first_flow="last_flow_grown"),
    net_financial_position={"gross_debt": 500, "cash": 120},
    non_operating_assets=[{"label": "Land held for sale", "value": 100}],
    entry_price=1400,
    entry_price_basis="enterprise",
)
a = r.value["acquisition"]
assert Decimal(a["npv"]) == r.enterprise_value - 1400
print(a["irr"])  # about 0.1356, the return of paying 1400 for the flows of the DCF
```


## Example

A plan with three given years, then four years in which growth declines in linear increments
from 12% to 3%, then stable growth of 3%:

```python
from decimal import Decimal

import fairmark as fm

r = fm.dcf.fcff(
    [
        fm.dcf.given([100, 112, 125]),
        fm.dcf.linear_decline(4, from_growth="0.12", to_growth="0.03"),
    ],
    cash_flow_terms="nominal",
    discount_rate_terms="nominal",
    wacc="0.095",
    timing="end_of_period",
    terminal=fm.dcf.gordon("0.03", first_flow="last_flow_grown"),
    net_financial_position={"gross_debt": 500, "cash": 120},
    non_operating_assets=[{"label": "Land held for sale", "value": 60}],
)
print([row["growth"] for row in r.periods][3:])  # 0.0975, 0.075, 0.0525, 0.03
print(r.value_of_operations)    # 1985.96014516242602644247722...
print(r.enterprise_value)       # value of operations + 60
print(r.equity_value)           # enterprise value − (500 − 120)
print(r.terminal_value_weight)  # share of the value of operations from the terminal value
# Each value is rounded once to 28 significant digits: the difference equals the sum of the
# non-operating assets up to the last digit of the enterprise value (here exactly 60).
step = Decimal(1).scaleb(r.enterprise_value.adjusted() - 27)
assert abs(r.enterprise_value - r.value_of_operations - 60) <= step
```

With rates per period, give `wacc_per_period` (one rate per period of the explicit horizon)
and `terminal_wacc` instead of `wacc`. With mid-period timing, state when the terminal value
is discounted:

```python
r = fm.dcf.fcff(
    [fm.dcf.constant_growth(3, "0.10"), fm.dcf.linear_decline(3, "0.10", "0.025")],
    base_flow=80,
    cash_flow_terms="real",
    discount_rate_terms="real",
    wacc_per_period=["0.11", "0.11", "0.105", "0.10", "0.095", "0.09"],
    terminal_wacc="0.09",
    timing="mid_period",
    terminal_discount_time="horizon",
    terminal=fm.dcf.gordon("0.025", first_flow="last_flow_grown"),
)
print(r.terminal["discount_time"])  # 6
```

With an exit multiple, the terminal value is a price at the horizon; giving the flow at N + 1
also reports the perpetual growth that the multiple implies:

```python
r = fm.dcf.fcff(
    [fm.dcf.given([150, 165, 180, 190])],
    cash_flow_terms="nominal",
    discount_rate_terms="nominal",
    wacc="0.10",
    timing="end_of_period",
    terminal=fm.dcf.exit_multiple("7.5", "ebitda", 410, next_flow=260),
)
print(r.terminal["technique"], r.terminal["terminal_value"])  # tv.exit_multiple 3075
print(r.terminal["output"]["implied_growth"])  # 0.1 − 260 / 3075 = 0.01544...
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `stages` | One to three stages, in order: `{"periods", "projection", ...}` with `flows` or `lines` (`given`), `growth` (`constant_growth`) or `from_growth` and `to_growth` (`linear_decline`); a stage of given flows can be just `{"flows": [...]}` | required |
| `stages[].projection` | `given`, `constant_growth` or `linear_decline` | `given` for a stage with `flows` or `lines`; required otherwise |
| `stages[].periods` | Number of periods of the stage, at least 1 | the number of `flows` or `lines` of a `given` stage; required for a generated stage |
| `base_flow` | FCFF of the base period $CF_0$, when the first stage is generated | required for a generated first stage; refused otherwise |
| `notional_tax_rate` | Tax rate on EBIT for the stages with `lines`, decimal fraction from 0 to below 1; give this or `operating_taxes` in every line | none; refused without `lines` |
| `negative_ebit` | `credit` or `zero`, for the stages with `lines` and `notional_tax_rate` | required with `notional_tax_rate`; refused otherwise |
| `cash_flow_terms` | `nominal` or `real`: terms of every amount and growth rate | `nominal`, reported |
| `discount_rate_terms` | `nominal` or `real`: terms of the discount rates; when different from `cash_flow_terms`, expected inflation is required and the rates are converted to the terms of the cash flows | `nominal`, reported |
| `inflation` | Expected inflation for every period and for the terminal phase, decimal fraction, greater than −1 | none; give this or `inflation_per_period` |
| `inflation_per_period` | Expected inflation per period of the explicit horizon, decimal fractions | none; requires `terminal_inflation` |
| `terminal_inflation` | Expected inflation of the terminal phase | required with `inflation_per_period` when the terminal value uses a terminal rate; refused otherwise |
| `wacc` | One WACC for every period and for the terminal value, decimal fraction | give this or `wacc_per_period` |
| `wacc_per_period` | One WACC per period of the explicit horizon, decimal fractions | give this or `wacc` |
| `terminal_wacc` | WACC of the terminal phase | required with `wacc_per_period` when the terminal value uses a terminal rate (a technique, or a given value at N − 0.5); refused with `wacc` and when no terminal rate is used |
| `timing` | `end_of_period` or `mid_period` | `end_of_period`, reported |
| `terminal_discount_time` | `horizon` (t = N) or `mid_period` (t = N − 0.5) | required with `mid_period` timing and a terminal value; refused with `end_of_period` and with no terminal value |
| `terminal` | One technique written with its method id, for example `{"tv.gordon": {"growth", "first_flow", "normalised_next_flow", "growth_cap"}}`, a given amount `{"given": {"value"}}`, or `{"none": {}}`; see "Terminal techniques" | `none`, reported with a warning |
| `net_financial_position` | `{"gross_debt", "cash", "other_items"}` as in [`ratios.debt_service`](ratios-debt-service.md), positive for net debt | zero subtracted, reported with a warning; `other_items` not given: `[]`, listed in `meta.defaults_applied` |
| `non_operating_assets` | List of `{"label", "value"}`, values zero or more | `[]`, listed in `meta.defaults_applied` |
| `debt_like_items` | List of `{"label", "value", "measurement_basis", "basis_note"}`, values zero or more, subtracted from enterprise value; `measurement_basis` required, `basis_note` required with `other` | `[]`, listed in `meta.defaults_applied` |
| `non_controlling_interests` | List of `{"label", "value", "measurement_basis", "basis_note"}`, values zero or more, subtracted from enterprise value; `measurement_basis` required, `basis_note` required with `other` | `[]`, listed in `meta.defaults_applied` |
| `entry_price` | Price of the acquisition at the valuation date, in currency units, greater than 0 | none: no `acquisition` |
| `entry_price_basis` | `enterprise` or `equity`: what the price buys; requires `entry_price` | none: the NPV and the IRR of the acquisition wait for it |

## Outputs

| Field | Meaning |
| --- | --- |
| `value_of_operations` | Present value of the explicit FCFF plus present value of the terminal value |
| `enterprise_value` | Value of operations plus the non-operating assets |
| `equity_value` | Enterprise value minus the net financial position, the debt-like items and the non-controlling interests |
| `pv_explicit_period` | Present value of the explicit FCFF |
| `terminal_value_weight` | Present value of the terminal value divided by the value of operations; `null` when the value of operations is zero, listed in `diagnostics.not_computed` (`not_defined`) |
| `periods` | Per period: stage, projection, growth applied, flow, discount rate given, rate used (in the terms of the cash flows), inflation used to convert it (`null` without conversion), discount factor (`null` when it exceeds the decimal range, see Errors), present value |
| `terms` | Terms of the flows and of the rates, the conversion (`none`, `to_real`, `to_nominal`), terminal rate given and used, inflation of the terminal phase, perpetual growth in the terms of the flows and in the other terms |
| `terminal` | Technique (an enumeration: the method id, or `given` or `none` for the other options; with `none` the discounting time and factor are `null`) and its method version, terminal rate, value at N, discounting time, factor, present value, the technique's own output with its discriminant `technique` (for example the implied growth of an exit multiple); the version, the rate and the output are `null` when they do not apply, each listed in `diagnostics.not_computed` (`not_applicable`); the warnings, `not_computed` entries and checks of the technique's own method are carried into the result |
| `bridge` | Every line from value of operations to equity value, with labels and measurement bases, and the total of each list |
| `acquisition` | With `entry_price`: the price, its basis, the value compared, the NPV and the IRR of the acquisition and the solver fields (`uniqueness_verified`, `npv_at_irr`, `solver`, one of `newton`, `bisection` or `grid_exact_root`, the values of `solver` in `tvm.irr` and `tvm.xirr`, `iterations`, `tolerance`); `null` without a price; a field not computed is `null` and listed in `diagnostics.not_computed` |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Basis | enterprise: FCFF discounted at the WACC | fixed by the method |
| Stage projection | `given`, `constant_growth`, `linear_decline` | `given` for a stage with `flows` or `lines`; required otherwise |
| Periods of a stage | an integer of at least 1 | the number of flows or lines of a `given` stage; required for a generated stage |
| Flows of a `given` stage | amounts (`flows`) or line items (`lines`), with the tax conventions of `dcf.free_cash_flows` | one of the two required |
| Linear decline step | $g_k = g_{from} + (g_{to} - g_{from}) \, k / m$, $g_{to}$ reached in the last period | fixed |
| Discount rate | one rate (also used for the terminal value), or one per period with a terminal rate | required |
| Terms of flows and rates | `nominal`, `real` | `nominal`, each |
| Different terms | refused without expected inflation; with it, every discount rate converted to the terms of the cash flows by the exact Fisher relation; flows and growth rates never converted | fixed |
| Expected inflation | one rate, or one per period with a terminal inflation | none |
| Timing | `end_of_period`, `mid_period` | `end_of_period` |
| Terminal discounting time | `horizon`, `mid_period` (with mid-period timing only; the half period at the terminal rate) | required with a terminal value under mid-period timing |
| Terminal option | `tv.gordon`, `tv.h_model`, `tv.value_driver`, `tv.exit_multiple`, `tv.limited_horizon`, `tv.normalised_income`, `tv.liquidation`, at the terminal rate, on the enterprise basis; `given`, an amount at N on the enterprise basis; `none` | `none` |
| First terminal flow (`tv.gordon`, `tv.h_model`) | last flow grown; or a normalised flow at N + 1 (`tv.gordon`), a normalised base flow at N (`tv.h_model`) | required |
| Bridge items | measured at the valuation date as given; a list not given is none | `[]`, listed in `meta.defaults_applied` |
| Net financial position | as given, positive for net debt | zero, listed in `meta.defaults_applied`, with a warning |
| Bridge signs | non-operating assets added; net financial position (positive for net debt), debt-like items and non-controlling interests subtracted | fixed |
| Measurement basis of debt-like items and non-controlling interests | `book_value`, `market_value`, `fair_value`, `present_value`, `other` (with `basis_note`); stated by the analyst, reported, not used in the calculation | required per item |
| Entry price | compared with the enterprise value or the equity value, as `entry_price_basis` states | none: a choice |
| IRR of the acquisition | the price and the bridge lines at $t = 0$, each flow at its discounting time, the terminal value a fixed inflow (added to the last explicit flow when they share its time: their exact sum rounded once, one flow); the function set to zero is the NPV of the totals rule, each present value rounded once and their exact sum rounded once; the other reading is `analysis.goal_seek` | fixed |
| Closed formulas and totals | each computed exactly from the values its step writes and rounded once, half to even (issue #561) | fixed |

Warnings are reported in `diagnostics.warnings`, each with its code and pointer and echoed in
`explain.conventions` ([warning reference](../reference/warnings.md)), and never refuse the
input: a growth applied to a negative flow (`FM-W003`); a `linear_decline` stage whose growth
rises (`to_growth` above `from_growth`, `FM-W021`), computed as given; a growth of a generated
last stage that differs from the perpetual growth of the terminal value (`growth`, or
`long_term_growth` for `tv.h_model`; `FM-W008`). For given flows `FM-W008` is not raised: the
explain reports the implied growth of the last given period, $F_N / F_{N-1} - 1$, as the step
"Implied growth of the last given period", or a convention that says why it is not defined (a
previous flow of zero or below, a single period); the growth implied by an exit multiple is
reported, not compared. Under mid-period timing, a perpetual-growth
terminal value (`tv.gordon`, `tv.h_model`, `tv.value_driver`, `tv.normalised_income`)
discounted at the horizon N, where practice commonly discounts it at N − 0.5; under mid-period
timing, an exit multiple, a liquidation, a limited horizon or a given terminal value
discounted at N − 0.5, although it is or includes an amount stated at a date (for the limited
horizon, its residual value; for `given`, the analyst's terminal value at the horizon N); with
nominal flows and expected inflation, a perpetual growth below the inflation of the terminal
phase (a real decline); no net financial position given, so that the equity value equals
the enterprise value (less the debt-like items and non-controlling interests given); a negative
equity value, which is reported as computed and never floored at zero; no terminal value (`none`), the value covering the explicit flows only; a
negative terminal value given by the analyst, discounted as given (`FM-W006`); a negative
terminal value of any option, or a terminal value weight outside 0 to 1 (the present value of
the explicit flows is then negative), whose weight is not meaningful as a share of the value
(`FM-W007`). A high `terminal_value_weight` signals that the valuation depends mostly on
long-term assumptions.

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | A field is missing (or given as `null` when it is required), unknown or not used by the chosen option; both `inflation` and `inflation_per_period`, `inflation_per_period` without `terminal_inflation`, `terminal_inflation` without `inflation_per_period`, `terminal_inflation` with `inflation`; no stage or more than three; stages adding up to more than 10,000 periods; a growth of −100% or lower; a terminal rate with one rate, or none with rates per period when the terminal value uses one; a terminal rate or a terminal inflation when the terminal value uses none (no terminal value, a given value, `tv.liquidation` or `tv.exit_multiple` without `next_flow`, discounted at N); a terminal discounting time missing under mid-period timing with a terminal value, or given at end of period or with no terminal value; no terminal option or more than one (for example `given` with a technique); a stage with neither a projection nor `flows` or `lines`; a generated stage without `periods`; a `normalised_base_flow` of `tv.h_model` missing with `first_flow` = `normalised_base_flow` or given otherwise; a growth cap of an exit multiple without `next_flow`; a liquidation without assets or with an unlabelled line; a negative non-operating asset, or one with an empty label; a negative debt-like item or non-controlling interest, or one with an empty label; a measurement basis missing or not one of the options; `other` without a `basis_note`, or an empty `basis_note` (for example `/non_controlling_interests/0/basis_note`); a `given` stage with both or neither of `flows` and `lines`, `lines` on a generated stage, tax fields without `lines`, interest expense or net borrowing in `lines` (the message names only the fields given, each by pointer; the fields are in the schema of the lines, shared with `dcf.fcfe`, and `dcf.fcff` refuses them because it discounts the FCFF, before financing: give the financing lines to `dcf.fcfe`), and every refusal of [`dcf.free_cash_flows`](dcf-free-cash-flows.md) for the lines, named by pointer (for example `/stages/0/lines/2/capital_expenditure`) |
| `FM-E003` | A discount rate, given or converted, or an expected inflation is −100% or lower; the message names the field and the period (the same code as [`rates.real_nominal`](rates-real-nominal.md) for the same value) |
| `FM-E004` | The perpetual growth (`growth`, or `long_term_growth` for `tv.h_model`) is equal to or greater than the terminal rate in the terms of the cash flows (after conversion, when the terms differ) |
| `FM-E008` | A value beyond the decimal range, about $7.9 \times 10^{28}$, with `reason` `range` and the inputs to change in `pointers`: a present value of a flow at the discount rate given (`/wacc` or `/wacc_per_period`), then the input of the flow; the present value of the explicit flows, the value of operations, the enterprise value and the equity value at the discount rate, with `/stages`, the terminal value and the bridge lines given; a terminal value of a technique at the terminal rate, then the fields of the technique; a rate whose base $1 + r$ exceeds the decimal range at the rate |
| `FM-E018` | A term of the terminal technique outside its domain: a return on new invested capital, multiple or metric of zero or below, a terminal rate of zero or below with `tv.normalised_income`, a finite horizon outside 1 to 10,000 periods, a negative half-life, a negative liquidation line or tax on gains |
| `FM-E019` | The terminal technique is on the equity basis: an exit multiple on `earnings` (P/E) or `book_value` (P/BV), or a normalised income or a liquidation with `basis` equity |
| `FM-E024` | `cash_flow_terms` and `discount_rate_terms` differ and no expected inflation is given; the message states both fixes and, when one of the terms was not given, that it took its default (`nominal`) and how to state it |
| `FM-E025` | A `given` stage with more or fewer flows or lines than its periods, rates or expected inflation per period not one per period, a base flow missing for a generated first stage or given for a `given` one; a misplaced base flow is reported with every other refusal, the count of the rates per period included |
| `FM-E027` | No discount rate: neither `wacc` nor `wacc_per_period`; `missing_any_of` lists `["/wacc"]` and `["/wacc_per_period"]`, with `/terminal_wacc` in the second set when the terminal value uses a terminal rate; the message ends with "the inputs given compute no output" (SPEC-0007 R21) |
| `FM-E001` | `entry_price` zero or negative (`reason` `range`), or `entry_price_basis` without `entry_price` (`reason` `requires`) |

Every error names the field by its JSON pointer, for example `/stages/1/flows`, and states
the fix, including errors raised while reading the input: a missing or unknown field
(`/terminal/tv.gordon/first_flow`), a wrong type or an unknown choice (`/stages/0/projection`,
with the values expected).

A discount factor of a period, or of the terminal value, that exceeds the decimal range (a
cumulative growth below about $1.26 \times 10^{-29}$) while the present value fits is not an
error: it is `null` (`/value/periods/k/discount_factor`, `/value/terminal/discount_factor`),
listed in `diagnostics.not_computed` with the reason code `out_of_range` and the discount rate
given in `inputs_to_change_pointers`, and one line of `explain.conventions` counts the factors
left out.

## Accuracy

Every present value and every reported discount factor is the correctly rounded value of its
formula, at most half a unit of its last digit from the exact value, at the end of the period and at
mid period (the half period is a square root, also correctly rounded), at every horizon and at
negative rates ([precision of computed
values](../concepts/determinism.md#precision-of-computed-values)). The value of the explicit period,
the value of operations, the total of the non-operating assets, the enterprise value, the net
financial position, the totals of the claims and the equity value are each the exact sum of the
values shown on their lines, rounded once (the totals rule): adding those values exactly and
rounding once gives the same digits. So do the totals and the formulas of a nested terminal
technique (SPEC-0006 R11, R12). Measured against an independent 50-digit computation: present values
at mid period on seeded curves of 1 to 60 periods are within half a unit of their last digit, and
the golden cases over 300 and 400 periods, at the end and at mid period, are checked to $10^{-20}$.

## Verified against

- Damodaran, *Investment Valuation*, 2nd edition, chapter 15, Illustration 15.3 (Amgen,
  three-stage FCFF with costs of capital changing every year): present value of the explicit
  period 8,327, value of the operating assets 39,161, equity value 40,867 and terminal value
  81,364 are matched within 2 (terminal value: 20) of the published figures, which come from
  rounded inputs; the golden files decompose the differences.
- Damodaran, *Investment Valuation*, 2nd edition, chapter 16, Illustration 16.6 (Segovia
  Entertainment, consolidated approach): value of the operating assets 2,205, plus the 15%
  holding in LatinWorks at book value 22.5, minus consolidated debt 500, minus the minority
  interests in Seville at book value 122.5, equity value 1,605, matched exactly
  (`damodaran-segovia-consolidated.yaml`).
- An independent 50-digit implementation, `scripts/reference_dcf.py`, for every golden case in
  `tests/golden/dcf.fcff/`, and properties: a constant growth stage equals the same flows
  given; a linear decline with equal growths equals constant growth; discount factors equal
  those of [`tvm.present_value`](tvm-present-value.md).
- Nominal and real terms: the conversion restated in the reference with the Fisher relation
  written there (`terms-*.yaml`); real flows at nominal rates with inflation equal exactly the
  same flows at the real rates computed by `rates.real_nominal` and given directly, and under
  end-of-period timing the independently inflated nominal flows at the nominal rates within
  $10^{-20}$ relative (property tests, one inflation and inflation per period).
- Stages with `lines`: the 50-digit build-up of `scripts/reference_free_cash_flows.py`
  composed with `scripts/reference_dcf.py` (`stage-with-build-up-lines*.yaml`).
- Every terminal technique: the terminal value and the technique's whole output inside the
  DCF equal those of the `tv.*` method run alone on the same terms and the terminal rate, and
  its present value equals that value discounted at the terminal discounting time (property
  tests, every technique, rate form and timing).
- numpy-financial NPV of the explicit flows plus the Gordon value, in binary floating point
  (agreement of conventions, not of digits).
- Documented defaults (Decision 24): the minimal input, its explicit equivalent, each default
  overridden alone (timing, terms of the flows, terms of the rates, terminal technique) and the
  terminal value given by the analyst at N, at N − 0.5 and negative, against
  `scripts/reference_dcf.py`, which fills in the defaults with its own code written from the
  spec (`flows-only-*.yaml`, `defaults-override-*.yaml`, `terminal-given-*.yaml`). The minimal
  input equals [`tvm.npv`](tvm-npv.md) of the same flows with a first flow of zero, to the last
  digit at 9% (`tests/golden/tvm.npv/dcf-flows-only-cross-check.yaml`, from
  `scripts/reference_npv_irr.py`) and at 15% (`flows-only-rounded-once-15-percent.yaml`):
  both methods compute each present value with the same function.
- Net financial position not given (Decision 25): the equity value equals the enterprise value
  of the minimal input and of its explicit equivalent, with the default listed in
  `meta.defaults_applied`; a net financial position given as zero gives the same value with no
  default (`net-financial-position-*.yaml`, hand computation on the 50-digit values).
