# Financial statements reorganised (`statements.reorganise`)

Reorganises the financial statements of one or more financial years into what the business
uses (operating), what it holds outside its business (non-operating) and how it is financed.
Each year is given either as the aggregates of the statutory layouts (art. 2424 and 2425 of the
Italian Civil Code, ordinary or abridged, art. 2435-bis) or as totals already reclassified, for
example by a bank. The result is in the shapes that [`dcf.fcff`](dcf-fcff.md) and the
`ratios.*` groups take, unchanged.

This build returns, for each year, the reorganised **balance sheet** (invested capital,
non-operating assets, equity, quasi-equity, the net financial position with its composition and
maturities, debt-like items, and current and non-current amounts) and the reorganised **income
statement** by nature (value of production, value added, EBITDA, operating profit, investing
result, profit before financing and taxes, non-recurring and financing results, profit before
tax, income taxes and net income), with the reconciliation of its two IFRS 18 aligned subtotals
with A − B. Between consecutive years it returns the exact changes of the balance sheet amounts
(`changes`, see [Changes between years](#changes-between-years)).

Method version: 6. Version 6 computes every aggregate and subtotal with the totals rule, holds what
remains of a source after the adjustments exactly, and checks every relation and identity on exact
values, the exact sums of the amounts given: a consistent statement is never refused and one whose
sides differ, by any amount, is always refused with `FM-E026`. Its result has two new fields,
`income_statement.rounding_difference` and `balance_sheet.sources.rounding_difference`, the lines
that make net income and total sources tie as shown to the last digit; they are 0 for any statement
in ordinary amounts ([Accuracy](#accuracy); issue #561; see the [migration
guide](../reference/migration.md#every-shown-value-exact-and-rounded-once)). Version 4, never
released, adds `changes` to the result, the relation of each pair of years to `diagnostics.checks`
and the conventions and steps of the changes, and gives zero parts to a zero amount without its
split and to a part not given within an aggregate given as zero (amendments J and K). Version 5
replaces it, and version 6 replaces version 5, before any release, so 0.1.0 goes from version 3 to
version 6. Version 5: a statement not given
leaves every output of that statement null; C17-bis derived from the exchange gains and losses
enters the financing result; parts beyond one year given without their total are read; and every
inconsistency between totals and parts of every year is reported in one call (amendment L).
Versions 4 and 5 are numerical changes against version 3. See the
[migration](../reference/migration.md#statementsreorganise-version-4) of version 4 and that of
[version 5](../reference/migration.md#statementsreorganise-version-5). Version 3 asks for a date on
every year when there is more than one, takes the years in any order and returns them in
chronological order; adjustments are one entry per adjustment and year, keyed by the year's date; a
total may be written as one number; the optional `amounts_unit` states the unit of the amounts; and
a reclassified year may give its current and non-current block. Like every method of this release,
it also reads `null` as not given, and its input schema publishes the number grammar, the defaults
and the amount marks (`x-fairmark-unit`). No number changes for an input valid in both versions. See
the [migration from 0.1.0-alpha.1](../reference/migration.md#statementsreorganise-version-3).

## Best effort

Every amount is optional; with more than one year, each year gives its date. An output is
computed when the inputs it needs are given; otherwise it
is `null` and listed in `diagnostics.not_computed` with the JSON pointers of the missing inputs. A missing
input is never taken as zero and never an error. An agent that reads a few totals from a text
can pass them, receive what they allow and ask the user only for the pointers listed.

`missing_any_of` lists every way to compute the output, each a set of pointers that together
are enough. A total that the method derives from its parts (a fixed asset net or gross less
accumulated, equity, totals B and C, total assets, A − B and its totals, and every total of the
reclassified form, such as invested capital) is listed first as the total to give, then as the
parts its derivation lacks. For example, a reclassified year without invested capital and
without operating working capital lists
`[["/years/0/reclassified/balance_sheet/invested_capital"], ["/years/0/reclassified/balance_sheet/operating_working_capital"]]`.

A few items are taken as zero when they are not given, so that the statutory layouts can be
used as filed. An item not given and an item given as zero are different (decision L1 of
2026-12-23): the first is taken as zero and stated in one convention per year and item, in the
order of art. 2424, and is not a default of the schema (nothing in `meta.defaults_applied`, no
`default` in the input schema); the second is a datum and enters every check it belongs to. The
items are:

- item A, subscribed capital unpaid (decision D1 of 2026-11-08): the same zero is deducted from
  equity and from the total assets of the current and non-current block;
- an "of which" part (decision D2): item A or assets D within receivables, liabilities E within
  payables, the derivative part of provisions, also when the parent aggregate is not given; in
  the ordinary layout each is a separate item;
- the separate line D or E, when assets D are given within C.II or liabilities E within D (the
  abridged layout, art. 2435-bis; maintainer approval of 2026-11-08).

Item A and the "of which" parts taken as zero never enter a check, and an error never names
them in its pointers; a part presented within C.II or D counts as given: see
[Checks](#checks). An "of which" part is named after its item (`trade`, `financial_debt`,
`shareholder_loans`, `subscribed_capital_unpaid`); the derivative part of provisions is named
`of_which_derivative_liabilities`, because its bare name would read as a separate item.

Financial debt and shareholder loans within payables are needed for the net financial position
and for operating working capital (Decision 4): without them both are not computed, and each
output not computed names `payables/financial_debt` or `payables/shareholder_loans` as the input
to give. When payables D are given as zero, they are not needed (amendment K, below).

A zero amount needs no maturity split (amendment J, issue #503). When an amount with a part
beyond one year (financial debt, shareholder loans and the parts of their split, C.II, D, B, C,
assets D, liabilities E) is given as zero, `0` or `0.00`, without its `beyond_one_year`, both of
its parts are zero: a part is zero or more and at most its amount, so zero is its only value.
Every output that reads the parts is computed, and the result states it in one convention per
year and node. It is not a default: nothing is listed in `meta.defaults_applied`, and the check
of the part against its amount stays `not_checked`. A part beyond one year above a zero amount
is `FM-E026`. A non-zero amount without its split still leaves the outputs that need it not
computed, with the pointer of its `beyond_one_year` as the one input to give.

The "of which" parts of receivables and payables given as zero follow the same reasoning
(amendment K, issue #503). When payables D are given as zero and financial debt, shareholder
loans or trade payables are not given within them, each part not given is zero; financial debt
and shareholder loans also have their parts within and beyond one year zero. When receivables
C.II are given as zero without their trade receivables, those are zero too. The parts of an
aggregate are zero or more and together at most the aggregate, so zero is their only value. The
net financial position, operating working capital and trade working capital are computed, and
the result states it in one convention per year and part. It is not a default: nothing is
listed in `meta.defaults_applied`, the checks read only the parts given, and no assignment step
is written for a part not given. Loans taken as zero need no treatment. A part given above zero
within a zero aggregate is `FM-E026` under `receivables_of_which` or `payables_of_which`. An
aggregate that is not zero still needs its parts: an output that waits for one names its
pointer, for example `receivables/trade`.

A statement not given leaves every output of that statement null (decision L2 of 2026-12-23).
A year without an income statement lists `income_from_operating_investments` in
`diagnostics.not_computed` with the pointer of the income statement, as every other layer; a
year without a balance sheet lists the non-operating assets, the quasi-equity items, the
debt-like items, their totals and line B of the ESMA view with the pointer of the balance
sheet. None of them is ever returned as zero for want of a statement, and the changes between
years that read them are not computed either.

The parts beyond one year of provisions (B), of the employee severance indemnity (C), of
prepayments and accrued income (assets D) and of accruals and deferred income (liabilities E)
are read when they are given without the total of their node, as those of C.II and D: the
non-current liabilities and assets are computed, and only the outputs that read the total, such
as the current liabilities, wait for it.

An adjustment whose source is not given for a year, or whose source is not computed, is not
applied to that year: the outputs its destination reaches are not computed, with the pointer of
the source in `missing_any_of`, and a convention names the adjustment and its source. Its amount
is never taken as zero and never checked against a source that is missing.

## Formula

$$
\text{invested capital} = \text{operating fixed assets} + \text{operating working capital} - \text{operating provisions}
$$

$$
\text{total funds invested} = \text{invested capital} + \sum \text{non-operating assets}
$$

$$
= \text{equity} + \sum \text{quasi-equity items} + \text{net financial position} + \sum \text{debt-like items}
$$

$$
\text{net financial position} = \text{gross debt} - \text{cash} + \sum \text{other items}
$$

with, for a statutory year (Appendix B.1 of SPEC-0005):

- operating fixed assets = B.I + B.II + B.III treated as operating − parts moved to
  non-operating assets;
- operating working capital = C.I + C.II (operating part) + assets D + operating cash − payables
  D (operating part) − liabilities E (operating part);
- operating provisions = provisions B and employee severance indemnity C treated as operating;
- equity = liabilities A − subscribed capital unpaid (zero when not given) − dividends declared;
- gross debt = financial debt + shareholder loans treated as financial debt + lease liabilities
  restated by a `lease` adjustment (decision P3 of 2026-11-09) + payables to group companies
  moved by an `intercompany_financing` adjustment; cash = C.IV −
  operating cash; other items, each with its sign: C.III, financial receivables, B.III treated
  as a financial asset and hedging derivative assets within C.III when given (negative),
  derivative liabilities, accrued interest and trade payables with extended terms (positive);
- excess cash = C.IV − operating cash, the cash of the net financial position.

The current and non-current parts of the net financial position are the sums of the parts of
its components. A loan given as zero without its part beyond one year has both parts zero, so a
year with zero shareholder loans treated `financial_debt` returns its current and non-current
parts without their split (amendment J). A year with payables D given as zero needs neither
financial debt nor shareholder loans: both are zero (amendment K).

**Against the ESMA table** (ESMA32-382-1138, guideline 39; decision P4 of 2026-11-09). The net
financial position of Fairmark is the analyst measure of SPEC-0007, not the ESMA "total
financial indebtedness". It differs where Fairmark deducts what the ESMA table does not:
non-current financial assets (B.III treated as `financial_asset`, financial receivables due
beyond one year, the derivative assets within B.III) and the hedging derivative assets within
C.III, which ESMA leaves out of the other current financial assets; and ESMA line A holds all
of C.IV, operating cash included. The functional view stays the one that feeds `dcf.fcff` and
`ratios.*`.

**ESMA view** (amendment H3). With `net_financial_position_views: ["esma"]`, each statutory
year also returns `sources.net_financial_position.esma_view`, the ESMA table built from the
same components as the functional view (each component carries the line it enters):

| Line | Field | Content |
| --- | --- | --- |
| A | `cash` | C.IV in full, operating cash included |
| B | `cash_equivalents` | zero: the statutory layout presents cash equivalents within C.IV and C.III |
| C | `other_current_financial_assets` | C.III less its non-operating parts and less `hedging_derivative_assets_within_current_financial_assets`; financial receivables within one year |
| D | `liquidity` | A + B + C |
| G (E + F) | `current_financial_indebtedness` | the current parts of financial debt and lease liabilities (paragraph 180), and of the items placed `financial_debt` |
| H | `net_current_financial_indebtedness` | G − D |
| I + J | `non_current_financial_debt_and_debt_instruments` | the non-current parts of the same items |
| K | `non_current_trade_and_other_payables` | `non_current_trade_payables` entries and the non-current parts of the items placed in K (paragraph 183); zero when nothing is placed there, stated; not computed for a year without a balance sheet |
| L | `non_current_financial_indebtedness` | (I + J) + K |
| M | `total_financial_indebtedness` | H + L; with a maturity split missing, every item of G and L whole less D |

`esma_view.reconciliation` goes from the functional `total` (`start`) to M (`end`) through the
items that one view counts and the other does not, each only when not zero: operating cash
(negative), B.III treated `financial_asset`, financial receivables beyond one year and the
hedging derivative assets within C.III (positive), and the difference made by each placement
declared below. `start` + Σ `lines` = `end` exactly; a difference is a defect (`FM-E012`).
Debt-like items are in neither view unless placed.

**Placements declared by the analyst** (maintainer decisions of 2026-12-19). Guideline 39
places interest-bearing debt in financial debt (paragraph 180) and non-interest-bearing loans
in K (paragraph 183), and leaves hedging derivatives out of line C (paragraph 179); it does not
address derivative liabilities, accrued interest or tax payables, and whether a loan bears
interest is not in the statements. The analyst therefore states in `esma_placements` where
five items go:

- `shareholder_loans` (whatever their functional treatment) and `intercompany_financing` (the
  `intercompany_financing` entries): `financial_debt` when interest-bearing (the part within
  one year in G, the part beyond one year in I + J), or `non_current_trade_and_other_payables`
  when not. K holds non-current amounts only, so a loan placed there enters K with its part
  beyond one year; its part within one year stays outside the table, as a reconciling line,
  and without the part beyond one year K waits for it. A loan cannot be `excluded`.
- `derivative_liabilities` (treated `financial_liability`), `accrued_interest` and
  `tax_instalments`: `financial_debt` (current part in G, non-current part in I + J),
  `non_current_trade_and_other_payables` (K; not for accrued interest, which is current, nor
  for tax instalments due within one year) or `excluded`.

An item that is not zero without its placement leaves the lines it could enter `null`, listed
as `choice_required` with the values the input accepts; an amount still missing, such as
derivative liabilities without their treatment, holds back only the lines its placement fills.
The conventions name each placement and its basis ("not addressed by Guideline 39; placement
declared by the analyst" where the text is silent).

The limits that remain: line B is zero; E and F, and I and J, cannot be separated from the
statutory aggregates (D.4 and D.5 do not separate the current portion of non-current debt;
bonds D.1 and D.2 are within `financial_debt`), so G and I + J are their sums, declared in
`esma_view.not_separable`; the lines keep their English names in the code and the schema,
and their Italian labels appear only in the Italian documentation and the glossary (decision L4
of 2026-12-23). A reclassified year has no composition: its `esma_view` is
`null`, `not_applicable`. Without the request the field is absent and nothing is listed.

Source: ESMA32-382-1138 of 4 March 2021, Guideline 39 (paragraphs 175 to 189), applied in Italy
from 5 May 2021 (Consob, Richiamo di attenzione n. 5/21 of 29 April 2021). ESMA consultation
paper ESMA32-753890202-3085 of 9 September 2026 proposes to delete these guidelines (final
report expected in the first quarter of 2027); the table remains a recognised market
reference. The functional net financial position stays the one used by the DCF and the
ratios.

Derivatives (decision D3): derivative liabilities within provisions B treated as
`financial_liability` are non-current in the net financial position. Derivative assets are not
given separately: those within B.III (B.III.4) follow the treatment of B.III and are
non-current; those within C.III (C.III.5) are current financial assets of the net financial
position.

A positive net financial position is net debt. Its total is computed by the function of the
ratios (SPEC-0007), so it equals the total of the object returned.

### Income statement (Appendix B.2)

$$
\text{EBITDA} = \text{value added} - \text{personnel costs}
$$

$$
\text{profit before financing and taxes} = \text{operating profit} + \text{investing result}
$$

$$
\text{profit before tax} = \text{profit before financing and taxes} + \text{non-recurring result} + \text{financing result}
$$

with, for a statutory year:

- value of production = A1 + A2 and A3 + A4 + A5, core (less the parts moved by `investing`
  and `non_recurring` adjustments); total A is used when given;
- external costs = B6 + B7 + B8 + B11 + B14, each core, B8 also net of lease payments (signed;
  decision E1 of 2026-11-09); value added = value of production − external costs;
  `materials_consumed` = B6 + B11;
- EBITDA (margine operativo lordo, MOL) = value added − B9; depreciation, amortisation and
  write-downs (B10), provisions (B12, B13), the investing and financing results and the
  non-recurring items are below it. The definition is returned in words as
  `ebitda_definition`, ready for the `ratios.*` groups;
- depreciation and amortisation = B10 a and b, + B10 c with the treatment
  `write_downs_of_fixed_assets: operating` (the default, P1), + lease depreciation;
- other charges below EBITDA = B12 + B13, + B10 d with the treatment
  `write_downs_of_receivables: operating` (the default, E3), each core (E2);
- income from operating investments = C15 when financial fixed assets (B.III) are wholly
  `operating` for the year, zero otherwise (decision P2 of 2026-11-09);
- operating profit (reddito operativo della gestione caratteristica, margine operativo netto)
  = EBITDA − depreciation and amortisation − other charges below EBITDA + income from operating
  investments;
- investing result = investing parts of A5 − investing parts of B14 + C15 (unless B.III is
  operating) + C16 + (D18 − D19), − B10 c and − B10 d only with the treatment `investing`;
  total D is used when given;
- profit before financing and taxes (reddito operativo aziendale, EBIT in Italian practice) =
  operating profit + investing result;
- non-recurring result = Σ non-recurring income − Σ non-recurring charges, from the
  `non_recurring` adjustments: zero, with the convention "no item labelled non-recurring", when
  there are none; null, listed in `diagnostics.not_computed`, when the year gives no income statement (E6);
- financing result = C17-bis (given, or exchange gains − exchange losses when it is not given and
  both are) − C17 (C17 plus lease interest, returned as
  `interest_and_other_financial_charges`) − the interest cost of a debt-like employee severance
  indemnity, when given (P2). C16, which includes the interest on cash and on the
  financial receivables of the net financial position, is in the investing result (the IFRS 18
  investing category), so the financing result is gross of that interest;
- net income = profit before tax − item 20, taxes as given, + the rounding difference
  (`rounding_difference`, zero unless the amounts need more digits together than a decimal
  holds; see [Accuracy](#accuracy)).

The two subtotals correspond to the subtotals required by IFRS 18, "operating profit or loss"
and "profit or loss before financing and income taxes", under the conventions of this page
(decision P1 amends R16): items labelled non-recurring are excluded from `operating_profit`,
which IFRS 18 would keep in the operating category, and the write-downs follow their
treatments. IFRS 18 applies to IFRS preparers and art. 2425 to OIC preparers, and the
reorganisation maps both to the same subtotals. `operating_profit` excludes the investing area
(income from investments and from cash, D18 and D19) and the non-recurring items.

**Write-downs and revaluations** (Decision 17 of SPEC-0005, as amended by E3 and P1 of
2026-11-09). D18 and D19 (financial assets) are in the investing result, below operating profit
and above profit before financing and taxes; no adjustment moves them. B10 c (write-downs of
tangible and intangible fixed assets) is operating by default, below EBITDA with depreciation
and amortisation (IFRS 18; OIC 12 paragraph 75); the treatment
`write_downs_of_fixed_assets: investing` places it in the investing result. B10 d
(write-downs of current receivables and cash) is operating by default, in the other charges
below EBITDA, as IFRS 18 practice does for the impairment of trade receivables; the treatment
`write_downs_of_receivables: investing` places it in the investing result. EBITDA is the same
with either treatment. A one-off impairment is isolated with a `non_recurring` adjustment. B10 a
to c given as one amount (abridged layout, art. 2435-bis) with its B10 a, b part and without
B10 c gives B10 c as the difference, and every layer is computed (correction D1-IS of
2026-11-09: more input never gives fewer outputs); a step shows B10 a to c − B10 a, b with the
amounts, a convention states the reading, and the assignment names the group. With B10 c operating, the group gives the
same outputs with or without its parts; with the treatment `investing`, a group given with
neither part is read as depreciation and amortisation, and the conventions say so (Decision 8).

**Income and costs follow the related balance sheet item** (decision P2 of 2026-11-09).
Income from equity investments (C15) follows financial fixed assets (B.III): when B.III is
wholly `operating` for the year (treatment or override), C15 is
`income_from_operating_investments`, below EBITDA and in operating profit; EBITDA does not
change. D18 and D19 stay in the investing result, and so does C16, whose part from B.III is not
given separately. With B.III not given, zero, or no balance sheet for the year, there is no
operating investment to follow: `income_from_operating_investments` is zero and C15 stays in the
investing result, also with the treatment `operating`, and the conventions say so (D2-IS). With
B.III split between destinations for the year, the income of each part is not given: C15 stays
in the investing result and the conventions say so. With B.III given and not zero and its
treatment missing, C15 waits for it only when C15 is given and not zero (A3): income from
operating investments, operating profit, the investing result and the layers below are not
computed and are listed in `diagnostics.not_computed` with the treatment pointer and its permitted
destinations (R8). C15 given as zero waits for nothing; C15 not given is missing with its own
pointer.

The interest cost (revaluation) of the employee severance indemnity is inside B9. When a
`debt_like_provision` adjustment treats the indemnity as debt-like, the optional
`interest_cost` of its entry for a year (zero or more, at most what remains of B9) moves that
amount out of personnel costs and EBITDA into the financing result; it is a line of both
reconciliations, and profit before tax does not change. Because `interest_and_other_financial_charges`
stays C17 plus lease interest, the financing result then equals C17-bis −
`interest_and_other_financial_charges` − the interest cost, and the conventions say so. The
interest cost moves also when B9 is not given: the financing result is computed, personnel
costs and EBITDA are not, and the check `interest_cost_within_personnel_costs` is reported as
not checked (D3-IS). Without it nothing moves and the conventions say so. `interest_cost` is
accepted only with `aggregate` `employee_severance_indemnity` (`FM-E001` otherwise); above what
remains of B9 it is `FM-E026`.

**Reconciliations** (R19). `reconciliations.operating_profit` and
`reconciliations.profit_before_financing_and_taxes` start from A − B of the statutory
statement, list every amount moved (write-downs, investing and non-recurring parts, lease
lines, interest costs of the employee severance indemnity, C15, C16 and D) with the pointers
actually read (`source_pointers`: both D18 and D19 when both are read; the B10 a to c group, with the
fix, when B10 c is read as none; for an adjustment, the amount of the entry it moves, for
example `/adjustments/0/payments` or `/adjustments/1/interest_cost`), and end at the
subtotal, exactly. On exact values, profit before tax equals A − B ± C ± D and net income equals
item 21, except for the lease difference, payments − depreciation − interest (E4). Net income
as shown equals item 21 too, to the last digit, with the rounding difference of
[Accuracy](#accuracy) when it is needed.

## Changes between years

With two or more years, `changes` holds one entry per pair of consecutive years in
chronological order: entry `p` compares `years[p]`, the earlier year, with `years[p + 1]`, the
later year, so n years give n − 1 entries. With one year, `changes` is the empty list. Each
entry gives `from_date` and `to_date` (the dates of the two years), `from_label` and
`to_label` (their labels, `null` when not given) and eleven changes:

$$
\Delta x = x_{\text{later}} - x_{\text{earlier}}
$$

| Field | Amount of each year (below `balance_sheet`) | Side |
| --- | --- | --- |
| `change_in_operating_fixed_assets` | `operating.operating_fixed_assets` | funds invested |
| `change_in_operating_working_capital` | `operating.operating_working_capital` | funds invested |
| `change_in_operating_provisions` | `operating.operating_provisions` | funds invested (deducted) |
| `change_in_invested_capital` | `operating.invested_capital` | funds invested |
| `change_in_non_operating_assets` | `non_operating_assets_total` | funds invested |
| `change_in_total_funds_invested` | `total_funds_invested` | funds invested |
| `change_in_equity` | `sources.equity` | sources |
| `change_in_quasi_equity_items` | `sources.quasi_equity_items_total` | sources |
| `change_in_net_financial_position` | `sources.net_financial_position.total` | sources |
| `change_in_debt_like_items` | `sources.debt_like_items_total` | sources |
| `change_in_total_sources` | `sources.total_sources` | sources |

- **Amounts as returned.** Each change subtracts the amounts the two years return in `years`,
  after treatments, overrides, adjustments and defaults, whatever the form of each year. One
  subtraction of the amounts shown, in the unit of the amounts: exact whenever a decimal holds
  the difference, rounded once otherwise (see [Accuracy](#accuracy)).
- **Sign.** A change has the sign of the difference itself: positive when the later amount is
  larger. `change_in_operating_working_capital` is positive for an increase, the sign of
  `change_in_net_working_capital` of [`dcf.free_cash_flows`](dcf-free-cash-flows.md);
  `change_in_net_financial_position` is positive for more net debt;
  `change_in_operating_provisions` is positive for an increase of the provisions, which the
  free cash flow build-up adds back.
- **No derivation between changes.** Each change is computed from its own two amounts, never
  as a sum of other changes. The identities Δ invested capital = Δ operating fixed assets +
  Δ operating working capital − Δ operating provisions, Δ total funds invested = Δ invested
  capital + Δ non-operating assets and Δ total sources = Δ equity + Δ quasi-equity items +
  Δ net financial position + Δ debt-like items hold because they hold in each year; they never
  fill a change that is not computed.
- **Best effort.** When an amount of either year is `null`, the change is `null` and listed in
  `diagnostics.not_computed` at `/value/changes/<p>/<field>`, with the reason code, the missing
  inputs and the permitted values of that amount. When both amounts are `null`, the reason is
  `not_applicable` if either is, otherwise `choice_required` if either is, otherwise
  `missing_input`; each set of `missing_any_of` joins one set of the earlier year with one set
  of the later year, in that order, and `permitted` lists each treatment once. A change whose
  two amounts are computed but whose difference exceeds the decimal range (about 7.9 × 10^28)
  is `null` with the reason `out_of_range`, naming the balance sheets of both years as the
  inputs to change; the rest of the result is returned.
- **Check of the sources.** For each pair, `diagnostics.checks` lists
  `change_in_funds_invested_equals_change_in_sources` at `/value/changes/<p>`, with no
  pointers: `reconciled` when both changes are computed, `not_checked` otherwise. In each year
  the funds invested equal the sources, so a difference is a defect (`FM-E012`). Like every list
  of checks, they are ordered by pointer, so the checks of the pairs come before those of the
  years.
- **Years that differ.** A pair whose years differ in form (one statutory, one reclassified),
  in layout, in an override given in both years with different values (compared by value:
  `25000` equals `25000.00`), or in an override or an adjustment present in one year only is
  computed in the same way. A convention states the difference: the overrides that differ
  between the two years, then the overrides and adjustments that apply to one year only, each
  with its year, and that each change includes their effect.
- **Capital expenditure** is not estimated from the changes: disposals, write-downs and
  revaluations are not in the aggregates.

Each change computed has one step in `explain`, after the steps of every year, labelled
"Change in <amount> (<earlier> to <later>)", with the two amounts substituted; a year is
named by its label, or its date when it has none.

Example (golden case `changes-two-years`, the company of the example below over 2023 and 2024,
with a minimum operating cash of 40000 and 70000): operating working capital 720000 in 2023 and
1430000 in 2024 give `change_in_operating_working_capital` 710000; the net financial position
750000 and 1490000 give `change_in_net_financial_position` 740000; total funds invested and
total sources both change by 1640000, so the relation is `reconciled`.

## Example

```python
from decimal import Decimal

import fairmark as fm

r = fm.statements.reorganise(
    [
        {
            "label": "2024",
            "date": "2024-12-31",
            "statutory": {
                "balance_sheet": {
                    "subscribed_capital_unpaid": "0",
                    "intangible_assets": {"total": "120000"},
                    "tangible_assets": {"total": "900000"},
                    "financial_fixed_assets": "150000",
                    "inventories": "400000",
                    "receivables": {"total": "950000", "beyond_one_year": "50000", "trade": "800000"},
                    "current_financial_assets": "60000",
                    "cash": "240000",
                    "prepayments_and_accrued_income": {"total": "30000"},
                    "equity": {"total": "900000"},
                    "provisions": {"total": "70000", "of_which_derivative_liabilities": "10000"},
                    "employee_severance_indemnity": {"total": "180000"},
                    "payables": {
                        "total": "1650000",
                        "beyond_one_year": "600000",
                        "financial_debt": {"total": "900000", "beyond_one_year": "550000"},
                        "shareholder_loans": {"total": "100000", "beyond_one_year": "50000"},
                        "trade": "500000",
                    },
                    "accruals_and_deferred_income": {"total": "50000"},
                }
            },
        }
    ],
    treatments={
        "financial_fixed_assets": "non_operating",
        "shareholder_loans": "financial_debt",
        "derivative_liabilities": "financial_liability",
    },
)
bs = r.years[0]["balance_sheet"]
assert bs["operating"]["invested_capital"] == Decimal("1460000")  # 1020000 + 680000 − 240000
assert bs["non_operating_assets_total"] == Decimal("150000")
nfp = bs["sources"]["net_financial_position"]
assert nfp["total"] == Decimal("710000")  # 1000000 − 240000 − 60000 + 10000
assert (nfp["current"], nfp["non_current"]) == (Decimal("100000"), Decimal("610000"))
assert bs["total_funds_invested"] == bs["sources"]["total_sources"] == Decimal("1610000")
```

The income statement of the same company (ordinary layout, art. 2425):

```python
from decimal import Decimal

import fairmark as fm

r = fm.statements.reorganise(
    [
        {
            "label": "2024",
            "statutory": {
                "income_statement": {
                    "revenue": "5000000",
                    "change_in_product_inventories": "40000",
                    "own_work_capitalised": "10000",
                    "other_revenue_and_income": "50000",
                    "purchases": "2200000",
                    "services": "1244000",
                    "use_of_third_party_assets": "150000",
                    "personnel_costs": "1000000",
                    "depreciation_and_write_downs": {
                        "depreciation_and_amortisation": "180000",
                        "write_downs_of_fixed_assets": "20000",
                        "write_downs_of_receivables": "15000",
                    },
                    "change_in_raw_material_inventories": "-30000",
                    "provisions_for_risks": "10000",
                    "other_provisions": "5000",
                    "other_operating_expenses": "40000",
                    "income_from_equity_investments": "12000",
                    "other_financial_income": "3000",
                    "interest_and_other_financial_charges": "60000",
                    "exchange_gains_and_losses": "-1000",
                    "revaluations_of_financial_assets": "2000",
                    "write_downs_of_financial_assets": "8000",
                    "income_taxes": "64000",
                    "profit_or_loss_for_the_year": "150000",
                }
            },
        }
    ]
)
inc = r.years[0]["income_statement"]
assert inc["ebitda"] == Decimal("496000")  # 5100000 − 3604000 − 1000000
assert inc["operating_profit"] == Decimal("266000")  # 496000 − (180000 + 20000) − (10000 + 5000 + 15000)
assert inc["investing_result"] == Decimal("9000")  # 12000 + 3000 + 2000 − 8000
assert inc["profit_before_financing_and_taxes"] == Decimal("275000")
assert inc["net_income"] == Decimal("150000")  # item 21
assert inc["reconciliations"]["operating_profit"]["start"] == Decimal("266000")  # A − B
```

Two years in thousands of euro, given current year first as a filing prints them, each with
its date; an adjustment is one entry per year, keyed by that date; `financial_debt` is written
as one number, its total:

```python
from decimal import Decimal

import fairmark as fm

r = fm.statements.reorganise(
    [
        {
            "label": "2024",
            "date": "2024-12-31",
            "statutory": {
                "balance_sheet": {
                    "financial_fixed_assets": "0",
                    "current_financial_assets": "0",
                    "cash": "240",
                    "payables": {"financial_debt": "900", "shareholder_loans": "0"},
                }
            },
        },
        {
            "label": "2023",
            "date": "2023-12-31",
            "statutory": {
                "balance_sheet": {
                    "financial_fixed_assets": "0",
                    "current_financial_assets": "0",
                    "cash": "200",
                    "payables": {"financial_debt": "1000", "shareholder_loans": "0"},
                }
            },
        },
    ],
    adjustments=[
        {"kind": "operating_cash", "date": "2024-12-31", "label": "Till cash",
         "reason": "Cash needed to run the business", "amount": "40"},
        {"kind": "operating_cash", "date": "2023-12-31", "label": "Till cash",
         "reason": "Cash needed to run the business", "amount": "30"},
    ],
    amounts_unit="thousands",
)
assert [y["label"] for y in r.years] == ["2023", "2024"]  # chronological
assert [y["input_pointer"] for y in r.years] == ["/years/1", "/years/0"]  # as given
assert r.value["amounts_unit"] == "thousands"  # echoed, never applied
nfp = r.years[0]["balance_sheet"]["sources"]["net_financial_position"]
assert nfp["total"] == Decimal("830")  # 1000 − (200 − 30)
assert r.years[0]["adjustments_applied"][0]["input_pointer"] == "/adjustments/1"
assert nfp["composition"][0]["source_pointer"] == "/years/1/statutory/balance_sheet/payables/financial_debt"
```

An interest-bearing loan from the parent company within the payables to parents (D.11), moved
to gross debt beyond one year with an `intercompany_financing` adjustment (issue #245):

```python
from decimal import Decimal

import fairmark as fm

r = fm.statements.reorganise(
    [{"label": "2024", "statutory": {"balance_sheet": {
        "financial_fixed_assets": "0", "current_financial_assets": "60000", "cash": "240000",
        "payables": {"total": "1600000", "to_parents": "120000",
            "financial_debt": {"total": "900000", "beyond_one_year": "550000"},
            "shareholder_loans": "0"}}}}],
    adjustments=[{"kind": "intercompany_financing", "label": "Loan from the parent company",
        "reason": "Interest-bearing loan, repayable in 2027", "counterparty": "parents",
        "maturity": "beyond_one_year", "amount": "80000"}],
)
nfp = r.years[0]["balance_sheet"]["sources"]["net_financial_position"]
assert nfp["total"] == Decimal("680000")  # 900000 + 80000 − 240000 − 60000
assert nfp["position"]["gross_debt"] == Decimal("980000")
checks = {c["id"]: c["status"] for c in r.checks}
assert checks["intercompany_financing_within_group_payables"] == "reconciled"
```

A one-off exchange loss of 3000 inside a net exchange gain of 1000 (exchange gains 5000,
losses 4000), moved to the non-recurring result with a negative amount (issue #251):

```python
from decimal import Decimal

import fairmark as fm

r = fm.statements.reorganise(
    [{"label": "2024", "statutory": {"income_statement": {
        "interest_and_other_financial_charges": "60000", "exchange_gains_and_losses": "1000",
        "exchange_gains": "5000", "exchange_losses": "4000"}}}],
    adjustments=[{"kind": "non_recurring", "label": "Loss on a one-off contract",
        "reason": "Hedge closed early (art. 2427 n. 13)",
        "aggregate": "exchange_gains_and_losses", "amount": "-3000"}],
)
inc = r.years[0]["income_statement"]
assert inc["non_recurring_result"] == Decimal("-3000")
assert inc["financing_result"] == Decimal("-56000")  # C17-bis core 4000 − C17 60000
```

The ESMA view of a year that gives only what the net financial position needs (issue #267):

```python
from decimal import Decimal

import fairmark as fm

r = fm.statements.reorganise(
    [{"label": "2024", "statutory": {"balance_sheet": {
        "financial_fixed_assets": "0", "current_financial_assets": "60000", "cash": "240000",
        "payables": {"financial_debt": {"total": "900000", "beyond_one_year": "550000"},
            "shareholder_loans": "0"}}}}],
    net_financial_position_views=["esma"],
)
nfp = r.years[0]["balance_sheet"]["sources"]["net_financial_position"]
esma = nfp["esma_view"]
assert (esma["liquidity"], esma["current_financial_indebtedness"]) == (Decimal("300000"), Decimal("350000"))
assert esma["total_financial_indebtedness"] == nfp["total"] == Decimal("600000")
assert esma["reconciliation"]["lines"] == []
```

The same year with interest-bearing shareholder loans of 100000, 50000 of them beyond one year,
placed as financial debt in both views:

```python
from decimal import Decimal

import fairmark as fm

r = fm.statements.reorganise(
    [{"label": "2024", "statutory": {"balance_sheet": {
        "financial_fixed_assets": "0", "current_financial_assets": "60000", "cash": "240000",
        "payables": {"financial_debt": {"total": "900000", "beyond_one_year": "550000"},
            "shareholder_loans": {"total": "100000", "beyond_one_year": "50000"}}}}}],
    {"shareholder_loans": "financial_debt"},
    net_financial_position_views=["esma"],
    esma_placements={"shareholder_loans": "financial_debt"},
)
nfp = r.years[0]["balance_sheet"]["sources"]["net_financial_position"]
esma = nfp["esma_view"]
assert esma["current_financial_indebtedness"] == Decimal("400000")  # 350000 + 50000
assert esma["total_financial_indebtedness"] == nfp["total"] == Decimal("700000")
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `years` | One or more financial years, in any order; returned in chronological order | required |
| `years[].label` | Name of the year | none |
| `years[].date` | Balance sheet date (ISO 8601); required for every year when there is more than one | none for a single year |
| `years[].statutory` | `layout` (echoed), `balance_sheet`, `income_statement` | give this or `reclassified` |
| `years[].reclassified` | `balance_sheet`, `income_statement` with the totals of Appendix B | give this or `statutory` |
| `years[].treatment_overrides` | Another destination, or a split by amounts, of B.III or shareholder loans for that year | none |
| `treatments` | Destinations stated once for the call | see [Treatments](#treatments) |
| `adjustments` | Labelled moves of Appendix C, one entry per adjustment and year, keyed by the year's `date` | none |
| `amounts_unit` | Unit of every amount: `units`, `thousands` or `millions` of the currency of the statements; echoed, never applied | none; the result states that no unit was stated |
| `net_financial_position_views` | Views returned besides the functional net financial position: `esma` (the ESMA table, lines A to M), each at most once | none: the functional view only |
| `esma_placements` | The ESMA line of `shareholder_loans` and `intercompany_financing` (`financial_debt` or `non_current_trade_and_other_payables`), and of `derivative_liabilities`, `accrued_interest` and `tax_instalments` (`financial_debt`, `non_current_trade_and_other_payables`, not for accrued interest, or `excluded`); only with the ESMA view | none: an item not zero without its placement leaves its lines `choice_required` |

Amounts are in the currency units of the statements, never scaled, as presented in the
statutory layouts; `amounts_unit` states which unit that is, and no amount depends on it. A
node with a total and parts (`intangible_assets`, `tangible_assets`, `receivables`,
`prepayments_and_accrued_income`, `equity`, `provisions`, `employee_severance_indemnity`,
`payables` with its `financial_debt` and `shareholder_loans`, `accruals_and_deferred_income`,
`depreciation_and_write_downs`, and the reclassified `operating_working_capital` and
`net_financial_position`) may be given as one decimal, read as its `total`; errors,
diagnostics and `aggregate_pointer` then name the node as sent, and both spellings give the
same `meta.input_hash`. A part of a node given as one decimal is still named by its pointer
inside the node, in `meta.defaults_applied` and in `missing_any_of`
(`/.../receivables/beyond_one_year`); to give that part, write the node as an object. A
`beyond_one_year` is not needed when the amount of its node is zero: both parts are then zero;
given above a zero amount, it is `FM-E026` (amendment J). `payables.financial_debt`,
`payables.shareholder_loans` and `payables.trade` are not needed when `payables.total` is zero,
nor `receivables.trade` when `receivables.total` is zero: they are then zero (amendment K). Amounts
are zero or more, except the signed items (equity A.VI to A.IX and its total, A.X zero or negative;
A2 and A3, B11, C17-bis, items 20 and 21 and the totals that contain them; the totals of the
reclassified form defined as differences).

### Statutory balance sheet (Appendix A.1)

| Reference | Field | Destination | Choice |
| --- | --- | --- | --- |
| Assets A | `subscribed_capital_unpaid` (or within C.II); zero when not given | deducted from equity | fixed |
| B.I | `intangible_assets` (`total`, or `gross` and `accumulated`) | operating fixed assets | default |
| B.II | `tangible_assets` (`total`, or `gross` and `accumulated`) | operating fixed assets | default |
| B.III | `financial_fixed_assets` | operating, non-operating or financial asset | treatment |
| C.I | `inventories` | operating working capital | fixed |
| C.II | `receivables` (`beyond_one_year`, `trade`, and the parts within it) | operating working capital | default |
| C.III | `current_financial_assets` | net financial position, other financial asset | default |
| C.III.5 | `hedging_derivative_assets_within_current_financial_assets`, within C.III; none taken out when not given | net financial position, own current component; outside ESMA line C | fixed |
| C.IV | `cash` | net financial position, cash | default |
| Assets D | `prepayments_and_accrued_income` (or within C.II) | operating working capital | default |
| Liabilities A | `equity` (`total`, or A.I `share_capital`, A.II `share_premium`, A.III `revaluation_reserves`, A.IV `legal_reserve`, A.V `statutory_reserves`, A.VI `other_reserves`, A.VII `cash_flow_hedge_reserve`, A.VIII `retained_earnings`, A.IX `profit_or_loss_for_the_year`, A.X `negative_reserve_for_own_shares`) | equity | fixed |
| B | `provisions` (`of_which_derivative_liabilities`, `beyond_one_year`) | operating provisions | default |
| B, derivatives | `provisions.of_which_derivative_liabilities`; none when not given | net financial position (non-current) or operating provisions | treatment |
| C | `employee_severance_indemnity` | operating provisions | default |
| D, financial debt | `payables.financial_debt` | net financial position, gross debt | fixed |
| D, shareholder loans | `payables.shareholder_loans` | gross debt or quasi-equity | treatment |
| D, remainder | `payables` less the parts above (`trade`; `to_subsidiaries` D.9, `to_associates` D.10, `to_parents` D.11, `to_sister_companies` D.11-bis, each within the total) | operating working capital; a financial part to gross debt by `intercompany_financing` | default |
| E | `accruals_and_deferred_income` (or within D) | operating working capital | default |

The totals `fixed_assets` (B), `current_assets` (C), `total_assets` and
`total_liabilities_and_equity` are optional and checked; when given, the current and
non-current block uses them in place of components that are missing.

### Reclassified balance sheet (Appendix B.1)

`operating_fixed_assets`, `operating_working_capital` (`total` or `trade_receivables`,
`inventories`, `other_operating_assets`, `trade_payables`, `other_operating_liabilities`),
`operating_provisions`, `invested_capital`, `non_operating_assets` (labelled amounts),
`total_funds_invested`, `equity`, `quasi_equity_items`, `net_financial_position` (`total`,
`position` in the SPEC-0007 type, its `other_items` not given being the default `[]`, listed
in `meta.defaults_applied`; `current`, `non_current`), `debt_like_items` (the `dcf.fcff`
type, with `measurement_basis`) and `total_sources`. Every total its formula allows is derived
from what is given; a total given is checked against its derived value. The net financial
position total is, in this order, the total given, the total of `position`, or `current` +
`non_current`; in the last case the maturity relation is not checked, because it would compare
the total with itself. Treatments and adjustments do not apply to a reclassified year: give the
totals already adjusted.

`current_non_current` is optional, with the fields of the result's block: `fixed_assets`,
`current_assets`, `inventories`, `cash`, `total_assets`, `current_liabilities` and
`non_current_liabilities`, each zero or more. Each output of the block is computed from the
amounts given: total assets are derived as fixed assets + current assets when not given, and
checked against them when given; inventories are taken from
`operating_working_capital.inventories` when not given, and checked against them when both are
given. A part missing is listed in `diagnostics.not_computed` with `missing_input`. Without the
block, its outputs are listed with `missing_input` and the pointer of the block,
`/years/<i>/reclassified/balance_sheet/current_non_current`. The composition of the net
financial position needs the statutory form: in a reclassified year it is listed as
`not_applicable`, with no pointer to give, and a convention says so.

### Statutory income statement (Appendix A.2)

| Reference | Field | Layer | Choice |
| --- | --- | --- | --- |
| A1 | `revenue` | value of production | fixed |
| A2, A3 | `change_in_product_inventories` (signed, positive for an increase) | value of production | fixed |
| A4 | `own_work_capitalised` | value of production | fixed |
| A5 | `other_revenue_and_income` | value of production, core | default |
| B6, B11 | `purchases`, `change_in_raw_material_inventories` (signed, positive for a decrease) | value added (`materials_consumed`) | fixed |
| B7, B8 | `services`, `use_of_third_party_assets` | value added | fixed |
| B9 | `personnel_costs` | EBITDA | fixed |
| B10 a, b | `depreciation_and_write_downs.depreciation_and_amortisation` (or `value_adjustments_of_fixed_assets`, B10 a to c, less B10 c) | depreciation and amortisation | fixed |
| B10 c | `depreciation_and_write_downs.write_downs_of_fixed_assets` | depreciation and amortisation, or investing result with the treatment `investing` | default |
| B10 d | `depreciation_and_write_downs.write_downs_of_receivables` | other charges below EBITDA, or investing result with the treatment `investing` | default |
| B12, B13 | `provisions_for_risks`, `other_provisions` | operating profit | fixed |
| B14 | `other_operating_expenses` | value added, core | default |
| C15 | `income_from_equity_investments` | investing result; income from operating investments when B.III is wholly `operating` (P2) | follows B.III |
| C16 | `other_financial_income` | investing result | fixed |
| C17, C17-bis | `interest_and_other_financial_charges`, `exchange_gains_and_losses` (signed, positive for a net gain); optional `exchange_gains` and `exchange_losses` within C17-bis, zero or more | financing result | fixed |
| D18, D19 | `revaluations_of_financial_assets`, `write_downs_of_financial_assets` | investing result | fixed |
| 20, 21 | `income_taxes` (signed), `profit_or_loss_for_the_year` (signed) | taxes as given; check | fixed |

The totals `value_of_production` (A), `costs_of_production` (B), the B10 `total`,
`difference_between_value_and_costs_of_production` (A − B), `financial_income_and_charges`
(C), `value_adjustments_of_financial_assets` (D) and `profit_before_tax` are optional, signed
and checked. Total A stands in for its items in the value of production, and total D for D18
and D19 in the investing result, when their items are not given.

### Reclassified income statement (Appendix B.2)

`revenue`, `value_of_production`, `purchases`, `materials_consumed`, `value_added`,
`external_costs`, `personnel_costs`, `ebitda`, `depreciation_and_amortisation`,
`other_charges_below_ebitda`, `income_from_operating_investments`, `operating_profit`,
`investing_result`, `profit_before_financing_and_taxes`, `non_recurring_result`,
`financing_result`, `interest_and_other_financial_charges`, `profit_before_tax`,
`income_taxes` and `net_income`, all optional. EBITDA (value added − personnel costs), profit
before financing and taxes (operating profit + investing result), profit before tax and net
income are derived when not given and checked exactly when given, and so are value added
(value of production − `external_costs`) and operating profit (EBITDA − depreciation and
amortisation − `other_charges_below_ebitda` + `income_from_operating_investments`), with
`external_costs` (signed), `other_charges_below_ebitda` and
`income_from_operating_investments` (zero or more) defined as in the statutory form (E1, E2,
P2); to have operating profit derived, give `income_from_operating_investments`, zero when there
is none. The
reconciliations with A − B need the statutory form and are listed in `diagnostics.not_computed` with no
pointer to give.

## Treatments

Stated once in `treatments` and applied to every statutory year. The input schema publishes
the default of the two write-down treatments, `"default": "operating"`. A treatment is needed only
when its aggregate is given and not zero; when it is needed and missing, the outputs that depend
on the aggregate are not computed and `diagnostics.not_computed` names the treatment and its permitted
destinations.

| Treatment | Values | Default |
| --- | --- | --- |
| `financial_fixed_assets` | `operating`, `non_operating`, `financial_asset` | none |
| `shareholder_loans` | `financial_debt`, `quasi_equity` | none |
| `derivative_liabilities` | `financial_liability`, `operating_provision` | none |
| `write_downs_of_receivables` | `operating` (B10 d in the other charges below EBITDA), `investing` (B10 d in the investing result) | `operating`, listed whenever a statutory year gives an income statement |
| `write_downs_of_fixed_assets` | `operating` (B10 c with depreciation and amortisation), `investing` (B10 c in the investing result) | `operating`, listed whenever a statutory year gives an income statement |

`treatment_overrides` of a year accept only `financial_fixed_assets` and `shareholder_loans`,
as `{"destination": ...}` or `{"split": [{"destination", "amount", "label"}, ...]}` with parts
summing to that year's aggregate. A part of shareholder loans that is financial debt may give
its `beyond_one_year`, at most the part; a `quasi_equity` part cannot (`FM-E001`), because it
has no maturity in the net financial position. When every part is financial debt with its
`beyond_one_year`, the parts' amounts beyond one year equal the loans'; otherwise that relation
is not checked, but a sum already larger than the loans' is refused (`FM-E026`).

## Adjustments

Each adjustment is one entry per year it applies to, with `kind` (which selects the adjustment
and the fields it takes; the input schema describes each value), `date` (the date of that
year), `label` and `reason` (not blank, repeated in the entry of each year), the fields of its
kind and `amount`. A year with no entry has no such adjustment. `kind`, `label` and `date`
identify an entry: two entries with the same three are `FM-E001` `duplicate`, and a `date`
that matches no year is `FM-E001` `enum`, with the dates of the years in `expected`. With a
single year without a date, entries omit `date`. An amount larger than what remains in its
source is `FM-E026`.

| Kind | Source | Target | Fields |
| --- | --- | --- | --- |
| `non_operating_asset` | B.I, B.II, C.II or C.III | non-operating assets | `aggregate` |
| `financial_receivable` | C.II | net financial position, other financial asset | `maturity` |
| `operating_cash` | cash of the net financial position | operating working capital | none |
| `accrued_interest` | E | net financial position, other financial liability | none |
| `tax_instalments` | payables D (remainder) | debt-like items | `maturity` |
| `non_current_trade_payables` | payables D (remainder) | net financial position, other financial liability | none |
| `debt_like_provision` | B or C (operating) | debt-like items | `aggregate`; optional `interest_cost` (employee severance indemnity only) |
| `dividends_declared` | equity | debt-like items | none |
| `investing` | A5 or B14 | investing result | `aggregate`; optional `related_non_operating_asset` (reported) |
| `non_recurring` | A1, A5, B6, B7, B8, B9, B10 a and b, B10 c, B10 d, B12, B13, B14, C15, C16, C17, C17-bis (not A2 and A3, A4, B11, D18, D19, 20 or 21) | non-recurring result | `aggregate`; `amount` signed for C17-bis |
| `intercompany_financing` | payables D (remainder), within the line it names | net financial position, gross debt | `counterparty` (`subsidiaries`, `associates`, `parents`, `sister_companies`), `maturity` |
| `lease` | double entry (below) | operating fixed assets, net financial position, equity; B8, B10, C17 | in place of `amount`: `asset`, `liability`, `liability_current`, `prepayment`, `payments`, `depreciation`, `interest` |

A `non_recurring` adjustment labels a part that is exceptional in size or incidence (art. 2427
n. 13, OIC 12): it leaves its aggregate and the subtotals above, and enters the non-recurring
result (componenti non ricorrenti). An `investing` adjustment moves income or charges of a
non-operating asset (rent of an investment property, for example) out of A5 or B14 into the
investing result.

An `intercompany_financing` adjustment moves the financial part of the payables to a group
company (an interest-bearing loan from the parent, for example) into gross debt, current with
`within_one_year` and non-current with `beyond_one_year`. Its amount is checked against what
remains of the remainder of payables D and, when the line it names (`payables.to_parents` for
`parents`) is given, against what remains of that line (`intercompany_financing_within_group_payables`,
`not_checked` without the line, with a convention). Operating working capital and the net
financial position rise by the same amount, so total funds invested still equal the sources.

A `non_recurring` part of C17-bis is signed, positive for a part of the exchange gains and
negative for a part of the exchange losses. With `exchange_gains` and `exchange_losses` known
(given, or one derived from C17-bis and the other), it is checked against what remains of the
gains or the losses, so a one-off loss inside a net gain can be moved; otherwise it has the sign
of what remains of C17-bis and at most its size (`FM-E026`). Profit before tax and net income
do not change.

A `lease` restates a lease by the financial method (OIC 12): the right-of-use asset
joins operating fixed assets; the liability joins gross debt of the net financial position
(decision P3; ESMA32-382-1138 paragraph 180), with its `liability_current` part current; the prepayment (maxicanone)
leaves assets D (the separate line when given, otherwise the part presented within C.II, which
then leaves C.II); asset − liability − prepayment is the equity effect, added to equity with
its formula in the explain. In the income statement the payments leave B8, the depreciation is
added to depreciation and amortisation and the interest to C17. No deferred taxes are computed,
so profit before tax and net income differ from the statutory amounts by payments −
depreciation − interest: payments and depreciation are lines of both reconciliations with A − B,
and interest is in the financing result. Each amount moved is listed in
`adjustments_applied` with its `line`.

## Outputs

`years` is in chronological order. Per year: `label`, `date`, `input_pointer` (the position
of the year in the input, `/years/<i>`), `form`, `layout`, then:

| Field | Meaning |
| --- | --- |
| `balance_sheet.operating` | `operating_fixed_assets`, `operating_working_capital`, `trade_working_capital`, `operating_provisions`, `invested_capital` |
| `balance_sheet.non_operating_assets` | Labelled amounts in the `dcf.fcff` type, outside invested capital; with their total |
| `balance_sheet.sources.debt_like_items` | Each `{label, value, measurement_basis, basis_note}` of the `dcf.fcff` bridge: `measurement_basis` `book_value` (the carrying amount), `basis_note` `null`, since the carrying amount needs no note |
| `balance_sheet.total_funds_invested` | Invested capital + non-operating assets |
| `balance_sheet.sources` | `equity`, `quasi_equity_items`, `net_financial_position`, `debt_like_items` (at book value), `rounding_difference` (always present, normally 0; see [Accuracy](#accuracy)), `total_sources` |
| `balance_sheet.sources.net_financial_position` | `position` (SPEC-0007 type), `total`, `current`, `non_current`, `composition` by source; `esma_view` when requested (see [ESMA view](#formula)) |
| `balance_sheet.excess_cash` | C.IV less operating cash |
| `current_non_current` | `fixed_assets`, `current_assets`, `inventories`, `cash`, `total_assets` (less item A), `current_liabilities`, `non_current_liabilities`; from total B, total C and total assets when given |
| `income_statement` | The layers of Appendix B.2 (see [Formula](#income-statement-appendix-b2)), `ebitda_definition` and `reconciliations`; items named after a statutory item (`revenue`, `purchases`, `materials_consumed`, `personnel_costs`, `depreciation_and_amortisation`, `interest_and_other_financial_charges`) are core amounts, after the adjustments |
| `assignments` | Each aggregate given: reference, `aggregate_pointer`, amount, destination, origin (`mapping` or `analyst`) |
| `adjustments_applied` | Each adjustment of the year: `input_pointer` (its entry, `/adjustments/<k>`), `kind` (one of the kinds of [Adjustments](#adjustments)), label, amount, reason, `source_pointer`, target; for a lease, one entry per amount with its `line` (`asset`, `liability`, `prepayment`, `equity_effect`, `payments`, `depreciation`, `interest`), and `interest_cost` for the interest cost of a debt-like employee severance indemnity. A part of a C17-bis derived from its parts names `exchange_gains` (a gain) or `exchange_losses` (a loss) as its source |

At the root, beside `years`, `changes` holds one entry per pair of consecutive years (see
[Changes between years](#changes-between-years)), empty for one year, and `amounts_unit` echoes
the unit given, `null` when none was given.
Pointers into the input keep the positions given (`/years/<i>`); pointers into the result use
the chronological positions (`/value/years/<k>`).

The checks and the outputs not computed are not in `value` (version 2, SPEC-0012): they are in
the `diagnostics` block of the result.

| Field | Meaning |
| --- | --- |
| `diagnostics.checks` | Each relation of each pair of years, at `/value/changes/<p>` in pair order, then each relation of each year: `{"id", "status", "pointer", "pointers"}`, `status` `reconciled` or `not_checked`, `pointer` the block (`/value/changes/<p>`, or the year's block at its chronological position, `/value/years/<k>`), `pointers` the inputs on both sides (none for a pair); ordered by pointer, then by id |
| `diagnostics.not_computed` | Each output not computed, `{"pointer", "reason_code", "reason", "missing_any_of", "permitted"}`, ordered by pointer: `missing_input` with the missing inputs in `missing_any_of`, one set per way to compute the output, the total given before its parts (in a reclassified year, also the current and non-current block when it is not given); `choice_required` for a missing treatment, with `permitted` `[{"pointer", "values"}]` (the treatment and its permitted destinations); `not_applicable` for an output the form given cannot supply (the composition of the net financial position of a reclassified year); a change between years not computed at `/value/changes/<p>/<field>`, with the entries of the amounts it needs |

| Output | Feeds |
| --- | --- |
| `net_financial_position.position` | `net_financial_position` of `dcf.fcff` and `ratios.capital_structure` |
| `non_operating_assets` | `non_operating_assets` of `dcf.fcff` |
| `debt_like_items` | `debt_like_items` of `dcf.fcff` |
| `current_non_current` | `ratios.liquidity` and `ratios.capital_structure` |
| `invested_capital` | `invested_capital` of `ratios.profitability` |
| `operating_profit` | `ebit` of `dcf.free_cash_flows`; `ebit` of `ratios.profitability` for ROI on invested capital (non-operating assets enter the bridge at their value and are outside invested capital) |
| `profit_before_financing_and_taxes` | `ebit` of `ratios.debt_service` (interest covers) and of `ratios.profitability` for ROA on total assets |
| `depreciation_and_amortisation` | `depreciation_and_amortisation` of `dcf.free_cash_flows` |
| `changes[p].change_in_operating_working_capital` | `change_in_net_working_capital` of `dcf.free_cash_flows` for the later year of the pair, unchanged: both are positive for an increase |
| `revenue`, `ebitda` with `ebitda_definition`, `net_income` | `ratios.profitability`; `ebitda` also `ratios.debt_service` |
| `interest_and_other_financial_charges` | `interest` of `ratios.debt_service` |
| `purchases` | `purchases` of `ratios.working_capital`; `cost_of_sales` is not returned (Decision 13): an income statement by nature does not contain it |

## Defaults

Every default is listed in `meta.defaults_applied` and in `explain.conventions`, in input
order: a depth-first walk of the input, in the order of the fields of the input schema (the
years first, each balance sheet before its income statement, then `treatments`), the same rule
for every method ([audit trail](../concepts/audit-trail.md)). The defaults are:

- by year, each statutory aggregate given whose destination is a default of Appendix A (B.I,
   B.II, C.II, C.III, C.IV, assets D, provisions B, employee severance indemnity C, payables D,
   liabilities E; then A5 to `value_of_production`, B14 to `external_costs`, B10 c to
   `depreciation_and_amortisation` and B10 d to `other_charges_below_ebitda`, each while its
   treatment is not given): `pointer` is
   the pointer of the item, `value` the destination, and the convention reads "assigned to". An
   aggregate counts as given when its amount is: a node holding only a part of it (for example
   `receivables.trade`) does not;
- `treatments.write_downs_of_receivables` and `treatments.write_downs_of_fixed_assets`,
   `operating` when not given, each listed whenever a statutory year gives an income statement,
   because they decide what is computed (decision A4 of 2026-11-09, amending F1); when such a
   default places a B10 c or B10 d that is not zero, warning `FM-W015` in
   `diagnostics.warnings`, at the treatment's pointer, names the default and the subtotal it
   moves (ADR 0014, default admission test 4);
Fixed destinations are not defaults and are not listed, nor are the items taken as zero because
they are not given ([Best effort](#best-effort)): each is stated in a convention of its year
(decision L1 of 2026-12-23).

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Years | sorted by `date`, in any order given, and returned in chronological order with their input positions; consecutive years one financial year apart: the same month and day one calendar year later, 28 February after 29 February, or both month ends (28 February 2023, 29 February 2024) | the only order; one line lists the dates and their input positions |
| Amounts unit | `units`, `thousands` or `millions`, echoed; no amount is scaled | none; the line states that no unit was stated |
| Missing input | output null, listed in `diagnostics.not_computed` | never zero, never an error |
| Checks | on exact values, each side the exact sum of the amounts given, only when both sides are given | `not_checked` otherwise |
| Layout | `ordinary`, `abridged`, `micro_entity` | echoed; no number depends on it |
| Provisions B, employee severance indemnity C | operating provisions; debt-like by adjustment | default |
| Net financial position | C.III and all of C.IV inside; operating cash out by adjustment | default |
| Payables to group companies (D.9 to D.11-bis) | operating working capital; financial part to gross debt by `intercompany_financing`, with its maturity | operating working capital, stated |
| C17-bis in a `non_recurring` adjustment | signed part; within the exchange gains or losses when known, otherwise with the sign of C17-bis, at most its size | fixed, stated |
| Exchange gains and losses | with two of C17-bis, gains and losses given, the third derived and stated; one part alone not used, stated | none |
| Hedging derivative assets within C.III | functional: own current component; ESMA: outside line C, reconciling item | none taken out when not given, stated with the ESMA view |
| Views of the net financial position | functional; `esma` added on request | functional only |
| ESMA lines B; E and F; I and J | B zero; E and F reported as G, I and J as their sum, declared in `not_separable` | fixed, stated |
| ESMA placement of shareholder loans, intercompany financing, derivative liabilities, accrued interest and tax instalments | declared by the analyst in `esma_placements`, stated with its basis; a loan in K by its part beyond one year | none: the lines wait (`choice_required`) |
| Bridge items | carrying amount, `book_value` | fixed |
| Current and non-current | statutory amounts beyond one year of C.II and D, read as twelve months; provisions and the employee severance indemnity non-current, prepayments and accruals current, unless their part beyond one year is given; not changed by the adjustments | default, each reported |
| Amount given as zero without its part beyond one year | both parts zero (a part is zero or more and at most its amount); not a default, nothing in `meta.defaults_applied`; the check of the part stays `not_checked` | fixed, stated per year and node (amendment J) |
| Financial debt, shareholder loans or trade payables not given within payables D given as zero; trade receivables not given within receivables C.II given as zero | zero, financial debt and loans with both parts zero (the parts of an aggregate are zero or more and at most the aggregate); not a default, nothing in `meta.defaults_applied`; loans need no treatment | fixed, stated per year and part (amendment K) |
| Item A not given | zero, the same amount for equity and total assets | fixed, stated per year (D1, L1) |
| "Of which" parts not given | none within their aggregate, also when the aggregate is not given | fixed, stated per year and part (D2, L1) |
| Statement not given | every output of that statement null, listed; none returned as zero | fixed (L2) |
| C17-bis not given, both exchange parts given | derived as gains − losses, used as given in every layer and relation | fixed, stated (L3) |
| Derivatives | liabilities treated as financial: non-current in the net financial position; assets follow B.III (non-current) or C.III (current) | fixed, stated (D3) |
| A5, B14 | core; investing and non-recurring parts by adjustment | default, listed (Decision 7) |
| C15 | investing result; income from operating investments when B.III is given, not zero and wholly `operating` for the year; waits for the treatment of B.III when C15 and B.III are given and not zero and the treatment is missing | follows B.III (P2, A3, D2-IS) |
| C16, D18, D19 | investing result | fixed |
| C17, C17-bis | financing result; C17-bis given or derived from its parts | fixed |
| EBITDA | value added − personnel costs, returned as `ebitda_definition` | fixed (Decision 8) |
| Write-downs and revaluations | D18, D19 in the investing result; B10 c and B10 d `operating` (below EBITDA) or `investing` | `operating`, listed (Decision 17, E3, P1) |
| B10 a to c as one amount | with B10 c `investing`: depreciation and amortisation unless its B10 c part is given | fixed, stated (Decision 8) |
| Interest cost of the employee severance indemnity | in personnel costs (B9); with a debt-like indemnity and its `interest_cost`, in the financing result | in B9, stated when the indemnity is debt-like (P2) |
| Leases | as reported; financial method by adjustment, no deferred taxes | as reported (Decision 9) |
| Taxes | item 20 as given; no IRES, IRAP, deferred taxes or NOPAT | fixed |
| Changes between years | amount of the later year − amount of the earlier year, as returned, signed as the amount (positive for an increase; net financial position: more net debt); one entry per pair of consecutive years; empty list for one year | fixed, stated |
| Change not computed | `null`, listed with the reason, missing inputs and permitted values of the year amounts it needs | never zero, never derived from other changes |
| Capital expenditure | not estimated from the changes | fixed, stated |
| Funds invested and sources between years | Δ total funds invested = Δ total sources, listed as a relation; a difference is a defect | fixed, stated |
| Pairs that differ in form, layout, overrides or adjustments | computed from the amounts as returned; the difference stated for the pair | fixed, stated |
| Closed formulas and totals | each computed exactly from the values its step writes and rounded once, half to even (issue #561) | fixed |
| Rounding difference | net income and total sources carry the line `rounding_difference`, the amount that makes them equal as shown to item 21 and to total funds invested; 0 unless the amounts need more digits together than a decimal holds | fixed, reported |

## Checks

Each relation is checked exactly when both sides are given: each side is the exact sum of the
amounts given, never a sum rounded to the decimal type, so a consistent statement is never
refused and sides that differ, by any amount, are always refused, with no tolerance. `FM-E026`
gives both amounts, each the exact value of its side rounded once, the exact difference rounded
once (never 0), the pointers and the fix. Every relation of every year is
checked before the call returns an error, so one call reports every inconsistency between
totals and parts, each as an entry of `error.errors` in the canonical order (decision L5 of
2026-12-23): two years with a wrong total give two entries. An invalid input (`FM-E001`) in any
year is found by the validation of the whole call, before any relation is checked, so it stops
the `FM-E026` of every year (ADR 0014 G5). An adjustment larger than its source stops its own year only. A side is built only from items the
user gave: item A or an "of which" part taken as zero never enters a check, and the message and
the `pointers` of a checked relation name only items given. A part presented within C.II or D
counts as given: its separate line is then zero, because the part is inside C or D.
Without total assets, for example, total assets rebuilt as A + B + C + D are compared when item
A is given and line D is given or presented within C.II.

Statutory form: B.I and B.II net = gross − accumulated; total B, total C, total equity, total
assets and total liabilities and equity against their items; total assets = total liabilities
and equity; parts beyond one year and "of which" parts within their aggregate; the profit of
A.IX = item 21; a split of an override = the year's aggregate; the maturities of a split of
shareholder loans (see [Treatments](#treatments)); the totals of the income statement (A, B,
B10 a to c, B10, A − B, C, D, profit before tax, item 21); B10 c, or without it B10 a and b,
within B10 a to c; the current part of a lease liability within the liability; the interest
cost of the employee severance indemnity within what remains of B9; each line of payables to
group companies, and their sum, within payables D (`payables_to_group_companies_within_payables`) and each
`intercompany_financing` entry within what remains of its line
(`intercompany_financing_within_group_payables`); C17-bis = exchange gains − exchange losses
(`exchange_gains_and_losses_of_which`); the hedging derivative assets within C.III
(`hedging_derivative_assets_within_current_financial_assets`). Each of these four is listed only
for a year that uses its input. Reclassified form: operating working capital, invested capital, total
funds invested, the net financial position (against its position and its maturities) and total
sources against their components, and total funds invested = total sources; EBITDA, profit
before financing and taxes, profit before tax and net income against their derivation by
Appendix B.2, and value added and operating profit against theirs; the total assets of the
current and non-current block against fixed assets + current assets, and its inventories
against those of the operating working capital, when both sides are given. Between consecutive
years: the change in total funds invested equals the change in total sources
(`change_in_funds_invested_equals_change_in_sources`), checked when both are computed.

The layers of the statutory income statement are built from the same items as its totals, so
on exact values profit before tax equals A − B ± C ± D and net income equals item 21, apart from
the lease restatements, and each reconciliation adds up exactly; a difference is a defect
(`FM-E012`). These identities, and total funds invested against total sources, are compared on
exact values; as shown, net income and total sources carry a rounding difference when the lines
shown do not add up to them ([Accuracy](#accuracy)).

In the statutory form total funds invested equal the sources whenever every item is given,
because the identity follows from the relations above. When they differ, the items given do not
balance once the separate lines taken as zero are counted (item A, and lines D and E presented
within C.II or D): the result is `FM-E026` (maintainer approval of 2026-11-08), which names
only those lines and states the fix: an amount given differs, or one of these items taken as
zero is not zero; when total assets or total liabilities and equity are not given, the fix
also names them, since their relations locate the amount that differs. An "of which" part taken
as none moves an amount within one side and is not named. With
every item given, a difference is a defect (`FM-E012`). This relation names no pointer in
`diagnostics.checks`: its sides are computed outputs, and its status counts the items taken as zero.

For statements filed in euro units, give the rounding reserve within other reserves (A.VI), so
that the totals reconcile exactly.

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | Both forms in one entry; a year `label` that is blank (`blank`) or names a year already named (`duplicate`: the same label once the spaces around it are removed, or the date that names another year); `treatment_overrides` for a year with neither form (`requires`); a year without a date when there is more than one (`missing`); two years with the same date (`conflict`); consecutive years, in date order, not one year apart; an adjustment entry whose `date` matches no year (`enum`), without a `date` when the years are dated (`missing`), with a `date` when the single year has none (`conflict`), or repeating the `kind`, `label` and `date` of another (`duplicate`); a negative amount where the layout has none (a lease amount and every amount of the current and non-current block included); an override of another aggregate; `beyond_one_year` on a `quasi_equity` part of a split; a blank label, reason or `related_non_operating_asset`; an adjustment on a reclassified entry; a `non_recurring` adjustment of D18 or D19; an `investing` adjustment of an aggregate other than A5 or B14; an `interest_cost` on a debt-like provision other than the employee severance indemnity; an `intercompany_financing` without `counterparty` or `maturity` (`missing`); a negative amount of a `non_recurring` adjustment of an aggregate other than C17-bis; a view of `net_financial_position_views` that is unknown (`enum`) or repeated (`duplicate`); an `esma_placements` entry without the ESMA view (`requires`), accrued interest placed in K, or shareholder loans or intercompany financing placed `excluded` (`enum`), or tax instalments due within one year placed in K (`conflict`); a `null` element of a list; an unknown field or value |
| `FM-E008` | Arithmetic overflow (inputs far outside a realistic range) |
| `FM-E009` | A date that does not exist or is outside 1900 to 2199 |
| `FM-E012` | Defect: total funds invested differ from the sources of a statutory year with every item given; a reconciliation with A − B, or of the ESMA view, does not add up; the reorganised profit differs from the statutory one other than by the lease restatements; the change in total funds invested differs from the change in total sources of a pair; a year amount of a change is `null` without its entry in `diagnostics.not_computed` |
| `FM-E026` | A relation of the statements does not reconcile, the total assets and the inventories of a reclassified current and non-current block included; the funds invested of a statutory year differ from its sources once the separate lines taken as zero are counted (named in the message); an adjustment, or the interest cost of the employee severance indemnity, exceeds what remains in its source; B10 c, or without it B10 a and b, exceeds the B10 a to c group it belongs to; the current part of a lease liability exceeds the liability; an `intercompany_financing` entry exceeds what remains of its line, or a line of payables to group companies, or their sum, exceeds payables D; a `non_recurring` part of C17-bis has the opposite sign or a larger size than what remains of C17-bis, or exceeds what remains of the exchange gains or losses; exchange gains − exchange losses differ from C17-bis, or a derived part is negative; the hedging derivative assets exceed C.III, or a non-operating part of C.III exceeds C.III less them |

## Limitations and practice notes

- **Deferred tax assets** (C.II 5-ter) stay in receivables, and so in operating working capital.
  To exclude them from working capital, move them with a `non_operating_asset` adjustment of
  `receivables` and state why in its reason.
- **Income of financial fixed assets** (decision P2 of 2026-11-09): only C15 follows B.III
  treated as `operating`. C16 includes the interest on loans within B.III (B.III.2), which the
  layout does not give separately, and stays in the investing result; under a split of B.III,
  C15 stays there too, because the income of each part is not given.
- **Receivables within financial fixed assets** (B.III.2) follow the treatment of B.III and are
  always non-current in the current and non-current block, also for the part due within one
  year that art. 2424 asks to disclose.
- **Comparative years before 2016.** Before D.Lgs. 139/2015, own shares were presented as
  assets (B.III.4 or C.III.5) with a reserve in equity; from 2016 they are deducted from equity
  through the negative reserve A.X. Give a year before 2016 as restated in the comparative
  column of the following filing, or deduct the own shares from their asset aggregate and give
  them as A.X, so that the years compare.
- **Employee severance indemnity** (TFR, liabilities C) is an operating provision by default,
  as are provisions B; when the analyst treats it as debt, a `debt_like_provision` adjustment
  moves it, with its reason, to the debt-like items for the bridge, and its optional
  `interest_cost` moves the revaluation of the year from B9 to the financing result (P2).
- **Payables to group companies** (D.9 to D.11-bis; bills payable D.8 stay in the remainder)
  stay in operating working capital; their financial part moves to gross debt only by an
  `intercompany_financing` adjustment, with its maturity and reason. The numbering D.9 to
  D.11-bis follows art. 2424 as amended by D.Lgs. 139/2015 and is still to be checked against
  the published text; no number depends on it.
- **Exchange differences.** C17-bis is a net amount. A non-recurring part of it is signed; to
  move a one-off loss inside a net gain, give `exchange_gains` and `exchange_losses`. When the
  year does not give C17-bis but gives both parts, C17-bis is derived from them, with its step
  and a convention, and enters the financing result and the relations of total C like a C17-bis
  given (decision L3 of 2026-12-23; R53).
- **Leases** are restated without deferred taxes (Decision 9): the tax effect of the
  restatement stays in item 20 as reported.
- **Changes between years: framework and restated comparatives.** The engine cannot see the
  accounting framework that produced a reclassified year, or whether a comparative year was
  restated. It takes the amounts as given and compares them as returned: give the years on the
  same basis, for example the comparative column of the later filing.

## Accuracy

Additions and subtractions only; no multiplication or division.

- **Checks.** Every relation, identity and remainder of a source is computed and compared on
  exact values, the exact sums of the amounts given: no rounding enters a check. In both forms of
  a year a total that no decimal can show is held exactly until the relations are decided: a
  relation it enters is refused with `FM-E026`, with the pointers of both sides and the exact
  difference, and `FM-E008` is returned only when no relation of that statement differs. A
  refusal says which of the amounts it names were rounded as the input was read: its message
  ends with `; warning FM-W001: ` and the text of that warning, the value given and the value
  used, so the amounts of a refusal are never amounts read differently without notice.
- **Amounts shown.** An aggregate or subtotal shown is the exact sum of the lines its step
  writes, rounded once, half to even, to the decimal type (the totals rule). It is exact, with no
  rounding at all, whenever every subtotal of the year, written with the largest number of
  decimal places among the amounts given, has at most 28 significant digits: for amounts with
  two decimal places, subtotals below 10^26.
- **Beyond that size.** A subtotal that needs more digits is rounded to 28 or 29 significant
  digits, by at most half a unit of its last digit, and a subtotal built on it adds its own
  rounding. A subtotal shown can then differ in its last digits from the exact sum of the
  amounts given.
- **Rounding difference.** Two totals are equal on exact values and are read against each other: net
  income with item 21, and total sources with total funds invested. So that they are equal as shown
  too, to the last digit, each carries a line `rounding_difference`, as Italian practice does for
  statements drawn up in units of euro without decimals (art. 2423, sixth paragraph, of the Italian
  Civil Code): the amounts rounded to the unit no longer add up, and established practice shows the
  difference as a rounding reserve in equity and as a rounding difference in the income statement.
  `income_statement.net_income` is the exact net income rounded once, item 21 as given when the
  statement gives it (apart from the lease restatements), and `income_statement.rounding_difference`
  is that amount less profit before tax − income taxes as shown.
  `balance_sheet.sources.total_sources` is `total_funds_invested` as shown, and
  `balance_sheet.sources.rounding_difference` is that amount less the sources shown line by line.
  The same holds in both forms of a year: in the reclassified form net income is the one given or
  derived from its components, and total sources the one given or derived, wherever the funds
  invested equal the sources. A total of the sources given is therefore shown as total funds
  invested, to which it is equal on exact values: when the amounts need more digits together than a
  decimal holds, the amount shown can differ from the amount given in its last digits, and the step
  of total sources then ends with the amount given and the reason. Each is always present: 0 for any
  statement whose sums a decimal holds exactly, and 0 when its total is not computed. When it is not
  0 the step of the total writes the line "rounding difference", so the step adds up, and a step
  gives its formula. For example revenue of 7 × 10^27 with purchases 0.86, other financial income
  0.95 and income taxes 0.09 has item 21 of 7000000000000000000000000000: profit before tax is shown
  as 7000000000000000000000000000, the rounding difference is 0.09 and net income is
  7000000000000000000000000000. The other subtotals carry no such line.
- **Changes between years.** A change is one subtraction of two amounts shown, rounded once
  when a decimal does not hold the difference. A change whose difference exceeds the decimal
  range is not computed (`out_of_range`) and the rest of the result is returned; it is never
  refused.

## Verified against

- Golden cases in `tests/golden/statements.reorganise/` (the ordinary and abridged layouts of
  one company with identical outputs, for the balance sheet and for both statements, a missing
  treatment, a few totals only, treatments and overrides over several years, one case per
  adjustment kind, subscribed capital unpaid, dividends declared, a lease restatement,
  write-downs with both treatments, a loss-making year, grouped depreciation, leap-year and
  month-end dates, years given newest first, the reclassified form of the same company, one
  `FM-E026` case per relation with its not-checked twin, and the input errors), whose expected
  values come from
  `scripts/reference_statements.py`, an exact decimal reference at 50 digits written from the
  appendices of SPEC-0005 without reading the engine; its income statement section was written
  before the engine's.
- `python/tests/test_reference_statements.py`: the engine against that reference on 400 seeded
  random calls in both forms, every output, reconciliation, check, default and
  `diagnostics.not_computed` entry, including items taken as zero, splits of shareholder loans
  with maturities, reclassified net financial positions given by their parts, every adjustment
  kind and the lease double entry.
- Version 3 contract tests (`crates/fairmark-core/tests/statements_v3.rs`): every permutation
  of dated years gives the same value; an adjustment applies to the year of its date only; a
  node given as one decimal gives the same result as its `total`; each `amounts_unit` gives
  the same numbers; the reclassified current and non-current block, with every part, with a
  part missing and without the block.
- Amendment H: golden cases of the intercompany financing, the signed part of C17-bis and its
  exchange gains and losses, the ESMA view with its reconciling items, best effort, the
  placements declared by the analyst or missing and the reclassified and not-requested cases,
  with their errors; 400 more seeded calls with these inputs against the reference; a
  regression test that runs every golden case of the method that existed before the
  amendment, and the 400 earlier seeded calls, and finds the same value, checks, outputs not
  computed, defaults, warnings, error reports and explain steps (the label of a C17-bis part
  excepted). The reference and the engine of the amendment were written by the same author;
  an independent numerical audit of 2026-12-19 recomputed the golden cases and 4,700 values
  of seeded calls with no difference, and a second audit of 2026-12-20 recomputed the rules
  changed after it (loans placed in K by their part beyond one year, the placement of
  intercompany financing) with no difference. No published ESMA table has been re-derived:
  by decision L4 of 2026-12-23 the independent source of the ESMA view is the reference
  written from SPEC-0005 alone by the promotion numerical audit of 2026-12-23,
  `scripts/audit/statements_reference.py`.
- Amendment I (changes between years, version 4): golden cases of three years given out of
  order, one year without a date, two years (the AC27 company), best effort, a missing
  treatment, a year without a form, the reclassified form against the statutory form,
  mixed forms, different layouts and an adjustment in one year only, whose expected values
  are differences of expected values already audited, re-derived by hand in SPEC-0005 and
  confirmed by the extended reference; a synthetic two-year company on the structure of
  OIC 10, Appendix A, Schema 1 (`synthetic-oic10-two-years`), and a synthetic year with both
  statements (`synthetic-company-one-year`), each re-derived by hand in the file. The worked
  example of an Italian textbook (decision I8) is not yet re-derived: no textbook is cited
  until its edition and page are recorded. Rust properties on random calls of two to four
  years: each change is the later amount − the earlier one, the changes over the pairs add up
  to the last amount − the first, and the identities between changes hold where their terms
  are computed. A regression test finds every golden case of the method that existed before
  version 4, and the 400 seeded calls, unchanged apart from the additions of version 4. The
  reference extension and the engine of amendment I were written by the same author, so the
  independent check is the numerical audit of the pull request.
- Amendment J (a zero amount needs no maturity split): golden cases of zero shareholder loans
  without their split on the synthetic year (current 0 and non-current 500000, as the CNDCEC
  lines it records), of financial debt given as the one decimal 0 with the ESMA view, and of
  the refusals of a part above a zero amount; the two golden files of `main` that it changes
  (`synthetic-oic10-two-years`, 44 to 40 outputs not computed; `synthetic-company-one-year`,
  the two parts added) were changed with the maintainer's approval of 2026-12-22. A Rust
  property: leaving out the part beyond one year of a zero amount gives the same values,
  outputs not computed and defaults as giving it as 0. The reference extension and the engine
  were written by the same author, so the independent check is the numerical audit of the pull
  request.
- Amendment K ("of which" parts of payables given as zero): the golden case
  `zero-payables-without-financial-parts` (the balance sheet of the example company with
  payables D given as zero: net financial position −290000, current −300000, non-current 10000;
  current liabilities 50000, non-current 250000) and the refusal
  `error-zero-payables-financial-debt`; the golden case
  `zero-receivables-and-payables-without-trade` (C.II and D given as zero without their trade
  parts: trade working capital 400000); Rust tests of the missing parts of a non-zero
  aggregate, of the refusal of a trade part above a zero aggregate, of loans taken as zero
  without treatment and of a split of them; the seeded comparison of amendment J reaches every
  part. No golden file of `main` changes. The reference extension and
  the engine were written by the same author, so the independent check is the numerical audit
  of the pull request.
- Rust properties: total funds invested equal the sources; profit before financing and taxes
  equals operating profit + investing result; profit before tax equals A − B ± C ± D; net
  income equals item 21; the reconciliations add up; the treatment `operating` changes neither
  EBITDA nor profit before financing and taxes; an intercompany financing of x raises the net
  financial position, gross debt and operating working capital by x; the lines of the ESMA
  view add up, its reconciliation ends at M, and the functional view is the same with and
  without the ESMA view and the hedging input.
- Amendment L (promotion review and audit, issue #543): golden cases of a year without an
  income statement and of one without a balance sheet, of C17-bis derived from its parts, of the
  parts beyond one year of provisions given without their total (`non_current_liabilities`
  860000, the value of the promotion audit's reference), of two years each with a total that
  differs (two `FM-E026` in one report), and of a blank or repeated year label and an override
  of a year without a form, each derived by hand in its file; Rust tests of the items taken as
  zero stated in the conventions, of every inconsistency between totals and parts reported in
  one call and of an adjustment whose source is missing; a golden case of two labels that name
  the same year once their spaces are removed, derived by hand; and a test that compares the
  engine with the promotion audit's reference (`scripts/audit/statements_reference.py`) on the
  600 seeded calls of `scripts/audit/statements_requests.py`. The engine and `scripts/reference_statements.py` were
  changed by the same author, so the independent check is the promotion audit's reference.

## Sources

Civil Code art. 2424, 2425 and 2435-bis; IFRS 18; OIC 10; OIC 12; ESMA32-382-1138; Koller, Goedhart, Wessels, *Valuation*. The full list, with editions, sections and status, is in [SPEC-0005](https://github.com/salvo8519/fairmark/blob/main/specs/0005-statements-reclassification/spec.md#sources); the source of each golden case is in [`tests/golden/statements.reorganise/`](https://github.com/salvo8519/fairmark/tree/main/tests/golden/statements.reorganise).
