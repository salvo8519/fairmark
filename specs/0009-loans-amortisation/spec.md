# SPEC-0009 — Loans: instalment, number of instalments, future value and amortisation schedules

| | |
| --- | --- |
| Status | Approved — 2026-11-08, maintainer decisions recorded below |
| Milestone | M1 |
| Owner | @salvo8519 |
| Formula basis | Closed forms of the level-payment (annuity) loan and the period-by-period recurrence of the outstanding balance, as commonly adopted in lending practice and in the amortisation types defined by Regulation (EU) 2016/867 (AnaCredit); verified against the ECMA-376 worked examples of the spreadsheet loan functions, at least one worked example from a published financial mathematics textbook or a regulatory example, an independent 50-digit reference script and `numpy_financial` |
| Related | Issues #135 (this spec), #136, #137; SPEC-0002 (rates, timing, annuities); issue #85 (M6, debt schedule); issue #498 (Amendment A) |
| Amendment A | Approved — 2026-12-21, maintainer decisions recorded in the amendment. Rounding of every amount of a schedule, as a bank schedule, and refusal of a rounded amount that does not repay principal; `loans.amortisation_schedule` version 4 (issue #498; R23 to R32, AC16 to AC27) |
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
| Rate form | (a) annual borrowing rate with compounding and payment frequency, or (b) periodic rate | exactly one, required | Directive (EU) 2023/2225 Art. 3(8): rate "applied on an annual basis"; `tvm.annuity` |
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
| Interest of a period | i × opening balance (compound interest regime) | fixed | Corte di Cassazione 2024 (see sources) |

## Acceptance criteria
- **AC1** (R6, R1) — ECMA-376 worked example: principal 10000, rate 0.08 with monthly
  compounding and monthly payments, 10 instalments: instalment 1037.03 in arrears and 1030.16
  in advance (published to two decimals).
- **AC2** (R6, R7) — Instalments with a balloon amount match the 50-digit reference within
  1e-19; B < 0 and B ≥ P return `FM-E020`.
- **AC3** (R8, R9; maintainer decisions of 2026-12-28, R36 items 6 to 8) — The number of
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
| instalment | rata | Directive 2014/17/EU, Annex II Part B, ESIS Section 6 "Amount of each instalment" and Section 7 "amount of the instalment": https://www.legislation.gov.uk/eudr/2014/17/annex/II/part/B ; Banca d'Italia, guide "Comprare una casa: il mutuo ipotecario in parole semplici" (glossary, "Rata"): https://www.bancaditalia.it/PUBBLICAZIONI/GUIDE-BI/GUIDA-MUTUO/INDEX.HTML |
| interest portion | quota interessi | ESIS Section 7, "interest to be paid per instalment" (link above); Banca d'Italia guide (link above): "quota interessi, cioè l'interesse maturato" |
| principal portion | quota capitale | ESIS Section 7, "capital repaid per instalment"; Banca d'Italia guide: "quota capitale, cioè l'importo del finanziamento restituito" |
| outstanding balance | debito residuo | ESIS Section 7, "outstanding capital after each instalment"; Delegated Regulation (EU) 2020/1224 RREL30 "Current Principal Balance": https://www.legislation.gov.uk/eur/2020/1224/pdfs/eur_20201224_adopted_en.pdf ; Corte di Cassazione, abstract 31 January 2023, "la quota interessi è calcolata sul debito residuo": https://www.cortedicassazione.it/resources/cms/documents/Abstract_Intervento_31_gennaio_2023.pdf |
| amortisation schedule | piano di ammortamento | ESIS Section 7, "amortisation table"; Banca d'Italia guide: "Il piano di ammortamento è il progetto di restituzione del debito" |
| amortisation type | tipo di ammortamento | Regulation (EU) 2016/867 (AnaCredit), Annex IV, "Amortisation type": https://www.legislation.gov.uk/eur/2016/867/adopted/data.htm |
| French (constant instalment) | ammortamento alla francese (a rata costante) | Regulation (EU) 2016/867 Annex IV: "the total amount — principal plus interest — repaid in each instalment is the same"; Corte di Cassazione, convegno 31 January 2024, "rata costante": https://www.cortedicassazione.it/resources/cms/documents/2024_01_31_Convegno_31_gennaio_2024_Brochure.pdf |
| fixed amortisation schedule (constant principal portion) | ammortamento all'italiana (a quota capitale costante) | Regulation (EU) 2016/867 Annex IV: "the principal amount repaid in each instalment is the same"; World Bank, "Level Repayment: The principal is repaid in equal installments": https://thedocs.worldbank.org/en/doc/b2536913e9f6e0104c4ecab5e42ca96e-0340012021/original/Instructions-IFL-Loan-Choice-Worksheet-EN.pdf ; Corte di Cassazione abstract 2023, "all'italiana con quote capitali costanti" (link above) |
| bullet | bullet (rimborso integrale del capitale con l'ultima rata) | Regulation (EU) 2016/867 Annex IV: "the full principal amount is repaid in the last instalment"; CFA Institute, refresher reading "Fixed-Income Cash Flows and Types": https://www.cfainstitute.org/insights/professional-learning/refresher-readings/2026/fixed-income-cash-flows-and-types |
| principal grace period | preammortamento | Delegated Regulation (EU) 2020/1224 RREL36 "Principal Grace Period End Date" (link above); World Bank: grace period "in which the borrower pays interest on the loan, but makes no principal repayment" (link above); Corte di Cassazione abstract 2023, "interessi di ammortamento e preammortamento" (link above) |
| balloon amount | balloon (capitale rimborsato alla scadenza oltre la rata) | Delegated Regulation (EU) 2020/1224 RREL41 "Balloon Amount": "principal repayment to be paid at the maturity date" (link above) |
| borrowing rate | tasso annuo nominale (TAN) | Directive (EU) 2023/2225 Art. 3(8), "the interest rate expressed as a fixed or variable percentage applied on an annual basis" (official text: https://eur-lex.europa.eu/eli/dir/2023/2225/oj); Banca d'Italia, "I tassi di interesse bancari. Guida ai dati pubblicati dalla Banca d'Italia" (Metodi e fonti, 3 March 2023), TAN: "il tasso effettivamente concordato tra creditore e debitore, al netto degli oneri aggiuntivi" |
| annual percentage rate of charge (APRC), not computed here | tasso annuo effettivo globale (TAEG) | Directive (EU) 2023/2225 Art. 3(7); Testo unico bancario (Legislative Decree No. 385 of 1 September 1993) art. 121(1)(m), official text: https://www.normattiva.it/uri-res/N2Ls?urn:nir:stato:decreto.legislativo:1993-09-01;385~art121 |
| payment frequency | periodicità della rata | Regulation (EU) 2016/867 Annex IV, "Payment frequency"; Banca d'Italia guide: "la periodicità delle singole rate (mese, trimestre, semestre)" |
| payment in arrears / in advance | rata posticipata / anticipata | SPEC-0002 annuity timing (`ordinary` / `due`) and `i18n/glossary.yaml` (rendita posticipata / anticipata) |
| number of instalments | numero delle rate | Directive 2008/48/EC Art. 5(1)(h), "the amount, number and frequency of payments": https://www.legislation.gov.uk/eudr/2008/48/chapter/II/data.pdf |
| future value | valore futuro (montante) | CFA Institute curriculum, time value of money (term in common use; accepted by the maintainer, decision 6) |

Notes on the sources: the quotations from Directive (EU) 2023/2225 and from the Testo unico
bancario were read on 2026-11-08 in third-party copies of the two texts; the citations point to
the official publications (EUR-Lex and Normattiva), which are the texts that count. The Banca
d'Italia mortgage guide was read in a copy of its text
(https://www.fpcgil.it/wp-content/uploads/2021/06/COMPRARE-UNA-CASA-IL-MUTUO-IPOTECARIO-IN-PAROLE-SEMPLICI.pdf)
because the official PDF could not be retrieved in this session; the Banca d'Italia rate guide
was read in a copy at
https://www.dirittobancario.it/wp-content/uploads/2023/03/I-tassi-di-interesse-Guida-Banca-dItalia.pdf.
Requirement: before the methodology pages and the Italian edition are published, every
quotation from Banca d'Italia texts SHALL be checked on the official files published at
bancaditalia.it, and the citations SHALL point to those files, not to copies.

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
checked on the official files.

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
| Rounding applies to | `constant_amount` (instalment of `french`, principal portion of `fixed_amortisation_schedule`); `every_amount` (also the interest portion of each period, and the amounts derived from it) | `constant_amount` when `rounding` is given, listed in `meta.defaults_applied`; nothing when `rounding` is absent | R19 and decision 9 (default); issue #498, Italian bank practice (to verify, Sources) |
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
| Italian bank practice: interest of each period rounded to the cent, residual in the last instalment | statement of issue #498 | R24, R25, convention "Rounding applies to" | to verify: no published text read; a published bank amortisation table (AC17) or a Banca d'Italia or ABI text is needed before the methodology page states it as practice (Interfaces, "Public page") |
| Published Italian bank amortisation table | to be selected (AC17) | AC17 structure | to verify |
| Council Regulation (EC) No 1103/97, Article 5 | rounding of monetary amounts to the nearest cent after conversion into the euro, a half rounded up | context for `half_up` as the euro cent rule (conversion amounts only; not a rule on interest) | to verify |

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
   the practice stays a source to verify (Interfaces, "Public page"; Sources).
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

- **AC31** (R36) — `crates/fairmark-core/tests/mutants_loans.rs`, expected values from Python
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
  6. (maintainer decisions of 2026-12-28, replacing the bound of their first wording) THE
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
  7. The box. e_A is one unit of the last nonzero decimal place of the instalment value, the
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
