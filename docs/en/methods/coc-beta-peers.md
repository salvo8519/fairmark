# Beta from comparable companies (`coc.beta_peers`)

Estimates the beta of a private company from listed comparables, by one of two procedures that
you choose: unlever the beta of each comparable and aggregate the unlevered betas, or aggregate
the levered betas and unlever the result at the sector D/E. Either way the unlevered beta is
relevered to the capital structure of the company being valued, with the formulas of
[`coc.beta_relever`](coc-beta-relever.md). The D/E of the comparables and of the target carry
the declarations of the capital structure.

Method version: 4. Version 4 requires `procedure` and the declarations
(`debt_to_equity_basis`, `capital_structure_reference`, `debt_definition`), adds the procedure
`aggregate_then_unlever`, accepts the D/E of a comparable as its debt and equity, and returns the
mean and median of the levered betas; with `unlever_each_then_aggregate` the numbers of version 3
are unchanged. See the
[migration](../reference/migration.md#declared-capital-structure-and-two-peer-beta-procedures).
Version 3 computes the leverage factors, the unlevered betas, the median and the relevered beta,
and adds the unlevered betas with the totals rule, each exactly and rounded once (issue #561; see
the [migration guide](../reference/migration.md#every-shown-value-exact-and-rounded-once)).
Version 2 changes the contract, not the numbers: `null` is read as not given and decimal strings
follow the number grammar published in the input schema. See the [migration from
0.1.0-alpha.1](../reference/migration.md).

## Formula

With `unlever_each_then_aggregate`:

$$
\beta_{U,i} = \frac{\beta_{L,i} + \beta_D\, k_i}{1 + k_i},
\qquad
\bar\beta_U = \operatorname{mean}\ \text{or}\ \operatorname{median}(\beta_{U,i})
$$

With `aggregate_then_unlever`:

$$
\beta_S = \operatorname{mean}\ \text{or}\ \operatorname{median}(\beta_{L,i}),
\qquad
\bar\beta_U = \frac{\beta_S + \beta_D\, k_s}{1 + k_s}
$$

and in both

$$
\beta_L = \bar\beta_U + (\bar\beta_U - \beta_D)\, k^{*}
$$

where $k_i = (1 - t_i)\,(D/E)_i$ (Hamada) or $(D/E)_i$ (Harris-Pringle) for comparable $i$,
$k_s$ is the same factor at the sector D/E and `sector_tax_rate`, and $k^{*}$ at the target D/E
and tax rate. The sector D/E is `aggregate`, $\sum D_i / \sum E_i$, or `median`, the median of
the $(D/E)_i$. For an even number of values a median is the mean of the two central values.
The D/E of a comparable given as `debt` and `equity` is $D_i / E_i$, computed exactly and
rounded once.

## Two procedures

The two procedures give different numbers: averaging and unlevering do not commute, so the
choice is an input, `procedure`, with no default, and is echoed in the conventions.

- **`aggregate_then_unlever`.** Damodaran averages the regression betas first and unlevers the
  average at the sector D/E, because "unlevering an erroneous regression beta is likely to
  compound the error" (*Investment Valuation*, chapter 8, printed p. 23); "I prefer to average
  first and then unlever" ("Ten Questions about Bottom-up Betas", question 5). The sector D/E
  is the median or the aggregate D/E of the comparables, as that page advises, and the tax
  rate is the analyst's (`sector_tax_rate`): "to be safe, go with a marginal tax rate" (the
  same question). With `aggregate`, every comparable gives its debt and equity.
- **`unlever_each_then_aggregate`.** A procedure Fairmark offers: each comparable is unlevered
  at its own D/E and tax rate, then the mean or median of the unlevered betas is taken. No
  source read states this order, so none is attributed to it here.

No source read ties the order to the basis of value. The D/E of each comparable should be at
market values (`debt_to_equity_basis` records the basis used), and its tax rate (procedure 1) is the analyst's choice of the marginal or the effective
rate. The amounts `debt` and `equity` of all comparables are in one currency and unit: no field
records it, and the engine cannot check it.

The worked example of Damodaran's chapter 8 (Vans Shoes, printed pp. 26 to 28) unlevers at the
simple mean of the comparables' D/E (Table 8.2, "Average (Simple)") with an effective tax rate.
Fairmark does not offer a simple mean of the D/E, because Damodaran's later advice on the Ten
Questions page is to use the median or the aggregate D/E, since outliers make simple averages
"go haywire" (question 5). That example therefore cannot be reproduced with version 4.

## Example

Five comparables unlevered one by one by Hamada; the median is relevered to D/E 0.5 at a 24% tax
rate. Then three comparables given as debt and equity, whose mean levered beta is unlevered at
the aggregate sector D/E.

```python
from decimal import Decimal

import fairmark as fm

declared = {
    "debt_to_equity_basis": "market_value",
    "capital_structure_reference": "target",
    "debt_definition": "gross",
}
peers = [
    {"name": "Peer A", "levered_beta": "1.15", "debt_to_equity": "0.40", "tax_rate": "0.24"},
    {"name": "Peer B", "levered_beta": "0.95", "debt_to_equity": "0.20", "tax_rate": "0.25"},
    {"name": "Peer C", "levered_beta": "1.30", "debt_to_equity": "0.75", "tax_rate": "0.21"},
    {"name": "Peer D", "levered_beta": "1.05", "debt_to_equity": "0.35", "tax_rate": "0.24"},
    {"name": "Peer E", "levered_beta": "0.88", "debt_to_equity": "0.10", "tax_rate": "0.28"},
]
r = fm.coc.beta_peers(
    peers,
    formula="hamada",
    statistic="median",
    procedure="unlever_each_then_aggregate",
    target_debt_to_equity="0.5",
    target_tax_rate="0.24",
    **declared,
)
# Median is Peer B: 0.95 / (1 + 0.75 × 0.2) = 0.95 / 1.15; relevered × (1 + 0.76 × 0.5)
assert r.median_unlevered_beta == Decimal("0.8260869565217391304347826087")
assert r.mean_unlevered_beta == Decimal("0.8349189472537530893029774557")
assert r.relevered_beta == Decimal("1.14")
assert r.median_levered_beta == Decimal("1.05")
assert r.sector_debt_to_equity is None

sector = fm.coc.beta_peers(
    [
        {"name": "Peer A", "levered_beta": "1.2", "debt": "40", "equity": "100"},
        {"name": "Peer B", "levered_beta": "0.9", "debt": "5", "equity": "50"},
        {"name": "Peer C", "levered_beta": "1.8", "debt": "150", "equity": "250"},
    ],
    formula="hamada",
    statistic="mean",
    procedure="aggregate_then_unlever",
    sector_debt_to_equity_measure="aggregate",
    sector_tax_rate="0.25",
    target_debt_to_equity="0.5",
    target_tax_rate="0.25",
    **declared,
)
# Sector D/E 195 / 400 = 0.4875; mean levered beta 1.3 unlevered: 1.3 / (1 + 0.75 × 0.4875)
assert sector.sector_debt_to_equity == Decimal("0.4875")
assert sector.selected_unlevered_beta == Decimal("0.9519450800915331807780320366")
assert sector.relevered_beta == Decimal("1.3089244851258581235697940503")
assert sector.unlevered_betas is None
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `peers` | Comparables, at least one: `name`, `levered_beta`, either `debt_to_equity` (not negative) or `debt` (zero or more) and `equity` (above zero), amounts in one currency and unit, and `tax_rate` (from 0 to below 1) with `unlever_each_then_aggregate` only; `name` is used in the audit trail only | required |
| `formula` | `hamada` or `harris_pringle`, used both to unlever and to relever | required |
| `statistic` | `mean` or `median`: of the unlevered betas with `unlever_each_then_aggregate`, of the levered betas with `aggregate_then_unlever` | required |
| `procedure` | `unlever_each_then_aggregate` or `aggregate_then_unlever` | required |
| `sector_debt_to_equity_measure` | `aggregate` (sum of debt over sum of equity) or `median` (of the D/E); with `aggregate_then_unlever` only | required with `aggregate_then_unlever` |
| `sector_tax_rate` | Tax rate to unlever the sector beta, decimal fraction from 0 to below 1; with `aggregate_then_unlever` only | required with `aggregate_then_unlever` |
| `target_debt_to_equity` | D/E of the company being valued, decimal, not negative | required |
| `target_tax_rate` | Tax rate of the company being valued, decimal fraction from 0 to below 1 | required |
| `debt_beta` | Beta of debt, dimensionless, applied to comparables and target | `0` (risk-free debt) |
| `debt_to_equity_basis` | `market_value` or `book_value`, one basis for the comparables and the target | required |
| `debt_to_equity_basis_justification` | The convention that prescribes book values; required with `book_value`, refused with `market_value` | none |
| `capital_structure_reference` | The structure `target_debt_to_equity` describes: `current`, `target`, `industry`, `planned_by_buyer`, `implied_by_valuation` or `prescribed` | required |
| `prescribed_reference` | The rule or contract clause that fixes the structure; required with `prescribed`, refused with any other reference | none |
| `debt_definition` | `gross` or `net`, the same for the comparables, the target and the bridge to equity | required |

A default applied to a field not given is listed in `meta.defaults_applied` and reported
first in `explain.conventions` (see [audit trail](../concepts/audit-trail.md)).

A field of the other procedure is refused (`FM-E001`, reason `requires`), never ignored. The
declarations are those of [`coc.wacc`](coc-wacc.md#declared-capital-structure); they change no
number.

## Outputs

| Field | Meaning |
| --- | --- |
| `unlevered_betas` | Unlevered beta of each comparable, in input order; `null` with `aggregate_then_unlever` |
| `mean_unlevered_beta` | Arithmetic mean of the unlevered betas; `null` with `aggregate_then_unlever` |
| `median_unlevered_beta` | Median of the unlevered betas; `null` with `aggregate_then_unlever` |
| `mean_levered_beta` | Arithmetic mean of the levered betas, in both procedures |
| `median_levered_beta` | Median of the levered betas, in both procedures |
| `sector_debt_to_equity` | The sector D/E; `null` with `unlever_each_then_aggregate` |
| `selected_unlevered_beta` | The unlevered beta selected: the statistic of the unlevered betas, or the statistic of the levered betas unlevered at the sector D/E |
| `relevered_beta` | Selected unlevered beta relevered to the target structure |

Both statistics are always returned, so the effect of the choice is visible. An output of the
other procedure is `null` and listed in `diagnostics.not_computed` with the reason code
`not_applicable`. The steps show the D/E of each comparable given as amounts, each comparable by
name (procedure 1) or the sums and the sector D/E (procedure 2), the statistics and the
relevered beta.

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Procedure | `unlever_each_then_aggregate`, `aggregate_then_unlever` | none: must be chosen |
| Formula | Hamada, Harris-Pringle | none: must be chosen |
| Statistic | mean, median (mean of the two central values for an even count) | none: must be chosen |
| Sector D/E (procedure 2) | aggregate, median | none: must be chosen |
| Sector tax rate (procedure 2) | input | none: must be given |
| Debt beta | any value | 0, risk-free debt |
| Basis, capital structure reference, debt definition | as in [`coc.wacc`](coc-wacc.md#declared-capital-structure) | none: must be declared; change no number |
| Closed formulas and totals | each computed exactly from the values its step writes and rounded once, half to even (issue #561) | fixed |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | `peers` is empty; a D/E or a debt is negative, or an equity is not above zero; a tax rate is outside 0 to below 1; a comparable gives both forms of its D/E (`conflict`) or neither (`missing`); a field the procedure needs is missing, or a field of the other procedure is given (`requires`); `aggregate` with a comparable given as D/E only; a declaration is missing, not one of its values, or given with a companion the declaration does not use; an option is not one of the listed ones; or a field is missing or unknown |
| `FM-E008` | Arithmetic overflow (inputs far outside a realistic range) |

## Accuracy

Every D/E, leverage factor, unlevered beta, mean, median and the relevered beta are each
computed exactly from the values their steps write and rounded once, half to even; the sums of
the betas, of debt and of equity follow the totals rule. The golden cases of
`aggregate_then_unlever` are checked exactly (tolerance 0).

## Verified against

- Golden cases in `tests/golden/coc.beta_peers/`: for procedure 1, the closed form per
  comparable written out in the file, confirmed by an independent 50-digit computation; for
  procedure 2, three cases derived by hand in the spec (SPEC-0003, AC17) and re-derived with
  Python `fractions` by `scripts/reference_coc.py`, which also compares 150 seeded random inputs
  exactly (`python/tests/test_reference_coc.py`).
- The Hamada and Harris-Pringle formulas in their commonly published form.
