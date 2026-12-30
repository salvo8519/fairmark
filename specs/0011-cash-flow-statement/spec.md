# SPEC-0011 — Cash flow statement (OIC 10, indirect method) from the reorganised statements of consecutive financial years

| | |
| --- | --- |
| Status | Approved by the maintainer on 2026-12-27. Aligned on 2026-12-27 with `main` (commit f56e731) and with the engine-wide rules of 2026-12-25 and 2026-12-26: R1, R2, R7, R8, R11 and R16 to R22 amended, R23 to R26 and AC16 to AC21 added, sources verified on primary sources, Open questions 17 to 25 added and answered by the maintainer on 2026-12-27, each as recommended. The answers of 2026-11-09 (1 to 16) and of 2026-12-27 (17 to 25) are binding. Pull request #570 (issue #561) is merged on `main` (commit c22cad4): `statements.reorganise` is at version 6, as Open question 25 requires before the method code starts (task T0, 2026-12-30). Amendment A of 2026-12-30 records the maintainer's decisions A1 to A7 (adjustments not classified by R5, B.III treated as operating, non-operating assets that are not fixed assets, hedging derivatives, reclassified years, R11, the starting profit); it prevails where the earlier text reads otherwise |
| Milestone | M2 (release 0.1.0); epic #34; issue #253 |
| Owner | @salvo8519 |
| Formula basis | The indirect method of OIC 10 (Appendix A, Schema 1) with the IAS 7 classification for the IFRS mapping, built from the changes between two reorganised balance sheets and the income statement of the later year; free cash flow to the firm as NOPAT − change in operating invested capital (Koller, Goedhart, Wessels, *Valuation*; SPEC-0001 R2). Verified against an independent exact decimal reference script and a synthetic two-year company built on the structure of OIC 10 Schema 1 and IAS 7 Illustrative Example A with changed numbers (maintainer decision of 2026-11-08 for #36). Every value is computed exactly and rounded once, and every total shown line by line is the exact sum of its lines (ADR 0019 decision 8; the totals rule, SPEC-0001 R56) |
| Related | SPEC-0005 (`statements.reorganise` version 5 on `main`: R20, R23, R35, R37 to R41, R51 to R53; version 6 in pull request #570 for issue #561, pending merge), SPEC-0001 (`dcf.free_cash_flows` version 5, `FreeCashFlowLines`, R56), SPEC-0007 (`NetFinancialPosition`; R15, the one rule of "not defined"), SPEC-0012 (reason codes, R5, R21), SPEC-0013 (R9, order of the checks), SPEC-0014 (dated years, R19, R20), SPEC-0015 (R14, `out_of_range`); ADR 0009 (typed calls), ADR 0012 (preview), ADR 0014 (G1 to G10), ADR 0019 (decision 8, the exact fraction); issues #36, #258, #259, #263, #266 (all closed) and #561 (open); practice audit of SPEC-0005 of 2026-11-09, section E |
| Commit scope | `statements` (existing in `scripts/conventions.py`) |

## Analysis

### What exists and what this spec needs
State of `main` on 2026-12-27 (commit f56e731). The dependencies named by answer 10 are all
merged: issues #36, #258, #259, #263 and #266 are closed.
- `statements.reorganise` (SPEC-0005) is at version 5 and available. It returns, per year, the
  reorganised balance sheet (operating fixed assets, operating working capital, operating
  provisions, invested capital, non-operating assets, equity, quasi-equity, net financial
  position with composition, debt-like items) and the income statement with IFRS 18 aligned
  subtotals. With two or more years every year has a closing `date` and the call has one
  `amounts_unit` (SPEC-0014 R19, R20).
- `value.changes` (SPEC-0005 R23 as rewritten by amendment I of 2026-12-21, R37) has one entry
  per pair of consecutive years with eleven changes: `change_in_operating_fixed_assets`,
  `change_in_operating_working_capital`, `change_in_operating_provisions`,
  `change_in_invested_capital`, `change_in_non_operating_assets`,
  `change_in_total_funds_invested`, `change_in_equity`, `change_in_quasi_equity_items`,
  `change_in_net_financial_position`, `change_in_debt_like_items` and
  `change_in_total_sources`, each the amount of the later year − the amount of the earlier
  year, with the check `change_in_funds_invested_equals_change_in_sources` (R39).
- `implied_net_investment`, which the practice audit of 2026-11-09 (section E.2) recommended, is
  not returned: decision I1 of SPEC-0005 keeps "capital expenditure SHALL NOT be estimated"
  (R23, convention K3) and leaves the investment to this spec, with its own conventions (R14,
  R18). Decision I1 is later than answer 12 and prevails on this point (Open question 17).
- A change whose difference leaves the decimal range is null and listed with the reason code
  `out_of_range`, and the relation that reads it is `not_checked`; it is never an error
  (SPEC-0005 R37 item 2, R38 item 4). This spec follows the same rule (R24).
- C17-bis may be derived from its parts, exchange gains less exchange losses, and then enters
  the financing result like a given total (SPEC-0005 R35, R53).
- An item not given and an item given as zero are different (SPEC-0005 R51, R52): a year
  without an income statement or a balance sheet gives null outputs, never zero.
- Pull request #570 (issue #561, open, not merged) computes every aggregate of the
  reorganisation as an exact sum rounded once and checks the identities on exact values
  (SPEC-0005 R63 and R64 in that pull request; decision of the maintainer of 2026-12-26:
  identity and reconciliation checks compare exact values, never rounded ones). It moves
  `statements.reorganise` to version 6. This spec cites it as a decision pending merge.
- `dcf.free_cash_flows` is at version 5. It takes, per period, `FreeCashFlowLines`: `ebit`,
  `depreciation_and_amortisation` (zero or more), `capital_expenditure` (zero or more),
  `change_in_net_working_capital` (positive for an increase), `other_adjustments` (labelled,
  positive for an inflow), optional `operating_taxes`, `interest_expense`, `net_borrowing`; and
  once `notional_tax_rate` with `negative_ebit`, or `interest_tax_rate`. Its totals follow the
  totals rule (SPEC-0001 R56).
- Warnings carry stable codes `FM-W` and three digits (`docs/en/reference/warnings.md`; the
  last one on `main` is `FM-W021`). The four warnings of this spec keep their names as the
  names of their conditions and take the next free codes when the method is implemented.
- Shared code that this method reuses and never copies: `num::total` (the totals rule),
  `wide::Exact` (the exact fraction and its one rounding), `statements/changes.rs` (the changes
  between years and the rule of an amount not computed) and `statements/checks.rs` (relations
  `reconciled` or `not_checked`).

### Option A: an extension of `statements.reorganise`
A `cash_flows` block next to `changes`, filled for every pair of consecutive years.
- For: one call; one source of every reorganised amount; no second schema.
- Against: every multi-year reorganisation carries the cash flow block, its conventions and its
  `not_computed` entries (several dozen lines per pair), also when the analyst asked only for
  ratios; the input grows by the cash flow choices (classification, movements, tax basis) that
  have no meaning for a reorganisation; a change of OIC 10 (the 2026 draft) would force a version
  of the reorganisation itself, already in the v2 batch of ADR 0014; the tool description for
  agents covers two intents.

### Option B: a new method `statements.cash_flows` on the same input (recommended)
A method that takes the `statements.reorganise` input unchanged plus three optional blocks
(classification, movements, tax basis for the free cash flows) and calls the reorganisation
engine through its typed function (ADR 0009).
- **Maintainability.** Separate versions: a change of OIC 10 bumps this method only; the
  reorganisation keeps its contract. Shared input types are reused, not copied (G9).
- **One envelope.** Each call returns one G4 envelope whose `diagnostics` speak only of its own
  outputs; numbers are identical by construction because the reorganised amounts come from the
  same engine (AC3).
- **Agents.** One tool per intent ("cash flow statement", "reorganise the statements"); the same
  `years` payload is passed verbatim to both; the cash flow schema stays small enough for strict
  tool modes.
- Cost: the reorganisation runs again inside the call (additions only; negligible).

Option C, a method that takes the *output* of `statements.reorganise` as input, is rejected:
error pointers would point into a derived document the user never wrote, and the income
statement items the cash flow needs (item 20, C15, C16, C17) would have to be carried twice.

## Problem
An analyst who values or lends to a small or medium-sized Italian company needs to see how the
company generated and
used cash: OIC 10 requires the statement for ordinary filers, abridged and micro filers are
exempt (art. 2435-bis, art. 2435-ter), and banks rebuild it from the aggregates. A valuer needs
the historical free cash flows on the same basis as the forecast flows of `dcf.free_cash_flows`.
Both come from the same changes between consecutive balance sheets. The engine must build the
OIC 10 indirect statement from whatever totals are given, reconcile it with the change in cash
and with the change in the net financial position, derive the free cash flows consistently, state
every line it presents net for lack of detail, and never fill a missing amount with zero unless
a documented default applies.

## Scope
**In scope (version 1):** one method, `statements.cash_flows`, that takes two or more dated
consecutive financial years in the `statements.reorganise` input (statutory or reclassified form,
mixed allowed) and returns, for each pair of consecutive years:
- the OIC 10 indirect statement: A operating activities (profit-based reconciliation), B
  investing activities, C financing activities, increase or decrease in cash, cash at the start
  and at the end;
- the non-cash transactions excluded from it;
- the reconciliation with the change in the net financial position;
- the free cash flow lines in the `FreeCashFlowLines` type and, when a tax basis is given, the
  free cash flow to the firm and to equity computed by `dcf.free_cash_flows`.

**Out of scope:** the direct method (OIC 10 Schema 2); consolidated statements; the effect of
exchange rates on cash (not separable from aggregates; stated as a limitation); acquisitions and
disposals of business units (OIC 10, December 2016, paragraphs 50 to 52); forecast cash flows
(SPEC-0001); NOPAT taxes
(SPEC-0001); the ratios built on cash flows (SPEC-0007, future); the DSCR of the CNDCEC
indicators (SPEC-0005 future extension 6).

**Future extensions (each additive):** the direct method; a `cash_equivalents` "of which" of
C.III for the IAS 7 definition; exchange rate effect when foreign currency cash is given; the
final text of the OIC 10 amendment when it is published (Open questions 2 and 21).

## User stories
- As a credit analyst with two abridged filings, I want the operating, investing and financing
  flows from the totals I have, with the lines presented net named as such, so that I can judge
  the cash generation of a company that files no cash flow statement.
- As a valuer, I want the historical FCFF on the same lines that `dcf.free_cash_flows` takes, so
  that the base flow of my forecast is consistent with the history.
- As an AI agent, I want to pass the same `years` I passed to `statements.reorganise`, and read
  in `diagnostics` which lines are not computed and which input would complete them.
- As a reviewer, I want the change in cash and the change in the net financial position to
  reconcile line by line, with both balance sheet amounts substituted in `explain`.

## Requirements (EARS)

### Method and input
- **R1** — THE ENGINE SHALL provide the method `statements.cash_flows` version 1, status preview
  (ADR 0012), following ADR 0014 G1 to G10, computing every reorganised amount through the typed
  function of `statements.reorganise` on the same `years`, `treatments` and `adjustments`, so that
  each reorganised amount it uses equals the one `statements.reorganise` returns for the same
  input.
- **R2** — THE ENGINE SHALL take the `years`, `treatments` and `adjustments` of the
  `statements.reorganise` contract in force when the method is implemented (version 5 on
  `main`: a closing `date` for each year of an input of two or more years and one
  `amounts_unit` per call, SPEC-0014 R19 and R20), with its types reused and not copied (G9),
  and three optional blocks: `classification` (R7), `movements` (R9) and
  `free_cash_flow_taxes` (R19). A year without its date, or an ambiguous amounts unit, SHALL be
  refused as in that contract (G10.4). The whole input of that contract SHALL be accepted, so
  that one payload is valid for both methods: its inputs for the ESMA view
  (`net_financial_position_views`, `esma_placements`) are validated as in that contract and
  change no line of this statement, and WHEN either is given a convention SHALL say so and
  that the reconciliation of R17 uses the functional net financial position (SPEC-0005 R29;
  Open question 24).
- **R3** — THE ENGINE SHALL sort the years by date and build one statement for each pair of
  consecutive years (consecutive as defined by SPEC-0005 R2, end-of-month rule included),
  labelled by the closing dates of both years; the flows SHALL be those of the financial year
  ending on the later date.
- **R4** — (Floor, ADR 0014 G10.) IF fewer than two years are given, or no pair has the cash
  (C.IV, or the cash of the reclassified net financial position) of both years and the profit or
  loss of the later year, THEN THE ENGINE SHALL refuse the input with `FM-E027` (input below the
  minimum of the method, ADR 0014 G10, the code shared with the ratios; Open question 9), reason
  `missing`, listing the alternative minimum sets in `missing_any_of` and stating the fix.

### Classification
- **R5** — THE ENGINE SHALL assign the change of every balance sheet aggregate between the two
  years, and every income statement item of the later year, to exactly one line of Appendix A,
  by its OIC 10 nature: financial fixed assets (B.III) and current financial assets (C.III) to
  investing whatever their reorganisation treatment; financial debt and shareholder loans to
  financing whatever their treatment (`financial_debt` or `quasi_equity`); provisions and the
  employee severance indemnity to operating, also when treated as debt-like; dividends declared
  and not paid (SPEC-0005 R22) to financing when paid. The reorganisation treatments SHALL change
  only the free cash flow lines (R16), never the OIC 10 classification; the convention SHALL say
  so.
- **R6** — Cash SHALL be C.IV in full in both years (OIC 10 paragraph 11); an `operating_cash`
  adjustment of the reorganisation SHALL NOT move any amount out of cash in this statement, and
  the convention SHALL say so. C.III SHALL NOT be cash.
- **R7** — THE ENGINE SHALL take the convention `classification.interest_and_dividends`, an
  enumeration:
  - `operating`: interest paid, interest received and dividends received in operating
    activities (OIC 10, December 2016, paragraphs 41 and 42; IAS 7, 2023 edition, paragraph 33,
    one of the two presentations it allows to an entity that is not a financial institution).
    Paragraph 41 of OIC 10 excepts the interest that relates directly to an investment or to a
    financing: the aggregates do not identify it, so the convention SHALL state that all
    interest is in operating activities;
  - `by_source`: interest paid in financing activities, interest and dividends received in
    investing activities (OIC 10 consultation draft of May 2026, paragraphs 35, 37 and 39,
    Proposal 2, not in force; IAS 7 as amended by IFRS 18, paragraph 34A, applied when IFRS 18
    is applied).
  Dividends paid SHALL be in financing activities under both (OIC 10 paragraph 42; IAS 7
  paragraph 33A as amended by IFRS 18). WHEN the convention is not given,
  THE ENGINE SHALL apply the documented default `operating` (OIC 10, December 2016, the text
  in force), list it in
  `meta.defaults_applied` and issue the warning `classification_default`, because it determines
  the totals of A, B and C (Open questions 2 and 21). The value used SHALL be reported in
  `explain.conventions`.
- **R8** — THE ENGINE SHALL exclude non-cash transactions from the three sections and list them
  in a `non_cash_transactions` block (OIC 10, December 2016, paragraph 53; IAS 7 paragraphs 43
  and 44): right-of-use assets acquired under a restated lease (from the `lease` adjustment:
  change in the lease asset + lease depreciation of the later year), revaluations of fixed assets
  credited to equity when given (R9), write-downs and revaluations (B10 c, D18, D19), and
  conversions of shareholder loans into equity when given.

### Movements not visible in two balance sheets
- **R9** — THE ENGINE SHALL accept `movements`, a list keyed by the `date` of the later year of a
  pair (G6), each entry with optional amounts in the unit of the call: `interest_paid`,
  `interest_received`, `dividends_received`, `income_taxes_paid`, `use_of_provisions`,
  `disposals` (`proceeds`, `carrying_amount`), `revaluations` (credited to equity),
  `loans_raised`, `loans_repaid`, `capital_contributions`, `capital_repaid`, `dividends_paid`,
  `shareholder_loans_converted_to_equity`; all zero or more. A `date` that is not the later date
  of a pair, or a date given twice, SHALL be `FM-E001` with the pointer and the valid dates in
  `expected`; a negative amount SHALL be `FM-E001`.
- **R10** — WHEN a movement is given, THE ENGINE SHALL present the gross lines it allows
  (investments and disinvestments, loans raised and repaid, use of provisions, taxes and interest
  paid) and SHALL take its counterpart out of the net line where it would otherwise sit, so that
  every section total is unchanged by the detail. IF a given movement makes a derived gross
  amount negative (for example a `carrying_amount` of disposals that makes the gross investment
  in fixed assets negative, or `loans_repaid` that makes `loans_raised` implied negative), THEN
  THE ENGINE SHALL return `FM-E026` with both amounts, the pointers and the fix.
- **R11** — Rewritten by Amendment A (section A.7), which prevails; the text of 2026-12-27 is
  replaced.

### Operating activities (A)
- **R12** — THE ENGINE SHALL return, in the order of Appendix A.1: the profit or loss of the
  later year; income taxes, net interest, dividends received and results of disposals added back
  (line 1, profit before income taxes, interest, dividends and gains or losses on disposals); the
  non-cash adjustments with no counterpart in working capital (line 2); the changes in working
  capital (line 3); the other adjustments (cash amounts of interest, taxes, dividends, use of
  provisions); and `operating_activities` (A). Profit before tax SHALL also be returned as a line,
  so that the presentation of the 2026 draft (starting from profit before tax) can be read from
  the same output. Both the profit or loss for the year and the profit before tax are lines;
  there is no `starting_point` choice (Open question 16).
- **R13** — The changes in working capital SHALL be computed from the operating working capital
  of the reorganisation with cash (R6) and the counterparts of R10 removed, as: inventories;
  trade receivables and trade payables when their trade parts are given in both years;
  prepayments and accrued income; accruals and deferred income; and
  `other_changes_in_working_capital` with its composition listed in `explain`. A detail line
  whose parts are missing SHALL be not computed and its amount SHALL stay in the other line, as
  reported. Write-downs of receivables (B10 d) SHALL NOT be added back: they are within the
  change in receivables, net of the allowance.

### Investing activities (B)
- **R14** — THE ENGINE SHALL return the investing lines of Appendix A.2: net investment in
  tangible and intangible fixed assets = −(change in operating fixed assets + depreciation and
  amortisation + write-downs of fixed assets − revaluations given − right-of-use assets
  acquired),
  split into investments and disinvestments when `disposals` is given; change in financial fixed
  assets; change in current financial assets (C.III); change in non-operating assets other than
  financial; under `by_source`, interest and dividends received; and `investing_activities` (B).

### Financing activities (C)
- **R15** — THE ENGINE SHALL return the financing lines of Appendix A.3: change in financial debt
  (or loans raised and repaid when given), lease principal repaid (change in the lease liability −
  right-of-use assets acquired), change in shareholder loans, capital contributions and repaid,
  dividends paid (including the change in dividends declared and not paid), other equity
  movements = change in equity − profit of the later year − the equity lines given − non-cash
  equity movements; under `by_source`, interest paid; and `financing_activities` (C).

### Cash and the net financial position
- **R16** — THE ENGINE SHALL return `cash_at_start` and `cash_at_end` (R6), `change_in_cash` =
  `cash_at_end` − `cash_at_start`, one exact subtraction (R23; Open question 22), and the check
  `change_in_cash_equals_flows` in `diagnostics.checks`, with `pointer` `/value/pairs/<p>` and
  `pointers` empty, because both sides are outputs (SPEC-0005 R39): `reconciled` when A, B, C
  and both cash amounts are computed and the exact value of A + B + C equals the exact value
  of the change in cash (R23 item 4); `not_checked` when a side is null, whatever its reason
  code (R21, R24). Because every line is a change of a given aggregate or an item of the later
  year, a difference SHALL be an internal invariant (`FM-E012` naming the relation), never a
  user error and never `FM-E026`. The checks of the pairs SHALL follow the shared order of
  SPEC-0013 R9 (by pointer, then `id`).
- **R17** — THE ENGINE SHALL return the reconciliation with the net financial position:
  − change in net financial position = A + B excluding the changes of financial assets inside the
  net financial position + C excluding the principal movements of items inside the net financial
  position − non-cash changes of the net financial position (right-of-use liabilities, accrued
  interest moved by adjustment, write-downs of financial assets inside it), each line labelled,
  its total following the totals rule (R23 item 2), and the check
  `net_financial_position_reconciles` against `change_in_net_financial_position` of SPEC-0005
  R37, compared on exact values (R23 item 4): `reconciled`, or `not_checked` when a side is
  null, including a change that `statements.reorganise` returns as null with `out_of_range`
  (SPEC-0005 R38 item 4); a difference is `FM-E012`.

### Free cash flows
- **R18** — THE ENGINE SHALL return, for each pair, `free_cash_flow_lines` in the
  `FreeCashFlowLines` type of `dcf.free_cash_flows` (G9, type reused):
  `ebit` = `operating_profit` (SPEC-0005 R20); `depreciation_and_amortisation` as reorganised
  (B10 c included when `operating`); `capital_expenditure` = implied investment in operating fixed
  assets, derived by this method because `statements.reorganise` returns no
  `implied_net_investment` (SPEC-0005 decision I1; Open question 17) = change in operating
  fixed assets + depreciation and amortisation + write-downs of
  fixed assets − revaluations given (right-of-use assets acquired stay in it, Open question 7),
  when zero or more; `change_in_net_working_capital` = `change_in_operating_working_capital`
  (SPEC-0005 R20, R37); `other_adjustments`: the change in operating provisions (positive for an
  increase) and the net disinvestment as a positive inflow when the implied investment is
  negative (then `capital_expenditure` is zero, as SPEC-0001 R5 requires). B10 c with the
  treatment `investing` is not in `ebit` and SHALL NOT be added back. THE ENGINE SHALL hold the
  identity
  FCFF = NOPAT − (change in invested capital − non-cash changes in invested capital) on exact
  values (R23 item 4; property, AC10).
- **R19** — WHEN `free_cash_flow_taxes` is given (`kind` `notional_rate` with
  `notional_tax_rate` and `negative_ebit`, or `kind` `amounts` with `operating_taxes` keyed by
  date and `interest_tax_rate`), THE ENGINE SHALL compute `free_cash_flow_to_firm` and
  `free_cash_flow_to_equity` through the typed function of `dcf.free_cash_flows` in force
  (version 5 on `main`), whose totals follow the totals rule (SPEC-0001 R56), with
  `interest_expense` = `interest_and_other_financial_charges` of the later year and
  `net_borrowing` = change in `net_financial_position.gross_debt`; it SHALL record the method
  version of `dcf.free_cash_flows` used. WHEN it is not given, both SHALL be not computed with
  the pointer `/free_cash_flow_taxes`; no tax rate SHALL be assumed. WHEN
  `depreciation_and_amortisation` or `interest_expense`, which `FreeCashFlowLines` requires
  zero or more (SPEC-0001 R5), is negative as reorganised, THE ENGINE SHALL return
  `free_cash_flow_lines`, `free_cash_flow_to_firm` and `free_cash_flow_to_equity` as null,
  each listed with `reason_code` `not_applicable`, empty `missing_any_of` and `permitted`, and
  a reason that names the amount and its sign; it SHALL NOT move the amount to
  `other_adjustments`, SHALL NOT refuse the call and SHALL return the statement (Open
  question 23). WHEN a
  free cash flow exceeds the decimal range, it SHALL be not computed with `out_of_range`
  (R24). An error of the typed function SHALL never be returned by this method: it would name
  a field the user never wrote.

### Reporting, best effort, errors
- **R20** — THE ENGINE SHALL report in `explain` one step per line with the amounts of both years
  substituted (or the income statement item), the convention of every net line, and the method
  versions of `statements.reorganise` and, when used, of `dcf.free_cash_flows`; every default
  in `meta.defaults_applied` (`{pointer, value, reason}`); every warning in
  `diagnostics.warnings` with its stable code (Interfaces). Every step SHALL be recomputable:
  it writes every value it uses and the operation, so that a reader who repeats the operation
  exactly on the values written and rounds once obtains the value of the step; a negative
  value written after an operator is written between parentheses (`num::operand`). A line not
  computed SHALL have no step. The conventions of `statements.reorganise` that concern an
  amount this method reads SHALL be reported too: an item taken as zero because it is not given
  (SPEC-0005 R51) and a difference of form, layout or choices between the years of a pair
  (SPEC-0005 R41, K5 to K7).
- **R21** — WHEN an output cannot be computed because an input it needs is missing, THE ENGINE
  SHALL return it as `null` with a `diagnostics.not_computed` entry (`reason_code`,
  `missing_any_of`), compute every other output, and treat a missing amount as zero only where
  the computability table names a documented default. A line that is null because a
  reorganised amount or a change it reads is null SHALL take the `reason_code`,
  `missing_any_of` and `permitted` of the entry of that amount, by the rule of SPEC-0005 R38
  items 1 and 2 and through the same code (`statements/changes.rs`), with no rule of its own
  about which inputs are missing. A pair with a reclassified year SHALL give the lines its
  totals allow (Appendix A, column "Reclassified") and list the detail lines as not computed.
- **R22** — The same input SHALL give the same output bit for bit, with no tolerance anywhere;
  the arithmetic is that of R23. Errors SHALL follow ADR 0014 G5, reusing `FM-E001`,
  `FM-E012`, `FM-E026` and `FM-E027` (R4). `FM-E008` SHALL NOT be returned by this method
  (R24).

### Exact values, range, zero and absent (engine-wide rules)
These requirements apply to this method the rules that the maintainer set for the whole engine
on 2026-12-25 and 2026-12-26 (ADR 0019 decision 8; the totals rule of SPEC-0001 R56;
`docs/en/concepts/determinism.md`; SPEC-0007 R15; issue #561).

- **R23** — Every value exact and rounded once.
  1. **Lines.** Each line SHALL be one exact expression of the amounts it names (reorganised
     amounts of the two years, items of the later year, movements given), computed with the
     exact fraction (`wide::Exact`, ADR 0019 decision 8) and rounded once to the decimal type,
     a tie to the even last digit. It SHALL never be a chain of decimal operations each rounded
     on its own. A line that is one decimal operation on the values it writes is already
     rounded once.
  2. **Totals.** Every total that the explain shows line by line SHALL be the exact sum of the
     values shown on its lines, each with its sign, rounded once (`num::total`): line 1, line
     2, line 3, the total of the working capital lines, the other adjustments, A, B, C, the
     reconciliation with the net financial position and the total of the non-cash
     transactions. No partial sum is rounded. A reader who adds the lines shown exactly and
     rounds once obtains the same digits.
  3. **Residual lines.** `other_changes_in_working_capital` and `other_equity_movements` SHALL
     be the exact amount of their aggregate less the exact sum of the amounts taken out of it,
     rounded once where shown.
  4. **Checks and identities.** `change_in_cash_equals_flows`,
     `net_financial_position_reconciles`, `working_capital_lines_sum`, the two relations of R10
     and the identity of R18 SHALL compare exact values, never the rounded values shown: every
     sum keeps, beside the amount it shows, the exact value of the sum of its exact terms
     (decision of the maintainer of 2026-12-26 for issue #561; SPEC-0005 R64 in pull request
     #570, pending merge). A consistent input never fails a check, whatever the number of
     digits its amounts need together.
  5. **Conventions.** `explain.conventions` SHALL name the totals that follow the rule and the
     one rounding (`num::totals_convention`, `wide::ROUNDING_CONVENTION`).
  6. Amounts that fit together in the 28 to 29 significant digits of a decimal are never
     rounded: every line and total is then exact. The rule decides the last digit only beyond
     that.
- **R24** — Beyond the decimal range. WHEN the exact value of a line or of a total exceeds the
  largest decimal (about 7.9 × 10^28), THE ENGINE SHALL return it as null and list it in
  `diagnostics.not_computed` with `reason_code` `out_of_range`, empty `missing_any_of` and
  `permitted`, and `inputs_to_change_pointers` naming the statement of each year of the pair
  that holds the amounts (SPEC-0005 R38 item 4; SPEC-0015 R14); every total that contains it
  SHALL be null with the same code; a check with a null side SHALL be `not_checked`; every
  other output SHALL be returned. It SHALL never be `FM-E008` and never `FM-E012`: an input
  that `statements.reorganise` accepts is never refused by this method for its size. The free
  cash flows of R19 follow the same rule.
- **R25** — Zero, absent and "not defined".
  1. **Absent is not zero.** An amount not given is never read as zero, except the documented
     defaults of the computability table (R21). A year without an income statement or without
     a balance sheet gives null for every line that reads it (SPEC-0005 R52).
  2. **A zero is a value.** A change of zero, a movement given as zero and a line whose terms
     sum to zero SHALL be returned as 0, with their steps, and SHALL enter the totals and the
     checks. A zero given is a datum (SPEC-0005 R51 item 2).
  3. **No output is "not defined".** That state belongs to an amount positive by nature that
     is given zero or negative, or to a zero denominator (SPEC-0007 R15, decision (c) of
     2026-12-25). No line of this statement is a quotient, and none requires a sign: a net
     outflow, a net disinvestment and a negative cash amount as reorganised are used with
     their sign. The reason codes `not_defined` and `not_representable` (SPEC-0012 R21) SHALL
     NOT be used by this method, which rounds nothing on request.
  4. **Leases not restated.** WHEN no `lease` adjustment is given, `lease_principal_repaid`
     and the right-of-use assets acquired are zero by construction, a fact and not a default:
     they SHALL be returned as 0 with a convention and SHALL NOT be listed in
     `meta.defaults_applied` (Open question 20).
- **R26** — Exchange rate effect (answer 13). THE ENGINE SHALL NOT separate the effect of
  exchange rates on cash (OIC 10, December 2016, paragraphs 45 to 47, and the line "Effetto
  cambi sulle disponibilità liquide" of Schema 1), and SHALL state the limitation in
  `explain.conventions` for every pair. WHEN C17-bis of the later year is not zero, whether
  given or derived from the exchange gains less the exchange losses (SPEC-0005 R35, R53), THE
  ENGINE SHALL issue the warning `exchange_effect_not_separated` for the pair. A C17-bis given
  or derived as zero, and a C17-bis neither given nor derivable, SHALL issue no warning.

## Conventions and parameters

| Convention | Options | Default | Source |
| --- | --- | --- | --- |
| Years and pairs | sorted by date; one statement per pair of consecutive years; flows of the later year | fixed | SPEC-0005 R2, R23; SPEC-0014 R19, R20; ADR 0014 decision 3 |
| Amounts unit | one per call, never scaled | required as in the `statements.reorganise` contract in force | ADR 0014 G10.4; issue #263 (closed) |
| Method | indirect, from the profit or loss of the later year | fixed | OIC 10, December 2016, paragraph 29 and Appendix A Schema 1 (V); IAS 7 paragraphs 18(b) and 20 (V) |
| Cash | C.IV in full; no cash equivalents; `operating_cash` adjustment ignored | fixed | OIC 10, December 2016, paragraph 11 (V); unchanged in the consultation draft of May 2026, which introduces no cash equivalents (V) |
| Classification basis | OIC 10 nature of each aggregate; reorganisation treatments affect only the free cash flow lines | fixed | OIC 10 Schema 1; R5 |
| Interest and dividends | `operating`; `by_source` | `operating`, documented default, in `meta.defaults_applied` with the warning `classification_default` (Open question 2) | `operating`: OIC 10, December 2016, paragraphs 41 to 43 (V); IAS 7, 2023 edition, paragraphs 31 and 33 (V). `by_source`: OIC 10 consultation draft of May 2026, paragraphs 35, 37 and 39, Proposal 2 (V as a draft; no final text published); IAS 7 as amended by IFRS 18, paragraphs 33A, 34A and 64 (V) |
| Dividends paid | financing | fixed | OIC 10, December 2016, paragraph 42 and Schema 1 (V); IAS 7, 2023 edition, paragraph 34 (financing is one of its two options) and paragraph 33A as amended by IFRS 18 (V) |
| Income taxes | operating | fixed | OIC 10, December 2016, paragraph 44 and Schema 1 (V); IAS 7 paragraphs 35 and 36 (V) |
| Cash amounts of interest, dividends, taxes when not given | not computed; no accrual default (ADR 0014 G3 test 1 not met) | fixed (Open question 3) | R11 |
| Results of disposals when not given | none: investing net of disposals at carrying amount, results left in operating, with the warning `disposal_results_in_operating` | documented default, in `meta.defaults_applied` (Open question 4) | common credit-analysis practice with two balance sheets (maintainer decision of 2026-11-09); no published source. It departs from OIC 10, December 2016, paragraphs 35 and 36 (disposals in investing at the price realised, the gain or loss taken out of operating), which needs the `disposals` movement (V) |
| Revaluations credited to equity when not given | none, with the warning `revaluation_reserve_increase` when A.III is given in both years and increased | documented default, in `meta.defaults_applied` (Open question 5) | Banca d'Italia note on DL 104/2020 revaluations (V, practice audit) for the distortion |
| Gross movements (loans, provisions, equity) when not given | net change line under its own name | fixed (no default: a computed net line) | R11 |
| Non-cash transactions | excluded and listed | fixed | OIC 10, December 2016, paragraph 53 (V); IAS 7 paragraphs 43 and 44 (V) |
| Leases restated by adjustment | right-of-use additions non-cash in the statement; lease principal in financing; in the free cash flow lines, additions are capital expenditure and the change in the lease liability is net borrowing | fixed (Open question 7; consistent with SPEC-0005 P3) | IAS 7 paragraph 44 (a): the acquisition of an asset by means of a lease is a non-cash transaction (V); Koller et al. (leases as debt, to verify) |
| Exchange rate effect on cash | not separated; included in the flows; warning `exchange_effect_not_separated` when C17-bis, given or derived, is not zero (R26) | fixed, stated as a limitation | OIC 10, December 2016, paragraphs 45 to 47 and the line "Effetto cambi sulle disponibilità liquide" of Schema 1 (V); IAS 7 paragraph 28 (V) |
| FCFF basis | `ebit` = `operating_profit`; capital expenditure implied from the balance sheets; taxes only through `dcf.free_cash_flows` | fixed | SPEC-0001 R2; SPEC-0005 R20; practice audit E.2 |
| FCFE financing lines | interest expense = `interest_and_other_financial_charges`; net borrowing = change in gross debt | fixed | SPEC-0001 R3 |
| Arithmetic | every line one exact expression rounded once; every total the exact sum of the lines shown, rounded once, a tie to the even last digit; checks on exact values | fixed | ADR 0019 decision 8; SPEC-0001 R56; decision of 2026-12-26 for issue #561; R23 |
| A value beyond the decimal range | not computed, `out_of_range`; never an error | fixed | SPEC-0005 R37 item 2, R38 item 4; SPEC-0015 R14; R24 |
| Zero and absent | a zero is a value; an amount not given is never zero outside the documented defaults; no output is "not defined" | fixed | SPEC-0005 R51, R52; SPEC-0007 R15; R25 |

## Computability, defaults and checks
Pointers: input `/years/<i>/...` as in the `statements.reorganise` contract in force;
`/movements/<k>/...`; output `/value/pairs/<p>/...`. "Both years" means the earlier and the later
year of the pair; "later" means the later year only. The documented defaults below are the ones
the maintainer accepted on 2026-11-09 (ADR 0014 G3 test 1; Open questions 2, 4 and 5); every
other missing input gives "not computed". "Not computed" means null with an entry of
`diagnostics.not_computed`: `missing_input` or `choice_required` with the pointers of the
entry of the amount read (R21), or `out_of_range` (R24); never `not_defined` or
`not_representable` (R25).

| Output | Inputs it needs | When an input is missing | Checks it takes part in |
| --- | --- | --- | --- |
| `cash_at_start`, `cash_at_end` | C.IV of each year (or reclassified `net_financial_position.cash`) | not computed | `change_in_cash_equals_flows` |
| `change_in_cash` | cash of both years | not computed | `change_in_cash_equals_flows` |
| `profit_or_loss` | item 21 (or reclassified `net_income`), later | not computed; below the floor when no pair has it (R4) | none |
| `income_taxes` (added back) | item 20, later | not computed; line 1 and A not computed | none |
| `net_interest` (added back) | C16, C17 and lease interest, later (C17-bis stays in profit, Appendix A.1; answer 13) | not computed; line 1 and A not computed | none |
| `dividends_received` (added back) | C15, later | not computed; line 1 and A not computed | none |
| `gains_losses_on_disposals` | `disposals` | documented default: none (no disposals), in `meta.defaults_applied`, warning `disposal_results_in_operating` on A and B; the change in cash is exact (Open question 4) | `disposals_within_investment` (R10) |
| `profit_before_tax` | item 21 and item 20, or the reorganised `profit_before_tax`, later | not computed | none |
| line 1 | the four rows above | not computed | none |
| `depreciation_and_amortisation` | reorganised `depreciation_and_amortisation`, later | not computed; line 2, A and B not computed | none |
| `write_downs_and_revaluations` | B10 c (when not in D&A), D18, D19, later | not computed; line 2 and A not computed | none |
| `change_in_provisions` (net) | operating provisions and debt-like provisions, both years | not computed; line 2 and A not computed | none |
| `accruals_to_provisions`, `use_of_provisions` | `use_of_provisions` and the net change | not computed (net line used) | none |
| line 2 | line 1 and the three rows above | not computed | none |
| `change_in_inventories` | C.I, both years | not computed; amount stays in no line, line 3 not computed | `working_capital_lines_sum` |
| `change_in_trade_receivables`, `change_in_trade_payables` | trade parts of C.II and D, both years | not computed; the amount stays in `other_changes_in_working_capital`, reported | `working_capital_lines_sum` |
| `change_in_prepayments_and_accrued_income`, `change_in_accruals_and_deferred_income` | assets D and liabilities E (or their "of which" parts, default none, SPEC-0005 D2), both years | not computed | `working_capital_lines_sum` |
| `other_changes_in_working_capital` | reorganised operating working capital of both years, cash removed (R6) | not computed; line 3 and A not computed | `working_capital_lines_sum` |
| line 3 | line 2 and the change in operating working capital | not computed | none |
| `interest_paid`, `interest_received`, `dividends_received_in_cash`, `income_taxes_paid` | the movement | not computed, no accrual default (Open question 3). Under `operating` the totals of A, B and C stay computed (the difference stays in the change in working capital); under `by_source` A and C are not computed, and B is not computed either because it contains interest and dividends received (R11, Open question 18) | none |
| `operating_activities` (A) | line 3 and the other adjustments; under `by_source`, the cash amounts of interest and dividends | not computed | `change_in_cash_equals_flows`, `net_financial_position_reconciles` |
| `net_investment_in_fixed_assets` | operating fixed assets of both years and of the non-operating fixed assets moved by adjustment; D&A and B10 c, later; `revaluations` | not computed; revaluations: documented default none, in `meta.defaults_applied`, warning `revaluation_reserve_increase` when A.III is given in both years and increased (Open question 5) | `disposals_within_investment` |
| `investments_in_fixed_assets`, `disinvestments_of_fixed_assets` | the row above and `disposals` | not computed (net line used) | `disposals_within_investment` |
| `change_in_financial_fixed_assets` | B.III, both years | not computed; B not computed | none |
| `change_in_current_financial_assets` | C.III, both years | not computed; B not computed | none |
| `investing_activities` (B) | the rows above; under `by_source` interest and dividends received | not computed | `change_in_cash_equals_flows`, `net_financial_position_reconciles` |
| `change_in_financial_debt` or `loans_raised`, `loans_repaid` | financial debt part of D, both years; the movements | not computed (D not split, SPEC-0005 Decision 4); C not computed | `loans_within_change` (R10) |
| `lease_principal_repaid` | `lease` adjustment amounts, both years | zero by construction when no `lease` adjustment is given (nothing restated, nothing to repay in the statement): a fact stated in a convention, not a default, not in `meta.defaults_applied` (R25 item 4; Open question 20) | none |
| `change_in_shareholder_loans` | shareholder loans part of D, both years | not computed; C not computed | none |
| `capital_contributions`, `capital_repaid`, `dividends_paid` | the movements; dividends declared, both years | not computed (net line used) | none |
| `other_equity_movements` | equity of both years, profit or loss of the later year, the equity lines given, non-cash equity movements | not computed; C not computed | none |
| `financing_activities` (C) | the rows above; under `by_source` interest paid | not computed | `change_in_cash_equals_flows`, `net_financial_position_reconciles` |
| `non_cash_transactions` | `lease` adjustment, `revaluations`, B10 c, D18, D19, `shareholder_loans_converted_to_equity` | each item not computed when its input is missing; an empty list means none was given and is stated | none |
| `net_financial_position_reconciliation` | A, B, C, the NFP composition of both years | not computed | `net_financial_position_reconciles` (against SPEC-0005 R37) |
| `free_cash_flow_lines` | `operating_profit`, D&A, B10 c, revaluations, both years of operating fixed assets, the changes of SPEC-0005 R37 in operating working capital and operating provisions | each line not computed when its inputs are; the object is returned only when every required field of `FreeCashFlowLines` is computed | `fcff_identity` (property) |
| `free_cash_flow_lines`, `free_cash_flow_to_firm`, `free_cash_flow_to_equity` with a line that must be zero or more negative as reorganised | `depreciation_and_amortisation` zero or more; `interest_expense` zero or more | not computed, `not_applicable`, with a reason naming the amount and its sign; never relabelled, never an error (R19; Open question 23) | none |
| `free_cash_flow_to_firm` | `free_cash_flow_lines`, `free_cash_flow_taxes` | not computed with `/free_cash_flow_taxes`; no default (reported taxes are not taxes on EBIT) | none |
| `free_cash_flow_to_equity` | as above, `interest_and_other_financial_charges`, gross debt of both years | not computed | none |
| Convention `classification.interest_and_dividends` | none | documented default `operating`, in `meta.defaults_applied`, warning `classification_default` (it determines A, B and C) (Open questions 2 and 21) | none |
| Any line or total | amounts whose exact result fits the decimal range | beyond the range: not computed, `out_of_range`, with `inputs_to_change_pointers`; every total that contains it not computed; never `FM-E008` or `FM-E012` (R24; Open question 19) | every check that reads it: `not_checked` |
| Warning `exchange_effect_not_separated` | C17-bis of the later year, given or derived from both exchange parts (SPEC-0005 R35, R53) | neither given nor derivable: no warning; the limitation is stated in the conventions in every case (R26) | none |

Rules: never zero for a missing input unless the row says it is a documented default; an item
the user gave in another position counts as given (SPEC-0005 R6); an error raised on a missing
input names only pointers the user can act on, and the fix it states resolves the error.

## Acceptance criteria
Every golden case compares exactly (tolerance 0). Expected values come from the reference script
`scripts/reference_cash_flows.py` (exact decimals, 50 significant digits), written by
`test-engineer` from this spec and Appendices A and B without reading the Rust code, unless
stated otherwise.

- **AC1** (R1, R12 to R17) — Golden `synthetic-ordinary.yaml`: a synthetic two-year company in
  the ordinary statutory layout, with every movement of R9 given, built on the structure of OIC
  10 Schema 1 and IAS 7 Illustrative Example A with every number changed and the balance sheet
  re-balanced, so that it is not a copy (maintainer decision of 2026-11-08 for #36); the file
  names both sources and states the changes. Every line of Appendix A matches the reference; A +
  B + C equals the change in C.IV.
- **AC2** (R7) — Golden `synthetic-by-source.yaml`: the AC1 company with `by_source`; A, B and C
  differ from AC1 exactly by interest paid, interest received and dividends received; the change
  in cash is identical. Property: for any valid input, `change_in_cash` does not depend on the
  classification.
- **AC3** (R1) — Contract test: for every golden input of this method, each reorganised amount in
  `explain` equals the output of `statements.reorganise` on the same `years`, `treatments` and
  `adjustments`.
- **AC4** (R11, R21) — Golden `totals-only-abridged.yaml`: the AC1 company in the abridged layout
  with no `movements`, under `operating`: the change in cash and C equal AC1; A and B equal AC1
  except for the results of the disposals of AC1, which the default "no disposals" leaves in A
  instead of B (Open question 4), and the revaluations of AC1, if any, which the default "none"
  leaves in B (Open question 5); the file states both differences. The cash amounts of interest,
  dividends and taxes and the gross lines are listed in `not_computed` with their movement
  pointers (Open question 3); the defaults of disposals, revaluations and classification are in
  `meta.defaults_applied`, with their warnings.
- **AC5** (R21) — Rewritten by Amendment A (section A.10).
- **AC6** (R3) — Golden `three-years.yaml`: two statements; property: the sum of the changes in
  cash equals the cash of the last year minus the cash of the first.
- **AC7** (R8, R15, R18) — Golden `lease-restatement.yaml`: right-of-use additions are in
  `non_cash_transactions`, lease principal repaid in C; in `free_cash_flow_lines` the additions
  are in `capital_expenditure`, and the change in the lease liability is in `net_borrowing`
  (Open question 7).
- **AC8** (R8, R9, R14) — Golden `revaluation.yaml`: a revaluation credited to A.III given as a
  movement is excluded from B and from the equity movements; the same input without the movement
  applies the default none, listed in `meta.defaults_applied`, and shows the warning
  `revaluation_reserve_increase`, A.III being given in both years and increased (Open question 5).
- **AC9** (R16, R17) — Properties on random valid inputs: `change_in_cash` = A + B + C; the
  reconciliation of R17 equals − `change_in_net_financial_position` of SPEC-0005 R37; both checks
  are `reconciled` when every side is computed and `not_checked` when a side is null.
- **AC10** (R18) — Property: FCFF computed by `dcf.free_cash_flows` from `free_cash_flow_lines`
  with a notional rate equals operating profit × (1 − rate) − (change in invested capital −
  non-cash changes in invested capital) for non-negative operating profit, exactly.
- **AC11** (R19; ADR 0014 G9) — Golden chain `chain-dcf-free-cash-flows.yaml`: the
  `free_cash_flow_lines` of AC1 passed unchanged to `dcf.free_cash_flows` give the
  `free_cash_flow_to_firm` and `free_cash_flow_to_equity` of this method; without
  `free_cash_flow_taxes` both are `null` with `/free_cash_flow_taxes` in `missing_any_of`.
- **AC12** (R4) — Error cases: one year; two years without the cash of either year; no profit
  of the later year: `FM-E027` with `missing_any_of` and the fix. Years without dates and an
  ambiguous unit are refused with the codes of the `statements.reorganise` contract in force.
- **AC13** (R9, R10) — Error cases: a movement `date` that is not the later date of a pair
  (`FM-E001`, `expected` lists the valid dates); a movement given twice for a date; a negative
  movement amount; disposals with a carrying amount larger than the gross investment allows
  (`FM-E026`, both pointers).
- **AC14** (R21; template AC4) — For every row of the computability table, one case with the
  input missing and, for every documented default admitted by the maintainer, one case that shows
  it in `meta.defaults_applied` and, where the table says so, its warning.
- **AC15** (R20, R22) — Unit tests: every line has an explain step with both amounts; every
  convention of the table appears when it applies; two runs give identical output; no boolean in
  the schema; every error carries the G5 fields. A test recomputes every step of the AC1 result
  from the values the step writes and obtains its value.
- **AC16** (R23) — Unit tests (`crates/fairmark-core/tests/cash_flows_exact.rs`), expected
  values from Python `fractions`: a pair whose amounts need together more digits than a decimal
  holds (for example financial debt of 10^28 in the later year, and cash and current financial
  assets with one decimal place). Every total equals the exact sum of the lines shown, rounded
  once; both checks are `reconciled`, although the rounded values shown differ by one unit of
  the last digit; the conventions name the totals rule and the one rounding. A test that
  compares the rounded values instead of the exact ones fails on this case.
- **AC17** (R24, R19) — Unit test, for example: equity of −7 × 10^28 in the earlier year and
  of 7 × 10^28 in
  the later year. `other_equity_movements`, C and every total that contains them are null and
  listed with `out_of_range` and `inputs_to_change_pointers`; `change_in_cash_equals_flows` is
  `not_checked`; the change in cash, A and B are returned; no error is raised. A second case:
  lines that fit, with a free cash flow to the firm beyond the range, give both free cash
  flows null with `out_of_range` and the statement complete.
- **AC18** (R25) — Unit tests: two identical balance sheets give every change line as 0, not
  null, and both checks `reconciled`; a movement given as 0 gives its gross line as 0; an input
  without a `lease` adjustment gives `lease_principal_repaid` 0 with its convention and no entry
  in `meta.defaults_applied`; a year without an income statement gives null, with
  `missing_input`, for every line that reads it. No result of any golden case of this method
  has an entry with `reason_code` `not_defined` or `not_representable`.
- **AC19** (R26) — Unit tests: C17-bis given and not zero, and C17-bis derived from exchange
  gains and exchange losses and not zero, each give the warning
  `exchange_effect_not_separated` once per pair; C17-bis given as zero, C17-bis derived as zero
  (gains equal to losses) and C17-bis neither given nor derivable give none; the limitation is
  in the conventions in all five cases.
- **AC20** (R19; Open question 23) — Unit tests: a pair whose reorganised depreciation and
  amortisation is negative gives `free_cash_flow_lines` and both free cash flows null with
  `not_applicable` and a reason naming the amount and its sign, the statement complete, no
  error and no entry in `other_adjustments`; a negative interest expense gives the same three
  outputs null, with the same code.
- **AC21** (R2; Open question 24) — Contract test: every golden input of
  `statements.reorganise` that gives `net_financial_position_views` or `esma_placements` and
  two or more years is accepted unchanged by this method; every line equals the one obtained
  without those two fields, and the convention of R2 is stated only when one is given.

## Interfaces
- Contract: follows ADR 0014 G1 to G10. Departures: none intended. The contract work that
  answer 10 named is on `main`: the envelope with `diagnostics` (#259), structured errors
  (#258), null equals absent (#266), dated years and the amounts unit (#263) and the changes
  between years of SPEC-0005 R23 and R37 (#36), all closed. The method is implemented after
  pull request #570 (issue #561) is merged, on `statements.reorganise` version 6, whose sums
  keep their exact values (Open question 25).
- Minimum input (floor, ADR 0014 G10): two years with closing dates one financial year apart, the
  amounts unit, the cash of both years and the profit or loss of the later year. Headline output:
  the statement of the pair (A, B, C and the change in cash). Alternative minimum sets listed in
  the floor error: `[/years/<i>/statutory/balance_sheet/cash,
  /years/<j>/statutory/balance_sheet/cash,
  /years/<j>/statutory/income_statement/profit_or_loss_for_the_year]` or the reclassified
  equivalents (`net_financial_position/cash`, `income_statement/net_income`). With only the
  minimum, the result carries the change in cash and the profit, and lists every other line in
  `not_computed`; it is never a result made only of `null` values.
- Maximal input example (G1): the AC1 input (ordinary layout, every movement, `by_source`,
  `free_cash_flow_taxes`).
- Method id: `statements.cash_flows` version 1, new, preview; entry `"0011"` in
  `specs/method-evidence.yaml`.
- Input: the `statements.reorganise` input (types reused) plus
  `classification: {interest_and_dividends}`, `movements: [{date, interest_paid?, …}]`,
  `free_cash_flow_taxes: {kind, notional_tax_rate?, negative_ebit?, operating_taxes?: [{date,
  value}], interest_tax_rate?}`. At most four levels below the root (G6).
- Input schema changes: additive (one new method, `schemas/statements.cash_flows/v1.json`,
  `v1.output.json` and `schemas/statements.cash_flows/history.json`, ADR 0020). No change to
  `statements.reorganise` and none to `dcf.free_cash_flows`: no input field, output field,
  version or golden case of either changes.
- Output fields: `pairs[]`, each `{from_date, to_date, operating_activities: {lines…, total},
  investing_activities: {lines…, total}, financing_activities: {lines…, total}, change_in_cash,
  cash_at_start, cash_at_end, non_cash_transactions[], net_financial_position_reconciliation,
  free_cash_flow_lines, free_cash_flow_to_firm, free_cash_flow_to_equity}`. Every line is a
  `label` + `value` object with its OIC 10 reference (G6).
- Warnings: four conditions, named in this spec `classification_default`,
  `disposal_results_in_operating`, `revaluation_reserve_increase` and
  `exchange_effect_not_separated` (R26). Each takes the next free stable code `FM-W` and three
  digits when the method is implemented (the last code on `main` is `FM-W021`), with its
  pointer and its row in `docs/en/reference/warnings.md`; the names stay the names of the
  conditions in this spec and in the tests. (`accrual_basis_cash_amounts` is dropped: Open
  question 3 admits no accrual default.)
- Reason codes of `diagnostics.not_computed` used: `missing_input`, `choice_required`,
  `not_applicable` (taken from the entries of the reorganised amounts, R21; and for the free
  cash flows of R19 when a line that must be zero or more is negative) and `out_of_range`
  (R24). Not used: `not_defined`, `not_representable` (R25).
- Check ids: `change_in_cash_equals_flows`, `net_financial_position_reconciles`,
  `working_capital_lines_sum`, `disposals_within_investment`, `loans_within_change`; status
  `reconciled` or `not_checked` (SPEC-0012), compared on exact values (R23 item 4), `pointer`
  `/value/pairs/<p>`.
- Errors: `FM-E001`, `FM-E012`, `FM-E026` and `FM-E027` (input below the minimum, ADR 0014
  G10; Open question 9) reused. No new code. Never `FM-E008` (R24).
- Building blocks reused: the typed functions of `statements.reorganise` and
  `dcf.free_cash_flows` (ADR 0009); `FreeCashFlowLines`; `ratios::NetFinancialPosition`;
  `Explain`; `num::total`, `num::totals_convention` and `num::operand` (the totals rule and
  the text of a step); `wide::Exact` and `wide::ROUNDING_CONVENTION` (the exact fraction);
  `statements/changes.rs` (changes between years, the rule of an amount not computed) and
  `statements/checks.rs` (relations and their statuses); the registry. No arithmetic, check
  or rule of an amount not computed is written a second time in this method. Python helper
  `cash_flows` in
  `python/fairmark/statements.py`; methodology page `docs/en/methods/statements-cash-flows.md`.

## Terminology and sources
| Term | Identifier | Italian equivalent | Source | Status |
| --- | --- | --- | --- | --- |
| Statement of cash flows | `statements.cash_flows` | rendiconto finanziario | IAS 7 title; OIC 10 title; art. 2425-ter of the Civil Code | verified |
| Cash flows from operating activities | `operating_activities` | flusso finanziario dell'attività operativa (A) | IAS 7 paragraph 6; OIC 10 Schema 1 | verified |
| Cash flows from investing activities | `investing_activities` | flusso finanziario dell'attività di investimento (B) | as above | verified |
| Cash flows from financing activities | `financing_activities` | flusso finanziario dell'attività di finanziamento (C) | as above | verified |
| Increase (decrease) in cash | `change_in_cash` | incremento (decremento) delle disponibilità liquide | OIC 10 Schema 1 | verified |
| Cash | `cash_at_start`, `cash_at_end` | disponibilità liquide | OIC 10 paragraph 11 | verified |
| Non-cash transactions | `non_cash_transactions` | operazioni non monetarie | OIC 10 paragraph 53; IAS 7 paragraph 43 | verified |
| Free cash flow to the firm, to equity | `free_cash_flow_to_firm`, `free_cash_flow_to_equity` | as in SPEC-0001 | SPEC-0001 [S1] | glossary |

## Sources
Verified on 2026-12-27 on the site of each issuer (primary sources only). "V" in the tables of
this spec means read there on that date. The pages were read through a fetch service that
returns an answer about the text, in some cases from a copy stored on an earlier date (stated
below); the quotations of line labels are those the service returned and are checked again
against the file when the golden cases are written (tasks T1 and T2).

- **[S1] OIC 10 *Rendiconto finanziario*, December 2016 (the text in force).**
  https://www.fondazioneoic.eu/wp-content/uploads/2024/11/2016-12-OIC-10-Rendiconto-finanziario.pdf
  Read: paragraphs 4 to 6 and 14 (scope: the ordinary form; abridged filers and
  micro-entities exempt); 11 (cash: bank and postal deposits, cheques, cash in hand, also in
  foreign currency); 15 (content, art. 2425-ter); 29 (the indirect method starts from the
  profit or loss for the year, or from the profit or loss before taxes); 33 to 36 (investing
  activities; a disposal is presented at the price realised and the gain or loss is taken out
  of the operating flow); 38 (financing activities); 41 to 43 (interest paid and received in
  operating activities, except where they relate directly to investments or financing;
  dividends received in operating activities and dividends paid in financing activities;
  presented separately, classification constant over time); 44 (income taxes in operating
  activities); 45 to 47 (foreign currency; the exchange effect on cash shown apart from the
  three sections); 50 to 52 (business units); 53 (non-cash transactions); Appendix A, Schema 1
  (the labels of Appendix A of this spec). The document also holds a numeric "Esempio di
  redazione di rendiconto finanziario" (balance sheet, income statement and resulting
  statement), outside Appendix A and stated not to be part of the standard: answer 11 is
  completed on this point. The address cited by earlier revisions of this spec
  (`.../uploads/2026/01/...`) could not be opened from the session of 2026-12-27, whose
  network rules refused it; the address above is the one a search of the site returns.
- **[S2] OIC, *Emendamenti ai principi contabili*, October 2025.**
  https://www.fondazioneoic.eu/wp-content/uploads/2025/12/Emendamenti-ai-PCN.pdf
  Read (copy stored on 2026-12-26): it amends OIC 13, 16, 24, 25 and 31, for financial years
  beginning on or after 1 January 2026; OIC 10 is not amended. Supports: OIC 10 of December
  2016 is the text in force.
- **[S3] OIC 10 *Rendiconto finanziario*, consultation draft, published on 20 May 2026,
  comments by 31 July 2026 (not in force).**
  https://www.fondazioneoic.eu/wp-content/uploads/2026/05/OIC-10-Rendiconto-finanziario_bozza-in-consultazione.pdf
  (copy stored on 2026-12-23); project page
  https://www.fondazioneoic.eu/projects/oic-10-rendiconto-finanziario/?lang=en , which on
  2026-12-27 lists the draft and no final document. Read: Proposals 1 to 5 (one starting
  point, the profit or loss before taxes; interest and dividends by the nature of the
  transaction; factoring and reverse factoring; detail of the residual non-cash items; the
  reference schema); paragraphs 11 (cash unchanged, no cash equivalents), 30 and 31, 35
  (interest and dividends received in investing activities), 37, 39 and 40 (interest paid and
  dividends paid in financing activities), 41 (income taxes in operating activities), 42 to 44
  (foreign currency), 51 (factoring and reverse factoring), 55 (non-cash transactions), 58 (the
  effective date is a placeholder: no year is stated); Esempio Illustrativo 1 and 2, not part
  of the standard. This address, on the site of the standard setter, replaces the copy on
  dirittobancario.it cited by earlier revisions.
- **[S4] IAS 7 *Statement of Cash Flows*, 2023 edition of the issued standards (before IFRS
  18).** https://www.ifrs.org/content/dam/ifrs/publications/html-standards/english/2023/issued/ias7.html
  Read: paragraphs 6 (definitions), 18(b) and 20 (the indirect method adjusts profit or loss),
  28 (exchange effect shown separately), 31 to 34 (interest and dividends: operating, or
  interest paid in financing and interest and dividends received in investing; dividends paid
  in financing or in operating), 35 and 36 (income taxes), 43 and 44 (non-cash transactions),
  44A.
- **[S5] IAS 7 *Statement of Cash Flows*, 2025 edition of the issued standards (as amended by
  IFRS 18).** https://www.ifrs.org/content/dam/ifrs/publications/html-standards/english/2025/issued/ias7.html
  (copy stored on 2026-10-01). Read: paragraph 64 (IFRS 18, issued in April 2024, amended
  paragraphs 6, 10, 12, 14, 16 to 18, 20, 31, 32, 35, 46 and 47, added 33A and 34A to 34D and
  deleted 33 and 34; applied when IFRS 18 is applied); 18(b) and 20 (the indirect method
  starts from operating profit or loss); 33A (dividends paid in financing activities); 34A
  (entities other than those of 34B: interest paid in financing, interest and dividends
  received in investing); 34B to 34D; 43 and 44; 44A to 44E. The page marks the amended
  paragraphs as effective from 1 January 2027; the effective date paragraph of IFRS 18 itself
  was not read: to verify.
- **[S6] Civil Code, articles 2423 first paragraph, 2425-ter, 2435-bis and 2435-ter**, read in
  the amending act on Normattiva: legislative decree 18 August 2015, n. 139, article 6,
  https://www.normattiva.it/atto/caricaDettaglioAtto?atto.articolo.numero=6&amp=&atto.articolo.sottoArticolo=1&amp=&atto.articolo.tipoArticolo=0&amp=&atto.codiceRedazionale=15G00153&amp=&atto.dataPubblicazioneGazzetta=2015-09-04
  Read: the cash flow statement is part of the financial statements (art. 2423); its content
  (art. 2425-ter: amount and composition of cash at the start and at the end of the year, and
  the flows of operating, investing and financing activities, with the transactions with
  shareholders); companies that file in the abridged form are exempt (art. 2435-bis);
  micro-entities are exempt (art. 2435-ter, number 1). The articles of the Civil Code as in
  force today (royal decree 16 March 1942, n. 262, on Normattiva) were not opened directly: to
  verify that no later act changed them.

Not verified in this revision, each stays "to verify" and reaches no public page:
- IAS 7, Illustrative Example A: the pages of [S4] and [S5] refer to it and do not hold its
  text.
- Koller, Goedhart, Wessels, *Valuation*, 7th edition: FCFF = NOPAT − increase in invested
  capital; leases as debt (SPEC-0001 [S12] covers chapter 16 only). A book, not a public page.
- The Banca d'Italia note on the revaluations of decree-law 104/2020 (verified by the practice
  audit of 2026-11-09, not read again).

## Open questions
Questions 1 to 16 were answered by the maintainer on 2026-11-09 (PR #278); the answers are
binding for the text, and the notes dated 2026-12-27 under them record what `main` and the
sources show today without changing any answer. Questions 17 to 25 were raised on 2026-12-27
and answered by the maintainer the same day; those answers are binding too. No question is
open. The spec stays Draft until the maintainer approves the full text.

- [x] **1. Method form.** New method `statements.cash_flows` on the same input as
      `statements.reorganise` (Option B).
- [x] **2. Default classification of interest and dividends.** Documented default `operating`
      (OIC 10, 2016), reported in `meta.defaults_applied` with the warning
      `classification_default`; enum values `operating` and `by_source` name the content.
- [x] **3. Cash amounts of interest, dividends and taxes when not given.** No accrual default
      (ADR 0014 test 1 not met). The lines "interest paid", "dividends paid" and "taxes paid" are
      not computed until the analyst gives the cash amounts. Section totals that do not depend on
      them are computed: under `operating` the totals of A, B and C and the change in cash; under
      `by_source` the change in cash, while A and C are not computed without the cash amounts of
      interest and dividends.
- [x] **4. Results of disposals when not given.** Documented default: no disposals, reported in
      `meta.defaults_applied`, with the warning `disposal_results_in_operating` on A and B (the
      change in cash is exact). The maintainer accepts it as common credit-analysis practice
      when only two balance sheets are available.
- [x] **5. Revaluations credited to equity when not given.** None, listed, with the warning
      `revaluation_reserve_increase` when A.III is given in both years and increased.
- [x] **6. Free cash flows inside the method.** FCFF and FCFE through `dcf.free_cash_flows` only
      when `free_cash_flow_taxes` is given; no tax rate is ever assumed.
- [x] **7. Leases in the free cash flow lines.** Right-of-use additions are capital expenditure
      and the lease liability change is net borrowing, consistent with SPEC-0005 P3.
- [x] **8. Derivatives.** Version 1 excludes the change in derivative liabilities and in A.VII as a
      non-cash pair when both are given; otherwise as proposed, with a convention.
- [x] **9. Floor error code.** One shared code for input below the minimum, as for the ratios
      (FM-E027 on main since #276), if its meaning is the same; otherwise the next free code.
- [x] **10. Order of work.** After #36, #263, #258, #259 and #266, on the v2 statements input
      from the first version.
- [x] **11. Golden sources.** The synthetic company with changed numbers is the independent
      source (maintainer decision of 2026-11-08); whether OIC 10 Appendix A has a numeric
      example stays to verify. Note of 2026-12-27: verified. OIC 10 of December 2016 holds a
      numeric "Esempio di redazione di rendiconto finanziario", outside Appendix A and not part
      of the standard, and the consultation draft of May 2026 holds Esempio Illustrativo 1 and
      2 ([S1], [S3]). The decision stands: the golden company is synthetic, on the structure of
      Schema 1, with its own numbers.
- [x] **12. R23 additions.** They belong to SPEC-0005 and issue #36 (recorded on #36); this spec
      consumes them. Confirmed on 2026-12-21 (decision relayed by the orchestrator for #253):
      the changes of SPEC-0005 R23 include the practice-audit additions of section E.2
      (`change_in_operating_fixed_assets`, `change_in_operating_provisions`,
      `change_in_invested_capital`, the changes of non-operating assets, debt-like items and
      quasi-equity, the funding check and `implied_net_investment`). The text of SPEC-0005 R23
      on main does not list them yet; the amendment of SPEC-0005 for #36 adds them before this
      method is implemented. Note of 2026-12-27: amendment I of SPEC-0005, approved the same
      day (2026-12-21) and merged with #36, returns every addition except
      `implied_net_investment` (decision I1). See Open question 17.
- [x] **13. Exchange rate effect.** Not separated in version 1; limitation with the warning
      `exchange_effect_not_separated` when C17-bis is not zero. Note of 2026-12-27: a C17-bis
      derived from its parts (SPEC-0005 R53, decided on 2026-12-23) is a C17-bis; R26 says so.
- [x] **14. Reverse factoring.** Financing only when the analyst gives it within
      `financial_debt`.
- [x] **15. Roadmap.** Task #253 references spec 0011 (this pull request).
- [x] **16. Starting point.** Both profit for the year and profit before tax are returned as
      lines; no `starting_point` choice. Note of 2026-12-27: OIC 10 of December 2016,
      paragraph 29, allows both starting points; Proposal 1 of the draft keeps only the profit
      before taxes ([S1], [S3]). The answer covers both.

Questions of 2026-12-27, answered by the maintainer the same day, each as recommended. The
answer is binding; the options are kept as the record of what was considered.

- [x] **17. `implied_net_investment`.** Answer 12 expected it among the changes of
      SPEC-0005; decision I1 of SPEC-0005, approved on 2026-12-21, does not return it and
      leaves the investment to this spec.
      Options: (a) record I1 as prevailing: this method derives the net investment in fixed
      assets (R14) and the capital expenditure of the free cash flow lines (R18) with its own
      conventions, and SPEC-0005 is not changed; (b) amend SPEC-0005 to return
      `implied_net_investment`, a new output field and a new version of a method that is
      available.
      Answer (maintainer, 2026-12-27): (a).
      An investment implied from two balance sheets is an estimate that depends on disposals,
      write-downs and revaluations; it belongs with the method that takes those movements and
      states those conventions, and a reorganisation should return only what the statements give.
- [x] **18. Section B under `by_source` without the cash amounts.** Answer 3 names A and C
      as not computed. Under `by_source` B contains interest and dividends received.
      Options: (a) B is not computed as well, and the change in cash is still returned;
      (b) B is computed without those two lines and says so.
      Answer (maintainer, 2026-12-27): (a).
      A total that lacks a line it is defined to contain is not that total; (b) would show an
      investing flow that changes when the analyst adds the amounts.
     
- [x] **19. Amounts beyond the decimal range.** R16 and R17 called every difference an
      internal invariant (`FM-E012`), and the engine refused sizes with `FM-E008`.
      Options: (a) the rule of SPEC-0005 R38 item 4: the line and the totals that contain it
      are null with `out_of_range`, the checks that read them are `not_checked`, the rest is
      returned, never `FM-E008` or `FM-E012` (R24); (b) refuse the call with `FM-E008`.
      Answer (maintainer, 2026-12-27): (a).
      An input that the reorganisation accepts should not be refused by the statement built on it,
      and a size beyond the range is not a defect of the engine. In practice it concerns only
      amounts above 10^28 currency units.
- [x] **20. `lease_principal_repaid` without a `lease` adjustment.**
      Options: (a) zero by construction, returned as 0 with a convention, not in
      `meta.defaults_applied` (R25 item 4); (b) null with `not_applicable`; (c) a documented
      default listed in `meta.defaults_applied`.
      Answer (maintainer, 2026-12-27): (a).
      When no lease is restated the statement follows the accounts of an OIC preparer: the
      payments are a cost within operating activities and no principal is repaid in financing. The
      amount is a fact, not an assumption about a missing datum, so it is neither a default nor an
      output not computed; financing activities stay computed.
- [x] **21. The default `operating` after the OIC 10 amendment.** Verified on 2026-12-27
      on the site of the OIC: the draft of 20 May 2026 was in consultation until 31 July 2026;
      the project page lists no final document; the effective date in the draft is a
      placeholder ([S3]). The text in force is OIC 10 of December 2016, paragraphs 41 and 42
      ([S1], [S2]). IAS 7 as amended by IFRS 18 requires the `by_source` content for most
      entities when IFRS 18 is applied ([S5]).
      Options: (a) keep the default `operating`, with its warning, until the final text is
      published and effective, then propose the change again with the text and the link;
      (b) make `by_source` the default now; (c) no default: the convention becomes required.
      Answer (maintainer, 2026-12-27): (a).
      The default follows the standard in force for the companies this method serves; a draft is
      not practice yet. Answer 2 is not changed. When the final OIC 10 is effective the default
      should follow it, as a numerical change with a new version.
- [x] **22. The definition of `change_in_cash`.** R16 defined it as A + B + C, while
      answer 3 returns it when A and C are not computed.
      Options: (a) `change_in_cash` = `cash_at_end` − `cash_at_start`, from the two balance
      sheets, and A + B + C is the other side of the check `change_in_cash_equals_flows`;
      (b) `change_in_cash` = A + B + C, null whenever a section is null.
      Answer (maintainer, 2026-12-27): (a).
      It is the only reading under which answer 3 holds, it gives the analyst the one figure that
      is always certain, and it makes the check a comparison of two independent amounts, as OIC 10
      Schema 1 presents it (the flows, then cash at the start and at the end).
- [x] **23. A line of `FreeCashFlowLines` that must be zero or more and is negative as
      reorganised.** `depreciation_and_amortisation` and `interest_expense` are refused by
      `dcf.free_cash_flows` when negative (SPEC-0001 R5); capital expenditure already has its
      rule (R18).
      Options: (a) `free_cash_flow_lines` and both free cash flows are not computed, with
      `not_applicable` and a reason that names the amount and its sign, and the statement is
      returned; (b) the negative amount is moved to `other_adjustments` with a label, as for a
      net disinvestment; (c) the call is refused.
      Answer (maintainer, 2026-12-27): (a).
      A negative depreciation or a negative interest expense is an anomaly of the accounts that
      the analyst should look at, not a flow to relabel; the engine does not reinterpret it (ADR
      0014 G10.3) and does not refuse a statement that is otherwise complete.
- [x] **24. The ESMA inputs of the reorganisation.** The `statements.reorganise` input
      has `net_financial_position_views` and `esma_placements`; no line of this statement reads
      the ESMA view.
      Options: (a) the whole input of the reorganisation is accepted, so that the same payload
      is valid for both methods, and a convention states that the ESMA view changes no line of
      this statement; (b) the two fields are not part of this input and are refused as unknown
      fields.
      Answer (maintainer, 2026-12-27): (a).
      The promise of this method to agents is one payload for both tools (ADR 0014 G9); the
      reconciliation uses the functional net financial position, the only one that feeds other
      methods (SPEC-0005 R29), and the convention makes that visible.
- [x] **25. Order of work with pull request #570.** The checks of R23 item 4 read the
      exact values of the sums of the reorganisation, which exist only once #570 (issue #561,
      `statements.reorganise` version 6) is merged.
      Options: (a) implement after #570, on version 6; (b) implement on version 5 and adapt
      when #570 is merged.
      Answer (maintainer, 2026-12-27): (a).
      It avoids writing the exact comparison twice and a second review of the same code; the
      golden cases are not affected, since their amounts are far below the size where the two
      versions differ.

## Amendment A (2026-12-30)
Decisions of the maintainer of 2026-12-30, relayed by the orchestrator for issue #253 after the
implementation stopped on questions A1 to A7 below (raised by `core-engineer` the same day). They
are binding and prevail over any earlier text of this spec that reads otherwise; the
requirements, the Appendices and the acceptance criteria named below are rewritten to match.
Every line of the statement is defined once, in section A.8; the reference script of task T1 and
the engine follow that section.

### A.1 Decisions
- **A1. Adjustments that R5 does not classify.** By the OIC 10 nature of the item moved:
  `financial_receivable` (a financial receivable within C.II) is in investing activities (B), on
  the line `change_in_financial_receivables`; `intercompany_financing` is in investing activities
  when the financing is granted by the company and in financing activities when it is received.
  The adjustment of SPEC-0005 R26 moves a part of the payables to group companies (D.9 to
  D.11-bis), so it is always financing received: financing activities (C), within
  `change_in_financial_debt`; financing granted to a group company is a receivable and is given
  as a `financial_receivable` (B). `accrued_interest`, `tax_instalments` and
  `non_current_trade_payables` stay in operating activities (A), in the working capital lines of
  the aggregate they come from. `non_operating_asset` from `receivables` or from
  `current_financial_assets` is in investing activities (B), on the line of A3.
- **A2. Financial fixed assets (B.III) treated as `operating`.** Counted once: the investing line
  `net_investment_in_fixed_assets` reads B.I and B.II only, and B.III, whatever its treatment, is
  on `change_in_financial_fixed_assets`. The free cash flow lines keep B.III within the operating
  fixed assets of the reorganisation, consistent with invested capital (R18).
- **A3. Non-operating assets that are not fixed assets.** One line of B,
  `change_in_other_non_operating_assets`: the parts of C.II and C.III moved by `non_operating_asset`
  adjustments. The parts of B.I and B.II moved by the same adjustments stay in
  `net_investment_in_fixed_assets` (Appendix A.2).
- **A4. Hedging derivatives.** The cash flows of hedging derivatives are presented in the same
  section as the cash flows of the hedged item (OIC 10, Rendiconto finanziario, as verified by the
  maintainer on the official text at fondazioneoic.eu on 2026-12-30; the paragraph number is
  recorded in section A.9). The section is the input `classification.hedging_derivatives`, a
  closed choice `operating`, `investing` or `financing`, with no default. It is needed only when
  derivatives are given: a hedging derivative asset within C.III
  (`hedging_derivative_assets_within_current_financial_assets`) or a derivative liability within
  provisions B (`provisions/of_which_derivative_liabilities`) given and not zero in a year of a
  pair. Then, without it, the line `hedging_derivatives` and the section totals A, B and C are not
  computed, with `reason_code` `choice_required` and the three permitted values; the change in
  cash is computed. The reserve for hedges of expected cash flows (A.VII,
  `cash_flow_hedge_reserve`) is not cash. Rules by what is given:
  1. derivatives given and A.VII given in both years: `hedging_derivatives` = − Δ hedging
     derivative assets + Δ derivative liabilities + Δ A.VII, in the declared section; Δ A.VII is
     excluded from `other_equity_movements` and listed in `non_cash_transactions`;
  2. derivatives given and A.VII not given in both years: `hedging_derivatives` = − Δ hedging
     derivative assets + Δ derivative liabilities, in the declared section; the equity movements
     are not changed;
  3. A.VII alone (no derivative given, or every derivative given as zero): nothing changes; A.VII
     stays within `other_equity_movements` and no section is needed.
  A derivative amount not given in a year is zero in it when its parent aggregate is given, as
  `statements.reorganise` reads it (the derivative part of provisions B is a part of B; the
  hedging part of C.III a part of C.III).
- **A5. Years in the reclassified form.** Only the lines that the totals of the reclassified form
  allow are computed; every other line is null and listed in `diagnostics.not_computed` with
  `reason_code` `not_applicable` and a reason that names the item the form does not give. No split
  of a reclassified total is ever guessed. A reclassified year gives: cash
  (`net_financial_position.position.cash`), the profit or loss (`net_income`), income taxes,
  profit before tax, depreciation and amortisation, operating profit, interest and other
  financial charges, the operating fixed assets, operating working capital and operating
  provisions, and the gross debt and other items of the net financial position. It does not give
  C15, C16, B10 a to c, D18 and D19, the statutory aggregates of the balance sheet, or the split of
  the gross debt and of the debt-like items: every line of A, B and C reads one of them, so with a
  reclassified year in the pair the sections are not computed, and the free cash flow lines lack
  the capital expenditure (the write-downs of fixed assets outside operating profit are not
  given). AC5 is rewritten accordingly (A.10).
- **A6. Interest, dividends and taxes not given in cash.** Confirmed: the residual line of working
  capital takes the counterpart of every accrual added back in line 1 and of every cash amount
  given, so that the section totals do not depend on the detail (R10). R11 is rewritten so that
  one reading remains (A.7).
- **A7. The starting profit.** Confirmed: `profit_or_loss` is the net income of the
  reorganisation (`income_statement.net_income`), which includes the restatement of a lease
  (SPEC-0005 R21); item 21 as given is not read. The lease interest added back in line 1 and the
  lease depreciation within depreciation and amortisation then have their counterpart in it.

### A.2 Inputs added or changed
- `classification.hedging_derivatives`: `operating`, `investing` or `financing`; optional, no
  default; needed as stated in A4. When it is given and no derivative is given, it changes
  nothing and a convention says so.
- `movements`: R9 unchanged. To name the documented defaults of disposals and revaluations by a
  pointer, an entry with only `date` is filled in, at the end of the list, for the later date of
  every pair that has none; `meta.defaults_applied` then names `/movements/<k>/disposals` and
  `/movements/<k>/revaluations`, value `"none"`.
- `free_cash_flow_taxes`: tagged by `kind`: `notional_rate` with `notional_tax_rate` (decimal
  fraction from 0 to below 1) and `negative_ebit` (`credit` or `zero`); or `amounts` with
  `operating_taxes`, a list of `{date, value}` keyed by the later date of a pair, and the optional
  `interest_tax_rate` (decimal fraction from 0 to below 1). In the `amounts` form, a pair without
  its entry has both free cash flows not computed (`missing_input`,
  `/free_cash_flow_taxes/operating_taxes`), and without `interest_tax_rate` the free cash flow to
  equity is not computed (`missing_input`, `/free_cash_flow_taxes/interest_tax_rate`). A date that
  is not the later date of a pair, a date given twice and a rate outside its domain are `FM-E001`.

### A.3 The amounts each line reads
For a statutory year, the balance sheet amounts are those that `statements.reorganise` reads and
lists in `assignments` (an item taken as zero there is zero here, SPEC-0005 R51), and the
amounts of the adjustments are those of `adjustments_applied`. Notation, for a year: B.I, B.II,
B.III, C.I, C.III, C.IV and assets D as assigned; C.II is the assignment "C.II" (receivables less
the subscribed capital unpaid within them); TR the trade receivables
(`receivables/trade`); TP the trade payables (`payables/trade`); D_rest the assignment
"liabilities D, remainder"; FD the financial debt; SL the shareholder loans (every part); E the
liabilities E (with the part within D of the abridged layout); PROV the assignment
"liabilities B" (provisions B less the derivative part); TFR the employee severance indemnity;
DL_der the derivative part of provisions B; HD_C3 the hedging derivative assets within C.III; EQ
liabilities A; UNPAID the subscribed capital unpaid (assets A and the part within C.II); A.VII
the reserve for hedges of expected cash flows; FR, NOA_C2, NOA_C3 and IC the amounts of the
`financial_receivable`, `non_operating_asset` (from receivables, from current financial
assets) and `intercompany_financing` adjustments of the year; LA, LL, LP and LE the asset, the
liability, the prepayment and the equity effect of the `lease` adjustments of the year (zero
without one); LD and LI the lease depreciation and interest of the later year. Income statement
items are those of the later year: T = item 20 as reorganised (`income_taxes`); C15, C16 and C17
as given; B10 a to c as given (`value_adjustments_of_fixed_assets`, or B10 a, b plus B10 c);
D = the total D, value adjustments of financial assets (`value_adjustments_of_financial_assets`,
or D18 − D19); DA the depreciation and amortisation of the reorganisation; P the net income of
the reorganisation (A7). Δ X = X of the later year − X of the earlier year.

Working capital of a year by OIC 10 nature: WC = C.I + (C.II − FR − NOA_C2) + (assets D − LP) −
(D_rest − IC) − E. The amounts moved by `accrued_interest`, `tax_instalments`,
`non_current_trade_payables` and `debt_like_provision` stay in the aggregate they come from (A1).

### A.4 Operating activities (A)
Line 1: `profit_or_loss` = P; `income_taxes` = T; `net_interest` = C17 + LI − C16;
`dividends_received` = − C15; `gains_losses_on_disposals` = − (proceeds − carrying amount) of
`disposals`, documented default none (0, A.2). `profit_before_tax` (the reorganised profit before
tax) is shown beside line 1 and is not one of its lines (R12).

Line 2 adds: `change_in_provisions` = Δ (PROV + TFR) + `use_of_provisions` when given (then it is
the accruals to provisions, and its label says so); `depreciation_and_amortisation` = DA;
`write_downs_and_revaluations` = B10 a to c + LD − DA − D (the write-downs of fixed assets outside
DA, the parts of B10 moved to the non-recurring result, and D19 − D18).

Line 3 adds the working capital lines: `change_in_inventories` = − Δ C.I;
`change_in_trade_receivables` = − Δ TR and `change_in_trade_payables` = + Δ TP, each when its part
is given in both years; `change_in_prepayments_and_accrued_income` = − Δ (assets D − LP);
`change_in_accruals_and_deferred_income` = + Δ E; `other_changes_in_working_capital` = − Δ WC −
(the values of the lines `income_taxes`, `net_interest` and `dividends_received` of line 1) − Σ
the values of the cash amount lines given − Σ the values of the other working capital lines
computed. The cash amounts are `interest_paid` (counted −), `interest_received`,
`dividends_received` (each counted +) and `income_taxes_paid` (counted −) as they enter the
statement, wherever they sit (A, B or C); under `by_source` the line needs `interest_paid`,
`interest_received` and `dividends_received`, under both classifications a cash amount not
given counts 0 (A6). A working capital line not computed stays within the residual line, as
reported.

Other adjustments, after line 3: `interest_paid` = − interest paid, `interest_received` =
interest received and `dividends_received_in_cash` = dividends received, under `operating` only;
`income_taxes_paid` = − income taxes paid; `use_of_provisions` = − use of provisions;
`hedging_derivatives` when its section is `operating`. A cash amount not given is null, listed with
the movement pointer, and does not stop the total A: its amount is within the line that holds
its counterpart (the residual line, or `change_in_provisions`).

### A.5 Investing activities (B)
`net_investment_in_fixed_assets` = − (Δ (B.I + B.II) + B10 a to c − revaluations given) +
(proceeds − carrying amount) of `disposals` (0 by default); of which, when `disposals` is given,
`investments_in_fixed_assets` = − (Δ (B.I + B.II) + B10 a to c − revaluations + carrying amount)
and `disinvestments_of_fixed_assets` = proceeds (`FM-E026` when the investments are above zero,
that is a gross investment below zero, R10). The right-of-use assets of a restated lease cancel
out of this line (their acquisition is non-cash, their depreciation is in DA), so it reads B.I and
B.II only. `change_in_financial_fixed_assets` = − Δ B.III + D (D18 and D19 all on this line, as a
convention); `change_in_current_financial_assets` = − Δ (C.III − NOA_C3 − HD_C3);
`change_in_financial_receivables` = − Δ FR; `change_in_other_non_operating_assets` = − Δ (NOA_C2 +
NOA_C3); under `by_source`, `interest_and_dividends_received` = interest received + dividends
received, null when either is not given, and then B is not computed (Open question 18);
`hedging_derivatives` when its section is `investing`.

### A.6 Financing activities (C)
`change_in_financial_debt` = Δ (FD + IC); of which, when `loans_raised` or `loans_repaid` is
given, `loans_raised` and `loans_repaid` (− repaid), the one not given implied as the difference
(`FM-E026` when it is below zero; with both given, raised − repaid must equal Δ (FD + IC), else
`FM-E026`). `lease_principal_repaid` = Δ LL − right-of-use assets acquired, where right-of-use
assets acquired = Δ LA + LD (zero by construction without a `lease` adjustment, R25 item 4).
`change_in_shareholder_loans` = Δ SL + shareholder loans converted to equity when given.
`capital_contributions` = + given, `capital_repaid` = − given, `dividends_paid` = − given: each
null when not given, without stopping C, its amount being within `other_equity_movements`.
`other_equity_movements` = Δ (EQ + LE − UNPAID) − P − revaluations given − conversions given −
Δ A.VII when A4 item 1 applies − the three equity lines given; the dividends declared and not
paid (SPEC-0005 R22) are within EQ, so the dividends declared in the year less the change in
those not paid are within this line or `dividends_paid`. Under `by_source`, `interest_paid` =
− interest paid, null when not given, and then C is not computed. `hedging_derivatives` when its
section is `financing`.

### A.7 R11 rewritten (A6)
**R11** — WHEN a movement is not given, THE ENGINE SHALL present the net line of section A.8
under its own name, return each gross line the movement would allow as null with a
`diagnostics.not_computed` entry (`missing_input`, the movement pointer in `missing_any_of`),
and SHALL NOT introduce a zero. The cash amounts of interest paid, interest received,
dividends received and income taxes paid are never estimated from the accruals (Open question
3): their amounts are within `other_changes_in_working_capital`, which holds the opposite of the
lines `income_taxes`, `net_interest` and `dividends_received` of line 1 and the opposite of the
cash amount lines given (A.4). Under `operating` the totals of A, B and C and
the change in cash are therefore computed whatever cash amounts are given. Under `by_source`
the change in cash is computed; A is not computed unless interest paid, interest received and
dividends received are all given (its residual line holds their counterparts), B unless interest
received and dividends received are given, and C unless interest paid is given (Open question
18). The results of disposals
default to none (no disposals), listed in `meta.defaults_applied`, with the warning
`disposal_results_in_operating` on A and B; the change in cash is exact (Open question 4).
Revaluations credited to equity default to none, listed in `meta.defaults_applied`, with the
warning `revaluation_reserve_increase` when A.III is given in both years and increased (Open
question 5).

### A.8 The lines, the totals and the reconciliation
Every line is one exact expression of the amounts of A.3 to A.6, rounded once; every total is the
exact sum of its lines shown (R23). The lines of each section are returned in a list, in the
order of A.4 to A.6, each with its id, label, OIC 10 line and value; the detail lines (of which)
are in a second list of the section and are not in its total. A line not computed stops its
section total, except the cash amounts of A.4 and the equity lines of A.6 that are null because
their movement is not given. The non-cash transactions (R8) are: right-of-use assets acquired
(when a `lease` adjustment is given in a year of the pair), revaluations of fixed assets
(when given), write-downs of fixed assets outside DA (B10 a to c + LD − DA, when B10 is given),
value adjustments of financial assets (− D, when given), shareholder loans converted to equity
(when given) and the change in A.VII (A4 item 1); the list is empty when none applies, and a
convention says so.

The reconciliation with the net financial position (R17) is the exact sum of: A, B, C, − Δ
operating cash (the `operating_cash` adjustments, which leave cash in C.IV here, R6), − Δ gross
debt of the net financial position and − Δ its other items (signed as in it), each a line; its
total equals − `change_in_net_financial_position` of SPEC-0005 R37, compared on exact values. The
gross debt and the other items are those of `net_financial_position.position` of each year.

### A.9 Sources
- OIC 10 on hedging derivatives (A4): verified by the maintainer on 2026-12-30 on the official text
  at fondazioneoic.eu (the maintainer cites OIC 10 of 5 August 2014, introduction). The session
  that wrote this amendment could not open the site (its network rules refused the host), so the
  paragraph number is not recorded here: it is to be added from the text before the methodology
  page cites the rule, and until then the page cites OIC 10 without a paragraph.
- Note, not a rule: on 20 May 2026 the OIC published a consultation draft that amends OIC 10
  ([S3]); among its proposals is one starting point of the indirect method (Proposal 1, read on
  2026-12-27 as the profit or loss before taxes). It is a draft, not in force; this method follows
  the text in force, OIC 10 of December 2016 ([S1], [S2]), and does not cite the draft as
  applicable.

### A.10 Acceptance criteria rewritten or added
- **AC5** (R21, A5) — Golden `reclassified-totals.yaml`: the AC1 company with the later year in
  the reclassified form gives the same change in cash, cash at the start and at the end and
  profit or loss as AC1; every line of A, B and C and the three section totals are not computed
  with `not_applicable`, and the free cash flow lines are null. A mix of a statutory and a
  reclassified year gives the lines the coarser year allows.
- **AC22** (A1 to A4) — Unit tests: each adjustment kind of A1 moves its change to the section
  and line stated; B.III treated as `operating` is counted once; derivatives given without
  `classification.hedging_derivatives` give `choice_required`, and each of the three rules of A4
  gives its line; A + B + C equals the change in cash in every case.

## Appendix A — Lines of the statement
"Reclassified": computable when the year is in the reclassified form. Signs: positive for an
inflow. Δ X = X of the later year − X of the earlier year.

### A.1 Operating activities (A)
| Line | OIC 10 line (Italian, Schema 1 of December 2016, [S1]) | Computed from | Reclassified |
| --- | --- | --- | --- |
| `profit_or_loss` | Utile (perdita) dell'esercizio | item 21, later | yes |
| `income_taxes` | Imposte sul reddito | + item 20 | yes |
| `net_interest` | Interessi passivi/(interessi attivi) | + C17 + lease interest − C16 (under both classifications; C17-bis stays in profit, Open question 13) | yes (`interest_and_other_financial_charges` and the C16 part of `investing_result` when given) |
| `dividends_received` | (Dividendi) | − C15 | yes when given |
| `gains_losses_on_disposals` | (Plusvalenze)/minusvalenze derivanti dalla cessione di attività | − gains + losses (`disposals`) | no |
| line 1 | 1. Utile (perdita) dell'esercizio prima d'imposte sul reddito, interessi, dividendi e plus/minusvalenze da cessione | sum | partly |
| `change_in_provisions` | Accantonamenti ai fondi (net of use when use not given) | + Δ provisions B and C (operating and debt-like) | yes (`operating_provisions`) |
| `depreciation_and_amortisation` | Ammortamenti delle immobilizzazioni | + D&A | yes |
| `write_downs_and_revaluations` | Svalutazioni per perdite durevoli di valore; rettifiche di valore di attività finanziarie | + B10 c (when `investing`) + D19 − D18 | no |
| line 2 | 2. Flusso finanziario prima delle variazioni del ccn | sum | partly |
| working capital lines | Variazioni del capitale circolante netto: Decremento/(incremento) delle rimanenze; Decremento/(incremento) dei crediti vs clienti; Incremento/(decremento) dei debiti verso fornitori; Decremento/(incremento) ratei e risconti attivi; Incremento/(decremento) ratei e risconti passivi; Altre variazioni del capitale circolante netto | − Δ C.I, − Δ trade receivables, + Δ trade payables, − Δ assets D, + Δ liabilities E, other | `other_changes_in_working_capital` only |
| line 3 | 3. Flusso finanziario dopo le variazioni del ccn | sum | yes |
| other adjustments | Interessi incassati/(pagati); (Imposte sul reddito pagate); Dividendi incassati; (Utilizzo dei fondi) | − interest paid + interest received (under `operating`), − taxes paid, + dividends received in cash (under `operating`), − use of provisions (when given) | only when the movements are given (Open question 3) |
| `operating_activities` | Flusso finanziario dell'attività operativa (A) | sum | yes |

### A.2 Investing activities (B)
| Line | OIC 10 line | Computed from | Reclassified |
| --- | --- | --- | --- |
| `net_investment_in_fixed_assets` | Immobilizzazioni materiali; Immobilizzazioni immateriali: (Investimenti), Disinvestimenti | −(Δ operating fixed assets + Δ non-operating fixed assets + D&A + B10 c − revaluations − right-of-use assets acquired) | yes |
| `change_in_financial_fixed_assets` | Immobilizzazioni finanziarie | − Δ B.III − D19 + D18 (D18 and D19 as a whole: the aggregates do not split them between B.III and C.III; the total B is exact, the split between the two lines is stated as a convention) | yes when `non_operating_assets` and NFP composition give it |
| `change_in_current_financial_assets` | Attività finanziarie non immobilizzate | − Δ C.III | yes (NFP composition) |
| `interest_and_dividends_received` | (only under `by_source`) | + interest received + dividends received | only when the movements are given (Open question 3) |
| `investing_activities` | Flusso finanziario dell'attività di investimento (B) | sum | yes |

### A.3 Financing activities (C)
| Line | OIC 10 line | Computed from | Reclassified |
| --- | --- | --- | --- |
| `change_in_financial_debt` | Mezzi di terzi: Incremento (decremento) debiti a breve verso banche; Accensione finanziamenti; (Rimborso finanziamenti) | + Δ financial debt (gross debt of the NFP excluding lease liabilities and shareholder loans) | yes (NFP composition) |
| `lease_principal_repaid` | (restated leases) | + Δ lease liability − right-of-use additions | yes when given |
| `change_in_shareholder_loans` | Mezzi di terzi (soci) | + Δ shareholder loans, whatever the treatment | yes (quasi-equity and NFP composition) |
| equity lines | Mezzi propri: Aumento di capitale a pagamento; (Rimborso di capitale); (Dividendi (e acconti su dividendi) pagati) | movements given; dividends paid + Δ dividends declared | no |
| `other_equity_movements` | (net, when not given) | Δ equity − profit − equity lines given − non-cash equity movements | yes |
| `interest_paid` | (only under `by_source`) | − interest paid | only when the movement is given (Open question 3) |
| `financing_activities` | Flusso finanziario dell'attività di finanziamento (C) | sum | yes |

## Appendix B — Free cash flow identity
With IC = operating fixed assets + operating working capital − operating provisions (SPEC-0005
B.1) and NC = non-cash changes in invested capital outside operating profit = revaluations given
− write-downs of fixed assets with the treatment `investing` (B10 c with the treatment
`operating` is in D&A and needs no term):

capex = Δ operating fixed assets + D&A + B10 c (investing) − revaluations,

FCFF = NOPAT + D&A − capex − ΔOWC + Δ operating provisions
     = NOPAT − (ΔIC − NC).

Right-of-use assets acquired are in capex and in ΔIC (Open question 7). The identity holds on
book values for any input where every term is computed; AC10 tests it.
