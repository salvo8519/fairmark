# Profitability ratios (`ratios.profitability`)

Answers the question "does the company earn enough on what it uses?". Returns ROE, ROI, ROA,
ROS, the EBITDA and EBIT margins, the capital turnover and the decomposition of ROE in three
factors and in the leverage form, each with its formula and the numbers substituted in the audit trail. A ratio that cannot be
computed is reported as not defined with the reason, and the other ratios are still computed.

Method version: 5. Version 5 fixes the findings of the promotion review and audit: a
denominator positive by nature (revenue, total assets, invested capital, equity, D) given zero
or negative makes its ratio not defined, and so does a numerator positive by nature (revenue in
the turnovers, total assets in the equity multiplier); the D / equity of the leverage form is
`debt_basis_to_equity`; the products of the two decompositions are exact, so the three-factor
ROE equals ROE; a ratio beyond the decimal range is listed `out_of_range` and the others are
returned. See the [migration notes](../reference/migration.md#ratio-methods-ready-for-promotion).

## Formula

$$
\text{ROE} = \frac{\text{net income}}{\text{equity}}
\qquad
\text{ROI} = \frac{\text{EBIT}}{\text{operating return base}}
\qquad
\text{ROS} = \frac{\text{EBIT}}{\text{revenue}}
$$

$$
\text{capital turnover} = \frac{\text{revenue}}{\text{operating return base}}
\qquad
\text{ROI} = \text{ROS} \times \text{capital turnover}
$$

$$
\text{EBITDA margin} = \frac{\text{EBITDA}}{\text{revenue}}
\qquad
\text{EBIT margin} = \frac{\text{EBIT}}{\text{revenue}}
$$

The three-factor (DuPont) decomposition:

$$
\text{ROE} = \underbrace{\frac{\text{net income}}{\text{revenue}}}_{\text{net margin}}
\times \underbrace{\frac{\text{revenue}}{\text{total assets}}}_{\text{asset turnover}}
\times \underbrace{\frac{\text{total assets}}{\text{equity}}}_{\text{equity multiplier}}
$$

$$
\text{ROA} = \frac{\text{EBIT}}{\text{total assets}}
$$

The leverage form, computed when the `leverage` inputs are given:

$$
\text{ROE} = \left[\text{ROI} + (\text{ROI} - i)\,\frac{D}{E}\right](1 - t)
\qquad
i = \frac{\text{financial charges}}{D}
\qquad
t = \frac{\text{taxes}}{\text{pre-tax income}}
$$

where $D$ is the gross financial debt or the net financial position, as chosen in
`leverage.debt_basis`, $E$ the equity and $t$ the effective tax rate. $(\text{ROI} - i) \times
D/E$ is the leverage effect; $D/E$ is returned as `debt_basis_to_equity`, distinct from
`debt_to_equity` of [`ratios.capital_structure`](ratios-capital-structure.md), which is always on
gross debt. The form equals ROE exactly when three conditions hold together: the operating
return base equals $E + D$ (an invested capital base made of equity and D), the pre-tax income
equals EBIT − financial charges, and the net income equals the pre-tax income − taxes, every
balance on the same convention (closing, or the average of opening and closing, which is
linear). Then $\text{ROI} + (\text{ROI} - i)\,D/E = (\text{EBIT} - \text{financial
charges})/E$ and the factor $(1 - t)$ turns it into net income / $E$. Otherwise the difference
shows the effect of the items outside these identities (non-operating income, extraordinary
items, a capital base other than $E + D$).

The operating return base is the operating invested capital or the total assets, as chosen in
`operating_return_base`. Balance-sheet amounts are closing balances, or the average of opening
and closing balances, as chosen in `balances`.

## Example

```python
from decimal import Decimal

import fairmark as fm

r = fm.ratios.profitability(
    balances="closing",
    operating_return_base="invested_capital",
    ebitda_definition="reported EBITDA, no adjustments",
    income_statement={"revenue": 5000, "ebitda": 800, "ebit": 500, "net_income": 260},
    closing={"equity": 2000, "total_assets": 6000, "invested_capital": 4000},
)
assert r.roe["value"] == Decimal("0.13")  # 260 / 2000
assert r.roi["value"] == Decimal("0.125")  # 500 / 4000
assert r.capital_turnover["value"] == Decimal("1.25")  # 5000 / 4000

# Negative equity: ROE is not defined, the other ratios are computed.
n = fm.ratios.profitability(
    balances="closing",
    operating_return_base="total_assets",
    ebitda_definition="reported EBITDA, no adjustments",
    income_statement={"revenue": 5000, "ebitda": 800, "ebit": 500, "net_income": 260},
    closing={"equity": -100, "total_assets": 6000},
)
assert n.roe["value"] is None
reasons = {e["pointer"]: e["reason"] for e in n.not_computed}
print(reasons["/value/roe"])  # equity is negative (-100)

# Leverage form, D on the net financial position: equals ROE when capital = E + D.
lev = fm.ratios.profitability(
    balances="closing",
    operating_return_base="invested_capital",
    ebitda_definition="reported EBITDA, no adjustments",
    income_statement={"revenue": 5000, "ebitda": 800, "ebit": 500, "net_income": 260},
    closing={"equity": 2000, "total_assets": 6000, "invested_capital": 4000, "debt": 2000},
    leverage={
        "debt_basis": "net_financial_position",
        "financial_charges": 100,
        "taxes": 140,
        "pre_tax_income": 400,
    },
)
assert lev.roe_leverage["cost_of_debt"]["value"] == Decimal("0.05")  # 100 / 2000
assert lev.roe_leverage["leverage_effect"]["value"] == Decimal("0.075")  # (0.125 − 0.05) × 1
assert lev.roe_leverage["roe"]["value"] == Decimal("0.13")  # 0.2 × (1 − 0.35)
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `balances` | `closing`, or `average` of the opening and closing balance sheets | required |
| `operating_return_base` | `invested_capital` or `total_assets`: the capital of ROI and of the capital turnover | required |
| `ebitda_definition` | How EBITDA was measured, in words, not empty when given; echoed in the conventions | optional: without it the EBITDA margin is not computed |
| `income_statement` | `revenue`, `ebitda`, `ebit`, `net_income` of the period, currency units | each amount optional |
| `closing` | `equity`, `total_assets`; with an invested capital base, `invested_capital`; with `leverage`, `debt` (D on the chosen basis); currency units | each amount optional |
| `opening` | Same fields at the start of the period | used with average balances, not used otherwise; each amount optional |
| `leverage` | `debt_basis` (`gross_financial_debt` or `net_financial_position`, no default, required in the block), `financial_charges`, `taxes`, `pre_tax_income` of the period, currency units | optional: without it the outputs of the leverage form are not computed (listed with `/leverage`); each amount optional |

## Outputs

Every ratio is an object `{"value": ...}` (version 3): `value` is null when the ratio
is not defined, and its entry in `diagnostics.not_computed` (`reason_code` `not_defined`) gives the reason.

| Field | Meaning |
| --- | --- |
| `roe` | Net income / equity, decimal fraction |
| `roi` | EBIT / operating return base, decimal fraction |
| `roa` | EBIT / total assets, decimal fraction |
| `ros` | EBIT / revenue, decimal fraction |
| `ebitda_margin` | EBITDA / revenue, decimal fraction |
| `ebit_margin` | EBIT / revenue, decimal fraction |
| `capital_turnover` | Revenue / operating return base, times per period |
| `roe_three_factor` | `net_margin`, `asset_turnover`, `equity_multiplier` and their product `roe`, computed from the exact factors and rounded once, so it equals `roe` whenever both are computed |
| `roe_leverage` | `roi`, `cost_of_debt` (i), `debt_basis_to_equity` (D / equity, D on `leverage.debt_basis`), `leverage_effect`, `pre_tax_roe`, `tax_rate` (t) and `roe`, each product computed from the exact parts and rounded once |
| `diagnostics.not_computed` | In the envelope, not in `value` (version 3, SPEC-0012): one entry per output not computed or ratio not defined, ordered by pointer, `{"pointer", "reason_code", "reason", "missing_any_of", "permitted"}`; `pointer` is the output from the envelope root (`/value/...`); `missing_input` lists in `missing_any_of` the one set of input pointers the output lacks; `not_defined` gives the reason a given term makes the ratio not defined; `out_of_range` names in `inputs_to_change_pointers` the inputs of a ratio beyond the decimal range; empty when every output is computed and defined |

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
| `roe` | net income, equity |
| `roi`, `capital_turnover` | EBIT (ROI) or revenue (turnover), and the operating return base |
| `roa` | EBIT, total assets |
| `ros`, `ebit_margin` | EBIT, revenue |
| `ebitda_margin` | EBITDA, `ebitda_definition`, revenue |
| `roe_three_factor` | net margin: net income, revenue; asset turnover: revenue, total assets; equity multiplier: total assets, equity; `roe`: the three factors |
| `roe_leverage` | the `leverage` block (each output listed once, `missing_input` with `/leverage`, when it is absent); i: financial charges, D; D/E: D, equity; t: taxes, pre-tax income; leverage effect and pre-tax ROE: ROI, i, D/E; `roe`: pre-tax ROE, t |

```python
r = fm.ratios.profitability(
    balances="closing",
    operating_return_base="total_assets",
    income_statement={"net_income": 260},
    closing={"equity": 2000},
)
assert r.roe["value"] == Decimal("0.13")  # 260 / 2000
assert r.roa["value"] is None
roa = next(e for e in r.not_computed if e["pointer"] == "/value/roa")
assert roa["missing_any_of"] == [["/closing/total_assets", "/income_statement/ebit"]]
```

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Balances | closing, average of opening and closing | required |
| Operating return base | invested capital, total assets; an invested capital given with a total-assets base is reported as not used | required |
| EBITDA definition | as given by the analyst, non-empty | optional; without it the EBITDA margin is not computed |
| ROS | EBIT / revenue, equal to the EBIT margin | fixed |
| ROA | EBIT / total assets | fixed |
| Leverage form | D on `debt_basis`; i = financial charges / D; t = taxes / pre-tax income (effective); ROI on the operating return base; `debt` given without `leverage` is reported as not used | `debt_basis` required when `leverage` is given |
| Three-factor ROE | on total assets (asset turnover and equity multiplier), whatever the operating return base | fixed |
| Balances | applied to every balance-sheet amount, numerator or denominator, D included | fixed |
| Not defined | a zero denominator; a denominator positive by nature given negative: revenue (ROS, the EBITDA and EBIT margins, the net margin), total assets (ROA, the asset turnover, and ROI and the capital turnover on a total-assets base), invested capital (ROI and the capital turnover), equity (ROE, the equity multiplier, D / equity) and D (the cost of debt i: a net cash position gives no i); a numerator positive by nature zero or negative: revenue (the capital turnover and the asset turnover) and total assets (the equity multiplier); a ratio built on a ratio not defined. Every other numerator (net income, EBIT, EBITDA, D in D / equity) is used with its sign; the pre-tax income, denominator of t, may be a loss and is used with its sign, zero making t not defined. Without `leverage` the leverage form is not computed | fixed |
| Zero amounts | a ratio is not defined only by the amounts of the row above; every other amount, in particular a balance item that can legitimately be zero (current assets, cash, inventories, receivables, payables, gross debt, equity as a numerator, D in D / equity, the net financial position), is used with its sign, and a zero numerator gives a ratio of 0 | fixed |
| Arithmetic | every ratio is one exact fraction rounded once; the three-factor ROE and the products of the leverage form are computed from the exact values of their parts and rounded once | fixed |

ROS is EBIT over revenue, so it equals the EBIT margin; both are returned so that the chain ROI
= ROS × capital turnover reads directly.

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | `balances` or `operating_return_base` missing; `debt_basis` missing in a `leverage` block; an empty or blank `ebitda_definition`; an unknown field; an amount that is not a decimal |
| `FM-E027` | Below the minimum input: no output has every input it needs; the message lists the alternative sets of inputs (any one is enough) |

## Accuracy

A value beyond the decimal range is never an error here: every ratio is one exact fraction and an
average of two balances always fits, so a ratio beyond the range is `null` and listed `out_of_range`
with its inputs. Each ratio is the correctly rounded value of its exact fraction: at most half a
unit of its last digit, with up to 28 decimal places (fewer when the integer part leaves less room
in the 96-bit mantissa of the decimal type), ties to the even digit. An average of two balances is
computed exactly and every ratio from that exact value, not from the average shown, which is rounded
once; a step writes an operand whose value is not exact as its expression with the amounts
substituted, so recomputing it gives the value shown. The three-factor ROE and the products of the
leverage form are computed from the exact factors and rounded once, so the three-factor ROE equals
the direct ROE digit for digit; a factor beyond the decimal range enters with its exact value, and
only a product whose own value exceeds the range is `null`.

## Verified against

- Golden cases in `tests/golden/ratios.profitability/` (closing and average balances on both
  operating return bases, negative equity, negative invested capital, zero revenue, the
  leverage form on both bases of D and with zero pre-tax income), whose expected values come from `scripts/reference_ratios.py` (Python
  decimal at 50 digits), with the closed form written in each file; confirmed by the
  independent reference of the promotion audit of 2026-12-24.
- Golden cases of the amendment of 2026-12-24, derived by hand in each file: negative total
  assets, a net cash position in the leverage form, the exact three-factor ROE (tolerance 0) and
  a ratio beyond the decimal range.
- Golden cases with partial input (ROE only, EBITDA without its definition, the invested capital,
  D or the opening balance sheet not given) and a seeded random comparison on partial inputs,
  against `scripts/reference_ratios_partial.py`.
