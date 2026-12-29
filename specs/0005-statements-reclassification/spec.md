# SPEC-0005 — Financial statements: reorganising statutory or reclassified totals into an operating and financing view

| | |
| --- | --- |
| Status | Implementing — approved 2026-11-08, revision 5 (best-effort input, optional dates, reclassified input form, IFRS 18 subtotals); maintainer decisions 1 to 18 recorded below. Amendment H of 2026-12-19 (H1 to H3, R25 to R36, AC15 to AC26; issues #245, #251, #267): approved by the maintainer on 2026-12-19, implementing since 2026-12-19 (draft pull request #497); open points 6 and 9 left to the implementation phase. Amendment I of 2026-12-21 (R23 rewritten, R37 to R42, AC6 and AC14 amended, AC27 to AC34; issue #36; opens version 4): Approved 2026-12-21 by the maintainer (decisions in chat): decisions I1 to I4 and Open questions 12 to 15, all decided the same day. Amendment J of 2026-12-22 (R43 to R47, AC36 to AC41; issue #503; version 4, R42 items 1 to 4, 6 and 7 and AC32 amended by AC41): Approved 2026-12-22 by the maintainer (decisions in chat): Open questions 16 to 20 decided as recommended, and the two golden files of R47 item 7 authorised by name the same day, subject to the reference script confirming the figures; implementing since 2026-12-22 in pull request #525, ready for review. Amendment K of 2026-12-22 (R48 to R50, AC42 to AC47; issue #503; version 4): new scope approved by the maintainer in chat on 2026-12-22 for the same pull request; R48 items 2 and 3 and R50 item 3 confirmed, and Open question 21 decided (the trade parts), by the maintainer the same day. Amendment L of 2026-12-23 (R51 to R62, AC48 to AC58; issue #543; version 5): Approved by the maintainer on 2026-12-23 (decisions L1 to L5; Open questions 9 and 10 closed); implementing since 2026-12-23 in pull request #545; moved from version 4 in place to version 5 by the maintainer on 2026-12-24 (L6), version 4 never released. Promoted from preview to available by the maintainer on 2026-12-24 (issue #550, T41). No question of this spec is open |
| Milestone | M2 (release 0.1.0); epic #34; issues #35 and #36; amendment H: issues #245, #251 and #267; amendment I: issue #36 (version 4 shared with issue #503); amendment J: issue #503 (roadmap task #503, epic #34) |
| Owner | @salvo8519 |
| Formula basis | The corporate-finance reorganisation of the financial statements into operating, investing and financing items (Koller, Goedhart, Wessels, *Valuation*, "Reorganizing the financial statements"; CFA Institute curriculum), with the subtotals of IFRS 18 (operating profit; profit before financing and income taxes) and of Italian credit analysis (MOL, reddito operativo, EBIT; OIC 12; art. 2427 n. 13; Banca d'Italia; EBA/GL/2020/06), applied to the aggregates of the statutory layouts (art. 2424, 2425, abridged art. 2435-bis) or to totals already reclassified; net financial position in the SPEC-0007 structure with ESMA32-382-1138 as reference; verified against an exact decimal reference script, published worked examples and practitioner cases (Decision 16). Amendment H: the ESMA table of net financial indebtedness (ESMA32-382-1138, guideline 39, lines A to M; Consob, Richiamo di attenzione n. 5/21) and the lines D and C17-bis of art. 2424 and 2425, checked against the same reference script extended before the code and the worked figures of AC15 to AC21; a filed ESMA table from a published prospectus or annual report, to be named by the maintainer, as the published example. Amendment J: no new formula; the parts of a zero amount follow from R3 and R7, checked against the reference script extended first and the CNDCEC lines of the synthetic case of AC14 |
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

- **Amendment H of 2026-12-19 (approved by the maintainer on 2026-12-19; issues #245, #251
  and #267).** From the maintainer's decisions of 2026-12-19, which bind its scope:
  - **H1, intercompany financing (#245).** An additive adjustment kind `intercompany_financing`
    moves a stated amount of the payables to group companies into the gross debt of the net
    financial position, with its maturity; it is checked against its source line; it is
    reported in `explain` and in the conventions; no existing result changes. It removes the
    limitation of D6. Requirements R25 to R27, AC15 to AC17.
  - **H2, non-recurring exchange losses (#251).** The `non_recurring` adjustment of C17-bis
    carries a signed amount, so that a non-recurring exchange loss can be moved; it is checked
    against the sign and the size of C17-bis; reported; additive. It removes the limitation of
    E7. With the optional "of which" parts of C17-bis (exchange gains, exchange losses), a
    one-off loss inside a net gain can be moved too (maintainer decision of 2026-12-19).
    Requirements R28 and R35, AC18, AC19 and AC25.
  - **H3, ESMA view of the net financial position (#267).** The ESMA table of net financial
    indebtedness (ESMA32-382-1138, lines A to M; Consob, Richiamo di attenzione n. 5/21) beside
    the functional net financial position, with the reconciling items between the two; the
    functional view stays the default and the only one that feeds other methods. Lines that the
    statutory data cannot separate are returned as their sum, declared as not separable. An
    optional "of which hedging derivative assets" of C.III lets both views treat them correctly
    (maintainer decision of 2026-12-19). It delivers future extension 3 and replaces the pointer
    to the roadmap of P4. Requirements R29 to R33 and R36, AC20 to AC23 and AC26, Appendix D.
  - **Contract.** R34 and AC24: no method version bump; every input valid in version 3 gives the
    same value, the same checks, the same `not_computed` entries and the same defaults. The
    implementation pull request fixes `scripts/schema_snapshots.py`, with a test, so that a new
    member of a tagged `oneOf` is additive (orchestrator decision of 2026-12-19).
  - **Decisions of 2026-12-19 on the open points** (maintainer, through the coordinator, who
    also confirmed that the comments of #245, #251 and #267 match the decisions above): Open
    questions 1, 2, 3, 5, 7 (part b) and 8 are decided and applied in R25 to R36; 6 and 9 stay
    open for the implementation phase under the rule of R30 that no value depends on an
    unverified placement; 4 and 7 (part a) keep their proposals, still to be confirmed.

- **Amendment I of 2026-12-21 (issue #36). Approved 2026-12-21 by the maintainer (decisions in
  chat)**, in full: the four decisions below and, later the same day, the decisions I5 to I8 on
  Open questions 12 to 15.
  - **I1, the additions of the practice audit.** R23 includes the additions recommended by the
    practice audit of 2026-11-09 (section E.2; SPEC-0011, Open question 12): the changes between
    consecutive years of operating fixed assets, operating provisions and invested capital, and a
    check that the change of the funds invested equals the change of the sources, so that the
    free cash flow build-up (SPEC-0001) and the OIC 10 cash flow statement (SPEC-0011) are built
    from returned amounts, with no recomputation outside the engine. "Capital employed" in the
    decision maps to `invested_capital` (glossary: capitale investito) for the change returned,
    and to `total_funds_invested` for the check: only total funds invested equals the sources in
    each year (R12), because invested capital excludes non-operating assets. The audit's
    `implied_net_investment` is not added: R23 keeps "capital expenditure SHALL NOT be
    estimated", and SPEC-0011 derives the investment with its own conventions. Requirements R23
    (rewritten), R37 to R41.
  - **I2, version 4.** This amendment opens `statements.reorganise` version 4 (version 3 was
    released in 0.1.0-alpha.2). Issue #503 (a loan of zero without its maturity split, Open
    question 11) joins version 4 in a separate pull request. Requirement R42.
  - **I3, golden sources.** Golden cases may be synthetic examples re-derived from accredited
    sources (standing decision of the maintainer). T34 and T35 no longer wait for a published
    source (V27) or an anonymised practitioner case; Decision 16 and AC14 are amended
    accordingly (AC14 as amended, AC34).
  - **I4, messages.** Error and diagnostic texts are being unified by issue #402. This amendment
    defines no new message text: an output not computed takes the reason of its code, and the one
    new internal invariant (R39) is reported with `FM-E012` and the name of the relation.
  - **I5, Open question 12 (decided 2026-12-21).** The changes of non-operating assets,
    quasi-equity items and debt-like items are returned too, so that the check of the sources
    reads item by item (R37).
  - **I6, Open question 13 (decided 2026-12-21).** No detail of the net financial position
    (gross debt, cash, other items, current and non-current) and no change of trade working
    capital in this amendment.
  - **I7, Open question 14 (decided 2026-12-21).** An override or an adjustment present in one
    year of a pair only: the change is computed with its effect and the difference is declared in
    the convention K7; no new warning (R40 item 3).
  - **I8, Open question 15 (decided 2026-12-21; amended on 2026-12-22).** The synthetic examples
    of AC14 follow the structure of CNDCEC and Confindustria, "La relazione sulla gestione", June
    2018, pages 32 and 33 (income statement to MOL/EBITDA) and page 37 with its footnote on page
    38 (net financial position) (maintainer decision of 2026-12-22: no public worked example on
    the scheme of art. 2424 and 2425 exists; it replaces the Italian textbook of 2026-12-21); the
    figures are synthetic and declared so; Koller, Goedhart, Wessels, *Valuation* (V25) is cited
    for the operating and financing split, which that document does not give.
  - **Decisions and clarifications of 2026-12-21, during the implementation** (maintainer,
    through the coordinator): the checks of the pairs follow the shared order of SPEC-0013 R9,
    by pointer, so they come before the checks of the years (R39, AC30; decided on 2026-12-21,
    aligned to SPEC-0013 R9). Clarifications that change no decision: a year without a form
    gives changes of 0 for quasi-equity and debt-like items (AC28 item 3, R42 item 3); output
    fields carry no unit mark (Interfaces, SPEC-0014 R29); the two literal readings of K7 are
    stated under R41. Decided on 2026-12-21 (audit F2 of #519): a change whose subtraction
    leaves the decimal range is null and listed in `diagnostics.not_computed` with the reason
    code `out_of_range` already used by the engine (SPEC-0015 R14), and the rest of the result
    is returned; it is never `FM-E008`, so an input valid in version 3 is never refused by
    version 4 (R37 item 2, R38 item 4, AC35; R42 items 3 and 4 unchanged and now true).
  - **Decision of 2026-12-22 (maintainer, review of #519).** K7 names its two cases apart: an
    override given in both years with different values "differs between the two years"; an
    override given in one year only, or an adjustment that applies to one year only, "applies to
    one year only"; both parts when both occur, singular or plural by the number of items
    named (R41).

- **Amendment J of 2026-12-22 (issue #503; roadmap task #503 under epic #34). Approved by the
  maintainer on 2026-12-22.** It closes Open question 11, which the maintainer moved to #503 on
  2026-12-20 and which decision I2 placed in version 4.
  - **J1, the rule.** An amount with a maturity split that is given as zero needs no split: its
    part beyond one year is zero, because R3 (zero or more) and R7 (a part at most its
    aggregate) leave no other value, and its part within one year is zero too. The engine
    states it by a convention and computes every output that waited for the split, among them
    the current and non-current parts of the net financial position, instead of returning them
    as null (R43, R45, R46). A part beyond one year above a zero amount stays `FM-E026` under
    the existing relation of R7 (R44).
  - **J2, one rule for every split.** The rule applies alike to the nine maturity splits of the
    statutory input (R43; Open question 17), so that "a zero amount needs no split" has one
    meaning in the method (Constitution IX).
  - **J3, version 4.** The change goes into version 4, unreleased; version 3, released in
    0.1.0-alpha.2, keeps its behaviour, and no version 5 is opened (R47; Open question 16).
  - **J4, golden files.** Two golden files on `origin/main` change, each authorised by name by
    the maintainer on 2026-12-22 (R47 item 7; Open question 19):
    `synthetic-company-one-year.yaml`, its comment rewritten and the expected values `current` 0
    and `non_current` 500,000 added; `synthetic-oic10-two-years.yaml`, the expected count
    `not_computed` from 44 to 40 and, by a second authorisation the same day, the expected
    values of 2024 `current` 45,000 and `non_current` 560,000 added.

- **Amendment K of 2026-12-22 (issue #503, same pull request #525). New scope approved by the
  maintainer in chat on 2026-12-22.** The rule of amendment J for the "of which" parts of
  payables D.
  - **K1, the rule.** When payables D are given as zero and financial debt or shareholder loans
    are not given within them, each part not given is zero, with its parts within and beyond one
    year zero: the "of which" parts of D are zero or more (R3) and together at most D (R7,
    relation `payables_of_which`), so zero is their only value. The engine states it by a
    convention, never a default, and computes the net financial position (R48, R50).
  - **K2, errors and missing inputs unchanged.** A part given above zero within D given as zero
    stays `FM-E026` under `payables_of_which`; a D not zero without its parts leaves the outputs
    that need them not computed, `missing_input`, with the pointer of the part to give (R49).
  - **K3, version 4 and golden files.** The change goes into version 4, unreleased, as amendment
    J (R47). No golden file on `origin/main` changes: none gives receivables C.II or payables D
    as zero (search of 2026-12-22, R50 item 5).
  - **K4, decisions of the maintainer of 2026-12-22, after the first implementation.** R48 items
    2 and 3 and R50 item 3 are confirmed as written. Open question 21 is decided: the same rule
    applies to the trade parts, `receivables.trade` within C.II given as zero and
    `payables.trade` within D given as zero (R48 item 5), so trade working capital is computed;
    a positive trade part within a zero aggregate stays the existing `FM-E026` of its relation,
    and a non-zero aggregate without its trade part stays `missing_input` with the pointer of
    that part (R49).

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
  financial position and equity (extended by amendment I to the operating fixed assets, operating
  provisions, invested capital, total funds invested and the sources, R37).

**Out of scope, owned elsewhere:** NOPAT taxes, FCFF and FCFE (SPEC-0001); tax rates, IRES and
IRAP (SPEC-0003); ratios and margins (SPEC-0007).

**Future extensions (each additive):**
1. Statutory line items (arabic numerals of art. 2424 and 2425) as a richer input layer.
2. The financial (liquidity) criterion as a full presentation; the cost of sales layout.
3. The full ESMA32-382-1138 net financial indebtedness table (rows A to M). Proposed by
   amendment H3 (R29 to R33, R36); lines E and F, and I and J, are returned as their sums, which
   the statutory aggregates do not separate (decision of 2026-12-19).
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
- **R1** — THE ENGINE SHALL provide the method `statements.reorganise` (status preview at its
  introduction, available since issue #550, maintainer decision of 2026-12-24; ADR 0012),
  taking either input form and returning one output structure (Decision 1). Version 1 was its
  first version; the current version is 5 (version 4: amendments I to K, never
  released; version 5: amendment L), and each version keeps its snapshots under
  `schemas/statements.reorganise/`.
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
  for it SHALL be `FM-E001` stating the fix (give the totals already adjusted). The
  `other_items` of that object not given are the documented default `[]`, listed in
  `meta.defaults_applied` with no warning (SPEC-0001 R54, amendment of 2026-12-23).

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
  its source SHALL be `FM-E026`. (Version 3 replaced `amounts` by one flat entry per adjustment
  and year, keyed by the year's `date`, with `amount`: SPEC-0014 R22 to R24.) WHEN the source of
  an adjustment is not given for a year, or what remains of it is not computed, the adjustment
  SHALL NOT be applied to that year: the outputs its destination reaches SHALL be not computed
  (R6) with the pointer of the source in `missing_any_of`, and a convention SHALL name the
  adjustment and its source; the amount is never taken as zero and the check above is not made
  (R56, amendment L).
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
  SHALL NOT be returned. (Amendment I.) `change_in_operating_working_capital` of each entry of
  `changes` (R37) SHALL feed `change_in_net_working_capital` of `dcf.free_cash_flows` for the
  later year of its pair, unchanged: both are positive for an increase.

### Adjustments affecting equity
- **R21** — A `lease` adjustment (financial method, Decision 9) SHALL add the asset to operating
  fixed assets and the liability to the net financial position, remove the prepayment, report
  the difference as an equity effect with its formula, move the lease payments out of B8, add
  depreciation and interest, and compute no deferred taxes.
- **R22** — Subscribed capital unpaid SHALL be deducted from equity; a `dividends_declared`
  adjustment SHALL move its amount from equity to debt-like items (Decision 14).

### Changes between years
- **R23** — (Rewritten by amendment I of 2026-12-21; the text of revision 5 named three changes,
  which R37 keeps with the same names and signs.) THE ENGINE SHALL return the field
  `value.changes`, always present, a list with one entry per pair of consecutive years in
  chronological order (SPEC-0014 R20): entry `p` compares `value.years[p]`, the earlier year,
  with `value.years[p + 1]`, the later year, so that n years give n − 1 entries. Each entry
  SHALL carry `from_date` and `to_date` (the dates of the two years), `from_label` and
  `to_label` (their labels as given, null when not given) and the changes of R37. WHEN `years`
  has one entry, `changes` SHALL be the empty list and the convention K2 of R41 SHALL say so.
  Consecutive years are one financial year apart (R2; SPEC-0014 R19, R20): every change spans
  one financial year, and a gap between two years stays `FM-E001`, so no change spans it.
  Capital expenditure SHALL NOT be estimated (future extension 4).

### Errors and stability
- **R24** — Every error SHALL name the field by its JSON pointer and state the fix, using
  `FM-E001`, `FM-E008`, `FM-E009`, `FM-E012` and one new code, `FM-E026` "statements do not
  reconcile". Choices SHALL be enumerations or labelled objects, never booleans. The arithmetic
  SHALL be additions and subtractions of decimals, with no rounding.

### Amendment H of 2026-12-19
Written against version 3 of the method: adjustments are flat entries, one per adjustment and
year, keyed by the year's `date`, with `amount` (SPEC-0014 R22 to R24). Pointers into the input
are `/years/<i>/...` and `/adjustments/<k>/...` as given; pointers into the result are
`/value/years/<j>/...` in chronological order. Every amount is in currency units, the unit
stated by `amounts_unit` and never scaled.

#### H1 — Intercompany financing (#245)
- **R25** — THE ENGINE SHALL accept, in the statutory balance sheet, four optional "of which"
  lines of payables D, each in currency units, zero or more (`FM-E001` `sign` otherwise), each
  part of `/years/<i>/statutory/balance_sheet/payables/total` and checked within it when both
  are given; their sum, when two or more are given, SHALL also be at most that total (the lines
  are distinct items of D; orchestrator decision of 2026-12-19), with the same check id,
  `payables_to_group_companies_within_payables`, and `FM-E026` naming the lines given and the
  total (R7):
  `payables.to_subsidiaries` (D.9), `payables.to_associates` (D.10), `payables.to_parents`
  (D.11) and `payables.to_sister_companies` (D.11-bis, companies under the control of the
  parents). D.8 (bills payable) is not one of them and stays in the remainder of payables D
  (Open question 1, decided on 2026-12-19). The numbering follows art. 2424 as amended by
  D.Lgs. 139/2015 and stays "to verify" until checked against the published text; no number
  depends on the numbering, only labels. A line not given SHALL have no default: no number
  depends on it, and nothing is listed in `meta.defaults_applied`. The lines SHALL NOT change
  where any amount goes: they stay in the remainder of payables D, in operating working capital,
  unless an adjustment of R26 moves a part of them.
- **R26** — THE ENGINE SHALL accept the adjustment kind `intercompany_financing`, with `date`,
  `label`, `reason` (R10), `counterparty` (`subsidiaries`, `associates`, `parents` or
  `sister_companies`, naming the line of R25), `maturity` (`within_one_year` or
  `beyond_one_year`, as for `financial_receivable`) and `amount` (currency units, zero or more;
  `FM-E001` `sign` otherwise; `FM-E001` `missing` when `counterparty` or `maturity` is absent).
  WHEN it applies to a statutory year, THE ENGINE SHALL move `amount` out of the remainder of
  payables D into the gross debt of the net financial position (`position.gross_debt`, the
  place of shareholder loans treated as `financial_debt`; Open question 3, decided on
  2026-12-19), current with `within_one_year` and non-current with `beyond_one_year`. In the
  ESMA view the entries are placed as the analyst declares, as shareholder loans are (R30;
  second review of 2026-12-19).
  Operating working capital SHALL rise (the remainder of payables D it deducts falls; corrected
  by the orchestrator on 2026-12-19) and the net financial position SHALL rise by the same
  amount, so that `total_funds_invested` = sources still holds (R12). THE ENGINE SHALL check
  `amount` exactly against:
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
  `/adjustments/<k>`, kind, label, amount, reason, `source_pointer` (the line named, or the
  remainder of payables D `/years/<i>/statutory/balance_sheet/payables` when the line is not
  given), target); one component of
  `net_financial_position.composition` with `source_pointer` `/adjustments/<k>/amount` and its
  `current` or `non_current` part; and the convention of R26 when it applies. The convention
  "payables to group companies (D.9 to D.11-bis) stay in operating working capital unless an
  `intercompany_financing` adjustment moves their financial part" SHALL be stated for every
  statutory year with a balance sheet, replacing the limitation of D6 on the methodology page;
  it changes no number.

#### H2 — Non-recurring exchange losses (#251)
- **R28** — WHEN a `non_recurring` adjustment has `aggregate` `exchange_gains_and_losses`
  (C17-bis), its `amount` SHALL be signed (R3: positive for a gain): positive moves a part of the
  exchange gains, negative a part of the exchange losses. WHEN the parts of R35 are given (or
  derived), the check of R35 SHALL apply instead of the one below. Otherwise, with C17-bis
  given, THE ENGINE SHALL check, exactly, that the amount is zero or has the sign of what remains of
  C17-bis after the adjustments listed before it, and that its absolute value is at most the
  absolute value of what remains; otherwise `FM-E026` (the existing condition "an adjustment
  exceeds what remains in its source", one condition, one code), naming
  `/adjustments/<k>/amount` and `/years/<i>/statutory/income_statement/exchange_gains_and_losses`,
  both amounts and the fix ("give the part with the sign of C17-bis, at most its size"). WHEN
  C17-bis is not given, the rule of R10 for a missing source applies unchanged (as completed by
  R56); C17-bis derived from its parts counts as given (R53). A
  negative `amount` on any other aggregate, and on any other kind, SHALL stay `FM-E001` `sign`.
  The arithmetic is unchanged: core C17-bis = C17-bis − amount, and the amount enters
  `non_recurring_result` with its sign as income (a loss lowers it); `profit_before_tax` and
  `net_income` SHALL be unchanged by the adjustment (R19). The `explain` step SHALL say "part of a
  exchange gain" or "part of an exchange loss", and the convention of E7 ("a
  non-recurring exchange loss cannot be expressed") SHALL be replaced by: "C17-bis is a net
  amount: a `non_recurring` adjustment of C17-bis moves a part with its sign, positive for a
  gain, negative for a loss; it is checked against the exchange gains or losses when they are
  given, otherwise against the sign and size of C17-bis (H2)".
- **R35** — (Decision of 2026-12-19 on Open question 8.) THE ENGINE SHALL accept, in the
  statutory income statement, two optional "of which" inputs of C17-bis, in currency units,
  zero or more (`FM-E001` `sign` otherwise): `exchange_gains` and `exchange_losses`, with
  C17-bis = `exchange_gains` − `exchange_losses`.
  1. WHEN all three are given, the relation SHALL be checked exactly (R7, `FM-E026` with the
     three pointers and the fix). WHEN exactly two are given, the third SHALL be derived, with an
     `explain` step and a convention; a derived part below zero SHALL be `FM-E026`. WHEN one part
     is given and neither C17-bis nor the other part is, nothing is derived and the part is not
     used, with a convention saying so. The relation SHALL appear in
     `diagnostics.checks` with the id `exchange_gains_and_losses_of_which` only for a year that
     gives at least one part, so that no year without one gains a check.
  2. WHEN both parts are known (given or derived), a positive `amount` of a `non_recurring`
     adjustment of C17-bis SHALL be at most what remains of `exchange_gains`, and a negative one
     SHALL be at most, in absolute value, what remains of `exchange_losses`, after the entries
     listed before it; otherwise `FM-E026` naming `/adjustments/<k>/amount` and the part. A
     one-off loss inside a net gain can therefore be moved.
  3. The arithmetic of R28 is unchanged: core C17-bis = C17-bis − amount; the parts change no
     output by themselves and are not defaulted (nothing in `meta.defaults_applied`).

#### H3 — ESMA view of the net financial position (#267)
- **R29** — THE ENGINE SHALL accept an optional input `net_financial_position_views`, stated once
  for the call: a list of view identifiers, with the single value `esma` in this amendment
  (`FM-E001` `enum` for another value, `duplicate` for a repeated one). Not given, or `[]`: the
  functional net financial position of R13 only, as in version 3; no default is listed, because
  no number depends on it (Open question 4, decided on 2026-12-19). The functional
  view SHALL stay the one in `position`, `total`, `current`, `non_current` and `composition`,
  and the only one that feeds `dcf.fcff` and `ratios.*` (R20 unchanged).
- **R30** — WHEN `esma` is requested, THE ENGINE SHALL return for each year
  `/value/years/<j>/balance_sheet/sources/net_financial_position/esma_view`, an object with the
  lines of the ESMA table (ESMA32-382-1138, guideline 39, paragraphs 175 to 180), each in
  currency units, signed as in the table (assets and debts positive within their lines;
  indebtedness positive for net debt), built from the same inputs, treatments and adjustments
  as the functional view by Appendix D:
  `cash` (A), `cash_equivalents` (B), `other_current_financial_assets` (C), `liquidity`
  (D = A + B + C), `current_financial_indebtedness` (G = E + F),
  `net_current_financial_indebtedness` (H = G − D),
  `non_current_financial_debt_and_debt_instruments` (I + J),
  `non_current_trade_and_other_payables` (K), `non_current_financial_indebtedness`
  (L = I + J + K) and `total_financial_indebtedness` (M = H + L; WHEN a maturity split is
  missing and H or L is not computed, M SHALL be computed as the sum of every item of G and L,
  whole, − D, which is the same amount, and the step SHALL say so). Lines E and F, and I and J,
  are not separable from the statutory aggregates (D.4 and D.5 do not separate the current
  portion of non-current debt; D.1 and D.2 are within `financial_debt`): THE ENGINE SHALL report
  their sums only, G and `non_current_financial_debt_and_debt_instruments`, and SHALL declare it
  in `esma_view.not_separable`, a list of two entries `{esma_lines, reported_in, reason}`
  (`["E", "F"]` reported in G; `["I", "J"]` reported in the I + J field), with no separate
  field for E, F, I or J and no new input (Open question 5, decided on 2026-12-19). WHEN `esma`
  is not requested, the field SHALL be absent, and nothing SHALL be added to
  `diagnostics.not_computed`.
  **Placements declared by the analyst** (maintainer decision of 2026-12-19 on T44, replacing
  the rule "no value on an unverified placement"). Guideline 39 decides by its text that
  financial debt is interest-bearing debt, lease liabilities included (paragraph 180), that line
  K holds non-current non-interest-bearing debt with a significant financing component and
  non-interest-bearing loans (paragraphs 183, 184), and that hedging derivatives are outside
  line C (paragraph 179); it does not address derivative liabilities, accrued interest or tax
  payables, and whether a loan bears interest is not in the statutory layout. THE ENGINE SHALL
  accept the optional input `esma_placements`, stated once for the call and refused (`FM-E001`
  `requires`) without the ESMA view, with one field per item: `shareholder_loans` (whatever
  their functional treatment), `intercompany_financing` (the `intercompany_financing` entries;
  second review of 2026-12-19, closing Open question 3 for the ESMA view),
  `derivative_liabilities` (treated `financial_liability`), `accrued_interest` (the
  `accrued_interest` entries) and `tax_instalments` (the `tax_instalments` entries).
  1. Loans (`shareholder_loans`, `intercompany_financing`; maintainer decision of 2026-12-19)
     take `financial_debt` when interest-bearing (paragraph 180: the part within one year in G,
     the part beyond one year in I + J) or `non_current_trade_and_other_payables` when not
     (paragraph 183: line K holds non-current amounts, so only the part beyond one year enters
     K and the part within one year stays outside the table, as a reconciling line of R32);
     `excluded` is not a value for loans (`FM-E001` `enum`): the text places every loan. A loan
     placed in K without its part beyond one year leaves K and the lines that follow not
     computed, `missing_input` with the pointer of that part (the maturity split).
  2. The other items take `financial_debt` (the current part in G, the non-current part in
     I + J), `non_current_trade_and_other_payables` (K) or `excluded`; accrued interest is
     current and does not accept K (`FM-E001` `enum`), and tax instalments due within one year
     in K are `FM-E001` `conflict` (K is non-current, paragraph 183).
  3. For a year where an item is given and not zero and its placement is not given, every line
     it could enter (accrued interest: G; derivative liabilities: I + J and K; the others: G,
     I + J and K) and the lines and reconciliation that follow SHALL be null and listed with
     `choice_required`, `permitted` naming `/esma_placements/<item>` and the values the input
     accepts (for tax instalments, K is not offered while an entry due within one year is not
     zero), each of which computes them. An amount still missing (shareholder loans not given,
     derivative liabilities whose treatment is missing) holds back, without a placement, every
     line its item could enter, and with a placement only the lines that placement fills
     (review finding S1 of 2026-12-19).
  4. The conventions SHALL name each declared placement and its basis: paragraph 180 for a
     loan placed as financial debt, paragraph 183 for a loan placed in K (with its part within
     one year outside the table), otherwise "not addressed
  by Guideline 39; placement declared by the analyst". Sources: ESMA32-382-1138 of 4 March
  2021, section V.9, Guideline 39, paragraphs 175 to 189 (read on the ESMA site); Consob,
  Richiamo di attenzione n. 5/21 of 29 April 2021, applicable from 5 May 2021.
- **R31** — Best effort (R6) SHALL apply line by line. A line whose inputs are missing SHALL be
  null and listed in `diagnostics.not_computed` with `missing_input` and the pointers of its
  missing inputs (for example
  `/years/<i>/statutory/balance_sheet/payables/financial_debt/beyond_one_year` for G and L); a
  line that needs a treatment still missing SHALL be listed with `choice_required` (R8). Lines
  E, F, I and J are not outputs (R30): they are declared in `not_separable`, not listed in
  `not_computed`. In a reclassified year the whole `esma_view`
  SHALL be null and listed with `not_applicable`, as the composition is.
- **R32** — WHEN M and the functional total are both computed, THE ENGINE SHALL return
  `esma_view.reconciliation`, in the shape of the income statement reconciliations (R19):
  `start` (the functional `total`), `lines` (each `{label, source_pointer, amount}`, the amount
  added to go from the functional view to the ESMA view) and `end` (= M). The reconciling items
  SHALL be, for the year, each only when not zero: the operating cash moved by `operating_cash`
  adjustments (negative: ESMA deducts all of C.IV); B.III treated as `financial_asset`, whole or
  as a split part (positive: ESMA does not deduct non-current financial assets); financial
  receivables moved with `beyond_one_year` (positive, same reason); hedging derivative assets
  within C.III given by R36 (positive: deducted by the functional view under D3, left out of
  line C by ESMA, P4); for the items whose placement the analyst declares (R30), the amount in
  the ESMA view less the amount in the functional view: shareholder loans placed in the table
  (whole as financial debt, their part beyond one year in K) less those treated
  `financial_debt`; intercompany financing placed in K, less its part within one year
  (negative); tax instalments placed in the table (positive, the functional view does not count
  them); and derivative liabilities or accrued interest placed `excluded` (negative). Other
  debt-like items are in neither view and are not reconciling items. `start` + Σ `lines` =
  `end` SHALL hold exactly; a difference is a defect (`FM-E012`), not a check listed in
  `diagnostics.checks`.
- **R33** — THE ENGINE SHALL report in `explain` one step per line of the ESMA table that is
  computed, with its components and their pointers substituted (a line not computed has no
  step with a value; review finding B1), one step for line B, one step for the reconciliation,
  and these
  conventions, each when it applies: "ESMA view requested: lines A to M of ESMA32-382-1138; the
  functional net financial position stays the one used by dcf.fcff and ratios"; "C.IV is line A
  and line B is zero: the statutory layout presents cash equivalents within C.IV and C.III";
  "C.III, less the parts moved to non-operating assets and less the hedging derivative assets
  given (R36), is line C"; when C.III is given without that input, "hedging derivative assets
  within C.III not given: none taken out of line C"; "lines E and F, and I and J, are not
  separable from the statutory aggregates and are reported as their sums"; the placements of
  Appendix D with their paragraphs; each placement declared in `esma_placements` with its basis
  (R30); for a year with a balance sheet and nothing in K, that K is zero. The conventions of
  the call are stated only when a statutory year builds a table. It SHALL NOT compute any ratio
  from the ESMA view.
- **R36** — (Decision of 2026-12-19 on Open question 7, part b.) THE ENGINE SHALL accept, in the
  statutory balance sheet, the optional input
  `hedging_derivative_assets_within_current_financial_assets`: the hedging derivative assets
  presented within C.III (C.III.5), in currency units, zero or more (`FM-E001` `sign`
  otherwise), at most `current_financial_assets` when both are given (R7, `FM-E026`; check id
  `hedging_derivative_assets_within_current_financial_assets`, listed only for a year that gives
  the input). Not given: no default, nothing listed in `meta.defaults_applied`, and the
  convention of R33. When given:
  1. Functional view: the amount stays in the net financial position as a current financial
     asset (D3, unchanged), as its own component of `composition` with `source_pointer`
     `/years/<i>/statutory/balance_sheet/hedging_derivative_assets_within_current_financial_assets`,
     and the C.III component is C.III less that amount; the total is the same as without the
     input, so P4's statement that the composition lists each item that ESMA treats differently
     holds.
  2. ESMA view: the amount is left out of line C (P4) and is a reconciling item of R32.
  3. A part of C.III moved by `non_operating_asset` SHALL leave at least the hedging derivative
     assets in C.III: the amount moved is at most C.III − the hedging derivative assets
     (`FM-E026` otherwise), so the two never overlap.

#### Contract
- **R34** — The amendment SHALL keep `statements.reorganise` at version 3 (ADR 0014 G8;
  `docs/en/project/releases.md`, "Method versions"): new optional input fields (R25, R29, R35,
  R36), a new
  value of the input choice `kind` (R26), a new output field (`esma_view`) and new values of
  output enumerations (the target of `adjustments_applied`) are additive; the domain of the
  existing `amount` widens for one aggregate (R28) and no input valid in version 3 is refused or
  gives a different value, check, `not_computed` entry or default. The texts that change for
  existing inputs are exactly these, which no golden case asserts (verified on 2026-12-19 by a
  search of `tests/golden/statements.reorganise/`):
  1. in `explain.conventions` of every call with a statutory income statement, the line
     "C17-bis is a net amount: a `non_recurring` adjustment of C17-bis moves a part of a net
     exchange gain; a non-recurring exchange loss cannot be expressed in this version (E7,
     issue #251)" is replaced by the line of R28, "C17-bis is a net amount: a `non_recurring`
     adjustment of C17-bis moves a part with its sign, positive for a gain, negative for a
     loss; it is checked against the exchange gains or losses when they are given, otherwise
     against the sign and size of C17-bis (H2)";
  2. in `explain.conventions` of every call with a statutory balance sheet, the line of R27,
     "payables to group companies (D.9 to D.11-bis) stay in operating working capital unless an
     `intercompany_financing` adjustment moves their financial part (R27)", is added;
  3. the label of the `explain` step of a `non_recurring` part of C17-bis now names the gain or
     the loss (R28: "C17-bis part of an exchange gain to ..." where it read "C17-bis part to
     ..."), with the same value.
  A loan of zero without its part beyond one year keeps the behaviour of version 3 (its
  current and non-current parts wait for that part); the change is issue #503, a numerical
  change outside this amendment (maintainer decision of 2026-12-20). The
  regression test compares every other step label and value, and the messages and `expected`
  of a refusal are not compared because an additive input lists its new field or value among
  those accepted. Every new check (R26, R35, R36) is listed only for a
  year that uses the new input or adjustment. The snapshots
  `schemas/statements.reorganise/v3.json` and `v3.output.json` change additively in place. The
  implementation pull request SHALL first fix `scripts/schema_snapshots.py`, with a test, so
  that a `oneOf` whose members are objects tagged by the same `const` property is compared as
  an enumeration of those tags (member added: additive; removed or retyped: breaking),
  consistent with `releases.md` (Open question 2, decided by the orchestrator on 2026-12-19).

### Amendment I of 2026-12-21 — changes between years (#36)
Written against version 3 (SPEC-0014): with two or more years every year has a date, the years
are returned in chronological order, pointers into the input keep the positions given
(`/years/<i>`) and pointers into the result use the chronological positions
(`/value/years/<j>`). "Later" and "earlier" are the two years of a pair; "the amount of a year"
is the output of `value.years[<j>]` named in R37, as returned, after treatments, overrides,
adjustments and defaults.

- **R37** — Definitions. For each pair, THE ENGINE SHALL return each change as the amount of the
  later year − the amount of the earlier year, in currency units (the unit of `amounts_unit`,
  never scaled):

  | Field of the entry | Amount of each year (below `/value/years/<j>/balance_sheet`) | Side |
  | --- | --- | --- |
  | `change_in_operating_fixed_assets` | `operating/operating_fixed_assets` | funds invested |
  | `change_in_operating_working_capital` | `operating/operating_working_capital` | funds invested |
  | `change_in_operating_provisions` | `operating/operating_provisions` | funds invested (deducted) |
  | `change_in_invested_capital` | `operating/invested_capital` | funds invested |
  | `change_in_non_operating_assets` | `non_operating_assets_total` | funds invested (I5) |
  | `change_in_total_funds_invested` | `total_funds_invested` | funds invested |
  | `change_in_equity` | `sources/equity` | sources |
  | `change_in_quasi_equity_items` | `sources/quasi_equity_items_total` | sources (I5) |
  | `change_in_net_financial_position` | `sources/net_financial_position/total` | sources |
  | `change_in_debt_like_items` | `sources/debt_like_items_total` | sources (I5) |
  | `change_in_total_sources` | `sources/total_sources` | sources |

  1. **Sign.** Every change SHALL have the sign of the difference itself, positive when the
     amount of the later year is larger, and SHALL never be returned with its sign reversed.
     Hence `change_in_operating_working_capital` is positive for an increase, the sign of
     `change_in_net_working_capital` of SPEC-0001 (R20); `change_in_net_financial_position` is
     positive for more net debt (R13); `change_in_operating_provisions` is positive for an
     increase of the provisions, which the free cash flow build-up adds back.
  2. **Arithmetic.** One exact subtraction of two decimals (R24): no rounding, no tolerance, no
     scaling. The result is formatted as every other amount of the result. A difference beyond
     the decimal range (about 7.9 × 10^28) SHALL NOT be `FM-E008`: the change is not computed
     (R38 item 4; decided on 2026-12-21).
  3. **No derivation between changes.** Each change SHALL be computed from its own two amounts
     only, never as a sum of other changes. The identities Δ `invested_capital` = Δ
     `operating_fixed_assets` + Δ `operating_working_capital` − Δ `operating_provisions`,
     Δ `total_funds_invested` = Δ `invested_capital` + Δ `non_operating_assets_total` and
     Δ `total_sources` = Δ `equity` + Δ `quasi_equity_items_total` + Δ
     `net_financial_position.total` + Δ `debt_like_items_total` follow from the identities of
     each year (Appendix B.1) and are tested as properties (AC6); they SHALL NOT fill a change that
     is not computed.
  4. **Forms.** A change SHALL be computed in the same way whatever the form of each year
     (statutory or reclassified, R40).
- **R38** — Best effort. WHEN the amount of either year of a pair is null, THE ENGINE SHALL return
  the change as null and list it in `diagnostics.not_computed` at `/value/changes/<p>/<field>`,
  from the entries of the two amounts at `/value/years/<j>/balance_sheet/...` in the same result
  (R6; SPEC-0012 R5), without any rule of its own about which inputs are missing:
  1. one amount null: the entry SHALL take the `reason_code`, `missing_any_of` and `permitted` of
     the entry of that amount;
  2. both amounts null: `reason_code` SHALL be `not_applicable` when either entry is
     `not_applicable`, otherwise `choice_required` when either is, otherwise `missing_input`;
     `missing_any_of` SHALL be empty for `not_applicable`, otherwise, for each set of the earlier
     year in its order and, within it, each set of the later year in its order, the sorted union
     of the two sets, a set equal to an earlier one being dropped; `permitted` SHALL list the
     entries of the earlier year, then those of the later year whose `pointer` is not already
     listed;
  3. `reason` SHALL be the reason of its code (I4): no new text.
  4. Both amounts computed and their difference beyond the decimal range (decided on
     2026-12-21): the change SHALL be null and listed with `reason_code` `out_of_range`, empty
     `missing_any_of` and `permitted`, and `inputs_to_change_pointers` naming the balance sheet
     input of each year of the pair (`/years/<i>/statutory/balance_sheet` or
     `/years/<i>/reclassified/balance_sheet`), as every method lists a value beyond the range
     (SPEC-0015 R14); its `reason` states the range; the other outputs SHALL be returned. The
     relation of R39 is then `not_checked` when either of its changes is null.
  A year with no form, a year that gives no balance sheet, and a statutory or reclassified year
  that gives only some totals need no further rule: the entries of their amounts carry the
  pointers. A null amount of a year without its entry in `diagnostics.not_computed` is a defect
  (`FM-E012`), since R6 lists every null output.
- **R39** — Check of the sources. For each pair, THE ENGINE SHALL list in `diagnostics.checks` the
  relation `change_in_funds_invested_equals_change_in_sources`, with `pointer`
  `/value/changes/<p>` and `pointers` empty (both sides are outputs, as for
  `funds_invested_equals_sources` of a statutory year): `reconciled` when
  `change_in_total_funds_invested` and `change_in_total_sources` are both computed and equal;
  `not_checked` when either is null. The equality follows from R12 in each year, so a difference
  SHALL be `FM-E012` naming the relation, never `FM-E026`. The checks of the pairs SHALL be
  ordered with the checks of every year by the shared rule of SPEC-0013 R9 (by pointer, then
  `id`), so they come before the checks of the years (`/value/changes/<p>` before
  `/value/years/<j>`), in pair order (decided on 2026-12-21, aligned to SPEC-0013 R9).
- **R40** — Years that differ in form, layout or choices. A pair SHALL be computed by R37 and R38
  in every case below; the conventions of R41 SHALL state the difference.
  1. **Forms.** One year statutory and the other reclassified (AC3): treatments and adjustments
     apply to the statutory year only (R5), and each change compares the amounts as returned.
  2. **Layouts.** Both years statutory with layouts given and different (`ordinary`,
     `abridged`, `micro_entity`): no number depends on the layout (R4).
  3. **Overrides and adjustments (I7).** Treatments are stated once and
     apply to both years (R9). For a pair where a `treatment_overrides` entry is given for one
     year only or differs between the years, or where an adjustment identified by `kind` and
     `label` applies to one year only, the change SHALL be computed and include its effect, and
     the convention K7 SHALL name each such override and adjustment with the year it applies to.
     A different amount of the same adjustment in both years is not a difference under this item.
  4. **Accounting framework and restated comparatives.** The engine cannot see the framework
     that produced a reclassified year or whether a comparative was restated: it takes the
     amounts as given, states no convention, and the methodology page states the limitation.
- **R41** — Explain. For each change computed, THE ENGINE SHALL add one step, after the steps of
  every year, pair by pair, in the order of the table of R37: label "Change in <amount in
  words> (<earlier> to <later>)", formula "<amount in words> <later> − <amount in words>
  <earlier> = <later amount> − <earlier amount>", value the change, where a year is named by its
  label, or its date when it has none. A change not computed SHALL have no step. THE ENGINE SHALL
  state these conventions, each only when it applies:
  - K1 (two or more years): "changes between consecutive years (`changes`): one entry per pair of
    consecutive years in chronological order; each change is the amount of the later year − the
    amount of the earlier year, as reorganised and returned in `years`, signed as the amount
    itself, positive for an increase (for the net financial position, more net debt); exact, no
    rounding (R23, R37)";
  - K2 (one year): "one year: `changes` is empty (R23)";
  - K3 (two or more years): "capital expenditure is not estimated from the changes: disposals,
    write-downs and revaluations are not in the aggregates (R23)";
  - K4 (two or more years): "the change in total funds invested equals the change in total
    sources, because in each year the funds invested equal the sources (R12); listed as
    `change_in_funds_invested_equals_change_in_sources` (R39)";
  - K5 (a pair of R40 item 1): "<earlier> to <later>: <earlier> in the <form> form, <later> in the
    <form> form; treatments and adjustments apply only to the statutory year; each change
    compares the amounts as returned (R40)";
  - K6 (a pair of R40 item 2): "<earlier> to <later>: layout `<layout>` then `<layout>`; no
    number depends on the layout (R4, R40)";
  - K7 (a pair of R40 item 3, I7; two cases, decided on 2026-12-22): "<earlier> to <later>:
    <list of the overrides given in both years with different values> differ between the two
    years; <list of the overrides given in one year only and of the adjustments that apply to
    one year only, each with the year it applies to> apply to one year only; each change
    includes their effect (R40)", with only the part or parts that occur, and with the verb
    ("differs", "applies") and "its effect" in the singular when one item is named. A pair of a
    statutory and a reclassified year whose statutory year has an adjustment states both K5 and
    K7 (clarified on 2026-12-21). An override given in both years differs when any of its values
    differs, compared by value (`25000` equals `25000.00`), so a split whose amounts differ
    between the years is named in K7 (clarified on 2026-12-21).
- **R42** — Version and contract. THE ENGINE SHALL provide `statements.reorganise` version 4
  (decision I2). Measured against `docs/en/project/releases.md`, "Method versions":
  1. **Input: unchanged.** No input field, type, constraint, enumeration or default changes;
     `schemas/statements.reorganise/v4.json` is the snapshot of the new version with the content
     of `v3.json`.
  2. **Output: additive.** One new field, `value.changes` (R23, R37), always present, and its item
     type; `v4.output.json` is `v3.output.json` with that field. Nothing is removed, renamed,
     retyped or made nullable.
  3. **Values: unchanged.** For every input valid in version 3, every field of `value.years` and
     `value.amounts_unit`, `meta.defaults_applied`, and the checks and outputs not computed of
     each year are those of version 3. No numerical change.
  4. **Not additive, exactly.** An input valid in version 3 also receives, beyond the new field:
     (a) `meta.method_version` `"4"`; (b) with two or more years, one entry of
     `diagnostics.checks` per pair (R39) and one entry of `diagnostics.not_computed` per change
     not computed (R38), so that their counts change; (c) the steps of R41 and the conventions
     K1 to K7 (K2 with one year). None of them is a numerical change or a breaking change under
     `releases.md`; the version is opened by decision I2, so that issue #503, a numerical change,
     ships in the same version and clients see one version step.
  5. **Snapshots and history.** `v3.json` and `v3.output.json` are not edited;
     `schemas/statements.reorganise/history.json` records version 4 as `unreleased`. While
     version 4 is unreleased, #503 changes it in place; if a release ships version 4 before #503
     is merged, #503 opens version 5 instead.
  6. **Golden cases on `origin/main`.** None is edited. Every one runs under version 4 and keeps
     its expected values; a file whose assertion would change (a count of item 4 (b)) stops the
     work until the maintainer approves that golden change (AGENTS.md).
  7. **Migration.** `docs/en/reference/migration.md` gains the section "`statements.reorganise`
     version 4", listing items 1 to 5.

  Amendment J amends items 1 to 4, 6 and 7 for issue #503; R47 states how (approved
  2026-12-22).

### Amendment J of 2026-12-22 — a zero amount needs no maturity split (#503)
Approved by the maintainer on 2026-12-22; implementing since 2026-12-22 in pull request #525,
ready for review.
Written against version 4 as on `main` (amendment I merged, version 4 unreleased).
Pointers into the input are `/years/<i>/statutory/balance_sheet/...`; pointers into the result
are `/value/years/<j>/...` in chronological order. "Given as zero" means that the amount field
named in the table of R43 is present in the input and equal to zero by value (`0` and `0.00`
are equal, as K7 compares values); an amount that is not given, or that is derived, is
never "given as zero". "The split is not given" means that the `beyond_one_year` field of the
same node is absent.

- **R43** — The rule. WHEN an amount of the table below is given as zero and its split is not
  given, THE ENGINE SHALL take its part beyond one year as zero and its part within one year as
  zero, and SHALL compute every output that reads either part exactly as if
  `beyond_one_year: 0` had been given. The reasoning is arithmetic, not a choice: the part is
  zero or more (R3) and at most its amount (R7), so zero is its only value; this is why the rule
  is a convention of the result and not a default of the schema (R45 item 3).

  | # | Amount given as zero | Split not given | Outputs that read the parts | Today (version 4 on `main`) |
  | --- | --- | --- | --- | --- |
  | 1 | `payables.financial_debt` (`total`, or the one decimal of R24) | `payables.financial_debt.beyond_one_year` | `net_financial_position/current`, `non_current`; the `current` and `non_current` of its composition component; ESMA lines G, H, I + J and L (R30) | not computed, `missing_input` with the split pointer |
  | 2 | `payables.shareholder_loans` (`total`, or the one decimal), with the destination `financial_debt` (treatment or override) | `payables.shareholder_loans.beyond_one_year` | the functional view as item 1; no ESMA line, since a zero loan has no row in the ESMA view (R30) | as item 1 |
  | 3 | `amount` of a part of `treatment_overrides.shareholder_loans.split` with the destination `financial_debt` | `beyond_one_year` of that part | as item 2, for that part | not computed, with the pointer of the part's split |
  | 4 | `receivables.total` (C.II) | `receivables.beyond_one_year` | `current_non_current` outputs that read the part (R15) | not computed, `missing_input` with the split pointer |
  | 5 | `payables.total` (D) | `payables.beyond_one_year` | as item 4 | as item 4 |
  | 6 | `provisions.total` (B) | `provisions.beyond_one_year` | as item 4 | computed: all non-current by R15, the value zero; convention "read as non-current" |
  | 7 | `employee_severance_indemnity.total` (C) | `employee_severance_indemnity.beyond_one_year` | as item 4 | as item 6 |
  | 8 | `prepayments_and_accrued_income.total` (assets D) | `prepayments_and_accrued_income.beyond_one_year` | as item 4 | computed: all current by R15, the value zero; convention "read as current" |
  | 9 | `accruals_and_deferred_income.total` (liabilities E) | `accruals_and_deferred_income.beyond_one_year` | as item 4 | as item 8 |

  1. Items 1 to 5 change values: an output that was null and listed in
     `diagnostics.not_computed` only because of that split is now computed. An output that
     also lacks another input stays null and listed, with the pointers of that input only.
  2. Items 6 to 9 change no value: R15 already gives zero for a zero amount. For them the rule
     replaces, for that node and year, the convention of R15 ("read as non-current: the part
     beyond one year is not given", or "read as current") by the convention of R46, because
     nothing is read as current or non-current when the amount is zero (Constitution IX).
  3. Item 2 changes a value only in the functional view, and only when the zero loan has the
     destination `financial_debt`: that is the one output that reads its parts. With
     `quasi_equity` or with no treatment (R8: none is needed for a zero amount), no part enters
     the functional view, already in version 4 on `main`. In the ESMA view a zero loan has no
     row already in version 4 on `main`: the view gives a loan of zero no piece, whatever its
     placement (R30), so nothing changes there and no convention is due for it. The convention
     of R46 is stated for item 2 only with the destination `financial_debt`.
  4. Out of scope, unchanged: the `maturity` of the adjustment kinds `financial_receivable`,
     `tax_instalments` and `intercompany_financing` and `liability_current` of `lease`, which
     are required fields of an entry (`FM-E001` `missing` when absent) and not optional splits;
     the reclassified form, which takes `current` and `non_current` of the net financial
     position and the `current_non_current` block as amounts and has no `beyond_one_year`
     input; a separate line D or E taken as zero because it is presented within C.II or D
     (M2), whose node is absent and whose parts are already zero.
- **R44** — Errors and checks unchanged. WHEN an amount of the table of R43 is given as zero and
  its `beyond_one_year` is given and greater than zero, THE ENGINE SHALL return `FM-E026`
  (`StatementsDoNotReconcile`, "statements do not reconcile") under the existing relation of R7
  that compares the part with its amount, naming both pointers, both amounts, the difference and
  the existing fix of that relation; each relation keeps its own message. The relation of a
  split part, `shareholder_loans_split_parts_beyond_one_year`, keeps "the amount beyond one year
  of a part cannot exceed the part: correct one of them"; the other eight keep "a part cannot
  exceed its aggregate: correct the part or the aggregate". The nine relations:
  `financial_debt_beyond_one_year`, `shareholder_loans_beyond_one_year`,
  `shareholder_loans_split_parts_beyond_one_year`, `receivables_beyond_one_year`,
  `payables_beyond_one_year`, `provisions_beyond_one_year`,
  `employee_severance_indemnity_beyond_one_year`,
  `prepayments_and_accrued_income_beyond_one_year`,
  `accruals_and_deferred_income_beyond_one_year`. A negative `beyond_one_year` stays `FM-E001`
  `sign` (R3). No new code, no new message text (I4). WHEN the split is not given, the relation
  SHALL stay `not_checked`, as today: the rule of R43 computes outputs and does not supply a
  side of a check (R7: a relation with a side missing is not checked). The checks
  `shareholder_loans_split_beyond_one_year` (the parts' splits against the loans' split) and
  every other check keep their status (Open question 18).
- **R45** — Diagnostics. For a year where R43 applies:
  1. `diagnostics.not_computed` SHALL no longer list the outputs of R43 items 1 to 5 that the
     rule computes; an output that still lacks another input keeps its entry, and the pointer of
     the split SHALL no longer appear in its `missing_any_of`. Every other entry is unchanged.
     No change of R37 reads a part: R37 reads only the amounts of Appendix B.1, and the detail
     of the net financial position is not returned (I6). So no entry below `/value/changes` is
     added or removed by this amendment.
  2. `diagnostics.checks` SHALL be unchanged (R44). `diagnostics.warnings` gains nothing: the
     rule is not a warning, because nothing is uncertain.
  3. `meta.defaults_applied` SHALL be unchanged: nothing is listed for the parts, because the
     value is implied by R3 and R7 and is not a documented default of the schema, which
     Constitution III reserves for values the engine chooses (Open question 18).
  4. **Never a dead end (maintainer's principle).** Every output that stays not computed for a
     missing split (a non-zero amount without `beyond_one_year`) SHALL keep its entry with
     `reason_code` `missing_input` and the pointer of that `beyond_one_year` in
     `missing_any_of`: the result names the one input to give. An `FM-E026` of R44 SHALL name
     both pointers and the fix. With R43, the engine no longer asks for a split of an amount
     that has none: before it, an agent reading a zero loan was sent to ask the user what part
     of nothing falls due beyond one year.
- **R46** — Explain. For each year and each node of R43 to which the rule applies, THE ENGINE
  SHALL state one convention, in the order of the table of R43:
  "year <year>: <what> is given as zero without its part beyond one year: its parts within and
  beyond one year are zero (R43)", with "are", "their" for a plural <what> (R60 item 2), where
  <year> is named as in R41 and <what> is, by item:
  "financial debt (D.1, D.2, D.4, D.5)", "shareholder loans (D.3)", "shareholder loans part
  '<label>'", "receivables (C.II)", "payables (D)", "provisions (B)", "employee severance
  indemnity (C)", "prepayments and accrued income (assets D)", "accruals and deferred income
  (liabilities E)". The steps that compute the current and non-current parts (R11, R13, R15, R33)
  SHALL show the zero substituted where they showed no value; no new step type.
- **R47** — Version and contract. The amendment SHALL be part of `statements.reorganise` version
  4, not of a new version, and SHALL amend R42 as follows.
  1. **Why version 4.** `docs/en/project/releases.md`, "Method versions", bumps the method
     version on a numerical change ("the same input gives a different value") and never reuses a
     version. This rule is a numerical change against version 3: a zero loan without its split
     gives null and a `not_computed` entry in version 3, and zeros in version 4. Version 4 is
     already the bump that carries it: it is `unreleased` in
     `schemas/statements.reorganise/history.json`, no release has shipped it, and no client has
     read a result of version 4 from a release, so no published version changes behaviour. The
     rule that a version is never reused concerns released versions and the snapshots of earlier
     versions (`v3.json`, `v3.output.json`), which stay untouched. R42 item 5 and decision I2
     foresaw exactly this ("while version 4 is unreleased, #503 changes it in place").
  2. **Version 3 keeps its behaviour.** Release 0.1.0-alpha.2 ships version 3, its snapshots
     and its documentation, and they are not changed: a client of that release keeps the null
     parts and the `not_computed` entries. The engine runs one version of each method
     (`Reorganise::VERSION`), so version 3 is not executable from `main` after this change, as
     after any version bump.
  3. **If version 4 is released first.** WHEN a release ships version 4 before this amendment is
     merged, the amendment SHALL open version 5 instead, with its own snapshots and migration
     section (R42 item 5, unchanged).
  4. **R42 item 1, amended.** `v4.json` has the content of `v3.json` except the descriptions of
     the nine `beyond_one_year` fields of R43 (and of `financial_debt` and `shareholder_loans`
     where they describe the split as needed), which state that the field is not needed when the
     amount is zero. No field, type, constraint, enumeration or default changes, so
     `scripts/schema_snapshots.py` reports no breaking change; the snapshot is regenerated in
     place while version 4 is unreleased.
  5. **R42 item 2, amended for descriptions only.** `v4.output.json` changes only in
     descriptions: the `current` and `non_current` of `NfpComponent` and of the net financial
     position say "null when its maturity split is not given and its amount is not zero". No
     field is added, removed, retyped or made nullable.
  6. **R42 items 3 and 4, amended.** Values are those of version 3 for every input valid in
     version 3, except the inputs to which R43 items 1 to 5 apply, which gain the outputs of R43
     and lose the matching `not_computed` entries (R45), and the inputs to which R43 items 6 to 9
     apply, whose conventions change (R46). Version 4 therefore carries a numerical change; the
     commit that implements R43 carries the trailer
     `Numerical-change: statements.reorganise v3 -> v4` (the format of AGENTS.md; the subject
     names #503), and the pull request is tier Numerical change (AGENTS.md).
  7. **R42 item 6, amended: golden files on `origin/main`.** Checked on 2026-12-22 by a search of
     `tests/golden/statements.reorganise/` for every node of R43 given as zero without its split:
     only `payables.shareholder_loans` `total: '0'` occurs; of the files where it occurs, only
     two give it the destination `financial_debt` and are not refusals.
     - `synthetic-oic10-two-years.yaml`: expected count `not_computed` changes from 44 to 40
       (the entries `/value/years/0/.../net_financial_position/current` and `non_current` and
       the same two of `/value/years/1` disappear: 2024 current 45,000 = 260,000 − 185,000 −
       30,000 and non-current 560,000; 2025 current 0 = 260,000 − 240,000 − 20,000 and
       non-current 500,000). No asserted value changes. Authorised by the maintainer on
       2026-12-22: the count from 44 to 40; by a second authorisation the same day, the expected
       values of 2024 `current` 45,000 and `non_current` 560,000 added.
     - `synthetic-company-one-year.yaml`: no asserted value or count changes (the file asserts
       neither part nor a count of `not_computed`); its comment lines 20 to 23, which state that
       the parts are not computed "because the shareholder loans, zero, are given without their
       part beyond one year (version 4 as of this file; issue #503)", become false and must be
       rewritten (Constitution IX). Authorised by the maintainer on 2026-12-22: the comment
       rewritten and the expected values `current` 0 and `non_current` 500,000 added.
     - Unchanged, with the reason: `reclassified-current-non-current.yaml` (two reclassified
       years, no `beyond_one_year` input: its `not_computed` count stays 52, the only count of
       R42 item 6); every file with `shareholder_loans` `total: '0'` and no treatment
       (`esma-view*.yaml` and the hedging error cases: no component waits for the split); the
       refusals (`error-*.yaml`: the error comes before any output). Every edit of a file on
       `origin/main` waits for the maintainer's yes for that named file (AGENTS.md); the
       expected values are confirmed by `scripts/reference_statements.py`, extended first, before
       the request (Open question 19).
  8. **R42 item 7, amended.** The migration section "`statements.reorganise` version 4" gains an
     item for this change and no longer says "Values: unchanged" without exception, nor "It is
     not a breaking change" without naming the numerical change.

### Amendment K of 2026-12-22 — "of which" parts of receivables and payables given as zero (#503)
New scope approved by the maintainer in chat on 2026-12-22, implemented in pull request #525 with
amendment J. Pointers and "given as zero" as in amendment J. "Not given" means that the field
`payables.financial_debt` or `payables.shareholder_loans` is absent from the payables node of the
year (neither the object nor the one decimal of R24).

- **R48** — The rule. WHEN `payables.total` (or `payables` as the one decimal of R24) is given
  as zero and `payables.financial_debt` is not given, THE ENGINE SHALL take financial debt as
  zero, with its parts within and beyond one year zero, and SHALL compute every output that
  reads them exactly as if `financial_debt: {total: 0, beyond_one_year: 0}` had been given. The
  same applies to `payables.shareholder_loans`. The reasoning is that of R43: an "of which" part
  of D is zero or more (R3), the given parts together are at most D (R7, relation
  `payables_of_which`), so zero is the only value of a part not given, and its part beyond one
  year is then zero by R43.
  1. Outputs that change: the net financial position (`total`, `current`, `non_current`, the
     component of financial debt and, for loans with the destination `financial_debt`, their
     component), its ESMA view (lines of financial debt), the remainder of payables D in
     operating working capital (D less financial debt, shareholder loans and liabilities E
     within D), and every output computed from them. An output that also lacks another input
     stays null and listed, with the pointers of that input only.
  2. Shareholder loans taken as zero by this rule need no treatment (R8: a treatment is needed
     only for an amount not zero), and the convention of R8 "shareholder loans (D) are zero: no
     treatment is needed" is stated as for loans given as zero. With the destination
     `financial_debt` (treatment or override) their component has amount, `current` and
     `non_current` zero. A zero loan has no row in the ESMA view (R30), whatever its origin.
  3. A split override of the loans of that year (R9) is checked against the zero loans under
     the existing relation `shareholder_loans_split`, whose side of the aggregate names the
     pointer of payables D, `payables/total`, since the loans are not given: parts that sum to
     zero reconcile; parts that sum to more are `FM-E026` with the existing fix of R9.
  4. Out of scope, unchanged: the lines of payables to group companies (`to_subsidiaries`,
     `to_associates`, `to_parents`, `to_sister_companies`), which no output needs (only the
     check of an `intercompany_financing` adjustment reads them, R25); the "of which" parts
     that already have the documented default D2 (`subscribed_capital_unpaid` and
     `prepayments_and_accrued_income` within C.II, `accruals_and_deferred_income` within D); an
     aggregate whose total is not given or not zero.
  5. The trade parts (Open question 21, decided by the maintainer on 2026-12-22). WHEN
     `receivables.total` (or `receivables` as the one decimal of R24) is given as zero and
     `receivables.trade` is not given, THE ENGINE SHALL take the trade receivables as zero; WHEN
     `payables.total` is given as zero and `payables.trade` is not given, the trade payables as
     zero; and SHALL compute `trade_working_capital` and every output computed from it exactly as
     if the part had been given as zero. The reasoning is that of this requirement: the "of
     which" parts of C.II (relation `receivables_of_which`) and of D are zero or more and
     together at most their aggregate. One rule reads every "of which" part of C.II and D.
- **R49** — Errors and missing inputs unchanged.
  1. WHEN payables D are given as zero and `financial_debt`, `shareholder_loans` or `trade` is
     given with an amount greater than zero, THE ENGINE SHALL return `FM-E026` under the
     existing relation `payables_of_which` (the given "of which" parts against D), naming the
     pointers of the parts and of `payables/total`, both amounts, the difference and its
     existing fix "a part cannot exceed its aggregate: correct the part or the aggregate". WHEN
     receivables C.II are given as zero and `receivables.trade` is given greater than zero, the
     same under the existing relation `receivables_of_which`, with `receivables/total`. No new
     code, no new text.
  2. WHEN payables D are given and not zero and `financial_debt` (or `shareholder_loans`) is not
     given, THE ENGINE SHALL leave the outputs that read it not computed, as today: each listed
     with `reason_code` `missing_input` and, in `missing_any_of`, the pointer of the part to
     give, `/years/<i>/statutory/balance_sheet/payables/financial_debt` (or
     `.../shareholder_loans`). Never a dead end: the result names the one input to give. In the
     same way, WHEN C.II (or D) is given and not zero and its `trade` is not given,
     `trade_working_capital` SHALL stay not computed, `missing_input`, with
     `/years/<i>/statutory/balance_sheet/receivables/trade` (or `.../payables/trade`).
  3. A part taken as zero by R48 is not a side of a check: `receivables_of_which` and
     `payables_of_which` read only the parts given, and `financial_debt_beyond_one_year` and
     `shareholder_loans_beyond_one_year` stay `not_checked`, as for a node not given. Every other
     check keeps its status, except the relation of R48 item 3.
- **R50** — Diagnostics, explain and version.
  1. `diagnostics.not_computed` SHALL no longer list the outputs that R48 computes; the pointer
     of the part SHALL no longer appear in any `missing_any_of`. `meta.defaults_applied` SHALL
     be unchanged: the value is implied by R3 and R7, as in R45 item 3. `diagnostics.warnings`
     gains nothing.
  2. For each year and each part to which R48 applies, THE ENGINE SHALL state one convention, in
     the place of items 1 and 2 of the table of R43 (a node is given or taken as zero by R48,
     never both): "year <year>: <what> is not given and payables (D) are given as zero: its
     amount and its parts within and beyond one year are zero (R48)", with "are", "their" for
     shareholder loans (R60 item 2), where <what> is "financial debt (D.1, D.2, D.4, D.5)" or
     "shareholder loans (D.3)". The convention of the
     loans is stated whatever their treatment, since the remainder of payables D reads their
     amount. The convention of R46 is not stated for a part taken as zero by R48. For a trade
     part (item 5), one convention just after that of item 4 (C.II) or 5 (D) of the table of
     R43: "year <year>: the trade part of <aggregate> is not given and <aggregate> are given as
     zero: its amount is zero (R48)", where <aggregate> is "receivables (C.II)" or "payables
     (D)".
  3. The steps that compute the net financial position and the remainder of payables D SHALL
     show the zero substituted; no assignment step (R11) is written for a part not given, since
     R11 lists the aggregates given.
  4. Version and contract: the amendment is part of `statements.reorganise` version 4, as R47
     items 1 to 3 say for amendment J. `v4.json` changes only in the descriptions of
     `payables.financial_debt`, `payables.shareholder_loans`, `payables.trade` and
     `receivables.trade`, which state that they are zero when not given within an aggregate
     given as zero; `v4.output.json` does not change. The
     commit that implements R48 carries the trailer
     `Numerical-change: statements.reorganise v3 -> v4`.
  5. Golden files on `origin/main`: none changes. Checked on 2026-12-22 by a search of
     `tests/golden/statements.reorganise/` on `origin/main` for a receivables or payables node
     given as zero: none occurs, so no file asserts an output that R48 computes.
  6. The migration section "`statements.reorganise` version 4" and the release note
     `changes/503.numerical.md` (and their Italian editions) name the rule.

### Amendment L of 2026-12-23 — promotion review and audit (#543)
Approved by the maintainer on 2026-12-23, issue #543: decisions L1 to L6 below, and the findings
of the promotion review and of the promotion numerical audit of version 4, fixed in the same pull
request. Written against version 4 as on `main` (amendments I to K merged, version 4
`unreleased` in `schemas/statements.reorganise/history.json`). It was first written to change
version 4 in place; the Contracts check (`scripts/schema_snapshots.py --diff-against`) refuses a
change to a snapshot on `main`, so amendment L opens version 5 instead (L6). Pointers as in
amendment J.

Decisions of the maintainer of 2026-12-23:
- **L1** (D1) — An absent item and a zero given are different. The items that the schema of
  version 4 publishes with `"default": "0"` lose the keyword; an absent item is taken as zero
  and reported in the conventions, as in amendments J and K; a zero given is a datum that
  enters the checks. The decision names the five fields `subscribed_capital_unpaid`,
  `receivables.subscribed_capital_unpaid`, `receivables.prepayments_and_accrued_income`,
  `provisions.of_which_derivative_liabilities` and `payables.accruals_and_deferred_income`; the
  schema publishes the keyword on two more, `prepayments_and_accrued_income.total` and
  `accruals_and_deferred_income.total` (the separate lines D and E, zero when presented within
  C.II or D, M2), which are the same rule (`TAKEN_AS_ZERO` in the engine) and follow it
  (confirmed by the maintainer on 2026-12-24: seven fields).
- **L2** (D2) — A year without an income statement or without a balance sheet gives null, with
  its reason in `diagnostics.not_computed`, for every output of the statement it lacks,
  including `income_from_operating_investments`, the debt-like items, the quasi-equity items and
  their changes; never a zero (audit M3, review S12).
- **L3** (D3) — C17-bis derived from its parts (exchange gains less exchange losses, R35) enters
  the financing result, like every other total derived from its parts (review S5).
- **L4** (D4) — Open question 9: the independent source of the ESMA view is the reference written
  from this spec alone by the numerical audit; it is recorded in the `source` field of the ESMA
  golden cases added after this decision. The ESMA golden files on `origin/main` were not edited
  by the implementation and were listed for the maintainer; on 2026-12-24 the maintainer
  authorised the change of their `source`, which commit 7d8073a made (29 files, no expected
  value changed). Open question 10: the ESMA lines keep their English names in code and schema;
  Italian labels appear only in the Italian documentation and in `i18n/glossary.yaml`. Both
  questions are closed.
- **L5** (D5) — Every `FM-E026` inconsistency between totals and parts is reported in one call,
  in the canonical order of ADR 0014 G5 (review F2: one per call before, and with two years
  wrong only one appeared).
- **L6** (decision of the maintainer of 2026-12-24) — Amendment L is `statements.reorganise`
  version 5. `v4.json`, `v4.output.json` and the version 4 record of `history.json` stay as on
  `main`; version 4 was never released, so 0.1.0 goes from version 3 to version 5, and the
  migration guide says so. Commit trailer `Numerical-change: statements.reorganise v4 -> v5`.

- **R51** — Items taken as zero (L1). The seven fields of L1 SHALL declare no `default` in the
  input schema of version 5.
  1. WHEN one of them is not given, THE ENGINE SHALL take it as zero wherever it enters a number,
     exactly as before (D1, D2, M2: no value changes), SHALL NOT list it in
     `meta.defaults_applied`, and SHALL state one convention per year and item, in the order of
     art. 2424: "year <year>: subscribed capital unpaid (assets A) is not given: taken as zero
     (D1); give it to have total assets checked"; "year <year>: the "of which" part <what> is not
     given: none within <aggregate> (D2)", where <what> and <aggregate> are subscribed capital
     unpaid and receivables (C.II), prepayments and accrued income and receivables (C.II),
     derivative liabilities and provisions (B), accruals and deferred income and payables (D);
     "year <year>: assets D are presented within receivables (C.II): no separate line D, taken
     as zero (M2)" and the same for liabilities E within payables (D). For the separate lines D
     and E, "not given" means the node: `prepayments_and_accrued_income` (or
     `accruals_and_deferred_income`) absent while the part within C.II (or D) is given. A node
     given without its `total` is present: it is not taken as zero, its total is missing (R6),
     the relations and outputs that read the total are not checked or not computed with the
     pointer of the total, and its `beyond_one_year` is read (R55). This is the only reading
     (audit finding M-1 of #545).
  2. WHEN one of them is given, zero included, it is a datum: it enters every relation of R7 it
     belongs to, as before, and no convention of item 1 is stated for it.
  3. An item taken as zero is never a side of a relation of R7 (unchanged), and an error never
     names it in `pointer` or `pointers` (unchanged); the `FM-E026` of R12 (M1) names it in its
     message and fix only.
  4. No number changes. `meta.defaults_applied` loses the entries of these items, and
     `v5.json` has the content of `v4.json` without the seven keywords (L6).
- **R52** — Statements not given (L2). WHEN a year gives no income statement, every output of
  its `income_statement` SHALL be null and listed in `diagnostics.not_computed` with
  `reason_code` `missing_input`; WHEN a year gives no balance sheet, the same holds for every
  output of its `balance_sheet` and `current_non_current`. The outputs that version 4 returned
  as zero or as an empty list in such a year SHALL instead be listed with the pointer of the
  statement not given (`/years/<i>/statutory/income_statement`, `/years/<i>/statutory/
  balance_sheet`, or the same below `reclassified`) in `missing_any_of`:
  `income_from_operating_investments`; `non_operating_assets`, `non_operating_assets_total`,
  `quasi_equity_items`, `quasi_equity_items_total`, `debt_like_items`, `debt_like_items_total`
  and line B (`cash_equivalents`) of the ESMA view. Every other output keeps its entry and its
  pointers unchanged. The changes of R37 that read these outputs follow R38 unchanged (null,
  listed with the entries of the year). A year that gives an income statement without a balance
  sheet keeps the rule of D2-IS for `income_from_operating_investments` (zero when B.III is not
  operating, not given, zero or absent with its balance sheet), confirmed by the maintainer on
  2026-12-24: it stays computed from the income statement. Numerical change (version 5, L6):
  outputs that were zero become null and listed.
- **R53** — C17-bis derived from its parts (L3). WHEN C17-bis is not given and both
  `exchange_gains` and `exchange_losses` are given, THE ENGINE SHALL derive C17-bis = exchange
  gains − exchange losses (R35 item 1, its step unchanged) and SHALL use it wherever C17-bis
  enters a number or a relation: the financing result, profit before tax and net income, the
  relations `financial_income_and_charges_total` and those computed from total C, and what
  remains of C17-bis for R28. The convention of R35 item 1 for a derived C17-bis SHALL read
  "year <year>: C17-bis derived as <amount> from the exchange gains less the exchange losses
  (R35): it enters the financing result as a total derived from its parts (R53)". Numerical
  change (version 5, L6): outputs that were null become computed.
- **R54** — Every inconsistency in one call (L5). THE ENGINE SHALL compute every year before it
  returns an error, and SHALL return every input error found while computing the years in one
  report, in the canonical order of ADR 0014 G5 (maintainer decision of 2026-11-17).
  1. Within a statutory year, every relation between totals and parts (the relations of R7 in
     `checks`, the relations of the splits of R9 and R44, the parts of payables to group
     companies of R25, the relation of R36 and the parts of C17-bis of R35) SHALL be checked
     before any output of the year is computed; WHEN one or more differ, each is `FM-E026` and
     the year computes nothing more. Within a reclassified year, every relation of R5, R7 and R12
     SHALL be checked, the given total prevailing as before, and every difference is
     `FM-E026`.
  2. The other `FM-E026` conditions (an adjustment larger than what remains in its source, R10,
     R26, R28, R35 item 2) are found while the year is computed: each stops that year, and the
     other years are still computed and their errors collected.
  3. WHEN any year has an error, `changes` are not computed and the call returns the errors. A
     computation error (`FM-E008`, `FM-E012`) is reported alone only when no input error is
     found (ADR 0014 G5).
  4. One condition, one entry: a relation is checked once per year.
  5. The validation of the whole call comes first (ADR 0014 G5, one pass): an `FM-E001` of any
     year (R57, R58, and every other refusal of the input) is found before any year is computed,
     so it stops the call and no `FM-E026` of any year is reported with it.
- **R55** — Parts beyond one year given without their total (audit M2). WHEN `beyond_one_year`
  of provisions (B), of the employee severance indemnity (C), of prepayments and accrued income
  (assets D) or of accruals and deferred income (liabilities E) is given and the total of its
  node is not, THE ENGINE SHALL read the non-current part as given, as it does for C.II and D
  (R15), so that `non_current_liabilities` and `fixed_assets` are computed when their other
  terms are; the outputs that read the total (`current_liabilities`, `current_assets`,
  `total_assets` when it is derived) SHALL stay not computed with the pointer of the total in
  `missing_any_of`, and no output SHALL list the total when it does not read it. The relation
  `*_beyond_one_year` stays `not_checked`. Numerical change (version 5, L6).
- **R56** — An adjustment whose source is missing (audit M4, review S11). R10 is completed by:
  "WHEN the source of an adjustment is not given for a year, or what remains of it is not
  computed, the adjustment SHALL NOT be applied to that year: the outputs its destination
  reaches SHALL be not computed (R6) with the pointer of the source in `missing_any_of`, and a
  convention SHALL name the adjustment and its source; the amount is never taken as zero and the
  check of R10 is not made". R28 refers to this rule. The convention says exactly what is
  missing: "adjustment <k> '<label>' not applied to <year>: its source `<pointer>` is not given;
  the outputs it reaches are not computed" when the source itself is not given, or "…: its
  source `<pointer>` is not computed: `<p1>`, `<p2>` not given; …" naming the inputs of the
  first way to compute it when what remains of it is not computed (audit finding L-2 of #545).
- **R57** — Year labels (review S4). A `label` that is blank (empty or spaces only) SHALL be
  `FM-E001` `blank` at `/years/<i>/label`. The name of a year in messages and conventions (R41)
  is its label without the spaces around it, or its date when it has no label. WHEN two years
  have the same name and at least one of them is named by its label, THE ENGINE SHALL refuse
  the later entry with `FM-E001` `duplicate`, at the label that makes the names equal (the
  later year's label, or the earlier year's when the later is named by its date), naming both
  in `pointers`: "2024" and "2024 " are the same name, and so are a label and the date that
  names another year. Two years named by their dates are the `conflict` of their dates
  (SPEC-0014 R19), one condition with one code. One name names one year (Constitution IX).
- **R58** — Overrides of a year without a form (review S6). `treatment_overrides` given for a
  year with neither `statutory` nor `reclassified` SHALL be `FM-E001` `requires` at
  `/years/<i>/treatment_overrides`, as for a reclassified year (R9).
- **R59** — Closed lists of the output (review S7). `adjustments_applied[*].kind` SHALL be an
  enumeration of the kinds of Appendix C, `adjustments_applied[*].line` an enumeration of the
  amounts of a `lease` and `interest_cost`, `esma_view.not_separable[*].esma_lines` an array of
  the ESMA line letters and `reported_in` an enumeration of the fields of `esma_view` that hold
  a sum, each documented in `v5.output.json`; the values written are unchanged. The serde name
  of every adjustment kind SHALL equal the kind the engine reports, tested.
- **R60** — Text of the contract (review S1 to S3, S8, nits N1, N5 to N10).
  1. Requirement references in code and schema name their spec when it is not SPEC-0005:
     "SPEC-0014 Rnn"; a bare "Rnn" is a requirement of SPEC-0005.
  2. The conventions of R46 and R50 agree in number with their subject: a plural item
     (shareholder loans, receivables, payables, provisions, prepayments and accrued income,
     accruals and deferred income) takes "are", "their"; a singular one "is", "its".
  3. Naming rule of the "of which" parts: an "of which" part is named after its item (`trade`,
     `financial_debt`, `shareholder_loans`, `subscribed_capital_unpaid`, …); the derivative part
     of provisions keeps `of_which_derivative_liabilities`, whose bare name would read as a
     separate item. No field is renamed.
  4. The fix of the `FM-E026` of R12 (M1) names `total_assets` and
     `total_liabilities_and_equity`, whose relation of R7 locates the item that differs; the
     relation `shareholder_loans_split_parts_beyond_one_year` reported `not_checked` names the
     `beyond_one_year` pointer of each `financial_debt` part that does not give it.
  5. The methodology page states that amendments J, K and L change amounts (numerical changes of
     versions 4 and 5, the migration guide), names the equity items A.I to A.X and `basis_note` of the
     bridge items (null: the carrying amount needs no note).
- **R61** — Promotion checks (review S10). `scripts/method_status.py` SHALL report a spec whose
  section "Open questions" holds an item marked open (its bold title says "Open") as missing
  evidence for promotion, with a test.
- **R62** — Numbering of the payables to group companies (nit N11). The numbering D.9 to
  D.11-bis of art. 2424 is stated "to verify" until it is checked against the official text
  (Normattiva or Gazzetta Ufficiale); the reservation is removed, with the source, only when
  verified. On 2026-12-23 and again on 2026-12-24 neither site could be read from the
  implementation environment, so the reservation stays.

### Computability, defaults and checks (amendment L)
Rows that amendment L changes. Pointers of outputs below `/value/years/<j>`; inputs below
`/years/<i>`.

| Output | Inputs it needs | When an input is missing | Checks it takes part in |
| --- | --- | --- | --- |
| Every output of `income_statement` | the income statement of the year | not computed, `missing_input`; `income_from_operating_investments`, zero before, with `/years/<i>/statutory/income_statement` (or `reclassified`) (R52) | none |
| Every output of `balance_sheet` and `current_non_current` | the balance sheet of the year | not computed, `missing_input`; the lists of non-operating assets, quasi-equity and debt-like items, their totals and line B of the ESMA view, zero or empty before, with `/years/<i>/<form>/balance_sheet` (R52) | none |
| `financing_result` and the layers below it | C17-bis, or both exchange parts (R53) | not computed with the pointer of C17-bis when neither is given | `financial_income_and_charges_total` with C17-bis derived (R53) |
| `current_non_current/non_current_liabilities`, `fixed_assets` | the parts beyond one year of B, C, assets D, liabilities E, given with or without their totals (R55) | not computed with the `beyond_one_year` or the total pointer of the node that gives neither | `*_beyond_one_year`: `not_checked` without the total |
| Items of R51 not given | none | taken as zero, stated (R51); not in `meta.defaults_applied` | not a side of a relation |

## Conventions and parameters

| Convention | Options | Default | Source |
| --- | --- | --- | --- |
| Years | oldest first; dates optional, checked when consecutive entries have them; month-end closings one year apart are consecutive | order assumed and reported when a date is missing | Art. 2423-ter (V2); end-of-month rule of SPEC-0010 |
| Defaults | every `default` destination and the defaults of the two write-down treatments (R17, A4) listed in `meta.defaults_applied` | fixed | R8; SPEC-0001 Decision 24 |
| Input form per year | `statutory`, `reclassified` | one per year | Decision 1, revision 5 |
| Missing input | output null, listed in `not_computed`; a statement not given leaves every output of that statement null (R52) | never zero, never an error | Revision 5; R52 |
| Checks | exact, only when both sides are given | not checked otherwise, reported | Decision 2 |
| Layout (statutory) | `ordinary`, `abridged`, `micro_entity` | optional, echoed; no number depends on it | Art. 2424, 2425, 2435-bis, 2435-ter |
| Signs | as presented in the statutory layouts | fixed | Decision 3; OIC 12 (V12) |
| Treatments; adjustments | stated once; adjustment amounts per year; overrides for B.III and shareholder loans | fixed | Revision 4 |
| Provisions B, TFR C | `operating_provision`; `debt_like` by adjustment | default | Decision 5; ESMA32-382-1138 guideline 39 (V15) |
| Item A not given | taken as zero, stated per year in the conventions (R51); not a default of the schema, nothing in `meta.defaults_applied` | fixed, stated | D1; L1 |
| "Of which" parts not given (A and D within C.II, E within D, derivatives within B) | none, stated per year in the conventions; separate lines D and E taken as zero when prepayments or accruals are presented within C.II or D, also stated (R51) | fixed, stated | D2; M2; L1 |
| C17-bis not given with both exchange parts (L3) | derived as gains − losses and used as given (R53) | fixed, stated | R35; R53 |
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
| Payables to group companies (D.9 to D.11-bis) (H1) | operating working capital; financial part to gross debt of the net financial position by `intercompany_financing`, with its maturity | operating working capital, stated | D6; art. 2424 D (V3, numbering to verify, R62) |
| C17-bis in a `non_recurring` adjustment (H2) | signed part; within exchange gains or losses when given (R35), otherwise with the sign of C17-bis, at most its size | fixed | E7; art. 2425 C17-bis (V5) |
| Hedging derivative assets within C.III (H3, R36) | functional: in the net financial position, own component (D3); ESMA: out of line C, reconciling item | none taken out when not given, stated | D3; P4 |
| Views of the net financial position (H3) | functional (R13); `esma` added on request | functional only | P4; ESMA32-382-1138 guideline 39 (V15) |
| ESMA lines B; C; E and F; I and J (H3) | B zero, C.IV in A; C.III less non-operating parts and hedging derivative assets in C; E and F reported as G, I and J as their sum, declared in `not_separable` | fixed, stated | Appendix D; Open questions 5 (decided), 7 |
| ESMA placement of shareholder loans, derivative liabilities, accrued interest, tax instalments (H3) | `financial_debt`, `non_current_trade_and_other_payables` (not for accrued interest), `excluded`, declared in `esma_placements` | none: an item not zero without its placement leaves its lines `choice_required` | R30; Guideline 39 paragraphs 180, 183; Open question 6 (decided) |
| Functional to ESMA reconciliation (H3) | operating cash, non-current financial assets, hedging derivative assets within C.III, shareholder loans treated as quasi-equity (once verified) | fixed, stated | R32; P4 |
| Changes between years (I) | amount of the later year − amount of the earlier year, as returned, signed as the amount (positive for an increase; net financial position: more net debt); one entry per pair of consecutive years in chronological order; empty list for one year | fixed, stated (K1, K2) | R23, R37; sign of `change_in_net_working_capital` (SPEC-0001) |
| Change not computed (I) | null, listed with the reason, missing inputs and permitted values of the year amounts it needs; beyond the decimal range, listed `out_of_range` with the balance sheet inputs of both years | never zero, never derived from other changes, never `FM-E008` | R6, R38 |
| Capital expenditure (I) | not estimated from the changes | fixed, stated (K3) | R23; future extension 4 |
| Funds invested and sources between years (I) | Δ total funds invested = Δ total sources, listed as a relation, `FM-E012` on a difference | fixed, stated (K4) | R12, R39 |
| Pairs that differ in form, layout or choices (I) | computed as returned; the difference stated | fixed, stated (K5 to K7) | R40; I7 (K7, no warning) |
| Amount given as zero without its split (J) | both parts zero, stated per year and node; not a default, nothing in `meta.defaults_applied`; the relation of R7 stays `not_checked` | fixed, stated (R46) | R3 and R7 (the only value); R43; OIC 12 practice basis of D1, D2, M2 (to verify) |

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
| `income_from_operating_investments` (P2) | C15, when B.III is given, not zero and wholly `operating` for the year | not computed with the treatment pointer when C15 and B.III are given and not zero and the treatment is missing (R8, A3); not computed with the C15 pointer when C15 is not given and B.III is operating or its treatment missing; zero when B.III is not `operating`, given as zero, not given or the year has no balance sheet (D2-IS, with a convention when the treatment is `operating`); zero with a convention under a split; not computed with the pointer of the income statement when the year gives none (R52) | none |
| `operating_profit` | the outputs above | not computed | reclassified `operating_profit_total`; reconciliation with A − B (internal invariant) |
| `investing_result` | investing parts of A5 and B14, C15 (unless operating, P2), C16, D18 − D19 (or total D), B10 c and B10 d when `investing` | not computed (C15 waits for the B.III treatment as above) | totals of C and D (R7) |
| `profit_before_financing_and_taxes` | operating profit, investing result | not computed | reclassified relation; reconciliation with A − B |
| `non_recurring_result` | the `non_recurring` adjustments of the year | zero with a convention when none applies; not computed when the year gives no income statement (E6) | none |
| `financing_result`, `interest_and_other_financial_charges` | C17, C17-bis (core), lease interest; `interest_cost` (P2) in the financing result only, which does not need B9 (D3-IS) | not computed | total C (R7); `interest_cost_within_personnel_costs` when an interest cost is given (`not_checked` without B9) |
| `profit_before_tax`, `net_income` | the layers above; item 20 | not computed | `profit_before_tax_total`, `profit_or_loss_for_the_year_total` (R7); R19 identities with the lease exception (E4, internal invariants) |
| `reconciliations` | A − B (given, or totals A and B, or their items) and the subtotal | not computed; in the reclassified form, not computed with no pointer to give | internal invariant (`FM-E012`) |
| Treatments `write_downs_of_receivables`, `write_downs_of_fixed_assets` | none | documented default `operating`, filled in and listed whenever a statutory year gives an income statement (E3, P1, A4) | none |
| Destinations of A5, B14, B10 c, B10 d | the aggregate given | documented default destination, listed while the treatment is not stated (R8) | none |
| `non_recurring_result`, `financing_result` with a signed C17-bis part (H2) | C17-bis and the signed `amount` | as R10 for a missing source (unchanged) | the part within what remains of the exchange gains or losses (R35), or of C17-bis by sign and size (R28) (`FM-E026`) |
| `exchange_gains`, `exchange_losses` (R35, inputs) | none | no default; with two of the three of C17-bis, the third derived and stated; with one alone, not used, stated | `exchange_gains_and_losses_of_which`, only for a year that gives a part |

### Computability, defaults and checks (amendment H, balance sheet)
Pointers of outputs are below `/value/years/<j>/balance_sheet/sources/net_financial_position`;
inputs below `/years/<i>/statutory/balance_sheet`.

| Output | Inputs it needs | When an input is missing | Checks it takes part in |
| --- | --- | --- | --- |
| Composition component and `position.gross_debt` with an `intercompany_financing` entry (H1) | the entry; `payables.financial_debt` and `shareholder_loans` as today | as R13 today; the entry adds nothing when the functional position is not computed | remainder of payables D (R10); `intercompany_financing_within_group_payables`, `not_checked` without the named line |
| `payables.to_subsidiaries`, `to_associates`, `to_parents`, `to_sister_companies` (H1, inputs) | none | no default, not listed; only the check of R26 item 2 is `not_checked` | `payables_to_group_companies_within_payables`: each, and their sum, within `payables.total` when both sides are given; listed only for a year that gives a line |
| `esma_view.cash` (A), `liquidity` (D) | `cash` (C.IV); for D also `current_financial_assets` and the `financial_receivable` entries `within_one_year` | not computed, `missing_input` | none |
| `esma_view.cash_equivalents` (B) | none | zero by fixed mapping, stated (Open question 7, part a, decided on 2026-12-19); with no balance sheet in the year, not computed with the pointer of the balance sheet (R52) | none |
| `esma_view.other_current_financial_assets` (C) | `current_financial_assets` (C.III); `financial_receivable` entries `within_one_year`; `hedging_derivative_assets_within_current_financial_assets` when given (R36) | not computed, `missing_input` (C.III); hedging input not given: none taken out, stated | `hedging_derivative_assets_within_current_financial_assets`, only when given |
| `esma_view.current_financial_indebtedness` (G = E + F) | the current parts of `financial_debt` and of `lease` liabilities; the current parts of the items placed `financial_debt` (R30) | not computed, `missing_input` with the `beyond_one_year` pointers; `choice_required` while an item not zero that could enter G has no placement (R30) | none |
| `esma_view.non_current_financial_debt_and_debt_instruments` (I + J) | the non-current parts of the same items; derivative liabilities placed `financial_debt` | as G; also `choice_required` for the treatment `derivative_liabilities` when they are not placed or placed `financial_debt` | none |
| `esma_view.not_separable` | none | always the two entries (E, F in G; I, J in the I + J field) when `esma_view` is returned | none |
| `esma_view.non_current_trade_and_other_payables` (K) | `non_current_trade_payables` entries; the items placed `non_current_trade_and_other_payables`, for loans their part beyond one year | not computed, `missing_input` with the pointer of the balance sheet when the year gives none, or with the `beyond_one_year` pointer of shareholder loans placed in K; zero when the year gives a balance sheet and nothing is placed in K, stated; `choice_required` as G | none |
| `esma_view.non_current_financial_indebtedness` (L), `net_current_financial_indebtedness` (H), `total_financial_indebtedness` (M) | the lines above; for L and M also the treatment `derivative_liabilities` when derivative liabilities are given and not zero | not computed, `missing_input` (union of the lines' pointers); `choice_required` for that treatment (R8); `not_applicable` under the rule of R30 | none |
| `esma_view.reconciliation` | M and the functional `total` | not computed, `missing_input` or `choice_required` as M | internal invariant `start` + Σ `lines` = `end` (`FM-E012`) |
| `esma_view` in a reclassified year | the composition, which a reclassified year does not give | null, `not_applicable` | none |
| `esma_view` not requested | none | absent; nothing listed (R29) | none |

### Computability, defaults and checks (amendment I, changes between years)
Pointers of outputs are below `/value/changes/<p>`; the amounts they need are below
`/value/years/<j>/balance_sheet` for the earlier year (`j = p`) and the later year
(`j = p + 1`). No change has a default: no row of this table admits zero or any other value for
a missing amount.

| Output | Inputs it needs | When an input is missing | Checks it takes part in |
| --- | --- | --- | --- |
| `changes` | two or more years | one year: the empty list, stated (K2); never absent | none |
| `from_date`, `to_date` | the dates of the two years | never missing: with two or more years every date is required (SPEC-0014 R19) | none |
| `from_label`, `to_label` | the labels of the two years | null when not given; no number depends on them | none |
| `change_in_operating_fixed_assets`, `change_in_operating_working_capital`, `change_in_operating_provisions`, `change_in_invested_capital` | the amount of the same name in both years (`operating/...`) | null, listed by R38 with the entries of the year amounts (a missing treatment gives `choice_required`) | none |
| `change_in_non_operating_assets` (I5) | `non_operating_assets_total` of both years | as above | none |
| `change_in_total_funds_invested` | `total_funds_invested` of both years | as above | `change_in_funds_invested_equals_change_in_sources` |
| `change_in_equity`, `change_in_net_financial_position` | `sources/equity`, `sources/net_financial_position/total` of both years | as above | none |
| `change_in_quasi_equity_items`, `change_in_debt_like_items` (I5) | `sources/quasi_equity_items_total`, `sources/debt_like_items_total` of both years | as above | none |
| `change_in_total_sources` | `sources/total_sources` of both years | as above | `change_in_funds_invested_equals_change_in_sources` |
| Relation `change_in_funds_invested_equals_change_in_sources` | the two changes above | `not_checked` when either is null | internal invariant: `FM-E012` on a difference (R39) |

### Computability, defaults and checks (amendment J)
Rows that amendment J changes. Pointers of outputs are below `/value/years/<j>`; inputs below
`/years/<i>/statutory/balance_sheet`. "Zero" means given as zero (R43).

| Output | Inputs it needs | When an input is missing | Checks it takes part in |
| --- | --- | --- | --- |
| `balance_sheet/sources/net_financial_position/current`, `non_current` | every component of the net financial position with its part beyond one year: `payables.financial_debt` and its `beyond_one_year`; shareholder loans with the destination `financial_debt` and their `beyond_one_year` (or of each split part); the other components as today | split not given and amount zero: the part is zero, stated (R43, R46); split not given and amount not zero: not computed, `missing_input` with the `beyond_one_year` pointer (unchanged); amount not given: not computed with the amount's pointer (unchanged) | `financial_debt_beyond_one_year`, `shareholder_loans_beyond_one_year`, `shareholder_loans_split_parts_beyond_one_year`: `FM-E026` when a given part exceeds a zero amount (R44); `not_checked` when the split is not given |
| `current` and `non_current` of a component of `composition` | as above, for that component | as above; null only with an entry of the total or of the parts | as above |
| `esma_view` lines G, H, I + J, L | as R30, with the parts of financial debt (item 1) | as above; M as today; a zero shareholder loan has no row in the ESMA view already in version 4 (R30), so its lines do not change | none new |
| `current_non_current` outputs that read C.II or D | `receivables.beyond_one_year`, `payables.beyond_one_year` | zero amount without split: parts zero, stated; otherwise as today | `receivables_beyond_one_year`, `payables_beyond_one_year` as above |
| `current_non_current` outputs that read B, C, assets D, liabilities E | their `beyond_one_year` | zero amount without split: parts zero, the convention of R46 replaces that of R15 (same value); non-zero amount without split: R15 unchanged | the four `*_beyond_one_year` relations as above |

### Computability, defaults and checks (amendment K)
Rows that amendment K changes. Pointers as in amendment J; "zero" means given as zero.

| Output | Inputs it needs | When an input is missing | Checks it takes part in |
| --- | --- | --- | --- |
| `balance_sheet/sources/net_financial_position/total`, `current`, `non_current` and the components of financial debt and of shareholder loans | `payables.financial_debt`; `payables.shareholder_loans` with its treatment when not zero; the other components as today | part not given and `payables.total` zero: the part is zero with zero parts, stated (R48, R50); part not given and `payables.total` not zero or not given: not computed, `missing_input` with the pointer of the part (unchanged, R49 item 2) | `payables_of_which`: `FM-E026` when a given part exceeds a zero D (R49 item 1); `financial_debt_beyond_one_year`, `shareholder_loans_beyond_one_year`: `not_checked` for a part not given; `shareholder_loans_split` against the zero loans, side `payables/total` (R48 item 3) |
| `operating_working_capital` (remainder of payables D) and every output computed from it | `payables.total`, `financial_debt`, `shareholder_loans` | as above | as above |
| `esma_view` lines of financial debt (G, H, I + J, L, M) | as R30, with financial debt taken as zero | as above | none new |
| `trade_working_capital` | `receivables.trade`, `inventories`, `payables.trade` | trade part not given and its aggregate zero: the part is zero, stated (R48 item 5); trade part not given and its aggregate not zero or not given: not computed, `missing_input` with the pointer of the part (unchanged) | `receivables_of_which`, `payables_of_which`: `FM-E026` when a given trade part exceeds a zero aggregate (R49 item 1) |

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
- **AC6** (R2, R23; as amended by I) — Golden `three-years.yaml`, with the input of
  `dates-out-of-order-three-years.yaml` (years given 2024, 2022, 2023), returns two entries:
  `changes/0` from 2022-12-31 to 2023-12-31 and `changes/1` from 2023-12-31 to 2024-12-31, labels
  "2022", "2023", "2024"; in each, operating fixed assets 1,020,000, operating working capital
  680,000, operating provisions 240,000, invested capital 1,460,000, non-operating assets
  150,000, total funds invested 1,610,000, equity 900,000, quasi-equity items 0, net financial
  position 710,000, debt-like items 0, total sources 1,610,000 (the differences of the expected
  values of that file, which come from the reference script); the relation of R39 `reconciled`
  for both pairs. Properties (random valid inputs of three or more years): for every field, the
  sum of the changes over the pairs equals the amount of the last year − the amount of the first
  when every year computes it; the three identities of R37 item 3 hold for every pair where their
  terms are computed. Golden `one-year-no-date.yaml` returns `changes` `[]` and the conventions
  of the single year and K2.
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
- **AC14** (R12, R16; as amended by I3) — At least one synthetic example of the balance sheet and
  one of the income statement, each built on the structure of a worked example of an accredited
  source named in the golden file with edition and chapter or page (I8 as amended on
  2026-12-22: the structure of CNDCEC and Confindustria, "La relazione sulla gestione", June
  2018, pages 32 and 33 for the income statement and page 37 with its footnote on page 38 for
  the net financial position, the figures synthetic and declared so; Koller et al. for the
  operating and financing split; each difference between that structure and the mapping of the
  case stated in the file),
  with every number changed, re-derived by hand in the file and by the reference script, match
  exactly (Decision 16 as amended by I3).

### Acceptance criteria of amendment H
Every new golden case compares exactly (tolerance 0). The worked figures of AC15 to AC19 and
AC25 use the company of the methodology page example (AC20 to AC22 use a reduced year, stated
there, without the items whose ESMA placement the analyst declares) (payables D 1,650,000, of
which financial debt 900,000 with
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
  raises operating working capital by x (Appendix B.1: the remainder of payables D it deducts
  falls by x; corrected on 2026-12-19), and leaves `total_funds_invested` − sources at zero;
  every golden case of the method on `origin/main` gives the same value, checks, `not_computed`
  entries and defaults (they have no such entry and no new line).
- **AC18** (R28) — Golden `non-recurring-exchange-loss.yaml`: the income statement of the
  methodology page (C17-bis −1,000) with a `non_recurring` entry of C17-bis −600 gives
  `non_recurring_result` −600, `financing_result` −60,400 (C17-bis core −400), the same
  `profit_before_financing_and_taxes` (275,000), `profit_before_tax` 214,000 and `net_income`
  150,000 (item 21) as without it; the explain step says "part of an exchange loss". A
  positive entry of 400 on a C17-bis of +1,000 still behaves as today.
- **AC19** (R28) — Golden error cases, `FM-E026`: +600 on C17-bis −1,000 (opposite sign);
  −1,500 on C17-bis −1,000 (larger than its size); −700 after an earlier entry of −600 on the
  same C17-bis (larger than what remains). `FM-E001` `sign`: −600 on `services` (B7).
- **AC20** (R29, R30, R32) — Golden `esma-view.yaml`, a statutory year that gives only what the
  net financial position needs, with no item whose ESMA placement is declared (best effort, as the
  third example of the methodology page): `financial_fixed_assets` 0, `current_financial_assets`
  60,000, `cash` 240,000, `payables.financial_debt` 900,000 with 550,000 beyond one year,
  `payables.shareholder_loans` 0, derivative liabilities not given (none, D2), and
  `net_financial_position_views` `["esma"]`: A 240,000; B 0; C 60,000; D 300,000; G 350,000;
  H 50,000; I + J 550,000; K 0; L 550,000; M 600,000; `not_separable` with its two entries
  (`["E", "F"]` in G, `["I", "J"]` in the I + J field); functional total 600,000; the
  reconciliation has no line and `start` = `end` = 600,000.
- **AC21** (R30, R32, R36) — Golden `esma-view-reconciling-items.yaml`, the AC20 year with
  `financial_fixed_assets` 150,000 treated `financial_asset`, an `operating_cash` entry of
  40,000 and `hedging_derivative_assets_within_current_financial_assets` 5,000: functional total
  490,000 (900,000 − 200,000 − 55,000 − 5,000 − 150,000), with the hedging derivative assets as
  their own component; ESMA A 240,000, C 55,000, D 295,000, G 350,000, H 55,000, L 550,000,
  M 605,000; reconciliation lines −40,000 (operating cash), +150,000 (B.III), +5,000 (hedging
  derivative assets), end 605,000. A third case adds a statutory payables total, an
  `intercompany_financing` entry (AC15) and a `non_current_trade_payables` entry of 30,000: the
  first is in G or in I + J by its maturity in both views, the second in K, and neither is a
  reconciling item.
- **AC22** (R30, R31) — Golden cases: without `payables.financial_debt.beyond_one_year`, G, H,
  I + J and L are not computed with that pointer while A to D and M are computed; with
  derivative liabilities given and their treatment missing, I + J, K, L and M are
  `choice_required`. Rule of R30 as amended on 2026-12-19: the AC20 year with
  `payables.shareholder_loans` 100,000 (50,000 beyond one year) treated `financial_debt` and no
  placement gives A to D and the functional total 700,000, while G, H, I + J, K, L, M and the
  reconciliation are null, `choice_required` with `/esma_placements/shareholder_loans`; placed
  `financial_debt` it gives G 400,000, I + J 600,000 and M 700,000; treated `quasi_equity` and
  placed in K it gives K 50,000 (the part beyond one year), M 650,000 and one reconciling line
  of +50,000, the 50,000 within one year staying outside the table (audit O1 of 2026-12-19);
  placed in K without its part beyond one year, K, L, M and the reconciliation are
  `missing_input` with that pointer. Audit O2: the AC21 year with two `intercompany_financing`
  entries on `parents` (80,000 beyond and 30,000 within one year) and no placement leaves G to M
  `choice_required` with `/esma_placements/intercompany_financing` (values `financial_debt` and
  `non_current_trade_and_other_payables`); placed in K it gives K 80,000, M 680,000 and a line
  of −30,000 against the functional 710,000. Review B1: tax instalments due within one year
  without a placement are offered `financial_debt` and `excluded` only. Review S1: derivative
  liabilities placed `financial_debt` with their treatment missing hold back I + J, L and M,
  not K. Derivative
  liabilities of 10,000 placed `excluded` give M 600,000 against the functional 610,000; tax
  instalments of 20,000 beyond one year placed in K give K 20,000 and a line of +20,000;
  accrued interest of 3,000 placed `financial_debt` gives G 353,000. A statutory year without a
  balance sheet gives K null, `missing_input`. A reclassified year with `esma` requested gives
  `esma_view` null, `not_applicable`; `esma` not requested gives no field and no
  `not_computed` entry (the two reclassified golden files that count `not_computed` are
  unchanged). `FM-E001`: a placement without the ESMA view (`requires`), accrued interest in K
  (`enum`), shareholder loans `excluded` (`enum`), tax instalments due within one year in K
  (`conflict`).
  `FM-E001`: an unknown view (`enum`), a repeated view (`duplicate`).
- **AC23** (R32, R33) — Properties: M = H + L; D = A + B + C; H = G − D; L = (I + J) + K;
  `start` + Σ `lines` = `end`; the functional block is identical with and without `esma`
  requested, and with and without the hedging input (same total). Unit test: every convention of
  R33 appears when it applies.
- **AC24** (R34) — A test of `scripts/schema_snapshots.py`, written first: a tagged `oneOf` with
  one member added is additive, with one member removed or its tag changed is breaking. Then the
  script reports the change of `v3.json` and `v3.output.json` as additive; `schemas/index.json`
  keeps `current` 3; every existing golden case of the method passes unchanged.
- **AC25** (R35) — Golden `non-recurring-exchange-loss-within-net-gain.yaml`: the income
  statement of the methodology page with C17-bis +1,000 (item 21 152,000), `exchange_gains`
  5,000 and `exchange_losses` 4,000, and a `non_recurring` entry of C17-bis −3,000:
  `non_recurring_result` −3,000, `financing_result` −56,000 (C17-bis core 4,000),
  `profit_before_tax` 216,000 and `net_income` 152,000 as without the entry; the check
  `exchange_gains_and_losses_of_which` `reconciled`. With only C17-bis and `exchange_gains`
  given, `exchange_losses` is derived as 4,000 with its step and convention, and the result is
  the same. Error cases, `FM-E026`: gains − losses ≠ C17-bis; −4,500 (above the losses); +6,000
  (above the gains); a derived part below zero (C17-bis +1,000 with `exchange_gains` 500).
  `FM-E001` `sign`: a negative `exchange_losses`. Without the parts, −3,000 on C17-bis +1,000
  stays `FM-E026` (R28).
- **AC26** (R36) — Golden error cases, `FM-E026`: hedging derivative assets above C.III; a
  `non_operating_asset` entry of C.III above C.III − the hedging derivative assets. `FM-E001`
  `sign`: a negative hedging input. Without the input, the AC20 year states that no hedging
  derivative assets were taken out of line C.

### Acceptance criteria of amendment I
Every new golden case compares exactly (tolerance 0). The figures below are differences of
expected values already on `origin/main` (`adjustments-flat-two-years.yaml`,
`dates-out-of-order-three-years.yaml`, which come from `scripts/reference_statements.py`),
re-derived by hand here; they SHALL be confirmed by the reference script extended from this
amendment before the engine code (test first).

- **AC27** (R23, R37, R39, R41) — Golden `changes-two-years.yaml`, with the input of
  `adjustments-flat-two-years.yaml`: one entry, `from_date` 2023-12-31, `to_date` 2024-12-31,
  `from_label` "2023", `to_label` "2024"; operating fixed assets 1,020,000 (2,040,000 −
  1,020,000), operating working capital 710,000 (1,430,000 − 720,000), operating provisions
  240,000, invested capital 1,490,000, non-operating assets 150,000, total funds invested
  1,640,000, equity 900,000, quasi-equity items 0, net financial position 740,000 (1,490,000 −
  750,000), debt-like items 0, total sources 1,640,000; the relation
  `change_in_funds_invested_equals_change_in_sources` `reconciled` at `/value/changes/0` with
  no pointers; the step of the operating working capital has the formula with 1430000 and
  720000 substituted; no entry of `diagnostics.not_computed` below `/value/changes`.
- **AC28** (R38) — Golden cases of best effort:
  1. `changes-best-effort.yaml`: the AC27 input without `payables.financial_debt` in the 2023
     year. The changes of operating fixed assets (1,020,000), operating provisions (240,000),
     non-operating assets (150,000) and equity (900,000) are computed; those of operating working
     capital, invested capital, total funds invested, net financial position and total sources
     are null, each listed with the `reason_code` and `missing_any_of` of the 2023 amount it
     needs in the same result; quasi-equity and debt-like items as the reference gives; the
     relation of R39 `not_checked`.
  2. `changes-choice-required.yaml`: the AC27 input without `treatments.financial_fixed_assets`
     (B.III not zero in both years): the changes that need B.III are `choice_required`, with
     `missing_any_of` built by R38 item 2 and `permitted` naming
     `/treatments/financial_fixed_assets` once.
  3. `changes-year-without-form.yaml`: three dated years, the middle one with no form: in both
     entries of `changes` every change is null, listed with the pointers of the middle year,
     except the changes of quasi-equity items and debt-like items, which are 0 because a year
     without a form returns those totals as 0, as version 3 does (R42 item 3; clarified on
     2026-12-21); both relations `not_checked`; the first and last years are computed as in AC6.
  4. Unit tests of R38 item 2: one entry `not_applicable` and the other `missing_input` give
     `not_applicable` with no `missing_any_of`; the order of the cross product and the removal of
     a repeated set; `permitted` listed once per pointer. A null amount without its entry is
     `FM-E012`.
- **AC29** (R40, AC3) — Golden cases:
  1. `changes-mixed-forms.yaml`: the AC27 input with the 2024 year given in the reclassified form
     with the totals that the statutory 2024 year returns in AC27, and without the 2024
     `operating_cash` entry (an adjustment on a reclassified year is `FM-E001`, R5; its effect is
     already in those totals): the same changes as AC27, and the convention K5 for the pair.
  2. `changes-layouts.yaml`: the AC27 input with the 2024 layout `abridged`: the same changes, and
     K6.
  3. `changes-adjustment-one-year.yaml`: the AC27 input without the 2023 `operating_cash` entry:
     2023 operating working capital 680,000 and net financial position 710,000 (as the 2022 year
     of `dates-out-of-order-three-years.yaml`, the same company), so operating working capital
     750,000, invested capital 1,530,000, total funds invested 1,680,000, net financial position
     780,000, total sources 1,680,000, the other changes as AC27; K7 names the adjustment
     "Minimum operating cash" for 2024 only (I7); no warning is added.
- **AC30** (R39) — Unit test: the relation with two computed changes that differ returns
  `FM-E012` naming `change_in_funds_invested_equals_change_in_sources`; the pair checks are
  ordered by pointer with the checks of the years (SPEC-0013 R9), so they come first, in pair
  order (decided on 2026-12-21).
- **AC31** (R41, R24) — Unit tests: every convention K1 to K7 appears when it applies and only
  then; one step per change computed, in pair and table order, none for a change not computed;
  two runs give identical output; no boolean in the output schema of `changes`.
- **AC32** (R42) — Regression test: every golden case of the method on `origin/main`, and every
  seeded call of `python/tests/test_reference_statements.py`, gives under version 4 the same
  `value.years`, `value.amounts_unit`, `meta.defaults_applied`, checks of each year and outputs
  not computed of each year as under version 3; the only differences are those of R42 item 4 and
  the field `changes`. The golden files on `origin/main` that assert a count of
  `diagnostics.not_computed` or `diagnostics.checks` with two or more years are listed in the pull
  request with their counts under version 4. `scripts/schema_snapshots.py` reports
  `v4.json` equal in content to `v3.json` and `v4.output.json` additive against
  `v3.output.json`; `v3.json` and `v3.output.json` are unchanged; `history.json` lists version 4
  `unreleased`.
- **AC33** (R20) — Contract test through `registry::evaluate`: `change_in_operating_working_capital`
  of `changes/0` of AC27 is accepted as `change_in_net_working_capital` of `dcf.free_cash_flows`
  for the later year, unchanged, together with `operating_profit` and
  `depreciation_and_amortisation` of that year (AC9).
- **AC34** (R37, I3) — Golden `synthetic-oic10-two-years.yaml`: a synthetic two-year company built
  on the structure of OIC 10 (December 2016), Appendix A, Schema 1 (indirect method), with every
  number changed and the balance sheets balanced, so that it is not a copy; the file names the
  source and states the changes. The changes of operating working capital, operating provisions,
  operating fixed assets, equity and net financial position match the reference script and the
  hand derivation in the file. It replaces the anonymised practitioner case of T35 (I3).
- **AC35** (R37 item 2, R38 item 4, R42; decided on 2026-12-21) — Unit test: two reclassified
  years with equity −79228162514264337593543950335 and +79228162514264337593543950335 return
  both years as version 3 returns them, `change_in_equity` null with its entry `out_of_range`
  at `/value/changes/0/change_in_equity` naming the two balance sheet inputs, no step for it,
  the relation of R39 `not_checked`, and no error.

### Acceptance criteria of amendment J
Every new golden case compares exactly (tolerance 0). The figures are re-derived by hand here and
SHALL be confirmed by `scripts/reference_statements.py`, extended from R43 to R46 before the
engine code (test first).

- **AC36** (R43 item 2 of the table, R45, R46) — Golden `zero-shareholder-loans-without-split.yaml`
  (new file), the input of `synthetic-company-one-year.yaml` unchanged: net financial position
  total 500,000, `current` 0 (financial debt within one year 260,000 − C.IV 240,000 − C.III
  20,000) and `non_current` 500,000; the composition component of the shareholder loans with
  amount 0, `current` 0 and `non_current` 0; no entry of `diagnostics.not_computed` at
  `.../net_financial_position/current` or `non_current`; the relation
  `shareholder_loans_beyond_one_year` `not_checked`; no entry of `meta.defaults_applied` for
  `/years/0/statutory/balance_sheet/payables/shareholder_loans/beyond_one_year`; the convention
  "year 2025: shareholder loans (D.3) is given as zero without its part beyond one year: its
  parts within and beyond one year are zero (R43)". Independent source besides the reference:
  the lines of CNDCEC and Confindustria, "La relazione sulla gestione", June 2018, page 37 and
  footnote on page 38, as recorded in that file (current net financial indebtedness 0,
  non-current 500,000).
- **AC37** (R43 item 1, R30) — Golden `zero-financial-debt-esma-view.yaml` (new file): the AC20
  year with `payables.financial_debt` given as the one decimal `0`, `payables.shareholder_loans`
  100,000 with 50,000 beyond one year treated `financial_debt`, `esma_placements.shareholder_loans`
  `financial_debt` and `net_financial_position_views` `["esma"]`: functional total −200,000
  (100,000 − 240,000 − 60,000), `current` −250,000 (50,000 − 300,000), `non_current` 50,000;
  ESMA A 240,000, B 0, C 60,000, D 300,000, G 50,000, H −250,000, I + J 50,000, K 0, L 50,000,
  M −200,000; reconciliation with no line, `start` = `end` = −200,000; the convention of R46 for
  financial debt.
- **AC38** (R44, R45 item 4) — Golden error cases (new files), `FM-E026` naming both pointers,
  both amounts, the difference and the fix of its relation (R44): `payables.financial_debt` `{total:
  0, beyond_one_year: 10000}` under `financial_debt_beyond_one_year`; `payables.shareholder_loans`
  `{total: 0, beyond_one_year: 10000}` under `shareholder_loans_beyond_one_year`; a split part of
  amount 0 with `beyond_one_year` 1 under `shareholder_loans_split_parts_beyond_one_year`. `FM-E001`
  `sign`: `beyond_one_year` −1 on a zero amount. Unit test (the ESMA side is already golden
  `esma-view-maturity-missing.yaml`, AC22): the AC20 year with
  `payables.financial_debt.total` 900,000 and no split keeps `current` and `non_current` null,
  each listed `missing_input` with one set in `missing_any_of`, the pointer
  `/years/0/statutory/balance_sheet/payables/financial_debt/beyond_one_year` (never a dead end:
  the result names the one input to give).
- **AC39** (R43 items 3 to 9, R46) — Rust unit tests through `registry::evaluate`: a split part
  of amount 0 with the destination `financial_debt` and no split gives its component parts 0 and
  the convention naming its label; `receivables.total` 0 and `payables.total` 0 without their
  splits give the `current_non_current` outputs that read them, with one convention each;
  `provisions`, `employee_severance_indemnity`, `prepayments_and_accrued_income` and
  `accruals_and_deferred_income` with total 0 and no split give the same values as version 4 on
  `main` and the convention of R46 in place of that of R15, which still appears for a non-zero
  amount without its split; a value `0.00` behaves as `0`; a zero loan with no treatment or
  `quasi_equity` gives the same result as version 4 on `main`.
- **AC40** (R43 to R45) — Properties (Rust, `proptest`, random valid statutory years): giving
  `beyond_one_year: 0` explicitly on a node given as zero gives the same `value`,
  `diagnostics.not_computed` and `meta.defaults_applied` as leaving it out; only the conventions
  of R46 and the status of the relations of R44 (`reconciled` instead of `not_checked`) differ.
  No output of the net financial position or of `current_non_current` is null without an entry of
  `diagnostics.not_computed` (R6).
- **AC41** (R47) — Regression: `python/tests/test_statements_regression.py` passes unchanged
  against its base, confirmed by a run on 2026-12-22 (green): no golden file of the base gives a
  zero amount without its split, and the generator draws amounts in [0, 800,000) or more and
  gives `beyond_one_year` with the zero loans it sets on purpose, so a seed reaches R43 only by
  drawing an exact zero. If a seed does, work stops and the orchestrator reports it; the base is
  not rewritten. Its count test keeps
  `{"reclassified-current-non-current.yaml": {"not_computed": "52"}}`. `v3.json` and
  `v3.output.json` unchanged; `v4.json` and `v4.output.json` differ from them only as R47 items 4
  and 5 say, and `test_version_4_snapshots_are_those_of_r42` is amended to compare them without
  descriptions; `history.json` lists version 4 `unreleased`. The two golden files of R47 item 7
  were changed after the maintainer's yes for each on 2026-12-22, as stated there:
  `synthetic-company-one-year.yaml`, the comment and the expected values `current` 0 and
  `non_current` 500,000; `synthetic-oic10-two-years.yaml`, the count `not_computed` from 44 to
  40 and, by a second authorisation the same day, the 2024 `current` 45,000 and `non_current`
  560,000. Both pass with these values.

### Acceptance criteria of amendment K
Every new golden case compares exactly (tolerance 0). The figures are re-derived by hand here and
SHALL be confirmed by `scripts/reference_statements.py`, extended from R48 to R50 before the
engine code (test first).

- **AC42** (R48, R50) — Golden `zero-payables-without-financial-parts.yaml` (new file): the year
  of `example_company` of the reference (the company of the methodology page) with payables D
  given as `{total: 0, trade: 0}` and equity 2,550,000 (900,000 + 1,650,000, so that the balance
  sheet balances at 2,850,000): net financial position total −290,000 (financial debt 0 +
  shareholder loans 0 − C.III 60,000 − C.IV 240,000 + derivative liabilities 10,000 within B,
  treated `financial_liability`), `current` −300,000 and `non_current` 10,000;
  `current_non_current` `current_liabilities` 50,000 (liabilities E, read as current) and
  `non_current_liabilities` 250,000 (provisions B 70,000 and employee severance indemnity C
  180,000, read as non-current); no entry of `diagnostics.not_computed` at the net financial
  position or at `current_non_current` (the one entry of the balance sheet is
  `trade_working_capital`, for the trade receivables the company does not give); nothing in
  `meta.defaults_applied` for `payables/financial_debt` or `payables/shareholder_loans`; the
  conventions of R50 item 2 for financial debt and for shareholder loans, then that of R46 for
  payables (D).
- **AC43** (R49) — Golden error case (new file) `error-zero-payables-financial-debt.yaml`:
  payables `{total: 0, financial_debt: 10000}` is `FM-E026` under `payables_of_which`, with the
  pointers `.../payables/financial_debt/total` and `.../payables/total`. Rust unit test: both
  amounts (10,000 and 0), the difference 10,000 and the fix of R49 item 1. Rust unit test of R49
  item 2: the year of `example_company` with payables `{total: 1650000, beyond_one_year:
  600000, trade: 500000}` (no financial debt, no loans) keeps the net financial position total,
  `current` and `non_current` null, each listed `missing_input` with
  `.../payables/financial_debt` and `.../payables/shareholder_loans` in `missing_any_of`, and
  no convention of R50.
- **AC44** (R48 items 2 and 3, R50) — Rust unit tests through `registry::evaluate`: the year of
  `nfp_year` with payables `{total: 0}` and no treatment computes the net financial position
  total and its parts (−300,000, −300,000, 0) and states the convention of R8 for shareholder
  loans and both conventions of R50; with the treatment `financial_debt` the component of the
  loans has amount, `current` and `non_current` 0; a split override of the loans with two
  parts of amount 0 reconciles `shareholder_loans_split`; a split whose parts sum to 10,000 is
  `FM-E026` under `shareholder_loans_split` naming `.../payables/total`. Also the case of
  example_company with payables `{total: 0, financial_debt: 0, shareholder_loans: 0, trade: 0}`
  (equity 2,550,000), given rather than taken as zero: `current_liabilities` 50,000,
  `non_current_liabilities` 250,000, no entry of `diagnostics.not_computed` at the net
  financial position or at `current_non_current`, the conventions
  of R46 for financial debt, shareholder loans (treated `financial_debt`) and payables (D), and
  none of R50; the same case in the self-tests of the reference.
- **AC45** (R50) — Properties and comparison: the random comparison with the reference of
  amendment J (`python/tests/test_reference_statements.py`) reaches R48 for both parts, and the
  conventions of R50 equal the reference in their order; the property of AC40 holds with
  payables D given as zero and its parts absent. `python/tests/test_statements_regression.py`
  passes unchanged against its base, and no golden file on `origin/main` changes (R50 item 5).
  The random comparison also reaches both trade parts (R48 item 5).
- **AC46** (R48 item 5, R50; decision on Open question 21) — Golden
  `zero-receivables-and-payables-without-trade.yaml` (new file): the balance sheet of AC42
  with receivables C.II given as `{total: 0}`, payables D as `{total: 0}` and equity 1,600,000
  (2,550,000 − 950,000, so that total assets 1,900,000 equal total liabilities and equity):
  `trade_working_capital` 400,000 (trade receivables 0 + C.I 400,000 − trade payables 0),
  operating working capital 380,000 (400,000 + 30,000 − 50,000), invested capital 1,160,000,
  net financial position −290,000 (current −300,000, non-current 10,000), `current_non_current`
  fixed assets 1,170,000, current assets 730,000, total assets 1,900,000; no output of the
  balance sheet or of `current_non_current` not computed; nothing in `meta.defaults_applied`
  for a trade part; `receivables_of_which` and `payables_of_which` `not_checked`; the
  conventions in this order: R50 for financial debt and shareholder loans, R46 for C.II, R50
  for its trade part, R46 for D, R50 for its trade part.
- **AC47** (R49 for the trade parts) — Rust unit tests: the input of AC46 with `trade` 1 within
  C.II is `FM-E026` under `receivables_of_which`, within D under `payables_of_which`, each
  naming the pointers of the part and of the total, the amounts 1 and 0, the difference 1 and
  the fix of R49 item 1; the example company (C.II 950,000 without `trade`) keeps
  `trade_working_capital` not computed, `missing_input` with `.../receivables/trade`, and no
  convention of R50.

### Acceptance criteria of amendment L
Every new golden case compares exactly (tolerance 0). Its `source` is the audit reference written
from this spec alone by the promotion numerical audit of 2026-12-23 (L4; issue #543) for the
values it computes, otherwise a derivation by hand written in the file. The engine and the
repository reference `scripts/reference_statements.py` are changed by the same author in this
amendment, so the independent check of every value is the audit reference and the hand
derivations, not that script.

- **AC48** (R51) — Rust tests in `crates/fairmark-core/tests/statements_promotion.rs`: the input of
  `not-checked-funds-invested-equals-sources-statutory.yaml` (assets A not given) gives the same
  values as before, no entry of `meta.defaults_applied` at `.../subscribed_capital_unpaid`, and
  the convention "year 2024: subscribed capital unpaid (assets A) is not given: taken as zero
  (D1); give it to have total assets checked"; with `subscribed_capital_unpaid: "0"` given the
  convention is absent and `total_assets_total` is `reconciled`; the abridged company with
  assets D within C.II states the conventions of R51 item 1 for the "of which" parts not given
  and for the separate line D, in the order of art. 2424. Unit test: no field of the
  statutory balance sheet declares `default` in the published input schema. The property that
  an error never names an item taken as zero holds unchanged (AC of #279).
- **AC49** (R52) — Golden `year-without-income-statement.yaml` (new file): a statutory year with
  only a balance sheet and B.III treated `non_operating`: every output of `income_statement` null,
  `income_from_operating_investments` included, each in `diagnostics.not_computed` with
  `/years/0/statutory/income_statement` in `missing_any_of`. Golden
  `year-without-balance-sheet.yaml` (new file): a statutory year with only an income statement,
  B.III treated `operating` and shareholder loans `financial_debt`:
  `non_operating_assets_total`, `quasi_equity_items_total`, `debt_like_items_total` and the
  ESMA line B null, each listed with `/years/0/statutory/balance_sheet`; the income statement
  computed as before, `income_from_operating_investments` 0 (D2-IS).
- **AC50** (R53) — Golden `c17-bis-derived-from-parts.yaml` (new file): an income statement with
  C17 40,000, exchange gains 5,000 and exchange losses 3,000, C17-bis not given: C17-bis
  derived 2,000, `financing_result` −38,000 (2,000 − 40,000), profit before tax and net income
  computed by hand in the file; `exchange_gains_and_losses_of_which` `not_checked`.
- **AC51** (R54) — Golden error case `error-every-reconciliation-two-years.yaml` (new file): two
  dated years, the first with total B 1,170,001 against B.I + B.II + B.III 1,170,000, the second
  with equity total 900,000 against A.I to A.X 899,999: two entries of `FM-E026` in
  `error.errors`, one per year, in the canonical order (the pointers of `/years/0` first). Rust
  test: one year with two relations that differ (total C and the profit of A.IX) gives both
  entries; an adjustment larger than its source in one year and a total that differs in the
  other give both.
- **AC52** (R55) — Golden `provisions-beyond-one-year-without-total.yaml` (new file): the input
  of `not-checked-provisions-beyond-one-year.yaml`: `non_current_liabilities` 860,000 (80,000 +
  180,000 + 600,000 + 0), `current_liabilities` null with `.../provisions/total` in
  `missing_any_of`; the seeds 20261448, 20261460, 20261584, 7350508, 7350658 and 7350770 of the
  audit's random comparison give no difference on `current_non_current`. Rust test (R51 item
  1, audit finding M-1 of #545) on the audit's reproducer
  (`crates/fairmark-core/tests/fixtures/statements_m1_separate_line_without_total.json`, seeds
  20261263 and 20261518): a separate line E given with only `beyond_one_year` while its part
  within D is given is not taken as zero: `total_liabilities_and_equity_total` `not_checked`,
  operating working capital and `current_liabilities` null with `.../accruals_and_deferred_income/
  total` in `missing_any_of`, and no convention of M2 for it.
- **AC53** (R56) — Rust test: an `operating_cash` adjustment in a year without C.IV is not
  applied: `invested_capital` null with `.../cash` in `missing_any_of`, the convention naming the
  adjustment and `.../cash`, and no `FM-E026`.
- **AC54** (R57, R58) — Golden error cases (new files) `error-blank-year-label.yaml` (`FM-E001`
  `blank` at `/years/0/label`), `error-duplicate-year-labels.yaml` (`FM-E001` `duplicate` at
  `/years/1/label`), `error-duplicate-year-names.yaml` (labels "2024" and "2024 ": `FM-E001`
  `duplicate` at `/years/1/label`) and `error-override-without-form.yaml` (`FM-E001` `requires` at
  `/years/0/treatment_overrides`). Rust tests: a label equal to the date of another year is
  `duplicate` at that label; two years named by the same date give one error, `conflict`.
- **AC55** (R59) — Unit tests: `v5.output.json` declares `enum` for `kind`, `line` and
  `reported_in` and for the items of `esma_lines`; the serde name of every variant of
  `Adjustment` equals its `kind()` and the list `KINDS`.
- **AC56** (R60 to R62) — The texts of R60 in code, schema, page and spec; a test of
  `scripts/method_status.py` with an open question; `scripts/method_status.py check` green on
  this spec once questions 9 and 10 are closed.
- **AC57** — Regression: every golden case of `statements.reorganise` and the audit's random
  comparison (seeds 20261400 to 20261699 and 7350500 to 7350799) are rerun after every fix
  round; a difference from the audit reference is only one that L1 to L5 or R55 decide, each
  listed in the pull request; the golden files on `origin/main` whose expectations these
  decisions change are listed for the maintainer, with file, line, old and new value, and are
  not edited by the implementation. `python/tests/test_statements_regression.py` keeps its
  fixture (decision of the maintainer of 2026-12-24): a closed list of the changes of this
  amendment, by requirement and pointer pattern (R51, R52, R54, R55, R56, R60 items 1, 2 and 4), is
  written back before the comparison, any other difference still fails, and a test checks that
  a difference outside the list fails. For R54 the list is a map, written in the test, from
  each call refused with more than one `FM-E026` (19 golden cases, 26 seeded calls) to its
  entries (code and pointer, in order) and the one the fixture recorded.
- **AC58** (L4) — The reference of the numerical audit of 2026-12-23 is in the repository,
  `scripts/audit/statements_reference.py`, unchanged in behaviour (the same values as the
  audit's copy on every golden input and on 600 seeded requests), and
  `python/tests/test_statements_audit_reference.py` checks that it gives the values of the ESMA
  lines of two ESMA golden cases. The `source` of the ESMA golden files on `origin/main` was
  changed in commit 7d8073a, with the maintainer's authorisation of 2026-12-24. The audit's
  request generator is in the repository, `scripts/audit/statements_requests.py` (the same 600
  requests as the audit's copy), and the default test suite compares the engine with the audit
  reference on them: every difference is one of a closed list written in the test (R52, R53,
  R55, and an `FM-E001` of R57 or R58 that the reference does not make), and a test checks that
  the list explains nothing else.

## Interfaces
- **Method id:** `statements.reorganise`, available since issue #550 (preview before), listed
  under `"0005"` in `specs/method-evidence.yaml`; version 1 at its introduction, version 4
  after amendments I to K (never released), version 5 after amendment L (R1, L6).
- **Input:** `years`: list, oldest first, of `{label?, date?, statutory? | reclassified?,
  treatment_overrides?}`, with `statutory = {layout?, balance_sheet?, income_statement?}`;
  `treatments` (once): one destination per aggregate of R9, and optionally
  `write_downs_of_receivables` (`operating` by default after E3, or `investing`; R17) and
  `write_downs_of_fixed_assets` (`operating` by default, or `investing`; P1);
  `adjustments` (once):
  `{kind, label, reason, amounts: [one per year or null], ...}` in versions 1 and 2; from
  version 3 one flat entry per adjustment and year, `{kind, label, reason, date, amount, ...}`
  (SPEC-0014 R22 to R24).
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
- **Amendment H.** Commit scope `statements` (existing; the spec itself uses `specs`).
  - Input, additive: `payables.to_subsidiaries`, `to_associates`, `to_parents`,
    `to_sister_companies` (R25); adjustment kind `intercompany_financing` with `counterparty`
    and `maturity` (R26); root `net_financial_position_views` (R29); income statement
    `exchange_gains` and `exchange_losses` (R35); balance sheet
    `hedging_derivative_assets_within_current_financial_assets` (R36). Each new field derives
    `JsonSchema` with a doc comment stating its unit or its values, and
    `deny_unknown_fields` holds.
  - Input, domain widened: `amount` of `non_recurring` with `aggregate`
    `exchange_gains_and_losses` is signed (R28); its doc comment changes, the pattern already
    admits a sign.
  - Output, additive: `.../net_financial_position/esma_view` (R30 to R32, with `not_separable`),
    present only on request; a new value of the destination reported for an
    `intercompany_financing` entry; a new composition component for hedging derivative assets
    (R36), only when the input is given.
  - Tooling: `scripts/schema_snapshots.py` compares tagged `oneOf` members as an enumeration of
    their tags, with a test (R34, AC24).
  - Errors: no new code. `FM-E001` (`sign`, `missing`, `enum`, `duplicate`), `FM-E026` (the
    adjustment exceeds or contradicts what remains in its source; an "of which" line above its
    total), `FM-E012` (the ESMA reconciliation, a defect). `docs/en/reference/errors.md` gains
    the new situations in the rows of the existing codes.
  - Method version: 3, unchanged (R34).
  - Building blocks reused: the adjustment machinery of R10 (what remains, checks), the
    composition of R13, `Maturity`, `NfpComponent`, the reconciliation shape of R19, `Explain`,
    `crate::num`.
- **Amendment I.** Commit scope `statements` (existing; the spec itself uses `specs`, the
  snapshots `schemas`). No new scope.
  - Method version: 4 (R42); `meta.method_version` `"4"`.
  - Input: unchanged (R42 item 1).
  - Output, additive: `value.changes`, always present, a list; each item an object with every
    field always present:

    ```text
    {
      "from_date": "YYYY-MM-DD",            balance sheet date of the earlier year
      "to_date": "YYYY-MM-DD",              balance sheet date of the later year
      "from_label": string | null,          label of the earlier year as given
      "to_label": string | null,            label of the later year as given
      "change_in_operating_fixed_assets": decimal string | null,
      "change_in_operating_working_capital": decimal string | null,
      "change_in_operating_provisions": decimal string | null,
      "change_in_invested_capital": decimal string | null,
      "change_in_non_operating_assets": decimal string | null,
      "change_in_total_funds_invested": decimal string | null,
      "change_in_equity": decimal string | null,
      "change_in_quasi_equity_items": decimal string | null,
      "change_in_net_financial_position": decimal string | null,
      "change_in_debt_like_items": decimal string | null,
      "change_in_total_sources": decimal string | null
    }
    ```

    Each amount in currency units, stated in its description (output fields carry no
    `x-fairmark-unit` mark, which classifies input fields only, SPEC-0014 R29; clarified on
    2026-12-21), signed, positive for an increase, with a doc comment stating the amount it is the change of; the type derives
    `JsonSchema`; no boolean. Field order as above (R37), the three changes of I5 included.
  - Diagnostics: `diagnostics.not_computed` entries at `/value/changes/<p>/<field>` (R38); one
    relation per pair, `change_in_funds_invested_equals_change_in_sources` (R39). No new reason
    code, no warning code.
  - Errors: no new code and no new message text (I4). `FM-E012` (the relation of R39; a null
    year amount without its entry). A change beyond the decimal range is not an error but an
    entry `out_of_range` (R38 item 4).
  - Building blocks reused: the year outputs and their entries not computed (`NotComputedEntry`,
    `into_diagnostic`), `crate::num` checked subtraction, `Explain::step` and
    `Explain::convention`, the year names of the conventions (`year_name`), the check entry of
    `diagnostics.checks`.
- **Amendment J.** Commit scope `specs` for the spec; `statements` for the method and its
  tests, `schemas` for the snapshots, `docs` for the pages; all existing, no new scope.
  - Method version: 4, unchanged (R47); `meta.method_version` `"4"`.
  - Input: no field, type, constraint, enumeration or default changes; descriptions of the
    `beyond_one_year` fields of R43 updated (R47 item 4).
  - Output: no field changes; descriptions of `current` and `non_current` updated (R47 item 5).
  - Diagnostics: fewer entries of `diagnostics.not_computed` where R43 applies (R45); no new
    check, reason code or warning.
  - Errors: no new code and no new message text. `FM-E026` under the existing relations of R44;
    `FM-E001` `sign` unchanged.
  - Building blocks reused: `Partial` (`Partial::of` gains no variant: the zero is chosen where
    the split is read, `Reader::part`, `beyond_or` and the reading of the split in the net
    financial position, so the rule lives in one helper used by the nine nodes), `Component::split`,
    `Explain::convention`, `year_name`.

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
- Amendment H: on the methodology page, the limitation "Payables to group
  companies" (D6) is replaced by the `intercompany_financing` adjustment and its new lines; the
  limitation "Exchange differences" (E7, issue #251) is replaced by the signed C17-bis rule; the
  sentence "For an ESMA view (rows A to M) see the roadmap" of "Against the ESMA table" (P4) is
  replaced by the ESMA view, its table of lines, Appendix D and the reconciliation, with the
  limits that remain (B zero; E and F, I and J reported as their sums; items whose ESMA placement
  is still unverified are not placed, R30). The C17-bis "of which" inputs (R35) and the hedging
  derivative assets within C.III (R36) are documented with the inputs, checks and conventions.
  Rows of the adjustments, inputs, outputs, conventions and errors tables; one example per
  issue; "Verified against" lists the new golden cases. Glossary entries for "net financial
  indebtedness" (indebitamento finanziario netto, ESMA and Consob) and the line names; Italian
  edition by the translator; one release note fragment per issue, with its Italian translation.
- Amendment I: on the methodology page, the sentence "The exact changes between consecutive years
  come with a later build" is replaced by a section "Changes between years" (R23, R37 to R41:
  the table of fields, the sign rule, best effort, the relation of R39, pairs that differ, a
  worked example from AC27); rows of the outputs, conventions and checks tables; the row of R20
  for `change_in_operating_working_capital`; the limitation of R40 item 4 (framework and restated
  comparatives taken as given); "Method version: 4" and the link to the new migration section;
  "Verified against" lists the golden cases of AC6, AC14, AC27 to AC29 and AC34. Concept page
  `docs/en/concepts/financial-statements.md` (T39). `docs/en/reference/migration.md`, section
  "`statements.reorganise` version 4" (R42 item 7). Glossary entries of the "Terminology and
  sources" rows of amendment I. Release note `changes/36.feature.md` with its Italian translation
  in `changes/it/`. Italian edition by the translator.
- Amendment J: on the methodology page, the rule of R43 in the best-effort section and in
  the table of inputs (a zero amount needs no split; a part above a zero amount is `FM-E026`),
  the row of the conventions table, and a sentence in the net financial position section that
  its current and non-current parts are computed for a zero loan without its split. The
  migration section "`statements.reorganise` version 4" as R47 item 8 says. Release note
  `changes/503.numerical.md` (or the type the maintainer names; Open question 20) with its
  Italian translation in `changes/it/`. Italian edition by the translator. Concept page
  unchanged unless it states that the parts wait for the split.
- Amendment K: on the methodology page, the rule of R48, trade parts included, beside that of
  R43 (best effort, the inputs table, the conventions table and the net financial position
  section), and the unchanged error of R49. The migration section "`statements.reorganise` version
  4" and the release note `changes/503.numerical.md`, with their Italian editions, name the rule.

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
| Changes between years (I) | `changes`, `change_in_<amount>` | variazioni tra esercizi; variazione del (della) <amount> | glossary "change in net working capital: variazione del capitale circolante netto" (SPEC-0001) | glossary pattern; entries to add |
| Total sources (I) | `total_sources`, `change_in_total_sources` | fonti di finanziamento (proposed) | Appendix B.1 of this spec; no external source yet | to verify before the glossary entry |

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
| ESMA32-382-1138 (V15), for amendment H3 | guideline 39, paragraphs 175 to 180: the table of net financial indebtedness, lines A to M, and its notes (leases in financial debt, paragraph 180, P3; hedging derivative assets out of other current financial assets, P4) | Appendix D; R30 to R32, R36 | the document is verified (V15); the wording of each line and its note, as used in Appendix D, is to verify against the published text before the golden cases of AC20 to AC22 are written: this revision could not open it |
| Consob, Richiamo di attenzione n. 5/21 (V15), for amendment H3 | the whole notice: application of the ESMA guidelines in Italy, "indebitamento finanziario netto" | the Italian term; the ESMA table as the reference presentation | verified as a source (V15); date and section to verify |
| Civil Code art. 2424, liabilities D (V3), for amendment H1 | D.9 to D.11-bis, payables to subsidiaries, associates, parents and companies under the control of the parents, as amended by D.Lgs. 139/2015 | R25; Open question 1 | to verify (V3 is already to verify, item 2) |
| Civil Code art. 2425, C17-bis (V5), for amendment H2 | exchange gains and losses as one net line; its gains and losses as "of which" parts (R35) | R28, R35 | to verify (item 2) |
| SPEC-0001 R2 to R5 (`FreeCashFlowLines`), for amendment I | sign of `change_in_net_working_capital` (positive for an increase) | R20, R37 item 1, AC33 | approved spec |
| SPEC-0011 (Draft), Open question 12 and Appendix B, for amendment I | the changes that the cash flow statement and the free cash flow identity consume; the practice audit of 2026-11-09, section E.2, that recommends them | I1, R37 | Draft spec; the audit is recorded there |
| OIC 10 *Rendiconto finanziario*, December 2016, Appendix A, Schema 1 (V13), for amendment I | the structure of the synthetic two-year case of AC34 (indirect method) | AC34, T35 | verified by the practice audit of 2026-11-09 (SPEC-0011, Sources, with its URL); paragraph numbers other than 11 to verify |
| This spec, R3 and R7, for amendment J | an unsigned amount is zero or more; a part is at most its aggregate | R43: zero is the only value of the part of a zero amount | approved spec |
| OIC 12, consultation draft of 2016, paragraph 12 (formerly 7), for amendment J | items with a nil amount are not presented in the layouts (practice basis of D1, D2 and M2, recorded on 2026-11-09) | why a filing gives a zero item, or none, without its "of which beyond one year" line | to verify (paragraph number in the published OIC 12), as recorded under the practice basis |
| Civil Code art. 2424 (V3), for amendment J | receivables and payables presented with the separate indication, for each item, of the amounts due beyond the next financial year | the splits of R43 items 4 and 5 and of the parts of payables D | to verify (item 2 of "Sources to verify") |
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
| 8 | **V27** Italian textbooks with worked examples, edition and page to be named by the maintainer (candidates: Ferrero, Dezzani, Pisoni, Puddu; Caramiello, Di Lazzaro, Fiori; Teodori) | the accredited source of the structure of the synthetic examples of AC14 (I8: one of these textbooks, edition and page recorded before a file cites it) | nothing since amendment I (I3): T34 uses a synthetic example built on an accredited source verified before the file cites it |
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
Amended by I3 (2026-12-21): the published worked examples and the practitioner case are replaced
by synthetic examples re-derived from accredited sources: T34 (AC14 as amended, source per Open
question 15) and T35 (AC34, OIC 10 Schema 1). Neither waits for the maintainer to supply a
source or a case.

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
    (Amended by I3 of 2026-12-21: synthetic examples re-derived from accredited sources take the
    place of published examples and anonymised practitioner cases.)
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

Amendment H of 2026-12-19. Decided points keep their number and record the decision; open points
keep their proposal.

1. **Lines of payables to group companies (H1). Decided by the maintainer on 2026-12-19.** Only
   D.9 (subsidiaries), D.10 (associates), D.11 (parents) and D.11-bis (companies under the
   control of the parents), art. 2424 after D.Lgs. 139/2015; D.8 (bills payable) is excluded and
   stays in the remainder of payables D. The numbering stays "to verify" until checked against
   the published text; no number depends on it (R25).
2. **Schema snapshot check for a new adjustment kind (H1, R34). Decided by the orchestrator on
   2026-12-19.** `scripts/schema_snapshots.py`, which reports a new member of a tagged `oneOf` as
   breaking, contradicts `releases.md` (a value added to an input enumeration is additive). The
   implementation pull request fixes the script, with a test (AC24); no version bump.
3. **Target of intercompany financing (H1). Decided by the maintainer on 2026-12-19; closed.**
   Gross financial debt (`position.gross_debt`), with its maturity (R26), in the functional
   view. In the ESMA view the analyst declares its placement as for shareholder loans (R30,
   second review of 2026-12-19): `financial_debt`, the part within one year in G and the part
   beyond one year in I + J; or `non_current_trade_and_other_payables`, the part beyond one year
   in K and the part within one year outside the table.
4. **How the ESMA view is requested (H3). Decided by the orchestrator on 2026-12-19, following the
   maintainer's decision that the functional view stays the default.** On request only, through
   `net_financial_position_views`, so that existing results, and the `not_computed` counts of the
   two reclassified golden files, do not change, and no default is listed. Alternative: always
   returned; then those two files gain one `not_applicable` entry and need the maintainer's
   approval of the golden change.
5. **Lines E and F, I and J (H3). Decided by the maintainer on 2026-12-19.** Their sums are
   reported, G and `non_current_financial_debt_and_debt_instruments`, and declared in the output
   as not separable from these inputs (`esma_view.not_separable`); no new input (R30, R31).
6. **Placement in the ESMA table of items Fairmark already places (H3). Decided by the
   maintainer on 2026-12-19 (T44), after the text was read on the ESMA site:** Guideline 39
   (paragraphs 175 to 189) places interest-bearing debt in financial debt (180) and
   non-interest-bearing loans in K (183), and does not address derivative liabilities, accrued
   interest or tax payables. The placement of shareholder loans, derivative liabilities,
   accrued interest and tax instalments is therefore declared by the analyst in
   `esma_placements`, restricted where the text decides (R30); without it the lines wait
   (`choice_required`). Lease liabilities are placed by paragraph 180 (P3).
7. **Line B and C.III (H3).** Part b, hedging derivative assets within C.III: **decided by the
   maintainer on 2026-12-19**, the optional input of R36, checked against C.III, reported in
   `explain` and the conventions; the functional view keeps them as their own component (D3), the
   ESMA view leaves them out of line C. Part a, line B: **decided by the orchestrator on
   2026-12-19**: line B zero and C.IV in line A, stated in the output (the statutory C.IV holds
   cash and bank deposits; the decision of 2026-12-19 adds no input for cash equivalents).
8. **Sign of a non-recurring C17-bis part (H2). Decided by the maintainer on 2026-12-19.** The
   limit is covered, not declared: the optional "of which" inputs `exchange_gains` and
   `exchange_losses` (R35), both zero or more, summing to C17-bis when given, let a one-off loss
   inside a net gain be moved; without them the rule of R28 applies.
9. **Published example for the ESMA view (H3, Constitution VI). Decided by the maintainer on
   2026-12-23 (L4); closed.** No published ESMA table with its statutory (OIC) accounts was
   verified for this use. The independent source of the ESMA view is the reference written from
   this spec alone by the promotion numerical audit of 2026-12-23, kept in the repository as
   `scripts/audit/statements_reference.py` and recorded in the `source` of the ESMA golden
   cases. The implementation did not edit the ESMA golden files already on `main` and listed
   them for the maintainer (issue #543); the maintainer authorised the change of their
   `source` on 2026-12-24, and commit 7d8073a made it. AC20 to AC22 rest on that
   reference, the repository reference script and the figures re-derived by hand in this
   spec.
10. **Italian labels of the ESMA lines (H3). Decided by the maintainer on 2026-12-23 (L4);
   closed.** The official Italian edition of ESMA32-382-1138 could not be read from the
   implementation environment; a secondary source (an article of RSM Italy) gives labels that
   are not verified. The ESMA lines keep their English names in code and schema; Italian labels
   appear only in the Italian documentation and in `i18n/glossary.yaml`.
11. **A loan of zero without its maturity split. Moved to issue #503 by the maintainer on
   2026-12-20.** `payables.financial_debt` or `payables.shareholder_loans` of zero without
   `beyond_one_year` leaves the current and non-current parts of the net financial position
   not computed in version 3. Treating its parts as zero changes results of version 3, released
   in 0.1.0-alpha.2, so it is a numerical change with its own issue, spec amendment and
   version decision, not part of this amendment (R34). Amendment I: it joins version 4 in a
   separate pull request (decision I2, R42 item 5). Amendment J answers it with R43 to
   R47; its own decisions are Open questions 16 to 20.

Amendment I of 2026-12-21. All four points were decided by the maintainer on 2026-12-21, each as
recommended (History, I5 to I8); the options are kept as the record of what was weighed.

12. **Sources-side and non-operating changes (R37). Decided on 2026-12-21: option (a) (I5).**
    Decision I1 names the changes of
    operating fixed assets, operating provisions and invested capital, and the check of the
    sources. The check compares two totals; whether the components of each side are also
    returned is not decided.
    - (a) Return `change_in_non_operating_assets`, `change_in_quasi_equity_items` and
      `change_in_debt_like_items` beside `change_in_equity` and
      `change_in_net_financial_position`, so that each side of the check is the sum of returned
      changes (the audit's list, section E.2) and SPEC-0011 reads the change in non-operating
      assets (investing) and in debt-like items (dividends declared, financing) without
      recomputation.
    - (b) Return only the totals of the check with the three changes of revision 5 and the three
      of I1.
    Recommendation: (a). Three fields, the same rules, no new choice; with (b) the reader of the
    check cannot see which source moved, and SPEC-0011 recomputes them.
13. **Detail of the change in the net financial position and of trade working capital. Decided on
    2026-12-21: option (a), not now (I6).** FCFE takes `net_borrowing` = the change in gross debt (SPEC-0011 R19),
    and OIC 10 ends with the change in cash.
    - (a) Not in version 4: SPEC-0011 computes them inside its own method from the same years.
    - (b) Add to each entry, additively, the changes of `position.gross_debt`, `position.cash`,
      the other items, `current` and `non_current` of the net financial position, and of
      `trade_working_capital`, under R37 and R38.
    Recommendation: (a) now; (b) only in a later additive change, if a use without
    `statements.cash_flows` is confirmed. Nothing in this amendment depends on it.
14. **Overrides and adjustments present in one year of a pair only (R40 item 3, K7). Decided on
    2026-12-21: option (a), no new warning (I7).**
    Adjustments are entries per year and overrides per year (R9, SPEC-0014 R22), so a lease
    restated, or operating cash taken out, in one year only puts its whole effect in the change.
    - (a) Compute the change with that effect and name the difference in the convention K7.
    - (b) Compute it and also return a warning in `diagnostics.warnings` with a new stable code.
    - (c) Leave the changes affected not computed until the analyst gives the same adjustment
      (zero where it does not apply) in both years.
    Recommendation: (a). The change is still the exact difference of two returned amounts, the
    effect is visible, and the analyst may intend it (an adjustment that starts in a year); (b)
    adds a warning code while #402 unifies messages; (c) withholds numbers that are correct as
    defined. K7 changes no number, so AC29 item 3 holds under every option except (c).
15. **Accredited source of the synthetic examples of AC14 (T34). Decided on 2026-12-21: option
    (b), with (a) cited for the operating and financing split (I8).** I3 lets the golden cases
    be synthetic examples re-derived from accredited sources; none of the candidates is verified
    for this use in this spec yet, so the textbook chosen is recorded with edition and page before
    a golden file cites it.
    - (a) Koller, Goedhart, Wessels, *Valuation*, 7th edition, "Reorganizing the financial
      statements" (V25, edition to verify): the reorganisation into invested capital and its
      financing, with the statutory aggregates of art. 2424 and 2425 as the layout.
    - (b) An Italian textbook with a worked reclassification of an OIC statement (V27 candidates,
      or V33, Modugno, Trieste, title and edition to complete).
    - (c) The CFA Institute curriculum (V26), its reading on financial statement analysis.
    Recommendation: (b) for the income statement by nature and the balance sheet (closest to art.
    2424 and 2425 and to the Italian subtotals), with (a) cited for the operating and financing
    split; whichever is chosen is read and recorded with edition and page before the golden file
    cites it, and is "to verify" until then.
    **Decided again on 2026-12-22 (maintainer; replaces option (b)):** no public worked example
    on the scheme of art. 2424 and 2425 was found. The accredited source is the structure of
    CNDCEC and Confindustria, "La relazione sulla gestione", June 2018: the income statement
    reclassified to MOL/EBITDA by items of the Civil Code, pages 32 and 33, and the composition
    of the net financial position, page 37 with its footnote on page 38. That document
    reclassifies the balance sheet by the financial (liquidity) criterion only (pages 35 and 36):
    the functional structure (capital employed, operating working capital, operating
    provisions) is not in it and rests on the sources already decided (Koller et al., V25, for
    the operating and financing split). The figures of the golden case stay synthetic and are
    declared so; the golden file states every difference between that structure and its
    mapping.

Amendment J of 2026-12-22. Decided by the maintainer on 2026-12-22: every point as recommended,
including both golden files of point 19 with the two expected values added to the second.

16. **Version (R47).**
    - (a) Version 4, in place, while it is unreleased (R42 item 5 and decision I2 foresaw it);
      version 3 keeps its behaviour in 0.1.0-alpha.2.
    - (b) Version 5, so that version 4 means exactly amendment I.
    Recommendation: (a). `releases.md` bumps a version against what was released; no client has
    a result of version 4 from a release, so (b) adds a version step that no client can observe
    and a second migration section for one unreleased change. (b) is right only if a release
    ships version 4 first (R47 item 3).
17. **Which splits (R43).**
    - (a) The nine splits of the statutory input (financial debt, shareholder loans, split parts
      of shareholder loans, C.II, D, B, C, assets D, liabilities E).
    - (b) Financial debt and shareholder loans only, as #503 is titled.
    Recommendation: (a). The reasoning (R3 and R7 leave zero as the only value) holds for every
    split, and Constitution IX asks that "a zero amount needs no split" mean one thing in the
    method. Under (b), a zero C.II or D without its split would still leave `current_non_current`
    outputs not computed for the same non-reason, and a zero provision would still be "read as
    non-current". (a) changes no golden file beyond those of R47 item 7 (search of 2026-12-22).
18. **Default or deduction (R44, R45 item 3).**
    - (a) A deduction: a convention per year and node (R46); nothing in
      `meta.defaults_applied`; the relation of R7 stays `not_checked`, because its side is not
      given.
    - (b) A value default as D1 and D2: listed in `meta.defaults_applied` with the value `"0"`,
      the schema publishes `"default": "0"` on the nine fields, and the relation counts it
      (`reconciled`).
    Recommendation: (a). A default is a value the engine chooses where another was possible
    (Constitution III); here none was. The precedent is R35 (the third of C17-bis derived: a step
    and a convention, no default). (b) would also publish a default that holds only when the
    amount is zero, which a schema `default` cannot express, and would change
    `meta.defaults_applied`, which R42 item 3 keeps as in version 3.
19. **Golden files on `origin/main` (R47 item 7).** The maintainer is asked, for each named file,
    yes or no:
    - `tests/golden/statements.reorganise/synthetic-oic10-two-years.yaml`: `expect_counts`
      `not_computed` from `'44'` to `'40'`; nothing else.
    - `tests/golden/statements.reorganise/synthetic-company-one-year.yaml`: comment lines 20 to
      23 rewritten to say that the method returns the current part 0 and the non-current part
      500,000, as the CNDCEC lines; optionally, two expected values added,
      `/years/0/balance_sheet/sources/net_financial_position/current` `'0'` and `non_current`
      `'500000'`.
    Recommendation: yes to both, with the two expected values added to the second file: they are
    the figures of an independent structure already cited by the file, and a golden file that
    describes a behaviour the engine no longer has is a false statement (Constitution IX). The
    new golden file of AC36 asserts them anyway, so the second file could instead keep its values
    and change only its comment. The orchestrator makes the change with git, records the
    authorisation in the commit and the pull request and labels it `numerical-change`; no
    subagent does it.
20. **Release note.** The fragment type of `changes/503.*.md` among those of
    `changes/README.md`: `numerical` ("the same input now gives a different result, always with
    `Numerical-change:`") or `fix` ("a defect is corrected"). Recommendation: `numerical`, because
    the same input of version 3 now gives values where it gave none, and the commit carries the
    trailer; the text says that a zero loan or debt without its maturity split now gives the
    current and non-current parts of the net financial position, and that version 3
    (0.1.0-alpha.2) still leaves them empty.

Amendment K of 2026-12-22.

21. **Other "of which" parts of a zero aggregate (R48 items 4 and 5). Decided by the maintainer
    on 2026-12-22; closed.** The rule applies to the trade parts: `receivables.trade` within
    C.II given as zero and `payables.trade` within D given as zero are zero, a deduction stated
    by a convention with nothing in `meta.defaults_applied`, so `trade_working_capital` and the
    outputs computed from it are computed (R48 item 5, R50 item 2). A positive trade part within
    a zero aggregate stays `FM-E026` under `receivables_of_which` or `payables_of_which`; a
    non-zero aggregate without its trade part stays `missing_input` with the pointer of the
    part (R49). The lines of payables to group companies stay out of scope (R48 item 4): no
    output needs them.

Issue comments: on 2026-12-19 the coordinator read the comments of #245, #251 and #267 and
confirmed that they match the decisions on which this amendment rests.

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
  `operating` for the year; zero otherwise (P2); null when the year gives no income statement
  (R52).
- `operating_profit` = `ebitda` − `depreciation_and_amortisation` − `other_charges_below_ebitda`
  + `income_from_operating_investments` (signed).
- `investing_result` = A5 (investing) − B14 (investing) + C15 (unless operating) + C16 + D18 −
  D19 − B10 c and − B10 d (each only with the treatment `investing`) (signed).
- `profit_before_financing_and_taxes` = `operating_profit` + `investing_result`.
- `non_recurring_result` = Σ non-recurring income − Σ non-recurring expense.
- `financing_result` = C17-bis (given, or derived from its parts, R53) − C17 − the interest
  cost of a debt-like employee severance indemnity, when given (P2) (signed); `interest_and_other_financial_charges` = C17 + lease
  interest, without the interest cost.
- `profit_before_tax` = `profit_before_financing_and_taxes` + `non_recurring_result` +
  `financing_result` (signed); equals A − B ± C ± D.
- Statutory totals given as inputs are signed (D5): equity, A, B, A − B, C, D.
- `net_income` = `profit_before_tax` − `income_taxes`; equals item 21.
- Lease adjustment: B8 less the lease payments; depreciation added; interest added to C17.

## Appendix C — Adjustment kinds
Each adjustment is an entry per year (SPEC-0014 R22): `kind`, `label`, `reason`, the `date` of
its year, the fields listed and `amount` (for `lease`, its amount fields). Versions 1 and 2 took
one entry per adjustment with `amounts`, one per year. The aggregates an income statement
adjustment may move are those of the column "Adjustments" of table A.2, which this table
summarises.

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
| `non_recurring` | A1, A5, B6, B7, B8, B9, B10 a and b, B10 c, B10 d, B12, B13, B14, C15, C16, C17, C17-bis (table A.2); not A2 and A3, A4, B11, D18, D19, 20 or 21 | non-recurring result | aggregate; signed amount for C17-bis (H2) |
| `intercompany_financing` (H1) | payables D (remainder), within the named line D.9, D.10, D.11 or D.11-bis | NFP gross debt | counterparty, maturity |

## Appendix D — ESMA view of the net financial position (amendment H3)
Lines of ESMA32-382-1138 of 4 March 2021, section V.9, Guideline 39 (paragraphs 175 to 189,
read on the ESMA site on 2026-12-19), and the inputs of a statutory year that fill them.
"Current" and "non-current" are the parts of R13 (within or beyond the next financial year).
Each item is placed by the same treatments and adjustments as the functional view; the five
items whose line the statements do not give are placed as the analyst declares in
`esma_placements` (R30, maintainer decision of 2026-12-19); the last column says how each
differs from the functional view. Status: ESMA consultation paper ESMA32-753890202-3085 of 9
September 2026 proposes to delete these guidelines (final report expected in the first quarter
of 2027); the table remains the market reference until then.

| Line | Field | Content | Against the functional view |
| --- | --- | --- | --- |
| A | `cash` | C.IV in full | operating cash is in A: reconciling item |
| B | `cash_equivalents` | zero (Open question 7, part a) | none |
| C | `other_current_financial_assets` | C.III less the parts moved by `non_operating_asset` and less the hedging derivative assets given (R36; paragraph 179); `financial_receivable` entries `within_one_year` | hedging derivative assets: deducted by the functional view only, reconciling item |
| D | `liquidity` | A + B + C | |
| E, F | none | not separable from the statutory aggregates; reported together as G, declared in `not_separable` (decided 2026-12-19) | |
| G | `current_financial_indebtedness` | current parts of `financial_debt` and of `lease` liabilities (`liability_current`, paragraph 180); current parts of the declared items placed `financial_debt` (shareholder loans, `intercompany_financing` entries `within_one_year`, accrued interest, tax instalments `within_one_year`) | shareholder loans treated `quasi_equity`, tax instalments: reconciling items when placed |
| H | `net_current_financial_indebtedness` | G − D | |
| I + J | `non_current_financial_debt_and_debt_instruments` | non-current parts of `financial_debt` and of `lease` liabilities; non-current parts of the declared items placed `financial_debt`; I and J declared in `not_separable` | as G |
| K | `non_current_trade_and_other_payables` | `non_current_trade_payables` entries (paragraph 183); the non-current parts of the declared items placed `non_current_trade_and_other_payables` (for a loan, its part beyond one year; its part within one year stays outside the table); not computed without a balance sheet | as G; the part within one year of a loan placed in K is a reconciling item |
| L | `non_current_financial_indebtedness` | (I + J) + K | |
| M | `total_financial_indebtedness` | H + L | equals the functional total + the reconciliation lines of R32 |
| outside | none | B.III treated `financial_asset` (and its derivative assets, B.III.4); `financial_receivable` entries `beyond_one_year`; the declared items placed `excluded`; the part within one year of a loan placed in K; debt-like items not placed | the first two are deducted by the functional view only, and so are the excluded items it counts: reconciling items; debt-like items are in neither view unless placed |

## Amendment of 2026-12-26 — Every sum exact and rounded once (issue #561)

Status: **Approved by the maintainer on 2026-12-25 and 2026-12-26** (issue #561). The text above
stays Approved. Tier: numerical change. Commit scope: `statements`.

The rule, as decided by the maintainer on 2026-12-25 (ADR 0019 decision 8 and the totals rule
of SPEC-0001 Decision 34): every closed formula is computed exactly and rounded once, and every
total that the explain shows line by line is the exact sum of the values shown on its lines,
rounded once, half to even, through the shared implementation (`num::total`,
`wide::Exact::sum`, `num::once`, `rates::pow`), never a new one. A step of one decimal operation
on the values it writes is already rounded once (the addition, subtraction, multiplication and
division of `Decimal` are correctly rounded: `crates/fairmark-core/tests/wide.rs`); a chain of
operations is computed exactly. Each step can be recomputed from what it writes.

### Problem
The aggregates, subtotals and checks of `statements.reorganise` added their amounts one decimal
operation at a time. With financial debt of 10^28, cash of 0.4 and current financial assets of
0.4 the net financial position and the sum of its composition were rounded differently, and
version 5 failed with `FM-E012` (an internal error). What remains of a source, and of the
exchange gains and losses of C17-bis, after the adjustments taken from it was subtracted one
adjustment at a time, so the amount named in a refusal could differ from the exact one.

### Requirements (EARS)
- **R63** — THE ENGINE SHALL compute every aggregate, subtotal and side of a check of
  `statements.reorganise` as the exact sum of its amounts, each with its sign, rounded once
  (the totals rule, `num::total`); what remains of a source and of the exchange gains and losses
  after the adjustments taken from it (R10, R28, R35) is the exact amount less the exact sum of
  the amounts taken, rounded once where it is shown and compared on its exact value. The
  conventions name the rule.

- **R64** (amends R19, R32; maintainer decision of 2026-12-26) — THE ENGINE SHALL check the
  identities of the income statement with A − B (the statutory identity of R19 and the
  reconciliations of R19 and R32, including the ESMA reconciliation) on exact values, never on
  the rounded values shown: every sum keeps, beside the amount it shows (the totals rule), the
  exact value of the sum of its exact terms, and what remains of a source after the adjustments
  is held exactly. A consistent statement never fails an identity, whatever the number of digits
  its amounts need together; a difference is a defect (`FM-E012`). The defect existed on `main`.

- **R65** (extends R64 to every check; maintainer rule of 2026-12-26, numerical audit of pull
  request #570) — THE ENGINE SHALL compare exact values in every relation refused with `FM-E026`
  (R7, R9, R10, R25, R26, R28, R35, the totals of a reclassified year against their derivation) and
  in the identity of the funds invested against the sources (R12): each side is the exact sum of the
  amounts given, never a sum rounded to the decimal type, and what remains of a source, of a line of
  payables to group companies and of the exchange gains and losses is held exactly after each entry.
  A consistent statement is never refused, whatever the number of digits its amounts need together;
  a statement whose sides differ, by any amount, is always refused with `FM-E026`, never accepted
  and never `FM-E012`. A refusal shows each side and the difference as exact decimal text, with
  every digit: the difference is never shown as 0, and amounts beyond the range of a decimal are
  still `FM-E026` with the pointers of both sides, never `FM-E008` (third round of pull request
  #570). This holds in both forms of a year (fourth round, audit B1): a total that no decimal can
  show is held with its exact value alone until the relations of the year are decided, so a
  relation it enters is refused with `FM-E026`; `FM-E008` is returned only when no relation of
  that statement differs, since the statement is then consistent and one of its amounts cannot
  be shown. A refusal also says which of the fields it names were rounded as the input was read
  (fourth round, audit S3): its message ends, for each such field, with `; warning FM-W001: ` and
  the text of the warning a result would carry, the value given and the value used, so that a
  refusal never shows an amount the caller did not give without saying so; an error that names
  no field at all (an `FM-E008` with no location) says it of every field rounded, since any of
  them may have led to it; the report gains no field, and an error that names fields, none of
  them rounded, is unchanged. The engine does this for every
  method. The net financial position enters every check with its exact value: in the statutory form
  the position and its composition are compared on exact values, and in the reclassified form a
  position given brings the exact value of its total, not the total rounded by the SPEC-0007
  function, whose behaviour does not change (`NetFinancialPosition::exact_total`). This supersedes
  "side of a check" in R63: the amounts shown still follow the totals rule of R63. An amount shown
  is therefore the exact sum of the lines shown, rounded once, and can differ in its last digits
  from the exact sum of the amounts given when those amounts need more digits together than a
  decimal holds. The two totals that a reader compares, net income with item 21 and total sources
  with total funds invested, are tied as shown by R66.

- **R66** (maintainer decisions of 2026-12-27) — THE ENGINE SHALL keep the totals rule of R63 and
  show an explicit rounding difference where two totals that are equal on exact values would be
  shown apart in their last digit, in every form of a year, as Italian practice does for
  financial statements drawn up in units of euro.
  1. In the reorganised income statement, `income_statement.net_income` is the exact net income
     rounded once: in the statutory form item 21 as given when the statement gives it (apart
     from the lease restatements of R19); in the reclassified form the net income given, or the
     one derived from its components. `income_statement.rounding_difference` is that amount
     less the exact sum of the lines shown, profit before tax − income taxes.
  2. In the reorganised balance sheet, `balance_sheet.sources.total_sources` is the amount shown
     of `total_funds_invested`, and `balance_sheet.sources.rounding_difference` is that amount
     less the exact sum of the lines shown of the sources (equity, quasi-equity items, net
     financial position, debt-like items). The difference is on the side of the sources, where
     practice puts the rounding reserve. In the reclassified form it applies wherever the
     funds invested equal the sources (the relation of R12 holds), with the total of the
     sources given or derived; where that relation does not hold or is not checked, none is
     applied. A total of the sources given is therefore shown as total funds invested, which can
     differ from the amount given in its last digits when the amounts need more digits together
     than a decimal holds; the step of total sources then says so, with the amount given
     (fourth round, audit S4).
  3. Each field is a computed amount, always present: zero whenever a decimal holds the sums
     exactly (any statement in ordinary amounts), and zero when its total is not computed, since
     no rounding difference is applied then; it is never `null` and never listed in
     `diagnostics.not_computed`.
  4. When it is not zero, the step of the total writes the line "rounding difference" with its
     amount, so the step still adds up to the last digit, and a step "Rounding difference, …"
     gives its formula; when it is zero no line and no step are written. One convention states
     the rule for every result.
  5. The exact value of each total is unchanged, so every check of R65 is unchanged. The fields
     are additive: `statements.reorganise` stays at version 6.
  Source. The legal requirement is art. 2423, sixth paragraph, of the Italian Civil Code: the
  financial statements are drawn up in units of euro, without decimals. Amounts rounded to the
  unit no longer add up, and established practice shows the difference as a rounding reserve in
  equity and as a rounding difference in the income statement. No paragraph of an OIC standard
  on a rounding reserve was found: the text of OIC 12 on fondazioneoic.eu (edition of December
  2016) has none and quotes art. 2423, so none is cited. The reorganised income statement
  places the line after income taxes, before net income, so that no layer above it changes.

### Acceptance criteria (continued)
- **AC59** (R63) — `crates/fairmark-core/tests/exact_values.rs`: financial debt 10^28, cash 0.4
  and current financial assets 0.4 give a net financial position of
  9999999999999999999999999999, the exact 10^28 − 0.8 rounded once (Python `fractions`), and
  version 6 (version 5: `FM-E012`). A unit test of the residual: 10^27 less 0.04 twice is
  999999999999999999999999999.9 (one subtraction at a time: 10^27).

- **AC60** (R64) — `crates/fairmark-core/tests/exact_values.rs`: revenue
  1856333561263430792547905616 with costs and financial items of a few units with decimals is
  reorganised (version 5: `FM-E012`), with a profit before tax within one unit of the last place
  of the exact A − B ± C ± D rounded once, 1856333561263430792547831622 (Python `fractions`); the
  unit test `the_statutory_identity_compares_exact_values` refuses a profit before tax off by
  10^-25 or a net income off by 1 and accepts a sum shown rounded whose exact value is the
  statutory one (it kills the mutant `statutory_identity -> Ok(())` of the nightly run of
  2026-12-26).

- **AC61** (R65) — `crates/fairmark-core/tests/statements_exact_checks.rs`, the reproducers of
  the audit, each decided with Python `fractions`: a balance sheet with both sides
  2000000000000000000000000001.56 and an income statement with profit before tax
  7000000000000000000000000000.09 less taxes 0.09 equal to item 21 are accepted; the same
  balance sheets with equity 0.02 higher are refused with `FM-E026` and "difference -0.02";
  non-recurring parts that exceed services of 7 × 10^27 by 0.01 are refused with "difference
  0.01". Third round: tangible assets 10^27 and cash 0.04 against equity 0.54, financial debt
  999999999999999999999999999.4, shareholder loans 0.06 and trade payables 0.04 are accepted
  (`FM-E012` before; accepted on `main`); a reclassified year with funds invested 2 × 10^27,
  equity 0.86 and a position of gross debt 2 × 10^27 less cash 0.86 is accepted, and with equity
  0.9 it is refused with "difference -0.04"; total B of 1 against items of 2^96 − 1 twice is
  `FM-E026` with "difference -158456325028528675187087900669". Fourth round, with M = 2^96 − 1:
  in the reclassified form a total given as 1 against components of 2M (operating working
  capital, invested capital, the net financial position against its position, total sources,
  value added, profit before tax, net income) is `FM-E026` with "difference
  -158456325028528675187087900669" and the pointers of both sides; funds invested of 2M against
  sources of 2M − 1 are `FM-E026` with "difference 1"; a net income given as M − 1 against M + M
  − M is `FM-E026` with "difference -1"; funds invested of 2M against sources of 2M stay
  `FM-E008` (all by hand). Total payables given as 999999999999999999999999999.46 are read as
  999999999999999999999999999.5: the refusal names the field, the value given and the value used
  after "warning FM-W001", in the entries that name the field and in no other. Funds invested
  of 2M against equity given as M − 0.01, 31 significant digits read as M, and a net financial
  position of M are consistent as read: `FM-E008`, whose message names equity, the value given
  and the value used.

- **AC62** (R66) — `crates/fairmark-core/tests/statements_exact_checks.rs`: the consistent income
  statement of AC61 shows a net income of 7000000000000000000000000000, item 21, with a profit
  before tax shown of 7000000000000000000000000000, taxes 0.09 and a rounding difference of 0.09
  (by hand), and its step ends with "+ rounding difference 0.09"; the consistent balance sheet
  of AC61 shows total sources equal to total funds invested, the lines of the sources and the
  rounding difference adding up to it on exact integers; two consistent years show equal changes
  of the two totals; the same balance sheet with 2,000 for 2 × 10^27 has both totals 1999.63 and
  a rounding difference of 0, with no line in the step. In the reclassified form: profit before
  financing and taxes 7 × 10^27, non-recurring result 0.08, financing result 0.08 and income
  taxes 0.14 show a derived net income of 7000000000000000000000000000 with a profit before tax
  of 7000000000000000000000000000.2 and a rounding difference of −0.06 (by hand); funds invested
  of 2 × 10^27 against equity 0.86 and a position of gross debt 2 × 10^27 less cash 0.86 show
  equal totals, the lines and the rounding difference adding up. Fourth round, the totals given:
  with profit before financing and taxes 7 × 10^27, non-recurring result 0.08, financing result
  0.06 and income taxes 0.14, a net income given as 7000000000000000000000000000 is accepted with
  a rounding difference of 0.04, and one given as 7000000000000000000000000000.1 is refused with
  "difference 0.1" (by hand); a total of the sources given that equals the funds invested exactly
  is shown as total funds invested with a rounding difference that is not zero, its step naming
  the amount given, and one that differs from its components is refused with the exact
  difference. The reference at 50 digits
  (`scripts/reference_statements.py`) returns 0 for both fields on every seeded call.

### Interfaces (changes)
`statements.reorganise` 5 → 6. Two output fields are added, `income_statement.rounding_difference`
and `balance_sheet.sources.rounding_difference` (additive, R66). No input field changes; no
output field is removed or changed. No golden case changes.
