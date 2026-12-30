# Amortisation schedule (`loans.amortisation_schedule`)

Returns the amortisation schedule of a loan: for every period the instalment, the interest
portion, the principal portion and the outstanding balance, with the totals and the
final adjustment that brings the balance exactly to zero. Three amortisation types are
available, in arrears or in advance, with an optional initial interest-only period and an
optional balloon amount, in one of two named regimes: `contractual`, the schedule the borrower
pays, or `analytical`, the schedule of a model. Use it to feed the interest of each year and the
outstanding debt into a business plan and the net financial position, or to reconcile a schedule
with the bank's.

Method version: 6. Version 6 (SPEC-0009 Amendment B) requires `regime`, and under `contractual`
`rounding.applies_to`, with no default; accepts `timing` `due` for the three types, with grace
periods and balloon amounts ([payments in advance](#payments-in-advance)); and returns `regime`
and `scale`. An input of version 5 with `rounding` gives the same values under `contractual`
with `applies_to` written explicitly (`constant_amount` where version 5 applied its default);
one without `rounding` is `analytical`: every amount at one scale, every identity exact, the
final adjustment a multiple of the unit of the scale and possibly larger on long loans; see
[Regimes and modes](#regimes-and-modes) and the [migration
guide](../reference/migration.md#loan-regimes-contractual-and-analytical). A negative periodic
rate adds the warning `FM-W024`. Version 5 computes each closing balance as the principal less the principal
portions so far, and the totals of the rows and the final adjustment with the totals rule, each
exactly and rounded once. Against version 4 the last digits of the balances change; the final
adjustment changes on long loans at high rates (150,000 at 5% a period over 1,200 periods: about
−11, where version 4 gave 397); the principal portions add up to the principal within the margin
stated under [Accuracy](#accuracy), not always exactly; and a schedule at the top of the decimal
range that version 4 returned can be `FM-E008`, since a total is one exact sum (issue #561; see
the [migration guide](../reference/migration.md#every-shown-value-exact-and-rounded-once)). Version
4 adds
`rounding.applies_to`: with `every_amount` the interest portion of each period is rounded too, so a
schedule can be compared cent by cent with one that rounds every amount
([below](#matching-a-schedule-rounded-to-the-cent)). With rounding, also without `applies_to`, it
refuses a rounded instalment or principal portion that repays no principal before the last period
(`FM-E023`), which version 3 returned as a schedule repaid by its last instalment, or as `FM-E008`
when the balance grew beyond the decimal range. Every other input of version 3 gives the same
`value`, except the last digits of a French instalment and of the rows that follow from it, now
computed exactly (see the numerical change of version 4); when `rounding` is given without
`applies_to`, `meta.defaults_applied` lists the default `constant_amount`, which also enters
`meta.input_hash` ([migration](../reference/migration.md#loansamortisation_schedule-version-4)).

Version 3 takes the instalment of [`loans.instalment`](loans-instalment.md)
version 3: the annuity factor, the present value of the balloon amount and, in form (a), the
conversion of the rate are each computed exactly and rounded once, so the rows can move in their
last digits. A periodic rate so close to −100% that the level instalment cannot be held is
refused with `FM-E008` at the rate field, and an amount beyond the decimal range names the
inputs to change. Version 2 changes the contract, not the numbers: `null` is read as not given,
decimal strings follow the number grammar published in the input schema and it marks the amount
fields with `x-fairmark-unit`. See the [migration from 0.1.0-alpha.1](../reference/migration.md).

## Amortisation types

The names are those of the European credit reporting regulation (Regulation (EU) 2016/867,
Annex IV, "amortisation type"):

| Type | What stays constant | Italian practice |
| --- | --- | --- |
| `french` | the instalment: the total of principal and interest is the same in each instalment | ammortamento alla francese (a rata costante) |
| `fixed_amortisation_schedule` | the principal portion: the principal repaid in each instalment is the same | ammortamento all'italiana (a quota capitale costante) |
| `bullet` | nothing but the interest: the full principal is repaid at $t = n$, with the last instalment in arrears, in the maturity row in advance | bullet |

## Regimes and modes

The regimes are defined on the page of [`loans.instalment`](loans-instalment.md#regimes), with
the scale of the analytical regime. In a schedule:

| Regime and mode | What is rounded | Closing |
| --- | --- | --- |
| `contractual`, `applies_to` `every_amount` | the constant amount and the interest of each period, each once from its exact value, to `decimal_places` | exactly zero: every amount a multiple of $10^{-d}$, every row identity and the sum of the principal portions exact |
| `contractual`, `applies_to` `constant_amount` | only the instalment (`french`) or the principal portion (`fixed_amortisation_schedule`); the interest is not rounded | not exactly zero: the closing balance shown is 0 by construction, but the identities and the sum of the principal portions hold within $10^{-26}$ of the principal; `scale` is null; this mode reproduces textbook tables |
| `analytical` | every amount once to the scale $s$, `half_even`, by the same code path as `every_amount` | exactly zero, as `every_amount`, at $10^{-s}$ |

`constant_amount` does not close at exactly zero; `every_amount` does. Under `analytical` a
principal portion of exactly zero, which occurs only when its exact value is below one unit of
the scale (1000 at 1% over 10,000 periods: the level instalment exceeds 10 by about
$6 \times 10^{-43}$), is returned, and a convention names the first such period and their
number; one below zero is refused with `FM-E023` at `/number_of_instalments`. The conventions
state the regime, the scale and its derivation, the order of computation and the residual of the
closing, the sum of the principal portions less the principal, which is 0 except under
`constant_amount`.

## Payments in advance

With `timing` `due`, instalment $k$ is paid at the beginning of period $k$, at time $k - 1$, as in
[`loans.instalment`](loans-instalment.md) and
[`loans.number_of_instalments`](loans-number-of-instalments.md). The rows follow a Fairmark
convention, derived from the financial equivalence below:

- an amortising instalment carries the interest accrued since the payment before it, so the first
  one, at time $g$ (time 0 without grace period), carries none and is principal only; the
  regular instalment of `french` is the level instalment in advance over $m = n - g$ periods,
  $A = (P - B\,v^m)/\ddot a_m$, $v = 1/(1 + i)$;
- an interest-only row (a principal grace period, every period of `bullet`) pays the interest of
  its period at its start, as interest in advance $w\,D$, with $w = i/(1 + i)$ the discount rate of
  the period, rounded once to the grid of the regime; the first amortising row after it then
  carries no interest, since the interest of that period was paid in advance;
- what is left after the last instalment, at time $n - 1$, is repaid at maturity, $t = n$, in a
  maturity row, `period` $n + 1$: for `bullet` the principal, with no interest; for a balloon
  amount $B$ the payment $B$, whose principal portion is the balance $B\,v$ in the exact plan and
  whose interest is $i\,B\,v$, not $B$ and 0. The constant principal portion of
  `fixed_amortisation_schedule` is $(P - B\,v)/(n - g)$ in advance;
- `final_adjustment` is the last instalment less its regular amount; for the maturity row, its
  instalment less $B$ (less $P$ for `bullet`).

Every plan, in both timings, satisfies the financial equivalence: the present value at the
contract rate of the payments of the exact plan equals the principal, and the plan returned
differs from the principal exactly by the discounted net rounding of interest,
$\sum_j v^{t_j} \varepsilon_j$ (SPEC-0009 R48). 1000 at 10% over 3 periods in advance with one
grace period: rows of 1000/11 at time 0, 11000/21 at times 1 and 2, present value 1000; rounded to
the cent, 90.91, 523.81 and 523.81, whose present value exceeds 1000 by
$1/1100 + 0.001/1.21$. Two other readings are found in textbooks: the German amortisation, with
interest in advance in every row (Palestini, sections 4.3 and 4.5.1), and the residual payment of
leasing at the end of the last period, one period after the last rent in advance (Pratelli,
lecture 12); Fairmark implements neither in full and states its own in the conventions.

## Formula

With the periodic rate $i$, $n$ instalments (the full term), $g$ interest-only periods at the
start (principal grace period) and a balloon amount $B$ repaid at $t = n$ (with the last
instalment in arrears, in the maturity row in advance), each period $k$ starts from the
opening balance $D_{k-1}$ ($D_0 = P$):

$$
I_k = i\,D_{k-1}
\qquad
C_k =
\begin{cases}
0 & k \le g \text{ (grace period) or bullet before the last period} \\
A - I_k & \text{french} \\
(P - B) / (n - g) & \text{fixed amortisation schedule}
\end{cases}
\qquad
D_k = D_{k-1} - C_k
$$

The instalment of period $k$ is $I_k + C_k$. For `french`, $A$ is the constant instalment of
[`loans.instalment`](loans-instalment.md) over the $n - g$ periods after the grace period, with
the balloon amount (the same implementation):

$$
A = \frac{\left(P - B\,(1 + i)^{-(n-g)}\right) i}{1 - (1 + i)^{-(n-g)}}
$$

**Last period.** The principal portion of period $n$ is the opening balance $D_{n-1}$, balloon
amount included, so the final outstanding balance is exactly zero. The difference between the
last instalment, less the balloon amount, and the regular instalment of that period is
reported as `final_adjustment`: it absorbs the accumulated rounding, a whole multiple of the
unit of the grid under `analytical` and `every_amount`.

**Rounding of the constant amount.** In both regimes the amount the type keeps constant is
rounded once, so the type keeps its meaning: the instalment of a French schedule, the principal
portion of a fixed amortisation schedule. The rounded amount is its exact value rounded once to
the grid of the regime (the decimal places of `rounding` under `contractual`, the scale $s$
under `analytical`): the exact rational level instalment of
[`loans.instalment`](loans-instalment.md) over the $n - g$ amortising periods (divided by
$1 + i$ in advance), or $(P - B) / (n - g)$ for the principal portion ($(P - B\,v) / (n - g)$
in advance); never a 28-digit decimal rounded again. Under `contractual` with `applies_to`
`constant_amount` interest portions are not rounded, and a bullet schedule, which has no
constant amount other than its interest, is not changed by rounding.

With `applies_to` `every_amount` the interest portion of each period is rounded as well, with
the same decimal places $d$ and mode, and the amounts that follow from it change with it:

$$
I_k = \operatorname{round}_d\left(i\,D_{k-1}\right)
$$

Each interest portion is rounded once, from the exact product of the opening balance and the
periodic rate: a value exactly half-way between two multiples of $10^{-d}$ is decided by the
mode, never by the precision of the arithmetic. The periodic rate is the one given (form b);
in form (a), when the compounding equals the payment frequency, the exact quotient of the
annual rate and the payments per year (0.05 / 12, which has no finite decimal expansion);
otherwise the periodic rate as the engine holds it, a correctly rounded decimal. The principal
and the balloon amount must have at most $d$ decimal places, so every amount of every row and
every total is a whole multiple of $10^{-d}$, and the row identities and the sum of the
principal portions hold exactly. The last instalment absorbs the residual of all the
roundings, reported in `final_adjustment`. For fixed amortisation and bullet schedules the
balances do not depend on the interest, so their principal portions, balances and
`final_adjustment` are the same under both values.

**Rounding too coarse for the loan.** Under `contractual`, every principal portion after the
grace period and before the last period must be positive: a rounded instalment that does not
exceed the interest of a period, or a rounded principal portion of zero, would leave the whole
principal to the last instalment. Such a schedule is refused with `FM-E023`, naming the first
such period and its amounts; round to more decimal places or use fewer instalments. Under
`analytical` only a principal portion below zero is refused ([Regimes and
modes](#regimes-and-modes)).

In arrears, instalment $k$ is paid at the end of period $k$ (time $k$); payments in advance are
described in [Payments in advance](#payments-in-advance).

## Example

The worked example of a business loan in Watts, *Business and Financial Mathematics*,
section 6.1: 50,000 at 5% compounded quarterly, repaid by six semi-annual instalments rounded to
the cent. The periodic rate is $1.0125^2 - 1 = 0.02515625$: four is a whole multiple of two,
so the engine computes this expression exactly and rounds it once, and the rate is exact:

```python
from decimal import Decimal

import fairmark as fm

loan = fm.loans.amortisation_schedule(
    50000, 6, rate="0.05", compounding="quarterly", payment_frequency="semi_annual",
    amortisation_type="french", timing="ordinary", regime="contractual",
    decimal_places=2, rounding_mode="half_up", rounding_applies_to="constant_amount",
)
assert loan.periodic_rate == Decimal("0.02515625")  # (1 + 0.05 / 4)^2 − 1, exact
first, last = loan.rows[0], loan.rows[-1]
assert first["instalment"] == Decimal("9082.24")
assert round(first["interest_portion"], 20) == Decimal("1257.8125")  # not rounded
assert round(last["instalment"], 2) == Decimal("9082.26")  # the book's final payment
assert last["outstanding_balance"] == 0
assert round(loan.final_adjustment, 4) == Decimal("0.0171")
assert round(loan.totals["interest"], 2) == Decimal("4493.46")

# Italian-style constant principal: 120,000 over 8 quarters at 6% compounded quarterly.
fixed = fm.loans.amortisation_schedule(
    120000, 8, rate="0.06", compounding="quarterly", payment_frequency="quarterly",
    amortisation_type="fixed_amortisation_schedule", timing="ordinary", regime="analytical",
)
assert [row["principal_portion"] for row in fixed.rows] == [Decimal(15000)] * 8
assert fixed.totals["interest"] == Decimal(8100)

# Two interest-only months, then a French schedule with a balloon of 20% of the principal.
grace = fm.loans.amortisation_schedule(
    100000, 60, rate="0.048", compounding="monthly", payment_frequency="monthly",
    amortisation_type="french", timing="ordinary", principal_grace_periods=2,
    balloon_amount=20000, regime="analytical",
)
assert grace.rows[0]["instalment"] == Decimal(400)
assert grace.rows[-1]["balloon_amount"] == Decimal(20000)
assert grace.value["scale"] == 21
assert sum(row["principal_portion"] for row in grace.rows) == Decimal(100000)  # exact

# A bullet loan in advance: the interest of each period paid at its start, w x 1000 with
# w = 0.1 / 1.1, and the principal at maturity in a fourth row at time 3.
bullet = fm.loans.amortisation_schedule(
    1000, 3, periodic_rate="0.1", amortisation_type="bullet", timing="due",
    regime="contractual", decimal_places=2, rounding_mode="half_up",
    rounding_applies_to="every_amount",
)
assert [(r["time"], r["instalment"]) for r in bullet.rows] == [
    (0, Decimal("90.91")), (1, Decimal("90.91")), (2, Decimal("90.91")), (3, Decimal("1000")),
]
```

### Matching a schedule rounded to the cent

The same loan with every amount rounded to the cent: the interest of each period is rounded,
and the balances and the last instalment follow from it. Choose the value of `applies_to` that
matches the schedule at hand: compare the interest of the first periods and the last
instalment.

```python
from decimal import Decimal

import fairmark as fm

loan = fm.loans.amortisation_schedule(
    50000, 6, rate="0.05", compounding="quarterly", payment_frequency="semi_annual",
    amortisation_type="french", timing="ordinary", regime="contractual",
    decimal_places=2, rounding_mode="half_up", rounding_applies_to="every_amount",
)
assert [row["interest_portion"] for row in loan.rows] == [
    Decimal("1257.81"), Decimal("1060.98"), Decimal("859.19"),
    Decimal("652.33"), Decimal("440.27"), Decimal("222.87"),
]
assert loan.rows[2]["outstanding_balance"] == Decimal("25931.26")
assert loan.rows[-1]["instalment"] == Decimal("9082.25")
assert loan.final_adjustment == Decimal("0.01")
assert loan.totals["interest"] == Decimal("4493.45")
```

With `constant_amount`, the balance after period 3 is about 25,931.2662 and the
last instalment about 9,082.2571: the balances differ by less than one cent in every period
and the last instalment by about 0.0071.

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `principal` | Amount borrowed, currency units, greater than 0 | required |
| `rate`, `compounding`, `payment_frequency` | Annual borrowing rate with its compounding and the instalments per year (form a); the values are those of [`loans.instalment`](loans-instalment.md), including `four_monthly` (3 a year) and `bimonthly` (6 a year) | one rate form required |
| `periodic_rate` | Rate per payment period, decimal fraction, greater than −1 (form b) | one rate form required |
| `number_of_instalments` | Full term, grace periods included, from 1 to 10000 | required |
| `timing` | `ordinary` (in arrears, instalment $k$ at time $k$) or `due` (in advance, instalment $k$ at time $k - 1$; [payments in advance](#payments-in-advance)) | required |
| `amortisation_type` | `french`, `fixed_amortisation_schedule` or `bullet` | required |
| `principal_grace_periods` | Interest-only periods at the start, lower than `number_of_instalments`; not with `bullet` | `0` |
| `balloon_amount` | Principal repaid at $t = n$, with the last instalment in arrears, in a maturity row in advance, $0 \le B < P$; not with `bullet` | `0` |
| `regime` | `contractual` or `analytical` ([Regimes and modes](#regimes-and-modes)) | required, no default |
| `rounding` | `decimal_places` (0 to 6), `mode` (`half_up` or `half_even`) and `applies_to` (`constant_amount` or `every_amount`), all required | required under `contractual`, refused under `analytical` |

The rate forms are described in [`loans.instalment`](loans-instalment.md).

## Outputs

| Field | Meaning |
| --- | --- |
| `periodic_rate` | Rate per payment period used |
| `rows` | One row per payment: `period` (1 to $n$, or $n + 1$ for the maturity row in advance), `time` ($k$ in arrears, $k - 1$ in advance, $n$ for the maturity row), `instalment`, `interest_portion`, `principal_portion`, `outstanding_balance`, and `balloon_amount` in the last row |
| `totals` | `instalments`, `interest` and `principal` (exact under `analytical` and `every_amount`; within $10^{-26}$ of the principal under `constant_amount`: see [Accuracy](#accuracy)) |
| `final_adjustment` | Last instalment less the balloon amount less the regular instalment of the last period (the maturity row: its instalment less $B$, or less $P$ for `bullet`) |
| `regime` | The regime used |
| `scale` | The decimal places of every amount ($d$ under `every_amount`, $s$ under `analytical`); null under `constant_amount` |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Rate form | (a) annual rate with compounding and payment frequency, or (b) periodic rate | exactly one, required |
| Timing | in arrears: instalment $k$ at time $k$; in advance: at time $k - 1$, with interest in advance in the interest-only rows and a maturity row at $t = n$ (a Fairmark convention) | required |
| Amortisation type | `french`, `fixed_amortisation_schedule`, `bullet` | required |
| Principal grace period | 0 to $n - 1$ interest-only periods | 0, reported as default |
| Balloon amount | $0 \le B < P$, repaid at $t = n$: with the last instalment in arrears, in the maturity row in advance | 0, reported as default |
| Regime | `contractual` (0 to 6 decimal places with `half_up` or `half_even`) or `analytical` (the scale $s$, `half_even`), with the scale and its derivation | required |
| Rounding applies to | under `contractual`: `constant_amount` (the instalment of `french` or the principal portion of `fixed_amortisation_schedule` only) or `every_amount` (also the interest portion of each period; the last instalment absorbs the residual) | required, no default |
| Order of computation | interest of each period on its opening balance first, rounded once; principal portion by difference; closing balance by difference; the last principal portion repays the opening balance | fixed, reported |
| Residual of the closing | the sum of the principal portions less the principal: 0, except under `constant_amount` | reported |
| Interest of a period | periodic rate × opening balance (compound interest); not rounded under `constant_amount`, or rounded once from the exact product under `every_amount` and `analytical` (the exact quotient $r / m$ in form (a) when the compounding equals the payment frequency) | fixed, reported |
| Final adjustment | last principal portion = opening balance of the last period | always applied, reported |
| Arithmetic | the level instalment of `french` is one exact rational rounded once; at a rate other than zero the annuity factor and the present value of the balloon amount shown (and in form (a) the conversion of the rate) are each computed exactly and rounded once to a decimal, a tie to the even last digit | fixed, reported |
| Closed formulas and totals | each computed exactly from the values its step writes and rounded once, half to even (issue #561) | fixed |

The audit trail has a fixed number of steps whatever the term: the periodic rate, the regular
amount and its rounding, the recurrence stated once, the first period (and the first period
after the grace period) with the numbers substituted, the last period with the final
adjustment, and the totals. With `every_amount` the first periods show the interest before and
after its rounding, and a last step gives the net rounding of interest,
$\sum_k (I_k - i\,D_{k-1})$: how much the rounded interest differs from the unrounded interest
on the same balances. The rows carry the numbers of every period.

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | Principal 0 or negative, `number_of_instalments` 0 or above 10000, an incomplete or double rate form, `regime` missing or unknown, `rounding` missing under `contractual` or given under `analytical`, `rounding.applies_to` missing under `contractual` (the fix names both modes), rounding without a mode or with more than 6 decimal places, a field missing or unknown, or, with `every_amount`, a principal or balloon amount with more decimal places than `decimal_places` (at the amount, with `/rounding/decimal_places` in `pointers`) |
| `FM-E003` | `periodic_rate` is −100% or lower, or `rate` is at or below −100% per compounding period ($r \le -m$, compared on the rate as given); the message names the field, `/periodic_rate` or `/rate` |
| `FM-E020` | The balloon amount is negative, not lower than the principal, or given with `bullet` |
| `FM-E022` | The grace period is not lower than the number of instalments, or is given with `bullet`; out of range, `expected` and `fix` state the grace periods accepted, a whole number from 0 to n − 1, and a negative or too large whole number is refused with the same range |
| `FM-E023` | The balance would become negative before the last row, the last principal portion would be negative or the last instalment zero or negative, or a principal portion of an amortising row before the last would be zero or negative under `contractual` (below zero under `analytical`): rounding too coarse for the loan. Under `contractual` at `/rounding/decimal_places` with `/number_of_instalments` in `pointers`, the message naming the period and its amounts: round to more decimal places, or use fewer instalments. Under `analytical`, whose scale is derived, at `/number_of_instalments` with `/regime` in `pointers`: use fewer instalments. Grace rows at a periodic rate of zero, whose payment is 0, are kept and named by a convention |
| `FM-W024` (warning) | The periodic rate is below zero: the interest is below zero and a principal portion exceeds its instalment wherever it is; the closing at zero, the row identities and the sum of the principal portions hold at every rate |
| `FM-E008` | With `reason` `range`, a field to change and a `fix` that names every field. A French schedule whose level instalment cannot be held, because the periodic rate is so close to −100% that the annuity factor exceeds the decimal range, about $7.9 \times 10^{28}$ (for example a continuous rate of −65 in form (a)), or whose balloon amount has a present value beyond the range: at the rate field given (`/rate` or `/periodic_rate`), with `/compounding` and `/payment_frequency` in form (a), `/number_of_instalments` and, for the balloon, `/balloon_amount` in `pointers`, as in [`loans.instalment`](loans-instalment.md#errors). A rate of form (a) that cannot be converted, as in [`rates.convert`](rates-convert.md#errors). An instalment, a row or a total beyond the range: at `/principal`, with the rate fields, `/number_of_instalments` and `/balloon_amount` when given; with `rounding`, when the same schedule in the analytical regime fits, at `/rounding`, since a rounded amount moves the balance by its rounding error, compounded every period. The instalment is never returned as 0. With `every_amount`, an amount that a decimal cannot hold exactly to `decimal_places` (see [Accuracy](#accuracy)): at `/principal`, with `/rounding/decimal_places` and `/number_of_instalments` in `pointers` |

## Accuracy

The level instalment of a French schedule is the one of `loans.instalment`: one exact rational,
rounded once
([precision of computed values](../concepts/determinism.md#precision-of-computed-values)).
It is computed at a fixed width of 256 bits with a proven bound of its error, and exactly only
when that bound cannot decide the rounding (ADR 0019): the result is the exact one in every
case. Measured in a release build on 150,000 at a periodic rate of 28 decimal places, one
evaluation including the start of the process: about 4 ms at 360, 1,000 and 10,000 periods for
`loans.instalment` (as before version 4; about 0.9 s at 10,000 periods by the exact path
alone), and 8 ms, 11 ms and 71 ms for a French schedule in version 5, which also holds the sum
of the principal portions exactly (measured on 2026-12-27; 7 ms, 10 ms and 80 ms in version 4 and
8 ms, 13 ms and 98 ms in version 3, each on the machine of its own measurement).
The cost applies to every evaluation, so it is multiplied by the evaluations of
`analysis.goal_seek`, `analysis.sensitivity`, `analysis.scenarios` and `analysis.tornado`.

Each period uses one multiplication and two subtractions, each rounded at most once: the
instalment is the interest portion plus the principal portion, and each closing balance is the
principal less the principal portions so far, P − (principal_1 + … + principal_k), held exactly
and rounded once (SPEC-0009 R35). Every row holds within $10^{-26}$ of the principal: instalment =
interest portion + principal portion and closing balance = opening balance − principal portion.
The principal portions add up to the principal except for the one rounding of the last opening
balance, which the last principal portion repays: on 512 seeded schedules (the three types, grace
periods, balloon amounts and rounding, up to 120 periods) the exact sum of the reported principal
portions differs from the principal in 118, by at most $2.2 \times 10^{-27}$ of the principal
(asserted by `crates/fairmark-core/tests/properties.rs`; version 4, which rounded each balance from
the one before it, differed in 246); for 150,000 at 0.5% over 360 periods it is exact.
`totals.principal` is the exact sum of the rows rounded once. The closing balance of the last row
is always exactly zero, by construction: the last period repays the opening balance. These
figures describe `constant_amount`; under `analytical` and `every_amount` every amount is a whole
multiple of the unit of the grid and every identity is exact: on the 512 seeded schedules, the
analytical ones close exactly, and the 27 whose principal portions differ from the principal are
all under `constant_amount` (118 in version 5, when the schedules without rounding were computed
at 28 significant digits).

Under `analytical` the instalment is rounded once to the scale, and the last period pays the
balance actually left: the final adjustment is a multiple of $u = 10^{-s}$ and at most
$u \sum_{m=0}^{n-g-1} (1 + i)^m$ (plus one unit) at a rate of zero or above. Measured on a principal
of 150,000 (`schedule_exact` of `scripts/reference_loans.py`, equal to the engine): $1.77 \times
10^{-18}$ on 360 monthly periods at 0.5% ($s = 20$); $7.7 \times 10^{-12}$ at 10000 periods at
0.1% ($s = 18$); $2.6 \times 10^{-11}$ at 25% over 100 periods; $-5.1 \times 10^{-9}$ at 1.9% over
1200 periods and $-3.8 \times 10^{-10}$ at 5% over 470 periods. Version 5, at 28 significant
digits, gave $2.8 \times 10^{-23}$, $5.4 \times 10^{-20}$, $6.8 \times 10^{-15}$ and below
$10^{-18}$ of the principal for the last two: the analytical regime makes every identity exact at
the cost of a larger final adjustment on long loans. At 5% over 1200 periods the exact level
instalment exceeds 7,500 by less than one unit of the scale, so every principal portion before the
last is 0 and the last row repays 150,000, named by a convention (version 5: about −11). On a grid
of long loans the largest adjustment measured is 1,832,767,669 units of the scale, within the
bound (`crates/fairmark-core/tests/loans_regimes.rs`). In practice: a 30-year monthly loan at 15%
a year has $(1 + i)^n$ of about 88, far inside the range.

The present value of the instalments at the periodic rate, recomputed at 80 digits from the rows as
returned, was measured against the principal on 200 seeded schedules without rounding, now
analytical (seed 20261219: the three types, grace periods and balloon amounts, 1 to 3,000
periods, periodic rates from −4.99% to 4.99% and of ±$10^{-9}$ to ±$10^{-7}$). It differs from the
principal by the discounted net rounding of interest (R48): at a rate of zero or above within
$4 \times 10^{-23}$ of the principal; at a negative rate, where each discount factor
$(1 + i)^{-k}$ is above 1 and amplifies the roundings, within $7 \times 10^{-15}$ while
$(1 + i)^{-n} \le 10^{10}$, and without a useful bound beyond: a fixed amortisation schedule of
150,000 at $-4.83\%$ over 2,017 periods, where $(1 + i)^{-n}$ is about $2.3 \times 10^{43}$, gives
about $3.1 \times 10^{18}$ times the principal (version 5: $9.3 \times 10^{10}$, version 4:
$1.3 \times 10^{13}$). Four of the 200 schedules, at negative rates, are refused. The guarantees at
a negative rate, one by one: the closing at exactly zero, the row identities and the sum of the
principal portions hold (under `analytical` and `every_amount`); equal instalments after the grace
period hold; a principal portion below its instalment does not hold where the interest is below
zero; a present value equal to the principal within a small bound does not hold beyond
$(1 + i)^{-n} = 10^{10}$. `python/tests/test_reference_loans.py` asserts these bounds and this
example, the 360-period case and the final adjustments above. The golden cases are checked to
$10^{-20}$, or exactly where every value is a terminating decimal.

With `every_amount` there is no arithmetic error to bound: every interest portion is rounded
once from its exact value, and every other amount is a sum or a difference of whole multiples
of $10^{-d}$, computed exactly in units of $10^{-d}$. A decimal holds such an amount while its
value times $10^d$ is at most about $7.9 \times 10^{28}$: about $7.9 \times 10^{22}$ at
$d = 6$, $7.9 \times 10^{26}$ at $d = 2$. A total can cross that limit before the principal
does. Beyond it the schedule is refused with `FM-E008` at `/principal`, with
`/rounding/decimal_places` and `/number_of_instalments` in `pointers`, never rounded. The final adjustment then differs from the one of
`constant_amount` by at most $\frac{1}{2}10^{-d}\sum_{m=0}^{n-g-1}(1+i)^m$ for a French
schedule at a rate of zero or above (each rounding moves the balance by at most half a unit,
compounded to the last period), and not at all for the two other types. The interest
portions of the two values differ by at most $\frac{1}{2}10^{-d}$ in a period when the rate is
given per period; with the exact quotient $r / m$, by at most
$\frac{1}{2}10^{-d} + 5 \times 10^{-29} D_{k-1}$ plus half a unit of the last digit of the
interest of `constant_amount`, which uses the periodic rate as held.

## Verified against

- Golden cases of Amendment B (SPEC-0009 AC33 to AC47), tolerance 0, from the exact-rational
  reference `scripts/reference_loans.py` and the hand derivations of the spec, each checked by its
  present value: analytical and contractual French schedules in arrears and in advance, at −10%,
  with a grace period, bullet in advance with its maturity row, and the balloon amount at $t = n$.
- Two textbook worked examples, within half a cent: Valerie Watts, *Business and Financial
  Mathematics* (Fanshawe College Pressbooks), section 6.1, the 50,000 business loan; Jean-Paul
  Olivier, *Business Math: A Step-by-Step Handbook* (Lyryx Learning, 2018 Revision A), Example
  13.3A.
- Golden cases in `tests/golden/loans.amortisation_schedule/`: the ECMA-376 worked examples of
  the principal portion and an independent 50-digit reference (`scripts/reference_loans.py`),
  which is also compared row by row on random loans of the three types.
- With `every_amount`: the Watts loan re-derived to the cent, a synthetic monthly mortgage of
  144 rows laid out as the amortisation table of the European Standardised Information Sheet
  (declared synthetic in its golden case), and the tie cases of both modes, against an exact
  rational reference (`scripts/reference_loans.py`, `fractions.Fraction`), also compared on
  random loans. No published bank schedule has been verified against this option yet.
- The interest-portion and principal-portion functions of `numpy_financial` for French
  schedules without rounding.
