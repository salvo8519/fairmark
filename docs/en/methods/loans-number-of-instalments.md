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
from the exact first amount owed and the interval of the number of instalments that the
instalment given and the rate allow; the final instalment carries the final adjustment
when that interval holds one whole number, and a loan whose number of instalments depends on
the last digit of the instalment carries warning `FM-W022`. Version 3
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

With $e = 1$ in arrears and 0 in advance, $u = 1 + i$ and
$s_k(u) = 1 + u + \dots + u^{k-1}$, the balance after $k$ instalments is
$r_k(A, u) = P\,u^{k-1+e} - A\,s_k(u) = b_k - A$. The instalment written is known to one unit
of its last nonzero decimal place, the units for a whole number, $e_A$ (trailing zeros ignored:
"131.570" is 131.57, with the
unit 0.01; half a unit more when its digits fill a decimal, which the reading may have
rounded), and a
converted rate to the roundings of its conversion, $u_{lo} \le u \le u_{hi}$ (for a rate given
$u_{lo} = u_{hi} = u$). Every instalment and rate in that box repays the loan in a fractional
number of instalments between its values at two corners:

- $n_{lo}$, the first $k$ whose balance at the fast corner $(A + e_A, u_{lo})$ is at most zero;
- $n_{hi}$, the last $k$ whose balance at the slow corner $(A - e_A, u_{hi})$ is at least zero.

These are the whole numbers at the ends of the interval. When $n_{lo} = n_{hi} = n$ the number
of instalments is $n$ and the final instalment is the exact amount owed $b_n$ with the
instalment and rate used: the final adjustment $b_n - A$ can be above or below zero. When
$n_{hi} < n_{lo}$ the interval holds no whole number and the number of instalments is the first
$k$ whose amount owed does not exceed $A$. When $n_{hi} > n_{lo}$, or the slow corner does not
repay the loan (its instalment does not exceed the interest of the first period) or needs
more than 10000 instalments, the number of instalments depends on the last digit of the
instalment: the result is the same first $k$, with no adjustment, and warning `FM-W022` states
$n_{lo}$ and $n_{hi}$ or the reason. The interval decides first: 150,000 at 0.01% a period
repaid by 23.730341 takes 10000 instalments, the last of 23.732051547395352725505443541,
although the first $k$ is 10001. More than 10000 instalments is refused with `FM-E001` only
when the interval does not decide: repaid by 23.73, the same loan is refused.

The counts are exact because the balance has the sign of $P - A\,V_k(u)$, with
$V_k(u) = \sum_{t=e}^{k-1+e} u^{-t}$ the present value of $k$ instalments of one unit: it is
decreasing in $A$, increasing in $u$ for every $u > 0$ (also below 1, for a negative rate) and
decreasing in $k$, so once a balance is at most zero it stays so (SPEC-0009 R36 item 6). The
round trip follows: an instalment of [`loans.instalment`](loans-instalment.md) for $n$ periods,
rounded in any way (to nearest, down or up) to the units digit or to a decimal place, lies
within $e_A$ of the exact one, so $n_{lo} \le n \le n_{hi}$: the result gives back $n$, or
carries `FM-W022`. An instalment rounded more coarsely, to tens, hundreds or thousands, is
treated as the exact amount it states (maintainer decision of 2026-12-29): the result is the
exact plan for that amount, whose last instalment is shorter or carries the final adjustment,
as in a bank's plan built on a stated instalment. 424,002 at 0.717% a month in arrears repaid
by 20,900 takes 23 instalments, the last of 40.147121276861403264287323931, with no warning.
For a converted rate, $u_{lo}$ and $u_{hi}$ bound the one rounding of the periodic rate, which
is one exact expression of the rate given rounded once: half a unit of its last place for a
whole power or a division, correctly rounded; otherwise, for a power or an exponential within
one unit of the exact rate, the gap between two neighbouring decimals, one unit of its last
place when the periodic rate is below 7 in absolute value, ten units above, with the lower end
never below a proven lower bound above zero of the exact gross rate, so that a gross rate of
one unit of its last place (−65 compounded continuously with annual payments) keeps an
interval (R36 item 7).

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
| Number of instalments | the one whole number in $[n_{lo}, n_{hi}]$; otherwise the first instalment whose amount owed, held exactly from the exact $b_1$, does not exceed $A$; no tolerance; the search starts at $\lceil n^* \rceil$ | fixed |
| Uncertainty of the inputs | $e_A$, one unit of the last nonzero decimal place of the instalment, the units for a whole number (an instalment is the amount it states: zeros before the decimal point are significant, so 1010 and 20900 have $e_A = 1$; zeros after its last nonzero decimal place are ignored), plus half a unit when its digits fill a decimal; $e_A$, $u_{lo}$ and $u_{hi}$ are written exactly in the formulas of their steps; $u_{lo}$ and $u_{hi}$ from the roundings of a converted rate; the steps "Uncertainty of the instalment, e_A", "Lowest gross periodic rate, u_lo", "Highest gross periodic rate, u_hi", "Fast corner, n_lo" and "Slow corner, n_hi" show them | fixed, reported |
| Final adjustment | when the interval holds one whole number, the final instalment is the exact amount owed at that number, above or below $A$; the step "Final adjustment (final instalment less the instalment)" shows it | fixed, reported |
| Final instalment | amount owed on its payment date, balance exactly zero: with the final adjustment above or below $A$, otherwise at most $A$ | fixed |
| Rate zero | $n^* = P / A$, shown as a separate step | applied when $i = 0$ |
| Closed formulas and totals | each computed exactly from the values its step writes and rounded once, half to even (issue #561) | fixed |

The final adjustment exists so that an instalment computed by
[`loans.instalment`](loans-instalment.md) and rounded in any way to its last nonzero decimal place
gives back its number of instalments, instead of one more instalment of a fraction of a cent: 10,000
at 8% compounded monthly repaid by the ECMA-376 instalment 1037.032089359152175652094829 takes
10 instalments, the last of 1037.0320893591521756520948343; 1016 at 5% repaid by 131.57 takes
10, the last of 131.65361990372115234375. It is not a tolerance: the interval comes from the
last nonzero decimal place of the instalment and the roundings of the rate. Trailing zeros change
nothing: the ECMA-376 instalment written with one more zero, 1037.0320893591521756520948290,
also takes 10 instalments, and 131.5700000000 is 131.57.

In a loan contract the number of instalments, their amount and their frequency are stated by
the contract, as the information sheets of consumer credit and mortgage credit show them. This
method reconstructs the number of instalments from an instalment, as an analyst's check; it
does not replace the plan of the contract.

## Warnings

| Code | When |
| --- | --- |
| `FM-W022` | The number of instalments depends on the last digit of the instalment: the interval holds more than one whole number, $n_{hi} > n_{lo}$ (for example 250,000.37 at 0.4% over 5000 periods with an instalment of 8 decimal places: $n_{lo} = 4999$, $n_{hi} = 5000$). Or the interval cannot decide it: the slow corner does not repay the loan or needs more than 10000 instalments (an instalment given to its units, 2.21 at 100% repaid by 3, or one that barely exceeds the interest). The result is the first $k$ whose amount owed does not exceed the instalment, with no final adjustment, and stands for the instalment as given. To decide the number of instalments of the loan meant, give the instalment with more significant decimal places, or give the number of instalments to `loans.instalment` and use the instalment it returns |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | Principal 0 or negative, more than 10000 instalments needed when the interval does not decide the number, an incomplete or double rate form, a `balloon_amount` field, or a field missing or unknown |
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
