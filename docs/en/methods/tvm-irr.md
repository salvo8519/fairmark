# Internal rate of return (`tvm.irr`)

Finds the rate per period at which the net present value of a periodic cash flow series is
zero. The solver is deterministic: it scans a fixed grid of rates, refuses inputs for which
more than one rate solves the equation, and states whether the rate it returns is proven
unique. For flows on calendar dates use [`tvm.xirr`](tvm-xirr.md); to state the finance and
reinvestment rates explicitly use [`tvm.mirr`](tvm-mirr.md).

Method version: 7. Version 7 sets to zero the net present value of `tvm.npv` version 5, the
exact sum of the present values rounded once (the totals rule), so `npv_at_irr` stays the
`npv` of `tvm.npv` at the returned rate; `npv_at_irr` and the last digit of `irr` can move
([migration](../reference/migration.md#the-irr-of-the-totals-rule)). Version 6 reports `solver` as a
fixed list of values, `newton`, `bisection`
or `grid_exact_root`, the names [`dcf.fcff`](dcf-fcff.md) and [`dcf.fcfe`](dcf-fcfe.md) use for
the same solver; version 5 wrote the text "grid (exact root)" for an exact grid root. No number
changes ([migration](../reference/migration.md#the-ratio-given-and-one-name-per-solver)). Version 5 evaluates the net present value with the function of
[`tvm.npv`](tvm-npv.md) version 4, each flow divided by its compounding factor and rounded once,
so `npv_at_irr` is exactly the `npv` of `tvm.npv` at the returned rate; the slope of Newton's
method comes from the same present values. `npv_at_irr` and the last digits of `irr` can
change, and an input whose root Newton's method could not reach before, because the slope
rounded to zero, can now return a rate. Version 4 changes the contract, not the numbers: `null` is read as not given,
decimal strings follow the number grammar published in the input schema and it marks the amount
fields with `x-fairmark-unit`. See the [migration from 0.1.0-alpha.1](../reference/migration.md).
Version 3 refuses a `guess` at or below −100% with `FM-E003` before any
iteration; version 2 ignored such a guess (Newton's method failed at once and the solver fell
back to bisection, or returned `FM-E005`). Results for any other guess are unchanged. Version 2
added the grid scan, the uniqueness check, the output `uniqueness_verified` and the error
`FM-E011`. Inputs with one sign change and an IRR inside the grid range give the same result as
version 1; inputs whose only rate lies outside the grid while the flows change sign more than
once now return `FM-E011`, and results at negative rates can differ in the last digits (discount
factors are computed from the reciprocal of the base).

## Formula

Finds $r$ such that

$$
\sum_{t=0}^{n} \frac{CF_t}{(1+r)^t} = 0
$$

The first cash flow occurs at $t = 0$, as in [`tvm.npv`](tvm-npv.md).

## Example

```python
from decimal import Decimal

import fairmark as fm

r = fm.tvm.irr([-1000, 300, 400, 500])
print(r.irr)                  # 0.0889633946933499353177656797
print(r.uniqueness_verified)  # True: one sign change in the flows
print(r.solver, r.iterations) # newton 5
assert abs(r.irr - Decimal("0.088963394693")) < Decimal("0.000000000001")

# Flows -100, 230, -132 have two IRRs, 10% and 20%: the engine refuses to choose.
try:
    fm.tvm.irr([-100, 230, -132])
except fm.FairmarkError as err:
    assert err.code == "FM-E011"
    print(err.message)  # no single rate can be isolated: the grid finds roots in {0.1}, {0.2}; ...

# Three sign changes, one rate isolated on the grid (50%); a further pair cannot be excluded.
# Here a pair exists (11% and 12%), so the result is flagged.
flagged = fm.tvm.irr(["-1", "3.73", "-4.5882", "1.8648"])
assert not flagged.uniqueness_verified
print(flagged.conventions[-1])  # uniqueness not verified: the flows change sign 3 times; ...
```

## Solver

1. **Grid scan.** NPV is evaluated on a fixed grid of rates per period (the period of the cash
   flows): −0.99, −0.95, then −0.90 to 1.00 in steps of 0.05, then 1.25 to 10 in steps of 0.25
   (ADR 0008). A grid point where the calculation overflows is skipped. Each sign change
   between consecutive grid points, and each grid point where NPV is exactly zero, is a root
   found. When one root is found, `explain` shows where: the grid point, or the two rates of
   the grid interval with the NPV at each of them.
2. **Uniqueness check.** The roots found are compared with the number $s$ of sign changes in
   the flows. By Descartes' rule of signs the number of rates above −100% is $s$ minus an even
   number. Hence:

    | Roots found on the grid | Sign changes $s$ | Result |
    | --- | --- | --- |
    | more than one | any | `FM-E011`, with the intervals |
    | one | $s - 1$ odd | `FM-E011`: at least one more rate exists |
    | none | $s > 1$ | `FM-E011`: zero or several rates exist |
    | one | $s - 1$ even and positive | rate returned, `uniqueness_verified = false` |
    | one or none | $s = 1$ | rate returned, `uniqueness_verified = true` |

3. **Refinement.** With one interval, Newton's method starts from `guess` (default `0.10`)
   and its result is accepted only inside the closed interval [lower rate, upper rate], ends
   included; otherwise bisection runs inside the interval. A root exactly on a grid point is returned as is (solver `grid_exact_root`).
   With no interval and $s = 1$, Newton's method from `guess` is accepted only if it
   converges; otherwise `FM-E005`.
4. **Stopping rule.** Iteration stops when the step on the rate is at most $10^{-18}$, at most
   200 iterations per stage.
5. **Domain.** An iterate is accepted only if it is above −1 (−100%), compared on the rate
   itself. Each evaluation is the net present value of `tvm.npv`, and Newton's step uses the
   slope $-\sum_t t \cdot PV_t / (1 + r)$ computed from the same present values.

The remaining limit is the even gap: when one rate is found and $s - 1$ is even and
positive, further rates may exist in pairs (two roots inside one grid interval, or outside
the grid). They cannot be excluded, and the result says so through `uniqueness_verified =
false` and a convention. When the rate is ambiguous, prefer NPV at the cost of capital, or
[`tvm.mirr`](tvm-mirr.md), for the decision.

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `cash_flows` | Cash flows, the first at $t = 0$; at least one positive and one negative | required |
| `guess` | Starting point for Newton's method, decimal fraction per period, greater than −1 (−100%) | `0.10` |

A default applied to a field not given is listed in `meta.defaults_applied` and reported
first in `explain.conventions` (see [audit trail](../concepts/audit-trail.md)).

## Outputs

| Field | Meaning |
| --- | --- |
| `irr` | Internal rate of return per period, decimal fraction |
| `uniqueness_verified` | `true` when no other rate can solve the equation; `false` when further rates in pairs cannot be excluded |
| `npv_at_irr` | NPV at the returned rate (about zero) |
| `solver` | The solver that produced the rate: `newton`, `bisection` or `grid_exact_root`, the same values as `acquisition.solver` of `dcf.fcff` and `dcf.fcfe`; a value may be added later, never renamed |
| `iterations` | Iterations of the solver that produced the result |
| `tolerance` | Stopping rule on the step of the rate, $10^{-18}$ |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Value | Default |
| --- | --- | --- |
| Time origin | `cash_flows[0]` at $t = 0$ | fixed |
| Solver grid | rates per period −0.99, −0.95, −0.90 to 1.00 step 0.05, 1.25 to 10 step 0.25 | fixed |
| Solver order | Newton's method inside the root interval, bisection as fallback | fixed |
| Stopping rule | step on the rate at most $10^{-18}$, at most 200 iterations | fixed |
| Newton starting point | `guess`, reported as given or default | `0.10` |
| Uniqueness | proven, or not verified with the reason | reported on every result |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | A field is missing or unknown |
| `FM-E002` | `cash_flows` is empty |
| `FM-E003` | `guess` is −100% or lower: Newton's method cannot start there; the message names `/guess` and suggests a guess near the expected rate or leaving out `guess` to use the default 0.1. Checked before any iteration |
| `FM-E005` | No root was bracketed on the grid and Newton's method from `guess` did not converge; the rate may lie outside the decimal range or far from `guess`: give a `guess` near the expected rate |
| `FM-E006` | `cash_flows` has no positive or no negative amount |
| `FM-E008` | The net present value at a rate of the bisection, or at the rate found when it is checked, exceeds the decimal range (about $7.9 \times 10^{28}$): `reason` `range` at `/cash_flows`, `expected` `flows whose net present value at the rates searched is at most about 7.9 × 10^28 in absolute value`, and a `fix` that names `/cash_flows`. Not observed on the seeded scans described below |
| `FM-E011` | No single rate can be isolated: several rates set NPV to zero, a repeated root is possible, or another rate is known to exist beside the one found; the message lists the intervals and suggests `tvm.npv` at the cost of capital or `tvm.mirr` with explicit rates |

The rate search treats a trial rate whose present value exceeds the decimal range as a rate it
cannot evaluate and tries others, so inputs at the edge of the range end as `FM-E005` or
`FM-E011`. `FM-E008` was not observed on seeded inputs with 2 to 121 flows of either sign
and 1 to 29 digits, up to $7.9 \times 10^{28}$, half of them with a `guess` from −0.99 to 9.99
(`crates/fairmark-core/tests/irr_scan.rs`, seed `0x00150019`): every test run checks the first
500 of them and a release-mode run of the same test checks 50,000; each ends as a rate,
`FM-E005`, `FM-E006` or `FM-E011`. Two steps cannot skip a rate: the bisection inside the grid interval
that holds the root, and the check of the net present value at the rate found. If either met a
value beyond the range, the error would be the located `FM-E008` of the table, at
`/cash_flows`: the flows set both the rate and the size of the value, and `guess` moves
neither.

## Accuracy

Each NPV evaluation is that of `tvm.npv`: every present value is the correctly rounded value
of $CF_t / (1 + r)^t$ ([precision of computed values](../concepts/determinism.md#precision-of-computed-values)),
so `npv_at_irr` equals the `npv` of `tvm.npv` at the returned rate, digit for digit. The tolerance of
$10^{-18}$ is a stopping rule on the step of the rate, not an error bound: for a simple root
the returned rate is accurate to about that step, and near a double root (two rates very
close together) accuracy is lower. The golden cases are checked to $10^{-12}$.

Present values below the decimal precision are 0 (each present value is rounded once): at
extreme scales, for example a tiny flow far in the future at a high trial rate, they flatten
the function, so the rate returned is then a root of the NPV of the rounded present values,
which the exact NPV can miss by the size of the terms rounded to 0.

## Verified against

- Golden cases in `tests/golden/tvm.irr/`, including a two-rate case derived from the roots
  of the polynomial ($10\%$ and $20\%$).
- Agrees with the spreadsheet `IRR` function (Excel, LibreOffice), `numpy_financial.irr` and
  `pyxirr.irr` on single-rate inputs.
