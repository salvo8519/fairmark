# Loan instalment (`loans.instalment`)

Returns the constant instalment of a loan from its principal, its rate, the number of
instalments and the payment timing, with an optional balloon amount repaid at the end of the
last period, in one of two named regimes: `contractual`, the instalment rounded to the currency
unit you give, or `analytical`, the instalment at one common scale derived from the principal.
Use it to put new bank debt into a business plan or to check the instalment quoted by a lender.

Method version: 6. Version 6 (SPEC-0009 Amendment B) requires `regime`, with no default, and
returns it with `scale`, the decimal places of the instalment (of every amount under
`analytical`); see
[Regimes](#regimes). An input of version 5 with `rounding` gives the same values under
`contractual`; one without `rounding` is `analytical`, its instalment rounded once to the scale
instead of 28 significant digits. A negative periodic rate adds the warning `FM-W024`. See the
[migration guide](../reference/migration.md#loan-regimes-contractual-and-analytical). Version 5 computes the total paid n × A + B, from the instalment as returned,
each exactly and rounded once (issue #561; see the [migration
guide](../reference/migration.md#every-shown-value-exact-and-rounded-once)). Version 4 computes the
instalment as one exact rational, $(P (1 + i)^n - B)\,i / ((1 + i)^n - 1)$ (divided by $1 + i$ when
due; $(P - B) / n$ at a rate of zero), and rounds it once: to a decimal, and, when `rounding` is
given, to the decimal places chosen. Version 3 divided the amount financed by the rounded annuity
factor, and rounded that 28-digit quotient again. The instalment can therefore move in its last
digit, and a rounded instalment by one unit of the last place chosen when its exact value lies next
to a half (for example 1.0099999999999999999999999999 over 2 instalments at a rate of zero, rounded
half up to the cent: 0.50, where version 3 gave 0.51).

Version 3 computes the annuity factor, the present value of the balloon
amount and, in form (a), the conversion of the rate each exactly and rounded once: the
instalment can move in its last digits, towards the exact value, in particular at negative
rates. A periodic rate so close to −100% that the annuity factor or the present value of the
balloon cannot be held is refused with `FM-E008` at the rate field (see
[Errors](#errors)); version 2 returned an `FM-E008` without a field, or an internal error.
Version 2 changes the contract, not the numbers: `null` is read as not given,
decimal strings follow the number grammar published in the input schema and it marks the amount
fields with `x-fairmark-unit`. See the [migration from 0.1.0-alpha.1](../reference/migration.md).

## Formula

With the periodic rate $i$, the number of instalments $n$, the principal $P$ and the balloon
amount $B$ (paid at the end of period $n$), the instalment $A$ makes the present value of the
instalments and of the balloon amount equal to the principal:

$$
A_{\text{arrears}} = \frac{\left(P - B\,(1 + i)^{-n}\right) i}{1 - (1 + i)^{-n}}
\qquad
A_{\text{advance}} = \frac{A_{\text{arrears}}}{1 + i}
\qquad
A = \frac{P - B}{n} \text{ when } i = 0
$$

The engine computes $A$ as one exact rational, $(P (1 + i)^n - B)\,i / ((1 + i)^n - 1)$,
divided by $1 + i$ in advance (the balloon amount is paid at $t = n$ in both timings), and
rounds it once to the grid of the regime: the decimal places of `rounding` under `contractual`,
the scale $s$ under `analytical`. The explain shows the instalment rounded once to a decimal,
with its numbers, and the present value of the balloon `B / (1 + i)^n` and the annuity factor
of [`tvm.annuity`](tvm-annuity.md), rounded values that do not enter the instalment.

## Regimes

The three loan methods offer two regimes, named in the input and in the result, so that the
amounts a borrower pays are never confused with the amounts of a model:

- **`contractual`**: every amount is rounded to the currency unit given in `rounding`, its
  `decimal_places` $d$ (0 to 6) and its `mode` (`half_up` or `half_even`). The instalment is the
  exact instalment rounded once to $d$ places. In the texts read for this method (Directive
  2014/17/EU, Directive 2008/48/EC Annex I, IFRS 9, OIC 15, OIC 19) no rule prescribes how the
  amounts of a schedule are rounded; the places and the mode are an input, as the ISO 4217 minor
  unit of each currency suggests, and are reported. Aligned with the loan conventions of the
  Working Group on Sterling Risk-Free Reference Rates (amounts rounded to two decimal places).
- **`analytical`**: no currency unit. Every amount is rounded once, `half_even`, to one scale
  $s$ derived from the principal, the rate and the number of instalments before any amount is
  computed, so that every row identity and the sum of the principal portions of a schedule
  hold exactly. Aligned with the ICAEW Financial Modelling Code (08/2024), which recommends
  keeping calculations unrounded and rounding only final outputs; it is the regime to compare
  with a spreadsheet model.

The scale of the analytical regime (SPEC-0009 R40), with $w = i/(1 + i)$ the discount rate of a
period:

$$
X = n \, P \, \max\big(1 + \max(i, 0),\ |w|\big), \qquad
q = \text{digits of the integer part of } X \ (0 \text{ below } 1), \qquad
s_0 = \max(0,\ 28 - q), \qquad
s = \max\big(s_0,\ \text{places}(P),\ \text{places}(B)\big)
$$

$X$ bounds every amount of the result, so that every amount, totals included, is held exactly
at the one scale $s$. 1000 at 10% over 3 periods gives $X = 3300$, $q = 4$, $s = 24$; 150,000 at
0.5% over 360 periods $X = 54{,}270{,}000$, $s = 20$; 1000 at −60% over 3 periods, where
$|w| = 1.5$, $X = 4500$, $s = 24$. Limits: when $X$ reaches $10^{27}$ the scale is 0, so the
analytical regime rounds every amount to whole units, more coarsely than a currency unit of
cents, and its name then describes the method of computation, not the precision; when the
principal or the balloon amount has more decimal places than $s_0$ they raise $s$, the bound is
not guaranteed, and an amount beyond the decimal range is `FM-E008`, whose fix names that amount
and its places.

The result reports, in `explain.conventions`, the regime in words, the scale and how it was
derived ($X$, $q$, $s_0$ and the places that raised it, also as the step "Scale of the analytical
regime, s"), and the order of computation of a schedule: interest of each period on its opening
balance first, rounded once; principal portion by difference; closing balance by difference;
the last principal portion repays the opening balance (the order the Corte di Cassazione,
Sezioni Unite, n. 15130 of 29.5.2024, paragraph 9, describes for the French plan, as quoted by
Carlomagno in Giustizia Insieme). No text of the result claims that a regime conforms to a law,
a standard or the practice of a bank.

At a negative periodic rate the result is computed as given, with the warning `FM-W024`. The
instalment and the totals keep their definitions; the total interest is below zero; a present
value at that rate weighs later amounts more than earlier ones.
The guarantees, one by one, at a negative rate:

- the instalment is the exact rational rounded once to the grid of the regime: holds;
- the totals are exact sums rounded once: holds;
- the total interest is zero or above: does not hold, it is below zero;
- the instalment given back to [`loans.number_of_instalments`](loans-number-of-instalments.md)
  in the same regime returns $n$, or $n + 1$ with `FM-W025`, or a count with `FM-W022`: holds;
- the present value of the payments at the periodic rate equals the principal within a small
  bound: does not hold beyond $(1 + i)^{-n} = 10^{10}$, since the discount factors above 1
  amplify the rounding of the instalment.

### The periodic rate

The rate is given in exactly one of two forms:

- **Form (a)**: an annual borrowing rate `rate` with its `compounding` and the
  `payment_frequency` of the instalments ($p$ a year). The periodic rate is the rate per
  payment period of the equivalent rate with compounding equal to the payment frequency (as
  [`rates.convert`](rates-convert.md) computes it), one exact expression of the rate given
  rounded once. When the compounding equals the payment frequency this is simply
  `rate` / $p$: 6% compounded monthly with monthly instalments gives 0.5% a month. When the
  compounding frequency $m$ is a whole multiple of the payment frequency ($k = m / p$
  compounding periods in one payment period), the periodic rate is $(1 + r/m)^{k} - 1$,
  computed in that form: 5% compounded quarterly with semi-annual instalments gives
  $(1 + 0.05/4)^2 - 1 = 0.02515625$. Otherwise it is $(1 + r/m)^{m/p} - 1$, or
  $e^{r/p} - 1$ for continuous compounding, never the equivalent annual rate divided by $p$
  and never a rate derived from the growth over one year as rounded (issue #561): 1000 at
  −64.5 compounded continuously with monthly instalments has the periodic rate
  $e^{-64.5/12} - 1 = -0.9953690812664667539073125737$. A periodic rate below the decimal
  precision, for a rate within about $p \times 10^{-28} / 2$ of zero, is 0, its limit, and its
  step says so:
  `Periodic rate (below the decimal precision (10^-28), taken as 0, its limit)`. The loan is then computed with the limit form of a zero rate.
- **Form (b)**: a `periodic_rate`, the rate per payment period, as
  [`tvm.annuity`](tvm-annuity.md) takes it.

There is no default compounding: a borrowing rate means nothing without it.

## Example

The ECMA-376 worked example (10,000 at 8% a year, monthly compounding and monthly
instalments, 10 instalments), and a ten-year loan with a balloon of 50,000 rounded to the cent:

```python
from decimal import Decimal

import fairmark as fm

monthly = {"rate": "0.08", "compounding": "monthly", "payment_frequency": "monthly"}
arrears = fm.loans.instalment(10000, 10, timing="ordinary", regime="analytical", **monthly)
advance = fm.loans.instalment(10000, 10, timing="due", regime="analytical", **monthly)
assert arrears.value["scale"] == 22  # X = 10 x 10000 x (1 + 0.08 / 12), q = 6
assert arrears.instalment == Decimal("1037.0320893591521756520948")
assert round(advance.instalment, 2) == Decimal("1030.16")

balloon = fm.loans.instalment(
    250000, 120, rate="0.054", compounding="monthly", payment_frequency="monthly",
    timing="ordinary", balloon_amount=50000, regime="contractual",
    decimal_places=2, rounding_mode="half_up",
)
assert balloon.instalment == Decimal("2385.63")
assert balloon.total_paid == Decimal("336275.60")  # 120 x 2385.63 + 50000
assert any(c.startswith("contractual: the instalment rounded to 2") for c in balloon.conventions)

# The same loan with the periodic rate given directly (form b).
same = fm.loans.instalment(20000, 36, periodic_rate="0.005", timing="ordinary", regime="analytical")
again = fm.loans.instalment(20000, 36, rate="0.06", compounding="monthly",
                            payment_frequency="monthly", timing="ordinary", regime="analytical")
assert same.instalment == again.instalment
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `principal` | Amount borrowed, currency units, greater than 0 | required |
| `rate` | Annual borrowing rate, decimal fraction (form a) | one rate form required |
| `compounding` | Compounding of `rate`: `annual`, `semi_annual`, `four_monthly`, `quarterly`, `bimonthly`, `monthly`, `continuous` (form a) | required with `rate` |
| `payment_frequency` | Instalments per year: `annual` (1), `semi_annual` (2), `four_monthly` (3, every four months), `quarterly` (4), `bimonthly` (6, every two months, not twice a month), `monthly` (12) (form a) | required with `rate` |
| `periodic_rate` | Rate per payment period, decimal fraction, greater than −1 (form b) | one rate form required |
| `number_of_instalments` | From 1 to 10000 | required |
| `timing` | `ordinary` (in arrears) or `due` (in advance) | required |
| `balloon_amount` | Repaid at the end of the last period, $t = n$, on top of the instalments, in both timings, $0 \le B < P$ | `0` |
| `regime` | `contractual` or `analytical` ([Regimes](#regimes)) | required, no default |
| `rounding` | `decimal_places` (0 to 6) and `mode` (`half_up` or `half_even`), both required | required under `contractual`, refused under `analytical` |

## Outputs

| Field | Meaning |
| --- | --- |
| `instalment` | Constant instalment, rounded once to the grid of the regime |
| `periodic_rate` | Rate per payment period used |
| `total_paid` | $n \times A + B$, with the instalment as returned |
| `total_interest` | Total paid less the principal |
| `regime` | The regime used |
| `scale` | Under `contractual`, $d$, the decimal places of the instalment (a balloon amount given with more places, and the totals that include it, keep those places); under `analytical`, $s$, the decimal places of every amount |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Rate form | (a) annual rate with compounding and payment frequency, or (b) periodic rate | exactly one, required |
| Periodic rate (form a) | rate per payment period of the equivalent rate with compounding equal to the payment frequency, one exact expression of the rate given rounded once: $(1 + r/m)^{k} - 1$, `rate` / $p$, $(1 + r/m)^{m/p} - 1$ or $e^{r/p} - 1$ | fixed |
| Timing | `ordinary`: instalment $k$ at the end of period $k$; `due`: at the beginning | none: must be chosen |
| Balloon amount | paid at $t = n$: with the last instalment in arrears, one period after it in advance | 0, reported as default |
| Regime | `contractual`: 0 to 6 decimal places with `half_up` (halves away from zero) or `half_even` (halves to the even digit); `analytical`: the scale $s$, `half_even`; applied once to the exact instalment | required |
| Scale | $X$, $q$, $s_0$ and the places that raised $s$, also as a step | derived, reported |
| Rate zero | limit form $(P - B) / n$, shown as a separate step | applied when $i = 0$ |
| Arithmetic | the instalment is one exact rational rounded once; the annuity factor and the present value of the balloon amount shown (and in form (a) the conversion of the rate) are each computed exactly and rounded once to a decimal, a tie to the even last digit | fixed, reported |
| Closed formulas and totals | each computed exactly from the values its step writes and rounded once, half to even (issue #561) | fixed |

With rounding, the last instalment of a real schedule differs from the others by the
accumulated rounding: [`loans.amortisation_schedule`](loans-amortisation-schedule.md) computes
that final adjustment. `total_paid` here uses the rounded instalment for every period.

## Warnings

| Code | When |
| --- | --- |
| `FM-W024` | The periodic rate is below zero: the interest is negative, so the total interest is below zero, and a present value at that rate weighs later amounts more than earlier ones; the result is computed as given |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | Principal 0 or negative, `number_of_instalments` 0 or above 10000, both rate forms, neither, form (a) incomplete, `regime` missing or unknown, `rounding` missing under `contractual` or given under `analytical`, `decimal_places` above 6, rounding without a mode, or a field missing or unknown |
| `FM-E003` | `periodic_rate` is −100% or lower, or `rate` is at or below −100% per compounding period ($r \le -m$, compared on the rate as given); the message names the field, `/periodic_rate` or `/rate` |
| `FM-E020` | The balloon amount is negative or not lower than the principal |
| `FM-E008` | With `reason` `range`, a field to change and a `fix` that names every field, in four cases. (1) The level instalment cannot be held: the periodic rate is so close to −100% that the annuity factor exceeds the decimal range, about $7.9 \times 10^{28}$ (for example a continuous rate of −65 in form (a), whose periodic rate is −0.9999999999999999999999999999). The error is at the rate field given (`/rate` or `/periodic_rate`), with `/compounding` and `/payment_frequency` in form (a) and `/number_of_instalments` in `pointers`, and `expected` "a periodic rate whose annuity factor is at most about 7.9 × 10^28". (2) The present value of the balloon amount exceeds the decimal range: the same report with `/balloon_amount` last in `pointers`. (3) In form (a), the rate given cannot be converted: its base $1 + r/m$ or its growth over one year is below the decimal precision or beyond the range, as in [`rates.convert`](rates-convert.md#errors) (a continuous rate of −66 or −100). (4) An instalment or a total beyond the range, at `/principal`, with the rate fields, `/number_of_instalments` and `/balloon_amount` when given. The instalment is never returned as 0 |

```python
import fairmark as fm

try:
    fm.loans.instalment(1000, 5, rate="-65", compounding="continuous",
                        payment_frequency="annual", timing="ordinary", regime="analytical")
except fm.FairmarkError as error:
    print(error.code, error.pointer)  # FM-E008 /rate
    print(error.pointers)  # ['/rate', '/compounding', '/payment_frequency', '/number_of_instalments']
```

An agent reads `pointer` and `pointers` to know which input to change, and `fix` to explain the
change to the analyst: raise the periodic rate or reduce the number of instalments.

## Accuracy

The instalment is the correctly rounded value of its exact expression, at most half a unit of
its last digit from the exact value
([precision of computed values](../concepts/determinism.md#precision-of-computed-values)); so
are the annuity factor and the present value of the balloon amount shown in the explain, which
do not enter it. It is computed at a fixed width of 256 bits with a proven bound of its error, and exactly only
when that bound cannot decide the rounding (ADR 0019): the result is the exact one in every
case. Measured in a release build on 150,000 at a periodic rate of 28 decimal places, one
evaluation including the start of the process: about 4 ms at 360, 1,000 and 10,000 periods for
`loans.instalment` (as before version 4; about 0.9 s at 10,000 periods by the exact path
alone), and 8 ms, 11 ms and 71 ms for a French schedule in version 5 of
`loans.amortisation_schedule`, which also holds the sum of the principal portions exactly
(measured on 2026-12-27; 7 ms, 10 ms and 80 ms in its version 4 and 8 ms, 13 ms and 98 ms in its
version 3, each on the machine of its own measurement).
The cost applies to every evaluation, so it is multiplied by the evaluations of
`analysis.goal_seek`, `analysis.sensitivity`, `analysis.scenarios` and `analysis.tornado`.

In form (a), when the
compounding frequency is a whole multiple of the payment frequency, the periodic rate
$(1 + r/m)^{k} - 1$ is computed exactly from the given rate and rounded once: the correctly
rounded value. When the compounding differs from the payment frequency otherwise, the periodic
rate $(1 + r/m)^{m/p} - 1$ or $e^{r/p} - 1$ is a power or an exponential of the exact base
computed at 256 bits and rounded once, within one unit of its last digit. The golden cases
are checked to $10^{-20}$ against an independent 50-digit reference. When $(1 + i)^{-n}$ in the
annuity factor falls below the decimal precision, its step shows 0 and says so, and the factor
is computed from the exact power.

## Verified against

- Golden cases of Amendment B: the analytical instalment of 1000 at 10% over 3 periods in both
  timings and the contractual instalment in advance with a balloon amount at $t = n$, from the
  exact-rational reference of `scripts/reference_loans.py` and the hand derivations of the spec.
- Golden cases in `tests/golden/loans.instalment/`: the ECMA-376 worked example of the loan
  instalment (in arrears and in advance) and an independent 50-digit reference
  (`scripts/reference_loans.py`), including payments every two months in form (a), equal to the
  equivalent periodic rate in form (b).
- The loan payment function of `numpy_financial` on random loans, both timings, with the
  balloon amount as the future value.
