# Number of instalments (`loans.number_of_instalments`)

Returns how many instalments of a given amount repay a loan: the exact number of periods, the
whole number of instalments and the amount of the last instalment that brings the
outstanding balance exactly to zero. Use it when the borrower can afford a given instalment
and the question is how long the loan lasts.

Method version: 4. Version 4 computes the exact number of periods from the exact share of the
instalment left after the interest, with no quotient rounded first, and holds every amount owed of
the balance recurrence exactly, so the final instalment is the exact amount owed rounded once.
The number of instalments can change with it: 20,000 at 5% a period repaid by
1000.0000235424873127452507414 takes 360 instalments, the last of
1000.0000235424873127106412629, where version 3, which rounded every amount owed, gave 361 with a
last instalment of about $10^{-15}$. `FM-E021` is decided on the exact condition of the balance
recurrence (issue #561; see the [migration
guide](../reference/migration.md#every-shown-value-exact-and-rounded-once)). Since the
maintainer decisions of 2026-12-28 the number of instalments is decided with no tolerance,
from the exact first amount owed, and a residual within the effect of the roundings of the
inputs is added to the final instalment, the final adjustment of practice; a loan whose number
of instalments depends on the last digit of the instalment carries warning `FM-W022`. Version 3
computes each ratio $\ln(1 + x)/x$ with the logarithm of the engine's one implementation, at 256
bits and rounded once, instead of a series on decimals, and in advance divides the principal by
$1 + i$ exactly, rounded once: the exact number of periods can move in its last digits, towards
the exact value. A rate of form (a) that cannot be converted names the rate, and the principal one
period before the first instalment beyond the decimal range names the inputs to change. Version 2
changes the contract, not the numbers: `null` is read as not given, decimal strings follow the
number grammar published in the input schema and it marks the amount fields with `x-fairmark-unit`.
See the [migration from 0.1.0-alpha.1](../reference/migration.md).

## Formula

With the periodic rate $i$, the principal $P$ and the instalment $A$:

$$
n^* = \frac{-\ln\left(1 - \dfrac{i\,P'}{A}\right)}{\ln(1 + i)}
\qquad
P' =
\begin{cases}
P & \text{in arrears} \\
P / (1 + i) & \text{in advance}
\end{cases}
\qquad
n^* = \frac{P}{A} \text{ when } i = 0
$$

The number of instalments comes from the recurrence of the outstanding balance, the amount
owed on the payment date of each instalment, held exactly:

$$
b_1 = P\,(1 + i) \text{ (arrears) or } P \text{ (advance)}, \qquad
b_k = (b_{k-1} - A)(1 + i)
$$

The search starts at $\lceil n^* \rceil$ and finds the first instalment $N + 1$ whose amount
owed does not exceed $A$, with no tolerance. After $N$ full instalments the residual
$r = b_N - A$ is left. It is added to the final instalment, which is then instalment $N$, equal
to $A + r = b_N$, when it does not exceed the largest effect $B$ of the roundings made before
the recurrence (the final adjustment); otherwise there are $N + 1$ instalments and the final one
is $b_{N+1} \le A$. With $u = 1 + i$, $m = N$ in arrears and $N - 1$ in advance and
$s_N(x) = (x^N - 1)/(x - 1)$:

$$
B = h_A\,s_N(u) + P\big((u + h)^m - u^m\big) + (A + h_A)\big(s_N(u + h) - s_N(u)\big)
$$

$h_A$ is half a unit of the last decimal place of the instalment as given. $h$ bounds the
rounding of the periodic rate: 0 for a rate given; for a converted rate half a unit of its last
place, plus one unit of the last place of a nominal rate from a fractional power divided by
the instalments a year. $B$ is an upper bound, not an estimate: the residual of the instalment
that repays the loan exactly is zero, and $x^m$ and $s_N(x)$ are increasing and convex for
$x > 0$, so no instalment and rate within those roundings can move the residual by more
(SPEC-0009 R36 item 7). When $2(u + h)\,B$ is not smaller than $A - h_A$ the number of
instalments depends on the last digit of the instalment: nothing is added, the result is
$N + 1$ and $b_{N+1}$, and warning `FM-W022` says so. Below that threshold an instalment of
[`loans.instalment`](loans-instalment.md), rounded at any number of decimal places, gives back
its number of instalments.

The periodic rate is derived as in [`loans.instalment`](loans-instalment.md): an annual
borrowing rate with its compounding and payment frequency, or a periodic rate.

## Example

A loan of 3,000 at 2% a quarter repaid by quarterly instalments of 800 needs four
instalments, the last one lower than the others:

```python
from decimal import Decimal

import fairmark as fm

term = fm.loans.number_of_instalments(3000, 800, periodic_rate="0.02", timing="ordinary")
assert term.number_of_instalments == 4
assert term.final_instalment == Decimal("750.01008")  # (((3000 x 1.02 - 800) x 1.02 - 800) x 1.02 - 800) x 1.02
assert abs(term.exact_number_of_periods - Decimal("3.936929191448856778307291")) < Decimal("1e-20")

# Monthly instalments of 500 in advance, 7% effective annual rate.
advance = fm.loans.number_of_instalments(
    15000, 500, rate="0.07", compounding="annual", payment_frequency="monthly", timing="due"
)
assert advance.number_of_instalments == 33
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `principal` | Amount borrowed, currency units, greater than 0 | required |
| `rate`, `compounding`, `payment_frequency` | Annual borrowing rate with its compounding and the instalments per year (form a); the values are those of [`loans.instalment`](loans-instalment.md), including `four_monthly` (3 a year) and `bimonthly` (6 a year) | one rate form required |
| `periodic_rate` | Rate per payment period, decimal fraction, greater than −1 (form b) | one rate form required |
| `instalment` | Constant instalment, currency units | required |
| `timing` | `ordinary` (in arrears) or `due` (in advance) | required |

A balloon amount is not accepted by this method version.

## Outputs

| Field | Meaning |
| --- | --- |
| `periodic_rate` | Rate per payment period used |
| `exact_number_of_periods` | $n^*$ |
| `number_of_instalments` | $N$, from 1 to 10000: usually $\lceil n^* \rceil$, decided by the recurrence |
| `final_instalment` | Amount of the last instalment, which brings the balance to zero: the amount owed on its payment date, the instalment plus the residual when the final adjustment applies |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Rate form | (a) annual rate with compounding and payment frequency, or (b) periodic rate | exactly one, required |
| Timing | `ordinary`, `due` | none: must be chosen |
| Number of instalments | the first instalment whose amount owed, held exactly from the exact $b_1$, does not exceed $A$, with no tolerance; the search starts at $\lceil n^* \rceil$ | fixed |
| Final adjustment | a residual after the last full instalment that does not exceed the bound $B$ of the roundings before the recurrence is added to the final instalment; the step "Rounding bound after instalment N" gives $B$ and the step "Residual added to the final instalment" the residual | fixed, reported |
| Final instalment | amount owed on its payment date, balance exactly zero: the instalment plus the residual when the final adjustment applies, otherwise at most $A$ | fixed |
| Rate zero | $n^* = P / A$, shown as a separate step | applied when $i = 0$ |
| Closed formulas and totals | each computed exactly from the values its step writes and rounded once, half to even (issue #561) | fixed |

The final adjustment exists so that an instalment computed by
[`loans.instalment`](loans-instalment.md) and rounded at any number of decimal places gives back
its number of instalments, instead of one more instalment of a fraction of a cent: 10,000 at
8% compounded monthly repaid by the ECMA-376 instalment 1037.032089359152175652094829 takes 10
instalments, the last of 1037.0320893591521756520948343. It is not a tolerance: the residual
is compared with the largest effect the roundings of the inputs can have.

## Warnings

| Code | When |
| --- | --- |
| `FM-W022` | The number of instalments depends on the last digit of the instalment: $2(u + h)\,B$ is not smaller than $A - h_A$ (an instalment that barely exceeds the interest, or given with few decimal places over a long horizon, for example 250,000.37 at 0.4% over 5000 periods with an instalment of 8 decimal places, or 1000 at −5% repaid by $10^{-28}$). Nothing is added to the final instalment; give the instalment with more digits |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | Principal 0 or negative, more than 10000 instalments needed, an incomplete or double rate form, a `balloon_amount` field, or a field missing or unknown |
| `FM-E003` | `periodic_rate` is −100% or lower, or `rate` is at or below −100% per compounding period ($r \le -m$, compared on the rate as given); the message names the field, `/periodic_rate` or `/rate` |
| `FM-E021` | The instalment is 0 or below, or does not exceed $i\,b_1/(1 + i)$, the interest of the first period, where $b_1$ is the first amount owed ($P(1 + i)$ in arrears, held exactly, so the amount is $i\,P$; $P$ in advance), whatever the sign of the rate: the amounts owed never fall. The comparison is exact. The message and the fix give that amount, computed exactly and rounded towards zero, so one unit of its last digit more is accepted |
| `FM-E008` | With `reason` `range`: a rate of form (a) that cannot be converted, at `/rate`, as in [`rates.convert`](rates-convert.md#errors); the first amount owed in arrears, $P(1 + i)$, or the amount the instalment must exceed, $i\,b_1/(1 + i)$, beyond the decimal range, at `/principal`, with the rate fields and `/timing` in `pointers`. An exact number of periods beyond the range is the refusal of more than 10000 instalments, `FM-E001` |

## Accuracy

$n^*$ is computed from the exact share of the instalment left after the interest on $b_1$,
$n^* = -\ln\big((A(1 + i) - i\,b_1)/(A(1 + i))\big) / \ln(1 + i)$, which is the formula above
with $P' = b_1/(1 + i)$. The share is a rational number held exactly: no quotient is rounded
before the logarithms. The two logarithms and their quotient are computed at 256 bits with a
fixed number of terms and rounded once, so $n^*$ is within one unit of its last digit, for
small rates of either sign and at every distance from the instalment that never repays the loan
([precision of computed values](../concepts/determinism.md#precision-of-computed-values)). Its
step writes exactly what is computed. $b_1$ is held exactly: $P$ in advance, $P(1 + i)$ in
arrears, whose step shows it rounded once (decision of 2026-12-28; it was rounded once before
the recurrence, which weighed in proportion to $A/(A - i P)$ next to the boundary). Measured
against the closed form at 80 digits on 440 seeded loans (seed 20261217: horizons up to 9,000
periods with $(1 + i)^{n^*}$ from 1/100 to 100, periodic rates from −2.99% to 2.99%, zero, and
$\pm 10^{-9}$ and $\pm 10^{-11}$, both timings), $n^*$ differs by at most
$5 \times 10^{-25}$, at most $6 \times 10^{-29}$ of its value. For 829,357.22 at 0.69% in
advance with an instalment of 5,683.35, where $(1 + i)^{n^*}$ is about $1.9 \times 10^{7}$, it
is within $10^{-25}$; for 150 at 2.563% in advance repaid by 3.748427795598802687128886636,
which exceeds the interest by $4.7 \times 10^{-28}$, it is 2538.7777103070489265102833354 and
$N = 2539$ (version 3 and the first form of version 4, which rounded the quotient $P'/A$
first, differed by $3.3 \times 10^{-19}$ in the first case and showed 2547.6 in the second).
`python/tests/test_reference_loans.py` and `crates/fairmark-core/tests/mutants_loans.rs`
assert these figures. The search starts at $\lceil n^* \rceil$ and the balance recurrence,
which decides, can move it (the last digit of $n^*$ next to a whole number): the step "Number
of instalments" then says so, and says when the final adjustment applies. The
number of instalments and the final instalment do not depend on that accuracy: $N$ is
confirmed by the balance recurrence, and every amount owed of the recurrence is its exact value
from the exact $b_1$, in closed form, so the final instalment is the exact amount owed rounded once
(SPEC-0009 R34). On 400 seeded loans (seed 20261218: up to 10,000 instalments with $(1 + i)^N$ at
most 100, periodic rates from −2.99% to 2.99%, zero, and $\pm 10^{-9}$ and $\pm 10^{-11}$, both
timings) it is within half a unit of its last digit of the recurrence at 50 digits; for 100,000
at $-10^{-11}$ a period in advance over 10,000 instalments it is `9.999999500050008328333749611`,
where version 3, which rounded every amount owed, gave `9.999999500050008328335237976`. The same
test file asserts these figures. The golden cases are checked to $10^{-20}$.

## Verified against

- Golden cases in `tests/golden/loans.number_of_instalments/`, from an independent 50-digit
  reference (`scripts/reference_loans.py`), including the instalment of the ECMA-376 worked
  example, which gives back exactly 10 instalments, and small negative rates over 1200 and
  10000 periods.
- The number-of-periods function of `numpy_financial` on random loans, both timings.
