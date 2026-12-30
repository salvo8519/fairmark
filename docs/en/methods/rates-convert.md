# Rate conversion (`rates.convert`)

Converts an annual rate quoted with one compounding convention into the equivalent annual rate
quoted with another. Two rates are equivalent when they give the same growth of one unit over
one year. Use it to reconcile a monthly-compounded loan rate with an effective annual cost of
capital, or to move between periodic and continuously compounded rates before discounting.

Method version: 4. Version 4 computes the equivalent rate from the rate given, never from the
growth over one year as rounded: for the pairs whose source frequency is not a whole multiple of
the target, version 3 took the root or the logarithm of that rounded growth, which for a tiny
growth is far from the exact one (−64.5 compounded continuously to monthly gave
−11.944300933996646653291079084, the exact rate is −11.944428975197601046887750884). Results of
those pairs can move in their last digits, and from an earlier digit when the growth over one
year is small: its rounding, up to half a unit of the 28th decimal place, is a larger share of
a smaller growth. Version 3 computes the growth over one year exactly and rounds it once, and the
equivalent rate once: when the source frequency is a whole multiple of the target, as the exact
rational $m' \left((1 + r/m)^{m/m'} - 1\right)$ rounded once. A rate whose growth over one year
is 0 as a decimal
(a continuous rate of −66 or −100), or exceeds the decimal range, is refused with `FM-E008` at
`/rate` instead of returning a rate at the bound of its domain. With the same compounding on
both sides the rate is returned exactly as given, and `annual_growth_factor` can be `null` (see
below); a client that reads it must accept `null`. Version 2 changes the contract, not the
numbers: `null` is read as not given and decimal strings follow the number grammar published in
the input schema. See the
[migration from 0.1.0-alpha.1](../reference/migration.md).

## Formula

The growth of one unit over one year at a rate $r$ with $m$ compounding periods per year is

$$
G = \left(1 + \frac{r}{m}\right)^{m}
\qquad\text{or}\qquad
G = e^{r}\ \text{(continuous compounding)}
$$

The equivalent rate with target compounding $m'$ is the rate whose growth over one year is
$G$. The engine computes it from the rate given, which defines $G$ exactly:

