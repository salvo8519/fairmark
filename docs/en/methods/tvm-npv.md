# Net present value (`tvm.npv`)

Discounts a periodic cash flow series to $t = 0$ at one rate per period. For flows on calendar
dates use [`tvm.xnpv`](tvm-xnpv.md); for a different rate in each period or mid-period timing
use [`tvm.present_value`](tvm-present-value.md).

Method version: 5. Version 5 writes the step of the net present value with its terms, the
present values substituted (for −1000, 300, 400 at 10%:
`-1000 + 272.72727272727272727272727273 + 330.57851239669421487603305785`), and computes
the net present value as the exact sum of the present values shown, rounded once (the totals
rule), which one line of `explain.conventions` states: it can move in its last digits from
version 4, which added the present values one at a time in decimal arithmetic, and a partial
sum beyond the decimal range is no longer an error when the total fits. No input or output
field changes. Version 4 divides each flow by its compounding factor $(1 + r)^t$, computed
exactly and rounded once, instead of multiplying it by a rounded discount factor: results can
move in their last digits, towards the exact value, at long horizons and at negative rates. A
value beyond the decimal range is refused at the flow that drives it. Version 3 changes the
contract, not the numbers: `null` is read as not given,
decimal strings follow the number grammar published in the input schema and it marks the amount
fields with `x-fairmark-unit`. See the [migration from 0.1.0-alpha.1](../reference/migration.md).
Version 2 computes discount factors for negative rates from the reciprocal
of $1 + r$; only the last digits of results with negative rates differ from version 1.

## Formula

$$
NPV = \sum_{t=0}^{n} \frac{CF_t}{(1+r)^t}
$$

The first cash flow occurs at $t = 0$ and is not discounted. This differs from the
spreadsheet `NPV` function, which starts discounting from the first value.

## Example

```python
import fairmark as fm

r = fm.tvm.npv("0.07", [-5000, 1200, 1500, 1800, 2100])
print(r.npv)   # 503.0695432159...
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `rate` | Discount rate per period, decimal fraction | required |
| `cash_flows` | Cash flows, the first at $t = 0$ | required |

## Outputs

| Field | Meaning |
| --- | --- |
| `npv` | Net present value at $t = 0$ |
| `present_values` | Present value of each flow |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Value | Default |
| --- | --- | --- |
| Time origin | `cash_flows[0]` at $t = 0$, not discounted | fixed |
| Net present value | the totals rule: the exact sum of the present values shown, rounded once, half to even; adding them exactly and rounding once gives its digits | fixed (version 5) |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | A field is missing or unknown |
| `FM-E002` | `cash_flows` is empty |
| `FM-E003` | The rate is −100% or lower |
| `FM-E008` | A rate so large that $1 + r$ exceeds the decimal range (at `/rate`), or a present value or the sum beyond the decimal range, about $7.9 \times 10^{28}$ (at `/cash_flows/k` or `/cash_flows`, with `/rate` in `pointers`) |

## Accuracy

Each present value is the correctly rounded value of $CF_t / (1 + r)^t$: at most half a unit of
its last digit from the exact value, at every horizon and at negative rates, with no error that
grows with $t$ ([precision of computed
values](../concepts/determinism.md#precision-of-computed-values)).
The explain shows each division with the numbers substituted, for example
`1200 / (1 + 0.07)^1`. The net present value is the exact sum of the present values shown,
rounded once, and its step writes that sum with its terms: −1000, 1, 1, 1 at 10% give
−997.5131480090157776108189331, where adding the present values one at a time in decimal
arithmetic gave −997.5131480090157776108189332. A present value below the
decimal precision is 0, and its step says so. Measured against an independent 50-digit
reference: every present value of a seeded sample of horizons from 1 to 10,000 periods and
rates from −0.9 to 1 is the correctly rounded value, and so are the flows 0, 120, 135, 150,
160, 170 at 15% and five flows at −2%. The flows at 15% give the same digits as the value of
operations of [`dcf.fcff`](dcf-fcff.md) with the same flows.

## Verified against

- Golden case in `tests/golden/tvm.npv/`.
- Agrees with `numpy_financial.npv` and `pyxirr.npv`, which use the same time origin, and
  with the spreadsheet expression `NPV(r, CF_1, ..., CF_n) + CF_0` (Excel, LibreOffice).
