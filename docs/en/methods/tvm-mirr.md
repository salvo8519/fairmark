# Modified internal rate of return (`tvm.mirr`)

Returns the modified internal rate of return of a periodic cash flow series: the rate that
grows the present value of the outflows, financed at a finance rate, into the future value of
the inflows, reinvested at a reinvestment rate. Unlike the IRR, it states explicitly the rates
at which money is borrowed and reinvested, and it always has a single value. The definition is
that of the spreadsheet `MIRR` function.

Method version: 4. Version 4 takes the $n$-th root of the quotient of the two sums before their
rounding, not of the sums shown: a present value that keeps only a few significant digits after
its rounding (a very high finance rate, a long horizon) no longer takes digits from the rate,
and a sum below the decimal precision, shown as 0, still gives the rate instead of an error. A
rate below the precision is 0 and says so; only a rate that no decimal holds is an error.
`pv_negative_flows` and `fv_positive_flows` are the exact sums rounded once, the correctly
rounded values, where version 3 showed the decimal sums of the values shown: they can move by
one unit of their last digit.
Version 3 computes each discounted and each compounded flow from its exact
compounding factor, rounded once, and the $n$-th root from the exact quotient of the two sums,
rounded once; results can move in their last digits, towards the exact value. A value beyond
the decimal range names the flow or the rates to change. Version 2 changes the contract, not
the numbers: `null` is read as not given,
decimal strings follow the number grammar published in the input schema and it marks the amount
fields with `x-fairmark-unit`. See the [migration from 0.1.0-alpha.1](../reference/migration.md).

## Formula

For flows $CF_0, \ldots, CF_n$ with the first at $t = 0$:

$$
PV^{-} = \sum_{CF_t < 0} \frac{CF_t}{(1 + r_{\text{fin}})^{t}}
\qquad
FV^{+} = \sum_{CF_t > 0} CF_t \,(1 + r_{\text{re}})^{\,n - t}
$$

$$
MIRR = \left(\frac{FV^{+}}{-PV^{-}}\right)^{1/n} - 1
$$

where $r_{\text{fin}}$ is the finance rate and $r_{\text{re}}$ the reinvestment rate, both per
period. `explain` shows one step for each non-zero flow, with its discounted or compounded
value, and the two sums with every term written out.

## Example

An investment of 120,000 followed by five years of income, financed at 10% and reinvested at
12%. The published values are 12.6094%; for the first three years only, −4.8045%; with
reinvestment at 14%, 13.4759%.

```python
from decimal import Decimal

import fairmark as fm

flows = [-120000, 39000, 30000, 21000, 37000, 46000]

r = fm.tvm.mirr(flows, finance_rate="0.10", reinvest_rate="0.12")
assert round(r.mirr, 6) == Decimal("0.126094")
assert abs(r.mirr - Decimal("0.12609413036590514583")) < Decimal("1e-15")
print(r.pv_negative_flows)  # -120000
print(r.fv_positive_flows)  # 217297.49504

three_years = fm.tvm.mirr(flows[:4], finance_rate="0.10", reinvest_rate="0.12")
assert round(three_years.mirr, 6) == Decimal("-0.048045")

reinvest_14 = fm.tvm.mirr(flows, finance_rate="0.10", reinvest_rate="0.14")
assert round(reinvest_14.mirr, 6) == Decimal("0.134759")
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `cash_flows` | Periodic cash flows, the first at $t = 0$; at least two, with at least one positive and one negative | required |
| `finance_rate` | Rate paid on the money invested (applied to negative flows), decimal fraction per period | required |
| `reinvest_rate` | Rate earned on reinvested positive flows, decimal fraction per period | required |

## Outputs

| Field | Meaning |
| --- | --- |
| `mirr` | Modified internal rate of return per period, decimal fraction |
| `pv_negative_flows` | Present value at $t = 0$ of the negative flows, at the finance rate |
| `fv_positive_flows` | Value at $t = n$ of the positive flows, at the reinvestment rate |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Value | Default |
| --- | --- | --- |
| Time origin | `cash_flows[0]` at $t = 0$, as in [`tvm.npv`](tvm-npv.md) | fixed |
| Negative flows | discounted to $t = 0$ at the finance rate | fixed |
| Positive flows | compounded to $t = n$ at the reinvestment rate | fixed |
| Finance and reinvestment rates | required inputs | none |
| Growth | $FV^{+} / -PV^{-}$ from the sums before their rounding, never from the sums shown; the rate rounded once. The step of the rate writes the sums shown when the root of their quotient gives the rate within one unit of its last digit; otherwise it writes $FV^{+}$ and $-PV^{-}$ and its label says that it takes the exact sums, so every step can be recomputed from what it writes | fixed (version 4) |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | Fewer than two cash flows, or a field is missing or unknown |
| `FM-E003` | `finance_rate` or `reinvest_rate` is −100% or lower; both are checked before any calculation, and the message names the field |
| `FM-E006` | `cash_flows` has no positive or no negative amount |
| `FM-E008` | A rate so large that $1 + r$ exceeds the decimal range (at the rate), a discounted or compounded flow beyond the decimal range, about $7.9 \times 10^{28}$ (at `/cash_flows/k`, with its rate in `pointers`), a sum beyond it (at `/cash_flows`), or the rate beyond it (at `/cash_flows`, with both rates in `pointers`, the message naming the modified internal rate of return). A value below the decimal precision is never this error: it is 0, marked in `explain` |

## Accuracy

Each discounted and each compounded flow is the correctly rounded value of
$CF_t / (1 + r_{\text{fin}})^t$ or $CF_t (1 + r_{\text{re}})^{n - t}$, and the two sums shown are
the exact sums rounded once, the correctly rounded values: the terms are added at 256 bits with
a proven error bound, and the exact sum is computed when that bound does not decide the
rounding. The rate is $(FV^{+} / -PV^{-})^{1/n} - 1$ from the quotient
of the two sums before their rounding: each value held at 256 bits with a proven error bound,
summed by sign, the quotient within $2^{-196}$ of the exact one; the root is computed at 256 bits
with a fixed number of terms and rounded once: within one unit of its last digit
([precision of computed values](../concepts/determinism.md#precision-of-computed-values)).
The golden cases are checked to $10^{-19}$.

## Verified against

- Published examples: ECMA-376 / Excel `MIRR` examples, 12.6094%, −4.8045% and 13.4759%.
- Agrees with the `MIRR` function of Excel and LibreOffice, `numpy_financial.mirr` and
  `pyxirr.mirr`.
