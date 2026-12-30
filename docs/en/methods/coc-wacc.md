# Weighted average cost of capital (`coc.wacc`)

Returns the weighted average cost of capital (WACC) from the cost of equity, the pre-tax cost
of debt, the tax rate of the tax shield and the capital structure. The structure is given
either as a debt-to-equity ratio D/E or as a debt weight D/(D + E), with three required
declarations: the basis on which debt and equity are measured, the structure the ratio
describes and the definition of debt. The result is the discount rate of
[`dcf.fcff`](dcf-fcff.md).

Method version: 4. Version 4 requires the declarations of the
[capital structure](#declared-capital-structure) (`weight_basis`,
`capital_structure_reference`, `debt_definition`); they change no number. See the
[migration](../reference/migration.md#declared-capital-structure-and-two-peer-beta-procedures).
Version 3 reports the D/E you give as `debt_to_equity`, unchanged: version 2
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

# Target debt weight 30% at market values: 0.7 × 0.10 + 0.3 × 0.06 × (1 − 0.25)
r = fm.coc.wacc(
    "0.10",
    "0.06",
    "0.25",
    debt_weight="0.3",
    weight_basis="market_value",
    capital_structure_reference="target",
    debt_definition="gross",
)
assert r.wacc == Decimal("0.0835")
assert r.equity_weight == Decimal("0.7")
assert "weight_basis: market_value, declared (changes no number)" in r.conventions

# Current D/E 0.5, so weights 2/3 and 1/3: (0.0852 + 0.5 × 0.055 × (1 − 0.24)) / 1.5
by_ratio = fm.coc.wacc(
    "0.0852",
    "0.055",
    "0.24",
    debt_to_equity="0.5",
    weight_basis="market_value",
    capital_structure_reference="current",
    debt_definition="gross",
)
assert by_ratio.wacc == Decimal("0.0707333333333333333333333333")
assert by_ratio.debt_to_equity == Decimal("0.5")
assert by_ratio.debt_weight == Decimal("0.3333333333333333333333333333")
assert by_ratio.after_tax_cost_of_debt == Decimal("0.0418")

# Weights at book values, prescribed by a contract: the same number, a warning and the reason.
book = fm.coc.wacc(
    "0.0852",
    "0.055",
    "0.24",
    debt_to_equity="0.5",
    weight_basis="book_value",
    weight_basis_justification="Book-value weights under the shareholders' agreement, clause 7",
    capital_structure_reference="prescribed",
    prescribed_reference="Shareholders' agreement, clause 7",
    debt_definition="gross",
)
assert book.wacc == by_ratio.wacc
assert [w["code"] for w in book.warnings] == ["FM-W023"]
```

Use the same D/E here and when relevering the beta of the cost of equity, so that the two
inputs describe the same capital structure.

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `cost_of_equity` | Cost of equity, annual decimal fraction | required |
| `pre_tax_cost_of_debt` | Pre-tax cost of debt, annual decimal fraction | required |
| `tax_rate` | Tax rate of the tax shield, decimal fraction from 0 to below 1 | required |
| `debt_to_equity` | D/E, decimal, not negative, measured as the declarations state; give exactly one of `debt_to_equity` and `debt_weight` | none |
| `debt_weight` | D/(D + E), decimal fraction from 0 to below 1, measured as the declarations state; give exactly one of `debt_to_equity` and `debt_weight` | none |
| `weight_basis` | `market_value` or `book_value`: the basis on which debt and equity are measured | required |
| `weight_basis_justification` | The convention that prescribes book values; required with `book_value`, refused with `market_value` | none |
| `capital_structure_reference` | `current`, `target`, `industry`, `planned_by_buyer`, `implied_by_valuation` or `prescribed`: the structure the weights describe | required |
| `prescribed_reference` | The law, regulation, contract clause or engagement term that fixes the structure; required with `prescribed`, refused with any other reference | none |
| `debt_definition` | `gross` or `net`: the same definition as the debt subtracted in the bridge to equity | required |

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

## Declared capital structure

A ratio of debt to equity has no single meaning until three facts are stated: on which basis
debt and equity are measured, which structure the ratio describes and what counts as debt.
Version 4 requires the three as declarations. They change no number: for the same other inputs,
every output and every step is the same whatever is declared. Each declaration is echoed in
`explain.conventions` as `<name>: <value>, declared (changes no number)`, so the assumption
travels with the result. The engine does not choose for you and does not check the
declaration against the numbers.

**Basis: market values.** The weights are the proportions of the market values of equity and
debt, as the sources recommend (Damodaran, *Investment Valuation*, chapter 8, printed pp. 47 to
50; Koller, Goedhart and Wessels, *Valuation*, 6th edition, pp. 148 to 149; OIV, *Principi
Italiani di Valutazione*, exposure draft of 20 March 2013, para. 21.3; Borsa Italiana, *Guida
alla Valutazione*, p. 9, which speaks of the "valore corrente", the current value). A ratio of
book values is a different quantity: give it only where a convention prescribes it, declare
`book_value` and write the convention in `weight_basis_justification`. The result is then
computed as with market values, with warning `FM-W023` and the justification in the
conventions. IVS 200 para. 130.13 (IVSC, effective 31 January 2025) accepts the book value of
debt as its value only with a stated rationale.

**Which structure.** `capital_structure_reference` records the structure the ratio describes.
Which one fits depends on the basis of value of the engagement: the current structure for a
value of the company as it is; a normal, target or industry structure for a market value; the
structure the buyer plans for an investment value; the structure prescribed for a conventional
value (`prescribed`, with `prescribed_reference`). This is a reading of the rule on
entity-specific factors (IVS 102 paras. 30.01 and 30.03; OIV exposure draft, paras. 6.1 to 6.2
and 21.3) and of Damodaran (figure 25.4, "Valuing an Acquisition"; "The Value of Control",
slides), not a rule that a standard states; the engine does not choose the structure.

**Circularity of a private company.** The equity value of a private company is the result of
the valuation, so its market D/E is not observed. Either the ratio comes from outside the
valuation (`target`, `industry`), or it is iterated until the ratio given and the ratio implied
by the result agree (`implied_by_valuation`) (Damodaran, valuation questions, answer 13;
Fernandez, "WACC: Definition, Misconceptions and Errors", IESE WP-914, 2011, section 2.2 and
footnote 1). Fairmark does not iterate: declare `implied_by_valuation` for a ratio obtained by
iterating outside this method.

**A constant ratio.** One WACC assumes that the ratio stays constant. When the ratio changes
over the forecast, give a rate per period (`wacc_per_period` of [`dcf.fcff`](dcf-fcff.md)) or
value the tax shields apart (Koller, Goedhart and Wessels, pp. 148 to 149; Fernandez, WP-914,
section 2.3).

**The flows the WACC discounts.** The WACC discounts the flows to all providers of capital;
flows to equity are discounted at the cost of equity (OIV exposure draft, para. 21.2, p. 52;
IVS 200 paras. 60.03 to 60.04; IVS 103 para. A20.30).

**Debt definition.** Debt has the same definition as the debt subtracted in the bridge to
equity, declared in `debt_definition`: `gross` (financial debt before cash) or `net`
(financial debt less cash). Damodaran calls gross debt the safer basis and asks for consistency
when net debt ratios are used (*Investment Valuation*, chapter 8, printed pp. 50 to 51).

**Tax rate and cost of debt.** The tax rate of the tax shield is the marginal rate: "the right
tax rate to use is the marginal tax rate" (Damodaran, *Investment Valuation*, chapter 8, printed
p. 42). The pre-tax cost of debt is "the market rate at which the firm can borrow" (the same
chapter, printed p. 56), "the current cost to the firm of borrowing funds" (printed p. 39); see
[`coc.cost_of_debt`](coc-cost-of-debt.md).

The *Principi Italiani di Valutazione* are cited from the exposure draft of 20 March 2013, with
its paragraph numbers, which differ from those of the final text.

## Consistency with the beta

Use the same capital structure in the cost of equity and in the weights: relever the beta at
the D/E of the WACC (returned as `debt_to_equity`), with the same declarations. Weights held
constant assume a constant D/V, which matches Harris-Pringle; Hamada assumes a constant amount
of debt. Mixing a Hamada beta with constant weights is a common, tolerated approximation; state
it when it matters.

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Rates | annual effective, decimal fractions | fixed |
| Weights | capital structure, as D/E or D/(D + E) | none: one must be given |
| Basis of the weights (`weight_basis`) | `market_value`, `book_value` with a justification (warning `FM-W023`) | none: must be declared; changes no number |
| Capital structure reference | six values; `prescribed` with its reference | none: must be declared; changes no number |
| Debt definition | `gross`, `net` | none: must be declared; changes no number |
| Tax rate of the tax shield | input, no tax-specific logic (IRAP included or not in the rate passed) | none: must be given |
| Rounding | each result computed exactly and rounded once to a decimal (at most 28 decimal places), a tie to the even last digit | fixed |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | Both or neither of `debt_to_equity` and `debt_weight` are given, D/E is negative, the debt weight is outside 0 to below 1, D/E is so large that the equity weight rounds to zero, the tax rate is outside 0 to below 1, a declaration is missing or not one of its values, `book_value` has no justification or `prescribed` no reference (`missing`), a justification is given with `market_value` or a `prescribed_reference` with another reference (`requires`: remove the field, or change the declaration), or a field is missing or unknown |
| `FM-E008` | Declared for every method; versions 3 and 4 never raise it: the WACC lies between the cost of equity and the after-tax cost of debt, and every value is computed exactly within the decimal range (version 2 raised it for a D/E at the largest decimal, now `FM-E001`) |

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
