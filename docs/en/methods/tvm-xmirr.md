# Modified internal rate of return of dated flows (`tvm.xmirr`)

Returns the modified internal rate of return of dated cash flows: the rate that grows the
present value of the outflows, financed at a finance rate, into the value of the inflows,
reinvested at a reinvestment rate, over the time between the earliest and the latest date. It
is the MIRR of [`tvm.mirr`](tvm-mirr.md) on calendar dates, with the day count and the
compounding of [`tvm.xnpv`](tvm-xnpv.md), and it always has a single value.

Method version: 1. The method is in preview (status `preview`).

## Formula

The flows of each date are netted first. Every date given counts: with $D_0$ the earliest and
$D_N$ the latest date, a date whose flows net to zero included, as a leading or trailing zero
period counts in `tvm.mirr`;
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
The time of an inflow to the horizon is the year fraction between its date and $D_N$, never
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
| `cash_flows` | Dated flows `{date, amount}`, in any order; after netting each date, at least one positive and one negative amount | required |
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
| `flows` | One entry per date: net amount, `year_fraction` $\tau(D_0, D_j)$, `years_to_horizon` $\tau(D_j, D_N)$, the rate applied and the discounted or compounded value |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Value | Default |
| --- | --- | --- |
| Day count | as `tvm.xnpv` | `act_365_fixed` |
| Compounding | of both rates and of the result | `annual` |
| Flows of the same date | netted before their signs are read, as [`tvm.xirr`](tvm-xirr.md); `explain` shows each netting | fixed |
| Time origin and horizon | the earliest and the latest date given, a date whose flows net to zero included; a zero net flow at either is warned (`FM-W019`) | fixed |
| Time of an inflow to the horizon | $\tau(D_j, D_N)$ | fixed |

## Warnings

| Code | When |
| --- | --- |
| `FM-W019` | The flows of the first or the last date net to zero: the date still sets the origin or the horizon, which lengthens the time over which the rate is measured and moves the XMIRR towards the finance rate (an earlier origin) or the reinvestment rate (a later horizon); the warning names the date (pointer of its first flow) and how to measure from the first or to the last non-zero flow |

Every input error is reported in one report: an empty or one-signed series and both rates out
of range give one entry each.

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | A field missing or unknown; dates that span no period under the day count (30 and 31 January under 30/360): `reason` `range` at `/cash_flows`, with `/day_count` in `pointers` and a fix that asks for dates at least one day apart or another day count |
| `FM-E002` | `cash_flows` is empty |
| `FM-E003` | `finance_rate` or `reinvest_rate` at or below $-m$; both are checked, with `/compounding` in `pointers` when given |
| `FM-E006` | No positive or no negative amount, after the flows of one date are netted; the message says when the netting removed the sign |
| `FM-E008` | A discounted or compounded value, a sum or the rate beyond the decimal range |
| `FM-E009` | A date that does not exist or is out of range |

## Accuracy

Each discounted and compounded value is the value of the shared present value function at the
exact year fraction of the day count, rounded once: correctly rounded for a whole number of
compounding periods, within one unit of its last digit otherwise. The rate is $\Phi$ of the
exact quotient of the two sums shown over the exact horizon, computed at 256 bits and rounded
once: within one unit of its last digit
([precision of computed values](../concepts/determinism.md#precision-of-computed-values)). The
golden cases are checked to $10^{-19}$.

## Verified against

- The ECMA-376 `MIRR` examples re-dated yearly (12.6094%, −4.8045%, 13.4759%), equal to
  `tvm.mirr` digit for digit.
- An independent 50-digit reference, `scripts/reference_capital_budgeting.py`, for irregular
  dates, the end-of-month case of 30/360, monthly and continuous compounding and a netted date.

## Sources

The formulas of SPEC-0016, the ECMA-376 `MIRR` examples and an independent 50-digit reference. The full list, with editions, sections and status, is in [SPEC-0016](https://github.com/salvo8519/fairmark/blob/main/specs/0016-capital-budgeting-indicators/spec.md#sources); the source of each golden case is in [`tests/golden/tvm.xmirr/`](https://github.com/salvo8519/fairmark/tree/main/tests/golden/tvm.xmirr).
