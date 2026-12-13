# SPEC-0015 — Rate domains without rounding, one present value function, range of intermediate values

| | |
| --- | --- |
| Status | Approved — maintainer decisions of 2026-12-09, whole spec approved on 2026-12-13; amended the same day after task T1 (decisions D5 to D8 and the corrections marked "corrected after T1") |
| Milestone | M1 · Numerical core (#175, #189, #217); #302 belongs to M3 · Release readiness for v0.1 |
| Owner | @salvo8519 |
| Formula basis | No new formula. The present value of an amount is the amount divided by its compounding factor, $CF / (1 + r)^t$ (the ECMA-376 NPV and XNPV definitions); the annuity and future value closed forms of SPEC-0002 R11 and SPEC-0009. Cross-checked against the 50-digit references `scripts/reference_time.py`, `scripts/reference_npv_irr.py`, `scripts/reference_loans.py`, `scripts/reference_tv.py` and `scripts/reference_dcf.py`, and against closed forms written out in each golden file. |
| Related | Issues #217, #175, #302, #189 (in scope); #203 (guess domain, the direct comparison), #298 (the audit that found #302), #110 and #197 (DCF division and its audit); ADR 0002, ADR 0008, ADR 0014 G2, G5 and G8, ADR 0018; SPEC-0001, SPEC-0002, SPEC-0006, SPEC-0009, SPEC-0012 R5, SPEC-0014 R3 and R30 |
| Commit scope | Existing scopes: `rates`, `tvm`, `tv`, `loans`, `dcf`, `ratios`, `specs`. No new scope. |

## Problem
Four open issues touch the same building blocks of the time value of money: the domain check of a
compounded rate (`rates::period_base`), the rate solver (`tvm::newton`), the present value of an
amount (`tvm::discount_factor`, `rates::inverse_pow`, `tvm::period_discount_factors` and the
division of the DCF engine), and the powers of the annuity factor and of the future value. Fixed one
at a time, several methods would move two versions and the golden cases would be reviewed twice. As
for SPEC-0014, they are collected in one spec: one version per affected method, one numerical audit.
The maintainer approved this path for #302 on 2026-11-09: short spec, tests from a 50-digit decimal
reference, version bumps, numerical audit.

What the issues report, with the code of `main` (2026-12-09):

- **#217, domain decided on a rounded number.** Follow-up of PR #203. `rates::period_base` computes
  $1 + r/m$ with a rounded division and refuses the rate when the result is $\le 0$. `rates.convert`,
  `tvm.xnpv` and `loans.*` can therefore refuse a rate just above $-m$, with an `FM-E003` message
  saying that the rate must be greater than $-m$, which it is. #203 compares the guess with its
  bound directly; the rate check does not.
- **#217, domain of the solver.** The Newton step check rejects any iterate at or below $-1$
  whatever the compounding. For `tvm.xirr` with $m > 1$ the domain is $r > -m$, and with continuous
  compounding it has no bound: iterates in $(-m, -1]$ are wrongly rejected. The solver falls back to
  bisection when the root is bracketed, and returns `FM-E005` when it is not. The issue states: if
  results change for a valid input, it is a numerical change with a new version.
- **#175, present values rounded twice.** `tvm.present_value` multiplies each flow by a discount
  factor stored with at most 28 decimal places, which loses digits at long horizons (relative error
  about $10^{-27}$ at 50 periods, $9 \times 10^{-17}$ at 300 periods at 10%). A comment from the
  audit of #197 widens it: `tvm.npv` and every user of `tvm::discount_factor`, `npv_raw` of the IRR
  solver included, multiply by a rounded discount factor, so each present value is rounded twice
  (flows 0, 120, 135, 150, 160, 170 at 15%: `tvm.npv` is 1.23 units of the last place off, about
  $10^{-26}$; the DCF 0.23). With a negative rate the error is systematic: `rates::inverse_pow`
  rounds the reciprocal of a base below 1 once and raises it to the power $t$, so the relative error
  grows by about $t \times 3.6 \times 10^{-29}$, always with the same sign (at $-2\%$ over 5 periods
  `tvm.npv` is 8 units of the last place off). The DCF divides by the compounding factor and is
  correctly rounded while that factor is exact (up to about 14 periods at 15%); at longer horizons it
  also loses digits. The remedy asked for: divide by the compounding factor instead of multiplying by
  a rounded inverse, in one shared function.
- **#302, edge cases of the #298 audit.** None changes a golden case; all need extreme inputs.
  1. Continuous compounding: `rates::discount_factor` returns `FM-E008` (exponential) when $r t$ is
     large, while the true value is about 0 (`tvm.xnpv`, continuous, rate 10, flows from 1900 to
     2199). Annual compounding on the same data returns 0.
  2. Intermediate overflow: `tvm.future_value` returns `FM-E008` (multiplication) when the result is
     in range (payment $10^{-6}$, $r = 0.01$, $n$ from 6,544 to 6,686, value about $2 \times
     10^{24}$). `tvm.annuity` and `tvm.future_value` return `FM-E008` (power) for $1.9458^{100}$,
     about $4.5 \times 10^{28}$, below the maximum of about $7.9 \times 10^{28}$.
     Corrected after T1, 2026-12-13: $1.9458^{100}$ is about $8.12 \times 10^{28}$, above the
     maximum of about $7.92 \times 10^{28}$, so this `FM-E008` is a true result beyond the
     range (R13, R14) and not a defect of the power. The overflow of the product above stands.
  3. Precision: with a negative rate and a small $(1 + r)^n$ the future value loses digits
     (`tvm.future_value`, $r = -0.4673$, $n = 53$: difference $2.5 \times 10^{-13}$; `tvm.annuity`
     due, $r = -0.8529$, $n = 20$: difference $3.2 \times 10^{-10}$). `tv.limited_horizon` with
     $\lvert r - g \rvert$ just above $10^{-9}$ has a relative error of about $1.2 \times 10^{-20}$,
     against the $10^{-22}$ stated on its methodology page.
  4. `tv.limited_horizon` with $r = 0.01$ and $n = 6600$: the power inside the annuity factor is
     $10^{-28}$ while the step "Discount factor from N + n to N" shows 0, one unit of the last place
     apart for the same quantity. Corrected after T1, 2026-12-13: $1.01^{-6600}$ is about
     $3.0 \times 10^{-29}$, so 0 is the correctly rounded value and the $10^{-28}$ inside the
     annuity factor is the one that is a unit off.
- **#189, overflow of the annuity growth factor.** At extreme periods or rates the growth factor of
  `tvm.annuity` leaves the decimal range. Expected by the issue: a typed error naming the field and
  the limit, never a panic or a silent result. Today the error is `FM-E008` without a pointer, and it
  also hides the present value, which is finite (a payment of 100 at 5% fails above 1,208 periods;
  the follow-up recorded in the plan of SPEC-0002). How the result is reported when only the future
  value exceeds the range is decision D1.

## Scope
**In scope:** the four issues; one shared present value function used by every present value of the
core; one version bump per method whose results or output contract change for some valid input; the
golden cases and acceptance tests of every requirement.

**Out of scope:**
- `tvm.mirr` and `tvm.perpetuity`: MIRR already divides by an exact integer power, and the
  perpetuity has no power. They keep their versions unless the plan routes them through the shared
  function with a change of result (then they are added here first).
- `dcf.free_cash_flows`, `series.project`, `coc.*`, `ratios.*` other than `ratios.debt_service`: no
  discounting.
- `analysis.*`: they run methods by id and keep their versions (decision D4).
- New capital budgeting indicators (#222).

## User stories
- As an analyst, I want a rate that satisfies the stated rule to be accepted, and an error to state
  the true cause, so that I do not chase a rate that is already valid.
- As an analyst discounting a long concession, or at a negative rate, I want every present value to
  be correctly rounded, so that totals do not drift with the horizon or the sign of the rate.
- As an analyst, I want the same quantity to show the same value in every step of the explain, so
  that the audit trail reconciles.
- As an analyst, I want a result that fits the decimal range to be returned even when an intermediate
  power does not, and a result that does not fit to be refused with the field and the limit named.
- As an AI agent, I want every refusal to name the input to change, so that I can correct the call.

## Requirements (EARS)

### A. Rate domains without rounding (#217)
- **R1** — WHEN the engine checks the domain of a rate with $m$ compounding periods a year, THE
  ENGINE SHALL decide it by the direct comparison $r > -m$ on the rate as read, as #203 does for the
  guess, never on a rounded $1 + r/m$. This applies to every check that uses the base of a
  compounded rate: `rates.convert`, `tvm.xnpv`, `tvm.xirr` and the rate form (a) of `loans.*`.
- **R2** — IF a rate satisfies $r > -m$ but its base $1 + r/m$ is not representable as a positive
  decimal (it lies within about $m \times 10^{-28}$ of $-m$), THEN THE ENGINE SHALL return `FM-E008`
  at the rate's pointer, with a message stating that the base falls below the decimal precision,
  and SHALL NOT return `FM-E003`. This changes the error report only and moves no method version by
  itself (SPEC-0014 R3 precedent).
- **R3** — WHEN the rate solver iterates, THE ENGINE SHALL accept an iterate if and only if it lies
  in the domain of the rate being solved, compared directly: $r > -1$ for `tvm.irr`, $r > -m$ for
  `tvm.xirr` with $m$ periods a year, no bound with continuous compounding. The grid, the tolerance,
  the iteration cap and the uniqueness rule stay as in SPEC-0002 R9.
- **R4** — IF the growth over one year of the rate given to a conversion is 0 as a decimal,
  because it rounds to 0 (a continuous rate of $-66$, growth about $2.2 \times 10^{-29}$) or
  because it is too small for the exponential to be evaluated (a continuous rate of $-100$),
  THEN THE ENGINE SHALL return `FM-E008` at the pointer of the given rate, with `reason` `range`
  and a message naming the precision limit, for every target compounding and for both causes
  alike. It SHALL NOT return the boundary rate of the target domain (decision D3) and SHALL NOT
  return `FM-E012` (the loan methods today, at $-66$). A growth that is $10^{-28}$ or more as a
  decimal is valid and is converted (a continuous rate of $-65$). Rewritten after T1,
  2026-12-13: the earlier sentence, "cannot represent its result in the target domain because
  the growth over one year is below the decimal precision (it rounds to 0)", read two ways at
  $-65$ (exact growth below $10^{-28}$, decimal growth exactly $10^{-28}$) and at $-100$ (the
  exponential fails before any rounding).

### B. One present value function (#175, #302 items 1 and 4)
- **R5** — THE ENGINE SHALL compute every present value of an amount in one shared function of
  `fairmark-core`, which divides the amount by its compounding factor: $(1 + r)^t$ for a periodic
  rate, the product of the period factors $\prod_{i \le k} (1 + r_i)$ for a curve (times
  $(1 + r_k)^{0.5}$ at mid period), $(1 + r/m)^{m t}$ or $e^{r t}$ for a rate with a compounding. No
  method SHALL multiply an amount by a rounded discount factor or compute its own division. Users:
  `tvm.npv`, `tvm.present_value`, `tvm.xnpv`, the solver functions of `tvm.irr` and `tvm.xirr`, the
  DCF engine (`dcf.fcff`, `dcf.fcfe`), the present value of CFADS in `ratios.debt_service`, the
  present value of the balloon in `loans.instalment` and `loans.amortisation_schedule`, and the
  residual value of `tv.limited_horizon`.
- **R6** — THE shared function SHALL return every present value within
  $\max(10^{-24} \lvert PV \rvert,\ 10^{-28})$ of the exact value, for every rate in its domain
  (negative rates included, with no error that grows with $t$ in one direction) and every horizon the
  method accepts, measured against the 50-digit reference. WHEN the compounding factor exceeds the
  decimal range, the function SHALL still meet this bound (for example by dividing in steps).
  For fractional times (`tvm.xnpv`, `tvm.xirr`, mid-period timing) and continuous compounding,
  whose factors come from series approximations, the bound is the one measured by task T4, and
  the methodology pages SHALL state it (decision D8).
- **R7** — WHEN the exact present value is below the decimal precision, THE ENGINE SHALL return 0,
  its limit, and add an explain step that says so. This includes continuous compounding with a large
  $r t$ (#302 item 1): the value is about 0, never `FM-E008`, as with annual compounding on the same
  data.
- **R8** — THE ENGINE SHALL report every discount factor it outputs or shows in the explain within
  one unit of the last representable digit of the value (decision D7; the 28th decimal place for
  a factor below 1), and SHALL compute a quantity used in two
  places once, so that both places show the same number. In `tv.limited_horizon`, $(1 + r)^{-n}$
  inside the annuity factor (growth 0) and the step "Discount factor from N + n to N" SHALL be equal
  (#302 item 4).
- **R9** — THE explain step of each present value SHALL show the division actually performed, with
  the numbers substituted, for example `1000000 / (1 + 0.05)^1000`.
- **R10** — WHEN `tvm.irr` and `tvm.xirr` evaluate the present value function of the solver, THE
  ENGINE SHALL use the shared function of R5, so that `npv_at_irr` equals the `npv` of `tvm.npv` at
  the returned rate, and `xnpv_at_xirr` the `xnpv` of `tvm.xnpv` with the same flows, day count and
  compounding, exactly.

### C. Intermediate values and precision of annuities and future values (#302 items 2 and 3)
- **R11** — THE ENGINE SHALL return a result of `tvm.annuity`, `tvm.future_value` and
  `tv.limited_horizon` whenever its output values fit the decimal range, even when an intermediate
  power or product does not ($(1 + r)^n$, $((1 + g)/(1 + r))^n$, payment × growth factor). For
  example: `tvm.future_value` with payment $10^{-6}$, $r = 0.01$ and $n$ from 6,544 to 6,686 returns
  its value (about $2 \times 10^{24}$); $1.93^{100}$, about $3.60 \times 10^{28}$, is computed
  (corrected after T1, 2026-12-13: the earlier example, $1.9458^{100}$, exceeds the range).
- **R12** — THE ENGINE SHALL compute the outputs of `tvm.annuity`, `tvm.future_value` and
  `tv.limited_horizon` within $\max(10^{-22} \lvert v \rvert,\ 10^{-28})$ of the exact value for
  every rate and growth in their domains: negative rates with a small $(1 + r)^n$ (#302 item 3:
  $r = -0.4673$, $n = 53$; due, $r = -0.8529$, $n = 20$) and $\lvert r - g \rvert$ just above the
  threshold of the direct sum included. The methodology pages SHALL state the bound measured.

### D. Results beyond the decimal range (#189)
- **R13** — IF an output value of `tvm.annuity`, `tvm.future_value` or `tv.limited_horizon` exceeds
  the decimal range, THEN THE ENGINE SHALL return `FM-E008` with `reason` `range`, `pointer`
  `/periods`, the other inputs that set the size (`/rate`, `/growth`, `/payment`,
  `/present_value`, `/flow`, as the method has them) in `pointers`, the limit (about
  $7.9 \times 10^{28}$) in `expected`, and a fix that names them. Never a panic, never a silent
  value. This rule applies to the headline outputs (decision D1): an output that can be left out is
  reported by R14 instead. An error report change only: it moves no version by itself.
- **R14** — WHEN the future value of `tvm.annuity` exceeds the decimal range while `present_value`
  and `factor` fit, THE ENGINE SHALL return them, return `future_value` as `null`, list
  `/value/future_value` in `diagnostics.not_computed` with the reason code `out_of_range` (decision
  D2), a reason that names the limit (about $7.9 \times 10^{28}$), and the JSON pointers of the
  inputs that set the size (`/periods`, `/rate`, `/payment`) in a dedicated field of the entry,
  `inputs_to_change_pointers` (decision D6). `missing_any_of` and `permitted` of that entry are
  empty: no input is missing and no choice is asked. The field is written only on an entry whose
  reason code is `out_of_range`; an entry of another reason code does not carry the key. THE
  ENGINE SHALL also add one line to `explain.conventions` saying which output was left out and
  why. The event SHALL be explicit enough for an agent to explain it to the user and for the
  analyst to act on it (decision D1).

### E. Versions
- **R15** — Every method whose results or output contract change for some valid input under this
  spec SHALL move exactly one version, which carries every change of this spec for the method.
  A method that returns the result of a method moved by this spec and pins its version moves
  with it: `tv.compare`, which runs `tv.limited_horizon` (decision D5). Earlier schema snapshots
  SHALL NOT be edited.

## Version table

A method bumps when its computed numbers can change for some valid input (rule stated by #217),
whether or not an existing golden case moves.

| Method | Now | Next | Why | Kind |
| --- | --- | --- | --- | --- |
| `tvm.npv` | 3 | 4 | R5, R6 (division, negative rates) | numerical |
| `tvm.present_value` | 2 | 3 | R5, R6, R8, R9 | numerical |
| `tvm.xnpv` | 2 | 3 | R5 to R9 (continuous underflow returns 0, #302 item 1) | numerical |
| `tvm.irr` | 4 | 5 | R10: the solver function changes, so `npv_at_irr` and possibly the last digits of `irr` | numerical |
| `tvm.xirr` | 3 | 4 | R3 (iterates in $(-m, -1]$ accepted: `solver`, `iterations` and some results change, a rate instead of `FM-E005`), R10 | numerical |
| `tvm.annuity` | 2 | 3 | R11, R12, R14 (`future_value` nullable, breaking output, ADR 0014 G8; decision D1) | numerical; breaking output |
| `tvm.future_value` | 2 | 3 | R11, R12 | numerical |
| `tv.limited_horizon` | 2 | 3 | R5 (residual value), R8, R11, R12 | numerical |
| `tv.compare` | 3 | 4 | R15: it runs `tv.limited_horizon` and pins its version (decision D5) | numerical |
| `dcf.fcff` | 4 | 5 | R5, R6: the engine uses the shared function; last digits change at long horizons and negative rates | numerical |
| `dcf.fcfe` | 2 | 3 | as `dcf.fcff` | numerical |
| `ratios.debt_service` | 4 | 5 | R5: present value of CFADS by division | numerical |
| `loans.instalment` | 2 | 3 | R5 (present value of the balloon), R12 (annuity factor at negative rates) | numerical |
| `loans.amortisation_schedule` | 2 | 3 | as `loans.instalment` (same level instalment) | numerical |
| `loans.number_of_instalments` | 2 | 2 | R1, R2, R4 only: error report | none |
| `rates.convert` | 2 | 3 | R4: a boundary rate becomes an error (decision D3) | contract |
| `tvm.mirr`, `tvm.perpetuity`, `rates.real_nominal` | 2 | 2 | no change (see Scope) | none |

Fifteen methods move one version each, `rates.convert` (decision D3) and `tv.compare` (decision
D5) included. The plan confirms each row
from the call graph of the shared function, `tvm::newton`, `rates::period_base` and
`tvm::annuity_factor`, before any code is written.

## Conventions and parameters
| Convention | Options | Default | Source |
| --- | --- | --- | --- |
| Domain of a rate with m periods a year | $r > -m$, compared on the rate as read | the only rule | #203; SPEC-0002 decision on the guess; SPEC-0010 R21 |
| Present value of an amount | amount divided by the compounding factor, in one shared function | the only computation | ECMA-376 NPV and XNPV definitions; SPEC-0001 (numerical audit, finding 1) |
| Value below the decimal precision | 0, its limit, with an explain step | the only reading | ADR 0002; issue #282 |
| Output beyond the decimal range | `FM-E008` naming the inputs and the limit; `future_value` of `tvm.annuity` not computed instead (decision D1) | the only reading | ADR 0014 G2 and G5; SPEC-0012 R5 |

No new input parameter: every convention above is fixed and reported.

## Computability, defaults and checks
Only `tvm.annuity` can gain an output not computed (decision D1).

| Output | Inputs it needs | When an input is missing or the value cannot be held | Checks it takes part in |
| --- | --- | --- | --- |
| `tvm.annuity` `/value/present_value`, `/value/factor` | `payment`, `rate`, `periods`, `timing`; `growth` (documented default 0, already in `meta.defaults_applied`) | a missing required input is `FM-E001`; beyond the decimal range `FM-E008` (R13) | none |
| `tvm.annuity` `/value/future_value` | the present value and $(1 + r)^n$ | beyond the decimal range: `null`, listed in `not_computed` with `out_of_range` and `inputs_to_change_pointers` (R14, decisions D1 and D6); never zero | none |
| every other output of the methods above | unchanged | beyond the decimal range `FM-E008` (R13); below the decimal precision 0 with an explain step (R7) | unchanged |

## Acceptance criteria
- **AC1** (R1) — Unit test on the domain helper with decimals built directly (no reading), for every
  compounding with $m > 1$: a rate within $m \times 10^{-28}$ above $-m$ is never refused with
  `FM-E003`; $-m$ and any rate below it always are. The verdict equals the exact comparison.
- **AC2** (R2) — For such a rate whose base is not representable, `rates.convert`, `tvm.xnpv` and
  `loans.instalment` (form a) return `FM-E008` at `/rate`, with the precision limit in the message.
- **AC3** (R3) — Unit test on the solver: with $m = 12$ an iterate of $-1.5$ is accepted and $-12$
  rejected; with continuous compounding $-20$ is accepted; with $m = 1$, $-1$ is rejected.
- **AC4** (R3) — New golden case `tests/golden/tvm.xirr/monthly-rate-below-minus-one.yaml`: flows
  $-100$ on 2023-01-01 and $+31$ on 2024-01-01 (365 days, Actual/365 Fixed), monthly compounding.
  Expected $12 (0.31^{1/12} - 1) \approx -1.116$, from the closed form written in the file and
  `scripts/reference_time.py` at 50 digits, tolerance $10^{-17}$.
- **AC5** (R4) — `rates.convert` with a continuous rate of $-66$ to monthly, and `loans.instalment`
  with the same rate in form (a) and annual payments, return `FM-E008` at `/rate` with `reason`
  `range` and the texts of decision D3, never `FM-E012` and never a boundary rate. The same two
  inputs with a continuous rate of $-100$ return the same report. With a continuous rate of
  $-65$ `rates.convert` returns a rate: the input is valid for R4. The plan records the outcome
  of each on the code before the change, measured by T1. Corrected after T1, 2026-12-13: the
  earlier text used $-100$ alone; on the code before the change $-100$ fails in the exponential
  and the `FM-E012` of the loans is reached at $-66$.
- **AC6** (R5) — A test fails when any module of `fairmark-core` other than the shared function
  computes a present value: every call site listed in R5 is checked to call it (a unit test per
  method that the explain names the shared formula, plus a search in the review checklist).
- **AC7** (R5, R6) — The cases of #175, from the 50-digit reference, tolerance as R6: flows 0, 120,
  135, 150, 160, 170 at 15% in `tvm.npv` and in `dcf.fcff` (flows only) give the same correctly
  rounded value; `tvm.npv` at $-2\%$ over 5 periods; `tvm.present_value` at 10% over 50 and 300
  periods. New golden files `tvm.npv/rounded-once-15-percent.yaml`,
  `tvm.npv/negative-rate-five-periods.yaml`, `tvm.present_value/long-horizon-300-periods.yaml`.
- **AC8** (R6) — Property test over a seeded sample of rates in $[-0.9, 1]$, horizons from 1 to
  10,000 and amounts from $10^{-6}$ to $10^{12}$: every present value of the shared function meets
  R6 against the 50-digit reference, and the signed errors at a fixed negative rate do not grow with
  $t$. The same test measures fractional times, mid-period timing and continuous compounding
  and records the bound found, which the methodology pages state (decision D8).
- **AC9** (R7) — New golden case `tvm.xnpv/continuous-rate-10-from-1900-to-2199.yaml` (#302 item 1):
  continuous compounding, rate 10, flows from 1900 to 2199. Expected from the 50-digit reference,
  with the far flows at 0 and an explain step stating it; no `FM-E008`. The same data with annual
  compounding gives 0 for the same flows, as today.
- **AC10** (R8) — `tv.limited_horizon` with $r = 0.01$, $n = 6600$ (#302 item 4): the power in the
  annuity factor step and the step "Discount factor from N + n to N" show the same value, 0, the
  correctly rounded value of $1.01^{-6600}$ (about $3.0 \times 10^{-29}$; corrected after T1,
  2026-12-13, with the rule of decision D7).
- **AC11** (R9) — The explain of `tvm.present_value`, `tvm.xnpv` and `tvm.npv` shows each present
  value as a division with the numbers substituted.
- **AC12** (R10) — Property: over the golden inputs of `tvm.irr` and `tvm.xirr`, `npv_at_irr` equals
  `tvm.npv` at the returned rate, and `xnpv_at_xirr` equals `tvm.xnpv` at the returned rate, exactly.
- **AC13** (R11) — New golden cases from the 50-digit reference (#302 item 2):
  `tvm.future_value/small-payment-6600-periods.yaml` (payment $10^{-6}$, $r = 0.01$, $n = 6600$,
  ordinary), and a case of $1.93^{100}$, about $3.60 \times 10^{28}$, in `tvm.future_value`
  (`power-near-the-range.yaml`: present value 1, $r = 0.93$, $n = 100$) and in `tvm.annuity`
  (`future-value-near-the-range.yaml`: payment 1, rate 0.93, 100 periods, ordinary: future value
  about $3.87 \times 10^{28}$); none returns `FM-E008`. Corrected after T1, 2026-12-13: the
  earlier base, 1.9458, gives a power of about $8.12 \times 10^{28}$, beyond the range; its two
  inputs are cases of AC15 and AC16.
- **AC14** (R12) — New golden cases from the 50-digit reference (#302 item 3):
  `tvm.future_value/negative-rate-53-periods.yaml` ($r = -0.4673$, $n = 53$),
  `tvm.annuity/due-negative-rate-20-periods.yaml` ($r = -0.8529$, $n = 20$),
  `tv.limited_horizon/rate-close-to-growth.yaml` ($\lvert r - g \rvert$ just above $10^{-9}$), each
  within R12's bound.
- **AC15** (R13) — An annuity whose present value exceeds the range, and `tvm.future_value` with a
  result beyond the range, return `FM-E008` with `reason` `range`, `pointer` `/periods`, the other
  inputs in `pointers` and the limit in `expected`. One case is `tvm.future_value` with present
  value 1, $r = 0.9458$, $n = 100$ ($1.9458^{100}$, about $8.12 \times 10^{28}$; added after T1,
  2026-12-13).
- **AC16** (R14, decision D1) — New golden case
  `tests/golden/tvm.annuity/long-horizon-future-value-not-computed.yaml`: payment 100, rate 0.05,
  1,300 periods, ordinary. `present_value` from the closed form $100 (1 - 1.05^{-1300}) / 0.05$ at
  50 digits, `future_value` `null`, one `not_computed` entry at `/value/future_value`, the convention
  line present, the reason code `out_of_range` with the limit in the reason,
  `inputs_to_change_pointers` equal to `["/periods", "/rate", "/payment"]`, `missing_any_of` and
  `permitted` empty, no error. A second golden case,
  `tests/golden/tvm.annuity/future-value-beyond-the-range.yaml` (payment 1, rate 0.9458, 100
  periods, ordinary; added after T1, 2026-12-13): `present_value` and `factor` returned,
  `future_value` `null` (its exact value is about $8.59 \times 10^{28}$), the same entry. A unit
  test asserts that an entry of another reason code has no key `inputs_to_change_pointers`.
- **AC17** (R15) — `schemas/index.json` shows exactly one new version for each method marked with a
  next version in the table, and none for the others; earlier snapshots are unchanged (CI).

## Golden impact
#302 states that none of its defects changes a golden case. The prediction below comes from reading
every golden file of the affected methods and its tolerance. Most expected values come from a 50-digit
reference or an exact closed form, so an engine that rounds once instead of twice stays at least as
close to them. Task T1 of the plan runs every case below on the new code before any other task; any
difference stops the work, and the file is listed here by name with the old and new value for the
maintainer to approve by name (AGENTS.md, "How an approved golden change is made").

**Existing golden files whose expected values or errors would change: none predicted.**

Files run by T1 and expected unchanged, with the reason:
- `tvm.npv`: `five-flows` (1e-9), `negative-rate` (906.25, exact by hand, 1e-21: $1/0.8 = 1.25$ is
  exact, so the division gives the same digits), `dcf-flows-only-cross-check` (1e-20),
  `error-report-misspelt-fields` (reading errors).
- `tvm.present_value`: `flat-rate-end`, `curve-end`, `curve-mid`, `curve-beginning` (1e-18 to 1e-19,
  3 periods); `thousands-group-amount-warning` (tolerance 0: $12.5 / 1.25 = 10$ and
  $100 / 1.5625 = 64$, exact both ways).
- `tvm.xnpv`: `ecma-376-example` (0.005), `ecma-376-example-exact`, `act-act-quarterly`,
  `explicit-valuation-date`, `four-monthly-compounding`, `series-project-dated-values` (1e-19, at
  most 16 months); `flow-before-valuation-date` (FM-E010), `invalid-nested-date` (FM-E009).
- `tvm.irr`: `conventional`, `zero-coupon` (1e-12); `two-rates` (FM-E011).
- `tvm.xirr`: `ecma-376-example` (1e-8), `ecma-376-example-exact`, `thirty-360-same-time` (1e-17);
  `two-rates` (FM-E011).
- `tvm.annuity`: `ordinary`, `due`, `growing`, `rate-equals-growth` (1e-19, 10 to 20 periods,
  positive rates).
- `tvm.future_value`: `present-value-only` and `rate-zero` (tolerance 0: $1000 \times 1.05^3 =
  1157.625$ and $1000 + 12 \times 50 = 1600$ are exact, and R11 must keep exact integer powers exact
  when they fit); `payments-ordinary-full-precision`, `present-and-payments-due-full-precision`,
  `withdrawals` (1e-20, values below $2 \times 10^4$, positive rates); the four `ecma-376-*` cases
  (0.005); `error-no-amounts`, `error-no-periods` (FM-E001), `error-rate-minus-one` (FM-E003 at the
  bound, unchanged).
- `tv.limited_horizon`: `growing-flow-with-residual` (1e-22; the residual value $500 / 1.1^5$ by
  division differs from $500 \times 0.6209\ldots$ by about $10^{-25}$), `level-flow-ten-periods`
  (1e-22), `horizon-10000-converges-to-perpetuity` (1000, 1e-22), `large-flow-600-periods` (1e-18);
  `zero-periods`, `periods-above-range` (FM-E018). **At risk:** `horizon-600-near-perpetuity` has a
  tolerance of 1e-24 on a value near 1,000, a relative $10^{-27}$, about ten units of the last place.
  A change of the annuity factor under R12 larger than that would move it outside its tolerance; T1
  checks it first.
- `dcf.fcff` and `dcf.fcfe`, every case: 1e-20 from 50-digit references, or 2 and 20 for
  the published Damodaran figures, or 1e-9 for the migrated v2 cases. `long-horizon-400-periods` and
  `long-horizon-300-periods-mid-period` are the cases where the DCF loses digits today: their
  expected values come from the reference, so the shared function brings the engine closer to them.
- `ratios.debt_service`, every case (1e-20 where a value is expected).
- `loans.instalment` and `loans.amortisation_schedule`: 1e-20 and 0.005 cases; the tolerance-0 cases
  (`rate-zero-with-balloon`, `rounding-half-even`, `rounding-half-up`, `bullet-semi-annual`,
  `fixed-amortisation-quarterly`, `fixed-grace-rounded`) take the rate-zero path, round to the cent,
  or use no level instalment. A rounded instalment changes only if a last-place difference crosses a
  rounding boundary, which T1 checks.
- `rates.convert`: every case, including `error-four-monthly-rate-minus-three` (FM-E003: $-3$ is the
  bound itself, still refused). `loans.instalment/error-periodic-rate-minus-one` and
  `loans.number_of_instalments/error-periodic-rate-minus-one` (FM-E003 at the bound, unchanged).

Result of T1 (2026-12-13, `golden-impact.md`): 316 golden files in scope, none outside its
tolerance, no error or diagnostic changed; `horizon-600-near-perpetuity` identical digit for
digit; the five files of `tv.compare` were run as well (decision D5), one with digits moved
inside its tolerance. No existing golden file needs an edit.

New golden cases (AC4, AC7, AC9, AC10, AC13, AC14, AC16) are added on the branch with their
independent source written in the file: the 50-digit reference script of the method and the closed
form written out.

## Interfaces
- Contract: follows ADR 0014 G1 to G10. No departure.
- Minimum input: unchanged for every method.
- Input schema changes: none. Each bumped method publishes new snapshots identical in input.
- Output changes: `tvm.annuity` v3 `future_value` becomes nullable (breaking, G8; decision D1).
- Error codes: no new code. `FM-E008` gains a pointer and the limit for results beyond the range
  (R13) and the conditions of R2 and R4; it loses the false cases of R7 and R11. `FM-E003` and
  `FM-E012` lose their false cases. `docs/en/reference/errors.md` is updated.
- Diagnostics: a new `not_computed` reason code, `out_of_range` (decision D2), and a new field of
  a not-computed entry, `inputs_to_change_pointers`, written only with that reason code (decision
  D6). Both are additive changes of the envelope; the plan states the evidence.
- Building blocks: one shared present value function in `fairmark-core` (R5), which replaces
  `tvm::discount_factor` multiplications, the multiplication in `tvm.present_value` and the
  division written inside the DCF engine. `tvm::period_discount_factors` stays the source of the
  reported discount factors (R8).

## Documentation impact
- Methodology pages: `tvm-npv.md`, `tvm-present-value.md`, `tvm-xnpv.md` (accuracy, explain example,
  continuous underflow), `tvm-irr.md`, `tvm-xirr.md` (solver domain), `tvm-annuity.md` (the "Long
  horizons" section is rewritten for decision D1), `tvm-future-value.md`, `tv-limited-horizon.md` (bound
  measured, R12), `dcf-fcff.md` and `dcf-fcfe.md` ("Accuracy": the shared function),
  `ratios-debt-service.md`, `loans-instalment.md`, `loans-amortisation-schedule.md`,
  `rates-convert.md`. Version lines and migration notes for each bumped method.
- `docs/en/reference/errors.md`: `FM-E008` conditions and pointer.
- Release note fragment for analysts: "Present values are rounded once, at every horizon and with
  negative rates; a result that fits is returned even when an intermediate power does not; a rate
  just inside its allowed range is no longer refused; a result too large to hold names the inputs to
  change."
- Italian edition through `/translate`.

## Sources
- ECMA-376 Part 1, 5th edition (2016), §18.17.7, functions NPV, XNPV, XIRR (to verify: section
  numbers in this edition). Supports the definition of a present value as an amount divided by its
  compounding factor (R5).
- ADR 0002 (decimal arithmetic, 28 significant digits): the precision limits of R2, R4, R6, R7.
- ADR 0008 (rate conventions and the solver): the domains of R1 and R3.
- ADR 0014 G2, G5 and G8: best effort (R14), error report with pointer and expected (R13), breaking
  output change of `tvm.annuity` (decision D1).
- SPEC-0001, numerical audit finding 1, and `docs/en/methods/dcf-fcff.md` "Accuracy": the division
  already used by the DCF (R5).
- SPEC-0002 R9, R11 and the decision on the guess (#203): solver rules and the direct comparison.
- SPEC-0006 (terminal value, `tv.limited_horizon`) and SPEC-0009 (future value, loans): the formulas
  of R11 and R12.
- SPEC-0012 R5: `diagnostics.not_computed` (R14).
- SPEC-0014 R3 and R30: an error report change moves no version; one version per method.
- Issues #217, #175 (with the comment from the audit of #197), #302 and #189: the measured
  defects quoted in "Problem".
- `scripts/reference_time.py`, `reference_npv_irr.py`, `reference_loans.py`, `reference_tv.py`,
  `reference_dcf.py`: 50-digit references in this repository, the expected values of the new golden
  cases.

## Decisions (maintainer, 9 December 2026)
- **D1 — Annuity future value beyond the range (#189): option B, partial result, made explicit.**
  The engine returns every output that can be computed and reports the one it cannot as an event
  that an agent can explain and an analyst can act on: `null` value, a `not_computed` entry with
  its reason code, the limit and the inputs that set the size, and a convention line (R14). R13
  applies to the headline outputs. The comparison with option A (a typed error, as the issue text
  asked) is kept in the history of this file.
- **D2 — Reason code: `out_of_range`.** A new value of the reason-code enum, the only option with
  one meaning (constitution IX). The plan settles how the envelope schema carries it under the
  schema snapshot rules (a new envelope version if the published snapshot cannot change).
- **D3 — Converted rate at the boundary (R4): an error.** `FM-E008` with a reason and a fix that
  say the converted rate reaches the bound of its domain only through the finite precision, so an
  agent can explain it and the analyst can change the input. `rates.convert` moves to version 3.
- **D4 — Analyses keep their versions.** `analysis.*` run the methods by id; each result already
  states the version of the inner method. T1 runs their golden cases too.

## Decisions (maintainer, 13 December 2026)
Answers to the four open questions of the plan.

- **D5 — `tv.compare` moves from version 3 to 4.** It runs `tv.limited_horizon` and pins its
  version, so it moves with it (R15, version table: fifteen methods).
- **D6 — Inputs to change of an `out_of_range` entry: a dedicated field.** Not `missing_any_of`
  and not the reason text alone: one name, one meaning (constitution IX). The field is
  `inputs_to_change_pointers` (R14), present only on an entry it applies to.
- **D7 — R8 reads "within one unit of the last representable digit of the value"** instead of
  "the 28th decimal place".
- **D8 — Fractional times and continuous compounding are measured.** XNPV, XIRR, mid-period
  timing and continuous compounding are measured in task T4, and the methodology pages state the
  measured bound (R6, AC8).

## Open questions
- **Text of a decimal output (trailing zeros).** A present value computed by division is
  returned as `906.25` where the multiplication returned `906.250000`: the same number, another
  text (three existing golden files, which pass because the runners compare numbers). No rule of
  ADR 0014 fixes the scale of an output decimal. The question, its options and the
  recommendation are question Q5 of the plan.

## Approval
- 2026-12-13: the maintainer approved the whole spec as written, with decisions D1 to D4. The
  approval names no golden file: an existing golden case changes only after a separate yes for
  the named files (AGENTS.md, "How an approved golden change is made").
- 2026-12-13, after task T1: decisions D5 to D8 recorded, and the statements that the
  measurement of T1 contradicted corrected in place, each marked "corrected after T1" (Problem,
  R4, R11, AC5, AC10, AC13, AC15, AC16). No requirement was added; R4 and R14 were rewritten so
  that one reading remains.
