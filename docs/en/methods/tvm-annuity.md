# Annuity (`tvm.annuity`)

Returns the present value, the future value and the annuity factor of a series of $n$ periodic
payments, either level or growing at a constant rate, paid at the end of each period
(ordinary annuity) or at the beginning (annuity due). Use it for leases, instalment plans,
level royalties or any payment stream with a fixed number of periods.

Method version: 3. Version 3 computes the factor, the present value and the future value each
as one expression of the inputs, exactly, rounded once: the direct sum used close to $r = g$ is
removed, and results can move in their last digits, towards the exact value, in particular at
negative rates and with a rate close to the growth. `future_value` can be `null`: when it
exceeds the decimal range the present value and the factor are still returned (see
[Long horizons](#long-horizons)); a client that reads `future_value` must accept `null`.
Version 2 changes the contract, not the numbers: `null` is read as not given,
decimal strings follow the number grammar published in the input schema and it marks the amount
fields with `x-fairmark-unit`. See the [migration from 0.1.0-alpha.1](../reference/migration.md).

## Formula

The payment of period $k$ is $P (1 + g)^{k - 1}$. For an ordinary annuity (payments at
$t = 1, \ldots, n$):

$$
PV_{\text{ordinary}} =
\begin{cases}
P \, \dfrac{1 - \left(\dfrac{1 + g}{1 + r}\right)^{n}}{r - g} & r \ne g \\[2ex]
P \, \dfrac{n}{1 + r} & r = g
\end{cases}
$$

An annuity due (payments at $t = 0, \ldots, n - 1$) is worth one period more:

$$
PV_{\text{due}} = PV_{\text{ordinary}} \,(1 + r)
\qquad
FV = PV \,(1 + r)^{n}
$$

The factor is the present value of a first payment of 1. With $g = 0$ the ordinary formula is
the familiar $P \left[1 - (1 + r)^{-n}\right] / r$. The future value is computed as the value
at $t = n$ of the payments, $P \left[(1 + r)^n - (1 + g)^n\right] / (r - g)$ for an ordinary
annuity ($P \, n (1 + r)^{n - 1}$ when $r = g$; times $1 + r$ for an annuity due), which equals
$PV (1 + r)^n$.

Each of the three outputs is computed exactly from the inputs and rounded once, so the closed
form loses no digits when $r$ is close to $g$: at every gap other than zero the closed form
applies, and at $r = g$ the limit form.
## Example

A payment of 1,000 for 10 periods at 5%, ordinary and due, and a growing annuity of
20 payments starting at 1,000, growing at 3%, discounted at 8%:

```python
from decimal import Decimal

import fairmark as fm

ordinary = fm.tvm.annuity(1000, "0.05", 10, timing="ordinary")
due = fm.tvm.annuity(1000, "0.05", 10, timing="due")
growing = fm.tvm.annuity(1000, "0.08", 20, timing="ordinary", growth="0.03")

assert abs(ordinary.present_value - Decimal("7721.73492918481251282906")) < Decimal("1e-15")
assert abs(due.present_value - Decimal("8107.82167564405313847052")) < Decimal("1e-15")
assert abs(growing.present_value - Decimal("12250.04144458699209117333")) < Decimal("1e-15")
print(ordinary.conventions[0])
# default: `/growth` not given, set to "0": level payments: the payment does not grow unless
# a growth is given

# Limit case rate = growth: n P / (1 + r).
limit = fm.tvm.annuity(1000, "0.06", 15, timing="ordinary", growth="0.06")
assert round(limit.present_value, 20) == Decimal("14150.94339622641509433962")
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `payment` | First payment | required |
| `rate` | Discount rate per period, decimal fraction | required |
| `periods` | Number of payments, from 1 to 10000 | required |
| `growth` | Growth of the payment per period, decimal fraction, greater than −1 | `0` (level annuity) |
| `timing` | `ordinary` (end of each period) or `due` (beginning of each period) | required |

## Outputs

| Field | Meaning |
| --- | --- |
| `present_value` | Present value at $t = 0$ |
| `future_value` | Value at $t = n$ of the same payments, equal to present value $\times (1 + r)^n$; `null` when it exceeds the decimal range (see [Long horizons](#long-horizons)) |
| `factor` | Present value of a first payment of 1 |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Timing | ordinary, due | none: must be chosen |
| Growth | any rate above −100% | 0, listed in `meta.defaults_applied` |
| Rate equal to growth | limit $n / (1 + r)$, shown as a separate step | applied when $r = g$ |
| Future value date | $t = n$ for both timings | fixed |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | `periods` is 0 or above 10000, `growth` is −100% or lower, or a field is missing or unknown |
| `FM-E003` | The rate is −100% or lower |
| `FM-E008` | The present value or the factor exceeds the decimal range, about $7.9 \times 10^{28}$: at `/periods`, with `reason` `range`, the other inputs given that set the size (`/rate`, `/growth`, `/payment`) in `pointers`, the limit in `expected` and a `fix` that names them; or a rate so large that $1 + r$ exceeds the decimal range, at `/rate`. A future value beyond the range is not an error (see [Long horizons](#long-horizons)) |

## Accuracy

The factor, the present value and the future value are each the correctly rounded value of
their expression, at most half a unit of the last digit from the exact value, whatever the
horizon, the sign of the rate and the gap between $r$ and $g$
([precision of computed values](../concepts/determinism.md#precision-of-computed-values)). An
intermediate power or product never limits the result: only the size of the output does.
Measured against an independent 50-digit reference on seeded samples, the largest relative
error is $6.14 \times 10^{-29}$ of the value on 327 outputs at negative rates from −0.9 to
−0.0001, and $5.81 \times 10^{-29}$ on 780 outputs with the rate within $10^{-9}$ to $10^{-3}$
of the growth: the size of half a unit of the last digit of a decimal. The golden cases are
checked to $10^{-19}$.

The annuity factor (the present value of a flow of 1 per period, growing at $g$) is shared
with [`tv.limited_horizon`](tv-limited-horizon.md), which multiplies it by the flow and does
not compute the future value: its range of periods is therefore not limited by the future
value at $t = n$.

### Long horizons

At long horizons the future value can exceed the decimal range (about $7.9 \times 10^{28}$)
while the present value and the factor fit: a payment of 100 at 5% per period, for example,
has a future value beyond the range above 1,208 periods with ordinary timing. The method then
returns the present value and the factor, and reports the future value as not computed:

- `future_value` is `null`, never 0;
- `diagnostics.not_computed` holds one entry at `/value/future_value` with the reason code
  `out_of_range`, a reason that names the limit, empty `missing_any_of` and `permitted`, and
  `inputs_to_change_pointers` `["/periods", "/rate", "/payment"]`, or
  `["/periods", "/rate", "/growth", "/payment"]` when `growth` is given (a lower growth also
  brings the value into the range; a growth left to its default is not named);
- `explain.conventions` adds the line "future value at t = n not computed: it exceeds the
  decimal range (about 7.9 × 10^28); fewer periods, a lower rate or a smaller payment bring it
  into the range".

```python
import fairmark as fm

long = fm.tvm.annuity(100, "0.05", 1300, timing="ordinary")
print(long.present_value)  # 1999.9999999999999999999999994
print(long.future_value)  # None
print(long.not_computed[0]["inputs_to_change_pointers"])  # ['/periods', '/rate', '/payment']
```

An agent reads the entry, reports the present value and the factor, says that the future value
exceeds what a decimal holds, and names the inputs to change. When the present value or the
factor itself exceeds the range the call is refused with `FM-E008` at `/periods` (see
[Errors](#errors)).

When $((1 + g)/(1 + r))^n$ falls below the decimal precision, its step shows 0, its limit, and
says so; the factor and the present value are still computed from the exact power.

## Verified against

- Golden cases in `tests/golden/tvm.annuity/`, from an independent 50-digit computation
  (`scripts/reference_time.py`).
- Level annuities agree with the spreadsheet `PV` and `FV` functions (Excel, LibreOffice) and
  with `numpy_financial.pv` and `numpy_financial.fv`, ordinary and due.
