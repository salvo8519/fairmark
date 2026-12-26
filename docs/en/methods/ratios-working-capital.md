# Working capital ratios (`ratios.working_capital`)

Answers the question "how much does working capital tie up?". Returns days sales outstanding,
days inventory outstanding, days payable outstanding and the cash conversion cycle, on a day
basis chosen by the analyst.

Method version: 5. Version 5 fixes the findings of the promotion review and audit: a revenue,
cost of sales or purchases given zero or negative makes its day ratio not defined (version 4
gave, for a revenue of −1000, a DSO of −438 days); each day ratio is one exact fraction, so an
amount of 10^27 gives its 365 days instead of an overflow; a ratio beyond the decimal range is
listed `out_of_range` and the others are returned. See the
[migration notes](../reference/migration.md#ratio-methods-ready-for-promotion).

## Formula

$$
\text{DSO} = \frac{\text{trade receivables} \times \text{days}}{\text{revenue}}
\qquad
\text{DIO} = \frac{\text{inventories} \times \text{days}}{\text{cost of sales}}
\qquad
\text{DPO} = \frac{\text{trade payables} \times \text{days}}{\text{purchases}}
$$

$$
\text{cash conversion cycle} = \text{DSO} + \text{DIO} - \text{DPO}
$$

where days is 360 or 365, as chosen in `day_basis`. The denominators follow the CFA Institute
curriculum (receivables on revenue, inventories on cost of sales, payables on purchases), which
is also common Italian practice.

## Example

```python
from decimal import Decimal

import fairmark as fm

r = fm.ratios.working_capital(
    balances="closing",
    day_basis=365,
    income_statement={"revenue": 5000, "cost_of_sales": 3000, "purchases": 2800},
    closing={"trade_receivables": 1200, "inventories": 600, "trade_payables": 700},
)
assert r.days_sales_outstanding["value"] == Decimal("87.6")  # 1200 × 365 / 5000
assert r.days_inventory_outstanding["value"] == Decimal("73")  # 600 × 365 / 3000
assert r.days_payable_outstanding["value"] == Decimal("91.25")  # 700 × 365 / 2800
assert r.cash_conversion_cycle["value"] == Decimal("69.35")
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `balances` | `closing`, or `average` of the opening and closing balance sheets | required |
| `day_basis` | `"360"` or `"365"` | required |
| `income_statement` | `revenue`, `cost_of_sales`, `purchases` of the year, currency units | each amount optional |
| `closing` | `trade_receivables`, `inventories`, `trade_payables`, currency units | each amount optional |
| `opening` | Same fields at the start of the period | used with average balances, not used otherwise; each amount optional |

Amounts are used as given: state trade receivables and revenue on the same VAT basis, and trade
payables and purchases likewise.

## Outputs

| Field | Meaning |
| --- | --- |
| `days_sales_outstanding` | Trade receivables × days / revenue, days |
| `days_inventory_outstanding` | Inventories × days / cost of sales, days |
| `days_payable_outstanding` | Trade payables × days / purchases, days |
| `cash_conversion_cycle` | DSO + DIO − DPO, days; not defined when one of the three is not, not computed when one of the three is not computed |
| `diagnostics.not_computed` | In the envelope, not in `value` (version 3, SPEC-0012): one entry per output not computed or ratio not defined, ordered by pointer, `{"pointer", "reason_code", "reason", "missing_any_of", "permitted"}`; `pointer` is the output from the envelope root (`/value/...`); `missing_input` lists in `missing_any_of` the one set of input pointers the output lacks; `not_defined` gives the reason a given term makes the ratio not defined; `out_of_range` names in `inputs_to_change_pointers` the inputs of a ratio beyond the decimal range; empty when every output is computed and defined |

Ratios are objects `{"value": ...}`, as in every ratio group (version 3); the reason a ratio is not defined is its entry in `diagnostics.not_computed`.

## Partial input

Every amount is optional (version 2, SPEC-0007 R7). Give what the statements show: each output
is computed when its own amounts are given; otherwise it is null and listed in `diagnostics.not_computed`
with the JSON pointers of the inputs it lacks. A missing amount is never taken as zero and is
not an error by itself. The floor: at least one output must have every input it needs (a ratio
not defined by its own inputs counts); below it the input is refused with `FM-E027`, whose
message lists the alternative sets of inputs that would lift it, so a result made only of nulls
is never returned. With average balances an amount needs both `/closing/<field>`
and `/opening/<field>`. A given amount that already makes a ratio not defined (a zero
denominator, for example) decides first: the ratio is then not defined, with its reason, and not
listed.

| Output | Inputs it needs |
| --- | --- |
| `days_sales_outstanding` | trade receivables, revenue |
| `days_inventory_outstanding` | inventories, cost of sales |
| `days_payable_outstanding` | trade payables, purchases |
| `cash_conversion_cycle` | the three above |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Balances | closing, average of opening and closing | required |
| Day basis | 360, 365 | required |
| DSO, DIO, DPO denominators | revenue, cost of sales, purchases | fixed |
| VAT | amounts used as given | fixed |
| Not defined | revenue, cost of sales or purchases, positive by nature, zero or negative; the cash conversion cycle when a day ratio is not defined | fixed |
| Zero amounts | a ratio is not defined only by the amounts of the row above; every other amount, in particular a balance item that can legitimately be zero (current assets, cash, inventories, receivables, payables, gross debt, equity as a numerator, D in D / equity, the net financial position), is used with its sign, and a zero numerator gives a ratio of 0 | fixed |
| Arithmetic | each day ratio is one exact fraction, balance × days / flow, rounded once; the cash conversion cycle is computed from the exact day ratios and rounded once | fixed |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | `balances` or `day_basis` missing; a day basis other than 360 or 365; an unknown field; an amount that is not a decimal |
| `FM-E027` | Below the minimum input: no output has every input it needs; the message lists the alternative sets of inputs (any one is enough) |

## Accuracy

A value beyond the decimal range is never an error here: a day ratio beyond the range is `null` and
listed `out_of_range` with its inputs. Each day ratio is the exact fraction balance × days / flow,
rounded once: at most half a unit of its last digit, with up to 28 decimal places (fewer when the
integer part leaves less room in the 96-bit mantissa of the decimal type), ties to the even digit.
The cash conversion cycle is computed from the exact day ratios and rounded once, so its last digit
can differ from the sum of the day ratios shown.

## Verified against

- Golden cases in `tests/golden/ratios.working_capital/` (closing balances on 365 and on 360
  days, average balances on 360 days, zero purchases), whose expected values come from
  `scripts/reference_ratios.py` (Python decimal at 50 digits), with the closed form written in
  each file; confirmed by the independent reference of the promotion audit of 2026-12-24.
- Golden cases of the amendment of 2026-12-24, derived by hand in each file: a negative revenue
  and amounts of 10^27 (tolerance 0).
- A golden case without purchases and a seeded random comparison on partial inputs, against
  `scripts/reference_ratios_partial.py`.
