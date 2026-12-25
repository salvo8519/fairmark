# Capital structure ratios (`ratios.capital_structure`)

Answers the question "is the company financed soundly?". Returns debt to equity, net financial
position to equity, the equity ratio, the primary and secondary structure margins and the
primary and secondary fixed-asset coverage. The net financial position is given with its
composition, and every component is echoed in the audit trail.

Method version: 5. Version 5 fixes the findings of the promotion review and audit: total
assets or fixed assets given zero or negative make the equity ratio or the fixed-asset
coverages not defined (version 4 divided by a negative amount); a ratio beyond the decimal range
is listed `out_of_range` and the others are returned; a margin beyond the range is `FM-E008` at
its fields. See the [migration notes](../reference/migration.md#ratio-methods-ready-for-promotion).

## Formula

$$
\text{NFP} = \text{gross debt} - \text{cash} + \sum \text{other items}
$$

$$
\text{D/E} = \frac{\text{gross debt}}{\text{equity}}
\qquad
\text{NFP/E} = \frac{\text{NFP}}{\text{equity}}
\qquad
\text{equity ratio} = \frac{\text{equity}}{\text{total assets}}
$$

$$
\text{primary structure margin} = \text{equity} - \text{fixed assets}
$$

$$
\text{secondary structure margin} = \text{equity} + \text{non-current liabilities} - \text{fixed assets}
$$

$$
\text{primary coverage} = \frac{\text{equity}}{\text{fixed assets}}
\qquad
\text{secondary coverage} = \frac{\text{equity} + \text{non-current liabilities}}{\text{fixed assets}}
$$

A positive net financial position is net debt. Fairmark adds the items given and does not
decide which items belong to the net financial position.

## Example

```python
from decimal import Decimal

import fairmark as fm

r = fm.ratios.capital_structure(
    balances="closing",
    closing={
        "equity": 2000,
        "total_assets": 6000,
        "fixed_assets": 3500,
        "non_current_liabilities": 1800,
        "net_financial_position": {
            "gross_debt": 2200,
            "cash": 300,
            "other_items": [{"name": "lease liabilities", "amount": 150}],
        },
    },
)
assert r.net_financial_position == Decimal("2050")  # 2200 − 300 + 150
assert r.debt_to_equity["value"] == Decimal("1.1")  # 2200 / 2000
assert r.nfp_to_equity["value"] == Decimal("1.025")  # 2050 / 2000
assert r.primary_structure_margin == Decimal("-1500")  # 2000 − 3500
assert r.secondary_structure_margin == Decimal("300")  # 2000 + 1800 − 3500
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `balances` | `closing`, or `average` of the opening and closing balance sheets | required |
| `closing` | `equity`, `total_assets`, `fixed_assets`, `non_current_liabilities`, `net_financial_position`, currency units | each amount optional |
| `opening` | Same fields at the start of the period | used with average balances, not used otherwise; each amount optional |

`net_financial_position` has `gross_debt`, `cash` and `other_items`, a list of
`{"name", "amount"}` added with their sign (positive for debt-like items, negative for financial
assets). `gross_debt`, `cash` and the `amount` of each item are optional; the net financial
position is computed only when all of them are given.

`other_items` absent, with `gross_debt` and `cash` given, is a documented default: no other
items. It is listed in `meta.defaults_applied` (`/closing/net_financial_position/other_items`,
value `[]`) with warning `FM-W013` in `diagnostics.warnings` at that pointer;
`"other_items": []` states none
explicitly, with no default entry and no warning, and the same `meta.input_hash`.

## Outputs

| Field | Meaning |
| --- | --- |
| `net_financial_position` | NFP used by the ratios, currency units |
| `debt_to_equity` | Gross debt / equity, multiple |
| `nfp_to_equity` | NFP / equity, multiple |
| `equity_ratio` | Equity / total assets, decimal fraction |
| `primary_structure_margin` | Equity − fixed assets, currency units |
| `secondary_structure_margin` | Equity + non-current liabilities − fixed assets, currency units |
| `primary_fixed_asset_coverage` | Equity / fixed assets, multiple |
| `secondary_fixed_asset_coverage` | (Equity + non-current liabilities) / fixed assets, multiple |
| `diagnostics.not_computed` | In the envelope, not in `value` (version 3, SPEC-0012): one entry per output not computed or ratio not defined, ordered by pointer, `{"pointer", "reason_code", "reason", "missing_any_of", "permitted"}`; `pointer` is the output from the envelope root (`/value/...`); `missing_input` lists in `missing_any_of` the one set of input pointers the output lacks; `not_defined` gives the reason a given term makes the ratio not defined; `out_of_range` names in `inputs_to_change_pointers` the inputs of a ratio beyond the decimal range; empty when every output is computed and defined |

Ratios are objects `{"value": ...}`, as in every ratio group (version 3); the reason a ratio is not defined is its entry in `diagnostics.not_computed`; the net
financial position and the margins are amounts, null when not computed.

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
| `net_financial_position` | gross debt, cash, the amount of each other item given |
| `debt_to_equity` | gross debt, equity |
| `nfp_to_equity` | the net financial position, equity |
| `equity_ratio` | equity, total assets |
| `primary_structure_margin`, `primary_fixed_asset_coverage` | equity, fixed assets |
| `secondary_structure_margin`, `secondary_fixed_asset_coverage` | equity, non-current liabilities, fixed assets |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Balances | closing, average of opening and closing (applied to every balance, NFP included) | required |
| Net financial position | gross debt − cash + other items, positive for net debt | fixed |
| Other items | none when `other_items` is absent: reported in `meta.defaults_applied`, with a warning | none (documented default) |
| D/E | gross debt only: cash and the other items of the net financial position are excluded | fixed |
| Not defined | a denominator positive by nature zero or negative: equity (D/E, NFP/E), total assets (the equity ratio), fixed assets (the two coverages); equity is used with its sign as a numerator and in the margins | fixed |
| Zero amounts | a ratio is not defined only by the amounts of the row above; every other amount, in particular a balance item that can legitimately be zero (current assets, cash, inventories, receivables, payables, gross debt, equity as a numerator, D in D / equity, the net financial position), is used with its sign, and a zero numerator gives a ratio of 0 | fixed |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | `balances` missing or not `closing` or `average`; an unknown field; an other item without `name`; an amount that is not a decimal |
| `FM-E027` | Below the minimum input: no output has every input it needs; the message lists the alternative sets of inputs (any one is enough) |
| `FM-E008` | A net financial position or a margin beyond the decimal range (inputs far outside a realistic range): the message names it, `pointer` and `pointers` its input amounts (for the net financial position, its gross debt, cash and other items); a ratio beyond the range is not an error: it is `null` and listed `out_of_range` |

## Accuracy

The net financial position, the margins and the sum of equity and non-current liabilities are exact
sums of the exact amounts, averages included, rounded once; every ratio is computed from these exact
values, not from the values shown. Each ratio is the correctly rounded value of its exact fraction:
at most half a unit of its last digit, with up to 28 decimal places (fewer when the integer part
leaves less room in the 96-bit mantissa of the decimal type), ties to the even digit.

## Verified against

- Golden cases in `tests/golden/ratios.capital_structure/` (closing and average balances,
  negative equity), whose expected values come from `scripts/reference_ratios.py` (Python
  decimal at 50 digits), with the closed form written in each file; confirmed by the
  independent reference of the promotion audit of 2026-12-24.
- A golden case with negative total assets and fixed assets (amendment of 2026-12-24), derived
  by hand in the file.
- A golden case with a partial balance sheet and a seeded random comparison on partial inputs,
  against `scripts/reference_ratios_partial.py`.
