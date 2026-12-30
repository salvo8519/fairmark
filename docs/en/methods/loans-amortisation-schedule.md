# Amortisation schedule (`loans.amortisation_schedule`)

Returns the amortisation schedule of a loan: for every period the instalment, the interest
portion, the principal portion and the outstanding balance, with the totals and the
final adjustment that brings the balance exactly to zero. Three amortisation types are
available, with an optional initial interest-only period and an optional balloon amount. Use
it to feed the interest of each year and the outstanding debt into a business plan and the net
financial position, or to reconcile a schedule with the bank's.

Method version: 5. Version 5 computes each closing balance as the principal less the principal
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
| `bullet` | nothing but the interest: the full principal is repaid with the last instalment | bullet |

## Formula

With the periodic rate $i$, $n$ instalments (the full term), $g$ interest-only periods at the
start (principal grace period) and a balloon amount $B$ repaid with the last instalment, each
period $k$ starts from the opening balance $D_{k-1}$ ($D_0 = P$):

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
reported as `final_adjustment`. Without rounding it is zero up to the last digits of the
arithmetic; with rounding it absorbs the accumulated rounding.

**Rounding.** When chosen, rounding applies to the amount the type keeps constant, so the type
keeps its meaning: the instalment of a French schedule, the principal portion of a fixed
amortisation schedule. The rounded amount is its exact value rounded once: the exact rational
level instalment of [`loans.instalment`](loans-instalment.md), or $(P - B) / (n - g)$ for the
principal portion; never a 28-digit decimal rounded again. With
`applies_to` `constant_amount`, the default, interest portions are
not rounded, and a bullet schedule, which has no constant amount other than its interest, is
not changed by rounding.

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

**Rounding too coarse for the loan.** With rounding, every principal portion after the grace
period and before the last period must be positive: a rounded instalment that does not exceed
the interest of a period, or a rounded principal portion of zero, would leave the whole
principal to the last instalment. Such a schedule is refused with `FM-E023`, naming the first
such period and its amounts; round to more decimal places or use fewer instalments.

Instalment $k$ is paid at the end of period $k$ (time $k$): the method supports payments in
arrears only.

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
    amortisation_type="french", timing="ordinary", decimal_places=2, rounding_mode="half_up",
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
    amortisation_type="fixed_amortisation_schedule", timing="ordinary",
)
assert [row["principal_portion"] for row in fixed.rows] == [Decimal(15000)] * 8
assert fixed.totals["interest"] == Decimal(8100)

# Two interest-only months, then a French schedule with a balloon of 20% of the principal.
grace = fm.loans.amortisation_schedule(
    100000, 60, rate="0.048", compounding="monthly", payment_frequency="monthly",
    amortisation_type="french", timing="ordinary", principal_grace_periods=2,
    balloon_amount=20000,
)
assert grace.rows[0]["instalment"] == Decimal(400)
assert grace.rows[-1]["balloon_amount"] == Decimal(20000)
assert abs(grace.final_adjustment) < Decimal("1e-18")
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
    amortisation_type="french", timing="ordinary", decimal_places=2, rounding_mode="half_up",
    rounding_applies_to="every_amount",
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

With the default, `constant_amount`, the balance after period 3 is about 25,931.2662 and the
last instalment about 9,082.2571: the balances differ by less than one cent in every period
and the last instalment by about 0.0071.

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `principal` | Amount borrowed, currency units, greater than 0 | required |
| `rate`, `compounding`, `payment_frequency` | Annual borrowing rate with its compounding and the instalments per year (form a); the values are those of [`loans.instalment`](loans-instalment.md), including `four_monthly` (3 a year) and `bimonthly` (6 a year) | one rate form required |
| `periodic_rate` | Rate per payment period, decimal fraction, greater than −1 (form b) | one rate form required |
| `number_of_instalments` | Full term, grace periods included, from 1 to 10000 | required |
| `timing` | `ordinary` (in arrears); `due` is not accepted by this method version | required |
| `amortisation_type` | `french`, `fixed_amortisation_schedule` or `bullet` | required |
| `principal_grace_periods` | Interest-only periods at the start, lower than `number_of_instalments`; not with `bullet` | `0` |
| `balloon_amount` | Principal repaid with the last instalment, $0 \le B < P$; not with `bullet` | `0` |
| `rounding` | `decimal_places` (0 to 6) and `mode` (`half_up` or `half_even`), both required; `applies_to`, `constant_amount` or `every_amount` | none; `applies_to`: `constant_amount`, listed in `meta.defaults_applied` |

The rate forms are described in [`loans.instalment`](loans-instalment.md).

## Outputs

