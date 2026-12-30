# Net present value of dated flows (`tvm.xnpv`)

Discounts cash flows that occur on calendar dates, such as a closing, a distribution or an
earn-out, to a valuation date. The time of each flow is its year fraction from the valuation
date under the chosen day count, and the rate is an annual rate with an explicit compounding.
With the defaults, the result is that of the spreadsheet `XNPV` function.

Method version: 4. Version 4 corrects the description of `year_fraction` in the output
schema: the exact ratio rounded once to a decimal, with at most 28 decimal places and a 96-bit
mantissa, so fewer decimal places above about 7.92 years; its explain step "Net present value"
writes the present values it adds, as `tvm.npv` does, and the net present value is their exact
sum rounded once (the totals rule): it can move in its last digits from version 3,
which added them one at a time in decimal arithmetic. No input or output field changes.
Version 3 divides each flow by its compounding factor, computed from the
exact year fraction of the day count and rounded once, instead of multiplying it by a rounded
discount factor; results can move in their last digits, towards the exact value. With
continuous compounding a far flow whose present value is below the decimal precision is 0
instead of an error. A rate just above $-m$ is accepted, a rate whose base $1 + r/m$ a
decimal cannot hold names `/rate`, and a discount factor beyond the decimal range is `null`.
The reported `year_fraction` of a flow under Actual/Actual (ISDA) across years is rounded once,
as one exact rational, instead of as two rounded fractions added.
Version 2 changes the contract, not the numbers: `null` is read as not given,
decimal strings follow the number grammar published in the input schema and it marks the amount
fields with `x-fairmark-unit`. See the [migration from 0.1.0-alpha.1](../reference/migration.md).

## Formula

$$
XNPV = \sum_{j} CF_j \cdot DF(r, t_j),
\qquad t_j = \text{year fraction}(D_0, D_j)
$$

$$
DF(r, t) = \left(1 + \frac{r}{m}\right)^{-m t}
\qquad\text{or}\qquad
DF(r, t) = e^{-r t}\ \text{(continuous compounding)}
$$

where $D_0$ is the valuation date, $D_j$ the date of flow $j$, $m$ the compounding periods per
year and the year fraction is computed as in [`dates.year_fraction`](dates-year-fraction.md).
With the defaults (Actual/365 (Fixed), annual compounding, valuation at the earliest flow):

$$
XNPV = \sum_{j} \frac{CF_j}{(1 + r)^{(D_j - D_1)/365}}
$$

## Example

Rate 9%, five flows from 1 January 2008 to 1 April 2009. The published value is 2086.65,
rounded to two decimals.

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
r = fm.tvm.xnpv("0.09", flows)
assert round(r.xnpv, 2) == Decimal("2086.65")
assert abs(r.xnpv - Decimal("2086.64760203153662166361")) < Decimal("1e-15")
print(r.valuation_date)  # 2008-01-01, the earliest flow date
print([d["pointer"] for d in r.defaults_applied])
# ['/valuation_date', '/day_count', '/compounding']

