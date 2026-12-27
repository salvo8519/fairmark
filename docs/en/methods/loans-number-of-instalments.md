# Number of instalments (`loans.number_of_instalments`)

Returns how many instalments of a given amount repay a loan: the exact number of periods, the
whole number of instalments and the amount of the last instalment that brings the
outstanding balance exactly to zero. Use it when the borrower can afford a given instalment
and the question is how long the loan lasts.

Method version: 4. Version 4 computes the exact number of periods from the values its step writes
and holds every amount owed of the balance recurrence exactly, so the final instalment is the exact
amount owed rounded once. The number of instalments can change with it: 20,000 at 5% a period
repaid by 1000.0000235424873127452507414 takes 360 instalments, the last of
1000.0000235424873127106412629, where version 3, which rounded every amount owed, gave 361 with a
last instalment of about $10^{-15}$. `FM-E021` is decided on the exact condition of the balance
recurrence (issue #561; see the [migration
guide](../reference/migration.md#every-shown-value-exact-and-rounded-once)). Version 3 computes each
ratio $\ln(1 + x)/x$ with the logarithm of the engine's one implementation, at 256 bits and rounded
once, instead of a series on decimals, and in advance divides the principal by $1 + i$ exactly,
rounded once: the exact number of periods can move in its last digits, towards the exact value. A
rate of form (a) that cannot be converted names the rate, and the principal one period before the
first instalment beyond the decimal range names the inputs to change. Version 2 changes the
contract, not the numbers: `null` is read as not given, decimal strings follow the number grammar
published in the input schema and it marks the amount fields with `x-fairmark-unit`. See the
[migration from 0.1.0-alpha.1](../reference/migration.md).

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

The number of instalments is $N = \lceil n^* \rceil$. The last instalment is the amount owed on
its payment date, from the recurrence of the outstanding balance:

$$
b_1 = P\,(1 + i) \text{ (arrears) or } P \text{ (advance)}, \qquad
b_k = (b_{k-1} - A)(1 + i), \qquad
\text{final instalment} = b_N
$$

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
| `number_of_instalments` | $N = \lceil n^* \rceil$, from 1 to 10000 |
| `final_instalment` | Amount of the last instalment, which brings the balance to zero |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Rate form | (a) annual rate with compounding and payment frequency, or (b) periodic rate | exactly one, required |
| Timing | `ordinary`, `due` | none: must be chosen |
| Whole number of periods | an $n^*$ within $10^{-20}$ of an integer is taken as that integer; $N$ is then confirmed by the balance recurrence: the first instalment whose amount owed exceeds $A$ by at most $10^{-20}$ of the principal | fixed |
| Final instalment | amount owed on its payment date, balance exactly zero: lower than $A$ when $n^*$ is not whole, above $A$ by at most $10^{-20}$ of the principal when $n^*$ is taken as a whole number | fixed |
| Rate zero | $n^* = P / A$, shown as a separate step | applied when $i = 0$ |
| Closed formulas and totals | each computed exactly from the values its step writes and rounded once, half to even (issue #561) | fixed |

The tolerance on whole numbers and the recurrence exist so that an instalment computed to full
precision by [`loans.instalment`](loans-instalment.md) gives back its number of instalments,
instead of one more instalment of a fraction of a cent.

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | Principal 0 or negative, more than 10000 instalments needed, an incomplete or double rate form, a `balloon_amount` field, or a field missing or unknown |
| `FM-E003` | `periodic_rate` is −100% or lower, or `rate` is at or below −100% per compounding period ($r \le -m$, compared on the rate as given); the message names the field, `/periodic_rate` or `/rate` |
| `FM-E021` | The instalment is 0 or below, or does not exceed $i\,P'$, the interest of the first period, whatever the sign of the rate: the balance never reaches zero. The comparison is exact and is the condition of the balance recurrence itself: with $b_1$ the first amount owed ($P(1 + i)$ rounded once in arrears, $P$ in advance), the amounts owed fall when $A(1 + i) > i\,b_1$, that is $A > i\,P/(1 + i)$ in advance. Neither $P'$ rounded nor the interest rounded decides it: an instalment above that amount is accepted also when the interest shown rounds up to it, and one at or below it is refused also when the interest shown rounds below it |
| `FM-E008` | With `reason` `range`: a rate of form (a) that cannot be converted, at `/rate`, as in [`rates.convert`](rates-convert.md#errors); the principal one period before the first instalment, $P / (1 + i)$, beyond the decimal range, at `/principal`, with the rate fields and `/timing` in `pointers`. An exact number of periods beyond the range is the refusal of more than 10000 instalments, `FM-E001` |

## Accuracy

$n^*$ is computed as $q \times \dfrac{\ln(1 - i q)/(-i q)}{\ln(1 + i)/i}$ with $q = P'/A$. Each
ratio $\ln(1 + x)/x$ is the logarithm of the exact value $1 + x$, computed at 256 bits with a
fixed number of terms and divided by $x$ at that width, then rounded once: within one unit of
its last digit, also for small rates of either sign
([precision of computed values](../concepts/determinism.md#precision-of-computed-values)). In
advance, $P' = P / (1 + i)$ is the correctly rounded value. Measured against the closed form
at 80 digits on 440 seeded loans (seed 20261217: horizons up to 9,000 periods with
$(1 + i)^{n^*}$ from 1/100 to 100, periodic rates from −2.99% to 2.99%, zero, and
$\pm 10^{-9}$ and $\pm 10^{-11}$, both timings), $n^*$ differs by at most
$5 \times 10^{-24}$, at most $2 \times 10^{-27}$ of its value. Closer to the interest the
error grows: $1 - i P'/A$ is small and the last digit of $P'/A$ weighs in proportion to
$(1 + i)^{n^*}$. For 829,357.22 at 0.69% in advance with an instalment of 5,683.35,
$(1 + i)^{n^*}$ is about $1.9 \times 10^{7}$ and $n^*$ differs by about
$3.3 \times 10^{-19}$. `python/tests/test_reference_loans.py` asserts these figures. At the
boundary itself, when $i \times q$ rounds to 1 or more, the form above has no logarithm and
$n^*$ is taken from the exact share of the instalment left after the interest on $b_1$,
$-\ln\big((A(1 + i) - i\,b_1)/(A(1 + i))\big) / \ln(1 + i)$, the two logarithms and their
quotient at 256 bits, rounded once; its step says so, and that value is within one unit of its
last digit. For $10^{27}$ in advance at 2.563% a period repaid by
24989518637325351247525910.904 it is 2614.6700112713238806960143486 and $N = 2615$. Just
before that boundary the form with $q$ is ill-conditioned, since $q$ is rounded: for
$5 \times 10^{21}$ in advance at 30% a period repaid by 1153846153846153846153.84616 the step
gives $n^* = 230.603$ where the exact share gives 230.580; both give $N = 231$. $n^*$ is where
the search for $N$ starts, never what decides it. The
number of instalments and the final instalment do not depend on that accuracy: $N$ is
confirmed by the balance recurrence, and every amount owed of the recurrence is its exact value
from $b_1$, in closed form, so the final instalment is the exact amount owed rounded once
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
