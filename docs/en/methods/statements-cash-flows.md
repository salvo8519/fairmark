# Cash flow statement (`statements.cash_flows`)

Builds, for each pair of consecutive financial years, the cash flow statement of OIC 10 by the
indirect method: operating activities (A) from the profit or loss for the year, investing
activities (B), financing activities (C), cash at the start and at the end of the year, the
non-cash transactions excluded from the three sections, the reconciliation with the change in
the net financial position, and the free cash flow lines that
[`dcf.free_cash_flows`](dcf-free-cash-flows.md) takes. Abridged and micro filers are exempt
from the statement (art. 2435-bis and 2435-ter of the Civil Code): the method rebuilds it from
the totals of two balance sheets and one income statement.

The input is the input of [`statements.reorganise`](statements-reorganise.md), unchanged, plus
three optional blocks: `classification`, `movements` and `free_cash_flow_taxes`. The same
`years` payload is valid for both methods. Every reorganised amount is computed by
`statements.reorganise` version 6 on the same years, treatments and adjustments.

Method version: 1. Status: preview.

## Formula

For the pair of years ending on $t-1$ and $t$, with $\Delta X = X_t - X_{t-1}$:

$$
\Delta \text{cash} = \text{C.IV}_t - \text{C.IV}_{t-1} = A + B + C
$$

Operating activities (A):

- line 1 = profit or loss for the year + income taxes + (C17 + lease interest − C16) − C15 −
  gains or losses on disposals;
- line 2 = line 1 + change in provisions and employee severance indemnity + depreciation and
  amortisation + write-downs of fixed assets outside depreciation − value adjustments of
  financial assets (D);
- line 3 = line 2 − Δ inventories − Δ trade receivables + Δ trade payables − Δ prepayments +
  Δ accruals + other changes in working capital;
- A = line 3 + the cash amounts of interest, dividends and income taxes, and the use of
  provisions, when given.

The residual line, other changes in working capital, is − Δ WC less the accruals added back in
line 1, less the cash amounts given, less the other working capital lines computed, with
WC = C.I + C.II (less financial receivables and non-operating parts) + prepayments − payables
(less financial debt, shareholder loans and intercompany financing) − accruals. The totals of
A, B and C therefore do not depend on the detail given.

Investing activities (B): net investment in tangible and intangible fixed assets
$= -(\Delta(\text{B.I} + \text{B.II}) + \text{B10 a to c} - \text{revaluations}) +
(\text{proceeds} - \text{carrying amount})$; − Δ B.III + D; − Δ C.III (less its non-operating
and hedging parts); − Δ financial receivables; − Δ other non-operating assets.

Financing activities (C): Δ financial debt (with intercompany financing received); lease
principal repaid = Δ lease liability − right-of-use assets acquired; Δ shareholder loans
(+ conversions into equity); capital contributions, capital repaid and dividends paid when
given; other equity movements = Δ equity (with the lease equity effect, less subscribed capital
unpaid) − profit − revaluations − conversions − the equity lines given.

Reconciliation with the net financial position (NFP):

$$
-\Delta \text{NFP} = A + B + C - \Delta \text{operating cash} - \Delta \text{gross debt} -
\Delta \text{other items}
$$

Free cash flow lines of the later year: `ebit` = operating profit; capital expenditure =
Δ operating fixed assets + B10 a to c + lease depreciation − revaluations (zero or more, a net
disinvestment as a positive adjustment); change in net working capital = Δ operating working
capital; the change in operating provisions as an adjustment; interest expense = interest and
other financial charges; net borrowing = Δ gross debt. With a non-negative operating profit and
a notional rate $\tau$:

$$
FCFF = EBIT \times (1 - \tau) - (\Delta IC - NC)
$$

where $NC$ = revaluations − write-downs of fixed assets outside operating profit.

## Example

The synthetic company of the golden case `synthetic-ordinary` (two years, ordinary layout,
every movement given, classification `operating`):

