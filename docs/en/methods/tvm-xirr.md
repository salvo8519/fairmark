# Internal rate of return of dated flows (`tvm.xirr`)

Finds the annual rate at which the net present value of dated cash flows is zero. It is the
dated counterpart of [`tvm.irr`](tvm-irr.md): use it for investments whose flows do not fall
on regular periods, such as a fund commitment with irregular calls and distributions. The
solver is deterministic, refuses inputs for which more than one rate solves the equation, and
states whether the rate it returns is proven unique. With the defaults, the result is that of
the spreadsheet `XIRR` function.

Method version: 6. Version 6 sets to zero the net present value of `tvm.xnpv` version 4, the
exact sum of the present values rounded once (the totals rule), so `xnpv_at_xirr` stays the
`xnpv` of `tvm.xnpv` at the returned rate; `xnpv_at_xirr` and the last digit of `xirr` can
move ([migration](../reference/migration.md#the-irr-of-the-totals-rule)). Version 5 reports `solver`
as a fixed list of values, `newton`, `bisection`
or `grid_exact_root`, the names of [`tvm.irr`](tvm-irr.md) and of the DCF methods; version 4
wrote the text "grid (exact root)" for an exact grid root. No number changes
([migration](../reference/migration.md#the-ratio-given-and-one-name-per-solver)). Version 4 accepts every iterate inside the domain of the rate being
solved, $r > -m$ with $m$ compounding periods a year and no bound with continuous compounding,
where version 3 refused any iterate at or below −1: with $m > 1$ a rate between $-m$ and −1 is
now found (for example −1.1158 with monthly compounding for −100 followed by +31 a year later),
and `solver`, `iterations` and some results change. The net present value is the function of
[`tvm.xnpv`](tvm-xnpv.md) version 3, so `xnpv_at_xirr` is exactly the `xnpv` of `tvm.xnpv` at
the returned rate. Version 3 changes the contract, not the numbers: `null` is read as not given,
decimal strings follow the number grammar published in the input schema and it marks the amount
fields with `x-fairmark-unit`. See the [migration from 0.1.0-alpha.1](../reference/migration.md).
Version 2 refuses a `guess` outside the domain of the rate (the guess per
compounding period at or below −100%) with `FM-E003` before any iteration; version 1 ignored
such a guess. Results for any other guess are unchanged.

## Formula

Finds $r$ such that

$$
\sum_{j} CF_j \cdot DF(r, t_j) = 0,
\qquad t_j = \text{year fraction}(D_1, D_j)
$$

where $D_1$ is the earliest flow date and $DF$ is the discount factor of
[`tvm.xnpv`](tvm-xnpv.md): $(1 + r/m)^{-m t}$, or $e^{-r t}$ with continuous compounding.
With the defaults (Actual/365 (Fixed), annual compounding):

$$
\sum_{j} \frac{CF_j}{(1 + r)^{(D_j - D_1)/365}} = 0
$$

## Example

An outflow of 10,000 on 1 January 2008 and four inflows to 1 April 2009.

```python
from decimal import Decimal

import fairmark as fm

flows = [
    ("2008-01-01", -10000),
    ("2008-03-01", 2750),
    ("2008-10-30", 4250),
    ("2009-02-15", 3250),
    ("2009-04-01", 2750),
]
r = fm.tvm.xirr(flows)
assert abs(r.xirr - Decimal("0.37336253351883151031")) < Decimal("1e-15")
assert abs(r.xirr - Decimal("0.373362535")) < Decimal("0.00000001")  # published value
assert r.uniqueness_verified                # one sign change in date order
print(r.solver, r.iterations, r.tolerance)  # newton 6 1E-18
print(r.xnpv_at_xirr)                       # about zero: check of the result
```

The published value is 0.373362535. Excel stops iterating when the rate is accurate to
0.000001 percent, so its ninth decimal is not significant: the exact value is
0.37336253351883..., which rounds to 0.373362534 at nine decimals.

## Solver

The same deterministic solver as [`tvm.irr`](tvm-irr.md#solver), with two differences:

- **The grid is defined on effective annual rates** (−0.99, −0.95, −0.90 to 1.00 step 0.05,
  1.25 to 10 step 0.25) and converted to the chosen compounding before the scan. The range of
  economic rates scanned, and therefore the verdict on uniqueness, does not depend on how the
  rate is quoted. When one root is found, `explain` shows where: the grid point, or the two
  rates of the grid interval with the XNPV at each of them.
- **Sign changes are counted on the flows in date order**; the flows of one instant under the
  day count are netted first, each net the exact sum of its amounts rounded once (version 6),
  so a net that is not zero keeps the sign of the exact net.

As in `tvm.irr`, the result of Newton's method is accepted only inside the closed interval
[lower rate, upper rate] of the grid, ends included; otherwise bisection runs inside the
interval. An iterate is accepted only inside the domain of the rate, compared on the rate
itself: above $-m$ with $m$ compounding periods a year (−1 annual, −12 monthly), any rate with
continuous compounding. Each evaluation is the XNPV of `tvm.xnpv`, and Newton's step uses the
slope computed from the same present values.

The uniqueness rule is the one of `tvm.irr`: more than one root found, an odd gap between the
sign changes $s$ and the roots found, or no root found with $s > 1$ give `FM-E011`. One root
found with an even, positive gap is returned with `uniqueness_verified = false`, because
further rates in pairs cannot be excluded. With $s = 1$ the rate is proven unique.

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `cash_flows` | Dated flows `{date, amount}`, in any order; at least one positive and one negative amount | required |
| `day_count` | `act_365_fixed`, `act_360`, `act_act_isda`, `thirty_360` or `thirty_e_360` | `act_365_fixed` |
| `compounding` | Compounding of the returned rate: `annual`, `semi_annual`, `four_monthly` (3 a year), `quarterly`, `bimonthly` (every two months, 6 a year), `monthly` or `continuous` | `annual` |
| `guess` | Starting point for Newton's method, annual decimal fraction in the compounding of the result, greater than $-m$, with $m$ the compounding periods a year (−1 annual, −2 semi-annual, −3 four-monthly, −4 quarterly, −6 bimonthly, −12 monthly; no bound for continuous) | `0.10` |

A default applied to a field not given is listed in `meta.defaults_applied` and reported
first in `explain.conventions` (see [audit trail](../concepts/audit-trail.md)).

## Outputs

| Field | Meaning |
| --- | --- |
| `xirr` | Annual rate at which XNPV is zero, decimal fraction, with the chosen compounding |
| `uniqueness_verified` | `true` when no other rate can solve the equation; `false` when further rates in pairs cannot be excluded |
| `xnpv_at_xirr` | XNPV at the returned rate (about zero) |
| `solver` | The solver that produced the rate: `newton`, `bisection` or `grid_exact_root`, the same values as `tvm.irr`; a value may be added later, never renamed |
| `iterations` | Iterations of the solver that produced the result |
| `tolerance` | Stopping rule on the step of the rate, $10^{-18}$ |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Day count | five day counts, see [`dates.year_fraction`](dates-year-fraction.md) | Actual/365 (Fixed), the ECMA-376 spreadsheet default |
| Compounding | annual, semi-annual, four-monthly, quarterly, bimonthly, monthly, continuous | annual, the ECMA-376 spreadsheet default |
| Time origin | earliest flow date | fixed |
| Solver grid | effective annual rates −0.99 to 10, converted to the compounding | fixed |
| Stopping rule | step on the rate at most $10^{-18}$, at most 200 iterations | fixed |
| Newton starting point | `guess` | `0.10` |

Each convention is reported with whether it was given or is the default, and the result
states whether uniqueness is proven or not verified, with the reason.

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | A field is missing or unknown, or a convention is not one of the listed options |
| `FM-E002` | `cash_flows` is empty |
| `FM-E003` | `guess` is $-m$ or lower, with $m$ the compounding periods a year (with annual compounding, `guess` ≤ −1): Newton's method cannot start there; the message names `/guess` and suggests a guess near the expected rate or leaving out `guess` to use the default 0.1. Checked before any iteration |
| `FM-E005` | No root was bracketed on the grid and Newton's method from `guess` did not converge; the rate may lie outside the decimal range or far from `guess`: give a `guess` near the expected rate. When it does not converge because a flow of an instant of several flows has a present value beyond the decimal range at the trial rates, the message names that flow (`pointer` `/cash_flows/k/amount`) and the `fix` asks for the flows of that instant netted in one amount: the solved function is the XNPV of the flows as given, as `tvm.xnpv` computes it, so netting them in the input is what lets the solver evaluate it there |
| `FM-E006` | `cash_flows` has no positive or no negative amount, as given or after the flows of one instant under the day count are netted (the message says which); after netting, `pointers` names the dates of the flows netted together and `/day_count` when given, and the `fix` names those dates |
| `FM-E008` | The net of the flows of one instant is beyond the decimal range, about $7.9 \times 10^{28}$: at `/cash_flows`, with `reason` `range` and `/day_count` in `pointers` when given; or the XNPV at a rate of the bisection, or at the rate found when it is checked, exceeds the decimal range: `reason` `range` at `/cash_flows`, `expected` `flows whose net present value at the rates searched is at most about 7.9 × 10^28 in absolute value`, and a `fix` that names `/cash_flows` |
| `FM-E009` | A date is malformed, does not exist or is outside 1900-01-01 to 2199-12-31 |
| `FM-E011` | No single rate can be isolated: several rates set XNPV to zero, a repeated root is possible, or another rate is known to exist beside the one found; the message lists the intervals and suggests `tvm.npv` at the cost of capital or `tvm.mirr` with explicit rates |

The rate search treats a trial rate whose XNPV exceeds the decimal range as a rate it cannot
evaluate and tries others. Two steps cannot skip a rate: the bisection inside the grid interval
that holds the root, and the check of the XNPV at the rate found. If either met a value beyond
the range, the error would be the located `FM-E008` of the table, at `/cash_flows`: the flows
set both the rate and the size of the value, and `guess` moves neither. No input is known to
reach either step.

## Accuracy

Each evaluation is that of `tvm.xnpv`: every present value is computed from the exact year
fraction of the day count and rounded once, the correctly rounded value at a whole number of
compounding periods and within one unit of its last digit at a fraction of a period or with
continuous compounding ([precision of computed values](../concepts/determinism.md#precision-of-computed-values)).
`xnpv_at_xirr` equals the `xnpv` of `tvm.xnpv` at the returned rate, digit for digit. The tolerance of
$10^{-18}$ is a stopping rule on the step of the rate, not an error bound, and accuracy is
lower near a double root. The full-precision golden case is checked to $10^{-19}$.

Present values below the decimal precision are 0 (each present value is rounded once): at
extreme scales, for example a tiny flow far in the future at a high trial rate, they flatten
the function, so the rate returned is then a root of the XNPV of the rounded present values,
which the exact XNPV can miss by the size of the terms rounded to 0.

## Verified against

- Published example: ECMA-376 / Excel `XIRR` example, 0.373362535.
- Agrees with the `XIRR` function of Excel and LibreOffice and with `pyxirr.xirr`.
- Day counts: definitions of the 2006 ISDA Definitions, section 4.16.
