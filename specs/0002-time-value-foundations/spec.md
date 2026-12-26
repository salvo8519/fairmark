# SPEC-0002 — Time value foundations: dates, day counts, rates and discounting

| | |
| --- | --- |
| Status | Implementing — approved by maintainer instruction of 2026-11-07 (published market standards only) |
| Milestone | M1 |
| Owner | @salvo8519 |
| Formula basis | Market definitions of day counts (ISDA 2006 §4.16) and spreadsheet functions (ECMA-376: XNPV, XIRR, MIRR); closed forms for annuities and rate conversion; cross-checked against widely used implementations |
| Related | ADR 0002, ADR 0008; SPEC-0001, SPEC-0003, SPEC-0004 build on it |

## Problem
Every valuation method discounts flows in time. Analysts need dated flows (closings,
distributions), periodic plans, rates that change over time and explicit conventions. Today
the engine handles only periodic flows at a single rate. Errors in day counts or compounding
are silent in spreadsheets and invisible when an LLM computes them.

## Scope
**In scope:** calendar dates; year fractions under ISDA day counts; compounding conventions and
rate conversion (including real and nominal rates); present value of periodic flows with a
constant or time-varying rate and end, mid or beginning-of-period timing; XNPV and XIRR for
dated flows; MIRR; level and growing annuities and perpetuities; uniqueness check for IRR-type
solutions.

**Out of scope:** business-day calendars and date rolling; coupon schedules; Actual/Actual
(ICMA) which needs a coupon schedule; yield curves from market instruments (bootstrapping).

## User stories
- As an analyst, I want to discount dated flows from a valuation date with the day count I
  choose, so that a mid-year closing is valued correctly.
- As an analyst, I want a different discount rate for each year, so that the cost of capital
  can change over the plan.
- As an analyst, I want XNPV, XIRR and MIRR that match the spreadsheet standard, so that I can
  reconcile with existing models.
- As an AI agent, I want the engine to refuse an IRR when several rates are valid, so that I
  never report an arbitrary one.

## Requirements (EARS)
- **R1** — THE ENGINE SHALL accept calendar dates as ISO 8601 `YYYY-MM-DD` strings from
  1900-01-01 to 2199-12-31; IF a date is malformed, impossible or out of range, THEN it SHALL
  return `FM-E009`.
- **R2** — WHEN given two dates and a day count (Actual/365 Fixed, Actual/360, Actual/Actual
  ISDA, 30/360 Bond Basis, 30E/360), THE ENGINE SHALL return the year fraction as defined in the
  2006 ISDA Definitions §4.16, with the day numerator and denominator in `explain`.
- **R3** — WHEN given a rate and its compounding (annual, semi-annual, quarterly, monthly,
  continuous) and a target compounding, THE ENGINE SHALL return the equivalent rate (same growth
  over one year).
- **R4** — WHEN given a nominal rate and an inflation rate, THE ENGINE SHALL return the real rate
  by the exact Fisher relation (1 + n) = (1 + r)(1 + π), and the inverse.
- **R5** — WHEN given periodic cash flows for periods 1..n, either one rate or one rate per
  period, and a timing (end, mid, beginning of period), THE ENGINE SHALL return each discount
  factor, each present value and their sum, where the discount factor of period k is the product
  of (1 + r_i)^-1 for i ≤ k, adjusted by half a period (mid) or one period (beginning) of r_k.
- **R6** — WHEN given dated cash flows, a rate, a day count and a compounding, THE ENGINE SHALL
  return XNPV at the valuation date; IF no valuation date is given, THEN the earliest flow date
  SHALL be used and reported (ECMA-376 convention).
- **R7** — IF a dated cash flow precedes the valuation date, THEN THE ENGINE SHALL return
  `FM-E010`.
- **R8** — WHEN asked for XIRR, THE ENGINE SHALL find the annual rate at which XNPV is zero with
  the same deterministic solver as IRR, and report solver, iterations and tolerance.