| Field | Meaning |
| --- | --- |
| `periodic_rate` | Rate per payment period used |
| `rows` | One row per period: `period`, `time`, `instalment`, `interest_portion`, `principal_portion`, `outstanding_balance`, and `balloon_amount` in the last row |
| `totals` | `instalments`, `interest` and `principal` (the principal portions add up to the principal within $10^{-26}$ of the principal, not exactly: see [Accuracy](#accuracy)) |
| `final_adjustment` | Last instalment less the balloon amount less the regular instalment of the last period |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Rate form | (a) annual rate with compounding and payment frequency, or (b) periodic rate | exactly one, required |
| Timing | in arrears: instalment $k$ at time $k$ | required, `ordinary` only |
| Amortisation type | `french`, `fixed_amortisation_schedule`, `bullet` | required |
| Principal grace period | 0 to $n - 1$ interest-only periods | 0, listed in `meta.defaults_applied` |
| Balloon amount | $0 \le B < P$, repaid with the last instalment | 0, listed in `meta.defaults_applied` |
| Rounding | none, or 0 to 6 decimal places with `half_up` or `half_even`, on the instalment (`french`) or the principal portion (`fixed_amortisation_schedule`) | none |
| Rounding applies to | `constant_amount` (the amount above only) or `every_amount` (also the interest portion of each period; the last instalment absorbs the residual) | `constant_amount` when `rounding` is given, reported as default |
| Interest of a period | periodic rate × opening balance (compound interest); not rounded, or with `every_amount` rounded once from the exact product (the exact quotient $r / m$ in form (a) when the compounding equals the payment frequency) | fixed, reported |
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
| `FM-E001` | Timing `due`, principal 0 or negative, `number_of_instalments` 0 or above 10000, an incomplete or double rate form, rounding without a mode or with more than 6 decimal places, a field missing or unknown, or, with `every_amount`, a principal or balloon amount with more decimal places than `decimal_places` (at the amount, with `/rounding/decimal_places` in `pointers`) |
| `FM-E003` | `periodic_rate` is −100% or lower, or `rate` is at or below −100% per compounding period ($r \le -m$, compared on the rate as given); the message names the field, `/periodic_rate` or `/rate` |
| `FM-E020` | The balloon amount is negative, not lower than the principal, or given with `bullet` |
| `FM-E022` | The grace period is not lower than the number of instalments, or is given with `bullet`; out of range, `expected` and `fix` state the grace periods accepted, a whole number from 0 to n − 1, and a negative or too large whole number is refused with the same range |
| `FM-E023` | With rounding, the balance would become negative before the last period, the last principal portion or instalment would be negative, or a principal portion after the grace period and before the last period would be zero or negative (rounding too coarse for the loan; the last case at `/rounding/decimal_places` with `/number_of_instalments` in `pointers`, the message naming the period and its amounts). Round to more decimal places, or use fewer instalments |
| `FM-E008` | With `reason` `range`, a field to change and a `fix` that names every field. A French schedule whose level instalment cannot be held, because the periodic rate is so close to −100% that the annuity factor exceeds the decimal range, about $7.9 \times 10^{28}$ (for example a continuous rate of −65 in form (a)), or whose balloon amount has a present value beyond the range: at the rate field given (`/rate` or `/periodic_rate`), with `/compounding` and `/payment_frequency` in form (a), `/number_of_instalments` and, for the balloon, `/balloon_amount` in `pointers`, as in [`loans.instalment`](loans-instalment.md#errors). A rate of form (a) that cannot be converted, as in [`rates.convert`](rates-convert.md#errors). An instalment, a row or a total beyond the range: at `/principal`, with the rate fields, `/number_of_instalments` and `/balloon_amount` when given; with `rounding`, when the same schedule without rounding fits, at `/rounding`, since a rounded amount moves the balance by its rounding error, compounded every period. The instalment is never returned as 0. With `every_amount`, an amount that a decimal cannot hold exactly to `decimal_places` (see [Accuracy](#accuracy)): at `/principal`, with `/rounding/decimal_places` and `/number_of_instalments` in `pointers` |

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
is always exactly zero, by construction: the last period repays the opening balance.

The instalment itself is stored with 28 to 29 significant digits. The last period pays the balance
actually left, so the final adjustment absorbs that storage error, amplified by $(1 + i)$ per
period. Measured without rounding on a principal of 150,000: about $2.8 \times 10^{-23}$ on 360
monthly periods at 0.5%; $5.4 \times 10^{-20}$ at 10000 periods at 0.1%; $6.8 \times 10^{-15}$ at
25% over 100 periods (version 4, which also rounded each balance from the one before it: $3 \times
10^{-22}$, $8 \times 10^{-19}$ and $1.3 \times 10^{-14}$). It stays below $10^{-18}$ of the
principal while $(1 + i)^n \le 10^{10}$ (for example 1200 periods at 1.9%, or 470 periods at 5%);
beyond that it grows with $(1 + i)^n$, to about −11 at 5% over 1200 periods (397 in version 4),
which is the consequence of the last digit of the instalment, not of the recurrence. In practice: a
30-year monthly loan at 15% a year has $(1 + i)^n$ of about 88, far inside the range. With rounding,
the adjustment is dominated by the rounding itself.

The present value of the instalments at the periodic rate, recomputed at 80 digits from the rows as
returned, was measured against the principal on 200 seeded schedules without rounding (seed
20261219: the three types, grace periods and balloon amounts, 1 to 3,000 periods, periodic rates
from −4.99% to 4.99% and of ±$10^{-9}$ to ±$10^{-7}$). At a rate of zero or above it equals the
principal within $5 \times 10^{-26}$ of the principal. At a negative rate each discount factor $(1 +
i)^{-k}$ is above 1 and amplifies the last stored digit of the rows: within $10^{-19}$ of the
principal while $(1 + i)^{-n} \le 10^{10}$, and without a useful bound beyond: a fixed amortisation
schedule of 150,000 at $-4.83\%$ over 2,017 periods, where $(1 + i)^{-n}$ is about $2.3 \times
10^{43}$, gives about $9.3 \times 10^{10}$ times the principal ($1.3 \times 10^{13}$ in version 4).
`python/tests/test_reference_loans.py` asserts these bounds and this example, the 360-period case
and the final adjustments above. The golden cases are checked to $10^{-20}$, or exactly where every
value is a terminating decimal.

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
