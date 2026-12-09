# Liquidity ratios (`ratios.liquidity`)

Answers the question "can the company pay in the short term?". Returns the current, quick and
cash ratios, the net working capital and the treasury margin.

Method version: 4. Version 4 changes the contract, not the numbers: `null` is read as not given,
decimal strings follow the number grammar published in the input schema and it marks the amount
fields with `x-fairmark-unit`. See the [migration from 0.1.0-alpha.1](../reference/migration.md).

## Formula

$$
\text{current ratio} = \frac{\text{current assets}}{\text{current liabilities}}
\qquad
\text{quick ratio} = \frac{\text{current assets} - \text{inventories}}{\text{current liabilities}}
\qquad
\text{cash ratio} = \frac{\text{cash}}{\text{current liabilities}}
$$

$$
\text{net working capital} = \text{current assets} - \text{current liabilities}
$$

$$
\text{treasury margin} = \text{current assets} - \text{inventories} - \text{current liabilities}
$$

## Example

```python
from decimal import Decimal

import fairmark as fm

r = fm.ratios.liquidity(
    balances="closing",
    closing={
        "current_assets": 2500,
        "inventories": 900,
        "cash": 200,
        "current_liabilities": 2000,
    },
)
assert r.current_ratio["value"] == Decimal("1.25")  # 2500 / 2000
assert r.quick_ratio["value"] == Decimal("0.8")  # (2500 − 900) / 2000
assert r.treasury_margin == Decimal("-400")  # 2500 − 900 − 2000
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `balances` | `closing`, or `average` of the opening and closing balance sheets | required |
| `closing` | `current_assets` (inventories and cash included), `inventories`, `cash`, `current_liabilities`, currency units | each amount optional |
| `opening` | Same fields at the start of the period | used with average balances, not used otherwise; each amount optional |

## Outputs

| Field | Meaning |
| --- | --- |
| `current_ratio` | Current assets / current liabilities, multiple |
| `quick_ratio` | (Current assets − inventories) / current liabilities, multiple |
| `cash_ratio` | Cash / current liabilities, multiple |
| `net_working_capital` | Current assets − current liabilities, currency units |
| `treasury_margin` | Current assets − inventories − current liabilities, currency units |
| `diagnostics.not_computed` | In the envelope, not in `value` (version 3, SPEC-0012): one entry per output not computed or ratio not defined, ordered by pointer, `{"pointer", "reason_code", "reason", "missing_any_of", "permitted"}`; `pointer` is the output from the envelope root (`/value/...`); `missing_input` lists in `missing_any_of` the one set of input pointers the output lacks; `not_defined` gives the reason a given term makes the ratio not defined; empty when every output is computed and defined |

Ratios are objects `{"value": ...}`, as in every ratio group (version 3); the reason a ratio is not defined is its entry in `diagnostics.not_computed`; the margins
are amounts, null when not computed.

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
| `current_ratio`, `net_working_capital` | current assets, current liabilities |
| `quick_ratio`, `treasury_margin` | current assets, inventories, current liabilities |
| `cash_ratio` | cash, current liabilities |

```python
r = fm.ratios.liquidity(
    balances="closing",
    closing={"current_assets": 2500, "cash": 200, "current_liabilities": 2000},
)
assert r.current_ratio["value"] == Decimal("1.25")
assert r.quick_ratio["value"] is None  # inventories not given
assert r.not_computed[0] == {
    "pointer": "/value/quick_ratio",
    "reason_code": "missing_input",
    "reason": "an input it needs is not given; a missing input is never taken as zero",
    "missing_any_of": [["/closing/inventories"]],
    "permitted": [],
}
```

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Balances | closing, average of opening and closing | required |
| Not defined | zero current liabilities | fixed |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | `balances` missing or not `closing` or `average`; an unknown field; an amount that is not a decimal |
| `FM-E027` | Below the minimum input: no output has every input it needs; the message lists the alternative sets of inputs (any one is enough) |
| `FM-E008` | Arithmetic overflow (inputs far outside a realistic range) |

## Accuracy

Margins are exact; each ratio is one decimal division, exact up to the 28 significant digits of
the decimal type.

## Verified against

- Golden cases in `tests/golden/ratios.liquidity/` (closing and average balances, zero
  current liabilities), whose expected values come from `scripts/reference_ratios.py` (Python decimal
  at 50 digits), with the closed form written in each file.
- Golden cases with partial input (inventories not given, an opening amount not given), and a
  seeded random comparison on partial inputs, against `scripts/reference_ratios_partial.py`.
