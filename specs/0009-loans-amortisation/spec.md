# SPEC-0009 — Loans: instalment, number of instalments, future value and amortisation schedules

| | |
| --- | --- |
| Status | Approved — 2026-11-08, maintainer decisions recorded below |
| Milestone | M1 |
| Owner | @salvo8519 |
| Formula basis | Closed forms of the level-payment (annuity) loan and the period-by-period recurrence of the outstanding balance, as commonly adopted in lending practice and in the amortisation types defined by Regulation (EU) 2016/867 (AnaCredit); verified against the ECMA-376 worked examples of the spreadsheet loan functions, at least one worked example from a published financial mathematics textbook or a regulatory example, an independent 50-digit reference script and `numpy_financial` |
| Related | Issues #135 (this spec), #136, #137; SPEC-0002 (rates, timing, annuities); issue #85 (M6, debt schedule); issue #498 (Amendment A); issue #580 (Amendment B) |
| Amendment A | Approved — 2026-12-21, maintainer decisions recorded in the amendment. Rounding of every amount of a schedule, as a bank schedule, and refusal of a rounded amount that does not repay principal; `loans.amortisation_schedule` version 4 (issue #498; R23 to R32, AC16 to AC27) |
| Amendment B | Approved — 2026-12-29: two regimes, schedules in advance (#580; R38 to R53) |
| Commit scope | `loans` (existing in `scripts/conventions.py`) |

## Problem
Analysts value companies that carry bank debt and build business plans that include new
loans. They need the instalment of a loan, the number of instalments needed to repay it, the
future value of an amount and a series of payments, and the full amortisation schedule with
the interest portion, the principal portion and the outstanding balance of every period. In
spreadsheets these figures depend on a sign convention, an implicit compounding and an
implicit rounding, and the last instalment rarely brings the balance exactly to zero. Italian
practice also distinguishes constant-instalment (French) from constant-principal
amortisation and uses an initial interest-only period (preammortamento); an analyst must be
able to state which one applies and see it in the audit trail.

## Scope
**In scope:**
- Instalment of a constant-instalment loan, with an optional balloon amount.
- Number of instalments needed to repay a loan with a given instalment.
- Future value of a present amount and a level series of periodic payments.
- Amortisation schedules for three amortisation types: French (constant instalment),
  fixed amortisation schedule (constant principal portion) and bullet; an optional principal
  grace period (interest only) at the start; an optional balloon amount at maturity.
- Payments in arrears or in advance for the instalment and the future value; payments in
  arrears for schedules. The periodic rate is derived from an annual borrowing rate or given
  directly. An explicit rounding convention for the instalment and a final adjustment
  that brings the outstanding balance exactly to zero.

**Out of scope:**
- Debt schedule of a company, levered returns and equity waterfall: issue #85 (M6).
- Dated schedules with calendar dates, actual day counts, business-day rolling and a broken
  first period (the "preammortamento tecnico" that aligns the first instalment to a calendar
  date). Periods here are equal fractions of a year.
- Variable or indexed rates, rate resets, caps and floors, prepayments and renegotiation.
- Fees, charges and the annual percentage rate of charge (APRC). The rate input of this
  spec is the borrowing rate; the APRC is a different quantity (see "Terminology and
  sources").
- Schedules with payments in advance: planned for a later method version.
- Amortisation types other than the three above (for example the AnaCredit "German" type,
  rising instalments, sinking funds).

## User stories
- As an analyst, I want the instalment of a loan from its principal, annual borrowing rate,
  payment frequency and number of instalments, so that I can put new debt into a business
  plan.
- As an analyst, I want the full amortisation schedule of an existing loan, French or
  Italian-style constant principal, with an initial interest-only period, so that the interest
  and the outstanding balance of every year feed the plan and the net financial position.
- As an analyst, I want instalments rounded to the cent as the bank does and a last instalment
  that clears the balance exactly, so that the schedule reconciles with the bank statement.
- As an AI agent, I want each convention (timing, rate conversion, rounding, final adjustment)
  to be an explicit input or a reported convention, so that I never state a figure that rests
  on an assumption the user did not see.

## Requirements (EARS)

### Common to all loan methods
- **R1** — THE ENGINE SHALL accept the rate in exactly one of two forms: (a) an annual
  borrowing rate `rate`, decimal fraction, with its `compounding` (the five options of
  SPEC-0002 R3) and the `payment_frequency` (annual, semi-annual, quarterly, monthly), all three
  required; or (b) a `periodic_rate`, decimal fraction per payment period, as `tvm.annuity`
  accepts. In form (a) it SHALL derive the periodic rate as the equivalent annual rate with
  compounding equal to the payment frequency, divided by the number of payments per year,
  reusing the conversion of `rates.convert`. There is no default compounding.
- **R1a** — IF both forms, neither form, or form (a) without its compounding or payment
  frequency is given, THEN THE ENGINE SHALL return `FM-E001` naming the missing or
  conflicting fields.
- **R2** — THE ENGINE SHALL accept the payment timing `ordinary` (in arrears: each instalment
  at the end of its period) or `due` (in advance: each instalment at the beginning of its
  period), the same values as `tvm.annuity` (SPEC-0002 R11). The timing is required.
  `loans.instalment` and `tvm.future_value` accept both values; `loans.number_of_instalments`
  accepts both; `loans.amortisation_schedule` accepts `ordinary` only in version 1 and returns
  `FM-E001` for `due`.
- **R3** — IF the principal is zero or negative, the number of instalments is 0 or above
  10000, or a field is missing or unknown, THEN THE ENGINE SHALL return `FM-E001`; IF the
  periodic rate is −100% or lower, THEN it SHALL return `FM-E003`.
- **R4** — WHEN the periodic rate is zero, THE ENGINE SHALL use the limit forms (instalment
  (P − B) / n, number of instalments (P − B) / A) and show them as a separate step.
- **R5** — Every loan result SHALL list in `explain.conventions` the timing, the rate form
  used, the source compounding and payment frequency (form (a)), the periodic rate, the
  rounding convention and every default applied; and in `explain.steps` the periodic-rate
  derivation with the numbers substituted (form (a)) or the periodic rate as given (form (b)).

### Instalment (issue #136)
- **R6** — WHEN given a principal P, the rate inputs of R1, a number of instalments n, a
  timing and an optional balloon amount B (default 0), THE ENGINE SHALL return the constant
  instalment A such that the present value at the periodic rate i of the n instalments and of
  B paid at the end of period n equals P:
  A = (P − B (1 + i)^−n) · i / (1 − (1 + i)^−n) for `ordinary`, divided by (1 + i) for `due`;
  together with the total amount paid and the total interest.
- **R7** — IF the balloon amount is negative or not lower than the principal, THEN THE ENGINE
  SHALL return `FM-E020`.

### Number of instalments (issue #136)
- **R8** — WHEN given a principal, the rate inputs of R1, an instalment A and a timing (no
  balloon amount in version 1; a `balloon_amount` field is rejected as unknown), THE
  ENGINE SHALL return the exact number of periods n* = −ln(1 − i P' / A) / ln(1 + i), where
  P' = P for `ordinary` and P / (1 + i) for `due`; the number of instalments ⌈n*⌉; and the
  amount of the final, reduced instalment that brings the outstanding balance exactly to zero.
- **R9** — IF A ≤ i P' (the instalment does not exceed the interest accruing on the
  balance, so the balance never decreases), THEN THE ENGINE SHALL return `FM-E021`; IF ⌈n*⌉
  exceeds 10000, THEN it SHALL return `FM-E001`.

### Future value (issue #136)
- **R10** — WHEN given a present amount PV (default 0), a level periodic payment PMT
  (default 0), a rate per period r, a number of periods n and a timing, THE ENGINE SHALL return
  the future value at t = n: FV = PV (1 + r)^n + PMT · ((1 + r)^n − 1) / r, the payment term
  multiplied by (1 + r) for `due`, and n · PMT for the payment term when r = 0. Amounts of the
  same sign are accumulated in the same direction; a negative amount is a withdrawal. The rate
  per period follows the `tvm` convention of SPEC-0002 (no annual-rate conversion). Both
  timings are accepted. There is no separate outstanding-balance method: the balance after any
  instalment is read from the schedule (R12).
- **R11** — THE ENGINE SHALL report the sign convention of R10 in `explain.conventions`, and
  `FM-E001` IF both PV and PMT are omitted.

### Amortisation schedule (issue #137)
- **R12** — WHEN given a principal, the rate inputs of R1, a number of instalments n (the full
  term, grace period included), the timing `ordinary`, an amortisation type, an optional principal grace
  period g (default 0) and an optional balloon amount B (default 0), THE ENGINE SHALL return
  one row per period with: period number, payment time, instalment, interest portion,
  principal portion and outstanding balance after the instalment; and the totals of
  instalments, interest and principal.
- **R13** — WHEN the amortisation type is `french`, THE ENGINE SHALL amortise P − B over the
  n − g periods after the grace period with the constant instalment of R6, the interest
  portion of each period being i times the outstanding balance at the start of the period.
- **R14** — WHEN the amortisation type is `fixed_amortisation_schedule`, THE ENGINE SHALL
  repay (P − B) / (n − g) of principal in each period after the grace period, the interest
  portion being i times the outstanding balance at the start of the period.
- **R15** — WHEN the amortisation type is `bullet`, THE ENGINE SHALL charge interest only in
  every period and repay the full principal with the last instalment; IF a balloon amount or a
  grace period is given with `bullet`, THEN it SHALL return `FM-E020` or `FM-E022`
  respectively.
- **R16** — WHEN a principal grace period g > 0 is given, THE ENGINE SHALL charge interest
  only in the first g periods; IF g is not lower than n, THEN it SHALL return `FM-E022`.
- **R17** — WHEN a balloon amount B > 0 is given, THE ENGINE SHALL repay B together with the
  last instalment and report it as a separate field of the last row; IF B is negative or not
  lower than the principal, THEN it SHALL return `FM-E020`.
- **R18** — Instalment k of a schedule is paid at the end of period k (time k). Schedules with
  payments in advance are not part of version 1 (R2).
- **R19** — THE ENGINE SHALL accept an optional rounding convention: number of decimal places
  from 0 to 6 and a rounding mode, `half_up` or `half_even`, both stated explicitly when
  rounding is chosen (no default mode); without the field there is no rounding. Rounding
  applies to the amount that the schedule type keeps constant, so that the type keeps its
  meaning: the instalment of `loans.instalment` and of a French schedule, and the principal
  portion of a fixed amortisation schedule. Interest portions are not rounded. In a French
  schedule the principal portion of each period is the rounded instalment minus the interest
  portion; in a fixed amortisation schedule the instalment is the rounded principal portion
  plus the interest portion. A bullet schedule has no constant amount to round other than
  its interest, which is not rounded, so rounding does not change it. The outstanding balance
  follows from the principal portions. Decision of 2026-12-22 (numerical audit of #516, F5):
  the rounded amount is its exact value rounded once, never a 28-digit decimal rounded again
  (1.0099999999999999999999999999 / 2 = 0.50499999999999999999999999995 rounds to 0.50, its
  decimal 0.5050000000000000000000000000 to 0.51). Decision of 2026-12-22 (F8): the level
  instalment of R6 is one exact rational, (P (1 + i)^n − B) i / ((1 + i)^n − 1), divided by
  (1 + i) when due, (P − B) / n at a rate of zero, computed with exact powers and rounded once
  to a decimal and, with rounding, once to the decimal places chosen; the principal portion of
  R14 is the exact (P − B) / (n − g). `loans.instalment` version 4 and
  `loans.amortisation_schedule` version 4. Review of 2026-12-22 (G performance): the expression
  is evaluated by the fixed-width path with a proven error bound of ADR 0019 P2 and by the exact
  rational only when that bound cannot decide a rounding, at 28 digits or at the places chosen;
  the result is the exact rule's in every case, at the cost of version 3.
- **R20** — THE ENGINE SHALL set the principal portion of the last period equal to the
  outstanding balance at its start (the balloon amount included), so that the final outstanding balance
  is exactly zero, and SHALL report the difference between the last instalment and the regular
  instalment as `final_adjustment`, with a step in `explain`. This applies with and without
  rounding.
- **R21** — IF, with rounding, the outstanding balance would become negative before the last
  period, or the final adjustment would make the last principal portion or the last
  instalment negative (rounding too coarse for the loan), THEN THE ENGINE SHALL return
  `FM-E023`.
- **R22** — THE ENGINE SHALL include in `explain.steps` the instalment or principal-portion
  formula with the numbers substituted; the recurrence stated once with its formula
  (interest = i × opening balance; principal = instalment − interest; closing balance =
  opening balance − principal); the first period with the numbers substituted; the final
  adjustment; and the totals. The rows of the output carry the per-period numbers.

## Conventions and parameters
| Convention | Options | Default | Source |
| --- | --- | --- | --- |
| Rate form | (a) annual borrowing rate with compounding and payment frequency, or (b) periodic rate | exactly one, required | `tvm.annuity`; Fairmark convention |
| Source compounding of the rate (form a) | annual, semi_annual, quarterly, monthly, continuous | required, no default | SPEC-0002 R3; constitution III |
| Payment frequency (form a) | annual, semi_annual, quarterly, monthly | required | Regulation (EU) 2016/867, "payment frequency" |
| Periodic rate (form a) | equivalent rate with compounding = payment frequency, divided by payments per year | fixed | SPEC-0002 `rates.convert` |
| Payment timing | ordinary (in arrears), due (in advance); schedules: ordinary only in version 1 | required | SPEC-0002 annuity timing |
| Amortisation type | french, fixed_amortisation_schedule, bullet | required | Regulation (EU) 2016/867 Annex IV; Delegated Regulation (EU) 2020/1224 RREL35 |
| Principal grace period | 0 to n − 1 periods, interest only | 0 | Delegated Regulation (EU) 2020/1224 RREL36; World Bank loan terms |
| Balloon amount | 0 ≤ B < P, currency units | 0 | Delegated Regulation (EU) 2020/1224 RREL41 |
| Rounding | none, or decimal places 0 to 6 with an explicit mode half_up or half_even; applies to the amount the schedule type keeps constant (instalment, or principal portion for a fixed amortisation schedule) | none | practice varies: an explicit input |
| Final adjustment | last principal portion = opening balance of the last period | always applied, reported | this spec (R20) |
| Future value sign convention | same sign accumulates, negative is a withdrawal | fixed | this spec (R10); differs from the spreadsheet cash-flow sign convention |
| Interest of a period | i × opening balance (compound interest regime) | fixed | Cass. SU 15130/2024 par. 9, as quoted by Carlomagno (Amendment B, Sources) |

## Acceptance criteria
- **AC1** (R6, R1) — ECMA-376 worked example: principal 10000, rate 0.08 with monthly
  compounding and monthly payments, 10 instalments: instalment 1037.03 in arrears and 1030.16
  in advance (published to two decimals).
- **AC2** (R6, R7) — Instalments with a balloon amount match the 50-digit reference within
  1e-19; B < 0 and B ≥ P return `FM-E020`.
- **AC3** (R8, R9; maintainer decisions of 2026-12-28, R36 items 6 to 8; the criterion of
  version 4, kept as history: version 5 follows AC43 and R45 of Amendment B) — The number of
  instalments recomputes the instalment of AC1 within 1e-15 (n* = 10); a non-integer case gives
  ⌈n*⌉ and a final instalment that matches the reference schedule; an instalment equal to i P'
  returns `FM-E021`; a `balloon_amount` field returns `FM-E001`; agreement with
  `numpy_financial.nper` on ten random loans. The round trip holds when the rounded instalment
  repays the loan and the interval of its number of instalments holds one whole number: the
  instalment of `loans.instalment`, rounded in any way (to nearest, down or up; trailing zeros
  change nothing) to the units digit or to a decimal place, gives back its number of
  instalments, or the result carries `FM-W022`. An instalment rounded to tens, hundreds or
  thousands is the exact amount it states, and the result is the exact plan for that amount
  (maintainer decision of 2026-12-29; `python/tests/test_reference_loans.py`: 60 seeded loans
  on a pull request, 520 with `FAIRMARK_FULL_LOAN_SAMPLE=1`, both timings, both rate forms,
  periodic rates from −5% to 300% and one to 9999 instalments, against the exact reference of
  `scripts/reference_loans.py`; 424002 at 0.717% repaid by 20900 gives 23 instalments).
- **AC4** (R10, R11) — ECMA-376 worked examples, converted to this sign convention:
  payment 1000, rate 0.01, 12 periods, ordinary: 12682.50; present amount 500 and payment 200,
  rate 0.005, 10 periods, due: 2581.40; payment 2000, rate 0.11 / 12 (entered to 28 significant digits), 35 periods, due: 82846.25;
  present amount 1000 and payment 100, rate 0.005, 12 periods, due: 2301.40. Omitting both
  amounts returns `FM-E001`.
- **AC5** (R13) — ECMA-376 worked examples of the principal portion: principal 200000, rate
  0.08 annual, 10 annual instalments in arrears: principal portion of period 10 = 27598.05;
  principal 2000, rate 0.10 monthly compounding, 24 monthly instalments: principal portion of
  period 1 = 75.62. Full French schedules match the reference within 1e-19.
- **AC6** (R14, R15) — Fixed amortisation schedule and bullet schedules match the reference;
  `bullet` with a balloon returns `FM-E020`, with a grace period `FM-E022`.
- **AC7** (R16, R17) — A French schedule with a 2-period grace period and a balloon of 20% of
  the principal matches the reference: interest-only rows 1 and 2, the balloon in the last row;
  g ≥ n returns `FM-E022`.
- **AC8** (R2, R18) — `loans.amortisation_schedule` with timing `due` returns `FM-E001`;
  instalment k of a schedule is at time k.
- **AC9** (R19, R20) — With rounding to 2 decimal places `half_up`, every French instalment
  except the last equals the rounded instalment, every fixed-amortisation-schedule principal
  portion except the last equals the rounded constant principal portion, interest portions are
  not rounded, the final balance is
  exactly 0 and `final_adjustment` equals the reference. Rounding without a mode returns
  `FM-E001`. Without rounding, |`final_adjustment`| < 1e-18 × principal while (1 + i)^n ≤ 1e10
  (for example 1200 periods at 1.9% or 470 periods at 5%); beyond that range its size is
  documented in the Accuracy section; the final outstanding balance is exactly 0 in every
  case.
- **AC10** (R21) — Principal 10, rate 0, 20 instalments, French, rounding to 0 decimal places
  `half_up` (instalment 0.5 rounds to 1, the balance reaches zero after 10 periods) returns
  `FM-E023`.
- **AC11** (R4) — Rate zero: instalment (P − B) / n, number of instalments P / A, future value
  PV + n · PMT; each shown as a separate step.
- **AC12** (R1a, R3) — Principal 0, n = 0, n = 10001, an unknown field, both rate forms,
  neither rate form, and an annual rate without compounding return `FM-E001`; a periodic rate
  of −1 returns `FM-E003`.
- **AC12a** (R1) — The same loan given with form (a) and with the equivalent periodic rate in
  form (b) gives the same instalment and schedule.
- **AC13** (R5, R11, R22) — Every new method reports its conventions and the steps listed;
  the schedule explain has a bounded number of steps independent of n (unit test per method).
- **AC14** (property) — For every schedule: the row identities (instalment = interest portion +
  principal portion; closing balance = opening balance − principal portion) and the sum of
  principal portions equal to the principal hold within 10^-26 of the principal (each row is
  rounded once at the engine's 28 significant digits; restated on 2026-12-17, SPEC-0015 D28);
  the closing balance of the last row is exactly 0; the sum of instalments equals the sum of interest and principal portions; balances
  are non-increasing after the grace period; with no rounding and a periodic rate of zero or
  above, the present value of the instalments at the periodic rate equals the principal within
  1e-18 relative. At a negative periodic rate each discount factor is above 1 and amplifies the
  last stored digit of every row, so no bound is promised: the methodology page states the
  measured deviation (restated on 2026-12-17, SPEC-0015 D28).
- **AC15** (R6, R13, R14) — At least one golden case reproduces a worked example from a
  published financial mathematics textbook or a regulatory example (French or fixed
  amortisation schedule), with the source, edition and page cited in the golden file.

## Golden-case sources
- **Reference script**: `scripts/reference_loans.py`, written independently of the Rust code
  from the closed forms and the recurrence above, computed at 50 significant digits with the
  Python `decimal` module (the pattern of `scripts/reference_time.py`).
- **Published worked examples**: ECMA-376 Part 1, SpreadsheetML formulas, the examples of the
  loan instalment, principal portion and future value functions (AC1, AC4, AC5), viewed at
  `https://webapp.docx4java.org/OnlineDemo/ecma376/SpreadsheetML/PMT.html`, `.../PPMT.html`,
  `.../FV.html`. These are used as worked examples only; their function names are not used as
  names in Fairmark.
- **Textbook or regulatory worked example (required)**: at least one schedule from a
  published financial mathematics textbook or a regulatory example, cited with edition and
  page in the golden file (AC15). It is selected by the test engineer before implementation;
  no source is invented, and if none can be obtained the maintainer is asked.
- **Implementations cross-checked**: `numpy_financial` (`pmt`, `nper`, `fv`, `ipmt`, `ppmt`)
  and the spreadsheet functions of Excel and LibreOffice.

## Interfaces
- New method ids:
  - `loans.instalment` — constant instalment (R6, R7).
  - `loans.number_of_instalments` — number of instalments and final instalment (R8, R9).
  - `tvm.future_value` — future value of a present amount and level payments (R10, R11).
    It belongs to the `tvm` theme because its rate is per period, like `tvm.annuity`.
  - `loans.amortisation_schedule` — schedule for the three amortisation types (R12 to R22).
- New module `crates/fairmark-core/src/loans.rs` (theme `loans`); `tvm.future_value` in
  `tvm.rs`. All schema changes are additive (new methods, version 1).
- Input fields (snake_case, units in the schema doc comments): `principal` (currency units),
  `rate` (annual borrowing rate, decimal fraction), `compounding`, `payment_frequency`
  (form (a)) or `periodic_rate` (form (b)),
  `number_of_instalments`, `timing`, `instalment` (currency units), `amortisation_type`,
  `principal_grace_periods` (number of periods), `balloon_amount` (currency units),
  `rounding` (`decimal_places`, `mode`); for `tvm.future_value`: `present_value`, `payment`,
  `rate` (per period), `periods`, `timing`.
- Output fields: `instalment`, `periodic_rate`, `total_paid`, `total_interest`;
  `exact_number_of_periods`, `number_of_instalments`, `final_instalment`; `future_value`;
  `rows` (`period`, `time`, `instalment`, `interest_portion`, `principal_portion`,
  `balloon_amount`, `outstanding_balance`), `totals`, `final_adjustment`.
- New error codes, provisional (`FM-E018` and `FM-E019` are taken by SPEC-0006; the final
  numbers are fixed when the variants are added to `error.rs`):
  - `FM-E020` balloon amount out of range (negative, not lower than the principal, or given
    with `bullet`);
  - `FM-E021` the instalment does not exceed the interest of the first period: the loan is
    never repaid;
  - `FM-E022` principal grace period not lower than the number of instalments, or given with
    `bullet`;
  - `FM-E023` with rounding, the balance would become negative before the last period or the
    final adjustment would be negative (rounding too coarse for the loan).
- Python helpers in `python/fairmark/loans.py` and `fm.tvm.future_value`; methodology pages
  `docs/en/methods/loans-instalment.md`, `loans-number-of-instalments.md`,
  `loans-amortisation-schedule.md`, `tvm-future-value.md`.

## Terminology and sources
Method, field and value names use the terminology of international and European financial
practice, verified on the sources below. Spreadsheet function names are not used as names.

| English term (as used in Fairmark) | Italian equivalent | Source (verified 2026-11-08) |
| --- | --- | --- |
| instalment | rata | Directive 2014/17/EU, Annex II Part B, ESIS Section 6 "Amount of each instalment" and Section 7 "amount of the instalment": https://www.legislation.gov.uk/eudr/2014/17/annex/II/part/B |
| interest portion | quota interessi | ESIS Section 7, "interest to be paid per instalment" (link above) |
| principal portion | quota capitale | ESIS Section 7, "capital repaid per instalment" |
| outstanding balance | debito residuo | ESIS Section 7, "outstanding capital after each instalment"; Delegated Regulation (EU) 2020/1224 RREL30 "Current Principal Balance": https://www.legislation.gov.uk/eur/2020/1224/pdfs/eur_20201224_adopted_en.pdf |
| amortisation schedule | piano di ammortamento | ESIS Section 7, "amortisation table" |
| amortisation type | tipo di ammortamento | Regulation (EU) 2016/867 (AnaCredit), Annex IV, "Amortisation type": https://www.legislation.gov.uk/eur/2016/867/adopted/data.htm |
| French (constant instalment) | ammortamento alla francese (a rata costante) | Regulation (EU) 2016/867 Annex IV: "the total amount — principal plus interest — repaid in each instalment is the same" |
| fixed amortisation schedule (constant principal portion) | ammortamento all'italiana (a quota capitale costante) | Regulation (EU) 2016/867 Annex IV: "the principal amount repaid in each instalment is the same"; World Bank, "Level Repayment: The principal is repaid in equal installments": https://thedocs.worldbank.org/en/doc/b2536913e9f6e0104c4ecab5e42ca96e-0340012021/original/Instructions-IFL-Loan-Choice-Worksheet-EN.pdf |
| bullet | bullet (rimborso integrale del capitale con l'ultima rata) | Regulation (EU) 2016/867 Annex IV: "the full principal amount is repaid in the last instalment"; CFA Institute, refresher reading "Fixed-Income Cash Flows and Types": https://www.cfainstitute.org/insights/professional-learning/refresher-readings/2026/fixed-income-cash-flows-and-types |
| principal grace period | preammortamento | Delegated Regulation (EU) 2020/1224 RREL36 "Principal Grace Period End Date" (link above); World Bank: grace period "in which the borrower pays interest on the loan, but makes no principal repayment" (link above) |
| balloon amount | balloon (capitale rimborsato alla scadenza oltre la rata) | Delegated Regulation (EU) 2020/1224 RREL41 "Balloon Amount": "principal repayment to be paid at the maturity date" (link above) |
| borrowing rate | tasso annuo nominale (TAN) | Fairmark term: the annual rate of rate form (a), before fees and charges (R1); no verified source |
| annual percentage rate of charge (APRC), not computed here | tasso annuo effettivo globale (TAEG) | Directive 2008/48/EC Annex I (the APRC equation, retained text on legislation.gov.uk; Amendment B, Sources) |
| payment frequency | periodicità della rata | Regulation (EU) 2016/867 Annex IV, "Payment frequency" |
| payment in arrears / in advance | rata posticipata / anticipata | SPEC-0002 annuity timing (`ordinary` / `due`) and `i18n/glossary.yaml` (rendita posticipata / anticipata) |
| number of instalments | numero delle rate | Directive 2008/48/EC Art. 5(1)(h), "the amount, number and frequency of payments": https://www.legislation.gov.uk/eudr/2008/48/chapter/II/data.pdf |
| future value | valore futuro (montante) | CFA Institute curriculum, time value of money (term in common use; accepted by the maintainer, decision 6) |

Notes on the sources: by the maintainer instruction of 2026-12-29, SPEC-0009 cites only
verified sources. The citations of this table whose official text was not read (Directive (EU)
2023/2225, the Testo unico bancario, the Banca d'Italia mortgage and rate guides, the Corte di
Cassazione abstract of 2023 and brochure of 2024, all read on 2026-11-08 in copies or not at
all) were removed on that date; each term keeps its other verified sources, or is a Fairmark
term (borrowing rate). No page cites the removed texts.

## Decisions (maintainer, 2026-11-08)
1. **Constant principal type value**: the AnaCredit term `fixed_amortisation_schedule` is kept.
   The documentation explains it as the Italian "ammortamento all'italiana" (constant
   principal portion).
2. **Compounding** is required in form (a); there is no default, consistent with "no silent
   defaults" (R1).
3. **Periodic rate**: the loan methods also accept a periodic rate directly, as `tvm.annuity`
   does; exactly one of the annual rate with compounding and payment frequency, or the
   periodic rate (R1, R1a).
4. **Timing**: schedules support payments in arrears only; payments in advance are not
   supported (decision of version 1, unchanged since). `loans.instalment` and
   `tvm.future_value` keep both timings (R2, R18).
5. **Balloon and number of instalments**: `loans.number_of_instalments` does not accept a
   balloon amount in version 1 (R8).
6. **Future value**: `tvm.future_value` is accepted; there is no separate outstanding-balance
   method, the balance is read from the schedule (R10).
7. **Italian terms**: "bullet" and "balloon" stay as English terms with an Italian explanation
   in the glossary; "maxirata" is not used as a term.
8. **Explain**: the recurrence is stated once with its formula, plus the first period with the
   numbers substituted, the final adjustment and the totals; the rows carry the per-period
   numbers (R22).
9. **Rounding** applies to the instalment only; the default is no rounding; when chosen, the
   mode `half_up` or `half_even` is stated explicitly (R19). Clarification recorded on
   2026-11-08: "the instalment" means the amount the schedule type keeps constant, which is
   the principal portion in a fixed amortisation schedule, so that its principal portions stay
   equal before the final adjustment.

Amendment approved by the maintainer on 2026-11-08: AC9 and AC14 restated to the engine's
28-digit precision, after the independent numerical audit.

Amendment approved by the maintainer on 2026-12-17: AC14 restated with one reading, the margin
its tests have applied since this spec (10^-26 of the principal), in place of "to the last of
the engine's 28 significant digits", which could also be read as one unit of that digit. The
measured deviation of the sum of the principal portions is at most 2.2 × 10^-27 of the
principal on 512 seeded schedules (SPEC-0015 D28). In the same restatement the present-value
clause is limited to periodic rates of zero or above, where the seeded test of the methodology
page measures it within 5 × 10^-26 of the principal; at a negative rate it does not hold in
general (1.3 × 10^13 times the principal for an Italian-type schedule of 150,000 at −4.83% over
2,017 periods) and the page states the measured deviation instead. No change to the engine or to
any golden case. Correction of the same day: the first text of this amendment cited 4.7 × 10^-26
and about 10^15, figures from a measurement outside the repository; the seeded tests of
SPEC-0015 review finding S4 replaced them.

Further instructions recorded with the approval: error codes renumbered from `FM-E020`
(provisional, because SPEC-0006 takes `FM-E018` and `FM-E019`); at least one textbook or
regulatory worked example is required among the golden cases (AC15); Banca d'Italia texts are
checked on the official files (superseded on 2026-12-29: the Banca d'Italia citations, never
checked on the official files, were removed; see the notes on the sources above).

### Questions as asked
- [x] 1. Amortisation type values: the proposal uses the AnaCredit names `french`,
  `fixed_amortisation_schedule` and `bullet` verbatim. "Fixed amortisation schedule" is the
  official European name but reads ambiguously in plain English. Keep it, or use a described
  name such as `constant_principal` (not a regulatory term)?
- [x] 2. Compounding default: when omitted, the compounding equals the payment frequency
  (periodic rate = annual rate / payments per year, as for an Italian TAN). Keep this
  documented default, or make the compounding required as in `rates.convert`?
- [x] 3. Should the loan methods also accept a periodic rate directly (as `tvm.annuity`
  does), as an alternative to the annual rate and frequency?
- [x] 4. Payments in advance in the schedule (R18): the proposed convention places the first
  instalment at t = 0 with no interest. Italian textbooks also describe "ammortamento a rate
  anticipate" with interest paid in advance at a discount rate. Is R18 the convention wanted,
  or should schedules support arrears only in version 1?
- [x] 5. Balloon amount: repaid with the last instalment (R17). Should `loans.number_of_instalments`
  also accept a balloon amount?
- [x] 6. Future value: no European regulatory source defines it; it is a CFA Institute
  curriculum term. Is `tvm.future_value` acceptable, and should a loan-specific
  `loans.outstanding_balance` (balance after k instalments) be added, or is the schedule enough?
- [x] 7. Italian terms for "bullet" and "balloon amount": no Banca d'Italia definition was found;
  the glossary keeps the English terms with an Italian explanation. "Maxirata" is common in
  consumer credit but was not verified on an official source. Confirm.
- [x] 8. Explain size: one step per period means up to 10000 steps for a monthly schedule.
  Accept, or use a compact step that references the rows with the recurrence stated once?
- [x] 9. Rounding scope: the proposal rounds the instalment (or principal portion) and the
  interest portions only. Should it also round the outstanding balance shown in each row (it is
  then exact by construction), and is `half_up` the right example default for Italian banks?

## Amendment A of 2026-12-21 — Rounding of every amount, as a bank schedule (issue #498)

Status: **Approved — 2026-12-21** by the maintainer (decisions in the session: Open questions
A1 to A6 and decision A7).
The base text above stays Approved and unchanged;
this amendment adds requirements R23 to R32 and acceptance criteria AC16 to AC27. It is written
against `loans.amortisation_schedule` version 3, the released version, and the input field
names of that version (`rounding.decimal_places`, `rounding.mode`).

### Problem
Today a rounded schedule rounds only the amount the type keeps constant (R19, decision 9): the
instalment of a French schedule, the principal portion of a fixed amortisation schedule. The
interest portion of each period is the exact product of the periodic rate and the opening
balance, so balances carry fractions of a cent. Italian bank mortgage schedules, as described
in issue #498, round the interest of each period to the cent, derive the principal portion and
the outstanding balance from that rounded interest, and let the last instalment absorb the
residual. An analyst who compares Fairmark with the bank's schedule finds differences of one
cent or more in the balances and in the last instalment, and cannot tell a rounding difference
from an input error. Decision 9 remains the default; this amendment adds an explicit choice.

Worked illustration (the loan of the Watts golden case, AC16): 50,000 at a periodic rate of
0.02515625, six instalments of 9,082.24. With today's rounding the balance after period 3 is
about 25,931.2662 (the book prints 25,931.27); a schedule that rounds each interest portion to
the cent gives 25,931.26, and its last instalment is 9,082.25 instead of about 9,082.2571
(final adjustment 0.0171, methodology page). Figures computed by hand for this draft; AC16 has
them re-derived by the reference script.

### Scope of the amendment
**In scope:** `loans.amortisation_schedule`, the three amortisation types, the principal grace
period and the balloon amount, payments in arrears; and the refusal of a rounded schedule that
repays no principal before the last period (R32, decision A7), under both values of
`applies_to`.
**Out of scope:** `loans.instalment` and `loans.number_of_instalments` (they return no
interest rows; their rounding is unchanged); schedules in advance (R2 unchanged); rounding
modes other than `half_up` and `half_even` (Open question A5); calendar-dated schedules and
day counts (out of scope of SPEC-0009).

### User stories
- As an analyst, I want the interest of each period rounded to the cent as my bank does, with
  the last instalment absorbing the residual, so that my schedule matches the bank's cent by
  cent and any remaining difference points to an input, not to rounding.
- As an AI agent, I want the rounding of every amount to be one explicit input, reported in the
  result, so that I can say which convention produced a figure and reproduce the bank's.

### Requirements (EARS)
- **R23** — THE ENGINE SHALL accept, inside `rounding`, an optional field `applies_to` with the
  values `constant_amount` (the behaviour of R19) and `every_amount` (R24). It SHALL use the
  `decimal_places` d and the `mode` of the same `rounding` object; there is no separate number
  of places or mode for the interest. WHEN `rounding` is given without `applies_to`, THE ENGINE
  SHALL apply `constant_amount` and list `{pointer: /rounding/applies_to, value:
  "constant_amount", reason}` in `meta.defaults_applied`, the reason citing the behaviour of
  version 3. WHEN `rounding` is absent, nothing is rounded and no default is listed (unchanged).
  `applies_to` without `decimal_places` and `mode` SHALL be refused with `FM-E001`, as rounding
  without a mode is today (AC9).
- **R24** — WHEN `applies_to` is `every_amount`, THE ENGINE SHALL compute for each period k,
  with u = 10^−d and round(·) the rounding to d places in the chosen mode:
  interest portion I_k = round(i × D_{k−1}) (R27 states how the product is evaluated), and
  - in a principal grace period (k ≤ g): principal portion 0, instalment I_k;
  - `french`, g < k < n: instalment A_r (the instalment of R19, rounded as today), principal
    portion A_r − I_k;
  - `fixed_amortisation_schedule`, g < k < n: principal portion C_r (the principal portion of
    R19, rounded as today), instalment C_r + I_k;
  - `bullet`, k < n: principal portion 0, instalment I_k;
  - in every case D_k = D_{k−1} − principal portion.
  The constant amount is rounded exactly as with `constant_amount`; only the interest
  portions, and the amounts derived from them, change.
- **R25** — For the last period n, THE ENGINE SHALL keep R20: principal portion = D_{n−1}
  (the balloon amount included, reported as in R17), interest portion I_n = round(i × D_{n−1}),
  last instalment = I_n + D_{n−1}, final outstanding balance exactly 0. The residual of all
  roundings is absorbed by the last instalment and reported in `final_adjustment`, whose
  definition (R20) is unchanged. With `fixed_amortisation_schedule` and `bullet` the interest
  rounding does not move the balances, so their `final_adjustment` is the same under both
  values of `applies_to` (AC19).
- **R26** — IF `applies_to` is `every_amount` and the principal or the balloon amount has more
  than d decimal places (after removing trailing zeros), THEN THE ENGINE SHALL return `FM-E001`
  with the pointer of the amount, `/rounding/decimal_places` in `pointers`, and a fix that
  states both ways out (give the amount to d places, or raise `decimal_places`) (Open question
  A3). As a consequence every amount of every row and every total is a whole multiple of u,
  and the row identities and the sum of the principal portions hold exactly. Decision of
  2026-12-22 (numerical audit of #516, F6): the amounts are added and subtracted exactly in
  units of u; IF an amount cannot be held exactly by a decimal at d places (its units above the
  96-bit mantissa, about 7.9 × 10^28: a value above about 7.9 × 10^22 at d = 6, 7.9 × 10^26 at
  d = 2; a total can cross it before the principal does), THEN THE ENGINE SHALL return
  `FM-E008`, reason `range`, at `/principal` with `/rounding/decimal_places` and
  `/number_of_instalments` in `pointers`, never a rounded amount. Decision of 2026-12-22 (F7):
  the check applies to the principal and the balloon amount as read, after a rounding on reading
  (warning `FM-W001`); that warning then names the field, the value given, the value used and
  the fix (give the amount with at most d decimal places), and the conventions state the
  principal used, so that the check is never a dead end.
- **R27** — THE ENGINE SHALL round each interest portion once, from the exact value of the
  product of the opening balance and the periodic rate, with no intermediate rounding, so that
  a value exactly half-way between two multiples of u is resolved by the mode and never by the
  precision of the arithmetic. The periodic rate used is: in form (b), the decimal as given; in
  form (a) with `compounding` equal to `payment_frequency`, the exact quotient of the annual
  rate and the number of payments per year (for example 0.05 / 12, which has no finite decimal
  expansion); in the other form (a) cases, the periodic rate as the engine holds it (the
  correctly rounded value of SPEC-0015), reported as such. The evaluation uses exact integer
  arithmetic inside the building block (ADR 0019); every value that enters or leaves it is a
  `Decimal` (Open question A2).
- **R28** — THE ENGINE SHALL apply R21 (`FM-E023`) and R32 under both values of `applies_to`.
  Under `every_amount` a principal portion before the last period can be zero, or negative
  when the instalment, computed with the periodic rate as held (R19), is below the exact
  interest of the period (for example 1,200.60 at 0.1 a year with monthly compounding and
  payments over 8,000 instalments, d = 2, `half_up`: −0.01); C_r ≥ 0. R32 refuses both.
  (Restated on 2026-12-21 after the numerical audit of #516, finding F2a: the first text
  claimed a principal portion is never negative, from A > i × P, which holds for the exact
  rate but not for the instalment computed with the rate as held.)
- **R29** — THE ENGINE SHALL report in `explain.conventions` the rounding as "d decimal places,
  <mode>, applied to every amount: the <constant amount> and the interest portion of each
  period; the last instalment absorbs the residual" under `every_amount`, and the text of R19
  followed by "(applies_to: constant_amount, default)" or "(given)" under `constant_amount`;
  with `bullet` and `every_amount` it SHALL NOT state that rounding does not change the
  schedule. It SHALL report the evaluation of the periodic rate of R27. It SHALL add to
  `explain.steps`, with no change to the bounded size of R22: the recurrence stated once with
  the rounding (I_k = round(i × D_{k−1})); the first period, and the first period after the
  grace period, with the unrounded and the rounded interest substituted; and the net rounding
  of interest, Σ_k (I_k − i × D_{k−1}), the total by which the rounded interest differs from
  the unrounded interest on the same balances. No warning is added (Open question A4).
- **R30** — THE ENGINE SHALL publish this behaviour as `loans.amortisation_schedule` version 4.
  The input schema change is additive (one optional field with a documented default), but
  version 3 is released and its snapshots `schemas/loans.amortisation_schedule/v3.json` and
  `v3.output.json` are immutable, and a version 3 input that carries the new field is refused as
  unknown; hence a new version. The output schema is unchanged. Every input valid in version 3
  and not refused by R32 SHALL give in version 4 the same `value` bit for bit; the only
  difference in the envelope is the `meta.defaults_applied` entry of R23 when `rounding` is
  given without `applies_to`. An input refused by R32 returned in version 3 a schedule that
  repays its principal only with the last instalment, or `FM-E008` when the balance grew beyond
  the decimal range; version 3 stays unchanged (maintainer
  decision A7). No existing golden case changes: none of them meets the condition of R32
  (checked on the inputs of `tests/golden/loans.amortisation_schedule/` on 2026-12-21; the two
  `error-rounding-too-coarse-*` cases keep `FM-E023` through R21). Clarification of
  2026-12-21 (no decision change): besides `meta.defaults_applied`, the envelope of such an
  input also changes `meta.method_version` (4), the rounding convention of
  `explain.conventions` (R29), and `meta.input_hash`, because the default `constant_amount` is
  written into the canonical input (SPEC-0001 R31): a result saved with version 3 that gives
  `rounding` does not pass `fairmark verify` against version 4, while its `value` is the same.
  R32 applies under both values of `applies_to`, also when `applies_to` is not given (A7).
  Decision of 2026-12-22 (F5, F8): the level instalment of a French schedule, now one exact
  rational (R19), can move in its last digit, and a rounded regular amount by one unit of the
  last place chosen when its exact value lies next to a half; every other input not refused by
  R32 gives the same value. Under
  `every_amount` an amount that a decimal cannot hold to d places is refused (R26, F6).
- **R31** — `loans.instalment` and `loans.number_of_instalments` SHALL NOT accept `applies_to`
  (it is an unknown field there, `FM-E001`); their versions do not change for it. Clarification
  of 2026-12-22: `loans.instalment` moves to version 4 for R19 as decided that day (the exact
  instalment, rounded once), not for `applies_to`; `loans.number_of_instalments` is unchanged.
- **R32** — (Maintainer decision A7.) IF, with rounding, under either value of `applies_to`, the
  principal portion of a period after the principal grace period and before the last period is
  zero or negative (the rounded instalment of a French schedule does not exceed the interest of
  that period, or the rounded principal portion of a fixed amortisation schedule is zero), THEN
  THE ENGINE SHALL return `FM-E023`, reason `range`, at `/rounding/decimal_places`, with
  `/number_of_instalments` in `pointers`, naming the first such period and its two amounts
  (instalment and interest, or the rounded principal portion), and a fix that states what to
  change: more decimal places, or fewer instalments. Principal grace periods and `bullet`
  (whose principal portion is zero before the last period by definition) are not concerned.
  This is the condition of R21, "rounding too coarse for the loan", extended to a schedule that
  does not repay its principal before the last period: one condition, one code, no new code.
  It applies from version 4; version 3 is unchanged. Before this amendment such a schedule was
  returned: its balance stayed constant or grew and the last instalment repaid the whole
  principal as `final_adjustment`, a bullet the analyst had not asked for; or, when the balance
  grew beyond the decimal range, `FM-E008` was returned at `/rounding`.

### Conventions and parameters (additions)
| Convention | Options | Default | Source |
| --- | --- | --- | --- |
| Rounding applies to | `constant_amount` (instalment of `french`, principal portion of `fixed_amortisation_schedule`); `every_amount` (also the interest portion of each period, and the amounts derived from it) | `constant_amount` when `rounding` is given, listed in `meta.defaults_applied`; nothing when `rounding` is absent | R19 and decision 9 (default); issue #498; a Fairmark convention, attributed to no practice |
| Places and mode of the interest rounding | those of `rounding` | fixed, shared | R23 |
| Residual of the roundings | absorbed by the last instalment, reported in `final_adjustment` | fixed | R20; issue #498 |
| Interest before rounding | exact product of the balance and the periodic rate (exact quotient r / m in form (a) when compounding equals payment frequency), rounded once | fixed, reported | R27 |
| Principal and balloon with `every_amount` | at most d decimal places | required | R26 |

### Computability, defaults and checks (additions)
| Output | Inputs it needs | When an input is missing | Checks it takes part in |
| --- | --- | --- | --- |
| `rows[].interest_portion` under `every_amount` | `rounding.decimal_places`, `rounding.mode`, `rounding.applies_to` | `applies_to` missing: documented default `constant_amount` (R23), in `meta.defaults_applied`, no warning; `decimal_places` or `mode` missing: `FM-E001` (unchanged) | row identities (AC24): exact under `every_amount`; within 10^−26 of the principal otherwise (AC14) |
| `rows[]`, `totals`, `final_adjustment` | as in version 3, plus `applies_to` | as above | sum of principal portions = principal: exact under `every_amount` |

No output becomes not computable: the amendment adds a choice, not an input requirement. R32
adds a refusal, not a missing input: a schedule whose rounded amount repays no principal before
the last period is an error (`FM-E023`), never a partial result.

### Acceptance criteria (continued)
Expected values of AC16 to AC21 come from the reference script extended for this amendment
(`scripts/reference_loans.py`, a function written from R24 to R27 without reading the Rust
code), which computes with Python `fractions.Fraction` (exact rationals) and implements the two
modes on exact values. Comparison is exact (tolerance 0): every expected value is a whole
multiple of u.

- **AC16** (R24, R25) — Golden `french-every-amount-watts.yaml`: the input of
  `textbook-watts-business-loan.yaml` with `applies_to: every_amount`. Expected, derived by hand
  in this spec and to be re-derived by the reference script: instalments 9,082.24 in rows 1 to
  5; interest portions 1,257.81, 1,060.98, 859.19, 652.33, 440.27, 222.87; balances 42,175.57,
  34,154.31, 25,931.26, 17,501.35, 8,859.38, 0; last instalment 9,082.25; `final_adjustment`
  0.01; total interest 4,493.45; total instalments 54,493.45. These are the cent-by-cent figures
  already noted in the source of the existing Watts golden case.
- **AC17** (R24, R27) — Golden `french-every-amount-bank-mortgage.yaml`: a synthetic Italian
  mortgage built on the structure of a published Italian bank amortisation table (French,
  monthly instalments, rate in form (a) with monthly compounding, interest rounded to the cent),
  with every number changed so that it is not a copy; the file names the published table,
  publisher, date and URL, and states the changes. At least 120 rows; every row compared.
  If no published table with full rows is found, the case is an ESIS-style monthly schedule
  with synthetic numbers, declared as such in the file, with the reference script as its
  source (decision A6).
- **AC18** (R24, R27) — Golden pair `bullet-every-amount-tie-half-up.yaml` and
  `...-half-even.yaml`: principal 1,001, `periodic_rate` 0.005, 2 instalments, `bullet`,
  d = 2. The interest of each period is exactly 5.005. `half_up`: interest 5.01 per period,
  total interest 10.02, total instalments 1,011.02; `half_even`: 5.00, 10.00, 1,011.00. With
  `constant_amount` the same input gives 5.005 per period and total interest 10.01 (version 3
  behaviour).
- **AC19** (R24, R25) — Golden `fixed-grace-balloon-every-amount.yaml`
  (`fixed_amortisation_schedule`, a grace period of 2 and a balloon) matches the reference.
  Property, for random fixed amortisation and bullet schedules: balances, principal portions
  and `final_adjustment` are identical under `every_amount` and `constant_amount`; the interest
  portions differ by at most u / 2 per period. Clarification of 2026-12-21 (no decision
  change): in form (a) with `compounding` equal to `payment_frequency`, `constant_amount`
  multiplies the periodic rate as held (the 28-place decimal of r / m) while `every_amount`
  rounds the exact product (R27), so the bound is u / 2 + D_{k−1} × 5 × 10^−29 plus half a
  unit of the last digit of the 28-digit product of `constant_amount` (the held rate is within
  5 × 10^−29 of r / m); in form (b) it is u / 2 exactly. (Restated after the numerical audit of
  #516, finding F1: the first clarification gave u / 2 + 10^−20, which fails for balances above
  about 2 × 10^8, for example 1,200,000,001.20 at 0.05 monthly over 2 periods, `bullet`,
  d = 2, `half_even`, by 4 × 10^−20.) Amendment of 2026-12-28 (auditor D3 of the review of
  c7a10ca): `final_adjustment` of a fixed amortisation schedule is computed as its definition
  states, the last instalment shown less the balloon amount less the regular instalment of the
  period (interest plus the constant principal portion), one exact sum rounded once; under
  `constant_amount` the last instalment is the sum of an unrounded interest and the principal
  rounded once, so the two values of `applies_to` agree to one unit of the last digit of that
  instalment (918990078403.8 at 6.74% monthly over 289 periods, d = 1: −10.1 and
  −10.100000000000000000006). 999999999999999999999999999.7 at 0.0123456789 over 2 periods
  has a final adjustment of 0.0019, where the principal portion gave 0.
- **AC20** (R27) — Golden `bullet-every-amount-exact-tie-form-a.yaml`: principal 121.20, `rate`
  0.05 with `compounding` and `payment_frequency` monthly, 2 instalments, `bullet`, d = 2,
  `half_even`. The exact interest is 121.20 × 0.05 / 12 = 0.505, a tie: interest 0.50 per period
  (`half_up`: 0.51). A periodic rate held as a decimal of 28 places (0.0041666…667, rounded
  up) would give 0.5050…004 and round to 0.51 under `half_even`; this case fails such an
  implementation.
- **AC21** (R26, R31) — `every_amount` with principal 1,000.005 and d = 2 returns `FM-E001` at
  `/principal` with `/rounding/decimal_places` in `pointers`; the same with a balloon of
  100.001; `applies_to` without `mode` returns `FM-E001`; `applies_to` given to
  `loans.instalment` returns `FM-E001` (unknown field).
- **AC22** (R25) — Property, French schedules under `every_amount` with a periodic rate i ≥ 0:
  |`final_adjustment`(every_amount) − `final_adjustment`(constant_amount)| ≤ (u / 2) ×
  Σ_{m=0}^{n−g−1} (1 + i)^m + 10^−20. (Derivation: the balance difference obeys
  Δ_k = (1 + i) Δ_{k−1} + e_k with |e_k| ≤ u / 2 after the grace period, and grace-period
  roundings do not move the balance; the margin covers the 28-digit arithmetic of
  `constant_amount`.)
- **AC23** (R23, R30) — Every golden case of `loans.amortisation_schedule` passes unchanged
  under version 4, without `applies_to` and with `applies_to: constant_amount`, with an
  identical `value`; `meta.defaults_applied` contains `/rounding/applies_to` exactly when
  `rounding` is given without it; `schemas/loans.amortisation_schedule/v3.json` and
  `v3.output.json` are unchanged and `v4.json` differs from `v3.json` only by the new field.
  Clarification of 2026-12-21 (no decision change): the version 4 snapshots also correct the
  three descriptions that stated that interest is never rounded, false under `every_amount`
  (the `rounding` property and its definition in `v4.json`, `rows[].interest_portion` in
  `v4.output.json`); the structure of the output schema is unchanged.
- **AC24** (R24, R26) — Property, random schedules of the three types, grace periods and
  balloons under `every_amount`: every instalment, interest portion, principal portion, balance
  and total is a whole multiple of u; instalment = interest portion + principal portion and
  closing balance = opening balance − principal portion exactly; the sum of the principal
  portions equals the principal exactly; the last closing balance is 0; balances are
  non-increasing.
- **AC25** (R29) — Contract cases in `tests/contracts/loans.amortisation_schedule.yaml`: the
  conventions of R29 under both values (and the default), the evaluation of the periodic rate of
  R27, no "rounding does not change a bullet schedule" under `every_amount`; unit test: the
  steps of R29 are present, the net rounding of interest equals Σ (I_k − i × D_{k−1}) of the
  rows, and the number of steps does not depend on n.
- **AC26** (R32) — Golden error cases, each `FM-E023` at `/rounding/decimal_places` with
  `/number_of_instalments` in `pointers`:
  - `error-rounding-no-principal-french.yaml`: principal 1,000, `periodic_rate` 0.01, 1,000
    instalments, `french`, d = 2, `half_up`. The exact instalment is about 10.000477
    (10 + 10 / (1.01^1000 − 1)); rounded, 10.00, equal to the interest of period 1: principal
    portion 0. The same input with `applies_to: every_amount` gives the same error.
  - `error-rounding-no-principal-fixed.yaml`: principal 10, `periodic_rate` 0, 20 instalments,
    `fixed_amortisation_schedule`, d = 0, `half_even`: 0.5 rounds to 0, principal portion 0.
  - `error-rounding-no-principal-french-zero-rate.yaml`: the same loan, `french`: the
    instalment 0.5 rounds to 0.
  Expected values from the reference script; the source line of each file names R32. The
  message names period 1 and its amounts; the fix names more decimal places and fewer
  instalments. Version 3 returned a schedule for each of these inputs.
- **AC27** (R32) — The fix resolves the error: the AC26 French loan with 300 instalments (exact
  instalment about 10.532) returns a schedule with every principal portion before the last
  period positive; a grace period whose principal portions are zero is not refused
  (`fixed-grace-rounded.yaml` unchanged); `bullet` with rounding is not refused. Property: for
  every schedule returned with rounding, every principal portion after the grace period and
  before the last period is positive.

### Golden-case sources (additions)
- **Reference script**: the exact-rational function of `scripts/reference_loans.py` (above),
  independent of the Rust code. It is the source of AC16 to AC21 and of the properties.
- **Published worked example re-derived**: the Watts business loan (AC16), whose input and
  regular payment are published; the cent-by-cent rows are derived, not printed (the book prints
  full-precision rows, as the existing golden case records).
- **Published bank schedule re-derived synthetically** (AC17): selected by `test-engineer`
  before implementation, cited in the golden file; no source is invented.
- **Cross-check**: none of `numpy_financial` or the spreadsheet functions rounds interest per
  period; they are not used for this amendment.

### Interfaces (additions)
- Method: `loans.amortisation_schedule` version 4 (R30); `schemas/loans.amortisation_schedule/v4.json`
  and `v4.output.json` generated, `history.json` gains version 4. Input change: additive
  (`rounding.applies_to`, enum, optional, documented default). Output: unchanged.
- Python helper: `fm.loans.amortisation_schedule(..., rounding_applies_to=...)` beside the
  existing `decimal_places` and `rounding_mode`.
- Errors: `FM-E001` and `FM-E023` reused; no new code. The entry of `FM-E023` in
  `docs/en/reference/errors.md` (and its Italian edition) adds the condition of R32 to its
  meaning and "or use fewer instalments" to its fix. Warnings: none.
- Public page: the methodology page describes `every_amount` as the rounding of every amount to
  the chosen places, with the last instalment absorbing the residual. It SHALL NOT state that
  Italian banks follow this practice, nor name a bank schedule it agrees with, until a source
  is verified in the Sources table below; until then it says that the analyst chooses the value
  that matches the schedule at hand (maintainer decision of 2026-12-21).
- Building blocks: the rounding helper already used by R19; one exact product-and-round
  function inside the core for R27; `Explain`.
- Documentation: `docs/en/methods/loans-amortisation-schedule.md` (inputs, conventions, a
  "Matching a schedule rounded to the cent" example on the AC16 loan, accuracy), its Italian edition, a release note fragment.
- Commit scope: `loans`.

### Sources (amendment)
| Source | Edition, section | Supports | Status |
| --- | --- | --- | --- |
| Valerie Watts, *Business and Financial Mathematics*, Fanshawe College Pressbooks | section 6.1, worked example of the 50,000 business loan, printed pages 543 to 545 | AC16 input and regular payment | verified 2026-11-08 (golden case `textbook-watts-business-loan.yaml`) |

Restated on 2026-12-29 (maintainer instruction: SPEC-0009 cites only verified sources): the
three rows that were "to verify" (an Italian bank practice described by issue #498, a published
Italian bank amortisation table for AC17, Council Regulation (EC) No 1103/97 Article 5) are
removed. `every_amount` is a Fairmark convention offered as a choice of the analyst, attributed
to no bank or law; AC17 uses the synthetic ESIS-style schedule of decision A6; `half_up` is one
of the two modes the analyst chooses, with no source for it as the euro cent rule.

### Decisions (maintainer, 2026-12-21, relayed by the orchestrator)
1. **A1**: `rounding.applies_to` with `constant_amount` and `every_amount`, sharing places and
   mode (R23).
2. **A2**: each interest portion is rounded once from the exact value of the product (R27).
3. **A3**: a principal or balloon amount with more decimal places than requested is refused
   with `FM-E001` and a fix (R26).
4. **A4**: default `constant_amount`, listed in `meta.defaults_applied`, no warning (R23, R29).
5. **A5**: no truncation mode for now; `half_up` and `half_even` only.
6. **A6**: if no published Italian bank amortisation table with full rows is found, AC17 uses
   an ESIS-style monthly schedule with synthetic numbers, declared as such in the golden file,
   with the reference script as its source.
7. **A7** (defect found while drafting this amendment): a rounded instalment or principal
   portion that does not repay principal in a period before the last is refused from version 4,
   with an error whose fix says what to change (more decimal places or fewer instalments);
   version 3 stays unchanged (R32, AC26, AC27). The condition is the one of R21, rounding too
   coarse for the loan, so `FM-E023` is reused.
8. The public page states the Italian bank practice only after a verified source; until then
   the practice stays a source to verify (Interfaces, "Public page"; Sources). (Restated on
   2026-12-29: the "to verify" row is removed; the page attributes `every_amount` to no
   practice, Sources (amendment).)
9. **2026-12-22, numerical audits of #516** (maintainer decisions): F5, the rounded regular
   amount is its exact value rounded once; F8, the level instalment is one exact rational
   rounded once (R19), in `loans.amortisation_schedule` version 4 and in `loans.instalment`
   version 4 (R30, R31); F6, under `every_amount` an amount a decimal cannot hold exactly is
   refused with `FM-E008`; F7, the check of R26 applies to the value as read, with a warning
   `FM-W001` that says how to give it (R26).

### Questions as asked (amendment)
- [x] **A1. Shape and name of the choice.** (a) `rounding.applies_to` with `constant_amount` and
  `every_amount`, sharing places and mode (proposed); (b) a separate top-level
  `interest_rounding` object with its own places and mode; (c) a boolean `round_interest`
  (excluded: ADR 0014 forbids booleans for choices). Recommendation: (a). One rounding rule in
  one place; a bank applies one precision to all amounts; (b) allows combinations no schedule
  uses (instalment to the cent, interest to the euro) and doubles the checks.
- [x] **A2. Evaluation of the interest before rounding (R27).** (a) one rounding of the exact
  product, with the exact quotient r / m in form (a) when compounding equals payment frequency
  (proposed); (b) the product of the balance and the 28-digit periodic rate, documenting that a
  tie can be resolved the other way (AC20 shows one: 0.505 becomes 0.51 under `half_even`).
  Recommendation: (a). A bank computes "balance × TAN / 12" on the stated rate; a cent decided
  by the precision of the arithmetic is exactly the discrepancy this amendment removes, and the
  constitution (IX) does not allow a value decided by guesswork.
- [x] **A3. Principal or balloon with more places than d (R26).** (a) `FM-E001` with the fix
  (proposed); (b) accept, with balances that are not multiples of u and a convention saying so;
  (c) round the principal (excluded: a reinterpretation of an input, constitution IX).
  Recommendation: (a). A bank schedule starts from an amount in cents; (b) loses the exactness
  of AC24 for an input that is almost certainly a typing error.
- [x] **A4. Default and warning.** (a) default `constant_amount` in `meta.defaults_applied`, no
  warning (proposed); (b) the same plus a new warning on every rounded schedule without
  `applies_to`; (c) `applies_to` required when `rounding` is given (breaking: every version 3
  rounded input would be refused). Recommendation: (a). It keeps every version 3 input
  identical (R30); the default is visible in `meta.defaults_applied` and `explain`; a warning
  on every existing rounded call is noise that agents learn to ignore. The methodology page
  shows how to match a bank schedule.
- [x] **A5. Truncation.** Some lenders may truncate interest (round down) instead of rounding
  to the nearest. (a) `half_up` and `half_even` only in version 4 (proposed); (b) add `down`
  now. Recommendation: (a), until a published schedule shows truncation; adding a mode later is
  additive.
- [x] **A6. Published bank schedule (AC17).** If `test-engineer` finds no published Italian
  bank amortisation table with full rows, (a) AC17 uses the structure of an ESIS-style monthly
  mortgage (Directive 2014/17/EU, Annex II, Section 7) with synthetic numbers and the reference
  script as the only source; (b) the amendment waits for a source. Recommendation: ask the
  maintainer at that point; (a) is acceptable because AC16 already re-derives a published
  example and the reference is exact, but the methodology page then does not claim agreement
  with a named bank schedule.

## Amendment of 2026-12-26 — Exact totals and the exact balance recurrence (issue #561)

Status: **Approved by the maintainer on 2026-12-25 and 2026-12-26** (issue #561). The text above
stays Approved. Tier: numerical change. Commit scope: `loans`.

The rule, as decided by the maintainer on 2026-12-25 (ADR 0019 decision 8 and the totals rule
of SPEC-0001 Decision 34): every closed formula is computed exactly and rounded once, and every
total that the explain shows line by line is the exact sum of the values shown on its lines,
rounded once, half to even, through the shared implementation (`num::total`,
`wide::Exact::sum`, `num::once`, `rates::pow`), never a new one. A step of one decimal operation
on the values it writes is already rounded once (the addition, subtraction, multiplication and
division of `Decimal` are correctly rounded: `crates/fairmark-core/tests/wide.rs`); a chain of
operations is computed exactly. Each step can be recomputed from what it writes.

### Problem
`loans.instalment` computed the total paid as n × A rounded, then plus the balloon. The totals
of `loans.amortisation_schedule` added the rows one at a time: the principal portions of a
french schedule of 726069002117942170573040437.0 totalled 726069002117942170573040437.01. The
final instalment of `loans.number_of_instalments` rounded every amount owed of the balance
recurrence: 48310.1 at 0.001739192908556241331787973 repaid by 212.2480531 gave a final
instalment of 2.6896843895113554987789155555 for the exact 2.6896843895113554987789211189, a
difference at the 20th significant digit. Its exact number of periods q × f_ratio / f_i rounded
the product first.

### Requirements (EARS)
- **R33** — THE ENGINE SHALL compute the total paid n × A + B, from the instalment as returned,
  and the exact number of periods q × f_ratio / f_i, from the values its step writes, exactly and
  rounded once (the exact number of periods is superseded by R36 item 1); the totals of
  `loans.amortisation_schedule` and its final adjustment with the totals rule (in integer units
  under `every_amount`, as before).
- **R34** (amends R7; maintainer decision of 2026-12-26) — THE ENGINE SHALL compute every amount
  owed of the balance recurrence of `loans.number_of_instalments` as the exact value of the
  recurrence from b_1 as its step writes it, in closed form, b_1 u^(k−1) − A u (u^(k−1) − 1) / i
  with u = 1 + i (b_1 − (k − 1) A at a rate of zero), decide the number of instalments on those
  exact values (at the fixed width where its bound decides, exactly otherwise) and round only the
  final instalment, once. The conventions say so.

- **R35** (amends R22 and AC14; maintainer decision of 2026-12-26, option (b)) — THE ENGINE
  SHALL compute, in decimal arithmetic, each closing balance of `loans.amortisation_schedule` as
  P − (principal_1 + … + principal_k) held exactly (`wide::RunningSum`) and rounded once, never
  from the closing balance before it rounded; the sign of a closing balance is decided on the
  exact value. Under `every_amount` the amounts are whole units and `opening − principal` is
  exact, as before. The principal portions then add up to the principal within AC14 at every
  horizon; the cost stays one pass over a few limbs per period (10,000 periods in about 0.05 s
  in a release build). The conventions say so.

### Acceptance criteria (continued)
- **AC28** (R33) — `crates/fairmark-core/tests/exact_values.rs`, expected values from Python
  `fractions`: 21 × 28640213345839909793775821.407 + 9297426240867799006.70712 is
  601444489560064346537091256.25 (version 4: …256.26); the principal portions of the schedule of
  the problem total 726069002117942170573040437.
- **AC29** (R34) — The loan of the problem has 291 instalments and a final instalment of
  2.6896843895113554987789211189; the exact number of periods is within one unit of the last
  digit of 290.01266149845910318574575130 (Python `decimal` at 90 digits on the exact share of
  R36 item 1, which supersedes the quotient q × f_ratio / f_i).

- **AC30** (R35) — `crates/fairmark-core/tests/exact_values.rs`, expected values from Python
  `fractions`: 150,000 at 0% over 1,200 periods with 2 periods of grace has the closing balance
  75125.208681135225375626043403 after period 600, a last principal portion of
  125.20868113522537562604340104 and principal portions that add up to 150000 (version 4: within
  2.6 × 10^-21, outside AC14); the property grid of AC14 passes
  (`loans::tests::schedule_properties_hold_on_a_grid`).

- **AC31** (R36; the values of version 4, kept as history: version 5 restates them in AC56 of
  Amendment B) — `crates/fairmark-core/tests/mutants_loans.rs`, expected values from Python
  `fractions` (the recurrence iterated exactly, or its closed form bisected) and `decimal` at 90
  digits (n*). In advance: 10^27 at 0.02563 repaid by 24989518637325351247525910.904 has n*
  within one unit of the last digit of 2614.6700112713238806960143486, 2615 instalments and a
  final instalment of 16813069909771889857472349.31, and one unit of the last digit lower it is
  `FM-E021`; 1000 at 0.05 repaid by 47.61904761904761904761904762 has 1355 instalments, the last
  of 19.740778790706331283379794989; 150 at 0.02563 repaid by 3.7484277955988026871288866355 is
  `FM-E021` naming that same amount as the one to exceed, and repaid by
  3.7484277955988026871288866356 has 2615 instalments, the last of
  2.5219604864657834786208523965; 819945763876112785388094.1 at 0.02563 repaid by
  20490049947978092186750.438055 is `FM-E021` naming that amount, and one unit more is repaid
  in 2616 instalments; 150 at 0.02563 repaid by 3.748427795598802687128886636 has n* within one
  unit of 2538.7777103070489265102833354 and 2539 instalments. In arrears: 150,000 at
  0.0034469485218691528261124614 repaid by 517.04227828037353247786336849 is answered at once
  with 9990 instalments, the last of 517.04227828045020955612703709 (n_lo = n_hi = 9990; it was
  9991 before the decisions of 2026-12-28); 819945763876112785388094.1 at 0.02563 repaid by
  21015209928144770689496.851783 = i × P is `FM-E021`, and one unit more is repaid in 2577
  instalments, the last of 19994309893071607244510.75242. The loans of this criterion next to
  the boundary of `FM-E021` carry `FM-W022`: their slow corner, one unit of the last digit
  lower, does not repay the loan. Decisions of 2026-12-28 (`scripts/reference_loans.py`):
  1000 at −5% repaid by 10^-28 has 1334 instalments, a final instalment of 0 (1.99 × 10^-29
  rounded once), n_lo = 1316 (e_A = 1.5 × 10^-28, since the instalment fills a decimal) and
  `FM-W022` (the slow corner, below zero, does not repay it); 1016 at 5%
  in arrears repaid by 131.57 has 10 instalments, the last of 131.65361990372115234375 (a final
  adjustment of 0.08361990372115234375), by 131.58 10, the last of 131.5378409783656640625, and
  by 131.5766481649 10, the last of 131.57664816495034462237324219; 2.21 at 100% in arrears
  repaid by 3, 481.87 at 150% in advance by 289.2, 313.24 at 110% in advance by 165 and 0.9 at
  500% in advance by 1 have 2, 9, 7 and 1 instalments, the last of 2.84, 283.6357421875,
  164.05162704 and 0.9, each with `FM-W022`; the instalments of 12 periods at the exact rates
  of −2.84507 compounded four-monthly and −4.44778 compounded bimonthly, both with quarterly
  payments, rounded to 25 places, give back 12 (auditor D1). The unit test
  `first_repaid_bisects_from_the_candidate` bounds the evaluations of the search at 30. On the
  seeded loans of AC3 the code, the number of instalments, the final instalment and `FM-W022`
  are those of the exact reference.

### Review rounds of 2026-12-27 (pull request #570)
- **R36** (amends R8; maintainer rule of 2026-12-26: decisions on exact values) — THE ENGINE
  SHALL decide `FM-E021` of `loans.number_of_instalments` on the condition of the balance
  recurrence itself, on exact values: with b_1 the first amount owed (P × (1 + i) rounded once
  in arrears, P in advance), the amounts owed fall exactly when A × (1 + i) > i × b_1, that is
  A > i × P / (1 + i) in advance; an instalment that does not satisfy it, or is zero or below,
  never repays the loan. Neither P / (1 + i) rounded nor the interest rounded decides it. This
  corrects the wording of the first review round, which compared the instalment with the
  product of i and of P' as shown: that product is taken on a rounded P', so it refused loans
  that are repaid (1000 at 0.05 in advance repaid by 47.61904761904761904761904762) and let
  through loans that are not (150 at 0.02563 in advance repaid by
  3.7484277955988026871288866355, whose search never ended).
  1. THE ENGINE SHALL compute n*, at a rate other than zero, in one form and in every case,
     from the exact share of the instalment left after the interest on b_1:
     n* = −ln((A × (1 + i) − i × b_1) / (A × (1 + i))) / ln(1 + i). The share is a rational
     held exactly; only the two logarithms and their quotient are taken at the working width,
     rounded once (class 3), so n* is within one unit of its last digit at every distance from
     the boundary of `FM-E021`, and its step writes what is computed. This replaces the form
     with the quotient P' / A rounded first (R7, R33) and the second branch of the third
     round: that form was off by whole periods next to the boundary (150 at 0.02563 in advance
     repaid by 3.748427795598802687128886636: 2547.6 shown, 2538.7777103070489265102833354
     exact, 2539 instalments).
  2. The limit of n*. b_1 is held exactly (maintainer decision of 2026-12-28): P in advance,
     P × (1 + i) in arrears, which its step shows rounded once; every formula and the
     recurrence use the exact value, so n* is the number of periods of the formula of R7.
     This replaces the b_1 rounded once of the third round, which weighed in proportion to
     A / (A − i × P) next to the boundary. N is ⌈n*⌉ unless the recurrence, which decides,
     moves it: the step "Number of instalments" then says from which candidate.
  2a. The refusal `FM-E021` gives, in its message and its fix, the amount the instalment must
     exceed, i × b_1 / (1 + i) (i × P in arrears, i × P / (1 + i) in advance), computed exactly
     and rounded towards zero: the instalment equal to it is refused and one unit of its last
     digit more is accepted.
  2b. Each amount owed is b_k = (A × (1 + i) − left × (1 + i)^(k−1)) / i, with
     left = A × (1 + i) − i × b_1 held exactly ((1 + i) × (A − i × P) in arrears), the closed form
     about the fixed point of the recurrence: the fixed width keeps its bound at every k, so the
     search costs one power at 256 bits a probe, and the exact arithmetic is the fallback of a
     rounding or a sign that the bound cannot decide (ADR 0019 P2). A loan of 9991 instalments next
     to the boundary is answered in hundredths of a second.
  3. The number of instalments is decided by the balance recurrence in every case: "repaid by
     instalment k" holds from N on, so N is found by bisection from the candidate, in a number
     of evaluations that grows with the logarithm of the limit; a loan that needs more than
     the instalments allowed is `FM-E001`, decided by the recurrence at the limit.
  4. A balance of exactly zero before the last period of a schedule rounded with
     `every_amount` is not below zero.
  5. In the methods of this amendment a negative value written after an operator is written
     between parentheses (`num::operand`).
  6. (Version 4, kept as history. In version 5 the count is always N0 and the interval below
     decides only the notice `FM-W025` and the warning `FM-W022`: Amendment B R45.)
     (maintainer decisions of 2026-12-28, replacing the bound of their first wording) THE
     ENGINE SHALL decide the number of instalments on exact values, with no tolerance, from
     the interval of the fractional number of instalments that the inputs allow. The
     tolerances of 10^-20 on n* and of 10^-20 × P on the amount owed are removed (with a
     negative rate and a tiny instalment the second stopped the search early: 1000 at −5%
     repaid by 10^-28 gave 898 instalments and a final instalment of 9.9 × 10^-18). With
     e = 1 in arrears and 0 in advance, u = 1 + i and s_k(u) = 1 + u + … + u^(k−1), the
     balance after k instalments is r_k(A, u) = P u^(k−1+e) − A s_k(u), and b_k = r_k + A
     is the amount owed on the payment date of instalment k. Let the instalment lie in
     [A − e_A, A + e_A] and the gross periodic rate in [u_lo, u_hi] (item 7). Then:
     - n_lo is the first k ≥ 1 with r_k(A + e_A, u_lo) ≤ 0 (the fast corner);
     - n_hi is the last k ≥ 0 with r_k(A − e_A, u_hi) ≥ 0 (the slow corner), r_0 = P;
     - N0 is the first k with r_k(A, u) ≤ 0, the first instalment whose amount owed does not
       exceed the instalment.
     When n_lo = n_hi = n, the number of instalments is n and the final instalment is b_n(A, u),
     the exact amount owed at n with the instalment and rate used: the final adjustment,
     b_n − A, is above or below zero, and `explain` shows it. When n_hi < n_lo the number of
     instalments is N0, with no adjustment. When n_hi > n_lo, or the slow corner does not repay
     the loan (A − e_A ≤ 0 or A − e_A does not exceed the interest of the first period at
     u_hi, the condition of `FM-E021` there) or needs more than the instalments allowed, or no
     interval of the rate exists (item 7), the number of instalments is N0 with warning
     `FM-W022`, nothing is added, and the warning and the step "Number of instalments" state
     n_lo and n_hi or the reason. `explain` shows e_A, u_lo, u_hi, n_lo and n_hi with the
     balances on each side of each count, the decision and the final adjustment; e_A, u_lo
     and u_hi are written exactly in the formulas of their steps, their values rounded once
     (second audit of d17f72f, F-E1); a convention states the rule in words. The interval
     decides first: when n_lo = n_hi = n ≤ 10000 the result is n even if N0 is 10001 (150000
     at 0.01% repaid by 23.730341: 10000 instalments with the final adjustment, the last of
     23.732051547395352725505443541); more than the 10000 instalments allowed is `FM-E001`
     only when the interval does not decide and N0 exceeds 10000 (repaid by 23.73).
     Proof. For u > 0 write r_k(A, u) = u^(k−1+e) (P − A V_k(u)), with
     V_k(u) = Σ_{t=e}^{k−1+e} u^(−t), the present value of k instalments of one unit. The
     factor u^(k−1+e) is above zero, so r_k has the sign of D_k(A, u) = P − A V_k(u).
     (a) Each term u^(−t) with t ≥ 0 is decreasing or constant in u on (0, ∞), for 0 < u < 1
     (negative rates) as for u ≥ 1, so V_k is decreasing in u and D_k increasing: the sign
     of r_k can only rise with u. (b) V_k > 0, so D_k is decreasing in A. (c) V_(k+1) = V_k +
     u^(−(k+e)) > V_k, so D_k is decreasing in k: once r_k ≤ 0 it stays ≤ 0, and once r_k < 0
     it stays < 0. For k = 1, V_1 = u^(−e), that is 1/u in arrears and 1 in advance, and
     r_1 = P u^e − A, the same statements. Hence the counts are well defined, and for every
     A' in [A − e_A, A + e_A] and u' in [u_lo, u_hi] the first k with r_k(A', u') ≤ 0 is at
     least n_lo, and the last k with r_k(A', u') ≥ 0 is at most n_hi: the fractional number
     of instalments of (A', u'), the real x with P = A' V_x(u'), lies in [x_lo, x_hi], whose
     whole numbers are n_lo to n_hi. The round trip: if A* repays the loan exactly in n
     instalments at u* (r_n(A*, u*) = 0) and the instalment given is A* rounded in any way to
     its last nonzero decimal place (|A − A*| ≤ e_A, item 7) with u* in [u_lo, u_hi], then n_lo ≤ n
     ≤ n_hi: the result is n, or `FM-W022`. When n_lo = n_hi = n, (A, u) is in the box, so
     r_(n−1)(A, u) > 0 and b_n(A, u) = u r_(n−1)(A, u) > 0: the final instalment is above zero, and
     N0 is n or n + 1. Counting the whole number of instalments at the two corners instead would
     warn on every rounded instalment, since a rounded annuity sits on the boundary of a whole
     number: the test is on the interval of the fractional count.
  7. The box. (The rule of e_A below is that of version 4, kept as history; version 5 takes e_A
     from the declaration of the regime, Amendment B R45. The interval of the rate is
     unchanged.) e_A is one unit of the last nonzero decimal place of the instalment value, the
     units for a whole number (maintainer decision of 2026-12-28): "131.570" and
     "131.5700000000" are 131.57, with the unit 0.01, and 1010 has the unit 1, as in practice.
     An instalment is an amount of money, read as exactly what it states (maintainer decision
     of 2026-12-29): zeros before the decimal point are significant, so "20900" has e_A = 1.
     The round trip holds for an instalment rounded in any way (to nearest, down or up) to the
     units digit or to a decimal place, which is within e_A of the exact one. An instalment
     rounded more coarsely, to tens, hundreds or thousands, is treated as the exact amount it
     states: the result is the exact plan for that amount, whose last instalment is shorter or
     carries the final adjustment, as in a bank's plan built on a stated instalment (424002 at
     0.717% in arrears repaid by 20900: 23 instalments, the last of
     40.147121276861403264287323931, no `FM-W022`). e_A comes from the value itself, never from
     the text of the input. When the digits of the value fill a decimal (its last nonzero
     decimal place is the last one a decimal holds), the reading may have rounded the value
     written (warning `FM-W001`) by up to half a unit of that place, so half a unit is added:
     e_A = 1.5 units, computed as one unit plus 5 units of the next place. For a rate given
     (form b), u_lo = u_hi = u. For form (a), every rounding the conversion performs is
     bounded in its direction:
     - when the rate per payment period is one exact expression of the rate given rounded
       once, a whole ratio of the compoundings (m a multiple of m') or the rate given divided
       by m' (equal compoundings), the exact rate is within half a unit of the last place of
       i: [u − h, u + h] with h = ulp(i) / 2;
     - otherwise the periodic rate is the exact rate per payment period of the rate given,
       (1 + r / m)^(m/m') − 1 for a periodic compounding or e^(r / m') − 1 for continuous
       compounding, a power or an exponential of `wide.rs` rounded once (`rates::Direct`),
       never a rate derived from the growth over one year as rounded (defect D-R of the final
       audit of ade1d08: at −64.5 compounded continuously with monthly payments the growth
       e^−64.5 shows as 10^-28, and its root −0.9953584111663872211075899237 was wrong from the
       fifth decimal; the exact rate is −0.9953690812664667539073125737). Its guarantee, the
       proof of `rates::root_rate` applied to the power or the exponential of the exact base,
       is that i is one of the two decimals next to the exact rate, so the exact rate lies
       within the gap between two neighbouring decimals: one unit of the last place of i when
       |i| < 7, where every decimal has 28 places, and at most ten units of it otherwise, where
       the places of two neighbours differ by at most one. The interval is
       [max(u − d, min(L, u)), u + d], d that gap and L a proven lower bound above zero of the
       exact gross rate (audit of 23e3002, regression R-A: at −64.2 to −65 compounded
       continuously with annual payments, u = e^r rounds to 10^-28, one unit of its last place,
       so u − d = 0 and no interval was left, although one instalment repays the loan). L is the
       value held by `wide.rs` times (1 − 2^-199) for the power (1 + r / m)^(m/m') and times
       (1 − 2^-218) for the exponential e^(r / m'). Proof: `wide::pow` holds the power within
       2^-200 of itself in relative terms, so the exact power is at least held / (1 + 2^-200),
       above held (1 − 2^-199); `wide::exp` holds the exponential within 2^-220 of the
       exponential of the argument it holds, itself within |r / m'| × 2^-254 < 2^-247 of r / m'
       (|r| ≤ 67 for a growth a decimal holds), so within 2^-219 of the exact exponential, which
       is therefore at least held (1 − 2^-218). Both held values are above zero. min(L, u) keeps
       u, the rate used, in the interval; the exact rate is in it, since L and u − d are at most
       the exact rate and u + d at least. A correctly rounded rate (the first case) is never
       within half a unit of zero, so its lower end u − h is above zero.
     Each end is rounded outwards to 40 decimal places, so it stays a bound; an end of the gross
     rate at or below zero leaves no interval. This covers the rates from a small growth over
     one year (auditor D1 of the review of c7a10ca: −2.84507 compounded four-monthly with
     quarterly payments; second review of d17f72f, finding 1: 1000 at −6447% compounded
     continuously with monthly payments, repaid by 1000, is one instalment).
  8. Every corner is evaluated exactly, by the closed form of item 2b with `left` = A' u' −
     (u' − 1) P u'^e, on the fixed width with the exact fallback; the corner rates are held
     apart from 1 + i so that a rate near zero keeps its digits.

- **R37** (amends R1; defect D-R of the final audit of ade1d08, decision of the orchestrator
  under the maintainer rule of 2026-12-26 that every value is exact and rounded once) — IN
  rate form (a) THE ENGINE SHALL compute the periodic rate from the exact quantities of the
  rate given and round it once: (1 + r / m)^k − 1 for a whole ratio k = m / m' (SPEC-0015
  decision D32), the rate given divided by m' for the same compounding, otherwise
  (1 + r / m)^(m/m') − 1 or e^(r / m') − 1, never the nominal equivalent rate divided by m'
  and never a rate derived from the growth over one year as rounded. The growth over one year
  stays a step of the explain and the conversion still refuses a growth that is 0 as a
  decimal or beyond the range (SPEC-0015 R4, D19). `rates.convert` follows the same rule for
  the nominal equivalent rate, version 3 → 4.
- **AC32** (R37) — `crates/fairmark-core/tests/rate_conversion_exact.rs`, expected values from
  Python `decimal` at 90 digits: 1000 at −64.5 compounded continuously with monthly payments
  has the periodic rate −0.9953690812664667539073125737 (the engine gave
  −0.9953584111663872211075899237) and, repaid by 1000, one instalment of
  4.6309187335332460926874263; at −64.47 the periodic rate is
  −0.9953574894859446532259289815 and the instalment 4.6425105140553467740710185.

### Interfaces (changes)
`loans.instalment` 4 → 5, `loans.amortisation_schedule` 4 → 5, `loans.number_of_instalments`
3 → 4; `rates.convert` 3 → 4 (R37). No input or output field changes. No golden case
changes.

## Amendment B of 2026-12-29 — Contractual and analytical regimes; schedules in advance (issue #580)

Status: **Approved — 2026-12-29** by the maintainer (decisions B1 to B14 of 2026-12-29 and the
decisions that followed the coherence review of the same day, recorded at the end of this
amendment). Written against `main` at c22cad4 (pull request #570 merged: the interval rule of
`loans.number_of_instalments`, exact values everywhere), that is `loans.instalment` version 5,
`loans.amortisation_schedule` version 5 and `loans.number_of_instalments` version 4. The text
above stays Approved; this amendment adds requirements R38 to R54 and acceptance criteria AC33
to AC57, and amends R2, R12, R18, R23 (no default of `applies_to` under `contractual`), AC3,
AC8 and, for version 5 of `loans.number_of_instalments`, items 6 to 8 of R36 (the count is
always N0; e_A from the declaration; the interval decides only diagnostics) and AC31, where it
says so; the version 4 texts are kept as history. R6 is unchanged. Tier: numerical change.
Commit scope of the implementation: `loans` (existing).

### Problem
The loan methods compute in two ways that an analyst cannot tell apart from the result. Without
`rounding` every value carries about 28 significant digits, each with its own number of decimal
places; the row identities and the sum of the principal portions hold only within 10^-26 of the
principal (AC14), and the residual of the closing is an error bound, not a number. With
`rounding` the schedule either rounds only the constant amount (`constant_amount`) or every
amount (`every_amount`), and the result does not say which convention the numbers follow. In
the texts read and verified (`Sources (Amendment B)`: Directive 2014/17/EU, Directive
2008/48/EC Annex I, IFRS 9, OIC 15, OIC 19) no rule prescribes how the amounts of a schedule are
rounded; this is a statement about those texts only, not about the law at large. Two documents
give the two uses: the loan conventions of
the Working Group on Sterling Risk-Free Reference Rates recommend an unrounded daily
calculation with the total interest rounded to two decimals at the end of the period, and the
ICAEW Financial Modelling Code (August 2024) recommends keeping calculations unrounded and
rounding only final outputs. (The ISDA 2006 Definitions, by contrast, round percentages during
the calculation, Section 8.1(a), and currency amounts at the places of Sections 8.1(c) and
8.2.) Both uses are legitimate. They must be named, reported, and each must close exactly. In
addition,
`loans.amortisation_schedule` refuses `timing` `due`, which `loans.instalment` and
`loans.number_of_instalments` accept, and its refusal message and the schema description of
`timing` still say "version 1".

### Maintainer decisions recorded (issue #580, 2026-12-27 and 2026-12-28)
1. The three loan methods offer two named regimes, with no hidden default: **contractual** (every
   amount in the currency unit given by the analyst, as decimal places and a mode; the schedule
   closes at exactly zero through the final adjustment; the behaviour of `every_amount` today)
   and **analytical** (no rounding to a currency unit, but one common number of decimal places
   for the whole schedule, derived from the principal and computed with the same algorithm as
   the contractual regime, so that every row identity and the sum of the principal portions hold
   exactly).
2. The result states the regime, the scale, the order of computation and the residual of the
   closing (zero), and claims no conformity to a law or to a bank's practice (ADR 0018:
   alignment with practice, never compliance).
3. `loans.amortisation_schedule` accepts `timing` `due` in both regimes, like the other two
   methods. For positive rates the guarantees are exact: equal instalments except the final
   adjustment, closing at exactly zero, every row identity exact. A negative rate is computed as
   an exception, with an explicit warning and what changes written on the methodology page (the
   code is `FM-W024`, decision B12; the number before it is taken by issue #577).
4. The analytical regime is a numerical change: new method versions, test first, independent
   golden cases, review and numerical audit.

### Scope of the amendment
**In scope:** the three loan methods; both rate forms; both timings; the three amortisation types
in both timings, with the principal grace period and the balloon amount (decision B11); interest
in advance for the periods in which no instalment repays principal; the scale of the analytical
regime; the regime and the scale in the result; warning `FM-W024`.
**Out of scope:** a currency code that resolves the decimal places from the ISO 4217 minor unit
(new scope, roadmap proposal only); rounding modes other than `half_up` and `half_even`
(Amendment A, decision A5, unchanged); calendar-dated schedules; `tvm.future_value` and
`rates.convert`, which have no regime.

### User stories
- As an analyst, I want to say whether a schedule is the one the borrower pays (contractual) or
  the one I model with (analytical), and to see it written in the result, so that I never
  compare a bank statement with a spreadsheet model without knowing it.
- As an analyst, I want an analytical schedule whose rows add up exactly, so that a check of my
  model against Fairmark has a tolerance of zero.
- As an analyst, I want schedules with instalments in advance, as `loans.instalment` already
  computes them, with an interest-only period and a bullet repayment as in arrears, so that
  leasing-style loans and loans with interest paid in advance have their rows.
- As an AI agent, I want the regime, the scale and the order of computation as explicit inputs
  and reported conventions, so that I can state which figure rests on which convention.

### Requirements (EARS)

#### Regimes, common to the three methods
- **R38** (decision 1; decision B1) — THE ENGINE SHALL accept in
  `loans.instalment`, `loans.amortisation_schedule` and `loans.number_of_instalments` a required
  field `regime` with the values `contractual` and `analytical`. WHEN `regime` is missing, THE
  ENGINE SHALL return `FM-E001` at `/regime`, expected values `contractual` and `analytical`, and
  a fix that names both and what each means; no default is applied, listed or inferred from
  `rounding`. WHEN `regime` is `contractual`, `rounding` with `decimal_places` and `mode` SHALL be
  required (`FM-E001` at `/rounding` otherwise); WHEN `regime` is `analytical`, a `rounding`
  field SHALL be refused with `FM-E001` at `/rounding`, with `/regime` in `pointers`, since the
  analytical regime has no currency unit. The checks of R38 are reported together with every
  other input error (ADR 0014 G5).
- **R39** (decision 1; decisions B2, B3 and C1) — WHEN `regime` is `contractual`, THE ENGINE
  SHALL round with `rounding.decimal_places` d (0 to 6) and `rounding.mode`, u = 10^−d. In
  `loans.amortisation_schedule` the contractual regime has the two modes of
  `rounding.applies_to`, both kept with their names and algorithms, and the mode is required:
  WHEN `regime` is `contractual` and `rounding.applies_to` is missing, THE ENGINE SHALL return
  `FM-E001` at `/rounding/applies_to`, expected values `constant_amount` and `every_amount`,
  with a fix that states what each does; no default is applied (this replaces the default of
  R23 in version 6; R23 stays the rule of versions 4 and 5):
  - `every_amount`: every amount a whole multiple of u, by R24 to R27 (the constant amount
    rounded once from its exact value, the interest of each period rounded once from the exact
    product, the principal portion and the balance by exact difference) and R20 (the last
    principal portion repays the opening balance of the last row; the residual of every
    rounding is the final adjustment); R26, R21 and R32 apply unchanged; the schedule closes at
    exactly zero with every identity exact (R42);
  - `constant_amount`: the constant amount rounded once to d places (R19), the interest portions
    not rounded; the schedule does not close at exactly zero: the closing balance shown in the
    last row is 0 by construction (R20), but the sum of the principal portions and the row
    identities hold only within the tolerance of AC14 (10^−26 of the principal); this mode
    reproduces the textbook cases of AC15. The methodology page states this difference between
    the two modes in one sentence each.
  In `loans.instalment` and `loans.number_of_instalments` the contractual regime rounds the
  instalment, or the final instalment, once to d places (R31: no `applies_to` there). For an
  input of version 5 of `loans.instalment` or `loans.amortisation_schedule` that gives
  `rounding` (timing `ordinary` for the schedule), every field of its `value` SHALL be
  identical, bit for bit, under `regime` `contractual` with `applies_to` given explicitly
  (`constant_amount` where version 5 applied its default), the additive output fields of R43
  aside. No input field, value or Python argument is removed.
- **R40** (decision 1; decisions B4, B5 and B9: the scale) — WHEN `regime` is `analytical`, THE
  ENGINE SHALL derive one scale s, a number of decimal places, for the whole result, from the
  largest amount the result can hold, before any amount is computed:
  1. X = n × P × max(1 + max(i, 0), |w|), computed exactly, where P is the principal, i the
     periodic rate as the method uses it (R1, R37), w = i / (1 + i) the discount rate of the
     period (R47; |w| exceeds 1 only when i < −1/2) and n the number of instalments: the input
     `number_of_instalments` (the full term, grace periods included) in `loans.instalment` and
     `loans.amortisation_schedule`, and 10000, the most instalments allowed (R3), in
     `loans.number_of_instalments`, whose number of instalments is not known before the scale
     is needed for e_A (R45);
  2. q = the number of digits of the integer part of X, written without leading zeros, and
     q = 0 when X < 1;
  3. s0 = max(0, 28 − q);
  4. s = max(s0, places(P), places(B)), where places(x) is the number of decimal places of x
     after removing trailing zeros and B is the balloon amount (0 when not given); in
     `loans.number_of_instalments` also places(A) of the instalment given (B9).
  The unit of the scale is u = 10^−s. Every amount of the result, totals included, is held at
  this one scale (R42 proof (c)); there is no separate rule for totals. Examples (AC37): 1000 at
  0.1 over 3 periods gives X = 3300, q = 4, s = 24; 150000 at 0.005 over 360 periods gives
  X = 54270000, q = 8, s = 20; 1000 at −0.6 over 3 periods gives |w| = 1.5, X = 4500, s = 24;
  0.5 at 0 over 1 period gives q = 0, s = 28; 10^27 at 0.1 over 1 period gives q = 28, s = 0.
  Limits, stated on the methodology page: when X reaches 10^27 (q ≥ 28) the scale is 0, so the
  analytical regime rounds every amount to whole units, more coarsely than a currency unit of
  cents, and its name then describes the method of computation, not the precision; when the
  principal, the balloon amount (or the instalment) has more decimal places than s0, item 4
  raises s above s0, the bound of R42 proof (c) is not guaranteed, and an amount beyond the
  decimal range is `FM-E008` (the message names that field and its places), where version 5
  returned the schedule.
- **R41** (decision 1; decisions B6 and B7: the same algorithm) — WHEN `regime` is `analytical`,
  THE ENGINE SHALL compute the result with the algorithm of `every_amount` (R39) with d replaced
  by s and the mode by `half_even`: the constant amount rounded once to s places from its exact
  value (the exact rational of R19), each interest portion rounded once to s places from its
  exact product (R27, R47), every other amount by exact sums and differences in units of u, the
  last period by R20. There is no second implementation: `every_amount` and the analytical
  regime differ only by the places and the mode passed to one code path. R21 applies. Of R32,
  only a principal portion below zero before the last period is refused (`FM-E023` at
  `/number_of_instalments`, with `/regime` in `pointers`; the fix names fewer instalments, since
  the scale is derived); a principal portion of exactly zero, which occurs only when its exact
  value is below about u (1000 at 1% over 10,000 periods: about 6 × 10^−43), is returned, and a
  convention names the first such period and the number of such periods.
- **R42** (decision 1: the guarantees) — UNDER `analytical`, and under `contractual` with
  `every_amount`, for every result returned, THE ENGINE SHALL guarantee, exactly and with a
  tolerance of zero: every amount, totals included, is a whole multiple of u (u = 10^−s or
  10^−d); instalment = interest portion + principal portion in every row; closing balance =
  opening balance − principal portion in every row; the sum of the principal portions equals the
  principal; the closing balance of the last row is 0; in a `french` schedule every instalment
  after the grace period and before the last row equals the regular instalment, and the last
  row differs from its regular amount by `final_adjustment` (R20; R47 item 4 in advance). Under
  `constant_amount` the guarantees of AC14 hold, unchanged. IF an amount, a row or a total
  cannot be held exactly by a decimal at its scale, THEN THE ENGINE SHALL return `FM-E008`,
  reason `range`, as R26 (F6) does today, never a rounded amount. Proof:
  - (a) Multiples of u. P and B are multiples of u: in the contractual regime by R26, in the
    analytical regime because s ≥ places(P) and s ≥ places(B) (R40 item 4). The constant amount
    and each interest portion are rounded to s (or d) places, so they are multiples of u. Every
    other amount is a sum or a difference of multiples of u: the principal portion A_r − I_k
    (`french`), the instalment C_r + I_k (`fixed_amortisation_schedule`), the closing balance
    D_k = D_(k−1) − C_k, the last principal portion (the opening balance of the last row, R20,
    R47), the last instalment and the final adjustment. By induction on k every amount is a
    multiple of u, and so is every total, a sum of multiples of u.
  - (b) Exact identities. Write every amount as an integer number of units of u. The engine adds
    and subtracts those integers exactly (`Amounts::Exact`, R26 F6, and `wide::RunningSum` for
    the balance, R35); a decimal of scale s represents the integer x / u exactly when
    |x| / u ≤ 2^96 − 1 = 79228162514264337593543950335. So each row identity is an equality of
    integers and holds exactly. The principal portions telescope: with J rows and D_J = 0,
    C_1 + … + C_J = D_0 − D_J = P exactly, and the last closing balance is 0 because the last
    principal portion is the opening balance of its row (R20, R47).
  - (c) Everything fits at s = s0 (decision B4). Let M = 2^96 − 1 > 7.9 × 10^28 and X < 10^q
    (R40). For a returned schedule every balance satisfies 0 ≤ D ≤ P: principal portions are 0
    in the interest-only rows and at least 0 elsewhere (R32, R41), and no balance is below zero
    (R21). The result has n periods and J ≤ n + 1 rows (R47: one maturity row at most). Each
    period carries one interest amount, on a balance D ≤ P: i × D in arrears or w × D in advance,
    w = i / (1 + i) (R47), each rounded once, so within u/2 of its exact value; a row carries the
    interest of at most one period. Write c = max(1 + max(i, 0), |w|), so X = n × P × c.
    Case i ≥ 0. Then 0 ≤ w ≤ i, c = 1 + i, every interest amount is at most i × P + u/2, and
    every amount of a row is at least 0. The total interest is at most n × i × P + n × u/2, so
    the total of the instalments, P plus the total interest (an exact identity by (b)), is at most
    P + n × i × P + n × u ≤ X + n × u, since P ≤ n × P for n ≥ 1. Every single instalment,
    interest portion and total is at most that total, and so is the magnitude of
    `final_adjustment`, a difference of two instalments; every principal portion and balance is
    at most P ≤ X. So every amount x satisfies |x| ≤ X + n × u, and
    |x| / u ≤ X × 10^s0 + n < 10^28 + 10^4 < M.
    Case −1 < i < 0 (decision (b)). Then c = max(1, |w|) ≥ 1 and |i| ≤ |w|, since 1 + i < 1. Every
    interest amount, in arrears (|i| × D) or in advance (|w| × D), has magnitude at most
    c × P + u/2, the total interest at most n × c × P + n × u/2 = X + n × u/2, and every amount,
    a principal portion (at most P) plus the interest of one period, or a total (P plus the total
    interest), has magnitude at most P + X + n × u ≤ 2 X + n × u, since P ≤ n × P × c = X. So
    |x| / u ≤ 2 × X × 10^s0 + n < 2 × 10^28 + 10^4 < M. This covers the rates below −50% a
    period with interest in advance, where |w| > 1: such schedules are never `FM-E008` at s = s0.
    `FM-E008` remains only for a value beyond the decimal range that the bound does not cover:
    when s is raised above s0 by item 4 of R40, or when s0 = 0 because q ≥ 28 and X itself
    exceeds what a decimal of scale 0 holds.
    In every case covered, the rows and the totals are held exactly at one scale, so no separate
    rule for totals is needed (decision B5).
  - (d) Determinism. s is a function of P, B, i and n (and of A in the number of instalments,
    where n = 10000) only, computed before any amount, so the same input gives the same scale on
    every platform. `loans.instalment` and a `french` schedule without grace period with the same
    n share one scale (AC34). The scale of `loans.number_of_instalments` (n = 10000) is at most
    that of `loans.instalment` for any n ≤ 10000 with the same P and i, so the e_A of R45 covers
    the instalment that `loans.instalment` returns (round trip, AC43).
- **R43** (decision 2) — THE ENGINE SHALL report, in both regimes and in each of the three
  methods: in `explain.conventions`, the regime in words ("contractual: every amount rounded to
  d decimal places, <mode>, as chosen by the analyst" or "analytical: every amount at one common
  scale of s decimal places derived from the principal, half_even, not a currency unit"); the
  scale and how it was derived (X, q, s0 and the places of P, B and A that raised it); the
  order of computation ("interest of each period on its opening balance first, rounded once;
  principal portion by difference; closing balance by difference; the last principal portion
  repays the opening balance"); in advance, the interest in advance of R47 in words, with
  w = i / (1 + i) (decision B11); and, in `loans.amortisation_schedule`, the residual of the
  closing, the sum of the principal portions less the principal, which is 0 (the two other
  methods return no rows; their conventions state the regime, the scale and the order of
  computation of the schedule they belong to). Under `constant_amount` the scale convention says
  that only the constant amount is at d places and the interest portions are not rounded. In
  `explain.steps`, the derivation of the scale with the numbers substituted (one step).
  In the output of the three methods (decision B13, additive fields): `regime`, the regime
  used; `scale`, the number of decimal places of every amount of the result (s, or d), null
  under `constant_amount`, where no common scale exists, the convention giving the reason. The
  residual of the closing is reported in the conventions only.
  No text of the result, of the schema or of the methodology pages SHALL state that a regime
  conforms to, complies with or is required by a law, a standard or the practice of a bank;
  a reference to a document (a code of good practice, the conventions of a working group, a set
  of definitions) is written "aligned with" and names that document, and a statement of
  practice that rests on one document names it instead of saying "practice" (ADR 0018; the
  source verification of 2026-12-29).
- **R44** (R6 unchanged; decision (a)) — `loans.instalment` SHALL return, under `contractual`,
  the instalment rounded once to d places (R19, unchanged), and under `analytical` the
  instalment rounded once to s places in `half_even`. The instalment is that of R6 and R19 in
  both timings, with or without a balloon amount: the balloon amount is a payment at t = n in
  addition to the n instalments, in arrears and in advance. `total_paid` = n × A + B and
  `total_interest` = `total_paid` − P (R33, unchanged). Under `analytical` the instalment of
  `loans.instalment` equals the regular instalment of the `french` schedule of the same loan
  with no grace period and the same timing (AC34). No golden case of `loans.instalment` changes
  its expected value for the balloon amount.
- **R45** (decisions B8, C2 and D1; amends R36 items 6 to 8 and AC3 for version 5) — The
  question `loans.number_of_instalments` version 5 answers is: with this instalment, how many
  instalments repay the loan? THE ENGINE SHALL return, in both regimes, the mathematical count,
  which no interpretation changes:
  - `number_of_instalments` = N0, the first k ≥ 1 whose exact amount owed b_k(A, u) does not
    exceed the instalment A (r_k(A, u) ≤ 0 in the notation of R36 item 6), the smallest whole
    number not below the exact number of periods n*, as a spreadsheet NPER rounded up or a
    payoff simulator gives it; FM-E001 when N0 exceeds 10000 (R3), `FM-E021` when the loan is
    never repaid (R36);
  - `final_instalment` = b_N0(A, u), the exact amount owed at N0, at most A and above zero,
    rounded once to a decimal (not to the grid of the regime: a final instalment is the exact
    residual, R54);
  - `exact_number_of_periods` = n* (R36 item 1), unchanged.
  There is no final adjustment in version 5: the absorption of the residual of R36 item 6
  (n_lo = n_hi = n, final instalment b_n above A) is the rule of version 4, kept as history. The
  interval of R36 items 6 to 8, at the two corners (A + e_A, u_lo) and (A − e_A, u_hi), with
  the rigorous u_lo, u_hi of R36 item 7, now decides only diagnostics, never the count:
  1. a notice `FM-W025` WHEN n_lo = n_hi = N0 − 1: the last instalment N0 is only the residual
     of the declared rounding of the instalment. Its message states the contractual reading,
     "with the final adjustment the contract has N0 − 1 instalments, the last of X", with X the
     exact amount owed b_(N0−1)(A, u) rounded once to a decimal, and points to
     `loans.amortisation_schedule` for the plan of the contract; the conventions repeat it;
  2. the warning `FM-W022` WHEN the interval does not determine the count: it holds more than
     one whole number (n_hi > n_lo), or its slow corner does not repay the loan (A − e_A ≤ 0, or
     not above the interest of the first period at u_hi, or more than 10000 instalments); it
     stands on the same mathematical result, and its guidance depends on the regime (decision 1
     of 2026-12-30);
  3. nothing WHEN n_lo = n_hi = N0, or n_hi < n_lo.
  Proof that these cases are exhaustive. By R36 item 6, r_k is decreasing in A and in k and
  increasing in u, so r_k(A + e_A, u_lo) ≤ r_k(A, u) ≤ r_k(A − e_A, u_hi) for every k. So
  r_(N0)(A, u) ≤ 0 gives r_(N0)(A + e_A, u_lo) ≤ 0, hence n_lo ≤ N0; and, n_hi being the last k
  with r_k(A − e_A, u_hi) ≥ 0, r_(n_hi + 1)(A − e_A, u_hi) < 0 gives r_(n_hi + 1)(A, u) < 0,
  hence N0 ≤ n_hi + 1. With n_lo = n_hi = n, N0 is n or n + 1: no diagnostic, or the notice
  naming n.
  The uncertainty e_A of the instalment comes from the analyst's declaration, never from the
  digits of the instalment (constitution IX). The rule of R36 item 7 that infers e_A from the
  value (one unit of its last nonzero decimal place, the units for a whole number, half a unit
  more when the digits fill a decimal) is not used by version 5; it stays the rule of version 4.
  1. Under `contractual`, the declaration is `rounding`: the instalment is an amount at d
     decimal places obtained by the mode given. Both modes the engine offers, `half_up` and
     `half_even`, round to the nearest multiple of u = 10^−d, so an instalment so rounded is
     within u / 2 of its exact value and e_A = 10^−d / 2. A mode that rounds in one direction
     (truncation, rounding up) would put the exact value within one full unit, e_A = 10^−d; the
     engine offers none (Amendment A, decision A5), so this case does not arise in version 5.
     The instalment given SHALL have at most d decimal places (`FM-E001` at `/instalment` with
     `/rounding/decimal_places` in `pointers` otherwise, as R26).
  2. Under `analytical`, the declaration is the regime itself: the instalment is an amount of the
     analytical regime, at most s decimal places, rounded `half_even` to s places, as
     `loans.instalment` returns it, with s the scale of R40 for this method (n = 10000, and the
     places of the instalment, decision B9). So e_A = 10^−s / 2.
  The regime enters only through e_A and through `scale` (R43), the places of the declaration;
  the count, the final instalment and n* are the same in both regimes for the same instalment.
  Under `contractual` the final instalment, an exact residual, is not an amount at d places, and
  neither is X in the notice, which is exact as decided; the amounts of the contract at d places
  are those of `loans.amortisation_schedule`, to which the notice points, and the methodology
  page says so.
  `FM-W022` (its meaning rewritten in `diagnostics.rs`, and its entry in
  `docs/en/reference/errors.md` and the Italian edition): its meaning and message SHALL state
  that the count given is the mathematical one and that the interval [n_lo, n_hi], for every
  instalment within e_A of the one given (e_A from the declaration: half a unit of the declared
  decimal places, or of the analytical scale) and the rates the rate given allows, holds more
  than one whole number, or the reason it does not decide; its fix SHALL suggest the
  declaration, never a change of the amount: "declare how the instalment was rounded: `regime`
  `contractual` with its `rounding.decimal_places` and `rounding.mode`".
  `FM-W025` (new, R51): the notice of item 1, a warning code because the envelope has no other
  kind of diagnostic (`codes.rs`: `CodeKind` is `error` or `warning`; `diagnostics.warnings` is
  the only list of a result); the next free number after `FM-W024`, checked on `main`, on the
  branch of issue #577 (which takes the number before `FM-W024`) and on the branch of issue
  #600 (none).
  Round trip, with its exact conditions (decisions C5 and D1; restates the round trip of AC3 for
  version 5; in this paragraph u is the gross rate 1 + i of R36, and the unit of the places is
  written out): let `loans.instalment` return A, the exact instalment A* rounded to nearest to
  its places, d or s (R19), for a principal P, a rate form, a timing and n instalments, without
  a balloon amount (`loans.number_of_instalments` accepts none, R8), in a regime and, under
  `contractual`, with d
  places and a mode. Given A with the same principal, rate inputs, timing and regime (and the
  same d and mode), `loans.number_of_instalments` returns:
  - n, with no diagnostic, when A ≥ A* (the rounding happens to repay the loan within n
    instalments; the final instalment b_n ≤ A); or
  - n + 1, when A < A*, with a final instalment b_(n+1) that is the tiny residual of the
    rounding, exactly (A* − A) × s_n(u) × u in arrears (s_n of R36 item 6), so for i ≥ 0 at most
    half a unit of the places times n × (1 + i)^n, and the notice `FM-W025` naming n and the
    contractual last instalment b_n; or
  - either of these with `FM-W022`, when the interval holds more than one whole number.
  Proof: |A − A*| is at most half a unit of the places, which is e_A, by item 1 below (10^−d / 2)
  or item 2 (10^−s / 2, the scale of
  `loans.instalment`, at least that of this method, R42 (d)); the rate of the instalment lies in
  [u_lo, u_hi]; R36 item 6 then gives n_lo ≤ n ≤ n_hi, so when n_lo = n_hi the interval is {n}
  and N0 ∈ {n, n + 1} by the proof above; r_n(A, u) ≤ 0 exactly when A ≥ A*, since r_n is
  decreasing in A and r_n(A*, u) = 0. The shares of the seeded loans that carry `FM-W025` and
  `FM-W022`, and the counts different from n, are measured (AC55) and published on the
  methodology page.
- **R54** (decisions C9 and D1: a final instalment of 0) — Under the definition of N0 (R45) the
  exact final instalment cannot be 0: N0 is the first k with r_k(A, u) ≤ 0, so
  r_(N0−1)(A, u) > 0 (with r_0 = P > 0), and b_N0(A, u) = u × r_(N0−1)(A, u) > 0 in arrears,
  r_(N0−1)(A, u) > 0 in advance (R36 item 6). The count is never changed to avoid a small last
  instalment: the number never changes by interpretation, so the rule of the first text of this
  requirement (count N − 1, residual absorbed) is withdrawn. The value returned is the exact
  amount rounded once to a decimal, not to the grid of the regime (R45), so it is 0 only when
  the exact amount is below half a unit of the 28th decimal place, the limit of the decimal: as
  for every value below the decimal precision (SPEC-0015, "Value below the decimal precision"),
  THE ENGINE SHALL then return 0 with an explain step that writes the exact amount as its
  formula and states that it is above zero and below the precision of a decimal, and a
  convention naming it; the count stays N0 (1000 at −5% repaid by 10^−28: N0 = 1334, exact
  final instalment about 1.99 × 10^−29, AC54). `FM-E021` keeps its meaning (an instalment that
  never repays the loan). In
  `loans.amortisation_schedule` the number of rows is the input, so no row is dropped: a last
  instalment that rounds to 0 or below is `FM-E023`, as R21 refuses a negative one (rounding too
  coarse for the loan); rows that the input itself defines with a payment of 0 (the grace
  periods at a periodic rate of zero, whose interest is 0) are kept and named by a convention.

#### Schedules in advance
- **R46** (decision 3; amends R2, R12, R18, AC8 and decision 4 of 2026-11-08) — THE ENGINE SHALL
  accept `timing` `due` in `loans.amortisation_schedule`, in both regimes. Instalment k is paid
  at the beginning of period k, at time k − 1, as in `loans.instalment` (R6) and
  `loans.number_of_instalments` (R36: b_1 = P in advance). The three amortisation types, the
  principal grace period and the balloon amount are accepted in advance (decision B11). In an
  amortising row the interest portion is the interest accrued since the payment before it, in
  arrears (decision B10; a Fairmark convention, R47 gives the other reading): the first
  amortising instalment, at time g (time 0 without a grace period), carries no interest and is
  principal only, and row k ≥ g + 2 carries round(i × D_(k−1)), the interest of period k − 1 on
  the balance after the payment at time k − 2. The principal portion and the balance follow R24
  and R25. The regular instalment of `french` is the level instalment in advance of R6 and R19
  over m = n − g instalments, with the balloon amount B paid at t = n (decision (a)):
  A = (P − B v^m) / ä_m at time g, v = 1 / (1 + i), ä_m = 1 + v + … + v^(m−1). The constant
  principal portion of `fixed_amortisation_schedule` is (P − B v) / (n − g) in advance, so that
  the balance after the last instalment, at time n − 1, is B v, the value one period earlier of
  the balloon amount paid at t = n; in arrears it is (P − B) / (n − g), unchanged (the balloon
  is then paid with the last instalment). In both timings this is (P − B v^(t_B − t_n)) / (n − g),
  t_n the time of the last instalment and t_B = n that of the balloon amount. Without a
  principal left after the last instalment, the balance is 0 at time n − 1 and no interest
  accrues after it.
  The refusal of `due`, its message ("supports payments in arrears only") and the description of
  `timing` that says "Version 1 accepts only `ordinary`" SHALL NOT be part of the new version;
  the new description states both values and the time of instalment k for each.
- **R47** (decisions B11 and C6: interest in advance, a Fairmark convention) — WHEN `timing` is
  `due`, THE ENGINE SHALL pay the interest of an interest-only period (a principal grace period,
  a period of `bullet`) at the start of that period, as interest in advance w × D, where D is the
  balance outstanding during the period and w = i / (1 + i) is the discount rate of the period
  (written d in actuarial notation; w here, because d is the number of decimal places, R24),
  evaluated exactly as a rational of the periodic rate of R27 (r / (m + r) in form (a) when the
  compounding equals the payment frequency) and rounded once to the places of the regime:
  1. a principal grace period, rows 1 to g at times 0 to g − 1: interest portion round(w × P),
     principal portion 0, instalment equal to the interest; the first amortising row, at time
     g, carries no interest, since the interest of period g was paid in advance;
  2. `bullet`, rows 1 to n at times 0 to n − 1: interest portion round(w × P), principal
     portion 0;
  3. the principal outstanding after the last instalment at time n − 1 is repaid at maturity,
     t = n, in a maturity row: `period` n + 1, `time` n, closing balance 0; the schedule then
     has n + 1 rows. For `bullet` the row repays P: principal portion P, interest portion 0 (the
     interest of period n was paid in advance), instalment P, `balloon_amount` 0. With a balloon
     amount B > 0 (decision (a), R6 kept) the row is the payment B at t = n: its principal
     portion is the balance D_n after the last instalment, B v in the exact plan, its interest
     portion round(i × D_n), the interest of period n in arrears, i × B v in the exact plan, and
     its instalment their sum, B in the exact plan; `balloon_amount` B. This is the period of a
     balloon in leasing, where the residual payment falls one period after the last instalment
     in advance (Pratelli, lecture 12; Sources); the methodology page states that the principal
     portion of this row is B v and its interest i × B v, not B and 0;
  4. `final_adjustment` is the instalment of the last row less its regular amount: the regular
     instalment (`french`), the constant principal portion plus the interest of the row
     (`fixed_amortisation_schedule`), B for the maturity row of a balloon amount, P for the
     maturity row of `bullet` (so 0 there); every amortising row before the last row carries
     its regular amount.
  In arrears nothing changes: a grace period pays i × P at the end of each period (R16).
  Readings and choice (decision C6). Two readings of a schedule in advance are found in
  verified textbooks: the "ammortamento tedesco", with constant instalments in advance and
  interest in advance in every row, the row at time 0 carrying the interest C × d with
  d = i (1 + i)^−1 (Palestini, sections 4.3 and 4.5.1, pp. 68 to 69); and interest-only
  payments of i × C on the whole debt in a preammortamento (Palestini, section 4.5.1, p. 74,
  where the indexing suggests payment in arrears, not stated). Fairmark implements neither in
  full; its reading is a Fairmark convention, stated as such in the conventions and on the page,
  with the other readings named: the amortising rows pay interest in arrears, so that the
  schedule, `loans.instalment` (R6) and `loans.number_of_instalments` (R36: b_1 = P) share one
  level instalment and one round trip; the interest-only rows pay it in advance, so that no
  interest-only row at time 0 is a payment of 0 (a row of zero payment is not a row, decision
  C9), and the present value is the same either way (R48). No source read calls this mixture
  practice.
  The conventions state the interest in advance in words, with w and the readings (R43).
- **R48** (decision B11: financial equivalence) — THE ENGINE SHALL build every schedule, in both
  timings, every type, with or without grace period and balloon amount, so that its exact plan,
  the same rows computed without any rounding, satisfies the financial equivalence
  Σ_t v^t × X_t = P, where X_t is the payment at time t and v = 1 / (1 + i), the contract rate
  being the periodic rate i; and so that the plan returned satisfies, exactly,
  Σ_t v^t × X_t = P + Σ_j v^(t_j) × ε_j, where ε_j is the rounding of the j-th interest amount
  (its value as returned less the exact product on the balance as returned) and t_j the time of
  the payment that carries it: the present value of the payments returned differs from the
  principal by the discounted net rounding of interest, and by nothing else.
  Lemma. Let payments be made at whole times 0 ≤ t ≤ T, D_t the balance after the payment at t,
  D_(−1) = P, and a time with no payment a payment of 0. Suppose the principal portion of the
  payment at t is D_(t−1) − D_t, the interest of each period (t, t + 1) is i × D_t paid at t + 1
  or w × D_t paid at t, every payment is its principal portion plus the interest it carries, and
  D_T = 0. Then Σ_t v^t X_t = P. Proof: w × D_t paid at t has the present value
  v^t × w × D_t = v^(t+1) × i × D_t, the value of i × D_t paid at t + 1, so both ways of paying
  the interest give Σ_t v^t X_t = Σ_(t=0)^T v^t (D_(t−1) − D_t) + Σ_(t=0)^(T−1) v^(t+1) i D_t.
  The first sum is P + Σ_(t=0)^(T−1) v^(t+1) D_t − Σ_(t=0)^T v^t D_t, and
  − v^t D_t + v^(t+1) D_t + v^(t+1) i D_t = − v^t D_t + v^(t+1) (1 + i) D_t = 0 for t < T, so
  the total is P − v^T D_T = P. With rounded interest the same steps carry the term v^(t_j) ε_j
  of every interest amount, which gives the second statement.
  The types. Every schedule of this spec satisfies the hypotheses: the principal portion is the
  difference of the balances by construction (R24, R35); the interest of every period is charged
  once, i × D in arrears (every row in arrears; the amortising rows in advance, R46) or w × D in
  advance (R47); the last balance is 0 (R20, R47 item 3). Hence the exact plan of each of the
  following is equivalent to the principal: `french`, `fixed_amortisation_schedule` and `bullet`,
  in arrears and in advance, with grace periods and with a balloon amount. The level amounts
  make the exact final adjustment 0: in arrears by R6 and R19; `french` in advance, whose
  payments at time g and after are A at g to n − 1 and B at n, with present value at time g
  A ä_m + B v^m, equal to the balance P at time g when A is the instalment of R6 with
  m = n − g (R46), while the grace payments w × P at times 0 to g − 1 have the present value
  w P (1 − v^g) / (1 − v) = P (1 − v^g) (since 1 − v = w), and P (1 − v^g) + v^g P = P;
  `fixed_amortisation_schedule`, whose n − g principal portions (P − B v^(t_B − t_n)) / (n − g)
  leave B v^(t_B − t_n), which the payment B at t = n repays with its interest; `bullet`, which
  repays P at t = n after its interest in advance. Hand checks: AC45, AC46 and AC47 (present
  value 1000).
- **R49** (decision 3: positive rates) — WHEN `timing` is `due` and i ≥ 0, THE ENGINE SHALL meet
  R42 in both regimes (and AC14 under `constant_amount`): equal instalments after the grace
  period except the last row, which differs from its regular amount by `final_adjustment`; the
  last closing
  balance exactly 0; every row identity exact. R21 and R32 apply as in arrears (R41 under
  `analytical`).

#### Negative rates
- **R50** (decisions 3 and B12) — WHEN the periodic rate as the method uses it is below zero, in
  `loans.instalment`, `loans.amortisation_schedule` or `loans.number_of_instalments`, in either
  timing and either regime, THE ENGINE SHALL compute the result as given and add one warning
  `FM-W024` at the rate field (`/periodic_rate`, or `/rate` in form (a), whose message names
  `compounding` and `payment_frequency`: a warning has one pointer; decision 2 of 2026-12-30).
  Its message states the periodic rate and only
  what changes: the interest is below zero, so the total interest is below zero and, in a
  schedule, a principal portion exceeds its instalment wherever the interest is below zero; in
  a present value at that rate the discount factors are above 1, so later amounts weigh more
  than earlier ones, and the present value of the payments returned differs from the principal
  by the discounted net rounding of interest (R48), amplified by those factors, so the bound of
  AC14 on the present value does not apply; in a schedule in advance with interest in advance
  below −50% a period, the interest in advance w × D exceeds the balance in magnitude. It SHALL
  NOT state that the closing at zero, the row identities or the sum of the principal portions
  fail: they hold at every rate (R42 proof (a) and (b) do not use the sign of i), and the
  numerical audit verifies it. The methodology page of each method lists the guarantees one by
  one, each marked as holding at a negative rate or not. The limit of the rate is unchanged and
  uses one code: a periodic rate of −100% or below is `FM-E003` in the three methods (R3), the
  code that the error reference defines for a rate per period at or below −100% (decision C9;
  `series.project`, which used `FM-E001` for the same bound, is corrected by issue #600).
- **R51** — THE ENGINE SHALL declare `FM-W024` in `crates/fairmark-core/src/diagnostics.rs`
  (meaning: "The periodic rate of a loan method is below zero: the interest is negative, so the
  total interest is below zero and a principal portion can exceed its instalment, and a present
  value at that rate weighs later amounts more than earlier ones; the result is computed as
  given"), with its entry in the catalogue of `codes.rs` (`added_in` the release that ships it,
  declared for the three loan methods), in `docs/en/reference/errors.md` and in its Italian
  edition. THE ENGINE SHALL declare `FM-W025` the same way, for `loans.number_of_instalments`
  only (meaning: "The last instalment of `loans.number_of_instalments` is only the residual of
  the declared rounding of the instalment: with the final adjustment the contract has one
  instalment less, whose last instalment the message gives; the count returned is the
  mathematical one; see `loans.amortisation_schedule` for the plan of the contract"), pointer
  `/instalment`. No error code is added.

#### Versions and explain
- **R52** (decision 4) — THE ENGINE SHALL publish this amendment as `loans.instalment` version 6,
  `loans.amortisation_schedule` version 6 and `loans.number_of_instalments` version 5, with new
  snapshots `v6.json`, `v6.output.json` (and `v5.*` for the number of instalments) and new
  entries in each `history.json`; the snapshots of earlier versions are unchanged. The output
  schema of v6 describes `period` as the number of the payment, from 1 to n, or n + 1 with the
  maturity row of R47, and `time` as its time in periods. The trailer of each commit that changes
  numbers is `Numerical-change: loans.instalment v5 -> v6` (and the matching ones of the other
  two methods).
- **R53** — THE ENGINE SHALL keep the bounded number of explain steps of R22 and R29, with one
  step more for the scale (R43); in advance, the first amortising period shows its interest 0
  with the formula "interest of the previous period paid in advance" (grace) or "no interest
  before the first instalment"; the first interest-only row shows w = i / (1 + i) and w × P
  substituted; the maturity row is one step.

### Worked derivations
Hand-derived, to be re-derived by the exact reference of task T39 before the golden cases are
written. Every rounding below is decided by the digit after the last place kept, so none
depends on the mode unless stated. Every loan below has P = 1000, `periodic_rate` 0.1 and n = 3
unless stated, so X = 3 × 1000 × 1.1 = 3300, q = 4 and s = 24 under `analytical`; v = 1 / 1.1
and w = 0.1 / 1.1 = 1 / 11 = 0.090909….

**Analytical, `french`, in arrears, 3 periods (AC33).**
Scale (R40): X = 3300, q = 4, s0 = 24, places(P) = 0, so s = 24.
Level instalment: A = 1000 × 0.1 × 1.1^3 / (1.1^3 − 1) = 133.1 / 0.331 = 133100 / 331
= 402.1148036253776435045317220543…; the 25th decimal is 0, so
A_r = 402.114803625377643504531722.
- Period 1: I_1 = 0.1 × 1000 = 100 (exact). C_1 = A_r − 100 = 302.114803625377643504531722.
  D_1 = 1000 − C_1 = 697.885196374622356495468278.
- Period 2: 0.1 × D_1 = 69.7885196374622356495468278; the 25th decimal is 8, so
  I_2 = 69.788519637462235649546828. C_2 = A_r − I_2 = 332.326283987915407854984894.
  D_2 = D_1 − C_2 = 365.558912386706948640483384.
- Period 3 (last): 0.1 × D_2 = 36.5558912386706948640483384; the 25th decimal is 4, so
  I_3 = 36.555891238670694864048338. C_3 = D_2 = 365.558912386706948640483384. Last instalment
  I_3 + C_3 = 402.114803625377643504531722 = A_r; `final_adjustment` 0.
- Totals: instalments 3 × A_r = 1206.344410876132930513595166; interest 100 + I_2 + I_3 =
  206.344410876132930513595166; principal C_1 + C_2 + C_3 = 1000 exactly. Check:
  206.344410876132930513595166 + 1000 = 1206.344410876132930513595166.
- Version 5 of the same input (no rounding) gives A = 402.1148036253776435045317221, 28
  significant digits: the analytical regime differs from it at the 25th decimal.

**Contractual (`every_amount`), `french`, in advance, 3 periods (AC35).** d = 2 places,
`half_up`, interest in arrears in the amortising rows (decision B10). Level instalment in
advance:
A = (133100 / 331) / 1.1 = 121000 / 331 = 365.5589123867…, so A_r = 365.56.
- Row 1, time 0: I_1 = 0; C_1 = 365.56; D_1 = 634.44.
- Row 2, time 1: 0.1 × 634.44 = 63.444, I_2 = 63.44; C_2 = 365.56 − 63.44 = 302.12;
  D_2 = 634.44 − 302.12 = 332.32.
- Row 3, time 2 (last): 0.1 × 332.32 = 33.232, I_3 = 33.23; C_3 = 332.32; last instalment
  33.23 + 332.32 = 365.55; `final_adjustment` 365.55 − 365.56 = −0.01.
- Totals: instalments 365.56 + 365.56 + 365.55 = 1096.67; interest 0 + 63.44 + 33.23 = 96.67;
  principal 1000. Check: 96.67 + 1000 = 1096.67.

**Contractual (`every_amount`), `french`, in advance, negative rate, 3 periods (AC36).**
`periodic_rate` −0.1, 2 places, `half_up` (a half away from zero, also for a negative
interest). In arrears A = 1000 × (−0.1) / (1 − 0.9^−3) = 72.9 / 0.271 = 72900 / 271; in
advance A = 72900 / 271 / 0.9 = 81000 / 271 = 298.89298892988…, so A_r = 298.89.
- Row 1, time 0: I_1 = 0; C_1 = 298.89; D_1 = 701.11.
- Row 2, time 1: −0.1 × 701.11 = −70.111, I_2 = −70.11; C_2 = 298.89 − (−70.11) = 369.00, above
  the instalment; D_2 = 701.11 − 369.00 = 332.11.
- Row 3, time 2 (last): −0.1 × 332.11 = −33.211, I_3 = −33.21; C_3 = 332.11; last instalment
  −33.21 + 332.11 = 298.90; `final_adjustment` 0.01.
- Totals: instalments 896.68; interest −103.32; principal 1000. Check: −103.32 + 1000 = 896.68.
  Warning `FM-W024` at `/periodic_rate`. Every guarantee of R42 holds: the rows are multiples of
  0.01, both identities hold, the principal portions add up to 1000 and the last balance is 0;
  what changes is the sign of the interest and a principal portion (369.00) above its instalment.

**Analytical, in advance (AC34).** The same loan as AC33 in advance: s = 24 (X does not depend on
the timing); A = 121000 / 331 = 365.5589123867069486404833836…; the 25th decimal is 6, so
A_r = 365.558912386706948640483384.

**Contractual (`every_amount`), in arrears, 3 periods, and its number of instalments (AC44).**
2 places, `half_up`: A_r = 402.11. Row 1: I = 100, C = 302.11,
D = 697.89. Row 2: 69.789 rounds to 69.79, C = 332.32, D = 365.57. Row 3: 36.557 rounds to 36.56,
C = 365.57, last instalment 402.13, `final_adjustment` 0.02. Number of instalments for the
instalment 402.11, `contractual`, 2 places, `half_up` (version 5, R45: e_A = 0.01 / 2 = 0.005,
from the declaration). The count: r_3(402.11) = 1331 − 3.31 × 402.11 = 0.0159 > 0, so three
instalments of 402.11 leave 0.0159 owed, and r_4 < 0: N0 = 4, with the final instalment
b_4 = 1.1 × 0.0159 = 0.01749 (at most A and above zero). The interval: r_3(402.115) = 1331 −
1331.00065 = −0.00065 ≤ 0 and r_2(402.115) = 1210 − 844.4415 > 0, so n_lo = 3;
r_3(402.105) = 0.03245 ≥ 0 and r_4(402.105) = 1464.1 − 1866.169… < 0, so n_hi = 3. Since
n_lo = n_hi = 3 = N0 − 1, the result carries `FM-W025`: "with the final adjustment the
contract has 3 instalments, the last of 402.1259" (b_3 = 402.11 + 0.0159, exact). The
`every_amount` schedule of the same loan, the plan of the contract, has 3 rows and a last
instalment of 402.13 (its interest rounded each period). Version 4 returned 3 instalments and a
final instalment of 402.1259 for this instalment (e_A = 0.01, the final adjustment of R36).

**Analytical number of instalments, round trip (AC43).** P = 1000, `periodic_rate` 0.1, timing
`ordinary`, instalment 402.114803625377643504531722 (the instalment of AC34 in arrears), regime
`analytical`. Scale of this method (R40, n = 10000): X = 10000 × 1000 × 1.1 = 11000000, q = 8,
s0 = 20, raised to places(A) = 24, so s = 24 and, by the declaration of the regime (R45 item 2),
e_A = 10^−24 / 2 = 5 × 10^−25. The exact A* = 133100 / 331 exceeds the instalment by
δ = (18 / 331) × 10^−24 ≈ 5.44 × 10^−26 < e_A (the remainder of the long division after the
24th decimal). r_3(A, 1.1) = 1331 − 3.31 × A = 3.31 × δ = 1.8 × 10^−25 > 0 and r_3(A + e_A) < 0,
r_2 > 0 at both corners and r_4(A − e_A) < 0, so n_lo = n_hi = 3. The count (version 5, R45):
r_3(A, 1.1) > 0, so three instalments of A leave 1.8 × 10^−25 owed and N0 = 4, with the final
instalment b_4 = 1.1 × 1.8 × 10^−25 = 1.98 × 10^−25 (0.000000000000000000000000198, a decimal
of 27 places). Since n_lo = n_hi = 3 = N0 − 1, the result carries `FM-W025`: "with the final
adjustment the contract has 3 instalments, the last of 402.11480362537764350453172218"
(b_3 = A + 1.8 × 10^−25, exact). This is the case A < A* of the round trip: the instalment of
`loans.instalment` was rounded down, by δ.

**`french` in advance with one grace period, 3 periods, both regimes (AC45).** g = 1, timing
`due`. Row 1 (time 0) is interest only, paid in advance: w × 1000 = 1000 / 11. The amortising
instalments are 2, at times 1 and 2 (m = 2), on the balance 1000 with no interest accrued:
A = 1000 / ä_2 = 1000 / (1 + 1 / 1.1) = 1100 / 2.1 = 11000 / 21 = 523.809523809523…
- Exact plan: row 1 interest 90.909090…, principal 0; row 2 (time 1) interest 0, principal
  523.809523…, balance 476.190476…; row 3 (time 2) interest 0.1 × 476.190476… = 47.619047…,
  principal 476.190476…, instalment 523.809523…. Present value (R48): 1000 / 11
  + (11000 / 21) / 1.1 + (11000 / 21) / 1.21 = 1000 / 11 + 10000 / 21 + 100000 / 231
  = (21000 + 110000 + 100000) / 231 = 231000 / 231 = 1000.
- Contractual, `every_amount`, 2 places, `half_up`: row 1 interest round(90.9090…) = 90.91,
  principal 0, instalment 90.91, balance 1000; A_r = 523.81; row 2 interest 0, principal 523.81,
  balance 476.19; row 3 interest round(47.619) = 47.62, principal 476.19, instalment 523.81;
  `final_adjustment` 0. Totals: instalments 1138.53, interest 138.53, principal 1000. Present
  value of the payments returned: 90.91 + 523.81 / 1.1 + 523.81 / 1.21 = 1000.0017355…, which
  is 1000 + 1 / 1100 + 0.001 / 1.21 (R48: the rounding 90.91 − 1000 / 11 = 1 / 1100 of row 1 at
  time 0, and 47.62 − 0.1 × 476.19 = 0.001 of row 3 at time 2, on the balance as returned).
- Analytical, s = 24: row 1 interest 1000 / 11 = 90.9090…, the 25th decimal 9, so
  90.909090909090909090909091; A = 523.8095238095238095238095238…, the 25th decimal 8, so
  A_r = 523.809523809523809523809524; row 2 interest 0, principal A_r, balance
  476.190476190476190476190476; row 3 interest 47.6190476190476190476190476 rounded to
  47.619047619047619047619048, principal 476.190476190476190476190476, instalment
  523.809523809523809523809524 = A_r; `final_adjustment` 0. Totals: instalments
  1138.528138528138528138528139, interest 138.528138528138528138528139, principal 1000.

**`bullet` in advance, 3 periods, both regimes (AC46).** Rows 1 to 3 at times 0, 1 and 2 pay
the interest of their period in advance, w × 1000; row 4 is the maturity row at time 3.
- Exact plan: interest 1000 / 11 in each of rows 1 to 3, principal 1000 at time 3. Present
  value: (1000 / 11) × (1 + 1 / 1.1 + 1 / 1.21) + 1000 / 1.331 = (1000 / 11) × (331 / 121)
  + 1000000 / 1331 = 331000 / 1331 + 1000000 / 1331 = 1331000 / 1331 = 1000.
- Contractual, `every_amount`, 2 places, `half_up`: rows 1 to 3 interest 90.91, principal 0,
  balance 1000; row 4 (`period` 4, `time` 3) interest 0, principal 1000, instalment 1000,
  balance 0; `final_adjustment` 0. Totals: instalments 1272.73, interest 272.73, principal
  1000.
- Analytical, s = 24: rows 1 to 3 interest 90.909090909090909090909091; row 4 principal 1000.
  Totals: instalments 1272.727272727272727272727273, interest 272.727272727272727272727273,
  principal 1000.

**`french` in advance with a balloon amount, 2 periods (AC47; R44, R46, R47 item 3).** n = 2,
B = 100, the balloon amount paid at t = 2 (R6 kept). A = (P − B v^2) / ä_2 with
P − B v^2 = 1000 − 100 / 1.21 = 111000 / 121 and ä_2 = 1 + 1 / 1.1 = 21 / 11, so
A = (111000 / 121) × (11 / 21) = 111000 / 231 = 480.519480519…
- Exact plan: row 1 (time 0) interest 0, principal 111000 / 231, balance 120000 / 231 =
  519.480519…; row 2 (time 1) interest 0.1 × 120000 / 231 = 12000 / 231 = 51.948051…, principal
  99000 / 231 = 428.571428…, balance 21000 / 231 = 1000 / 11 = 90.909090… = B v; row 3
  (maturity, `period` 3, time 2) interest 0.1 × 1000 / 11 = 100 / 11 = 9.090909… = i × B v,
  principal 1000 / 11 = B v, instalment 100 = B. Present value: A (1 + v) + B v^2
  = 111000 / 121 + 10000 / 121 = 121000 / 121 = 1000.
- Contractual, `every_amount`, 2 places, `half_up`: A_r = 480.52; row 1 interest 0, principal
  480.52, balance 519.48; row 2 interest round(51.948) = 51.95, principal 480.52 − 51.95 =
  428.57, instalment 480.52, balance 519.48 − 428.57 = 90.91; row 3 (`period` 3, `time` 2)
  interest round(9.091) = 9.09, principal 90.91, instalment 100.00, `balloon_amount` 100,
  balance 0; `final_adjustment` 100.00 − 100 = 0. Totals: instalments 1061.04, interest 61.04,
  principal 1000.
- `loans.instalment` of the same loan, contractual, 2 places, `half_up`: instalment 480.52 (R6
  unchanged; the same as version 5), `total_paid` 2 × 480.52 + 100 = 1061.04, `total_interest`
  61.04, equal to the totals of the schedule.

### Conventions and parameters (Amendment B)
| Convention | Options | Default | Source |
| --- | --- | --- | --- |
| Regime | `contractual`, `analytical` | required (B1) | decision 1 |
| Contractual places, mode | 0 to 6; `half_up`, `half_even` | required | R19; ISDA 8.1 |
| Contractual mode (schedule) | `constant_amount`, `every_amount` | required, none | C1 |
| Analytical scale s | R40: X = n × P × max(1 + max(i, 0), \|w\|) | derived, reported | B4 |
| Analytical mode | `half_even` | fixed (B6) | ADR 0019 |
| e_A of the instalment (v5) | from `rounding` or from the scale s | declared, reported | R45 |
| Order of computation | interest first, then differences | fixed, reported | Cassazione SU |
| Residual of the closing | Σ principal portions − P = 0 | fixed, reported | R42 |
| Amortising rows in advance | interest since the last payment | convention | R46 |
| Interest-only periods in advance | w × D at the start, w = i / (1 + i) | convention | R47 |
| Balloon amount in advance | payment B at t = n (principal B v) | fixed, R6 | R47 |
| Number of instalments (v5) | N0, the mathematical count | fixed, never reinterpreted | R45 |
| Contractual reading (v5) | `FM-W025` when n_lo = n_hi = N0 − 1 | a notice | R45 |
| Final instalment below precision | 0 with an explain step; N0 kept | fixed, reported | R54 |
| Time of payment k | k (`ordinary`), k − 1 (`due`) | by `timing` | R2, R46 |

"convention" is a Fairmark convention (R47, decision C6). "Cassazione SU" is paragraph 9 of
Corte di Cassazione, Sezioni Unite civili, n. 15130 of 29.5.2024, as quoted by Carlomagno in
Giustizia Insieme, the text read (Sources below); "ISDA 8.1" is Section 8.1 of the ISDA 2006
Definitions.

### Computability, defaults and checks (Amendment B)
| Output | Inputs it needs | When an input is missing | Checks it takes part in |
| --- | --- | --- | --- |
| every output of the three methods | `regime` | `FM-E001` at `/regime` | R38 |
| amounts, `contractual` | `rounding` places and mode | `FM-E001` (unchanged) | R42 at 10^−d |
| schedule, `contractual` | `rounding.applies_to` | `FM-E001` at `/rounding/applies_to` | R39 |
| amounts, `analytical` | P, B, i, n (A); no `rounding` | none: s is derived | R42 at 10^−s |
| `regime`, `scale` (B13) | as the amounts | `scale` null under `constant_amount` | AC41 |
| rows in advance | `timing` `due` | not applicable | R42, R47, R48 |
| number of instalments | the regime; d and mode if contractual | as above; e_A from them | R45 |
| final instalment | as the number of instalments | as above | R45, R54 |

No output becomes not computable: a missing `regime`, or a missing contractual mode of the
schedule, is an error, not a partial result, since every number depends on it. There is no
default for `regime` (B1) nor for `rounding.applies_to` under `contractual` (decision C1).
`scale` is null, with its reason in the conventions, exactly when no common scale exists
(`constant_amount`).

### Acceptance criteria (Amendment B)
Expected values of AC33 to AC47 come from the exact reference of task T39
(`scripts/reference_loans.py`, Python `fractions.Fraction`, written from R39 to R53 without
reading the Rust code) and agree with the hand derivations above; comparison is exact
(tolerance 0), since every value is a whole multiple of u.

- **AC33** (R40 to R42) — Golden `analytical-french-3-periods.yaml`: the input and every value of
  the derivation above (scale 24, rows, totals, `final_adjustment` 0), regime `analytical`.
- **AC34** (R41, R44) — Golden `loans.instalment/analytical-arrears.yaml` and
  `analytical-advance.yaml`: 1000 at `periodic_rate` 0.1, 3 instalments:
  402.114803625377643504531722 in arrears, `total_paid` 1206.344410876132930513595166,
  `total_interest` 206.344410876132930513595166; 365.558912386706948640483384 in advance (its
  `total_paid` and `total_interest` from R33 on that instalment). Property: on the seeded
  loans of `python/tests/test_reference_loans.py` without grace period, both timings, with and
  without a balloon amount, the analytical instalment equals the regular instalment of the
  analytical `french` schedule of the same loan (`rows[0].instalment`, or row 1 of the
  amortising rows in advance).
- **AC35** (R46, R49) — Golden `contractual-french-due-3-periods.yaml`: the derivation above,
  with `rows[k].time` 0, 1, 2.
- **AC36** (R50, R51) — Golden `contractual-french-due-negative-rate.yaml`: the derivation
  above and exactly one warning `FM-W024` at `/periodic_rate`. The same loan in arrears, and
  `loans.instalment` and `loans.number_of_instalments` at `periodic_rate` −0.1, each carry
  exactly one `FM-W024`; at `periodic_rate` 0 or 0.1 none carries it. A unit test checks that
  the message of `FM-W024` contains none of "fail", "does not close", "not exact".
- **AC37** (R40) — Unit test of the scale function, each case with X, q, s0 and s: 1000 at 0.1
  over 3 periods → X = 3300, s = 24; 150000 at 0.005 over 360 → X = 54270000, s = 20; 1000 at
  0.1 over 10000 → X = 11000000, s = 20; 0.5 at 0 over 1 → X = 0.5, s = 28; 1000 at −0.1 over 3
  → X = 3000, s = 24; 1000 at −0.6 over 3 (|w| = 1.5) → X = 4500, s = 24; 10^27 at 0.1 over 1
  → X = 1.1 × 10^27, s = 0, and over 10 → q = 29, s = 0; 1000.1234567890123456789012345 at 0.1
  over 3 (places 25 above s0 = 24) → 25; `loans.number_of_instalments`, 1000 at 0.1, instalment
  402.11 → n = 10000, X = 11000000, s = 20; the same cases in form (a) with the periodic rate
  as the method uses it.
- **AC38** (R42, R49) — Property, `crates/fairmark-core/tests/loans_regimes.rs`, seeded schedules
  of the three types in both timings, with grace periods and balloon amounts, under
  `analytical` and under `contractual` with `every_amount`, rates from −5% to 300% a period and
  up to 10,000 periods: every amount and every total a whole multiple of u; both row identities
  and the sum of the principal portions exact; the last balance 0; every `french` instalment
  after the grace period and before the last row equal to the regular instalment;
  every schedule either returned or refused with `FM-E008` or `FM-E023`; no `FM-E008` on any
  schedule with s = s0 and q < 28, at any rate above −100%, with or without interest in
  advance (R42 proof (c), decision (b)); the grid includes rates from −90% to −50% a period in
  advance with grace periods and `bullet`.
- **AC39** (R39) — Every golden case of `loans.amortisation_schedule` whose input gives
  `rounding` (listed by name in task T38) gives, with `regime: contractual` added and
  `rounding.applies_to` written explicitly (`constant_amount` where version 5 applied its
  default, the value given otherwise), and nothing else changed, the same `value` or the same
  error as in version 5, compared exactly; every golden case of `loans.instalment` whose input
  gives `rounding` does the same with `regime: contractual` added (no `applies_to` there).
- **AC40** (R38, R39) — Golden error cases: `regime` missing; an unknown value of `regime`;
  `contractual` without `rounding`; `analytical` with `rounding`: each `FM-E001` at the pointer
  of R38, the message naming both regimes, in each of the three methods; and in
  `loans.amortisation_schedule`, `contractual` with `rounding` but without `applies_to`:
  `FM-E001` at `/rounding/applies_to`, the fix naming both modes and what each does.
- **AC41** (R43) — Contract cases `tests/contracts/<method>.yaml`, both regimes and both modes
  of the contractual schedule: the conventions of R43 (regime, scale with X, q and s0, order of
  computation, interest in advance with w, residual 0); the scale step; the output fields
  `regime` and `scale` (null under `constant_amount`); and a test over every convention, step
  label, message and schema description of the three methods that none contains "complian",
  "conform", "as required by" or "as the bank".
- **AC42** (R45) — `crates/fairmark-core/tests/exact_values.rs`: the loan of AC29 (48310.1 at
  0.001739192908556241331787973 repaid by 212.2480531; n = 10000, X = 10000 × 48394.12… =
  483941206.…, q = 9, s0 = 19, places(A) = 7, so s = 19 and e_A = 5 × 10^−20) under
  `analytical` has N0 = 291 instalments, as in version 4, and the final instalment
  2.6896843895113554987789218262, the exact amount owed of AC29 rounded once to a decimal (R45:
  not to the grid), below the instalment, with neither `FM-W025` nor `FM-W022`. On the seeded
  sample of AC3 both regimes give the N0, n_lo, n_hi, `FM-W025`, `FM-W022` and final instalment
  of the exact reference with the e_A of R45.
- **AC43** (R45) — The round trip of the derivation above (N0 = 4, final instalment
  1.98 × 10^−25, `FM-W025` naming 3 instalments, the last of 402.11480362537764350453172218);
  and the round trip of R45 per regime, with its exact conditions, on the 60 seeded loans (520
  with `FAIRMARK_FULL_LOAN_SAMPLE=1`), without a balloon amount: the instalment A of
  `loans.instalment` given to `loans.number_of_instalments` with the same inputs gives n with no
  diagnostic when A ≥ A*, or n + 1 with a final instalment below half a unit of the places times
  n × (1 + i)^n and `FM-W025` naming n when A < A*, either possibly with `FM-W022`; never a
  count other than n or n + 1 when n_lo = n_hi; the test records every case.
- **AC44** (R39, R45) — Golden `contractual-french-3-periods.yaml` (the schedule above, last
  instalment 402.13, `final_adjustment` 0.02) and
  `loans.number_of_instalments/contractual-round-trip.yaml` (402.11: N0 = 4, final instalment
  0.01749, `FM-W025` "3 instalments, the last of 402.1259"); an instalment of 402.115 under
  `contractual` with 2 decimal places is `FM-E001` at `/instalment`.
- **AC45** (R46, R47 item 1, R48) — Golden `contractual-french-due-grace.yaml` and
  `analytical-french-due-grace.yaml`: the derivation above (one grace period in advance), every
  row with its `time`, the totals and `final_adjustment` 0; the convention of interest in
  advance with w = 1 / 11.
- **AC46** (R47 items 2 and 3, R48) — Golden `contractual-bullet-due.yaml` and
  `analytical-bullet-due.yaml`: the derivation above, four rows, the maturity row with `period`
  4 and `time` 3.
- **AC47** (R44, R46, R47 item 3) — Golden `contractual-french-due-balloon.yaml` and
  `loans.instalment/contractual-advance-balloon.yaml`: the derivation above (three rows, the
  maturity row with principal portion 90.91, interest portion 9.09, instalment 100.00 and
  `balloon_amount` 100; instalment 480.52 and `total_paid` 1061.04, as in version 5);
  `loans.instalment/balloon-advance-converted-rate.yaml` keeps its expected value with
  `regime: analytical` added only if the analytical instalment equals it within its tolerance,
  which T38 checks and reports.
- **AC48** (R48) — Property in `loans_regimes.rs`, on the seeded grid of AC38 and against
  `fractions.Fraction` in the Python reference: the exact plan of every schedule has
  Σ_t v^t X_t = P exactly; every schedule returned has Σ_t v^t X_t − P equal, exactly, to
  Σ_j v^(t_j) ε_j computed from its rows (also under `constant_amount`).
- **AC49** (R39) — The textbook cases of AC15 (`textbook-watts-business-loan.yaml`,
  `textbook-olivier-dishwasher.yaml`) and `textbook-watts-full-precision.yaml` pass with
  `regime: contractual` added and their expected values unchanged.
- **AC50** (R41) — Analytical, 1000 at `periodic_rate` 0.01, `french`, 10,000 instalments in
  arrears (X = 10100000, s = 20): the exact level instalment exceeds 10 by about 6 × 10^−43, so
  A_r = 10, every interest portion is exactly 10 and every principal portion before the last is
  0; the schedule is returned, the last row repays 1000, and the convention of R41 names period
  1 and the count 9999. The refusal of a principal portion below
  zero before the last period under `analytical` (`FM-E023` at `/number_of_instalments`, `/regime`
  in `pointers`) is tested at the unit level on a constructed row, since no input known to the
  spec writer produces it; the seeded grid of AC38 reports any input that does.
- **AC51** (R52) — `schemas/loans.instalment/v5.json`, `loans.amortisation_schedule/v5.json`,
  `loans.number_of_instalments/v4.json` and their output snapshots unchanged (CI); new snapshots
  generated; `history.json` gains one version each; the `timing` description of
  `loans.amortisation_schedule` v6 states both values, and the description of `period` the
  maturity row (R46, R52).
- **AC52** (R43, R53) — Unit test per method: the number of explain steps does not depend on n,
  with one step for the scale; in advance the steps of R53 are present.
- **AC53** (R45 items 1 and 2) — `crates/fairmark-core/tests/mutants_loans.rs`: e_A is
  10^−d / 2 under `contractual` with `half_up` and with `half_even` (d = 0, 2, 6), and
  10^−s / 2 under `analytical`; two instalments with the same value written "131.50" and
  "131.5" give the same e_A, the same decision and the same result in both regimes (the value
  carries no declaration); the instalment 20900 under `contractual` with d = 0 has e_A = 0.5;
  no code path of version 5 reads the last nonzero decimal place of the instalment (a unit test
  of the e_A function over values that differ only in trailing digits). The meaning and the fix
  of `FM-W022` contain the declaration ("`rounding.decimal_places` and `rounding.mode`") and do
  not ask to change the instalment (contract case).
- **AC54** (R54) — `loans.number_of_instalments`, 1000 at `periodic_rate` −0.05, instalment
  10^−28, timing `ordinary`, `analytical`: N0 = 1334, as the exact reference gives it; the exact
  final instalment, about 1.99 × 10^−29, is above zero and below the precision of a decimal, so
  `final_instalment` is 0 with the explain step and the convention of R54, and the count is not
  changed. Property on the seeded sample: the exact final instalment is above zero in every
  case. `loans.amortisation_schedule`: a last instalment that rounds to 0 is `FM-E023`; grace
  rows at a rate of zero are kept, named by a convention.
- **AC55** (R45, decision C5) — `python/tests/test_reference_loans.py` measures, on the 520
  seeded loans of AC3 (`FAIRMARK_FULL_LOAN_SAMPLE=1`) and per regime, the shares that carry
  `FM-W025` and `FM-W022` and the distribution of N0 − n; the test writes the figures it
  measured and fails if they differ from those published on the methodology page of
  `loans.number_of_instalments`, which states them with the date and the seed.
- **AC56** (R45; restates AC31 for version 5) — `crates/fairmark-core/tests/mutants_loans.rs`,
  expected values from the exact reference. The loans of AC31 whose version 4 result carried a
  final adjustment above the instalment now return N0 = that count + 1, a final instalment equal
  to the residual times (1 + i), and `FM-W025` when n_lo = n_hi = N0 − 1 under the e_A of R45:
  1016 at 5% in arrears repaid by 131.57: N0 = 11, final instalment
  0.08361990372115234375 × 1.05 = 0.0878008989072099609375 (version 4: 10, the last of
  131.65361990372115234375); repaid by 131.5766481649: N0 = 11, final instalment
  5.2861853491904296875 × 10^−11 rounded once, 0.0000000000528618534919042969 (version 4: 10,
  the last of 131.57664816495034462237324219);
  150,000 at 0.0034469485218691528261124614 repaid by 517.04227828037353247786336849: N0 =
  9991, final instalment about 7.694 × 10^−11 (version 4: 9990, the last of
  517.04227828045020955612703709). The loans of AC31 whose last amount owed was at most the
  instalment keep their count and final instalment (1016 at 5% repaid by 131.58: 10, the last
  of 131.5378409783656640625; 2.21 at 100% repaid by 3: 2, the last of 2.84; 481.87 at 150% in
  advance by 289.2: 9; 313.24 at 110% in advance by 165: 7; 0.9 at 500% in advance by 1: 1);
  their `FM-W022` follows the e_A of the declaration. The boundary loans of `FM-E021` are
  unchanged.
- **AC57** (R45, R51) — Unit tests: the count equals N0 in every result, whatever diagnostic it
  carries; `FM-W025` and `FM-W022` are never given together; `FM-W025` is given exactly when
  n_lo = n_hi = N0 − 1, and its message contains N0 − 1, X and `loans.amortisation_schedule`;
  `FM-W022` is given exactly when the interval does not determine the count.

### Golden-case sources (Amendment B)
- **Reference script**: the exact-rational functions of `scripts/reference_loans.py` extended in
  task T39 (scale of R40, the analytical regime, schedules in advance with interest in advance
  and the maturity row, the financial equivalence of R48, the analytical final instalment),
  independent of the Rust code; the source of AC33 to AC50, AC54 and AC55.
- **Hand derivations**: the eight derivations above, written in this spec before any code, each
  checked by its present value where it applies (R48).
- **Financial equivalence**: the schedules in advance with grace periods, `bullet` and the
  balloon amount are derived from the equivalence of R48 (the present value at the contract rate
  of all payments equals the principal), proved in this spec. The textbooks verified by the
  coherence review of 2026-12-29 (Palestini, Pratelli; Sources) support the discount rate
  w = i / (1 + i) of interest in advance and the balloon payment at t = n one period after the
  last instalment in advance; they do not describe the mixture of R46 and R47, which is a
  Fairmark convention, and no golden case cites them as the source of its values.

### Interfaces (Amendment B)
- Methods: `loans.instalment` 5 → 6, `loans.amortisation_schedule` 5 → 6,
  `loans.number_of_instalments` 4 → 5. Input changes: breaking (the required `regime`, R38).
  Additive: `timing` `due` with every type, grace period and balloon amount in the schedule;
  `rounding` in the number of instalments under `contractual`. `rounding.applies_to` is kept
  and required under `contractual` (C1). Output changes: additive (`regime`, `scale`, B13); in
  advance the schedule can have n + 1 rows (R47), described in the v6 schema (R52). Numerical:
  the analytical regime; the number of instalments always N0, with e_A from the declaration
  deciding only diagnostics (R45). R6 and its golden cases are unchanged.
- Errors: none new; `FM-E001` (R38, R39, R45), `FM-E003`, `FM-E008`, `FM-E023` reused.
  Warnings: `FM-W024` (R50, R51); `FM-W025`, the contractual reading of the number of
  instalments (R45, R51); `FM-W022` with its meaning and fix rewritten (R45).
- Python helpers: a required `regime` argument in `fm.loans.instalment`,
  `fm.loans.number_of_instalments` and `fm.loans.amortisation_schedule` (no adapter default);
  `rounding_applies_to` kept; `decimal_places` and `rounding_mode` in the number of instalments
  helper; `timing="due"` accepted by the schedule helper.
- Building blocks: the code path of `every_amount` (`Amounts::Exact`, `InterestRule::EveryAmount`,
  `ExactRate`, `Openings`, `check_places`), the level instalment of R19 with `Quotient::rounded`,
  `Owed` for the final instalment, `wide::RunningSum`; one new function for the scale (R40) and
  one for the discount rate w of R47, shared by the three methods.
- Documentation: the three methodology pages (regimes, scale, schedules in advance with interest
  in advance and the maturity row, the financial equivalence of R48, the guarantees at a
  negative rate, R50), the migration guide, the error and warning reference,
  release notes, the Italian edition, `i18n/glossary.yaml` (regime contrattuale, regime
  analitico: Italian terms to be confirmed by the translator against the glossary).
- Commit scope: `loans`.

### Migration impact
- **Every caller.** `regime` is required (B1): every input of version 5 (version 4 for the
  number of instalments) is refused by the new version with `FM-E001` at `/regime`. Nothing
  changes silently, but every agent, notebook and tool example must add the field; the fix of
  the error names both values and the mapping below.
- **Mapping of the inputs of version 5 to the regimes.** `rounding` given → `contractual`, with
  `applies_to` written explicitly in the schedule (`constant_amount` where version 5 applied
  its default): identical values (AC39, AC49). No
  `rounding` → `analytical`, values changed: every amount is rounded to s places instead of
  about 28 significant digits, with s from X = n × P × max(1 + max(i, 0), |w|), so a long loan
  has fewer places than version 5 gave its smaller values (150000 at 0.5% over 360 periods:
  s = 20); the row identities, the sum of the principal portions and the totals become exact;
  the final adjustment becomes a multiple of u and can be larger than in version 5 on long
  loans at high rates (version 5 had a residual below 10^−18 × P while (1 + i)^n ≤ 10^10, AC9; under
  `analytical` its bound is u × Σ_(m=0)^(n−g−1) (1 + i)^m for i ≥ 0, AC22 with u in place of
  u / 2 since the instalment is rounded too; AC9 is restated for the analytical regime in task
  T41 with the measured value). Timing `due` in the schedule, refused before, is accepted. A
  negative periodic rate adds `FM-W024` in the three methods, also on inputs that version 5
  returned without a warning.
- **`loans.number_of_instalments` 4 → 5 changes results** (decision D1). Version 4 decided the
  count on the interval and absorbed the residual: when n_lo = n_hi = n it returned n and a
  final instalment b_n above the instalment (the final adjustment). Version 5 always returns the
  mathematical count N0, the first k whose amount owed does not exceed the instalment, and the
  exact amount owed there, at most the instalment. Behaviour, case by case:
  - the last amount owed is at most the instalment (A at least the exact instalment of its
    count): the same count and final instalment as version 4, no diagnostic;
  - version 4 returned n with a final instalment above A: version 5 returns n + 1, a final
    instalment equal to (b_n − A) × (1 + i) (in advance, b_n − A), and `FM-W025` stating that
    with the final adjustment the contract has n instalments, the last of b_n; this is the case
    of every instalment of `loans.instalment` that was rounded down (the round trip, R45);
  - `FM-W022` keeps its trigger (the interval does not determine the count), on the same
    mathematical result, with e_A from the declaration: 131.50 had e_A = 0.1 in version 4 and
    has 0.005 under `contractual` with 2 places, so some loans gain or lose it;
  - a final instalment below the precision of a decimal is 0 with an explain step (R54), as in
    version 4 (1000 at −5% repaid by 10^−28: 1334 instalments in both versions);
  - the final instalment is rounded once to a decimal, as in version 4, not to the grid;
  - the limit of 10000 instalments (R3) applies to N0: a loan that version 4 answered with 10000
    instalments and a final adjustment because the interval decided first (R36 item 6: 150000
    at 0.01% repaid by 23.730341, the last of 23.732051547395352725505443541) has N0 = 10001 and
    is `FM-E001` in version 5, its message naming the 10000 instalments of the contractual
    reading; the methodology page says so.
  Callers that read `number_of_instalments` as the number of payments of the contract must read
  `FM-W025`, or use `loans.amortisation_schedule`, for the contractual count.
- **Golden cases.** 82 golden files exist for the three methods (38 for the schedule, 29 for
  the instalment, 15 for the number of instalments). The input of every one changes (the
  required field), so every one is a golden change that the maintainer approves by name.
  Expected values change for the cases without `rounding` beyond their tolerance (they become
  `analytical`), for the cases of `loans.number_of_instalments` whose version 4 result carried
  the final adjustment (decision D1, listed below), and for `error-timing-due.yaml`, whose
  input becomes valid; the cases with `rounding` keep their values (AC39, AC49). Before any
  golden file is touched, task T38 produces two exact lists, the files whose inputs change and,
  separately, the files whose expected values change with the old and the new value of each,
  and the orchestrator asks the maintainer (decision B1); nothing is edited without the
  maintainer's yes for the named files (AGENTS.md).
- **Golden cases of `loans.number_of_instalments` on `main` whose expected values change for
  version 5** (decision D1; read on `main`, not edited; the new values come from the exact
  reference of T39, the figures below are from the files and by hand):
  - `recompute-ecma-376.yaml`: `number_of_instalments` 10 → 11; `final_instalment`
    1037.032089359152175652094832 → (b_10 − A) × (1 + i), about 5.3039026 × 10^−24, shown
    0.0000000000000000000000053039 (b_10 = 1037.0320893591521756520948343 exceeds the instalment
    1037.032089359152175652094829 by about 5.27 × 10^−24 at the periodic rate held,
    0.0066666666666666666666666667; the file showed b_10 rounded as …832);
    `exact_number_of_periods` stays within its tolerance of 10^−15 of 10; new `FM-W025` "10
    instalments, the last of 1037.0320893591521756520948343";
  - `small-negative-rate-minus-1e-9-1200-due.yaml`: `number_of_instalments` 1200 → 1201;
    `final_instalment` 83.333283375009950034737176 → b_1201 = b_1200 − A, about
    4.1886035 × 10^−24, shown 0.0000000000000000000000041886 (in advance; b_1200 =
    83.3332833750099500347371762 exceeds the instalment 83.33328337500995003473717201 by that
    amount); new `FM-W025` "1200 instalments, the last of 83.3332833750099500347371762";
  - to be decided by the reference, since the printed final instalment does not show whether it
    exceeds the instalment at the 24th decimal and beyond:
    `small-negative-rate-minus-1e-9-1200-ordinary.yaml` (final 83.33328329167666665972722,
    instalment 83.33328329167666665972722198) and
    `small-negative-rate-minus-1e-11-10000-due.yaml` (final 9.99999950005000832833375,
    instalment 9.999999500050008328333750125): unchanged if the exact final instalment is at
    most the instalment, otherwise count + 1 as above. Decided by the exact reference (task T38,
    2026-12-29): both unchanged, the exact final instalments 83.33328329167666665972722048 and
    9.999999500050008328333749611 being below their instalments;
  - unchanged in value: `rate-zero.yaml` (4, the last of 100), `non-integer-arrears.yaml`
    (4, the last of 750.01008), `non-integer-advance.yaml` (33, the last of
    382.129833686207456997729139), `small-negative-rate-minus-1e-11-10000-ordinary.yaml`
    (10000, the last of 9.999999499950008333333247, below the instalment), and the seven error
    cases (`error-*.yaml`), whose codes do not change.
- **Other surfaces.** Tool examples (`tests/tool_examples/loans.*.yaml`), contract cases, the
  examples of the methodology pages, the migration guide (a section per method version), the
  release notes, the analysis methods that evaluate loan methods (their inputs carry the field).

### Sources (Amendment B)
Read through the methodology review of 2026-12-27 (private research note of the maintainer);
locations as reported there, wording paraphrased. This amendment cites only sources that were
verified (maintainer instruction of 2026-12-29): the source verification of 2026-12-29
(read-only, its report in the session) verified those below, or the copy named where only a
copy was read; the two textbooks on schedules in advance were verified by the independent
coherence review of 2026-12-29 (its sources S2 and S3, locations as reported there). No other
source is cited, and none is kept as "to verify".

| Source | Location | Supports | Status |
| --- | --- | --- | --- |
| Carlomagno, Giustizia Insieme, on Cass. SU 15130/2024 | quotation of par. 9 | order | verified |
| ICAEW Financial Modelling Code 08/2024 | Avoid Unnecessary Rounding; P17 | analytical | verified |
| Microsoft support, PMT, IPMT, CUMPRINC | examples | analytical | partly |
| ISDA 2006 Definitions (blackline) | Sections 8.1(a) to (c), 8.2 | places, mode | verified |
| Sterling RFR WG, Detailed Loans Conventions | section 7, pp. 21 to 22 | contractual | verified |
| Directive 2014/17/EU | Annex II, Part B, Section 7 | columns of a table | verified |
| Directive 2008/48/EC, retained text | Annex I, remark (d) | no rule on amounts | verified |
| Delegated Reg. (EU) 2020/1224 | Annex II, RREL41 | balloon amount | verified |
| IFRS 9 (2024 HTML); OIC 15, OIC 19 (March 2024) | App. A, B5.4.1 to B5.4.7 | no rule | verified |
| Palestini, Dispense di Matematica Finanziaria | sec. 4.3, 4.5.1, pp. 68-69, 74 | R47 | verified |
| Pratelli, Univ. Pisa, lecture 12 (leasing) | riscatto at t = n | R47 item 3 | verified |
| ISO 4217 (iso.org page) | description of ISO 4217:2015 | places are an input | page only |

What each supports, in one line:
- Carlomagno, commentary in Giustizia Insieme on Corte di Cassazione, Sezioni Unite civili,
  n. 15130 of 29.5.2024, in its quotation of paragraph 9 (the commentary is the text read; the
  ruling itself was not): in the French plan the interest is computed on the capital lent and
  then on the residual capital, and the principal portion is the difference between the
  constant instalment and the interest (R43, order of computation); nothing on rounding. Only
  this quotation is cited; a page that cites it names the commentary.
- ICAEW Financial Modelling Code (August 2024), "Avoid Unnecessary Rounding" and Principle 17
  "Include Checks": leave figures in calculations unrounded and round only final outputs; build
  checks with a tolerance. One code of good practice: the page writes "aligned with the ICAEW
  Financial Modelling Code (08/2024)", not "modelling practice".
- Microsoft PMT, IPMT, CUMPRINC: the examples show an unrounded result (CUMPRINC) and two-decimal
  displays (PMT, IPMT); the pages state no rounding and no adjustment of a last period. That
  the two decimals come from the format, and that no last period is adjusted, are inferences
  from what the pages do not say, and the page says so: the analyst's model that the analytical
  regime is compared with.
- ISDA 2006 Definitions, read in ISDA's blackline of 2000 against 2006 (paraphrased; the wording
  is checked against the 2006 booklet before a page quotes it): Section 8.1(a) rounds
  percentages, during the calculation, to the nearest one hundred-thousandth of a percentage
  point; Section 8.1(c) rounds currency amounts to two decimal places, .005 up; Section 8.2
  rounds the yen down to the whole yen. So ISDA does not keep the calculation unrounded; it
  supports only that places and mode are inputs of the contractual regime (R39).
- Working Group on Sterling Risk-Free Reference Rates, "Detailed Loans Conventions" (September
  2020, updated March 2021), section 7, pp. 21 to 22 (in the Best Practice Guide for GBP Loans
  the rounding is on pp. 10 and 19): sterling amounts rounded to two decimal places, the total
  interest at the end of the period only. The working group's recommended convention for
  sterling RFR loans, not "market practice": the page names the document.
- Directive 2014/17/EU Annex II Section 7: the columns of an illustrative table (instalment,
  interest, capital repaid, outstanding capital), the rows of R12, unchanged.
- Fixed rate (a Fairmark convention, no source cited): every schedule here assumes a fixed
  periodic rate, as the Scope of this spec states (variable rates out of scope); the
  methodology page says so.
- Directive 2008/48/EC Annex I remark (d), read in the retained text on legislation.gov.uk (the
  edition verified), IFRS 9, OIC 15 and OIC 19: the only
  rounding rule found is for the annual percentage rate, not for amounts; this, limited to the
  texts read, is why no regime claims conformity (R43). The OIC examples, which are not an
  integral part of the standards, show amounts in euro and cents closing at zero.
- Delegated Regulation (EU) 2020/1224, Annex II, RREL41 "Balloon Amount": the principal
  repayment to be paid at the maturity date: the meaning of the balloon amount (R6, R47 item 3).
- ISO 4217 page: each currency has its own minor unit; the decimal places are the analyst's
  input, not a default (the list itself was not opened).
- Palestini, sections 4.3 and 4.5.1: the "ammortamento tedesco" (constant instalments in
  advance, p. 68), the interest in advance of the row at time 0, C × d = C × i × (1 + i)^−1
  (p. 69), and the preammortamento paying i × C on the whole debt (p. 74): the discount rate w of
  R47 and the two readings that R47 names; not a source for the mixture Fairmark implements.
- Pratelli, lecture 12: the leasing equivalence A = Σ R v^k + V v^n, with rents in advance and
  the residual payment at the end of the last period, t = n (R47 item 3); the lecture warns that
  the residual can coincide with the last rent or fall later, so the convention is stated.

### Decisions of the maintainer of 2026-12-29 (relayed by the orchestrator)
1. **B1**: `regime` is required, with no default (`contractual` or `analytical`; R38). Before any
   golden file is touched, task T38 produces the exact list of the golden files whose inputs
   change and, separately, of those whose expected values change, with the old and the new
   values; the orchestrator asks the maintainer.
2. **B2, B3**: `constant_amount` and `every_amount` both remain, as the two modes of the
   contractual regime (`rounding.applies_to`); nothing is removed from the public surface; the
   textbook cases of AC15 stay reproducible (R39, AC49). The mode is required (C1 below).
3. **B4, B5**: the analytical scale is derived from the largest possible amount, stated exactly
   with its proof (R40, R42 proof (c)), so that the totals fit the scale and no separate rule
   for totals is needed; its bound is X = n × P × max(1 + max(i, 0), |w|) (decision (b) below).
4. **B6**: the analytical rounding is `half_even` (R41).
5. **B7**: as proposed: R21 applies under `analytical`; a principal portion of zero is returned
   with a convention; a principal portion below zero before the last period is refused
   (`FM-E023`, R41).
6. **B8**: the number of instalments is always decided on exact values, in both regimes; the
   proof of R36 holds (R45).
7. **B9**: as proposed: the analytical scale of the number of instalments also covers the places
   of the instalment given (R40 item 4).
8. **B10**: in advance the first instalment is principal only and interest accrues after it, an
   annuity due (R46); a Fairmark convention (C6 below).
9. **B11**: grace periods and `bullet` are offered in advance too: the interest-only payments
   (grace periods, the periodic payments of `bullet`) are paid at the start of the period as
   interest in advance, D × w with w = i / (1 + i), the discount rate of the period (written d
   by the maintainer; w in this spec, R47); the principal of `bullet` is repaid at maturity
   t = n; every plan satisfies the financial equivalence, the present value at the contract rate
   of all payments equal to the principal, stated and proved for each type (R48); hand-derived
   examples of 3 periods for `french` with a grace period and for `bullet`, in advance, in both
   regimes (AC45, AC46); the interest in advance is a convention, stated in
   `explain.conventions` (R43). "Following financial practice" in the first wording is replaced
   by "Fairmark convention" (C6).
10. **B12**: the negative-rate warning applies to the three loan methods, code `FM-W024`
    (the number before it is taken by issue #577); its text states only what changes (negative
    interest, a principal portion above its instalment, the reading of the present value), not
    that the closing guarantees fail; the numerical auditor verifies it (R50, R51).
11. **B13**: `regime` and `scale` are additive output fields as well as conventions (R43).
12. **B14**: as proposed; only verified sources (Sources (Amendment B)).

### Decisions of the maintainer of 2026-12-29 after the coherence review (relayed)
The independent coherence review of 2026-12-29 (read-only, its report in the session) found the
points below; the maintainer decided them the same day.
1. **C1** (and (c)): under `contractual` the mode of the schedule, `constant_amount` or
   `every_amount`, is required, with no default (R39, AC39, AC40). The methodology page states
   that `constant_amount` does not close at exactly zero (its identities hold within the
   tolerance of AC14) and that `every_amount` does.
2. **C2**: in `loans.number_of_instalments` version 5 the uncertainty e_A of the instalment
   comes from the analyst's declaration, not from its digits (constitution IX): 10^−d / 2 under
   `contractual` (both modes offered round to nearest; a directed mode would give 10^−d), and
   10^−s / 2 under `analytical`. The digit rule of R36 item 7 is not used by version 5 and stays
   as the history of version 4. The text and the fix of `FM-W022` are rewritten: the fix suggests
   the declaration, never a change of the amount. The interval rule is otherwise unchanged (R45).
   The scale of this method uses n = 10000, so that e_A is known before the number of
   instalments is decided (R40), the spec writer's resolution of the order of the two.
3. **C5**: the round trip is written with its exact conditions: not with a balloon amount; with
   `FM-W022` the result can be n + 1, with no final adjustment; the frequency of `FM-W022` on the
   520 seeded loans is measured and published on the page (R45, AC43, AC55).
4. **C6**: interest in advance in grace periods and `bullet` is a Fairmark convention, not
   practice; both readings found in verified textbooks are cited (Palestini, sections 4.3 and
   4.5.1; Pratelli, lecture 12; the "ammortamento tedesco" with interest in advance in every
   row), with the reason Fairmark uses its own (R47).
5. **C9** (minor points): the bound of SPEC-0015 D34 is restated (one unit of the last place
   below a magnitude of 7, at most ten units above; SPEC-0015 D34 amended); the limits of the
   analytical scale are stated (s = 0 when X reaches 10^27, the places of the principal raising
   s and allowing `FM-E008`; R40); a final instalment of 0 is not counted, by the rule that a
   row of zero payment is not a row (for the number of instalments superseded by D1 below: the
   exact final instalment of N0 is never 0, R54, AC54); the −100% limit of the rate uses
   `FM-E003` in
   the three methods (R50; `series.project` is corrected by issue #600).
6. **(a)**: the balloon amount with payments in advance keeps R6: it is a payment at t = n in
   addition to the instalments; no golden case changes for it; the maturity row shows the
   principal portion B v and the interest i × B v (leasing, Pratelli; R44, R47 item 3, AC47).
   The alternative written earlier in this amendment (the interest of the last period on B paid
   in advance, a new instalment formula) is removed.
7. **(b)**: below −50% a period with interest in advance, the bound of the scale is extended to
   X = n × P × max(1 + max(i, 0), |w|), so that proof (c) of R42 holds; such schedules are never
   `FM-E008` at s = s0 (R40, R42, AC38).
8. **D1** (later the same day; supersedes, for version 5, the absorption of the residual of R36
   item 6 and the first text of R54): `loans.number_of_instalments` answers "with this
   instalment, how many instalments repay the loan?". The result is always the mathematical
   count N0, the first k whose exact amount owed does not exceed the instalment (the exact
   number of periods rounded up, as a spreadsheet NPER rounded up or a payoff simulator gives
   it), with the final instalment equal to that exact amount owed and `exact_number_of_periods`;
   the number never changes by interpretation. The interval test at the two corners (e_A from
   the declared rounding, rigorous u_lo and u_hi) decides only a notice: when
   n_lo = n_hi = N0 − 1, the contractual reading "with the final adjustment the contract has
   N0 − 1 instalments, the last of X" (X exact), pointing to `loans.amortisation_schedule`; the
   notice is the warning `FM-W025`, since the envelope has no other kind of diagnostic.
   `FM-W022` stays a warning on the same mathematical result. The round trip, R54, the
   migration note and the tasks are rewritten accordingly (R45, R51, R54, AC43, AC44, AC54 to
   AC57); the golden files of `main` whose values change are listed in "Migration impact" and
   are not edited until the maintainer approves them by name.
9. **D2** (source verification of 2026-12-29, and the maintainer instruction of the same day
   that the spec cites only verified sources): every source the verification did not verify is
   removed from this amendment, not kept as "to verify"; Cassazione SU 15130/2024 is cited only
   through the commentary that was read (Carlomagno, Giustizia Insieme, its quotation of
   paragraph 9); a statement of practice that rests on one document names it ("aligned with
   the ICAEW Financial Modelling Code (08/2024)", the Sterling Working Group); ISDA 2006 Section
   8.1(a) rounds percentages during the calculation, and the Problem says so; "no rule
   prescribes the rounding" is limited to the texts read; the Microsoft statements that are
   inferences are marked as such; RREL41 of Delegated Regulation (EU) 2020/1224 is in the
   Sources table (Problem, R43, Sources (Amendment B)).
10. **D3** (later the same day): Palestini (sections 4.3 and 4.5.1, pp. 68, 69 and 74) and
    Pratelli (lecture 12), read and verified by the coherence review of 2026-12-29, stay.
    Directive (EU) 2023/2225 is removed (its official text could not be read; the copy read is
    secondary); the fixed-rate scope it supported is a Fairmark convention. The rule applies to
    the whole of SPEC-0009: in the base text and in Amendment A the Banca d'Italia and Corte di
    Cassazione citations that were not verified, the Testo unico bancario and Directive (EU)
    2023/2225 citations read only in copies, and the "to verify" rows of Amendment A
    (Regulation (EC) No 1103/97 among them) are removed; each statement keeps its verified
    sources or becomes a Fairmark convention. `numpy_financial` stays where it is a cross-check
    tool (an oracle), not the source of a rule.

### Decisions of the orchestrator of 2026-12-30 on the code review of pull request #603
The code review of pull request #603 asked for a decision on the points below; the orchestrator
decided them on 2026-12-30.
1. **R45, text of `FM-W022`** (amends the wording "its fix suggests the declaration" of R45 item
   2 and of C2): the guidance of the warning depends on the regime. Under `contractual` the
   message states that the count stands for the instalment as declared and that no other
   declaration narrows the interval. Under `analytical` it suggests `regime` `contractual` with
   the places of the instalment only when the instalment has at most 6 decimal places (the
   largest `rounding.decimal_places`); otherwise it states that the count stands for the
   instalment as given. The catalogue entry, its Italian translation and the references say the
   same.
2. **R50, the pointer of `FM-W024`** (amends "with `/compounding` and `/payment_frequency` in
   `pointers`"): a warning carries one `pointer`, the rate field given; in form (a) the message
   names `compounding` and `payment_frequency`. The guarantees at a negative rate are written as
   "hold as at a non-negative rate (exactly under `analytical` and `every_amount`, within
   10^−26 of the principal under `constant_amount`)".
3. **R43, the scale under `contractual`**: the result states what is rounded, instead of
   refusing an input. In `loans.instalment`, `scale` is the decimal places of the instalment;
   a balloon amount given with more places, and the totals that include it, keep those places,
   and the convention says so. In `loans.number_of_instalments`, `scale` is the decimal places
   of the schedule the count belongs to; the final instalment is exact, rounded once to a
   decimal.
