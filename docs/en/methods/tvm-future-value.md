# Future value (`tvm.future_value`)

Returns the value at the end of $n$ periods of a present amount and of a level series of
periodic payments, at a rate per period, with payments at the end of each period (ordinary) or
at the beginning (due). Use it for savings plans, sinking funds or the balance of a deposit
with regular withdrawals.

Method version: 3. Version 3 computes the future value as one expression of the inputs,
exactly, rounded once: a result that fits the decimal range is returned even when an
intermediate power or product does not, a value that is a terminating decimal comes out
exactly, and results can move in their last digits, towards the exact value, in particular at
negative rates. A result beyond the decimal range names the inputs to change. Version 2
changes the contract, not the numbers: `null` is read as not given,
decimal strings follow the number grammar published in the input schema and it marks the amount
fields with `x-fairmark-unit`. See the [migration from 0.1.0-alpha.1](../reference/migration.md).

## Formula

$$
FV = PV\,(1 + r)^{n} + A\,\frac{(1 + r)^{n} - 1}{r}\,\times
\begin{cases}
1 & \text{ordinary} \\
(1 + r) & \text{due}
\end{cases}
\qquad
FV = PV + n\,A \text{ when } r = 0
$$

where $PV$ is the present amount and $A$ the level payment of every period.
The engine evaluates the whole expression exactly, with the accumulation of
[`tvm.annuity`](tvm-annuity.md), so the two methods share one implementation. The explain shows
it as one step with the numbers substituted, one term for each amount given, for example
`1000 × (1 + 0.05)^3 + 50 × [(1 + 0.05)^3 − 1] / 0.05 × (1 + 0.05)`.

**Sign convention.** Amounts of the same sign accumulate in the same direction; a negative
amount is a withdrawal. This differs from the cash-flow sign convention of spreadsheets, where
a deposit is negative and the future value comes out positive.

The rate is per period, as in [`tvm.annuity`](tvm-annuity.md). For an annual rate, convert it
first with [`rates.convert`](rates-convert.md) and divide by the periods per year.

## Example

The ECMA-376 worked examples, with the signs of this convention:

```python
from decimal import Decimal

import fairmark as fm

savings = fm.tvm.future_value("0.01", 12, payment=1000, timing="ordinary")
assert round(savings.future_value, 2) == Decimal("12682.50")

plan = fm.tvm.future_value("0.005", 10, present_value=500, payment=200, timing="due")
assert round(plan.future_value, 2) == Decimal("2581.40")

# 10,000 deposited, 24 withdrawals of 500 at 0.4% a period: the deposit is overdrawn.
overdrawn = fm.tvm.future_value("0.004", 24, present_value=10000, payment=-500, timing="ordinary")
assert overdrawn.future_value < 0
print(overdrawn.conventions[1])  # sign convention: amounts of the same sign accumulate ...
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `present_value` | Amount at $t = 0$, currency units | `0` (at least one of the two amounts) |
| `payment` | Level payment of every period, currency units | `0` (at least one of the two amounts) |
| `rate` | Rate per period, decimal fraction, greater than −1 | required |
| `periods` | Number of periods, from 1 to 10000 | required |
| `timing` | `ordinary` (end of each period) or `due` (beginning of each period) | required |

## Outputs

| Field | Meaning |
| --- | --- |
| `future_value` | Value at $t = n$ of the present amount and of the payments |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Timing | ordinary, due | none: must be chosen |
| Sign | same sign accumulates, negative is a withdrawal | fixed |
| Present value, payment | any amount | 0 each, listed in `meta.defaults_applied`; not both omitted |
| Rate zero | limit $PV + n\,A$, shown as a separate step | applied when $r = 0$ |
| Date of the future value | $t = n$ for both timings | fixed |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | Both `present_value` and `payment` omitted, `periods` 0 or above 10000, or a field missing or unknown |
| `FM-E003` | The rate is −100% or lower |
| `FM-E008` | The future value exceeds the decimal range, about $7.9 \times 10^{28}$: at `/periods`, with `reason` `range`, the other inputs given (`/rate`, `/present_value`, `/payment`) in `pointers`, the limit in `expected` and a `fix` that names them; or a rate so large that $1 + r$ exceeds the decimal range, at `/rate` |

## Accuracy

The future value is the correctly rounded value of its expression, at most half a unit of the
last digit from the exact value
([precision of computed values](../concepts/determinism.md#precision-of-computed-values)).
Only the size of the result limits it: a payment of $10^{-6}$ at 1% over 6,600 periods returns
about $3.3 \times 10^{24}$, and a present value of 1 at 93% over 100 periods about
$3.6 \times 10^{28}$. Measured against an independent 50-digit reference on 300 seeded outputs
at negative rates from −0.95 to −0.0001, the largest relative error is $5.99 \times 10^{-29}$
of the value, the size of half a unit of the last digit. The golden cases are checked to
$10^{-20}$.

## Verified against

- Golden cases in `tests/golden/tvm.future_value/`: the ECMA-376 worked examples of the future
  value function and an independent 50-digit reference (`scripts/reference_loans.py`).
- The future value function of `numpy_financial` on random inputs, both timings, with the
  signs reversed.