# The same flows valued six months earlier.
early = fm.tvm.xnpv("0.09", flows, valuation_date="2007-07-01")
assert abs(early.xnpv - Decimal("1997.93821626701985989269")) < Decimal("1e-15")
```

Dates are ISO 8601 strings or `datetime.date` objects; the flows may be in any order.

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `rate` | Annual discount rate, decimal fraction (0.09 = 9%), quoted with `compounding` | required |
| `cash_flows` | Dated flows `{date, amount}`; negative amounts are payments, positive are receipts | required |
| `valuation_date` | Date at which the value is computed; no flow may precede it | earliest flow date |
| `day_count` | `act_365_fixed`, `act_360`, `act_act_isda`, `thirty_360` or `thirty_e_360` | `act_365_fixed` |
| `compounding` | `annual`, `semi_annual`, `four_monthly` (3 a year), `quarterly`, `bimonthly` (every two months, 6 a year), `monthly` or `continuous` | `annual` |

A default applied to a field not given is listed in `meta.defaults_applied` and reported
first in `explain.conventions` (see [audit trail](../concepts/audit-trail.md)).

## Outputs

| Field | Meaning |
| --- | --- |
| `xnpv` | Net present value at the valuation date |
| `valuation_date` | The valuation date used, given or defaulted |
| `flows` | For each flow: `date`, `year_fraction` (years from the valuation date, the exact ratio rounded once to a decimal with at most 28 decimal places and a 96-bit mantissa, so fewer decimal places above about 7.92 years; the discount factor and the present value use the exact ratio of the day count, which `explain` writes, for example `177 / 365`), `discount_factor`, `present_value` |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Day count | five day counts, see [`dates.year_fraction`](dates-year-fraction.md) | Actual/365 (Fixed), the ECMA-376 spreadsheet default |
| Compounding | annual, semi-annual, four-monthly, quarterly, bimonthly, monthly, continuous | annual, the ECMA-376 spreadsheet default |
| Valuation date | any date not later than the earliest flow | earliest flow date |
| Net present value | the totals rule: the exact sum of the present values shown, rounded once, half to even; adding them exactly and rounding once gives its digits | fixed (version 4) |

Each convention is reported with whether it was given or is the default. ECMA-376 values at
the first listed flow and rejects earlier ones; defaulting to the earliest flow gives the same
value whenever the spreadsheet accepts the input.

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | A field is missing or unknown, or a convention is not one of the listed options |
| `FM-E002` | `cash_flows` is empty |
| `FM-E003` | The rate per compounding period, $r/m$, is −100% or lower, that is $r \le -m$, compared on the rate as given; the message names `/rate` and, with more than one compounding period a year, the bound $-m$ |
| `FM-E008` | At `/rate`, with `reason` `range` and `/compounding` in `pointers` when given: the rate is above $-m$ but its base $1 + r/m$ is below the decimal precision (within about $m \times 10^{-28}$ of $-m$), or above the decimal range; `expected` states the rate accepted. At the flow, `/cash_flows/k/amount`, or at `/cash_flows` for the sum, with `/rate` in `pointers`: a present value beyond the decimal range, about $7.9 \times 10^{28}$ |
| `FM-E009` | A date is malformed, does not exist or is outside 1900-01-01 to 2199-12-31 |
| `FM-E010` | A flow is dated before the valuation date |

## Values not computed

A discount factor exceeds the decimal range when the growth it divides 1 by is below about
$1.26 \times 10^{-29}$ (a rate close to its bound over many years). The present value of the
flow is computed from the exact factor and returned when it fits. The factor is then `null`,
listed in `diagnostics.not_computed` at `/value/flows/k/discount_factor` with the reason code
`out_of_range` and `inputs_to_change_pointers` `["/rate"]`, and one line of
`explain.conventions` counts the factors left out.

## Explain

Each flow has three steps: its year fraction as the exact ratio of the day count
(`60 / 365`), its discount factor and its present value, for example
`2750 / (1 + 0.09)^(60 / 365)`, or `2750 / e^(0.09 × 60 / 365)` with continuous compounding.
The exponent is the exact ratio, not the rounded `year_fraction`, so recomputing a factor from
the explain uses the same input as the engine. A present value below the decimal precision is
0, and its step says so: with continuous compounding at a rate of 10, a flow ten years after
the valuation date is worth 0. The step "Net present value" writes the present values it adds,
in the order of the flows, a payment after the first flow as a subtraction: at 10%, −1000 on
1 January 2024, 300 on 1 January 2025, −50 on 1 July 2025 and 800 on 1 January 2026 give
`-1000 + 272.65606644806214710081159459 − 43.344867420469736865782250032 +
660.98440351045368994136144144`.

## Accuracy

Every present value and every discount factor is computed from the exact year fraction and
rounded once ([precision of computed values](../concepts/determinism.md#precision-of-computed-values)):

- a flow at a whole number of compounding periods (a year fraction times $m$ that is a whole
  number) gets the correctly rounded value, at most half a unit of its last digit from the
  exact value;
- a flow at a fraction of a compounding period, or with continuous compounding, gets a value
  within one unit of its last digit (a fractional power or an exponential, computed at 256
  bits with a fixed number of terms).

The total is the exact sum of the present values shown, rounded once (the totals rule): −1000,
1, 1, 1 on 1 January of 2025 to 2028 at 10% give −997.5131480090157776108189331, the value of
`tvm.npv`. Measured against an independent 50-digit
reference on seeded samples: 300 present values at fractional times (1 to 12 compounding
periods a year, 1 day to 40 years, rates from −0.5 to 1), 250 with continuous compounding and
400 discount factors between 0.1 and 10 are all within half a unit of their last digit.

## Verified against

- Published example: ECMA-376 / Excel `XNPV` example, 2086.65.
- Golden cases in `tests/golden/tvm.xnpv/` from an independent 50-digit computation
  (`scripts/reference_time.py`), including the same flows discounted with `four_monthly`
  compounding.
- Agrees with the `XNPV` function of Excel and LibreOffice and with `pyxirr.xnpv`.
- Day counts: definitions of the 2006 ISDA Definitions, section 4.16.
