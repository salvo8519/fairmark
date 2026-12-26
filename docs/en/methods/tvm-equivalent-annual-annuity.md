# Equivalent annual annuity (`tvm.equivalent_annual_annuity`)

Returns the equivalent annual annuity of a series: the level payment at the end of each period,
over the life of the series, whose present value equals its NPV. It compares projects of
different lives in one number per period, the same ranking as repeating each project until the
lives meet (the replacement chain). "Annual" names the period of the flows: a year when the
periods are years.

Method version: 1. The method is in preview (status `preview`).

## Formula

For flows $CF_0, \ldots, CF_n$ with the first at $t = 0$ and a rate $r$ per period, the life $n$
is the number of flows after $t = 0$, trailing zero flows included:

$$
NPV = \sum_{t=0}^{n} \frac{CF_t}{(1 + r)^t}
\qquad
AF = \frac{1 - (1 + r)^{-n}}{r} \;(AF = n \text{ when } r = 0)
\qquad
EAA = \frac{NPV}{AF}
$$

The NPV is that of [`tvm.npv`](tvm-npv.md), the exact sum of the present values shown rounded
once (the totals rule), and the annuity factor the ordinary `factor` of
[`tvm.annuity`](tvm-annuity.md). `explain` shows each present value, the NPV with its terms,
the factor and the quotient with their numbers; at $r = 0$ the step is $NPV / n$.

## Example

```python
from decimal import Decimal

import fairmark as fm

r = fm.tvm.equivalent_annual_annuity("0.10", [-1000, 300, 400, 500, 200])
assert r.life_periods == 4
assert abs(r.equivalent_annual_annuity - Decimal("36.45765998707175177763413058")) < Decimal("1e-20")

# A life of 3 against a life of 5 at the same rate: the higher EAA ranks first.
short = fm.tvm.equivalent_annual_annuity("0.10", [-1000, 500, 500, 500])
long = fm.tvm.equivalent_annual_annuity("0.10", [-1500, 450, 450, 450, 450, 450])
assert short.equivalent_annual_annuity > long.equivalent_annual_annuity
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `rate` | Discount rate per period, decimal fraction, greater than −1 | required |
| `cash_flows` | Cash flows of periods 0 to n, from 2 to 10,001 of them; the first at $t = 0$ | required |

## Outputs

| Field | Meaning |
| --- | --- |
| `equivalent_annual_annuity` | $NPV / AF$, in currency units per period |
| `npv` | Net present value, the `npv` of `tvm.npv`, digit for digit |
| `annuity_factor` | $AF$, the ordinary `factor` of `tvm.annuity` for a payment of 1 over $n$ periods |
| `life_periods` | $n$, the number of flows after $t = 0$ |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Value | Default |
| --- | --- | --- |
| Time origin | `cash_flows[0]` at $t = 0$, not discounted | fixed |
| Annuity | ordinary: payments at the end of each period | fixed |
| Period | "annual" names the period of the flows | fixed |
| Life | the number of flows after $t = 0$, trailing zero flows included | fixed |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | Fewer than two flows, or more than 10,001 (a life above the 10,000 periods of the annuity factor), `reason` `length`; a field missing or unknown |
| `FM-E002` | `cash_flows` is empty |
| `FM-E003` | `rate` is −100% or lower |
| `FM-E008` | A value beyond the decimal range, about $7.9 \times 10^{28}$, the message naming it: a present value of a flow (at `/cash_flows/k`) or the net present value (at `/cash_flows`), with `/rate` in `pointers`; the annuity factor (at `/rate`, with `/cash_flows`); the equivalent annual annuity (at `/cash_flows`, with `/rate`) |

## Accuracy

The NPV is that of `tvm.npv` and the annuity factor the correctly rounded value of its
expression, the one of `tvm.annuity`; the annuity is one division of the two values shown,
rounded once ([precision of computed values](../concepts/determinism.md#precision-of-computed-values)).
The golden cases are checked to $10^{-20}$.

## Verified against

- The 50-digit reference `scripts/reference_capital_budgeting.py` (Python `decimal`, written
  from SPEC-0016 and committed with the engine), which sums the
  annuity factor term by term and builds the replacement chain of the two projects over 15
  periods.
- `-numpy_financial.pmt(0.1, 4, npv)` within $10^{-9}$.
- The NPV chained with `tvm.npv` and the factor with `tvm.annuity`, digit for digit.

## Sources

The formulas of SPEC-0016, the 50-digit reference of the spec and the independent reference of the numerical audit. The full list, with editions, sections and status, is in [SPEC-0016](https://github.com/salvo8519/fairmark/blob/main/specs/0016-capital-budgeting-indicators/spec.md#sources); the source of each golden case is in [`tests/golden/tvm.equivalent_annual_annuity/`](https://github.com/salvo8519/fairmark/tree/main/tests/golden/tvm.equivalent_annual_annuity).
