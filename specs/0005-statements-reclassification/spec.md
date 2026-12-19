# SPEC-0005 — Financial statements: reorganising statutory or reclassified totals into an operating and financing view

| | |
| --- | --- |
| Status | Implementing — approved 2026-11-08, revision 5 (best-effort input, optional dates, reclassified input form, IFRS 18 subtotals); maintainer decisions 1 to 18 recorded below. Amendment H of 2026-12-19 (H1 to H3, R25 to R34, AC15 to AC24; issues #245, #251, #267): Draft, awaiting the maintainer's approval |
| Milestone | M2 (release 0.1.0); epic #34; issues #35 and #36; amendment H: issues #245, #251 and #267 |
| Owner | @salvo8519 |
| Formula basis | The corporate-finance reorganisation of the financial statements into operating, investing and financing items (Koller, Goedhart, Wessels, *Valuation*, "Reorganizing the financial statements"; CFA Institute curriculum), with the subtotals of IFRS 18 (operating profit; profit before financing and income taxes) and of Italian credit analysis (MOL, reddito operativo, EBIT; OIC 12; art. 2427 n. 13; Banca d'Italia; EBA/GL/2020/06), applied to the aggregates of the statutory layouts (art. 2424, 2425, abridged art. 2435-bis) or to totals already reclassified; net financial position in the SPEC-0007 structure with ESMA32-382-1138 as reference; verified against an exact decimal reference script, published worked examples and practitioner cases (Decision 16). Amendment H: the ESMA table of net financial indebtedness (ESMA32-382-1138, guideline 39, lines A to M; Consob, Richiamo di attenzione n. 5/21) and the lines D and C17-bis of art. 2424 and 2425, checked against the same reference script extended before the code and the worked figures of AC15 to AC21; a filed ESMA table from a published prospectus or annual report, to be named by the maintainer, as the published example |
| Related | SPEC-0001 (free cash flow build-up, NOPAT taxes, bridge types), SPEC-0003 (tax rates; no IRAP logic), SPEC-0007 (`NetFinancialPosition`, every ratio and margin); ADR 0001, ADR 0009, ADR 0012 |

Approved by the maintainer on 2026-11-08.

## History
- Revision 1: statutory line items, two balance sheet criteria, two income statement layouts.
- Revision 2: statutory totals only; one operating and financing view; labelled adjustments.
- Revision 3: core and non-operating areas of the income statement; write-down rule;
  authoritative sources.
- Revision 4: consecutive financial years; choices stated once; exact changes between years.
- **Revision 5 (this one)**, from the maintainer's guidance of 2026-11-08 (simple, scalable,
  intuitive for agents and humans):
  - Best effort. Every input node is optional. An output is computed when its inputs are
    present; otherwise it is null and listed in `not_computed` with the missing inputs. Missing
    data is never an error and never a silent zero. Checks run only when both sides are given.
    A missing treatment is also missing data, not an error.
  - A second input form, `reclassified`, takes totals that are already reclassified; the output
    structure is the same.
  - Dates and labels of years are optional; order is oldest first; dates, when given, are
    checked.
  - Income statement subtotals renamed and aligned with IFRS 18 and Italian practice:
    `operating_profit` (reddito operativo, MON) and `profit_before_financing_and_taxes`
    (reddito operativo aziendale, EBIT in Italian practice). C15, C16, D18 and D19 form the
    investing area; C17 and C17-bis the financing area. Open question 18 is resolved; Open
    question 17 stays open, now with an IFRS 18 source.
  - Later on 2026-11-08 the maintainer decided Open question 17 (Decision 17): every write-down
    and revaluation is extra-characteristic by default; B10 d may be treated as operating.
  - Removed as redundant: the requirement that C items be given separately (now best effort);
    the C16 split adjustment (C16 is investing as a whole); the ordering of reconciliation
    before classification errors (a missing classification is no longer an error); the
    standalone statutory check method from the future extensions.
- **Approval.** Approved by the maintainer on 2026-11-08: revision 5 as written, with decisions
  1 to 18. Plan and tasks: `plan.md` and `tasks.md` in this folder.
- **Clarifications of 2026-11-08 (maintainer, after approval).** R2 clarified on 2026-11-08,
  end-of-month closings: two month-end dates one year apart are consecutive (28 February 2023
  followed by 29 February 2024), consistent with the end-of-month rule of SPEC-0010; acceptance
  case in AC6. R8 clarified on 2026-11-08: `default` destinations of Appendix A applied to a
  given aggregate are also listed in `meta.defaults_applied` (pointer, destination, reason),
  consistent with SPEC-0001 Decision 24; acceptance in AC13. `FM-E026` confirmed free on main.
- **Amendments of 2026-11-08 (maintainer decisions D1 to D6, after the code review and the
  numerical audit of the first pull request).** Approved by the maintainer on 2026-11-08:
  - **D1, subscribed capital unpaid.** When item A (`subscribed_capital_unpaid`) is not given,
    it is zero. The default is documented in the schema, listed for each year in
    `meta.defaults_applied` and stated in the conventions; the same amount is used everywhere it
    enters a number (equity, `current_non_current/total_assets`).
  - **D2, "of which" parts.** An "of which" part that is not given (item A and assets D within
    C.II, liabilities E within D, derivative liabilities within B) is none. Each is listed in
    `meta.defaults_applied`, not only in the conventions, also when its parent node is absent
    (provisions not given: derivative liabilities none, listed).
  - **D3, derivatives.** The derivative liabilities within B default to none as in D2. When
    treated as `financial_liability` they are non-current in the net financial position, stated
    as a convention. Derivative assets, which are not given separately, follow the same declared
    rule: those within B.III (B.III.4) follow the treatment of B.III and are non-current in the
    net financial position; those within C.III (C.III.5) are current financial assets of the net
    financial position; stated as a convention.
  - **D4, schema.** Approved additions to the input: `beyond_one_year` on the parts of a split of
    shareholder loans (for a `financial_debt` part only), and the grouped node of B10
    (`value_adjustments_of_fixed_assets`, B10 a to c as one amount, art. 2435-bis). The
    reclassified income statement fields `external_costs` and `other_charges_below_ebitda` are
    removed from the first pull request and deferred to the second (issue #236), as additive
    fields of version 1.
  - **D5, signed totals.** Recorded clarification of Appendix B: every total that can be
    negative is marked "(signed)", and the statutory totals of equity, A, B, A − B, C and D are
    signed inputs (R3).
  - **D6, intercompany and other financial payables.** Payables D.8 to D.11 (to subsidiaries,
    associates, parents and sister companies) are not separated from the remainder of D in this
    version; moving their financial part into the net financial position is a separate issue,
    not the first pull request. The limitation is stated on the methodology page.
- **Approvals of 2026-11-08 (maintainer, after the second review round of the first pull
  request).** Approved by the maintainer on 2026-11-08:
  - **M1, R12 clarified.** In the statutory form, when the items given do not balance once the
    separate-line items taken as zero are counted (item A, D1; the separate lines D and E when
    assets D or liabilities E are presented within C.II or D), the method raises `FM-E026`
    naming those items and stating the fix; `FM-E012` stays reserved for the case where every
    item was given.
  - **M2, separate lines D and E.** When prepayments and accrued income are presented within
    C.II, or accruals and deferred income within D, the separate line D or E is taken as zero
    and listed in `meta.defaults_applied` (row added to the conventions table). A part
    presented within C.II or D counts as given for the relations of R7: only item A (D1) and
    the "of which" parts not given (D2) exempt a relation from the check.

- **Amendments of 2026-11-09 (maintainer decisions E1 to E7, after the code review and the
  numerical audit of the second pull request).** Approved by the maintainer on 2026-11-09:
  - **E1, `external_costs`.** `external_costs` = B6 + B7 + B8 + B11 + B14, each net of the parts
    moved by adjustments (B8 also net of lease payments); signed. `value_added` =
    `value_of_production` − `external_costs`. An additive field of the reclassified income
    statement of version 1 (D4), returned for statutory years too (R5).
  - **E2, `other_charges_below_ebitda`.** `other_charges_below_ebitda` = B12 + B13 (+ B10 d when
    it is operating), each net of moved parts. `operating_profit` = `ebitda` −
    `depreciation_and_amortisation` − `other_charges_below_ebitda`. Lease depreciation stays in
    `depreciation_and_amortisation`. Additive field as E1.
  - **E3, B10 d default.** The default of `write_downs_of_receivables` becomes `operating` (B10 d
    below EBITDA, in `other_charges_below_ebitda`), aligned with IFRS 18 (impairment of trade
    receivables is operating, V32) and bank practice (the citation of Borsa Italiana, *Guida alla
    Valutazione*, is withdrawn by P5: the guide does not discuss B10 d); `investing` stays
    selectable. D18, D19 and B10 c stay in the investing result by default.
    Decision 17 and R17 are amended accordingly. Implementation note: the default is listed in
    `meta.defaults_applied` of 18 golden cases already on main; changing it needs the
    maintainer to extend the approval to those cases (AGENTS.md), so E3 is applied once that
    extension is given.
  - **E4, R19 with leases.** Profit before tax and net income equal the statutory amounts exactly
    except for the lease difference (payments − depreciation − interest), shown as lines of the
    reconciliations.
  - **E5, core amounts.** Outputs named after a statutory item (`revenue`, `purchases`,
    `materials_consumed`, `personnel_costs`, `depreciation_and_amortisation`,
    `interest_and_other_financial_charges`) are core amounts, net of the parts moved by
    adjustments; stated as a convention (`purchases` feeds days payable in
    `ratios.working_capital`).
  - **E6, `non_recurring_result`.** Zero, with the convention "no item labelled non-recurring for
    year X", when no `non_recurring` adjustment applies to a year that gives an income statement;
    null, listed in `not_computed`, when the year gives no income statement.
  - **E7, exchange losses.** A non-recurring exchange loss (C17-bis) cannot be expressed in
    version 1: a documented limitation, followed by issue #251.

- **Approvals and decisions of 2026-11-09, second set (maintainer, after the practice audit of
  the method).** Approved by the maintainer on 2026-11-09:
  - **Golden approval, E3 and F1.** The approval is extended to 18 golden files on main
    (`adjustment-accrued-interest`, `adjustment-debt-like-provision`,
    `adjustment-dividends-declared`, `adjustment-financial-receivable`,
    `adjustment-non-current-trade-payables`, `adjustment-non-operating-asset`,
    `adjustment-operating-cash`, `adjustment-tax-instalments`, `balance-sheet-abridged`,
    `balance-sheet-ordinary`, `dividends-declared`, `end-of-month-dates`, `leap-year-dates`,
    `missing-treatment`, `not-checked-funds-invested-equals-sources-statutory`,
    `override-financial-fixed-assets`, `subscribed-capital-unpaid`,
    `treatment-once-three-years`), only for their `expect_meta` entries of
    `/treatments/write_downs_of_receivables` (value changed, or entry removed with the asserted
    indices renumbered). E3 applies (B10 d `operating` by default) and F1 applies: the input
    default of `write_downs_of_receivables` is filled in and listed only when a statutory year
    gives B10 d; otherwise no number depends on it and it is not filled in.
  - **P1, B10 c.** Write-downs of tangible and intangible fixed assets (B10 c) are operating by
    default, below EBITDA together with depreciation and amortisation (IFRS 18; OIC 12 paragraph
    75); a new treatment `write_downs_of_fixed_assets` (`operating` by default, `investing`
    selectable) chooses; a one-off impairment is isolated with a `non_recurring` adjustment. D18
    and D19 stay in the investing result. With B10 c operating, a B10 a to c group with or
    without its B10 c part gives the same operating profit. R16 is amended: `operating_profit`
    has the content of the IFRS 18 operating subtotal only under the stated conventions (labelled
    non-recurring items excluded; write-downs as chosen). Decision 17 and R17 are amended
    accordingly for B10 c.
  - **P2, consistency rule.** Income and costs follow the classification of the related balance
    sheet item: income from investments treated as operating (B.III in invested capital) goes to
    operating profit; the revaluation (interest cost) of the employee severance indemnity treated
    as debt-like goes to the financing result, not EBITDA; reported in the conventions.
  - **P3, leases.** A lease restated as debt enters gross debt of the net financial position
    (ESMA32-382-1138 paragraph 180).
  - **P4, net financial position and ESMA.** The documentation does not claim to follow the
    ESMA table where Fairmark differs: non-current financial assets and hedging derivative
    assets are deducted by Fairmark, not by ESMA; the difference is stated. An ESMA view (rows A
    to M) is a later, separate issue.
  - **P5, citations.** Unsupported citations are removed: Borsa Italiana, *Guida alla
    Valutazione* (2004) does not discuss deferred tax assets or B10 d; Banca d'Italia and the EBA
    do not define EBITDA (the EBA lists it). The definition of EBITDA is Fairmark's (Decision 8);
    V23 and V30 support its use only.

- **P2 implementation, approved by the maintainer on 2026-11-09** (as proposed in the questions
  of that date):
  1. Only C15 follows financial fixed assets (B.III) treated as `operating`; D18 and D19 stay in
     the investing result; no C16 a field.
  2. A new output line `income_from_operating_investments`, below EBITDA and included in
     `operating_profit`; EBITDA is unchanged.
  3. With a split of B.III for the year (`treatment_overrides`), C15 stays in the investing
     result and a convention says so; with the treatment needed and missing (B.III given and not
     zero), C15 waits for it: the outputs that depend on it are not computed, with the treatment
     pointer and its permitted destinations (R8).
  4. An optional `interest_cost` on the `debt_like_provision` adjustment, one entry per year,
     used only when `aggregate` is `employee_severance_indemnity` (`FM-E001` otherwise), zero or
     more and at most what remains of B9 (`FM-E026` otherwise): the revaluation of the employee
     severance indemnity leaves B9 and EBITDA and enters the financing result. Without it nothing
     moves and a convention says so. An additive input change of version 1.

- **Approvals and corrections of 2026-11-09, round 2 (maintainer, after the second audit and
  code review of the second pull request).** Approved by the maintainer on 2026-11-09:
  - **A1, AC11.** AC11 is rewritten to the decisions: B10 c and B10 d operating by default, D18
    and D19 in the investing result; `write-downs-investing.yaml` shows the selectable
    `investing` treatment.
  - **A2, reclassified income from operating investments.** The reclassified income statement
    takes an optional `income_from_operating_investments` (zero or more); `operating_profit` is
    derived as `ebitda` − `depreciation_and_amortisation` − `other_charges_below_ebitda` +
    `income_from_operating_investments`, so a reclassified year gives it, zero when there is
    none, to have operating profit derived. An additive field of version 1.
  - **A3, when C15 waits.** C15 waits for the treatment of B.III only when C15 is given and not
    zero (and B.III is given and not zero, its treatment missing). C15 not given is missing with
    its own pointer, wherever it could go; C15 given as zero goes nowhere.
  - **A4, write-down treatment defaults.** The input defaults of `write_downs_of_receivables` and
    `write_downs_of_fixed_assets` (`operating`) are filled in and listed in
    `meta.defaults_applied` whenever a statutory year gives an income statement, not only when
    B10 c or B10 d is given, because they decide what is computed (F1 is amended). The approval
    of golden changes is extended to the golden files on main that give an income statement,
    limited to their `expect_meta` entries for these two treatment defaults (index renumbering
    included); no input, no expected value and no other entry changes.
  - **Corrections (they follow the spec).** D1-IS: with the B10 a to c group and its B10 a, b
    part given and B10 c not given, B10 c is the group − B10 a, b (`FM-E026` when negative), and
    every layer is computed: more input never gives fewer outputs. D2-IS: with B.III not given,
    given as zero, or no balance sheet, `income_from_operating_investments` is zero and C15 stays
    in the investing result, also with the treatment `operating`, with a convention (P2: there
    is no operating investment to follow). D3-IS: the financing result does not wait on B9;
    only the check that the interest cost is at most what remains of B9 needs it
    (`interest_cost_within_personnel_costs`, `not_checked` when B9 is missing).
  - **Practice basis of D1, D2 and M2** (ADR 0014, default admission test 1). An absent line of
    the statutory layouts is read as zero because items with a nil amount are not presented in
    the filed statements. OIC 12, consultation draft of 2016, paragraph 12 (formerly 7): "Le voci
    non sono indicate negli schemi di stato patrimoniale e di conto economico se hanno un importo
    pari a zero" ("Items are not presented in the balance sheet and income statement layouts if
    their amount is zero"); an item with an amount in the previous year is still presented, for
    comparison. Source: Fondazione OIC,
    https://www.fondazioneoic.eu/wp-content/uploads/downloads/2016/07/OIC-12-composizione-e-schemi-del-bilancio-desercizio-revisione.pdf.
    The quotation was supplied by the review of 2026-11-09; the source could not be opened from
    the environment of this revision. To verify: the paragraph number in the published OIC 12,
    and the reference to art. 2423-ter of the Civil Code for the same rule. The maintainer's
    explicit acceptance of this practice basis is requested in the pull request.

- **Amendment H of 2026-12-19 (Draft, proposed for the maintainer's approval; issues #245, #251
  and #267).** From the maintainer's decisions of 2026-12-19, which bind its scope:
  - **H1, intercompany financing (#245).** An additive adjustment kind `intercompany_financing`
    moves a stated amount of the payables to group companies into the gross debt of the net
    financial position, with its maturity; it is checked against its source line; it is
    reported in `explain` and in the conventions; no existing result changes. It removes the
    limitation of D6. Requirements R25 to R27, AC15 to AC17.
  - **H2, non-recurring exchange losses (#251).** The `non_recurring` adjustment of C17-bis
    carries a signed amount, so that a non-recurring exchange loss can be moved; it is checked
    against the sign and the size of C17-bis; reported; additive. It removes the limitation of
    E7. Requirements R28, AC18 and AC19.
  - **H3, ESMA view of the net financial position (#267).** The ESMA table of net financial
    indebtedness (ESMA32-382-1138, lines A to M; Consob, Richiamo di attenzione n. 5/21) beside
    the functional net financial position, with the reconciling items between the two; the
    functional view stays the default and the only one that feeds other methods. It delivers
    future extension 3 and replaces the pointer to the roadmap of P4. Requirements R29 to R33,
    AC20 to AC23, Appendix D.
  - **Contract.** R34 and AC24: no method version bump; every input valid in version 3 gives the
    same value, the same checks, the same `not_computed` entries and the same defaults.
  - Open questions 1 to 9 below are for the maintainer; none is left to the implementer.

## Analysis

### What is on main today
- No `statements` theme.
- `ratios.*` (SPEC-0007) take: `equity`, `total_assets`, `fixed_assets`,
  `non_current_liabilities`, `net_financial_position` (`ratios.capital_structure`);
  `current_assets`, `inventories`, `cash`, `current_liabilities` (`ratios.liquidity`);
  `trade_receivables`, `inventories`, `trade_payables`, `revenue`, `cost_of_sales`, `purchases`
  (`ratios.working_capital`); `equity`, `total_assets`, `invested_capital`, `revenue`, `ebitda`,
  `ebit`, `net_income` (`ratios.profitability`); `net_financial_position`, `ebitda`, `ebit`,
  `interest` (`ratios.debt_service`).
- `dcf.free_cash_flows` (SPEC-0001 R2 to R5) builds FCFF from `ebit`, taxes on EBIT,
  `depreciation_and_amortisation`, `capital_expenditure` and `change_in_net_working_capital`;
  `FreeCashFlowLines` (issue #180) carries the same lines into `dcf.fcff`. NOPAT is computed
  there.
- `dcf.fcff` version 3 takes `net_financial_position` (SPEC-0007 type) and
  `non_operating_assets` (`tv::Line`). Debt-like items and the measurement basis of bridge items
  come with issue #44 and SPEC-0001 Decision 21 (`MeasurementBasis`). **Dependency:** Decision 21
  and `MeasurementBasis` are not on the branch of this worktree; the plan takes them from main.

### Presentations that existing ratios need
- `ratios.liquidity` and `ratios.capital_structure` need current and non-current amounts. They
  come from the statutory split of C.II and D, so a minimal block `current_non_current` with
  the SPEC-0007 field names is kept (R15); the full liquidity criterion is not.
- `ratios.working_capital` needs `cost_of_sales`, which an income statement by nature does not
  contain. The method returns `purchases` (B6) and `materials_consumed` (B6 + B11) under their
  own names and never as `cost_of_sales` (Decision 13).

### Banca d'Italia and EBA indicators against `ratios.*` on main
Checked on `crates/fairmark-core/src/ratios/` in this worktree.

| Indicator | Source | On main |
| --- | --- | --- |
| Leverage = financial debt / (financial debt + equity) | Banca d'Italia (V30) | No: `debt_to_equity`, `nfp_to_equity` and `equity_ratio` exist |
| Financial charges / MOL | Banca d'Italia (V30) | Inverse only: `interest_cover_ebitda` |
| Financial debt / MOL | Banca d'Italia (V30) | Net form only: `nfp_to_ebitda` |
| EBITDA | EBA/GL/2020/06 Annex 3 (V23) | Input; produced by this method |
| Debt to equity; debt service coverage | EBA/GL/2020/06 Annex 3 | Yes: `debt_to_equity`; `dscr`, `llcr` |
| Interest cover; net debt / EBITDA | Credit practice | Yes: `interest_cover_ebit`, `interest_cover_ebitda`, `nfp_to_ebitda` |
| Debt to be restructured / annual free flows serving the debt (test pratico) | Ministry of Justice decree of 23 April 2026 (V31) | No |

The missing forms are future extensions 6 and 7. This method returns every input they need.

## Problem
Capital budgeting, valuation and credit analysis need the statements split into what the
business uses and earns (operating), what it holds outside its business (investing, or
accessory) and how it is financed. Statutory aggregates mix them: payables D hold bank loans
next to trade payables; provisions and the employee severance indemnity may be operating or
debt-like; financial fixed assets may be strategic, surplus or financial; C and D of the income
statement mix investment income and financing costs. Users rarely have everything: an agent
may read a few totals from a text, an analyst may hold a bank's reclassified statement. The
engine must take whatever totals are given, compute what they allow, say exactly what could
not be computed and why, check consistency wherever both sides are given, record every choice
and adjustment, and return outputs that `ratios.*` and `dcf.*` accept as they are.

## Scope
**In scope (version 1):** one method, `statements.reorganise`, that takes 1 to n financial years
(typically the two or three of a filing with its comparative column, art. 2423-ter), each in the
`statutory` form (aggregates of art. 2424 and 2425 in the ordinary, abridged or micro-entity
layout) or in the `reclassified` form (totals already reclassified), any subset of the totals,
and returns per year:
- the reorganised balance sheet: operating block up to invested capital, non-operating assets
  as a separate block, equity, quasi-equity, net financial position, debt-like items;
- the reorganised income statement: value of production, value added, EBITDA, operating profit,
  investing result, profit before financing and taxes, non-recurring result, financing result,
  profit before tax, taxes as given, net income;
- the current and non-current block for SPEC-0007;
- and, between consecutive years, the exact changes in operating working capital, net
  financial position and equity.

**Out of scope, owned elsewhere:** NOPAT taxes, FCFF and FCFE (SPEC-0001); tax rates, IRES and
IRAP (SPEC-0003); ratios and margins (SPEC-0007).

**Future extensions (each additive):**
1. Statutory line items (arabic numerals of art. 2424 and 2425) as a richer input layer.
2. The financial (liquidity) criterion as a full presentation; the cost of sales layout.
3. The full ESMA32-382-1138 net financial indebtedness table (rows A to M). Proposed by
   amendment H3 (R29 to R33), with lines E, F, I and J reported separately only when Open
   question 5 is decided.
4. An estimate of capital expenditure from two balance sheets, labelled as an estimate in its
   name and in `explain` (disposals, write-downs and revaluations are not in the aggregates).
5. IFRS layouts (IFRS 18) as a statutory input form; consolidated accounts.
6. A debt sustainability method computing the ratio of the practical test of the negotiated
   settlement of the business crisis (decree of the Ministry of Justice of 23 April 2026, V31),
   with the deferred `ratios.crisis_indicators` of SPEC-0007 (CNDCEC indicators).
7. Banca d'Italia indicators in SPEC-0007: financial debt / (financial debt + equity), financial
   charges / EBITDA, gross financial debt / EBITDA.

**Not planned:** XBRL or PDF parsing; layouts of banks and insurers; credit scoring.

## User stories
- As an AI agent, I want to pass the few totals I read in a text and get every output they
  allow, with the list of what is missing for the rest, so that I ask the user only for that.
- As an analyst with a bank's reclassified statement, I want to pass its totals in the same
  tool and get the same outputs and checks.
- As an analyst, I want to pass the two or three years of a filing, state each choice once and
  read the exact changes between years.
- As a valuation analyst, I want the net financial position, non-operating assets and debt-like
  items in the shapes `dcf.fcff` accepts.
- As a reviewer, I want every adjustment with its amount, reason, source and destination in the
  explain.

## Requirements (EARS)

### Input
- **R1** — THE ENGINE SHALL provide the method `statements.reorganise` version 1, status preview
  (ADR 0012), taking either input form and returning one output structure (Decision 1).
- **R2** — THE ENGINE SHALL take a list `years` of one or more entries, oldest first, each with an
  optional `label` (for example "2024"), an optional `date` (ISO 8601 balance sheet date;
  `FM-E009` when invalid) and exactly one form, `statutory` or `reclassified` (`FM-E001` when
  both). WHEN two consecutive entries both have a date, the later SHALL be exactly one calendar
  year after the earlier (same month and day; 28 February follows 29 February) or, when both
  are the last day of their month, the last day of the same month one calendar year later
  (end-of-month convention, as in SPEC-0010: 29 February 2024 follows 28 February 2023),
  otherwise THE ENGINE SHALL return `FM-E001` naming the entry and stating the fix (list the years oldest
  first, one financial year apart; reorganise a year of different length in a separate call).
  WHEN a date is missing, the convention SHALL state that the order given is taken as oldest
  first. One entry, with or without a date, SHALL be valid.
- **R3** — Every input node SHALL be optional. Amounts SHALL be in the currency units of the
  statements, one unit per call, never scaled, and entered as presented in the statutory
  layouts: zero or more, except the signed items A2, A3 (positive for an increase in
  inventories), B11 (positive for a decrease, a cost), C17-bis (positive for a net gain), 20
  (positive for a tax charge), 21, the equity items A.VI to A.IX and A.X (zero or negative), and
  the signed totals of the reclassified form listed in Appendix B; a negative amount elsewhere
  SHALL be `FM-E001` naming the field (Decision 3).
- **R4** — The `statutory` form SHALL accept the aggregates of Appendix A: the letters and Roman
  numerals of art. 2424, the aggregates of art. 2425 with the groupings of art. 2435-bis, and
  the "of which" parts of Appendix A (amounts beyond the next financial year of C.II and D; the
  financial debt, shareholder loans and trade parts of D; the derivative part of B; B10 c within
  B10; assets A and D within C.II and liabilities E within D). Every node SHALL accept a total,
  its components or both.
- **R5** — The `reclassified` form SHALL accept the output fields of Appendix B as inputs, each
  as a total or with its components, and the net financial position as a SPEC-0007 object or a
  total. THE ENGINE SHALL derive every total that its formula in Appendix B allows from what is
  given. Treatments and adjustments SHALL NOT apply to a reclassified entry; an adjustment amount
  for it SHALL be `FM-E001` stating the fix (give the totals already adjusted).

### Best effort and checks
- **R6** — WHEN an output cannot be computed because an input it needs is missing, THE ENGINE
  SHALL return it as null and add to `not_computed` an entry with the output's pointer and the
  pointers of the missing inputs (for example `/years/0/statutory/balance_sheet/payables/
  financial_debt` for the net financial position); it SHALL NOT return an error and SHALL NOT
  use zero for a missing input. Every output SHALL state in `explain` the form it came from.
- **R7** — WHEN both sides of a relation are given, THE ENGINE SHALL check it exactly, with no
  tolerance (Decision 2), and return `FM-E026` with both amounts, the difference, the pointers
  and the fix: a total and its components; net = gross − accumulated (B.I, B.II); total assets
  = total liabilities and equity; the profit of A.IX and item 21; a given total of the
  reclassified form and its value derived by Appendix B; a split and its aggregate. A relation
  with a side missing SHALL be reported as not checked.

### Choices
- **R8** — THE ENGINE SHALL assign every statutory aggregate to its destination in Appendix A:
  `fixed` and `default` destinations are applied and reported; a `required` treatment is needed
  only when the aggregate is given and not zero. WHEN it is needed and missing, the outputs that
  depend on the aggregate SHALL be not computed (R6), with the treatment's pointer and the
  permitted destinations; WHEN it is not needed, the convention SHALL say so. A destination not
  permitted for the aggregate SHALL be `FM-E001`. WHEN a `default` destination is applied to a
  given aggregate, THE ENGINE SHALL also list it in `meta.defaults_applied` with the pointer of
  the input item, the destination as value and the reason, so that every default is read in one
  place (as SPEC-0001 Decision 24), besides the assignment and the convention; the same holds for
  the default `investing` of R17.
- **R9** — Treatments SHALL be stated once for the call and apply to every year. A per-year
  `treatment_overrides` entry SHALL be accepted only for financial fixed assets (B.III) and
  shareholder loans, as another destination or a split by amounts summing to that year's
  aggregate (`FM-E026` otherwise); an override of any other aggregate SHALL be `FM-E001`
  (Decisions 6, 10).
- **R10** — Adjustments SHALL be stated once for the call, each with a kind of Appendix C, a
  label, a reason (not blank) and `amounts`, a list with one entry per year in the order of
  `years` (null where it does not apply, reported). A list of another length, a blank reason or
  a source not permitted for the kind SHALL be `FM-E001`; an amount larger than what remains in
  its source SHALL be `FM-E026`.
- **R11** — THE ENGINE SHALL report in `explain` one step per aggregate (reference, pointer,
  amount, destination, origin `mapping` or `analyst`), one step per adjustment and year (kind,
  label, amount, reason, source, target), and every total with its components substituted.

### Balance sheet
- **R12** — THE ENGINE SHALL return the reorganised balance sheet of Appendix B.1 in three blocks:
  the operating block (operating fixed assets, operating working capital, operating provisions,
  `invested_capital`), the non-operating block (`non_operating_assets` listed one by one, the
  same items and labels returned for the bridge, never part of `invested_capital`), and the
  sources (`equity`, quasi-equity items, `net_financial_position`, `debt_like_items`); and SHALL
  hold `total_funds_invested` = sources exactly (`FM-E026` in the reclassified form when both
  sides are given; in the statutory form, `FM-E026` naming the separate-line items taken as zero
  when the items given do not balance once those are counted (M1), and `FM-E012` when every
  item was given, where it follows from R7).
- **R13** — THE ENGINE SHALL return the net financial position in the `NetFinancialPosition` type
  of SPEC-0007 R6 (positive for net debt), with its composition by source and its current and
  non-current parts, its total computed by the SPEC-0007 function; C.III and all of C.IV are in
  it by default and operating cash leaves it only by adjustment (Decision 11).
- **R14** — THE ENGINE SHALL return non-operating assets and debt-like items in the types of the
  `dcf.fcff` bridge, with the `MeasurementBasis` of SPEC-0001 Decision 21 set to the carrying
  amount (Decision 15).
- **R15** — THE ENGINE SHALL return the block `current_non_current` with the field names of the
  SPEC-0007 inputs, from the statutory split of C.II and D read as twelve months, provisions and
  the employee severance indemnity non-current and prepayments and accruals current unless their
  non-current part is given, each default reported (Decision 12). It SHALL NOT compute ratios or
  margins.

### Income statement
- **R16** — (As amended by E1, E2, P1 and P2 of 2026-11-09.) THE ENGINE SHALL return the
  layers of Appendix B.2, in order: `value_of_production`, `external_costs`, `value_added`,
  `ebitda` (MOL), `depreciation_and_amortisation`, `other_charges_below_ebitda`,
  `income_from_operating_investments` (C15 when B.III is wholly `operating`, P2),
  `operating_profit` (reddito operativo of the core management, MON) = `ebitda` −
  `depreciation_and_amortisation` − `other_charges_below_ebitda` +
  `income_from_operating_investments`, `investing_result` (extra-characteristic area: the
  investing parts of A5 and B14, C15 unless operating, C16, D18 − D19, and B10 c and B10 d with
  the treatment `investing`, R17), `profit_before_financing_and_taxes` (reddito operativo
  aziendale, EBIT in Italian practice) = `operating_profit` + `investing_result`,
  `non_recurring_result`, `financing_result` (C17-bis − C17 − the interest cost of a debt-like
  employee severance indemnity, with C17 and lease interest also as
  `interest_and_other_financial_charges`), `profit_before_tax`, `income_taxes` (item 20 as given)
  and `net_income`. `operating_profit` and `profit_before_financing_and_taxes` have the content
  of the IFRS 18 subtotals "operating profit or loss" and "profit or loss before financing and
  income taxes" only under the stated conventions: labelled non-recurring items excluded,
  write-downs as their treatments place them. IFRS 18 applies to IFRS preparers and art. 2425 to
  OIC preparers; the reorganisation maps both to these subtotals.
- **R17** — (As amended by E3, P1 and A4 of 2026-11-09.) D18 and D19 (financial assets) SHALL
  be in `investing_result`, below `operating_profit` and above
  `profit_before_financing_and_taxes`, and no adjustment may move them. B10 c (fixed assets) and
  B10 d (current receivables and cash) SHALL be operating by default, below EBITDA: B10 c in
  `depreciation_and_amortisation`, B10 d in `other_charges_below_ebitda`. The treatments
  `write_downs_of_fixed_assets` and `write_downs_of_receivables`, stated once for the call, SHALL
  place them in `investing_result` with the value `investing`. Their default `operating` SHALL be
  filled in and listed in `meta.defaults_applied` whenever a statutory year gives an income
  statement (A4), and the conventions SHALL say where each is. EBITDA SHALL be the same either
  way. B10 a to c given as one group: with its B10 a, b part, B10 c is the difference (D1-IS);
  with neither part, under `operating` the group is in `depreciation_and_amortisation`, and
  under `investing` it is read as depreciation and amortisation with B10 c none, reported
  (Decision 8).
- **R18** — A5 and B14 SHALL be core by default, reported; `investing` and `non_recurring`
  adjustments SHALL move labelled parts out of them, and `non_recurring` adjustments out of any
  aggregate except D18 and D19 (Decision 7). EBITDA SHALL be value added − personnel costs, with
  B10, B12 and B13 below it, reported in words usable as `ebitda_definition` in SPEC-0007.
- **R19** — (E4 of 2026-11-09: with a `lease` adjustment, profit before tax and net income differ
  from the statutory amounts by payments − depreciation − interest, shown as reconciliation
  lines; the identities are internal invariants, `FM-E012` on a difference.) THE ENGINE SHALL
  NOT compute IRES, IRAP, deferred taxes or NOPAT. Profit before tax
  SHALL equal the statutory A − B ± C ± D and net income item 21, exactly, when given; THE
  ENGINE SHALL return the reconciliation of `operating_profit` and of
  `profit_before_financing_and_taxes` with A − B, listing every amount moved.
- **R20** — Outputs SHALL feed other methods under their documented meaning (Decision 18):
  `operating_profit` as `ebit` of `dcf.free_cash_flows` and of ROI on invested capital in
  `ratios.profitability`; `profit_before_financing_and_taxes` as `ebit` of the interest covers in
  `ratios.debt_service` and of ROA on total assets; `depreciation_and_amortisation`, `revenue`,
  `ebitda`, `net_income`, `purchases`, `invested_capital` under their own names. `cost_of_sales`
  SHALL NOT be returned.

### Adjustments affecting equity
- **R21** — A `lease` adjustment (financial method, Decision 9) SHALL add the asset to operating
  fixed assets and the liability to the net financial position, remove the prepayment, report
  the difference as an equity effect with its formula, move the lease payments out of B8, add
  depreciation and interest, and compute no deferred taxes.
- **R22** — Subscribed capital unpaid SHALL be deducted from equity; a `dividends_declared`
  adjustment SHALL move its amount from equity to debt-like items (Decision 14).

### Changes between years
- **R23** — For each pair of consecutive entries, THE ENGINE SHALL return, labelled with their
  labels or dates, the exact changes from the earlier to the later entry:
  `change_in_operating_working_capital` (positive for an increase, the sign of
  `change_in_net_working_capital` in SPEC-0001), `change_in_net_financial_position` (positive
  for more net debt) and `change_in_equity`, each the difference of the reorganised amounts with
  both substituted in `explain`; a change whose amount is missing in either entry SHALL be not
  computed (R6). With one entry, `changes` SHALL be empty and the convention SHALL say so.
  Capital expenditure SHALL NOT be estimated.

### Errors and stability
- **R24** — Every error SHALL name the field by its JSON pointer and state the fix, using
  `FM-E001`, `FM-E008`, `FM-E009`, `FM-E012` and one new code, `FM-E026` "statements do not
  reconcile". Choices SHALL be enumerations or labelled objects, never booleans. The arithmetic
  SHALL be additions and subtractions of decimals, with no rounding.

### Amendment H of 2026-12-19 (Draft)
Written against version 3 of the method: adjustments are flat entries, one per adjustment and
year, keyed by the year's `date`, with `amount` (SPEC-0014 R22 to R24). Pointers into the input
are `/years/<i>/...` and `/adjustments/<k>/...` as given; pointers into the result are
`/value/years/<j>/...` in chronological order. Every amount is in currency units, the unit
stated by `amounts_unit` and never scaled.

#### H1 — Intercompany financing (#245)
- **R25** — THE ENGINE SHALL accept, in the statutory balance sheet, four optional "of which"
  lines of payables D, each in currency units, zero or more (`FM-E001` `sign` otherwise), each
  part of `/years/<i>/statutory/balance_sheet/payables/total` and checked within it when both
  are given (R7, `FM-E026`):
  `payables.to_subsidiaries` (D.9), `payables.to_associates` (D.10), `payables.to_parents`
  (D.11) and `payables.to_sister_companies` (D.11-bis, companies under the control of the
  parents). The numbering follows art. 2424 as amended by D.Lgs. 139/2015, to verify (Open
  question 1). A line not given SHALL have no default: no number depends on it, and nothing is
  listed in `meta.defaults_applied`. The lines SHALL NOT change where any amount goes: they stay
  in the remainder of payables D, in operating working capital, unless an adjustment of R26
  moves a part of them.
- **R26** — THE ENGINE SHALL accept the adjustment kind `intercompany_financing`, with `date`,
  `label`, `reason` (R10), `counterparty` (`subsidiaries`, `associates`, `parents` or
  `sister_companies`, naming the line of R25), `maturity` (`within_one_year` or
  `beyond_one_year`, as for `financial_receivable`) and `amount` (currency units, zero or more;
  `FM-E001` `sign` otherwise; `FM-E001` `missing` when `counterparty` or `maturity` is absent).
  WHEN it applies to a statutory year, THE ENGINE SHALL move `amount` out of the remainder of
  payables D into the gross debt of the net financial position (`position.gross_debt`, the
  place of shareholder loans treated as `financial_debt`), current with `within_one_year` and
  non-current with `beyond_one_year`. Operating working capital SHALL fall and the net financial
  position SHALL rise by the same amount, so that `total_funds_invested` = sources still holds
  (R12). THE ENGINE SHALL check `amount` exactly against:
  1. what remains of the remainder of payables D after the adjustments listed before it, as for
     `tax_instalments` and `non_current_trade_payables` (R10, `FM-E026`, existing behaviour
     when payables D are not given);
  2. what remains of the line named by `counterparty` after the earlier
     `intercompany_financing` entries of the same year and line: `FM-E026` when larger,
     naming `/adjustments/<k>/amount` and `/years/<i>/statutory/balance_sheet/payables/<line>`,
     with the fix "lower the amount or check the line". WHEN that line is not given, the check
     SHALL be reported as `not_checked` and a convention SHALL say that the amount was checked
     against the remainder of payables D only.
  The check of item 2 SHALL appear in `diagnostics.checks` with the id
  `intercompany_financing_within_group_payables` only for a year that has an
  `intercompany_financing` entry, so that no year without one gains a check. On a reclassified
  year the adjustment SHALL be `FM-E001` (R5, unchanged).
- **R27** — THE ENGINE SHALL report each entry: one `explain` step ("Adjustment <k>
  intercompany_financing '<label>' (<year>): D.<n> part to net financial position, gross debt,
  <maturity>", with the amount, the reason and the remaining amounts of the line and of the
  remainder substituted); one entry in `adjustments_applied` (`input_pointer`
  `/adjustments/<k>`, kind, label, amount, reason, `source_pointer`, target); one component of
  `net_financial_position.composition` with `source_pointer` `/adjustments/<k>/amount` and its
  `current` or `non_current` part; and the convention of R26 when it applies. The convention
  "payables to group companies (D.9 to D.11-bis) stay in operating working capital unless an
  `intercompany_financing` adjustment moves their financial part" SHALL be stated for every
  statutory year with a balance sheet, replacing the limitation of D6 on the methodology page;
  it changes no number.

#### H2 — Non-recurring exchange losses (#251)
- **R28** — WHEN a `non_recurring` adjustment has `aggregate` `exchange_gains_and_losses`
  (C17-bis), its `amount` SHALL be signed, with the sign of C17-bis (R3: positive for a net
  gain): positive moves a part of a net gain, negative a part of a net loss. With C17-bis given,
  THE ENGINE SHALL check, exactly, that the amount is zero or has the sign of what remains of
  C17-bis after the adjustments listed before it, and that its absolute value is at most the
  absolute value of what remains; otherwise `FM-E026` (the existing condition "an adjustment
  exceeds what remains in its source", one condition, one code), naming
  `/adjustments/<k>/amount` and `/years/<i>/statutory/income_statement/exchange_gains_and_losses`,
  both amounts and the fix ("give the part with the sign of C17-bis, at most its size"). WHEN
  C17-bis is not given, the existing rule of R10 for a missing source applies unchanged. A
  negative `amount` on any other aggregate, and on any other kind, SHALL stay `FM-E001` `sign`.
  The arithmetic is unchanged: core C17-bis = C17-bis − amount, and the amount enters
  `non_recurring_result` with its sign as income (a loss lowers it); `profit_before_tax` and
  `net_income` SHALL be unchanged by the adjustment (R19). The `explain` step SHALL say "part of a
  net exchange gain" or "part of a net exchange loss", and the convention of E7 ("a
  non-recurring exchange loss cannot be expressed") SHALL be replaced by: "C17-bis is a net
  amount: a `non_recurring` adjustment of C17-bis moves a part with its sign, positive for a
  gain, negative for a loss, at most its size (H2)".

#### H3 — ESMA view of the net financial position (#267)
- **R29** — THE ENGINE SHALL accept an optional input `net_financial_position_views`, stated once
  for the call: a list of view identifiers, with the single value `esma` in this amendment
  (`FM-E001` `enum` for another value, `duplicate` for a repeated one). Not given, or `[]`: the
  functional net financial position of R13 only, as in version 3; no default is listed, because
  no number depends on it (Open question 4). The functional view SHALL stay the one in
  `position`, `total`, `current`, `non_current` and `composition`, and the only one that feeds
  `dcf.fcff` and `ratios.*` (R20 unchanged).
- **R30** — WHEN `esma` is requested, THE ENGINE SHALL return for each year
  `/value/years/<j>/balance_sheet/sources/net_financial_position/esma_view`, an object with the
  lines of the ESMA table (ESMA32-382-1138, guideline 39, paragraphs 175 to 180), each in
  currency units, signed as in the table (assets and debts positive within their lines;
  indebtedness positive for net debt), built from the same inputs, treatments and adjustments
  as the functional view by Appendix D:
  `cash` (A), `cash_equivalents` (B), `other_current_financial_assets` (C), `liquidity`
  (D = A + B + C), `current_financial_debt` (E), `current_portion_of_non_current_financial_debt`
  (F), `current_financial_indebtedness` (G = E + F), `net_current_financial_indebtedness`
  (H = G − D), `non_current_financial_debt` (I), `debt_instruments` (J),
  `non_current_trade_and_other_payables` (K), `non_current_financial_indebtedness`
  (L = I + J + K) and `total_financial_indebtedness` (M = H + L; WHEN a maturity split is
  missing and H or L is not computed, M SHALL be computed as the sum of every item of G and L,
  whole, − D, which is the same amount, and the step SHALL say so). WHEN `esma` is not requested,
  the field SHALL be absent, and nothing SHALL be added to `diagnostics.not_computed`.
- **R31** — Best effort (R6) SHALL apply line by line. A line whose inputs are missing SHALL be
  null and listed in `diagnostics.not_computed` with `missing_input` and the pointers of its
  missing inputs (for example `/years/<i>/statutory/balance_sheet/payables/financial_debt/beyond_one_year`
  for G and L); a line that needs a treatment still missing SHALL be listed with
  `choice_required` (R8). Lines that the statutory aggregates cannot separate SHALL be null and
  listed with `not_applicable`: E and F (D.4 and D.5 do not separate the current portion of
  non-current debt), I and J (D.1 and D.2 are within `financial_debt`), while their sums G and
  I + J (inside L) are computed (Open question 5). In a reclassified year the whole `esma_view`
  SHALL be null and listed with `not_applicable`, as the composition is.
- **R32** — WHEN M and the functional total are both computed, THE ENGINE SHALL return
  `esma_view.reconciliation`, in the shape of the income statement reconciliations (R19):
  `start` (the functional `total`), `lines` (each `{label, source_pointer, amount}`, the amount
  added to go from the functional view to the ESMA view) and `end` (= M). The reconciling items
  SHALL be, for the year, each only when not zero: the operating cash moved by `operating_cash`
  adjustments (negative: ESMA deducts all of C.IV); B.III treated as `financial_asset`, whole or
  as a split part (positive: ESMA does not deduct non-current financial assets); financial
  receivables moved with `beyond_one_year` (positive, same reason); shareholder loans treated as
  `quasi_equity` (positive: financial debt in the ESMA table; Open question 6). Debt-like items
  are in neither view and are not reconciling items. `start` + Σ `lines` = `end` SHALL hold
  exactly; a
  difference is a defect (`FM-E012`), not a check listed in `diagnostics.checks`.
- **R33** — THE ENGINE SHALL report in `explain` one step per line of the ESMA table with its
  components and their pointers substituted, one step for the reconciliation, and these
  conventions, each when it applies: "ESMA view requested: lines A to M of ESMA32-382-1138; the
  functional net financial position stays the one used by dcf.fcff and ratios"; "C.IV is line A
  and line B is zero: the statutory layout presents cash equivalents within C.IV and C.III";
  "C.III, less the parts moved to non-operating assets, is line C: hedging derivative assets
  within C.III are not given separately";
  "lines E and F (I and J) are given together in G (in L − K)"; and the placement of every item
  of Appendix D that has one. It SHALL NOT compute any ratio from the ESMA view.

#### Contract
- **R34** — The amendment SHALL keep `statements.reorganise` at version 3 (ADR 0014 G8;
  `docs/en/project/releases.md`, "Method versions"): new optional input fields (R25, R29), a new
  value of the input choice `kind` (R26), a new output field (`esma_view`) and new values of
  output enumerations (the target of `adjustments_applied`) are additive; the domain of the
  existing `amount` widens for one aggregate (R28) and no input valid in version 3 is refused or
  gives a different value, check, `not_computed` entry or default. The texts that change for
  existing inputs are two lines of `explain.conventions`, the C17-bis convention of R28 and the
  payables convention of R27, which no golden case asserts (verified on 2026-12-19 by a search
  of `tests/golden/statements.reorganise/`). The snapshot `schemas/statements.reorganise/v3.json` and `v3.output.json` change
  additively in place, which needs Open question 2.

## Conventions and parameters

| Convention | Options | Default | Source |
| --- | --- | --- | --- |
| Years | oldest first; dates optional, checked when consecutive entries have them; month-end closings one year apart are consecutive | order assumed and reported when a date is missing | Art. 2423-ter (V2); end-of-month rule of SPEC-0010 |
| Defaults | every `default` destination and the defaults of the two write-down treatments (R17, A4) listed in `meta.defaults_applied` | fixed | R8; SPEC-0001 Decision 24 |
| Input form per year | `statutory`, `reclassified` | one per year | Decision 1, revision 5 |
| Missing input | output null, listed in `not_computed` | never zero, never an error | Revision 5 |
| Checks | exact, only when both sides are given | not checked otherwise, reported | Decision 2 |
| Layout (statutory) | `ordinary`, `abridged`, `micro_entity` | optional, echoed; no number depends on it | Art. 2424, 2425, 2435-bis, 2435-ter |
| Signs | as presented in the statutory layouts | fixed | Decision 3; OIC 12 (V12) |
| Treatments; adjustments | stated once; adjustment amounts per year; overrides for B.III and shareholder loans | fixed | Revision 4 |
| Provisions B, TFR C | `operating_provision`; `debt_like` by adjustment | default | Decision 5; ESMA32-382-1138 guideline 39 (V15) |
| Item A not given | zero, listed in `meta.defaults_applied` | default | D1 |
| "Of which" parts not given (A and D within C.II, E within D, derivatives within B) | none, listed in `meta.defaults_applied`; separate lines D and E taken as zero when prepayments or accruals are presented within C.II or D, also listed | default | D2; M2 |
| Derivatives | liabilities treated as financial: non-current in the NFP; assets follow B.III (non-current) or C.III (current) | fixed, stated | D3 |
| B.III; shareholder loans; derivatives in B | required treatment when given and not zero | none | Decisions 5, 6, 10 |
| Net financial position | SPEC-0007 structure; C.III and C.IV inside; operating cash by adjustment | default | Decision 11; ESMA (V15) |
| A5, B14 | core; investing and non-recurring parts by adjustment | default | Decision 7; OIC 12; art. 2427 n. 13 (V9) |
| C15 | investing result; `income_from_operating_investments` when B.III is given, not zero and wholly `operating` for the year; waits for the treatment of B.III when C15 and B.III are given and not zero and the treatment is missing | follows B.III (P2, A3, D2-IS) | IFRS 18 paragraphs 53(a), 54(a) (V32); Italian textbooks (V33) |
| C16, D18, D19 | investing result | fixed | IFRS 18 paragraphs 53(a), 54(a) (V32); Italian textbooks (V33) |
| Interest cost of the employee severance indemnity | in B9; with a debt-like indemnity and its `interest_cost`, in the financing result | in B9, stated | P2 |
| C17, C17-bis | financing result | fixed | IFRS 18 (V32) |
| EBITDA | value added − personnel costs | fixed | Decision 8; Banca d'Italia MOL (V30) |
| Write-downs and revaluations | D18, D19 in the investing result; B10 c (with depreciation and amortisation) and B10 d (other charges below EBITDA) `operating`, below EBITDA, or `investing` | `operating`, listed whenever a statutory year gives an income statement (A4) | Decision 17 as amended by E3 and P1; OIC 12 paragraph 75 (V12); IFRS 18 (V32) |
| Leases | as reported; financial method by adjustment | as reported | Decision 9; art. 2427 n. 22 |
| Taxes | item 20 as given | no IRES, IRAP or NOPAT | SPEC-0003; SPEC-0001 |
| Bridge items | carrying amount | fixed | Decision 15; SPEC-0001 Decision 21 |
| Payables to group companies (D.9 to D.11-bis) (H1, proposed) | operating working capital; financial part to gross debt of the net financial position by `intercompany_financing`, with its maturity | operating working capital, stated | D6; art. 2424 D (V3, numbering to verify) |
| C17-bis in a `non_recurring` adjustment (H2, proposed) | signed part, with the sign of C17-bis, at most its size | fixed | E7; art. 2425 C17-bis (V5) |
| Views of the net financial position (H3, proposed) | functional (R13); `esma` added on request | functional only | P4; ESMA32-382-1138 guideline 39 (V15) |
| ESMA lines B; C; E and F; I and J (H3, proposed) | B zero, C.IV in A; C.III less non-operating parts in C; E and F, I and J not separated (`not_applicable`) | fixed, stated | Appendix D; Open questions 5, 7 |
| Functional to ESMA reconciliation (H3, proposed) | operating cash, non-current financial assets, shareholder loans treated as quasi-equity | fixed, stated | R32; P4 |

## Computability, defaults and checks (income statement)
Added on 2026-11-09 from the template of #250 as documentation of the rules already decided
(R6, R8, D4, E1 to E7, P1 to P3), updated with A2 to A4 and the corrections D1-IS to D3-IS of
round 2; it adds no other rule. Pointers are below
`/years/<i>/statutory/income_statement` (statutory) or `/years/<i>/reclassified/income_statement`
(reclassified). "Core" means net of the parts moved by adjustments (E5).

| Output | Inputs it needs | When an input is missing | Checks it takes part in |
| --- | --- | --- | --- |
| `revenue`, `purchases`, `personnel_costs` | A1, B6, B9 (core; B9 also net of `interest_cost`, P2) | not computed | totals of A and B (R7) |
| `value_of_production` | total A, or A1, A2 and A3, A4, A5; the sources of `investing` and `non_recurring` adjustments of A1 and A5 | not computed | `value_of_production_total`; reclassified `value_added_total` |
| `materials_consumed`, `external_costs` (E1) | B6, B11; and B7, B8, B14 (core; B8 net of lease payments) | not computed | reclassified `value_added_total` |
| `value_added`, `ebitda` | as above, and B9 | not computed | reclassified `value_added_total`, `ebitda_total` |
| `depreciation_and_amortisation` | B10 a, b (or the B10 a to c group less its B10 c part); B10 c when `operating` (P1), given or derived as the group − B10 a, b (D1-IS); lease depreciation | not computed; B10 a to c grouped with neither part: all of it with `operating`, read as depreciation with `investing` (Decision 8, stated) | `value_adjustments_of_fixed_assets_total`, `value_adjustments_of_fixed_assets_of_which` |
| `other_charges_below_ebitda` (E2) | B12, B13, and B10 d when `operating` (E3) | not computed | reclassified `operating_profit_total` |
| `income_from_operating_investments` (P2) | C15, when B.III is given, not zero and wholly `operating` for the year | not computed with the treatment pointer when C15 and B.III are given and not zero and the treatment is missing (R8, A3); not computed with the C15 pointer when C15 is not given and B.III is operating or its treatment missing; zero when B.III is not `operating`, given as zero, not given or the year has no balance sheet (D2-IS, with a convention when the treatment is `operating`); zero with a convention under a split | none |
| `operating_profit` | the outputs above | not computed | reclassified `operating_profit_total`; reconciliation with A − B (internal invariant) |
| `investing_result` | investing parts of A5 and B14, C15 (unless operating, P2), C16, D18 − D19 (or total D), B10 c and B10 d when `investing` | not computed (C15 waits for the B.III treatment as above) | totals of C and D (R7) |
| `profit_before_financing_and_taxes` | operating profit, investing result | not computed | reclassified relation; reconciliation with A − B |
| `non_recurring_result` | the `non_recurring` adjustments of the year | zero with a convention when none applies; not computed when the year gives no income statement (E6) | none |
| `financing_result`, `interest_and_other_financial_charges` | C17, C17-bis (core), lease interest; `interest_cost` (P2) in the financing result only, which does not need B9 (D3-IS) | not computed | total C (R7); `interest_cost_within_personnel_costs` when an interest cost is given (`not_checked` without B9) |
| `profit_before_tax`, `net_income` | the layers above; item 20 | not computed | `profit_before_tax_total`, `profit_or_loss_for_the_year_total` (R7); R19 identities with the lease exception (E4, internal invariants) |
| `reconciliations` | A − B (given, or totals A and B, or their items) and the subtotal | not computed; in the reclassified form, not computed with no pointer to give | internal invariant (`FM-E012`) |
| Treatments `write_downs_of_receivables`, `write_downs_of_fixed_assets` | none | documented default `operating`, filled in and listed whenever a statutory year gives an income statement (E3, P1, A4) | none |
| Destinations of A5, B14, B10 c, B10 d | the aggregate given | documented default destination, listed while the treatment is not stated (R8) | none |
| `non_recurring_result`, `financing_result` with a signed C17-bis part (H2, proposed) | C17-bis and the signed `amount` | as R10 for a missing source (unchanged) | the part within what remains of C17-bis, sign and size (`FM-E026`) |

### Computability, defaults and checks (amendment H, balance sheet, proposed)
Pointers of outputs are below `/value/years/<j>/balance_sheet/sources/net_financial_position`;
inputs below `/years/<i>/statutory/balance_sheet`.

| Output | Inputs it needs | When an input is missing | Checks it takes part in |
| --- | --- | --- | --- |
| Composition component and `position.gross_debt` with an `intercompany_financing` entry (H1) | the entry; `payables.financial_debt` and `shareholder_loans` as today | as R13 today; the entry adds nothing when the functional position is not computed | remainder of payables D (R10); `intercompany_financing_within_group_payables`, `not_checked` without the named line |
| `payables.to_subsidiaries`, `to_associates`, `to_parents`, `to_sister_companies` (H1, inputs) | none | no default, not listed; only the check of R26 item 2 is `not_checked` | each within `payables.total` when both are given |
| `esma_view.cash` (A), `liquidity` (D) | `cash` (C.IV); for D also `current_financial_assets` and the `financial_receivable` entries `within_one_year` | not computed, `missing_input` | none |
| `esma_view.cash_equivalents` (B) | none | zero by fixed mapping, stated (Open question 7) | none |
| `esma_view.other_current_financial_assets` (C) | `current_financial_assets` (C.III); `financial_receivable` entries `within_one_year` | not computed, `missing_input` | none |
| `esma_view.current_financial_indebtedness` (G) | the current parts of `financial_debt`, of `shareholder_loans`, of `intercompany_financing` entries, of `lease` liabilities, of `accrued_interest` (Appendix D) | not computed, `missing_input` with the `beyond_one_year` pointers; the treatment of shareholder loans is not needed, they are in the table either way (Open question 6) | none |
| `esma_view.current_financial_debt` (E), `current_portion_of_non_current_financial_debt` (F), `non_current_financial_debt` (I), `debt_instruments` (J) | not separable in the statutory layouts | null, `not_applicable` (Open question 5) | none |
| `esma_view.non_current_trade_and_other_payables` (K) | `non_current_trade_payables` entries | zero when the year has none: the remainder of payables D is operating unless moved, stated | none |
| `esma_view.non_current_financial_indebtedness` (L), `net_current_financial_indebtedness` (H), `total_financial_indebtedness` (M) | the lines above; for L and M also the treatment `derivative_liabilities` when derivative liabilities are given and not zero | not computed, `missing_input` (union of the lines' pointers); `choice_required` for that treatment (R8) | none |
| `esma_view.reconciliation` | M and the functional `total` | not computed, `missing_input` | internal invariant `start` + Σ `lines` = `end` (`FM-E012`) |
| `esma_view` in a reclassified year | the composition, which a reclassified year does not give | null, `not_applicable` | none |
| `esma_view` not requested | none | absent; nothing listed (R29) | none |

## Acceptance criteria
Every golden case compares exactly (tolerance 0).

- **AC1** (R4) — Golden `ordinary-aggregates.yaml` and `abridged-aggregates.yaml` (same company,
  the abridged one with grouped nodes and "of which" parts) give identical outputs.
- **AC2** (R6, R8) — Golden `few-totals.yaml` (A1, B9, B10 and C.IV only) returns the outputs
  they allow and lists every other output in `not_computed` with its missing pointers; no output
  is zero for lack of input. Golden `missing-treatment.yaml`: B.III given without a treatment
  leaves `invested_capital` and `net_financial_position` not computed, with the treatment
  pointer and destinations; the other outputs are computed.
- **AC3** (R5) — Golden `reclassified.yaml`: the reclassified totals of the AC1 company give the
  same outputs as AC1, and each output states its form; a mix of a statutory and a reclassified
  year returns the changes between them.
- **AC4** (R7) — One golden error case per `FM-E026` relation of R7; the same inputs with one
  side removed pass and report the relation as not checked.
- **AC5** (R2, R3, R5, R9, R10, R24) — `FM-E001` for: both forms in one entry; consecutive dates
  not one year apart or newest first; a negative unsigned amount; an override of provisions B;
  an `amounts` list of another length; a blank reason; an adjustment on a reclassified entry;
  `FM-E009` for an invalid date. Each message has a JSON pointer and the fix.
- **AC6** (R2, R23) — Golden `three-years.yaml` returns two sets of changes, each the exact
  difference of its two entries; property: their sum equals last minus first. Golden
  `one-year-no-date.yaml` returns no changes and both conventions (order assumed, one year).
  Entries 29 February 2024 and 28 February 2025 are consecutive; golden
  `end-of-month-dates.yaml`: entries 28 February 2023 and 29 February 2024 are consecutive
  (end-of-month closings), while 27 February 2023 and 29 February 2024 return `FM-E001`.
- **AC7** (R9, R10, R11) — One golden case per adjustment kind of Appendix C; a treatment stated
  once applies to every year; a B.III override applies to its year only; an amount larger than
  its source returns `FM-E026`. Property: assigned amounts sum to their aggregate.
- **AC8** (R12, R13) — Properties (random valid inputs): `total_funds_invested` = sources;
  no non-operating asset is in `invested_capital`; the net financial position total equals the
  SPEC-0007 total of the returned object.
- **AC9** (R14, R15, R20) — Contract tests: the net financial position, non-operating assets and
  debt-like items are accepted by `dcf.fcff` unchanged; `operating_profit` and
  `depreciation_and_amortisation` are accepted as `FreeCashFlowLines` fields; the
  `current_non_current` block and the SPEC-0007 fields are accepted by the groups that take them.
- **AC10** (R16, R18, R19) — Golden income statement cases match the reference for every layer.
  Properties: `profit_before_financing_and_taxes` = `operating_profit` + `investing_result`; net
  income = item 21; profit before tax = A − B ± C ± D; the reconciliations add up to A − B.
- **AC11** (R17; rewritten by A1 of 2026-11-09) — Golden `write-downs.yaml` (D18, D19, B10 c,
  B10 d non-zero): with the defaults, B10 c is in `depreciation_and_amortisation` and B10 d in
  `other_charges_below_ebitda`, both below EBITDA and in `operating_profit`, and D18 and D19 are
  in the investing result; the two treatment defaults are listed in `meta.defaults_applied`.
  Golden `write-downs-investing.yaml`: with both treatments `investing`, B10 c and B10 d are in
  the investing result; EBITDA and `profit_before_financing_and_taxes` equal those of the
  default case and `operating_profit` is higher by B10 c + B10 d. A `non_recurring` adjustment of
  D19 returns `FM-E001`.
- **AC12** (R21, R22) — Golden `lease-restatement.yaml`, and cases with subscribed capital unpaid
  and dividends declared; the identity of R12 holds in each.
- **AC13** (R11, R24) — Unit tests: every convention of the table appears when it applies; every
  error has a JSON pointer; no boolean in the schema; two runs give identical output; every
  `default` destination applied to a given aggregate, and the default of R17, appears in
  `meta.defaults_applied` with pointer, destination and reason (R8).
- **AC14** (R12, R16) — At least one published worked example of the balance sheet and one of the
  income statement, re-derived from printed aggregates, match at their published precision
  (Decision 16).

### Acceptance criteria of amendment H (Draft)
Every new golden case compares exactly (tolerance 0). The worked figures below use the company
of the methodology page example (payables D 1,650,000, of which financial debt 900,000 with
550,000 beyond one year, shareholder loans 100,000 with 50,000 beyond one year, trade 500,000;
cash 240,000; C.III 60,000; derivative liabilities 10,000 treated `financial_liability`; B.III
150,000 `non_operating`; functional net financial position 710,000, current 100,000,
non-current 610,000; invested capital 1,460,000; total funds invested 1,610,000). They are
re-derived by hand here and SHALL be confirmed by `scripts/reference_statements.py`, extended
from this amendment before the engine code (test first).

- **AC15** (R25, R26, R27) — Golden `adjustment-intercompany-financing.yaml`: the example with
  `payables.to_parents` 120,000 and one `intercompany_financing` entry (counterparty `parents`,
  `beyond_one_year`, 80,000) gives operating working capital 760,000 (680,000 + 80,000), invested
  capital 1,540,000, net financial position 790,000 (current 100,000, non-current 690,000),
  `position.gross_debt` 1,080,000, total funds invested = total sources = 1,690,000; one
  composition component with `source_pointer` `/adjustments/0/amount`; the check
  `intercompany_financing_within_group_payables` `reconciled`. A second year with the entry
  `within_one_year` puts it in `current`.
- **AC16** (R26) — Golden error cases, `FM-E026`: the amount above what remains of the named line
  (two entries on `parents` summing to 130,000 against 120,000), and above the remainder of
  payables D; each names both pointers. The same input without `payables.to_parents` passes and
  reports the check `not_checked` with the convention. `FM-E001`: `counterparty` missing,
  `maturity` missing, a negative amount (`sign`), a negative `payables.to_parents` (`sign`), the
  kind on a reclassified year; `FM-E026`: `payables.to_parents` above `payables.total`.
- **AC17** (R26, R34) — Property (random valid inputs of the reference test): an
  `intercompany_financing` entry of amount x raises the functional total and gross debt by x,
  lowers operating working capital by x, and leaves `total_funds_invested` − sources at zero;
  every golden case of the method on `origin/main` gives the same value, checks, `not_computed`
  entries and defaults (they have no such entry and no new line).
- **AC18** (R28) — Golden `non-recurring-exchange-loss.yaml`: the income statement of the
  methodology page (C17-bis −1,000) with a `non_recurring` entry of C17-bis −600 gives
  `non_recurring_result` −600, `financing_result` −60,400 (C17-bis core −400), the same
  `profit_before_financing_and_taxes` (275,000), `profit_before_tax` 214,000 and `net_income`
  150,000 (item 21) as without it; the explain step says "part of a net exchange loss". A
  positive entry of 400 on a C17-bis of +1,000 still behaves as today.
- **AC19** (R28) — Golden error cases, `FM-E026`: +600 on C17-bis −1,000 (opposite sign);
  −1,500 on C17-bis −1,000 (larger than its size); −700 after an earlier entry of −600 on the
  same C17-bis (larger than what remains). `FM-E001` `sign`: −600 on `services` (B7).
- **AC20** (R29, R30, R32) — Golden `esma-view.yaml`, the example with
  `net_financial_position_views` `["esma"]`: A 240,000; B 0; C 60,000; D 300,000; G 400,000
  (financial debt 350,000 + shareholder loans 50,000 within one year); H 100,000; K 0; L 610,000
  (financial debt 550,000 + shareholder loans 50,000 beyond one year + derivative liabilities
  10,000, placed as proposed in Open question 6); M 710,000; E, F, I, J null and `not_applicable`; the reconciliation
  has no line and `start` = `end` = 710,000.
- **AC21** (R30, R32) — Golden `esma-view-reconciling-items.yaml`, the same company with an
  `operating_cash` entry of 40,000, B.III treated `financial_asset` and shareholder loans treated
  `quasi_equity`: functional total 500,000 (900,000 − 200,000 − 60,000 − 150,000 + 10,000);
  ESMA M 710,000; reconciliation lines −40,000 (operating cash), +150,000 (B.III),
  +100,000 (shareholder loans), end 710,000. A third case adds an `intercompany_financing` entry
  (AC15) and a `non_current_trade_payables` entry of 30,000: the first is in G or L by its
  maturity in both views, the second in K, and neither is a reconciling item.
- **AC22** (R31) — Golden cases: without `payables.financial_debt.beyond_one_year`, G, H and L are
  not computed with that pointer while A to D and M are computed; with derivative liabilities
  given and their treatment missing, L and M are `choice_required`, while with shareholder loans
  given and their treatment missing G, L and M are computed (the functional total and the
  reconciliation are not); a reclassified
  year with `esma` requested gives `esma_view` null, `not_applicable`; `esma` not requested gives
  no field and no `not_computed` entry (the two reclassified golden files that count
  `not_computed` are unchanged). `FM-E001`: an unknown view (`enum`), a repeated view
  (`duplicate`).
- **AC23** (R32, R33) — Properties: M = H + L; D = A + B + C; H = G − D; L = I + J + K whenever
  I and J are computed, otherwise L − K = the non-current financial debt of Appendix D; `start`
  + Σ `lines` = `end`; the functional block is identical with and without `esma` requested.
  Unit test: every convention of R33 appears when it applies.
- **AC24** (R34) — `scripts/schema_snapshots.py` reports the change of `v3.json` and
  `v3.output.json` as additive (after Open question 2 is decided); `schemas/index.json` keeps
  `current` 3; every existing golden case of the method passes unchanged.

## Interfaces
- **Method id:** `statements.reorganise` version 1, new, preview, listed under `"0005"` in
  `specs/method-evidence.yaml`.
- **Input:** `years`: list, oldest first, of `{label?, date?, statutory? | reclassified?,
  treatment_overrides?}`, with `statutory = {layout?, balance_sheet?, income_statement?}`;
  `treatments` (once): one destination per aggregate of R9, and optionally
  `write_downs_of_receivables` (`operating` by default after E3, or `investing`; R17) and
  `write_downs_of_fixed_assets` (`operating` by default, or `investing`; P1);
  `adjustments` (once):
  `{kind, label, reason, amounts: [one per year or null], ...}`.
- **Output:** per year, the blocks of Appendix B, `net_financial_position` with composition and
  current and non-current parts, `non_operating_assets`, `debt_like_items`, `quasi_equity_items`,
  `current_non_current`, the reconciliations, the assignments and adjustments applied, and
  `not_computed`; once, `changes` per pair of consecutive entries.
- **Schema changes:** (E1, E2 of 2026-11-09: the second pull request adds `external_costs` and
  `other_charges_below_ebitda` to the reclassified income statement, as defined there.) Additive:
  one new method, `schemas/statements.reorganise/v1.json`, one entry
  in `schemas/index.json`. No existing method, golden case or number changes. Under D4 the
  second pull request adds `external_costs` and `other_charges_below_ebitda` to the reclassified
  income statement of version 1, an additive change before the first release.
- **Building blocks reused:** `ratios::NetFinancialPosition`, `NfpItem`; `tv::Line`; the
  debt-like item type and `MeasurementBasis` of SPEC-0001 (#44, Decision 21); field names of
  `FreeCashFlowLines` and of the SPEC-0007 inputs; `Explain`; `crate::num`; the registry.
- **Errors:** `FM-E001`, `FM-E008`, `FM-E009`, `FM-E012` reused; new `FM-E026`, documented in
  `docs/en/reference/errors.md`.
- **Theme:** new commit scope `statements` in `docs/en/project/conventions.md`.
- **Amendment H (Draft).** Commit scope `statements` (existing; the spec itself uses `specs`).
  - Input, additive: `payables.to_subsidiaries`, `to_associates`, `to_parents`,
    `to_sister_companies` (R25); adjustment kind `intercompany_financing` with `counterparty`
    and `maturity` (R26); root `net_financial_position_views` (R29). Each new field derives
    `JsonSchema` with a doc comment stating its unit or its values, and
    `deny_unknown_fields` holds.
  - Input, domain widened: `amount` of `non_recurring` with `aggregate`
    `exchange_gains_and_losses` is signed (R28); its doc comment changes, the pattern already
    admits a sign.
  - Output, additive: `.../net_financial_position/esma_view` (R30 to R32), present only on
    request; a new value of the destination reported for an `intercompany_financing` entry.
  - Errors: no new code. `FM-E001` (`sign`, `missing`, `enum`, `duplicate`), `FM-E026` (the
    adjustment exceeds or contradicts what remains in its source; an "of which" line above its
    total), `FM-E012` (the ESMA reconciliation, a defect). `docs/en/reference/errors.md` gains
    the new situations in the rows of the existing codes.
  - Method version: 3, unchanged (R34).
  - Building blocks reused: the adjustment machinery of R10 (what remains, checks), the
    composition of R13, `Maturity`, `NfpComponent`, the reconciliation shape of R19, `Explain`,
    `crate::num`.

## Documentation
- Methodology page `docs/en/methods/statements-reorganise.md`: the two forms, best-effort rules,
  Appendix A to C as tables, the write-down rule, which output feeds which method (R20), an
  example from a filed abridged statement, "Verified against".
- The methodology page states the limitation of D6 (payables D.8 to D.11 not separated).
- Concept page `docs/en/concepts/financial-statements.md`: from a filing or a few totals to
  `ratios.*`, `dcf.free_cash_flows` and the `dcf.fcff` bridge.
- `docs/en/reference/errors.md` (`FM-E026`); regenerated reference and schema; Italian editions;
  glossary entries; Python helper `python/fairmark/statements.py`; release note fragments for
  #35 and #36.
- Amendment H (Draft), on approval: on the methodology page, the limitation "Payables to group
  companies" (D6) is replaced by the `intercompany_financing` adjustment and its new lines; the
  limitation "Exchange differences" (E7, issue #251) is replaced by the signed C17-bis rule; the
  sentence "For an ESMA view (rows A to M) see the roadmap" of "Against the ESMA table" (P4) is
  replaced by the ESMA view, its table of lines, Appendix D and the reconciliation, with the
  limits that remain (B zero, E and F, I and J not separated, hedging derivatives within C.III).
  Rows of the adjustments, inputs, outputs, conventions and errors tables; one example per
  issue; "Verified against" lists the new golden cases. Glossary entries for "net financial
  indebtedness" (indebitamento finanziario netto, ESMA and Consob) and the line names; Italian
  edition by the translator; one release note fragment per issue, with its Italian translation.

## Terminology and sources
"glossary" marks terms in `i18n/glossary.yaml`.

| Term | Identifier | Italian equivalent | Source | Status |
| --- | --- | --- | --- | --- |
| Operating profit | `operating_profit` | reddito operativo della gestione caratteristica (margine operativo netto, MON) | IFRS 18 paragraph 69(a) (V32); Italian textbooks (V33) | verified |
| Profit before financing and income taxes | `profit_before_financing_and_taxes` | reddito operativo aziendale (EBIT nella prassi italiana) | IFRS 18 (V32); Italian textbooks (V33) | verified; IFRS 18 paragraph to verify |
| Investing result (accessory area) | `investing_result` | risultato della gestione accessoria (extra-caratteristica) | IFRS 18 investing category, paragraphs 53(a), 54(a) (V32); V33 | verified for equity-accounted investments; other items to verify |
| Financing result | `financing_result` | risultato della gestione finanziaria | IFRS 18 financing category (V32) | paragraphs to verify |
| EBITDA | `ebitda` | margine operativo lordo (MOL) | Banca d'Italia (V30); EBA/GL/2020/06 Annex 3 (V23) | verified |
| Value of production; value added | `value_of_production`, `value_added` | valore della produzione; valore aggiunto | Art. 2425 A; V33 | to verify |
| Invested capital; total funds invested | `invested_capital`, `total_funds_invested` | capitale investito netto; keep English | Koller et al. (V25); SPEC-0007 | glossary for the first; to verify |
| Operating working capital | `operating_working_capital` | capitale circolante netto operativo | Koller et al. (V25) | to verify |
| Net financial position | `net_financial_position` | posizione finanziaria netta (PFN); "indebitamento finanziario netto" (ESMA, Consob) | SPEC-0007; V15 | glossary; verified |
| Non-operating assets; debt-like items | `non_operating_assets`, `debt_like_items` | as in SPEC-0001 | SPEC-0001 | glossary |
| Quasi-equity | `quasi_equity_items` | keep English | Bank practice (V28) | to verify |
| Employee severance indemnity | `employee_severance_indemnity` | trattamento di fine rapporto (TFR) | IAS 19 (V22) | to verify |
| Non-recurring items | `non_recurring_result` | componenti non ricorrenti | Art. 2427 n. 13 (V9); OIC 12 (V12) | verified |
| Write-downs | `write_downs` | svalutazioni | Art. 2425 B10, D19; OIC 12 (V12) | verified |

## Sources
Every source used by `statements.reorganise` (ADR 0018). The methodology page carries one line
naming the principal references and links here; the evidence of each case is in the `source`
field of the golden cases in `tests/golden/statements.reorganise/`. The detail and status of
each item are in "Sources verified (2026-11-08)" and "Sources to verify" below, by V number.

| Source | Edition, section | Supports | Status |
| --- | --- | --- | --- |
| Civil Code | art. 2423-ter (V2), 2424 (V3), 2425 (V5) | statutory layouts and comparatives; Appendix A | to verify (sources to verify, item 1 and 2) |
| Civil Code | art. 2435-bis (V7), 2435-ter (V8) | abridged layout and micro-entities | verified |
| Civil Code | art. 2427, paragraph 1, n. 13 (V9, part) | items of exceptional size or incidence | verified |
| IFRS 18 *Presentation and Disclosure in Financial Statements* (effective 2027) (V32) | paragraph 69(a), "operating profit or loss"; "profit or loss before financing and income taxes"; paragraphs 53(a), 54(a), equity-accounted investments in the investing category | subtotals of the income statement | verified; other paragraph numbers to verify |
| Banca d'Italia, financial stability analysis of firms (V30) | publication and page to verify | use of MOL and EBITDA, not defined there; the definition of EBITDA is Decision 8 | verified in part |
| EBA/GL/2020/06 (V23) | Annex 3 | EBITDA among the metrics for credit granting, not defined there | verified |
| OIC 12 (V12) | revised December 2016 after D.Lgs. 139/2015 | presentation of the statements; leases and the financial method; own shares deducted from equity from 2016 | verified; paragraph numbers to verify |
| ESMA32-382-1138 and Consob, Richiamo di attenzione n. 5/21 (V15) | guideline 39, paragraphs 175 to 186 (leases in financial debt, paragraph 180) | net financial indebtedness; where Fairmark differs, the page section "Against the ESMA table" | verified |
| Koller, Goedhart, Wessels, *Valuation* (V25) | "Reorganizing the financial statements"; edition to verify | the operating and financing reorganisation | to verify (edition) |
| ESMA32-382-1138 (V15), for amendment H3 | guideline 39, paragraphs 175 to 180: the table of net financial indebtedness, lines A to M, and its notes (leases in financial debt, paragraph 180, P3) | Appendix D; R30 to R32 | the document is verified (V15); the wording of each line and its note, as used in Appendix D, is to verify against the published text before the golden cases of AC20 to AC22 are written: this revision could not open it |
| Consob, Richiamo di attenzione n. 5/21 (V15), for amendment H3 | the whole notice: application of the ESMA guidelines in Italy, "indebitamento finanziario netto" | the Italian term; the ESMA table as the reference presentation | verified as a source (V15); date and section to verify |
| Civil Code art. 2424, liabilities D (V3), for amendment H1 | D.9 to D.11-bis, payables to subsidiaries, associates, parents and companies under the control of the parents, as amended by D.Lgs. 139/2015 | R25; Open question 1 | to verify (V3 is already to verify, item 2) |
| Civil Code art. 2425, C17-bis (V5), for amendment H2 | exchange gains and losses as one net line | R28 | to verify (item 2) |
| This spec, SPEC-0007, SPEC-0001 | decisions 1 to 18; the maintainer's decisions D1 to D6 of 2026-11-08 and E1 to E7, P1 to P5 of 2026-11-09; SPEC-0007 (net financial position); SPEC-0001 Decision 21 (bridge items and `MeasurementBasis`) | every number and identifier | approved |

## Sources verified (2026-11-08)
Recorded as verified by the coordinator on 2026-11-08; numbers not stated are still to verify.

- **V7, V29** Civil Code art. 2435-bis and D.Lgs. 125/2024 (thresholds of the abridged layout).
- **V8** Civil Code art. 2435-ter (micro-entities).
- **V9** (part) Art. 2427, paragraph 1, n. 13 (items of exceptional size or incidence).
- **V12** OIC 12, revised December 2016 after D.Lgs. 139/2015: former extraordinary items by
  nature in A5 and B14; gains from debt restructuring in C16 d; D18 and D19 for financial assets.
- **V15** ESMA32-382-1138, guideline 39; Consob, Richiamo di attenzione n. 5/21.
- **V23** EBA/GL/2020/06, Annex 3: metrics for credit granting and monitoring (for firms, EBITDA,
  debt to equity, debt service coverage).
- **V30** Banca d'Italia, financial stability analysis of firms: leverage = financial debt /
  (financial debt + equity); financial charges / MOL; financial debt / MOL.
- **V31** Ministry of Justice, decreto dirigenziale of 23 April 2026 (practical test of the
  negotiated settlement; replaces the decree of 21 March 2023).
- **V32** IFRS 18 *Presentation and Disclosure in Financial Statements* (effective 2027):
  required subtotals "operating profit or loss" (paragraph 69(a); operating category as the
  residual) and "profit or loss before financing and income taxes"; equity-accounted
  investments in the investing category (paragraphs 53(a), 54(a)); returns from investments and
  from cash in investing; in IFRS 18 practice, impairment of trade receivables is operating and
  impairment of investments (for example bonds) is investing. Other paragraph numbers to verify.
- **V33** Italian textbooks, Modugno, Trieste: MOL, minus depreciation, amortisation and
  provisions, gives the reddito operativo; ± non-operating components (dividends, interest income
  on loans granted, revaluations and write-downs of financial assets) gives the EBIT, which "does
  not correspond to the margine operativo netto". Title, edition and page to complete.

## Sources to verify
None of these blocks the arithmetic: Appendices A to C and decisions 1 to 18 define every
number, and the identifiers are fixed by this approved spec. The column "Blocks" names the only
tasks of `tasks.md` that wait for a source; every other item must be verified before the
methodology page and the glossary entries are final (task T39), and cannot block a merge before
that.

| # | Source | Supports | Blocks |
| --- | --- | --- | --- |
| 1 | **V1** Art. 2423 (euro units, rounding differences); **V2** Art. 2423-ter (comparatives) | R2, R3 conventions | nothing |
| 2 | **V3, V5** Art. 2424 and 2425: the aggregates of Appendix A, the signs of A2, A3, B11 | Appendix A; Decision 3 | nothing |
| 3 | **V9** Art. 2427 n. 19-bis and n. 22, and which disclosures abridged filers give; **V10** Art. 2467 | shareholder loans, leases | nothing |
| 4 | **V12** OIC 12 paragraph numbers; **V13** OIC 10 (cash); **V14** OIC 18, 19, 31 | citations on the methodology page | nothing |
| 5 | **V17** ESMA/2015/1415 (APM); **V18** Consob DEM/6064293 | citations | nothing |
| 6 | **V19** Directive 2013/34/EU Annex III (English names); **V21** IFRS 16; **V22** IAS 19 | terminology; R21 | nothing |
| 7 | **V24** Eurostat SBS definitions; **V25** Koller et al., 7th edition; **V26** CFA Institute | terminology (value added, invested capital, operating working capital) | nothing |
| 8 | **V27** Italian textbooks with worked examples, edition and page to be named by the maintainer (candidates: Ferrero, Dezzani, Pisoni, Puddu; Caramiello, Di Lazzaro, Fiori; Teodori) | AC14; golden sources (Decision 16) | **T34** (published worked examples, AC14) |
| 9 | **V28** Bank reclassification schemes (Centrale dei Bilanci, now Cerved) | term "quasi-equity" | nothing |
| 10 | **V30** (part) The Banca d'Italia publication and page | citations | nothing |
| 11 | IFRS 18 paragraph numbers still marked "to verify" in "Terminology and sources" (V32) | terminology | nothing |

Golden sources (Decision 16), all independent of the implementation: the exact decimal
reference script `scripts/reference_statements.py`, 50 significant digits, written from
Appendices A to C and the requirements without reading the Rust code (tasks T3, T20, T32); at
least one published worked example of the balance sheet and one of the income statement, named
by the maintainer (V27, task T34); and at least one anonymised practitioner case provided by the
maintainer (task T35, which waits for that case). T34 and T35 block only the completion of the
third implementation pull request and the numerical audit (T41), not the first two.

## Decisions (maintainer, 2026-11-08)
Approved by the maintainer on 2026-11-08: decisions 1 to 18, all of them. Decisions 1 to 3 and
12 to 16 were first taken under the maintainer's delegation of 2026-11-08 (decide as a bank
credit analyst and an asset management analyst would, aligned with CFA, IFRS and EBA practice)
and were confirmed by the maintainer with the approval of the spec; the others he took or
approved directly.

1. One method, `statements.reorganise`; revision 5 adds the reclassified form to the same tool.
2. Checks are exact, with no tolerance.
3. Inputs as presented in the statutory layouts (B11 positive is a decrease).
4. Payables D: the financial debt and shareholder loans parts are needed for the net financial
   position; under revision 5, when missing, the outputs that need them are not computed and
   listed.
5. Provisions B and the TFR: default `operating_provision`, never in the net financial position;
   `debt_like` by adjustment with a reason; the derivative part of B needs a treatment.
6. Shareholder loans: treatment `financial_debt` or `quasi_equity`, or a split.
7. A5 and B14 core by default; normalisations by labelled adjustments.
8. EBITDA: B10, B12, B13 below it; a grouped B10 a to c is depreciation and amortisation.
9. Leases: optional financial-method adjustment, no deferred taxes.
10. B.III: treatment needed when given and not zero.
11. Net financial position: SPEC-0007 structure; all cash inside; operating cash by adjustment.
12. The `current_non_current` block is kept for SPEC-0007.
13. `cost_of_sales` is not returned.
14. Subscribed capital unpaid deducted from equity; dividends declared by adjustment.
15. Bridge items at carrying amount with `MeasurementBasis`.
16. Golden sources: reference script, published examples, anonymised practitioner cases.
17. (Amended by E3 of 2026-11-09: the default of B10 d is `operating`, below EBITDA; `investing`
    stays selectable; D18, D19 and B10 c are unchanged.) Write-downs and revaluations (decided
    by the maintainer on 2026-11-08): they are
    extra-characteristic, not operating. D18 and D19 (financial assets), B10 c (fixed assets)
    and B10 d (current receivables) go to the investing (extra-characteristic) area by default,
    below `operating_profit` and above `profit_before_financing_and_taxes`. Reasoning: a
    write-down or revaluation measures a change in the value of an asset, not the result of the
    period's core operations; keeping all of them out of `operating_profit` gives one rule,
    consistent across the statutory items. For B10 d the analyst may choose the optional treatment
    `operating`, stated once for the call, which reflects the IFRS 18 practice that impairment of
    trade receivables is operating (V32); the default is the maintainer's. EBITDA is unaffected
    either way, because every write-down stays below it. The `core_write_down` adjustment of
    revision 5 is withdrawn.
18. Resolved by revision 5 (IFRS 18, V32; Italian textbooks, V33): `operating_profit` feeds the
    free cash flows and ROI on invested capital, because non-operating assets enter the bridge
    at their value and are excluded from invested capital; `profit_before_financing_and_taxes`
    feeds the interest covers (and ROA on total assets).

## Open questions
Revision 5: none, every question was decided on 2026-11-08 (see "Decisions").

Amendment H of 2026-12-19, for the maintainer (each has a proposal; none is left to the
implementer):

1. **Lines of payables to group companies (H1).** The decisions D6 and of 2026-12-19 name "D.8 to
   D.11". In art. 2424 as amended by D.Lgs. 139/2015, D.8 is "debiti rappresentati da titoli di
   credito" (bills payable) and the group lines are D.9 (subsidiaries), D.10 (associates), D.11
   (parents) and D.11-bis (companies under the control of the parents). Proposal: the four group
   lines only, as R25 states; D.8 stays in the remainder of payables D (a bill that is financing
   can be given within `financial_debt`). The numbering is to verify against the published
   article.
2. **Schema snapshot check for a new adjustment kind (H1, R34).** `scripts/schema_snapshots.py`
   compares the `oneOf` of `Adjustment` by length and position, so one more member is reported
   as breaking, although `releases.md` makes a value added to an input enumeration additive.
   Proposal: in the implementation pull request, teach the check that a `oneOf` whose members
   are objects tagged by the same `const` property is an enumeration of those tags (member
   added: additive; removed or retyped: breaking), with its tests; small-tier tooling change.
   Alternative: version 4 of the method, with a migration note, for an additive change.
3. **Target of intercompany financing (H1).** Proposal: gross debt (`position.gross_debt`), like
   shareholder loans treated as `financial_debt`, so that `debt_to_equity` of
   `ratios.capital_structure` includes it. Alternative: another financial liability in
   `other_items`, like `non_current_trade_payables`; the total is the same, the gross debt is not.
4. **How the ESMA view is requested (H3).** Proposal: on request only, through
   `net_financial_position_views`, so that existing results, and the `not_computed` counts of the
   two reclassified golden files, do not change, and no default is listed. Alternative: always
   returned; then those two files gain one `not_applicable` entry and need the maintainer's
   approval of the golden change.
5. **Lines E and F, I and J (H3).** The statutory aggregates do not separate the current portion
   of non-current debt (E from F) nor the bonds D.1 and D.2 (J from I). Proposal: null and
   `not_applicable`, sums computed (R31). Alternative: two optional "of which" inputs on
   `payables.financial_debt` (`current_portion_of_non_current`, `bonds`), additive, that fill
   them when given.
6. **Placement in the ESMA table of items Fairmark already places (H3).** Proposals, each to
   verify against the notes of the ESMA table: derivative liabilities treated
   `financial_liability` in I (non-current, D3); accrued interest moved by `accrued_interest` in
   E (current); lease liabilities in G and L by `liability_current` (paragraph 180, P3);
   shareholder loans in the table whatever their treatment (financial debt by their legal form),
   so `quasi_equity` is a reconciling item; tax instalments and other debt-like items outside
   the table (not in K). If the notes place overdue or instalment tax payables in K, they become
   a reconciling item instead.
7. **Line B and C.III (H3).** Proposal: line B zero and C.IV in line A, C.III in line C in full,
   both stated; hedging derivative assets within C.III cannot be taken out because the input
   does not give them. Alternative: an optional "of which" input for cash equivalents and for
   hedging derivative assets within C.III.
8. **Sign of a non-recurring C17-bis part (H2).** As decided, the part has the sign of the net
   C17-bis. A one-off loss inside a net gain (gross gains 50, ordinary losses 0, one-off loss 40,
   net +10) cannot be moved, because it is larger than and opposite to the net line. Proposal:
   keep the decision; the methodology page states this limit. Alternative: accept a part of
   either sign when C17-bis is given by its gains and losses separately, a richer input outside
   these issues.
9. **Published example for the ESMA view (H3, Constitution VI).** Besides the reference script,
   a golden case should re-derive a published ESMA table from the filed statements of the same
   company. Proposal: the maintainer names one Italian issuer's prospectus or annual report with
   the table and its statutory (OIC) accounts; until then AC20 to AC22 rest on the reference
   script and the figures re-derived by hand in this spec. No such document is cited here,
   because none could be verified from this environment.

Not verified in this revision: the comments of issues #245, #251 and #267 could not be read from
the environment where this amendment was written (no shell access); the amendment follows the
maintainer's decisions of 2026-12-19 as briefed. The maintainer is asked to confirm that no
comment changes them.

## Appendix A — Statutory aggregates and their destinations
Choice: **F** fixed; **D** default, reported, changed by an adjustment; **R** treatment needed
when given and not zero. "NFP": component of the net financial position.

### A.1 Balance sheet (art. 2424; abridged art. 2435-bis)

| Reference | Identifier | Destination | Choice | Adjustments | Current / non-current |
| --- | --- | --- | --- | --- | --- |
| Assets A | `subscribed_capital_unpaid` (or "of which" of C.II); zero when not given (D1) | deducted from equity | F | none | deducted |
| B.I | `intangible_assets` (gross and accumulated optional) | operating fixed assets | D | `non_operating_asset` | non-current |
| B.II | `tangible_assets` (gross and accumulated optional) | operating fixed assets | D | `non_operating_asset`, `lease` | non-current |
| B.III | `financial_fixed_assets` | operating, non-operating, or NFP financial asset | R | none | non-current |
| C.I | `inventories` | operating working capital | F | none | current |
| C.II | `receivables` (beyond one year; trade optional) | operating working capital | D | `financial_receivable`, `non_operating_asset` | statutory split |
| C.III | `current_financial_assets` | NFP other financial asset | D | `non_operating_asset` | current |
| C.IV | `cash` | NFP cash | D | `operating_cash` | current |
| Assets D | `prepayments_and_accrued_income` (or "of which" of C.II) | operating working capital | D | `lease` (prepayment) | current, or part given |
| Liabilities A | `equity` (total or Roman numerals; A.IX) | equity | F | `dividends_declared`, `lease` | equity |
| B, other | `provisions` | operating provision | D | `debt_like_provision` | non-current, or part given |
| B, derivatives | `provisions.of_which_derivative_liabilities`; none when not given (D2, D3) | NFP other financial liability, or operating provision | R | none | non-current (D3) |
| C | `employee_severance_indemnity` | operating provision | D | `debt_like_provision` | non-current, or part given |
| D, financial debt | `payables.financial_debt` (beyond one year) | NFP gross debt | F | none | its split |
| D, shareholder loans | `payables.shareholder_loans` (beyond one year) | NFP gross debt, or quasi-equity | R | none | its split |
| D, remainder | `payables` less the parts above (trade optional) | operating working capital | D | `tax_instalments`, `non_current_trade_payables` | statutory split |
| E | `accruals_and_deferred_income` (or "of which" of D) | operating working capital | D | `accrued_interest` | current, or part given |

### A.2 Income statement (art. 2425; groupings of art. 2435-bis)

| Reference | Identifier | Layer | Choice | Adjustments |
| --- | --- | --- | --- | --- |
| A1 | `revenue` | value of production | F | `non_recurring` |
| A2, A3 | `change_in_product_inventories` | value of production | F | none |
| A4 | `own_work_capitalised` | value of production | F | none |
| A5 | `other_revenue_and_income` | value of production | D | `investing`, `non_recurring` |
| B6, B11 | `purchases`, `change_in_raw_material_inventories` | external costs (`materials_consumed`) | F | `non_recurring` (B6) |
| B7, B8 | `services`, `use_of_third_party_assets` | external costs | F | `non_recurring`; `lease` (B8) |
| B9 | `personnel_costs` | below value added | F | `non_recurring`; `interest_cost` of a debt-like employee severance indemnity (P2) |
| B10 a, b (and c when grouped) | `depreciation_and_amortisation` | below EBITDA | F | `non_recurring` |
| B10 c | `write_downs_of_fixed_assets` | below EBITDA with depreciation and amortisation (P1 of 2026-11-09); investing result with the treatment `investing` | D | `non_recurring` |
| B10 d | `write_downs_of_receivables` | below EBITDA in `other_charges_below_ebitda` (E3 of 2026-11-09); investing result with the treatment `investing` | D | `non_recurring` |
| B12, B13 | `provisions_for_risks`, `other_provisions` | below EBITDA | F | `non_recurring` |
| B14 | `other_operating_expenses` | external costs | D | `investing`, `non_recurring` |
| C15 | `income_from_equity_investments` | investing result; `income_from_operating_investments` when B.III is given, not zero and wholly `operating` (P2) | follows B.III | `non_recurring` |
| C16 | `other_financial_income` | investing result | F | `non_recurring` |
| C17, C17-bis | `interest_and_other_financial_charges`, `exchange_gains_and_losses` | financing result | F | `non_recurring`; `lease` (C17) |
| D18, D19 | `revaluations_of_financial_assets`, `write_downs_of_financial_assets` | investing result | F | none |
| 20, 21 | `income_taxes`, `profit_or_loss_for_the_year` | taxes as given; check | F | none |

## Appendix B — Reorganised structures (outputs, and inputs of the reclassified form)

### B.1 Balance sheet
- `operating_fixed_assets` = B.I + B.II + B.III (operating) − non-operating parts + lease assets.
- `operating_working_capital` = C.I + C.II (operating) + assets D + operating cash − payables D
  (operating) − E (operating) (signed); `trade_working_capital` = trade receivables + inventories − trade
  payables, when given.
- `operating_provisions` = B and C treated as operating provisions.
- `invested_capital` = `operating_fixed_assets` + `operating_working_capital` −
  `operating_provisions` (signed).
- `non_operating_assets` = B.III (non-operating) + parts moved by `non_operating_asset`.
- `total_funds_invested` = `invested_capital` + Σ `non_operating_assets` (signed).
- `equity` = liabilities A − subscribed capital unpaid − dividends declared ± lease effect
  (signed).
- `net_financial_position` = gross debt − cash + Σ other items (SPEC-0007, signed);
  `excess_cash` = C.IV − operating cash.
- Sources (`total_sources`) = `equity` + Σ `quasi_equity_items` + `net_financial_position` +
  Σ `debt_like_items` (signed); `total_funds_invested` = sources.

### B.2 Income statement
- `value_of_production` = A1 + A2 + A3 + A4 + A5 (core).
- `external_costs` = B6 + B7 + B8 + B11 + B14, each core (net of moved parts; B8 also net of lease
  payments) (signed) (E1).
- `value_added` = `value_of_production` − `external_costs` (signed).
- `ebitda` = `value_added` − B9 (signed).
- `depreciation_and_amortisation` = B10 a, b (+ B10 c when operating, P1) + lease depreciation;
  in the reclassified form, the amount as given, which includes B10 c when operating.
- `other_charges_below_ebitda` = B12 + B13 (+ B10 d when operating), each core (E2).
- `income_from_operating_investments` = C15 when B.III is given, not zero and wholly
  `operating` for the year; zero otherwise (P2).
- `operating_profit` = `ebitda` − `depreciation_and_amortisation` − `other_charges_below_ebitda`
  + `income_from_operating_investments` (signed).
- `investing_result` = A5 (investing) − B14 (investing) + C15 (unless operating) + C16 + D18 −
  D19 − B10 c and − B10 d (each only with the treatment `investing`) (signed).
- `profit_before_financing_and_taxes` = `operating_profit` + `investing_result`.
- `non_recurring_result` = Σ non-recurring income − Σ non-recurring expense.
- `financing_result` = C17-bis − C17 − the interest cost of a debt-like employee severance
  indemnity, when given (P2) (signed); `interest_and_other_financial_charges` = C17 + lease
  interest, without the interest cost.
- `profit_before_tax` = `profit_before_financing_and_taxes` + `non_recurring_result` +
  `financing_result` (signed); equals A − B ± C ± D.
- Statutory totals given as inputs are signed (D5): equity, A, B, A − B, C, D.
- `net_income` = `profit_before_tax` − `income_taxes`; equals item 21.
- Lease adjustment: B8 less the lease payments; depreciation added; interest added to C17.

## Appendix C — Adjustment kinds
Each adjustment is stated once: `kind`, `label`, `reason`, the fields listed and `amounts`, one
entry per year (null where it does not apply; for `lease`, its amount fields).

| Kind | Source | Target | Fields |
| --- | --- | --- | --- |
| `non_operating_asset` | B.I, B.II, C.II or C.III | non-operating assets | aggregate |
| `financial_receivable` | C.II | NFP other financial asset | maturity |
| `operating_cash` | NFP cash | operating working capital | none |
| `accrued_interest` | E | NFP other financial liability | none |
| `tax_instalments` | payables D (remainder) | debt-like items | maturity |
| `non_current_trade_payables` | payables D (remainder) | NFP other financial liability | none |
| `debt_like_provision` | B or C (operating provision) | debt-like items | aggregate |
| `dividends_declared` | equity | debt-like items | none |
| `lease` | double entry (R21) | operating fixed assets, NFP, equity; B8, B10, C17 | asset, liability with current part, prepayment, payments, depreciation, interest |
| `investing` | A5, B14 | investing result | aggregate; optional related non-operating asset |
| `non_recurring` | any income statement aggregate except D18, D19 | non-recurring result | aggregate; signed amount for C17-bis (H2, proposed) |
| `intercompany_financing` (H1, proposed) | payables D (remainder), within the named line D.9, D.10, D.11 or D.11-bis | NFP gross debt | counterparty, maturity |

## Appendix D — ESMA view of the net financial position (amendment H3, Draft)
Lines of ESMA32-382-1138, guideline 39 (wording to verify, see Sources), and the inputs of a
statutory year that fill them. "Current" and "non-current" are the parts of R13 (within or
beyond the next financial year). Each item is placed by the same treatments and adjustments
as the functional view; the last column says how it differs from that view.

| Line | Field | Content | Against the functional view |
| --- | --- | --- | --- |
| A | `cash` | C.IV in full | operating cash is in A: reconciling item |
| B | `cash_equivalents` | zero (Open question 7) | none |
| C | `other_current_financial_assets` | C.III less the parts moved by `non_operating_asset`; `financial_receivable` entries `within_one_year` | same |
| D | `liquidity` | A + B + C | |
| E | `current_financial_debt` | not separable from F (Open question 5) | |
| F | `current_portion_of_non_current_financial_debt` | not separable from E | |
| G | `current_financial_indebtedness` | current parts of `financial_debt`, of `shareholder_loans` (whatever their treatment), of `intercompany_financing` entries and of `lease` liabilities (`liability_current`); `accrued_interest` entries | same, except shareholder loans treated `quasi_equity` |
| H | `net_current_financial_indebtedness` | G − D | |
| I | `non_current_financial_debt` | not separable from J (Open question 5) | |
| J | `debt_instruments` | not separable from I | |
| K | `non_current_trade_and_other_payables` | `non_current_trade_payables` entries | same |
| L | `non_current_financial_indebtedness` | non-current parts of the items of G; derivative liabilities treated `financial_liability` (D3; Open question 6); + K | same, except shareholder loans treated `quasi_equity` |
| M | `total_financial_indebtedness` | H + L | equals the functional total + the reconciliation lines of R32 |
| outside | none | B.III treated `financial_asset` (and its derivative assets, B.III.4); `financial_receivable` entries `beyond_one_year`; debt-like items | the first two are deducted by the functional view only: reconciling items; debt-like items are in neither view |
