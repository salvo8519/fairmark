# From financial statements to valuation inputs

Most valuation inputs come from a company's financial statements. In Italy a private company
files them in the statutory layouts of the Civil Code (art. 2424 and 2425, abridged art.
2435-bis); a bank or an analyst often holds them already reclassified. The methods of Fairmark
do not read statements directly: they take amounts with a defined meaning, such as an operating
profit, a net financial position or a change in working capital. One method,
[`statements.reorganise`](../methods/statements-reorganise.md), turns the statements into those
amounts, so that no figure is copied or recomputed by hand between a filing and a valuation.

## One reorganisation, many consumers

`statements.reorganise` reads each financial year in one of two forms:

- **statutory**: the aggregates of the statutory layouts, as filed;
- **reclassified**: totals already reorganised, for example from a bank's credit file; or a
  few of them, when that is all the analyst has.

Every amount is optional. What the inputs allow is computed; what they do not allow is `null`
and listed in `diagnostics.not_computed` with the inputs that would make it computable. A
missing amount is never taken as zero, and every relation between totals given is checked
exactly.

The result returns, per year, the balance sheet reorganised into what the business uses
(operating fixed assets, operating working capital, operating provisions: invested capital),
what it holds outside its business (non-operating assets) and how it is financed (equity,
quasi-equity items, the net financial position, debt-like items); the income statement by
nature reorganised into its layers, from value of production to net income; and the current
and non-current amounts. Between consecutive years it returns the exact changes of the balance
sheet amounts.

| Output of `statements.reorganise` | Input of |
| --- | --- |
| `net_financial_position.position`, `non_operating_assets`, `debt_like_items` | the equity bridge of [`dcf.fcff`](../methods/dcf-fcff.md) |
| `operating_profit`, `depreciation_and_amortisation` of a year | `ebit` and `depreciation_and_amortisation` of [`dcf.free_cash_flows`](../methods/dcf-free-cash-flows.md) |
| `changes[p].change_in_operating_working_capital` | `change_in_net_working_capital` of `dcf.free_cash_flows` for the later year of the pair |
| `current_non_current` | [`ratios.liquidity`](../methods/ratios-liquidity.md) and [`ratios.capital_structure`](../methods/ratios-capital-structure.md) |
| `revenue`, `ebitda` with `ebitda_definition`, `net_income`, `invested_capital` | [`ratios.profitability`](../methods/ratios-profitability.md) |
| `profit_before_financing_and_taxes`, `interest_and_other_financial_charges` | [`ratios.debt_service`](../methods/ratios-debt-service.md) |

Each output keeps its meaning and its sign in the method that takes it: a change in operating
working capital is positive for an increase in both places, and a net financial position is
positive for net debt.

## Choices are the analyst's

A reorganisation needs judgement: whether financial fixed assets serve the business, whether
shareholder loans are debt or quasi-equity, how much cash the business needs to operate. The
method never guesses them. Choices that the statutory layout cannot settle are required
treatments; adjustments move an amount with a label and a reason. Every destination, default
and adjustment is reported, in `assignments`, `adjustments_applied`, `meta.defaults_applied`
and `explain.conventions`, so a reviewer reads in the result how each amount was placed.

## From one year to several

With several years, each year is dated and the years may be given in any order; the result
returns them in chronological order. Treatments are stated once for all years; adjustments are
given per year. The changes between consecutive years are computed from the amounts each year
returns, so they include every treatment and adjustment of each year, and a convention states
when two years differ in form, layout or choices. Capital expenditure is not estimated from
these changes: disposals, write-downs and revaluations are not in the aggregates.