- **R9** — WHEN asked for IRR or XIRR, THE ENGINE SHALL scan a fixed, documented grid of
  effective rates in [-0.99, 10] and compare the roots found with the sign changes of the flows
  (Descartes' rule of signs); IF more than one root is found, or the parity shows that another
  rate exists, or no root is isolated while the flows change sign more than once, THEN it SHALL
  return `FM-E011` and never pick one; otherwise it SHALL report whether uniqueness is proven
  (`uniqueness_verified`).
- **R10** — WHEN given periodic flows, a finance rate and a reinvestment rate, THE ENGINE SHALL
  return MIRR as defined in ECMA-376; IF the flows have no positive or no negative value, THEN
  it SHALL return `FM-E006`.
- **R11** — WHEN given a payment, a rate, a number of periods, an optional growth rate and a
  timing (ordinary or due), THE ENGINE SHALL return the present value of the annuity and its
  factor, including the limit case rate = growth.
- **R12** — WHEN given a first payment, a rate, an optional growth and a timing, THE ENGINE SHALL
  return the present value of the perpetuity; IF growth ≥ rate, THEN it SHALL return `FM-E004`.
- **R13** — Every result SHALL list in `explain.conventions` the day count, compounding, timing
  and any default applied.

## Conventions and parameters
| Convention | Options | Default | Source |
| --- | --- | --- | --- |
| Day count (dated flows) | act_365_fixed, act_360, act_act_isda, thirty_360, thirty_e_360 | act_365_fixed for XNPV and XIRR; required elsewhere | ECMA-376; ISDA 2006 §4.16 |
| Compounding | annual, semi_annual, quarterly, monthly, continuous | annual for XNPV and XIRR | ECMA-376 |
| Valuation date (XNPV) | any date ≤ first flow | earliest flow date | ECMA-376 |
| Periodic timing | end_of_period, mid_period, beginning_of_period | required | practice varies |
| Annuity timing | ordinary (end), due (beginning) | required | textbook |
| IRR grid | -0.99, -0.95, -0.90 to 1.00 step 0.05, 1.25 to 10 step 0.25 | fixed | ADR 0008 |

## Acceptance criteria
- **AC1** (R1) — Malformed, impossible (2023-02-29) and out-of-range dates return `FM-E009`.
- **AC2** (R2) — ISDA 1998 example (2003-11-01 to 2004-05-01, Actual/Actual ISDA) gives
  61/365 + 121/366; 30/360 and 30E/360 end-of-month cases match the §4.16 rules; Actual/365F and
  Actual/360 match the day count over a leap year.
- **AC3** (R3, R4) — Conversions round-trip within 1e-20 and match the 50-digit reference.
- **AC4** (R5) — With a constant rate, present values equal `tvm.npv` shifted by one period;
  with a curve, they match the reference; mid and beginning timings match the reference.
- **AC5** (R6) — ECMA-376 XNPV example (rate 9%, five flows 2008-01-01 to 2009-04-01) gives
  2086.65 (published to two decimals).
- **AC6** (R7) — A flow dated before the valuation date returns `FM-E010`.
- **AC7** (R8) — ECMA-376 XIRR example gives 0.373362535 (published to nine decimals).
- **AC8** (R9) — Flows -100, 230, -132 (roots at 10% and 20%) return `FM-E011` for IRR.
- **AC9** (R10) — ECMA-376 MIRR examples give 0.126094, -0.048045 and 0.134759.
- **AC10** (R11, R12) — Annuity and perpetuity values match the closed forms in the 50-digit
  reference, including rate = growth and the due timing; growth ≥ rate returns `FM-E004`.
- **AC11** (R13) — Every new method reports its conventions (unit test per method).

## Interfaces
- New method ids: `dates.year_fraction`, `rates.convert`, `rates.real_nominal`,
  `tvm.present_value`, `tvm.xnpv`, `tvm.xirr`, `tvm.mirr`, `tvm.annuity`, `tvm.perpetuity`.
- `tvm.irr`: method version 2 (uniqueness rule, output `uniqueness_verified`, error `FM-E011`).
- `tvm.npv` and `dcf.fcff`: method version 2. Discount factors are computed from the reciprocal
  of the base: full relative precision at negative rates, and very long horizons underflow to
  zero instead of failing with `FM-E008`. Golden values unchanged; only the last digits of
  results at negative rates change. Requires the maintainer's approval (numerical change).
- New error codes: `FM-E009` invalid date, `FM-E010` flow before valuation date, `FM-E011`
  several rates solve the equation, `FM-E012` internal error (a defect, never an input problem).

## Open questions
- None: every convention above is a published market standard or an explicit input.

## Decisions (maintainer, 2026-11-08)
- [x] **Guess domain (issue #190).** `tvm.irr` and `tvm.xirr` refuse a `guess` outside the
      domain of the rate, 1 + guess / m ≤ 0 with m the compounding periods a year of the rate
      (m = 1 for `tvm.irr`; no bound with continuous compounding), with `FM-E003` naming
      `/guess` and the rule, before any iteration. Earlier versions ignored such a guess. A
      contract change, so new method versions: `tvm.irr` version 3, `tvm.xirr` version 2.
      Results for a guess inside the domain are unchanged.

## Amendment of 2026-12-24 — One name for the solver of the IRR (issue #553)

Approved by the maintainer on 2026-12-24 (issue #553): an output correction of available
methods, with new method versions.

### Problem
`tvm.irr` and `tvm.xirr` report `solver` as free text, `newton`, `bisection` or
"grid (exact root)". `dcf.fcff` and `dcf.fcfe` report the same solver, the one function
`tvm::solve_rate`, as the enumeration `IrrSolver` with the value `grid_exact_root` (SPEC-0001
R48). One solver has two names (constitution IX), and a client of `tvm.irr` cannot read the
values from the schema.

### Requirements (EARS)
- **R14** (R8, R9; ADR 0014 G8) — THE ENGINE SHALL report the solver of `tvm.irr` and `tvm.xirr`
  as the enumeration `IrrSolver`, with the values `newton`, `bisection` and `grid_exact_root`
  (the last renaming the text "grid (exact root)"), each value documented. It is one type,
  defined once beside the rate solver (`tvm.rs`), used by `tvm.irr`, `tvm.xirr`, `dcf.fcff` and
  `dcf.fcfe`; the explain step of the rate writes the same value. Values may be added later,
  never renamed (G8).

### Acceptance criteria (continued)
- **AC12** (R14) — The output schemas of `tvm.irr`, `tvm.xirr`, `dcf.fcff` and `dcf.fcfe` resolve
  `solver` to the same enumeration `newton`, `bisection`, `grid_exact_root`; flows -1, 2 give
  `solver` `grid_exact_root` with `tvm.irr`, and the step "Internal rate of return" reads
  "grid_exact_root, 0 iterations".

### Golden cases on `main`
No golden file changes: no golden case expects the text "grid (exact root)";
`tvm.xirr/monthly-rate-below-minus-one.yaml` expects `newton`, unchanged.

### Interfaces (changes)
- `tvm.irr` 5 → 6 and `tvm.xirr` 4 → 5: the output field `solver` is retyped from a string to
  an enumeration and one value is renamed (a breaking output change, G8). No computed number
  changes. The earlier snapshots are not edited.
- `dcf.fcff` version 6 and `dcf.fcfe` version 4, unreleased, keep their versions: the type is
  the same; only its description and the text of the explain step of the IRR of the
  acquisition, "grid_exact_root" instead of "grid (exact root)", change.
- The analyses that evaluate `tvm.irr` or `tvm.xirr` report the new versions in their
  conventions; their own versions do not change.

## Amendment of 2026-12-26 — Exact perpetuity, Fisher relation and netting of XIRR (issue #561)

Status: **Approved by the maintainer on 2026-12-25 and 2026-12-26** (issue #561). The text above
stays Approved. Tier: numerical change. Commit scope: `core`.

The rule, as decided by the maintainer on 2026-12-25 (ADR 0019 decision 8 and the totals rule
of SPEC-0001 Decision 34): every closed formula is computed exactly and rounded once, and every
total that the explain shows line by line is the exact sum of the values shown on its lines,
rounded once, half to even, through the shared implementation (`num::total`,
`wide::Exact::sum`, `num::once`, `rates::pow`), never a new one. A step of one decimal operation
on the values it writes is already rounded once (the addition, subtraction, multiplication and
division of `Decimal` are correctly rounded: `crates/fairmark-core/tests/wide.rs`); a chain of
operations is computed exactly. Each step can be recomputed from what it writes.

### Problem
`tvm.perpetuity` computed r − g, and 1 + r for a perpetuity due, as decimals before the division
and the product; `rates.real_nominal` rounded 1 + r, 1 + i and the quotient or the product
before subtracting 1; `tvm.xirr` netted the flows of one time one addition at a time, so that
10^28 + 0.4 − 10^28 netted to 0 and the request was refused with `FM-E006` although the flows
change sign.

### Requirements (EARS)
- **R15** — THE ENGINE SHALL compute the present value of `tvm.perpetuity`, P / (r − g), and of
  a perpetuity due, PV × (1 + r), and the rate of `rates.real_nominal`, (1 + r) / (1 + i) − 1 or
  (1 + r) × (1 + i) − 1, each exactly from the values its step writes and rounded once, and name
  them in `explain.conventions`.
- **R16** — THE ENGINE SHALL net the flows of `tvm.xirr` that fall at the same time exactly and
  decide the sign of each net amount on its exact value before counting the sign changes
  (maintainer decision of 2026-12-26); `FM-E008` only when a net amount, not a partial sum,
  exceeds the decimal range. A convention says so.

### Acceptance criteria (continued)
- **AC13** (R15) — `crates/fairmark-core/tests/exact_values.rs`, expected values from Python
  `fractions`: a perpetuity of 99009.097346 at 9.68852699735342935584 growing at
  0.6547870483613493369278396455 is 10959.923343492605820372019842 (version 2: …843); the real
  rate of 7.2870456175349983901442394065 at an inflation of 4.088609 is
  0.6285483159611985102695529184 (version 2: …183).
- **AC14** (R16) — The flows −1, then 10^28, 0.4 and −10^28 on one date are not refused with
  `FM-E006` (version 5 refused them).

### Interfaces (changes)
`tvm.perpetuity` 2 → 3, `rates.real_nominal` 2 → 3, `tvm.xirr` 5 → 6. No input or output field
changes. No golden case changes. `tvm.npv`, `tvm.xnpv`, `tvm.present_value` and the capital
budgeting indicators follow the totals rule in pull request #557.