| Section | Amount |
| --- | --- |
| Line 1 | 350000 |
| Line 2 | 555000 |
| Line 3 | 495000 |
| Operating activities (A) | 382000 |
| Investing activities (B) | −282000 |
| Financing activities (C) | 20000 |
| Change in cash (240000 − 120000) | 120000 |
| Reconciliation with the net financial position | 80000 (the NFP falls from 380000 to 300000) |
| Free cash flow to the firm (rate 0.24) | 125120 |
| Free cash flow to equity | 144720 |

The same company under `by_source` gives A 412000, B −274000 and C −18000: interest paid moves
to C, interest and dividends received to B, and the change in cash is the same.

```python
from decimal import Decimal

import fairmark as fm

def year(date, cash, net_income=None):
    y = {"date": date, "reclassified": {"balance_sheet": {"net_financial_position": {
        "position": {"gross_debt": "500", "cash": cash, "other_items": []}}}}}
    if net_income is not None:
        y["reclassified"]["income_statement"] = {"net_income": net_income}
    return y

r = fm.statements.cash_flows([year("2023-12-31", "100"), year("2024-12-31", "150", "80")])
pair = r.pairs[0]
assert pair["change_in_cash"] == Decimal("50")
assert pair["operating_activities"]["total"] is None  # the reclassified form gives no detail
```

## Inputs

- `years`, `amounts_unit`, `treatments`, `adjustments`, `net_financial_position_views`,
  `esma_placements`: as in `statements.reorganise`; two or more years, each with its `date`.
- `classification.interest_and_dividends`: `operating` (default) or `by_source`.
- `classification.hedging_derivatives`: `operating`, `investing` or `financing`, the section of
  the hedged item; needed only when a hedging derivative asset within C.III or a derivative
  liability within provisions B is given and not zero.
- `movements`: one entry per later year of a pair, keyed by `date`, each amount optional and
  zero or more: `interest_paid`, `interest_received`, `dividends_received`,
  `income_taxes_paid`, `use_of_provisions`, `disposals` (`proceeds`, `carrying_amount`),
  `revaluations`, `loans_raised`, `loans_repaid`, `capital_contributions`, `capital_repaid`,
  `dividends_paid`, `shareholder_loans_converted_to_equity`.
- `free_cash_flow_taxes`: `kind` `notional_rate` with `notional_tax_rate` and `negative_ebit`,
  or `kind` `amounts` with `operating_taxes` (one `{date, value}` per pair) and optionally
  `interest_tax_rate`.

## Outputs

`pairs`, oldest first, each with `from_date`, `to_date`, the labels, `cash_at_start`,
`cash_at_end`, `change_in_cash`, `operating_activities` (its `lines`, `profit_before_tax`,
`line_1`, `line_2`, `line_3`, `working_capital_total`, `other_adjustments_total` and `total`),
`investing_activities` and `financing_activities` (`lines`, `details` and `total`),
`non_cash_transactions`, `net_financial_position_reconciliation`, `free_cash_flow_lines`,
`free_cash_flow_to_firm` and `free_cash_flow_to_equity`. Each line has an `id`, a `label`, the
line of OIC 10 Schema 1 it presents (`oic10_line`) and its `value`, positive for an inflow.

## Defaults

| Field | Default | Listed in `meta.defaults_applied` | Warning |
| --- | --- | --- | --- |
| `classification.interest_and_dividends` | `operating` (OIC 10, the text in force) | yes | `FM-W024` |
| `movements[].disposals` | none: no disposals, any gain or loss left in A | yes | `FM-W025` |
| `movements[].revaluations` | none | yes | `FM-W026` when A.III rises |

An entry of `movements` with only `date` is filled in for each pair that has none, so that these
defaults are named by their pointer. The defaults of `statements.reorganise` are listed too.

## Conventions (explicit, reported in `explain.conventions`)

- Cash is C.IV in full in both years; an `operating_cash` adjustment moves no cash out of the
  statement.
