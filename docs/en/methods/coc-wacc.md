# Weighted average cost of capital (`coc.wacc`)

Returns the weighted average cost of capital (WACC) from the cost of equity, the pre-tax cost
of debt, the tax rate of the tax shield and the target capital structure. The structure is
given either as a debt-to-equity ratio D/E or as a debt weight D/(D + E). The result is the
discount rate of [`dcf.fcff`](dcf-fcff.md).

Method version: 3. Version 3 reports the D/E you give as `debt_to_equity`, unchanged: version 2
recomputed it from the rounded weights, so 0.7 could read 0.6999999999999999999999999999. The WACC
is now computed exactly from the inputs and rounded once; version 2 added products of rounded
weights, and its last digit could be one unit off (0.0744705882352941176470588236 instead of
...235 for a D/E of 0.7). See the [migration](../reference/migration.md#the-ratio-given-and-one-name-per-solver). Version 2 changes the contract, not the numbers: `null` is read as not given
and decimal strings follow the number grammar published in the input schema. See the
[migration from 0.1.0-alpha.1](../reference/migration.md).

## Formula

$$
WACC = \frac{E}{V}\, k_e + \frac{D}{V}\, k_d \,(1 - t),
\qquad
\frac{E}{V} = \frac{1}{1 + D/E},
\qquad
\frac{D}{V} = 1 - \frac{E}{V}
$$

Given D/E, the engine computes the same WACC in one exact expression,
$(k_e + D/E \cdot k_d (1 - t)) / (1 + D/E)$, and rounds it once; given D/(D + E) $= w$, it
computes $(1 - w)\, k_e + w\, k_d (1 - t)$ exactly and rounds it once. The weights it reports
are each rounded separately and do not enter the WACC.

where $V = D + E$, $k_e$ is the cost of equity (see
[`coc.cost_of_equity`](coc-cost-of-equity.md)), $k_d$ the pre-tax cost of debt (see
[`coc.cost_of_debt`](coc-cost-of-debt.md)) and $t$ the tax rate of the tax shield. All rates
are annual effective rates, decimal fractions.

## Example

```python
from decimal import Decimal

import fairmark as fm

# Target debt weight 30%: 0.7 × 0.10 + 0.3 × 0.06 × (1 − 0.25)
r = fm.coc.wacc("0.10", "0.06", "0.25", debt_weight="0.3")
assert r.wacc == Decimal("0.0835")
assert r.equity_weight == Decimal("0.7")

# Target D/E 0.5, so weights 2/3 and 1/3: (0.0852 + 0.5 × 0.055 × (1 − 0.24)) / 1.5
by_ratio = fm.coc.wacc("0.0852", "0.055", "0.24", debt_to_equity="0.5")
assert by_ratio.wacc == Decimal("0.0707333333333333333333333333")
assert by_ratio.debt_to_equity == Decimal("0.5")
assert by_ratio.debt_weight == Decimal("0.3333333333333333333333333333")
assert by_ratio.after_tax_cost_of_debt == Decimal("0.0418")
```

Use the same target D/E here and when relevering the beta of the cost of equity, so that the
two inputs describe the same capital structure.

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `cost_of_equity` | Cost of equity, annual decimal fraction | required |
| `pre_tax_cost_of_debt` | Pre-tax cost of debt, annual decimal fraction | required |
| `tax_rate` | Tax rate of the tax shield, decimal fraction from 0 to below 1 | required |
| `debt_to_equity` | Target D/E, decimal, not negative; give exactly one of `debt_to_equity` and `debt_weight` | none |
| `debt_weight` | Target D/(D + E), decimal fraction from 0 to below 1; give exactly one of `debt_to_equity` and `debt_weight` | none |

## Outputs

| Field | Meaning |
| --- | --- |
| `wacc` | Weighted average cost of capital, annual decimal fraction, computed exactly from the inputs and rounded once |
| `equity_weight` | E / (D + E) |
| `debt_weight` | D / (D + E) |
| `debt_to_equity` | The D/E given, unchanged; with `debt_weight` $w$ given, the D/E it implies, $w / (1 - w)$, rounded once. Compare it with the D/E used to relever the beta |
| `after_tax_cost_of_debt` | $k_d (1 - t)$, annual decimal fraction |

The steps show the equity and debt weights (derived from D/E when given that way), the D/E
(given, or implied by the debt weight), the after-tax cost of debt and the WACC, its formula
written with the inputs substituted.

## Consistency with the beta

Use the same capital structure in the cost of equity and in the weights: relever the beta at
the D/E of the WACC (returned as `debt_to_equity`). Target weights assume a
constant D/V, which matches Harris-Pringle; Hamada assumes a constant amount of debt. Mixing a
Hamada beta with target weights is a common, tolerated approximation; state it when it matters.

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Rates | annual effective, decimal fractions | fixed |
| Weights | target capital structure, as D/E or D/(D + E) | none: one must be given |
| Tax rate of the tax shield | input, no tax-specific logic (IRAP included or not in the rate passed) | none: must be given |
| Rounding | each result computed exactly and rounded once to a decimal (at most 28 decimal places), a tie to the even last digit | fixed |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | Both or neither of `debt_to_equity` and `debt_weight` are given, D/E is negative, the debt weight is outside 0 to below 1, D/E is so large that the equity weight rounds to zero, the tax rate is outside 0 to below 1, or a field is missing or unknown |
| `FM-E008` | Declared for every method; version 3 never raises it: the WACC lies between the cost of equity and the after-tax cost of debt, and every value is computed exactly within the decimal range (version 2 raised it for a D/E at the largest decimal, now `FM-E001`) |

## Accuracy

The formula is rational: the WACC, the after-tax cost of debt and the implied D/E are computed
exactly and rounded once, so each is the decimal nearest to its exact value (at most 28 decimal
places). Weights derived from D/E that are not finite decimals (such as 1/3) are rounded at the
28th decimal place; the WACC does not use them as rounded.

## Verified against

- Golden cases in `tests/golden/coc.wacc/`, whose expected values are closed-form computations
  written out in each file.
- A seeded comparison of 300 random inputs with the exact values of `scripts/reference_coc.py`
  (Python `fractions`), rounded once (`python/tests/test_reference_coc.py`).
