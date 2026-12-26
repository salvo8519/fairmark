# Present value of periodic flows (`tvm.present_value`)

Discounts the cash flows of periods 1 to $n$ of a plan, with either one rate for every period or
a different rate for each period, and with the flows placed at the end, the middle or the
beginning of their period. It returns the discount factor and the present value of each flow,
and their sum. Use it when the cost of capital changes over the plan, or when the timing of the
flows within each period must be explicit.

Method version: 4. Version 4 computes the total as the exact sum of the present values shown,
rounded once (the totals rule), the present values of the steps above: the total can move in its
last digits from version 3, which
added them one at a time in decimal arithmetic, and a partial sum beyond the decimal range is
no longer an error when the total fits. Version 3 divides each flow by its exact compounding
factor, rounded once,
instead of multiplying it by a rounded discount factor; every reported discount factor is the
correctly rounded value. Results can move in their last digits, towards the exact value. The
explain of a curve of different rates is a chain of cumulative growths, and a discount factor
beyond the decimal range is `null` instead of an error. Version 2 changes the contract, not
the numbers: `null` is read as not given,
decimal strings follow the number grammar published in the input schema and it marks the amount
fields with `x-fairmark-unit`. See the [migration from 0.1.0-alpha.1](../reference/migration.md).

## Formula

With period rates $r_1, \ldots, r_n$ (all equal when a single `rate` is given), the end of
period discount factor of period $k$ is the product of the period factors up to $k$:

$$
DF_k^{\text{end}} = \prod_{i=1}^{k} \frac{1}{1 + r_i},
\qquad DF_0^{\text{end}} = 1
$$

The other timings start from the factor of the previous period:

$$
DF_k^{\text{mid}} = \frac{DF_{k-1}^{\text{end}}}{\sqrt{1 + r_k}}
\qquad
DF_k^{\text{beginning}} = DF_{k-1}^{\text{end}}
$$

$$
PV = \sum_{k=1}^{n} CF_k \cdot DF_k
$$

The engine computes each present value as the flow divided by its compounding factor,
$CF_k / \prod_{i \le k} (1 + r_i)$ (times $\sqrt{1 + r_k}$ at mid period, without the last
factor at the beginning of the period), held exactly and rounded once. Each discount factor is
the present value of 1 with the same compounding factor, so the present value of a flow is not
the product of the flow and a rounded discount factor.

| Timing | `timing` | Flow $k$ occurs at |
| --- | --- | --- |
| End of period | `end_of_period` | $t = k$ |
| Mid period | `mid_period` | $t = k - 0.5$, half a period at the rate $r_k$ of that period |
| Beginning of period | `beginning_of_period` | $t = k - 1$ |

With a constant rate and end-of-period timing the result equals [`tvm.npv`](tvm-npv.md) of the
same flows preceded by a zero flow at $t = 0$.

## Example

Three flows of 100 with rates of 5%, 6% and 7% for periods 1 to 3, under each timing:

