# Payback and discounted payback (`tvm.payback`)

Returns the payback period of an investment: the number of periods, from $t = 0$, until the
cumulative cash flow recovers the investment. With a rate it also returns the discounted
payback period, the same rule on the present values. How the period of recovery is counted is
a choice the analyst always states. A series that never recovers its investment within the
horizon is a result, not an error, and never reads as zero or as the horizon.

Method version: 1. The method is in preview (status `preview`).

## Formula

For flows $CF_0, \ldots, CF_n$ with the first at $t = 0$, the cumulative cash flow is
$C_k = \sum_{t \le k} CF_t$. Let $k$ be the first period after the first negative cumulative
value at which $C_k \ge 0$. The payback period is

$$
\text{payback} =
\begin{cases}
(k - 1) + \dfrac{-C_{k-1}}{CF_k} & \text{linear} \\[1ex]
k & \text{whole period}
\end{cases}
$$

A cumulative value of exactly zero at $k$ gives $k$ under both options. With a rate $r$ per
period the discounted payback applies the same rule to $PV_t = CF_t / (1 + r)^t$ and their
cumulative sums. Each cumulative value shown is the exact cumulative value rounded once, never
the sum of the rounded values, and the recovery, and a cumulative value negative again, are
decided on the same exact values: present values of exactly 1/3 each that sum to exactly the
investment recover it at their period and show a cumulative value of 0, as the definition says,
although the sum of their rounded values is short of it by $10^{-28}$. A cumulative value below
the decimal precision is shown as 0, its step marked, and its sign is stated where it decides.
The linear period is computed from the same exact values and rounded once. `explain` shows every cumulative value as a sum, every present value as a
division and the interpolation with its numbers.

## Example

An investment of 1,000 followed by 300, 400, 500 and 200. The cumulative cash flow is
−1,000, −700, −300, 200 and 400: it is recovered during period 3, 300 of the 500 of that period
after its start.

```python
from decimal import Decimal

import fairmark as fm

flows = [-1000, 300, 400, 500, 200]

r = fm.tvm.payback(flows, interpolation="linear")
assert r.payback_period == Decimal("2.6")
assert r.recovered is True
assert r.cumulative_negative_again is False

assert fm.tvm.payback(flows, interpolation="whole_period").payback_period == 3

d = fm.tvm.payback(flows, interpolation="linear", rate="0.10")
assert d.discounted_payback_period == Decimal("3.154")

never = fm.tvm.payback([-1000, 300, 300], interpolation="linear")
assert never.payback_period is None and never.recovered is False
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `cash_flows` | Cash flows of periods 0 to n, from 1 to 10,001 of them, the first at $t = 0$; the first non-zero flow is the investment, a negative amount | required |
| `interpolation` | `linear` (the flow of the period of recovery spread evenly over the period) or `whole_period` (the recovery counted at the end of the period) | required, no default |
| `rate` | Discount rate per period, decimal fraction, greater than −1, for the discounted payback | none: the discounted outputs are not computed |

## Outputs

| Field | Meaning |
| --- | --- |
| `cumulative_cash_flows` | $C_k$ of each period, the exact sum rounded once |
| `payback_period` | Payback period, in periods from $t = 0$; `null` when not recovered (`not_defined`) or when a linear period is below the decimal precision (`out_of_range`) |
| `recovered` | True when the cumulative cash flow, after it first fell below zero, is at least zero again within the horizon (false for `[0, -100]`) |
| `cumulative_negative_again` | True when the cumulative cash flow falls below zero again after the recovery; `null` when not recovered |
| `cumulative_negative_again_period` | The first such period; `null` when there is none |
| `present_values`, `cumulative_present_values` | With `rate`: each $PV_t$, as [`tvm.npv`](tvm-npv.md) returns it, and each cumulative value, the exact sum of the exact present values rounded once |
| `discounted_payback_period`, `discounted_recovered` | With `rate`: the payback rule on the present values |
| `discounted_cumulative_negative_again`, `discounted_cumulative_negative_again_period` | With `rate`: as above, on the cumulative present values |

Every output that is `null` because it is not computed is listed in `diagnostics.not_computed`:
`not_defined` for a payback not recovered (the reason states the cumulative value at the last
period), `not_applicable` for the fields that follow a recovery when there is none, and
`missing_input` with `[["/rate"]]` for the discounted outputs without a rate, and
`out_of_range` for a linear period recovered but below the decimal precision ($10^{-28}$),
with the two flows that set it (and `/rate`) in `inputs_to_change_pointers`: never a silent 0.

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Value | Default |
| --- | --- | --- |
| Time origin | `cash_flows[0]` at $t = 0$, not discounted | fixed |
| Period of recovery | `linear` or `whole_period` | none: required |
| Payback | the first period, after the first negative cumulative value, at which the cumulative value is at least zero; a later negative cumulative value is reported, not used | fixed |
| Not recovered | `null`, `recovered` false, the reason in `diagnostics.not_computed`; the line names `cumulative_negative_again` and its period as `null`, since no period follows a recovery | fixed |
| Recovered, never negative again | `cumulative_negative_again` false and its period `null`, stated in one line | fixed |
| Cumulative values | the exact sum rounded once; it can differ in its last digit from the sum written in its step | fixed |
| Discounted payback | the same rule on the present values, each flow at the end of its period | with `rate` |
| Recovery | decided on the exact cumulative value, not on the sum of the rounded values shown | fixed |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | More than 10,001 flows (`reason` `length`); `interpolation` missing (`expected` lists `linear` and `whole_period`) or unknown; the first non-zero flow is positive (`reason` `sign`, at that flow); a field missing or unknown |
| `FM-E002` | `cash_flows` is empty |
| `FM-E003` | `rate` is −100% or lower |
| `FM-E006` | `cash_flows` holds no negative amount: nothing to recover |
| `FM-E008` | A cumulative value or a present value beyond the decimal range, about $7.9 \times 10^{28}$, at the flow of its period (with `/rate` in `pointers` for a present value), the message naming the value |

## Accuracy

Each present value is the correctly rounded value of $CF_t / (1 + r)^t$, the one of
[`tvm.npv`](tvm-npv.md), and each cumulative value the correctly rounded value of the exact
cumulative value, whose sign decides the recovery. Each cumulative value is first held at 256
bits with a proven error bound; it is computed exactly, as a rational, only where that bound does
not decide its rounding or its sign (an exact break-even, a value next to a halfway point), so
the memory is linear in the horizon. The linear payback is $(k - 1) + (-C_{k-1}) / V_k$ computed
exactly from them and rounded once
([precision of computed values](../concepts/determinism.md#precision-of-computed-values)). The
golden cases are checked to $10^{-20}$.

## Verified against

- The 50-digit reference `scripts/reference_capital_budgeting.py` (Python `decimal`, written
  from SPEC-0016 and committed with the engine), and the arithmetic written out in each golden
  case of `tests/golden/tvm.payback/`.
- The independent reference of the numerical audit of 2026-12-24, which confirms every golden
  case of the method.
- The present values chained with `tvm.npv`, digit for digit.

## Sources

The formulas of SPEC-0016, the 50-digit reference of the spec, the independent reference of the numerical audit and the arithmetic written out in each golden case. The full list, with editions, sections and status, is in [SPEC-0016](https://github.com/salvo8519/fairmark/blob/main/specs/0016-capital-budgeting-indicators/spec.md#sources); the source of each golden case is in [`tests/golden/tvm.payback/`](https://github.com/salvo8519/fairmark/tree/main/tests/golden/tvm.payback).
