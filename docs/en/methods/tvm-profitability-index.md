# Profitability index (`tvm.profitability_index`)

Returns the profitability index of an investment: the present value of the flows after
$t = 0$ divided by the initial investment at $t = 0$. An index above 1 means that each unit
invested returns more than one unit of present value; it ranks projects of different sizes. The
NPV of the same series is returned beside it, the same number as [`tvm.npv`](tvm-npv.md).

Method version: 1. The method is in preview (status `preview`).

## Formula

For flows $CF_0, \ldots, CF_n$ with the first at $t = 0$ and a rate $r$ per period:

$$
PV_{1..n} = \sum_{t=1}^{n} \frac{CF_t}{(1 + r)^t}
\qquad
I_0 = -CF_0
\qquad
PI = \frac{PV_{1..n}}{I_0}
$$

and $NPV = \sum_{t=0}^{n} CF_t / (1 + r)^t$. Later flows of either sign enter $PV_{1..n}$ with
their sign. `explain` shows each present value as a division, each sum (the NPV and $PV_{1..n}$)
with its terms, the investment and the quotient with their numbers.

## Example

```python
from decimal import Decimal

import fairmark as fm

r = fm.tvm.profitability_index("0.10", [-1000, 300, 400, 500, 200])
print(r.pv_future_flows)  # 1115.565876647769961068233044
assert r.initial_investment == 1000
assert abs(r.profitability_index - Decimal("1.1155658766477699610682330442")) < Decimal("1e-25")
assert r.npv == fm.tvm.npv("0.10", [-1000, 300, 400, 500, 200]).npv
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `rate` | Discount rate per period, decimal fraction, greater than −1 | required |
| `cash_flows` | Cash flows of periods 0 to n, at least two; the first, at $t = 0$, is the initial investment, a negative amount | required |

## Outputs

| Field | Meaning |
| --- | --- |
| `profitability_index` | $PV_{1..n} / I_0$, a multiple |
| `pv_future_flows` | $PV_{1..n}$, in currency units |
| `initial_investment` | $I_0 = -CF_0$, a positive amount |
| `npv` | Net present value, the `npv` of [`tvm.npv`](tvm-npv.md), digit for digit |
| `present_values` | Each $CF_t / (1 + r)^t$, as `tvm.npv` returns them |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Value | Default |
| --- | --- | --- |
| Time origin | `cash_flows[0]` at $t = 0$, not discounted | fixed |
| Index | present value of the flows after $t = 0$ over the initial investment; later outflows in the numerator with their sign | fixed |
| NPV | the decimal sum of every present value shown in the order of the flows, as `tvm.npv` adds them, each addition exact unless its sum needs more than 28 significant digits and then rounded by at most one unit in the last digit of that sum; $PV_{1..n}$ is the exact sum rounded once. So $\lvert NPV - (PV_{1..n} - I_0) \rvert$ is at most half a unit in the last digit of each present value shown after $t = 0$, plus one unit in the last digit of each partial sum of the NPV, plus half a unit in the last digit of $PV_{1..n}$: below $2n + 1$ units in the last digit of the largest of those values. With an investment much larger than the present values that follow it, that is many units in the last digit of $PV_{1..n}$ | fixed |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | `cash_flows[0]` is zero or positive (`reason` `sign`, at `/cash_flows/0`); fewer than two flows (`reason` `length`); a field missing or unknown |
| `FM-E002` | `cash_flows` is empty |
| `FM-E003` | `rate` is −100% or lower |
| `FM-E008` | A value beyond the decimal range, about $7.9 \times 10^{28}$, with `/rate` in `pointers`; the message names it: a present value of a flow (at `/cash_flows/k`), the net present value, the present value of the future flows or the profitability index (at `/cash_flows`) |

## Accuracy

Each present value is the correctly rounded value of $CF_t / (1 + r)^t$, the one of
`tvm.npv`; $PV_{1..n}$ is the exact sum rounded once, the correctly rounded value (the terms
added at 256 bits with a proven error bound, the exact sum where the bound does not decide),
the NPV the decimal sum of `tvm.npv`, within the bound of the NPV convention above, and the
index one division rounded once
([precision of computed values](../concepts/determinism.md#precision-of-computed-values)). The
golden cases are checked to $10^{-20}$.

## Verified against

- The 50-digit reference `scripts/reference_capital_budgeting.py` (Python `decimal`, written
  from SPEC-0016 and committed with the engine).
- The independent reference of the numerical audit of 2026-12-24, which confirms every golden
  case of the method.
- `numpy_financial.npv(0.1, [0, 300, 400, 500, 200]) / 1000` within $10^{-9}$.
- The NPV and every present value chained with `tvm.npv`, digit for digit.

## Sources

The formulas of SPEC-0016, the 50-digit reference of the spec and the independent reference of the numerical audit. The full list, with editions, sections and status, is in [SPEC-0016](https://github.com/salvo8519/fairmark/blob/main/specs/0016-capital-budgeting-indicators/spec.md#sources); the source of each golden case is in [`tests/golden/tvm.profitability_index/`](https://github.com/salvo8519/fairmark/tree/main/tests/golden/tvm.profitability_index).