$$
r' = m' \left(\left(1 + \frac{r}{m}\right)^{m/m'} - 1\right),
\qquad
r' = m' \left(e^{r/m'} - 1\right)\ \text{(from continuous compounding)},
\qquad
r' = m \ln\left(1 + \frac{r}{m}\right)\ \text{(to continuous compounding)}
$$

For an annual target ($m' = 1$) the factor $m'$ is 1: $r' = e^{r} - 1$ from continuous
compounding. The growth over one year is a step of its own and the value of
`annual_growth_factor`; nothing is computed from its rounded value (issue #561).

When the source frequency is a whole multiple of the target ($k = m / m'$ a whole number:
monthly to quarterly, semi-annual or four-monthly, bimonthly to four-monthly, any periodic
compounding to annual), one target period holds exactly $k$ source periods and the same rate is

$$
r' = m' \left(\left(1 + \frac{r}{m}\right)^{k} - 1\right)
$$

a rational expression of the given rate. The engine computes it in that form, and the explain
step "Equivalent rate" shows it with the numbers substituted, for example
`2 × ((1 + 0.177156 / 12)^6 − 1)`. For the other pairs the step shows the expression above, for
example `12 × ((1 + 0.12 / 4)^(4/12) − 1)`, `12 × (e^((-64.5) / 12) − 1)` or `ln(1 + 0.12)`;
a negative rate after an operator is written between parentheses.

The equivalent rate of a nonzero rate is never below the decimal precision: it is about the
rate itself when the rate is near zero (tested for $\pm 10^{-28}$ between every pair of
compoundings). The rate per period of [`loans.instalment`](loans-instalment.md#the-periodic-rate)
can be; its step then carries the note "below the decimal precision (10^-28), taken as 0, its
limit", the one wording of that condition, which the step "Equivalent rate" would carry too.

| Compounding | `from` / `to` value | $m$ |
| --- | --- | --- |
| Annual (effective annual rate) | `annual` | 1 |
| Semi-annual | `semi_annual` | 2 |
| Four-monthly (every four months) | `four_monthly` | 3 |
| Quarterly | `quarterly` | 4 |
| Bimonthly (every two months, not twice a month) | `bimonthly` | 6 |
| Monthly | `monthly` | 12 |
| Continuous | `continuous` | none, growth $e^{r}$ |

The periodic values are the named frequencies shared with the loan payment frequency, defined
once in the engine.

## Example

A rate of 12% a year compounded monthly is an effective annual rate of
$(1 + 0.12/12)^{12} - 1 = 12.6825\ldots\%$. The growth is an integer power, computed exactly
and rounded once; here it holds 24 decimal places and is exact.

```python
from decimal import Decimal

import fairmark as fm

r = fm.rates.convert("0.12", "monthly", "annual")
print(r.rate)                  # 0.126825030131969720661201
print(r.annual_growth_factor)  # 1.126825030131969720661201
assert r.rate == Decimal("1.01") ** 12 - 1

# 10% effective annual as a continuously compounded rate: ln(1.1).
c = fm.rates.convert("0.10", "annual", "continuous")
assert abs(c.rate - Decimal("0.09531017980432486004")) < Decimal("1e-15")
```

The Python argument for the source compounding is `from_` (with a trailing underscore,
because `from` is a Python keyword); in JSON, the CLI and the MCP server the field is `from`.

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `rate` | Annual rate as a decimal fraction (0.12 = 12% a year), quoted with `from` compounding | required |
| `from` | Compounding of the given rate | required |
| `to` | Compounding of the rate to return | required |

## Outputs

| Field | Meaning |
| --- | --- |
| `rate` | Equivalent annual rate with `to` compounding, decimal fraction |
| `annual_growth_factor` | Growth of one unit over one year, identical for both rates; `null` only when `from` and `to` are equal and the growth exceeds the decimal range (see below) |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Source compounding (`from`) | annual, semi-annual, four-monthly, quarterly, bimonthly, monthly, continuous | none: a rate without its compounding is ambiguous |
| Target compounding (`to`) | same options | none |
| Quotation | rates are always per year: a monthly-compounded rate of 0.12 means 1% a month | fixed |

When `from` and `to` are equal the rate is returned exactly as given. Its growth over one year
is still reported in `annual_growth_factor`. When that growth exceeds the decimal range (about
7.9 × 10^28), the field is `null` and `diagnostics.not_computed` lists
`/value/annual_growth_factor` with the reason code `out_of_range`, the largest rate whose
growth a decimal holds, and `inputs_to_change_pointers` `["/rate", "/from"]`; one line of
`explain.conventions` says the same. The rate is not an error. With different compounding the
same growth makes the conversion impossible, and the result is `FM-E008` at `/rate`.

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | A field is missing or unknown, or a compounding is not one of the seven options |
| `FM-E003` | The rate per compounding period, $r/m$, is −100% or lower, that is $r \le -m$, compared on the rate as given; the message names `/rate` and, with more than one compounding period a year, the bound $-m$ |
| `FM-E008` | At `/rate`, with `reason` `range` and `/from` in `pointers`; `expected` and `fix` state the rate accepted. The rate is above $-m$ but its base $1 + r/m$ is below the decimal precision (within about $m \times 10^{-28}$ of $-m$); or, with another compounding as target, its growth over one year is 0 as a decimal (below $10^{-28}$, for example a continuous rate of −66, or −100), so no equivalent rate can be represented; or its growth over one year exceeds the decimal range, and `expected` states the largest rate converted (with continuous compounding about 66.54) |

A continuous rate of −65 has a growth over one year of $10^{-28}$ as a decimal and is converted.
The error of a growth below the precision names the precision limit, so that an agent explains
that the input is too close to the bound of its domain for a decimal, not that it is invalid:

```python
import fairmark as fm

try:
    fm.rates.convert("-66", "continuous", "monthly")
except fm.FairmarkError as error:
    print(error.code, error.pointer, error.pointers)  # FM-E008 /rate ['/rate', '/from']
    print(error.expected)  # ['a rate whose growth over one year is at least 10^-28']
```

## Accuracy

The growth over one year is computed exactly from the rate and rounded once: the correctly
rounded value of $(1 + r/m)^m$, at most half a unit of its last digit from the exact value, or
within one unit for $e^r$. The equivalent rate is rounded once, and its guarantee depends on the
pair of compoundings
([precision of computed values](../concepts/determinism.md#precision-of-computed-values)):

| Pair | Computed as | Guarantee |
| --- | --- | --- |
| Source frequency a whole multiple of the target, annual target included | $m' ((1 + r/m)^{k} - 1)$, exactly, from the given rate | The correctly rounded value: at most half a unit of its last digit |
| Any other pair of periodic compoundings | $m' ((1 + r/m)^{m/m'} - 1)$, the power of the exact base at 256 bits | One of the two decimals next to the exact rate: within one unit of its last digit below a magnitude of 7, at most ten units above |
| From continuous compounding | $m' (e^{r/m'} - 1)$, the exponential of the exact quotient at 256 bits | One of the two decimals next to the exact rate: within one unit of its last digit below a magnitude of 7, at most ten units above |
| To continuous compounding | $m \ln(1 + r/m)$, the logarithm of the exact base at 256 bits | One of the two decimals next to the exact rate: within one unit of its last digit below a magnitude of 7, at most ten units above |

Below a magnitude of 7 every decimal holds 28 places, so the two neighbours of the exact rate are
one unit of the last place apart; above it two neighbouring decimals can have places that differ
by one, so the gap is at most ten units of the last place of the rate returned (SPEC-0015 D34,
restated on 2026-12-29).

The same rule gives the rate per payment period of the rate form (a) of the `loans.*` methods:
$(1 + r/m)^{k} - 1$ rounded once for a whole ratio, the rate given divided by the payments a year
for the same compounding, otherwise $(1 + r/m)^{m/m'} - 1$ or $e^{r/m'} - 1$ rounded once, never
the equivalent rate divided by the payments a year. The root of a growth is the one root of the
engine: the same function gives the rate of [`tvm.mirr`](tvm-mirr.md) over whole periods and of
[`tvm.xmirr`](tvm-xmirr.md) over the exact year fraction of a day count, with the same
guarantee. For those two methods $G$ is the quotient of two sums held before their rounding
(`tvm.mirr` version 4), within $2^{-196}$ of the exact quotient, an error the guarantee admits;
their rate below the decimal precision is 0, stated in their explain, never an error.
A conversion followed by its inverse returns the original rate to within $10^{-20}$. The golden
cases are checked to $10^{-19}$.

## Verified against

- Golden cases in `tests/golden/rates.convert/`, from an independent 50-digit computation
  (`scripts/reference_time.py`), including 7.35% effective annual converted to `bimonthly` and
  to `four_monthly`, and the refusal of a rate of −3 compounded every four months ($r/m = -1$).
- Conversions between a periodic compounding and `annual` agree with the spreadsheet `EFFECT`
  and `NOMINAL` functions (Excel, LibreOffice).
