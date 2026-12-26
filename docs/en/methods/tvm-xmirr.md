# Modified internal rate of return of dated flows (`tvm.xmirr`)

Returns the modified internal rate of return of dated cash flows: the rate that grows the
present value of the outflows, financed at a finance rate, into the value of the inflows,
reinvested at a reinvestment rate, over the time between the earliest and the latest date. It
is the MIRR of [`tvm.mirr`](tvm-mirr.md) on calendar dates, with the day count and the
compounding of [`tvm.xnpv`](tvm-xnpv.md), and it always has a single value.

Method version: 2. The method is in preview (status `preview`). Version 2, not yet released,
replaces the field `value` of each flow with `present_value_at_origin` and `value_at_horizon`
and carries the fixes of the promotion review and audit (see the
[migration guide](../reference/migration.md#tvmxmirr-version-2)); version 1, also unreleased,
keeps its schema.

## Formula

The flows of each instant are netted first, as [`tvm.xirr`](tvm-xirr.md) nets them: the flows
whose year fractions from the earliest date are equal under the day count, which under 30/360
includes the 30th and the 31st of a month. Every date given counts: with $D_0$ the earliest and
$D_N$ the latest date, an instant whose flows net to zero included, as a leading or trailing
zero period counts in `tvm.mirr`;
$\tau$ the year fraction of the day count and $G(t) = (1 + r/m)^{m t}$, or $e^{r t}$ under
continuous compounding:

$$
PV^{-} = \sum_{CF_j < 0} \frac{CF_j}{G_{\text{fin}}(\tau(D_0, D_j))}
\qquad
FV^{+} = \sum_{CF_j > 0} CF_j \, G_{\text{re}}(\tau(D_j, D_N))
$$

$$
XMIRR = \Phi\!\left(\frac{FV^{+}}{-PV^{-}},\ \tau(D_0, D_N)\right)
$$

where $\Phi(q, T)$ is the rate of the chosen compounding that grows 1 into $q$ over $T$ years:
$q^{1/T} - 1$ annual, $m (q^{1/(m T)} - 1)$ with $m$ periods a year, $\ln(q) / T$ continuous.
The growth $FV^{+} / -PV^{-}$ is the quotient of the two sums before their rounding, never of
the sums shown, as in `tvm.mirr` version 4. The time of an inflow to the horizon is the year
fraction between its date and $D_N$, never
$\tau(D_0, D_N) - \tau(D_0, D_j)$: the two differ under 30/360 at the end of a month and under
Actual/Actual (ISDA) across years. With yearly dates under 30/360 and annual compounding the
result is that of `tvm.mirr`, digit for digit.

## Example

The five flows of the ECMA-376 XIRR example, financed at 10% and reinvested at 12%:

```python
from datetime import date
from decimal import Decimal

import fairmark as fm

flows = [
    (date(2008, 1, 1), -10000),
    (date(2008, 3, 1), 2750),
    (date(2008, 10, 30), 4250),
    (date(2009, 2, 15), 3250),
    (date(2009, 4, 1), 2750),
]
r = fm.tvm.xmirr(flows, finance_rate="0.10", reinvest_rate="0.12")
assert abs(r.xmirr - Decimal("0.2799811092611127717951797722")) < Decimal("1e-19")
print(r.horizon_year_fraction)  # 1.249315068493150684931506849, that is 456 / 365

# Yearly dates under 30/360: the digits of tvm.mirr.
amounts = [-120000, 39000, 30000, 21000, 37000, 46000]
yearly = [(date(2010 + k, 1, 1), a) for k, a in enumerate(amounts)]
x = fm.tvm.xmirr(yearly, "0.10", "0.12", day_count="thirty_360")
assert x.xmirr == fm.tvm.mirr(amounts, "0.10", "0.12").mirr
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `cash_flows` | Dated flows `{date, amount}`, amounts in currency units, in any order; after netting each instant, at least one positive and one negative amount | required |
| `finance_rate` | Rate paid on the money invested, annual decimal fraction quoted with `compounding`, greater than $-m$ | required |
| `reinvest_rate` | Rate earned on the inflows reinvested, annual decimal fraction quoted with `compounding`, greater than $-m$ | required |
| `day_count` | `act_365_fixed`, `act_360`, `act_act_isda`, `thirty_360`, `thirty_e_360` | `act_365_fixed` (ECMA-376), reported |
| `compounding` | of both rates and of the result: `annual`, `semi_annual`, `four_monthly`, `quarterly`, `bimonthly`, `monthly`, `continuous` | `annual` (ECMA-376), reported |

## Outputs

| Field | Meaning |
| --- | --- |
| `xmirr` | Annual rate quoted with the compounding |
| `pv_negative_flows` | $PV^{-}$, at $D_0$ |
| `fv_positive_flows` | $FV^{+}$, at $D_N$ |
| `horizon_year_fraction` | $\tau(D_0, D_N)$, in years |
| `flows` | One entry per instant, dated by its earliest date: net amount, `year_fraction` $\tau(D_0, D_j)$, `years_to_horizon` $\tau(D_j, D_N)$, the rate applied, `present_value_at_origin` (a negative net amount discounted to $D_0$) and `value_at_horizon` (a positive net amount compounded to $D_N$); the field that does not apply is `null` and listed in `diagnostics.not_computed` as `not_applicable`, and a net amount of zero has 0 in both |

Each year fraction is the exact ratio of the day count rounded once to a decimal: at most 28
decimal places and a 96-bit mantissa, so a time above about 7.92 years has fewer decimal places.
The values shown are rounded once each, and `pv_negative_flows` and `fv_positive_flows` are the
exact sums rounded once: correctly rounded when every year fraction is a whole number of
compounding periods (the exact sum decides where the 256-bit bound does not), within one unit
of the last digit otherwise; `explain` writes each sum with its terms.

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Value | Default |
| --- | --- | --- |
| Day count | as `tvm.xnpv` | `act_365_fixed` |
| Compounding | of both rates and of the result | `annual` |
| Flows of the same instant | netted before their signs are read, by the netting of [`tvm.xirr`](tvm-xirr.md): each net is the exact sum of the amounts rounded once, so a net that is not zero keeps its sign; `explain` shows each netting with the dates of the instant and its terms | fixed |
| Growth | $FV^{+} / -PV^{-}$ from the sums before their rounding; the rate rounded once. The step of the rate writes the sums shown when the root of their quotient gives the rate within one unit of its last digit; otherwise it writes $FV^{+}$ and $-PV^{-}$ and its label says that it takes the exact sums, so every step can be recomputed from what it writes | fixed |
| Time origin and horizon | the earliest and the latest date given, an instant whose flows net to zero included; a zero net flow at either is warned (`FM-W019`) | fixed |
| Time of an inflow to the horizon | $\tau(D_j, D_N)$ | fixed |

## Warnings

| Code | When |
| --- | --- |
| `FM-W019` | The flows of the first or the last instant net to zero: the date still sets the origin or the horizon, which lengthens the time over which the rate is measured and moves the XMIRR towards the finance rate (an earlier origin) or the reinvestment rate (a later horizon); the warning names the date (pointer of its first flow) and how to measure from the first or to the last non-zero flow |

## Errors

Every input error is reported in one report: an empty or one-signed series, dates that span no
period and both rates out of range give one entry each.

| Code | When |
| --- | --- |
| `FM-E001` | A field missing or unknown; dates that span no period under the day count, because every flow falls on one instant (every flow on one date, under any day count, or 30 and 31 January under 30/360): `reason` `range` at `/cash_flows`, with `/day_count` in `pointers` and a fix that asks for dates whose year fraction under the day count is above zero or another day count; reported beside `FM-E006` |
| `FM-E002` | `cash_flows` is empty |
| `FM-E003` | `finance_rate` or `reinvest_rate` at or below $-m$; both are checked, with `/compounding` in `pointers` when given |
| `FM-E006` | No positive or no negative amount, after the flows of one instant are netted; the message says when the netting removed the sign, and then `pointers` names the dates of the flows netted together and `/day_count` when given, and the `fix` names those dates |
| `FM-E008` | A discounted or compounded value beyond the decimal range, about $7.9 \times 10^{28}$, at `/cash_flows/k` of the first flow of its instant with the rate applied in `pointers`, the message naming the value and the fix the amount, the rate and the two dates; a sum, at `/cash_flows`; the XMIRR, at `/cash_flows` with the dates of $D_0$ and $D_N$ in `pointers` and a fix that names the dates and the horizon. A value below the decimal precision is never this error: it is 0, marked in `explain` |
| `FM-E009` | A date that does not exist or is out of range |

## Accuracy

Each discounted and compounded value is the value of the shared present value function at the
exact year fraction of the day count, rounded once: correctly rounded for a whole number of
compounding periods, within one unit of its last digit otherwise. The rate is $\Phi$ of the
quotient of the two sums before their rounding (each value held at 256 bits with its error
bound, the quotient within $2^{-196}$ of the exact one) over the exact horizon, computed at 256
bits and rounded once: within one unit of its last digit
([precision of computed values](../concepts/determinism.md#precision-of-computed-values)). The
golden cases are checked to $10^{-19}$.

## Verified against

- The ECMA-376 `MIRR` examples re-dated yearly (12.6094%, −4.8045%, 13.4759%), equal to
  `tvm.mirr` digit for digit.
- The 50-digit reference `scripts/reference_capital_budgeting.py` (Python `decimal`, written
  from SPEC-0016 and committed with the engine) for irregular dates, the end-of-month case of
  30/360, monthly and continuous compounding and a netted date.
- The independent reference of the numerical audit of 2026-12-24, which confirms every golden
  case of the method.

## Sources

The formulas of SPEC-0016, the ECMA-376 `MIRR` examples, the 50-digit reference of the spec and the independent reference of the numerical audit. The full list, with editions, sections and status, is in [SPEC-0016](https://github.com/salvo8519/fairmark/blob/main/specs/0016-capital-budgeting-indicators/spec.md#sources); the source of each golden case is in [`tests/golden/tvm.xmirr/`](https://github.com/salvo8519/fairmark/tree/main/tests/golden/tvm.xmirr).