```python
from decimal import Decimal

import fairmark as fm

flows = [100, 100, 100]
curve = ["0.05", "0.06", "0.07"]

end = fm.tvm.present_value(flows, period_rates=curve, timing="end_of_period")
mid = fm.tvm.present_value(flows, period_rates=curve, timing="mid_period")
beg = fm.tvm.present_value(flows, period_rates=curve, timing="beginning_of_period")

assert round(end.present_value, 18) == Decimal("269.054756446750804007")
assert abs(mid.present_value - Decimal("276.95204711016002295632")) < Decimal("1e-15")
assert round(beg.present_value, 18) == Decimal("285.085354896675651393")
print(end.discount_factors[1])  # 1 / (1.05 × 1.06) = 0.8984725965858041329739442947
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `cash_flows` | Cash flows of periods 1, 2, ..., n | required |
| `rate` | One discount rate for every period, decimal fraction per period | give exactly one of `rate` and `period_rates` |
| `period_rates` | One discount rate per period (forward period rates), decimal fractions; exactly one per cash flow | give exactly one of `rate` and `period_rates` |
| `timing` | `end_of_period`, `mid_period` or `beginning_of_period` | required |

## Outputs

| Field | Meaning |
| --- | --- |
| `present_value` | Sum of the present values |
| `discount_factors` | Discount factor of each flow; `null` when it exceeds the decimal range (see below) |
| `present_values` | Present value of each flow |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Timing | end of period, mid period, beginning of period | none: must be chosen |
| Rates | one rate for every period, or one rate per period | none: give exactly one |
| Period rates | forward: $r_k$ applies to period $k$ only | fixed |
| Mid period | half a period at the rate of the same period, a division by $\sqrt{1 + r_k}$ | fixed |

Timing has no default because practice varies: business plans often use mid period, contracts
end of period. With a constant rate, mid-period discounting is the usual
$(1 + r)^{-(k - 0.5)}$.

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | Both or neither of `rate` and `period_rates` are given, `period_rates` does not have exactly one rate per cash flow, or a field is missing or unknown |
| `FM-E002` | `cash_flows` is empty |
| `FM-E003` | `rate`, or a rate in `period_rates`, is −100% or lower; all rates are checked before any calculation, and the message names the field by its JSON pointer, for example `/period_rates/2` |
| `FM-E008` | A rate so large that $1 + r$ exceeds the decimal range (at the rate field), or a present value beyond the decimal range, about $7.9 \times 10^{28}$: at its flow, `/cash_flows/k`, or at `/cash_flows` for their sum, with the rate field (`/rate` or `/period_rates`) in `pointers` |

## Values not computed

A discount factor exceeds the decimal range when the cumulative growth it divides 1 by is below
about $1.26 \times 10^{-29}$ (rates close to −100% over many periods). The present value of
that flow is computed from the exact factor and returned when it fits, for example for a flow
of 0. The factor is then `null`, listed in `diagnostics.not_computed` at
`/value/discount_factors/k` with the reason code `out_of_range`, a reason that names the
period and the limit, and `inputs_to_change_pointers` holding the rate field (`/rate`, or
`/period_rates`, since every rate up to the flow sets its factor). One line of
`explain.conventions` counts the factors left out, and no step shows them. An agent reads the
entry, reports the factor as not available, and names the rates as the input to change.

## Explain

With one rate for every period each step shows the division performed, for example
`100 / (1 + 0.1)^3`. With different rates the explain is a chain: one step per period for the
cumulative growth, `G_2 = G_1 × (1 + 0.06)`, and the discount factor and the present value of
the flow divide by a `G` (`100 / G_2`, or `100 / [G_1 × (1 + 0.06)^0.5]` at mid period).
Recomputing the formulas exactly gives every value shown; recomputing a step from the rounded
values it refers to gives its value within 0.5 + max(5, 4 / G) units of its last digit, where G
is the value shown that the step divides or multiplies by: 5.5 units when G is at least 0.8
([the explain of a curve](../concepts/audit-trail.md#the-explain-of-a-curve)).

## Accuracy

Every present value and every reported discount factor is the correctly rounded value of its
formula, at most half a unit of its last digit from the exact value, at the end, the beginning
and the middle of the period: the half period is a square root, also correctly rounded
([precision of computed values](../concepts/determinism.md#precision-of-computed-values)).
The total is the exact sum of the present values shown, rounded once: 100, 1, 1, 1 at 10%,
end of period, give 93.16986544634929308107369715, where version 3 gave
93.16986544634929308107369714. Measured against an independent 50-digit
reference: each of 26,172 discount factors of seeded curves of 1 to 60 periods, under the three
timings, is the correctly rounded value, and so is every present value of the golden case of
300 periods at 10%; 6,084 present values at mid period, of this method and of `dcf.fcff`, are
within half a unit.

## Verified against

- Golden cases in `tests/golden/tvm.present_value/`, from an independent 50-digit computation
  (`scripts/reference_time.py`).
- With a constant rate and end-of-period timing, agrees with the spreadsheet `NPV` function
  (Excel, LibreOffice), which discounts its first value by one period, and with
  `numpy_financial.npv` applied to the same flows preceded by a zero flow.
