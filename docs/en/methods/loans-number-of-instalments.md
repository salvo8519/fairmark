# Number of instalments (`loans.number_of_instalments`)

Returns how many instalments of a given amount repay a loan: the exact number of periods, the
whole number of instalments and the amount of the last instalment that brings the
outstanding balance exactly to zero. Use it when the borrower can afford a given instalment
and the question is how long the loan lasts.

Method version: 5. Version 5 (SPEC-0009 Amendment B) answers one question: with this
instalment, how many instalments repay the loan? The count is always the mathematical one,
$N_0$, the first instalment whose exact amount owed does not exceed the instalment, and the final
instalment is that exact amount owed, at most the instalment. A `regime` is required:
`contractual`, with the `rounding` the instalment was rounded with, or `analytical`. The regime
sets only the uncertainty $e_A$ of the instalment, half a unit of its declared decimal places,
which decides two diagnostics and never the count: the notice `FM-W025`, which gives the
contractual reading when the last instalment is only the residual of that rounding, and the
warning `FM-W022`. A negative periodic rate adds `FM-W024`. Version 4 decided the count on the
interval and absorbed the residual into a final adjustment; see the [migration
guide](../reference/migration.md#loan-regimes-contractual-and-analytical). Version 4 computes the exact number of periods from the exact share of the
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
$r_k(A, u) = P\,u^{k-1+e} - A\,s_k(u) = b_k - A$. The instalment is known to within $e_A$,
half a unit of its declared decimal places (below), and a converted rate to the roundings of its
conversion, $u_{lo} \le u \le u_{hi}$ (for a rate given $u_{lo} = u_{hi} = u$). Every
instalment and rate in that box repays the loan in a fractional number of instalments between
its values at two corners:

- $n_{lo}$, the first $k$ whose balance at the fast corner $(A + e_A, u_{lo})$ is at most zero;
- $n_{hi}$, the last $k$ whose balance at the slow corner $(A - e_A, u_{hi})$ is at least zero.

These are the whole numbers at the ends of the interval. They decide only the diagnostics;
the number of instalments is always $N_0$, the first $k$ with $r_k(A, u) \le 0$, and the final
instalment is $b_{N_0}$, rounded once to a decimal:

- when $n_{lo} = n_{hi} = N_0 - 1$, the last instalment is only the residual of the declared
  rounding of the instalment, and the notice `FM-W025` gives the contractual reading: with the
  final adjustment the contract has $N_0 - 1$ instalments, the last of $b_{N_0 - 1}$, exact and
  rounded once. [`loans.amortisation_schedule`](loans-amortisation-schedule.md) computes the plan
  of that contract, whose amounts, unlike these two, are at the places of the regime;
- when the interval holds more than one whole number ($n_{hi} > n_{lo}$), or its slow corner
  does not repay the loan or needs more than 10000 instalments, the warning `FM-W022` says that
  the declaration does not determine the count, which is still $N_0$;
- otherwise ($n_{lo} = n_{hi} = N_0$, or $n_{hi} < n_{lo}$), no diagnostic.

$e_A$ comes from the declaration, never from the digits of the instalment (constitution IX):
under `contractual` it is $10^{-d}/2$, half a unit of `rounding.decimal_places`, since both modes
offered round to nearest, and the instalment may not have more than $d$ places; under
`analytical` it is $10^{-s}/2$, with $s$ the analytical scale of
[`loans.instalment`](loans-instalment.md#regimes) derived with 10000 instalments, the most
allowed, and raised by the places of the principal and of the instalment. "131.50" and "131.5"
give the same result. The limit of 10000 instalments applies to $N_0$: 150,000 at 0.01% a period
repaid by 23.730341 needs 10001 and is refused with `FM-E001`, whose message, under
`contractual` with 6 places, names the contractual reading of 10000 instalments, the last of
23.732051547395352725505443541.

The counts are exact because the balance has the sign of $P - A\,V_k(u)$, with
$V_k(u) = \sum_{t=e}^{k-1+e} u^{-t}$ the present value of $k$ instalments of one unit: it is
decreasing in $A$, increasing in $u$ for every $u > 0$ (also below 1, for a negative rate) and
decreasing in $k$, so once a balance is at most zero it stays so (SPEC-0009 R36 item 6), and
$n_{lo} \le N_0 \le n_{hi} + 1$: with $n_{lo} = n_{hi} = n$, $N_0$ is $n$ or $n + 1$ (R45).

The round trip, with its exact conditions (no balloon amount, which this method does not
accept): let [`loans.instalment`](loans-instalment.md) return $A$, the exact instalment $A^*$
rounded to nearest to its places, for $n$ instalments in a regime. Given back with the same
inputs and regime, this method returns $n$ with no diagnostic when $A \ge A^*$; $n + 1$ when
$A < A^*$, with a final instalment that is the tiny residual of the rounding,
$(A^* - A)\,s_n(u)\,u$ in arrears, and the notice `FM-W025` naming $n$; or either with `FM-W022`
when the interval holds more than one whole number. 1000 at 10% over 3 periods: the analytical
instalment 402.114803625377643504531722 is below $A^* = 133100/331$ by about
$5.4 \times 10^{-26}$, so 4 instalments, the last of $1.98 \times 10^{-25}$, with `FM-W025`
naming 3, the last of 402.11480362537764350453172218; the contractual instalment 402.11, 2
places, gives 4, the last of 0.01749, with `FM-W025` naming 3, the last of 402.1259. 424,002 at
0.717% a month in arrears repaid by 20,900 takes 23 instalments, the last of
40.147121276861403264287323931, with no diagnostic in either regime.

Measured on the 520 seeded loans of `python/tests/test_reference_loans.py` (seed 570283,
2026-12-30; principals from 150 to about $10^{9}$, periodic rates from −5% to 30%, horizons from 1 to
9999 periods, both timings): the instalment of `loans.instalment` given back to this method, in
the same regime. The loans that `loans.instalment` or this method refuses are not counted. A
count other than $n$ or $n + 1$ occurs only with `FM-W022` (an instalment below one unit of its
places at a negative rate, for example):

| Regime | Loans | FM-W025 | FM-W022 | N0 = n | N0 = n + 1 | Other, all with FM-W022 |
| --- | --- | --- | --- | --- | --- | --- |
| analytical | 448 | 180 | 12 | 256 | 180 | 12 |
| contractual, 2 places, half_even | 428 | 139 | 69 | 227 | 151 | 50 |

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

### Guarantees at a negative rate

At a negative periodic rate the result is computed as given, with the warning `FM-W024`. The
guarantees, one by one:

- the count is $N_0$, the first $k$ whose exact amount owed does not exceed the instalment:
  holds, since the balance is decreasing in $k$ for every $u > 0$, also below 1;
- $n_{lo} \le N_0 \le n_{hi} + 1$: holds;
- the final instalment is the exact amount owed, at most the instalment and above zero: holds;
- $n^*$ within one unit of its last digit: holds (measured on rates down to −2.99% a period,
  [Accuracy](#accuracy));
- an instalment that does not exceed the interest of the first period is refused with
  `FM-E021`: holds, whatever the sign of the rate;
- the round trip returns $n$ or $n + 1$: holds with no diagnostic or with `FM-W025`; a count
  other than $n$ or $n + 1$ occurs only with `FM-W022` (an instalment below one unit of its
  places at a negative rate, for example).

## Example

A loan of 3,000 at 2% a quarter repaid by quarterly instalments of 800 needs four
instalments, the last one lower than the others:

```python
from decimal import Decimal

import fairmark as fm

term = fm.loans.number_of_instalments(
    3000, 800, periodic_rate="0.02", timing="ordinary", regime="analytical"
)
assert term.number_of_instalments == 4
assert term.final_instalment == Decimal("750.01008")  # (((3000 x 1.02 - 800) x 1.02 - 800) x 1.02 - 800) x 1.02
assert abs(term.exact_number_of_periods - Decimal("3.936929191448856778307291")) < Decimal("1e-20")

# Monthly instalments of 500 in advance, 7% effective annual rate.
advance = fm.loans.number_of_instalments(
    15000, 500, rate="0.07", compounding="annual", payment_frequency="monthly", timing="due",
    regime="contractual", decimal_places=2, rounding_mode="half_up",
)
assert advance.number_of_instalments == 33

# The instalment of 1000 at 10% over 3 periods rounded to the cent: 4 instalments, the last
# the residual of the rounding, and the contract of 3 in the notice FM-W025.
rounded = fm.loans.number_of_instalments(
    1000, "402.11", periodic_rate="0.1", timing="ordinary",
    regime="contractual", decimal_places=2, rounding_mode="half_up",
)
assert rounded.number_of_instalments == 4
assert rounded.final_instalment == Decimal("0.01749")
assert [w["code"] for w in rounded.warnings] == ["FM-W025"]
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `principal` | Amount borrowed, currency units, greater than 0 | required |
| `rate`, `compounding`, `payment_frequency` | Annual borrowing rate with its compounding and the instalments per year (form a); the values are those of [`loans.instalment`](loans-instalment.md), including `four_monthly` (3 a year) and `bimonthly` (6 a year) | one rate form required |
| `periodic_rate` | Rate per payment period, decimal fraction, greater than −1 (form b) | one rate form required |
| `instalment` | Constant instalment, currency units | required |
| `timing` | `ordinary` (in arrears) or `due` (in advance) | required |
| `regime` | `contractual` (the instalment is an amount rounded to `rounding`) or `analytical` (an amount of the analytical regime); sets $e_A$ only | required, no default |
| `rounding` | `decimal_places` (0 to 6) and `mode` (`half_up`, `half_even`) the instalment was rounded with; the instalment has at most `decimal_places` places | required under `contractual`, refused under `analytical` |

A balloon amount is not accepted by this method version.

## Outputs

| Field | Meaning |
| --- | --- |
| `periodic_rate` | Rate per payment period used |
| `exact_number_of_periods` | $n^*$ |
| `number_of_instalments` | $N_0$, from 1 to 10000: the first instalment whose exact amount owed does not exceed the instalment, $\lceil n^* \rceil$ confirmed by the recurrence |
| `final_instalment` | Amount of the last instalment, which brings the balance to zero: the exact amount owed on its payment date, at most the instalment and above zero, rounded once to a decimal (not to the places of the regime); 0 only below the precision of a decimal, with its step |
| `regime` | The regime used |
| `scale` | The decimal places of the schedule this count belongs to: `rounding.decimal_places`, or the analytical scale; the final instalment is exact, rounded once to a decimal |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Rate form | (a) annual rate with compounding and payment frequency, or (b) periodic rate | exactly one, required |
| Timing | `ordinary`, `due` | none: must be chosen |
| Regime | `contractual` or `analytical`, with its scale and the order of computation of the schedule this count belongs to | required |
| Number of instalments | $N_0$, the first instalment whose amount owed, held exactly from the exact $b_1$, does not exceed $A$, never reinterpreted; no tolerance; the search starts at $\lceil n^* \rceil$ | fixed |
| Uncertainty of the inputs | $e_A$, half a unit of the declared places ($10^{-d}/2$ or $10^{-s}/2$), never from the digits of the instalment; $u_{lo}$ and $u_{hi}$ from the roundings of a converted rate; $e_A$, $u_{lo}$ and $u_{hi}$ are written exactly in the formulas of their steps; the steps "Uncertainty of the instalment, e_A", "Lowest gross periodic rate, u_lo", "Highest gross periodic rate, u_hi", "Fast corner, n_lo" and "Slow corner, n_hi" show them | fixed, reported |
| Contractual reading | `FM-W025` when $n_{lo} = n_{hi} = N_0 - 1$, repeated in the conventions | a notice |
| Final instalment | exact amount owed on its payment date, balance exactly zero, at most $A$; below the precision of a decimal it is 0 with a step and a convention, and the count is not changed (1000 at −5% repaid by $10^{-28}$: 1334 instalments) | fixed |
| Rate zero | $n^* = P / A$, shown as a separate step | applied when $i = 0$ |
| Closed formulas and totals | each computed exactly from the values its step writes and rounded once, half to even (issue #561) | fixed |

In a loan contract the number of instalments, their amount and their frequency are stated by
the contract, as the European Standardised Information Sheet of mortgage credit shows them
(Directive 2014/17/EU, Annex II, Part B, Sections 6 and 7). This
method reconstructs the number of instalments from an instalment, as an analyst's check; it
does not replace the plan of the contract: the notice `FM-W025` and
[`loans.amortisation_schedule`](loans-amortisation-schedule.md) give it.

## Warnings

| Code | When |
| --- | --- |
| `FM-W022` | The count given is the mathematical one, but the declaration does not determine it: the interval holds more than one whole number, $n_{hi} > n_{lo}$ (1000 at −5% repaid by $10^{-28}$, analytical: $n_{lo} = 1326$, $n_{hi} = 1346$), or its slow corner does not repay the loan or needs more than 10000 instalments (1000 at 0.1% repaid by 1.00005 declared to 5 places). Guidance by regime: under `contractual` the count stands for the instalment as declared, and no other declaration narrows the interval; under `analytical` an instalment of at most 6 decimal places that the contract rounds is declared with `regime` `contractual` and its `rounding.decimal_places` and `rounding.mode`, otherwise the count stands for the instalment as given |
| `FM-W024` | The periodic rate is below zero: the interest is below zero, and a present value at that rate weighs later amounts more than earlier ones; the result is computed as given |
| `FM-W025` | The last instalment is only the residual of the declared rounding: with the final adjustment the contract has one instalment less, whose last instalment the message gives; see `loans.amortisation_schedule` for the plan of the contract |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | Principal 0 or negative, more than 10000 instalments needed ($N_0$ above 10000; the message names the contractual reading when the interval gives one), an incomplete or double rate form, a `balloon_amount` field, `regime` missing or unknown, `rounding` missing under `contractual` or given under `analytical`, an instalment with more places than `rounding.decimal_places` (with more than 6 places the fix suggests `regime` `analytical`), or a field missing or unknown |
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
of instalments" then says so, and says which diagnostic the interval gives. The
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

- Golden cases in `tests/golden/loans.number_of_instalments/`, from the exact-rational reference
  of Amendment B (`scripts/reference_loans.py`), including the instalment of the ECMA-376 worked
  example (11 instalments, the contract of 10 in `FM-W025`), the round trips of AC43 and AC44,
  the final instalment below the precision of a decimal, and small negative rates over 1200
  and 10000 periods.
- The number-of-periods function of `numpy_financial` on random loans, both timings.