- Classification by the OIC 10 nature of each aggregate, whatever its reorganisation treatment:
  B.III, C.III, financial receivables and the non-operating parts of C.II and C.III in B;
  financial debt, intercompany financing received and shareholder loans in C; provisions, the
  employee severance indemnity, accrued interest, tax instalments and non-current trade payables
  in A.
- Interest and dividends: `operating` (OIC 10 paragraphs 41 and 42) or `by_source`; income
  taxes in A; dividends paid in C.
- The cash flows of hedging derivatives are presented in the section of the hedged item; the
  reserve for hedges of expected cash flows (A.VII) is not cash.
- D18 and D19 are all on the change in financial fixed assets.
- Without a `lease` adjustment the lease principal repaid is 0.
- The cash amounts of interest, dividends and income taxes not given are never estimated from
  the accruals.
- The effect of exchange rates on cash is not separated.
- Every line is one exact expression rounded once; every total is the exact sum of the values
  shown on its lines, rounded once, a tie to the even last digit.

## Checks

Listed in `diagnostics.checks` at `/value/pairs/{p}`, compared on exact values:

| Id | Relation |
| --- | --- |
| `change_in_cash_equals_flows` | A + B + C = change in cash |
| `net_financial_position_reconciles` | the reconciliation equals − the change in the NFP |
| `working_capital_lines_sum` | the working capital lines add up to the change in working capital less the accruals of line 1 and the cash amounts |
| `disposals_within_investment` | investments + disinvestments = net investment, when `disposals` is given |
| `loans_within_change` | loans raised − loans repaid = change in financial debt, when either is given |

A difference in the first three is an internal defect (`FM-E012`); in the last two it is
refused (`FM-E026`).

## Errors

`FM-E001` (a movement date that is not the later date of a pair, a date given twice, a negative
movement, a tax basis incomplete or contradictory), `FM-E026` (a gross investment below zero,
loans that do not match the change in debt), `FM-E027` (fewer than two years, or no pair with the
cash of both years and the net income of the later year), and the errors of
`statements.reorganise` on the same years. A value beyond the decimal range is never an error: it
is not computed, with `out_of_range`.

## Limitations and practice notes

- The effect of exchange rates on cash is not separated (warning `FM-W027` when C17-bis is not
  zero).
- All interest is in operating activities under `operating`: the aggregates do not identify the
  interest that relates directly to an investment or a financing.
- Without the `disposals` movement, the results of disposals stay in operating activities.
- Leases are restated only through `lease` adjustments.
- A year in the reclassified form gives only the lines its totals allow: cash, the change in
  cash and the profit; the sections are not computed and no total is split.
- `statements.reorganise` refuses a negative depreciation or interest expense, so the rule of
  R19 for those cases is reached only by the lines themselves (unit test).

## Verified against

- `scripts/reference_cash_flows.py`, written from SPEC-0011 and its Amendment A with Python
  `decimal` at 50 digits, reading the reorganised amounts from the independent reference of
  SPEC-0005: the nine golden cases of `tests/golden/statements.cash_flows/` and the chain case
  of `tests/golden/dcf.free_cash_flows/`. The reference and the engine were written by the same
  author, so the independent check is the numerical audit of the pull request.
- Rust tests of every acceptance criterion and properties on generated inputs: A + B + C equals
  the change in cash, the reconciliation equals minus the change in the NFP, the change in cash
  does not depend on the classification, the free cash flow identity holds exactly.

## Sources

OIC 10, *Rendiconto finanziario* (December 2016); IAS 7, *Statement of Cash Flows* (2023
edition, and as amended by IFRS 18); Civil Code art. 2425-ter, 2435-bis and 2435-ter. The full
list is in [SPEC-0011](https://github.com/salvo8519/fairmark/blob/main/specs/0011-cash-flow-statement/spec.md#sources);
the source of each golden case is in [`tests/golden/statements.cash_flows/`](https://github.com/salvo8519/fairmark/tree/main/tests/golden/statements.cash_flows).
