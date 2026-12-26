# Debt service ratios (`ratios.debt_service`)

Answers the question "can the company service its debt?". Returns the interest cover on EBIT
and on EBITDA, the net financial position to EBITDA, the debt service cover ratio (DSCR) of each
period of a loan schedule and the loan life cover ratio (LLCR).

Method version: 6. Version 6 fixes the findings of the promotion review and audit: each ratio
is one exact fraction rounded once, as the division of a decimal gives it; the average of two
net financial positions, the net financial position and the sum of the present values of
CFADS are exact sums rounded once; one term, the valuation date, names the date of the present
value of CFADS, of the reserve balance and of the debt outstanding; an empty schedule is
`FM-E002` with a message that names the periods; the warning on a reserve not given says when
the LLCR is not defined. Version 5 divides each CFADS by its compounding factor $(1 + r)^t$,
computed exactly and rounded once; a ratio beyond the decimal range is `null` with the reason
code `out_of_range`, and an amount beyond the range names the inputs to change. See the
[migration notes](../reference/migration.md#ratio-methods-ready-for-promotion).

## Formula

$$
\text{interest cover} = \frac{\text{EBIT}}{\text{interest}} \;\text{and}\; \frac{\text{EBITDA}}{\text{interest}}
\qquad
\frac{\text{NFP}}{\text{EBITDA}}
$$

$$
\text{DSCR}_t = \frac{\text{CFADS}_t}{\text{debt service}_t}
\qquad
\text{LLCR} = \frac{\sum_{t=1}^{n} \text{CFADS}_t \,/\, (1 + r)^t + \text{reserve balance}}{\text{debt outstanding}}
$$

where CFADS is the cash flow available for debt service, $r$ the discount rate per period of
the schedule (the cost of debt per period chosen by the analyst), the reserve balance the debt
service reserve account at the valuation date, added undiscounted (zero when not given), $n$ the number of periods up to the final maturity and the debt outstanding is
measured at the valuation date. The valuation date is the start of the first period of the
schedule: the present value of CFADS, the reserve balance and the debt outstanding all refer to
it. Discounting is the one of
[`tvm.present_value`](tvm-present-value.md), at the end of each period: the explain shows
each division, for example `CFADS / (1 + r)^2 = 250 / (1 + 0.06)^2`.

## Example

```python
from decimal import Decimal

import fairmark as fm

r = fm.ratios.debt_service(
    balances="closing",
    ebitda_definition="reported EBITDA, no adjustments",
    interest_definition="gross interest expense",
    income_statement={"ebitda": 800, "ebit": 500, "interest": 100},
    closing={"net_financial_position": {"gross_debt": 2200, "cash": 300}},
    debt_schedule={
        "discount_rate": "0.06",
        "debt_outstanding": 1000,
        "periods": [{"cfads": 250, "debt_service": 200}] * 5,
    },
)
assert r.interest_cover_ebit["value"] == Decimal("5")  # 500 / 100
assert r.nfp_to_ebitda["value"] == Decimal("2.375")  # 1900 / 800
assert r.dscr[0]["value"] == Decimal("1.25")  # 250 / 200
# Level CFADS: LLCR = 250 × (1 − 1.06^−5) / 0.06 / 1000
assert abs(r.llcr["value"] - Decimal("1.05309094639142847003375")) < Decimal("1e-20")

# Without a debt schedule, DSCR and LLCR are not computed; the other ratios are.
s = fm.ratios.debt_service(
    balances="closing",
    ebitda_definition="reported EBITDA, no adjustments",
    interest_definition="gross interest expense",
    income_statement={"ebitda": 800, "ebit": 500, "interest": 100},
    closing={"net_financial_position": {"gross_debt": 2200, "cash": 300}},
)
assert s.llcr["value"] is None
llcr = next(e for e in s.not_computed if e["pointer"] == "/value/llcr")
assert llcr["missing_any_of"] == [["/debt_schedule"]]
assert s.interest_cover_ebitda["value"] == Decimal("8")
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `balances` | `closing`, or `average` of the opening and closing net financial position | required |
| `ebitda_definition` | How EBITDA was measured, in words, not empty when given; echoed in the conventions | optional: without it the ratios on EBITDA are not computed |
| `interest_definition` | How interest was measured (gross, or net of interest income), in words, not empty when given; echoed in the conventions | optional: without it the interest covers are not computed |
| `income_statement` | `ebitda`, `ebit`, `interest` of the period, currency units | each amount optional |
| `closing` | `net_financial_position` with `gross_debt`, `cash` and `other_items` | each amount optional |
| `opening` | Same field at the start of the period | used with average balances, not used otherwise; each amount optional |
| `debt_schedule` | `discount_rate`: the cost of debt per period chosen by the analyst (decimal fraction); `debt_outstanding` at the valuation date (the start of the first period); optional `reserve_balance` (debt service reserve account at the valuation date); `periods`: a list of `{"cfads", "debt_service"}` up to the final maturity, at least one | optional: when it is not given, DSCR is empty and the present value of CFADS and the LLCR are not computed; every amount in it optional |

## Outputs

| Field | Meaning |
| --- | --- |
| `net_financial_position` | NFP used by the ratios, currency units |
| `interest_cover_ebit` | EBIT / interest, multiple |
| `interest_cover_ebitda` | EBITDA / interest, multiple |
| `nfp_to_ebitda` | NFP / EBITDA, multiple |
| `dscr` | CFADS / debt service of each period, multiple, in the order of the schedule; empty when the debt schedule is not given |
| `pv_cfads` | Present value of the CFADS at the valuation date, the start of the first period, currency units; null when the debt schedule is not given |
| `llcr` | (Present value of CFADS + reserve balance) / debt outstanding, multiple |
| `diagnostics.not_computed` | In the envelope, not in `value` (version 3, SPEC-0012): one entry per output not computed or ratio not defined, ordered by pointer, `{"pointer", "reason_code", "reason", "missing_any_of", "permitted"}`; `pointer` is the output from the envelope root (`/value/...`); `missing_input` lists in `missing_any_of` the one set of input pointers the output lacks; `not_defined` gives the reason a given term makes the ratio not defined; `out_of_range` says that the ratio exceeds the decimal range, about $7.9 \times 10^{28}$ (a denominator too small against its numerator), and names its numerator and denominator in `inputs_to_change_pointers`, a field present only on such an entry; empty when every output is computed and defined |

Ratios are objects `{"value": ...}`, as in every ratio group (version 3); the reason a ratio is not defined is its entry in `diagnostics.not_computed`.

## Partial input

Every amount is optional (version 2, SPEC-0007 R7). Give what the statements show: each output
is computed when its own amounts are given; otherwise it is null and listed in `diagnostics.not_computed`
with the JSON pointers of the inputs it lacks. A missing amount is never taken as zero and is
not an error by itself. The floor: at least one output must have every input it needs (a ratio
not defined by its own inputs counts); below it the input is refused with `FM-E027`, whose
message lists the alternative sets of inputs that would lift it, so a result made only of nulls
is never returned. With average balances an amount needs both `/closing/<field>`
and `/opening/<field>`. A given amount that already makes a ratio not defined (a zero
denominator, for example) decides first: the ratio is then not defined, with its reason, and not
listed.

| Output | Inputs it needs |
| --- | --- |
| `net_financial_position` | gross debt, cash, the amount of each other item given |
| `interest_cover_ebit` | EBIT, interest, `interest_definition` |
| `interest_cover_ebitda` | EBITDA, `ebitda_definition`, interest, `interest_definition` |
| `nfp_to_ebitda` | the net financial position, EBITDA, `ebitda_definition` |
| `dscr` (each period) | the CFADS and the debt service of the period |
| `pv_cfads` | `discount_rate` and the CFADS of every period |
| `llcr` | the present value of CFADS, `debt_outstanding` |

Without a debt schedule `dscr` is empty and `pv_cfads` and `llcr` are listed with
`/debt_schedule`, `llcr` once, `missing_input` (SPEC-0012 decision 14).

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Balances | closing, average of opening and closing (net financial position) | required |
| EBITDA definition | as given by the analyst, non-empty | optional; without it the ratios on EBITDA are not computed |
| Interest definition | as given by the analyst (gross, or net of interest income), non-empty | optional; without it the interest covers are not computed |
| Debt service | as given | fixed |
| LLCR discounting | end of each period, at `discount_rate` per period, the cost of debt chosen by the analyst | fixed |
| Reserve balance | added undiscounted to the LLCR numerator; when absent and the LLCR has its other inputs, none: reported in `meta.defaults_applied` (`/debt_schedule/reserve_balance`, `"0"`) with a warning, and not written into the input, so `meta.input_hash` differs from a reserve given as `0` | none (documented default) |
| Other items of the net financial position | none when `other_items` is absent and gross debt and cash are given: reported in `meta.defaults_applied` with a warning | none (documented default) |
| Debt schedule | optional; when it is not given, DSCR is empty and the present value of CFADS and LLCR are not computed (`missing_input` with `/debt_schedule`) | none |
| Not defined | a denominator positive by nature zero or negative: interest (the interest covers), EBITDA (NFP / EBITDA), debt service (DSCR), debt outstanding (LLCR); an interest cover also when its numerator (EBIT or EBITDA) is zero or negative | fixed |
| Zero amounts | a ratio is not defined only by the amounts of the row above; every other amount, in particular a balance item that can legitimately be zero (current assets, cash, inventories, receivables, payables, gross debt, equity as a numerator, D in D / equity, the net financial position), is used with its sign, and a zero numerator gives a ratio of 0 | fixed |
| Warning on the reserve | `FM-W014` when the reserve default applies; when the debt outstanding is zero or negative it says that the LLCR is not defined, so the assumption changes no number | fixed |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | `balances` missing; an empty or blank `ebitda_definition` or `interest_definition`; an unknown field; an amount that is not a decimal |
| `FM-E002` | A debt schedule is given with no periods; the message names `/debt_schedule/periods` |
| `FM-E003` | Discount rate at or below −100% per period; the message names `/debt_schedule/discount_rate` |
| `FM-E027` | Below the minimum input: no output has every input it needs; the message lists the alternative sets of inputs (any one is enough) |
| `FM-E008` | An amount beyond the decimal range, about $7.9 \times 10^{28}$, with `reason` `range`: a present value of CFADS at its period, with `/debt_schedule/discount_rate` in `pointers`; the present value of CFADS, the exact sum of the present values shown, at `/debt_schedule/periods`; the net financial position at its gross debt, cash and other items, the message naming it. The sum with the reserve is not an output: it enters the LLCR exactly. A discount rate whose base $1 + r$ exceeds the decimal range at `/debt_schedule/discount_rate`. A ratio beyond the range is not an error: it is `null`, listed in `diagnostics.not_computed` with `out_of_range` |

## Accuracy

Each present value of CFADS is the correctly rounded value of $\text{CFADS}_t / (1 + r)^t$, at most
half a unit of its last digit from the exact value ([precision of computed
values](../concepts/determinism.md#precision-of-computed-values)); the present value of CFADS is the
exact sum of the present values shown, rounded once (the totals rule, [precision of computed
values](../concepts/determinism.md#precision-of-computed-values)), so adding the values shown
exactly and rounding once gives its digits. The net financial position and its average are exact
sums rounded once. Each ratio is the correctly rounded value of its exact fraction of the exact
amounts: at most half a unit of its last digit, with up to 28 decimal places (fewer when the integer
part leaves less room in the 96-bit mantissa of the decimal type), ties to the even digit.

## Verified against

- Golden cases in `tests/golden/ratios.debt_service/`, whose expected values come from
  `scripts/reference_ratios.py` (Python decimal at 50 digits); the LLCR of a level CFADS equals
  the annuity closed form $C\,(1 - (1 + r)^{-n}) / r$ divided by the debt outstanding. Further
  cases cover the reserve balance, a missing schedule and each not-meaningful sign. Confirmed by
  the independent reference of the promotion audit of 2026-12-24.
- Golden cases with partial input (interest without its definition, a period without debt
  service, a schedule without the discount rate) and a seeded random comparison on partial
  inputs, against `scripts/reference_ratios_partial.py`.
