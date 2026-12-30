# SPEC-0015 — Rate domains without rounding, one present value function, range of intermediate values

| | |
| --- | --- |
| Status | Approved — maintainer decisions of 2026-12-09, whole spec approved on 2026-12-13; amended the same day after task T1 (decisions D5 to D8 and the corrections marked "corrected after T1") and after ADR 0019 (decisions D9 to D14). Amendment of 2026-12-25 (section G, R20 to R22, AC22 to AC24, tasks T21 to T23; issue #556): Approved by the maintainer on 2026-12-25 |
| Milestone | M1 · Numerical core (#175, #189, #217); #302 belongs to M3 · Release readiness for v0.1 |
| Owner | @salvo8519 |
| Formula basis | No new formula. The present value of an amount is the amount divided by its compounding factor, $CF / (1 + r)^t$ (the ECMA-376 NPV and XNPV definitions); the annuity and future value closed forms of SPEC-0002 R11 and SPEC-0009. Cross-checked against the 50-digit references `scripts/reference_time.py`, `scripts/reference_npv_irr.py`, `scripts/reference_loans.py`, `scripts/reference_tv.py` and `scripts/reference_dcf.py`, and against closed forms written out in each golden file. |
| Related | Issues #217, #175, #302, #189 (in scope); #203 (guess domain, the direct comparison), #298 (the audit that found #302), #110 and #197 (DCF division and its audit); #475 (canonical text of a decimal, a dependency: decision D9); ADR 0002, ADR 0008, ADR 0014 G2, G5 and G8, ADR 0018, ADR 0019; SPEC-0001, SPEC-0002, SPEC-0006, SPEC-0009, SPEC-0012 R5, SPEC-0014 R3 and R30 |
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
  function with a change of result (then they are added here first). Amended on 2026-12-13 by
  decision D13: `tvm.mirr` computes a root with `ln` and `exp` and is a candidate to move to
  the wide arithmetic, with the other methods that task T7c lists. Note (2026-12-16): T8g
  moved `tvm.mirr`, `loans.number_of_instalments` and `series.project` to version 3
  (decision D15); `series.project` still does no discounting, its powers and roots moved.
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
- **R4** — IF the growth over one year of the rate given to a conversion to another
  compounding is 0 as a decimal,
  because it rounds to 0 (a continuous rate of $-66$, growth about $2.2 \times 10^{-29}$) or
  because it is too small for the exponential to be evaluated (a continuous rate of $-100$),
  THEN THE ENGINE SHALL return `FM-E008` at the pointer of the given rate, with `reason` `range`
  and a message naming the precision limit, for every target compounding and for both causes
  alike. It SHALL NOT return the boundary rate of the target domain (decision D3) and SHALL NOT
  return `FM-E012` (the loan methods today, at $-66$). A growth that is $10^{-28}$ or more as a
  decimal is valid and is converted (a continuous rate of $-65$). The rule holds for a periodic
  rate as for a continuous one: a rate with $m$ periods a year whose growth $(1 + r/m)^m$ is 0
  as a decimal gets the same report. A conversion to the same compounding is the identity
  and computes no growth (decision D20, rewritten 2026-12-16). Rewritten after T1,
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
  Every present value is rounded once from the wide intermediate of ADR 0019: the correctly
  rounded value for whole periods and mid-period timing, within one unit of its last
  representable digit for fractional times and continuous compounding (decisions D10 and D11;
  this sentence replaces the one of decision D8 that made the measured bound the promise).
- **R7** — WHEN the exact present value is below the decimal precision, THE ENGINE SHALL return 0,
  its limit, and add an explain step that says so. This includes continuous compounding with a large
  $r t$ (#302 item 1): the value is about 0, never `FM-E008`, as with annual compounding on the same
  data.
- **R8** — THE ENGINE SHALL report every discount factor it outputs or shows in the explain within
  one unit of the last representable digit of the value (decision D7; the 28th decimal place for
  a factor below 1). "Within one unit" means, by class of operation (ADR 0019 P1, decision
  D11): for a rational operation ($1 + r/m$, the product of the period bases, an integer power,
  the division of an amount by a factor) and for the square root of mid-period timing, the
  correctly rounded value, at most half a unit away, a tie decided by the one rule of decision
  D12; for a series (a fractional power, the exponential, the logarithm), one of the two
  decimals next to the exact value, computed with a fixed working precision and a fixed number
  of terms that the result reports. THE ENGINE SHALL compute a quantity used in two
  places once, so that both places show the same number. In `tv.limited_horizon`, $(1 + r)^{-n}$
  inside the annuity factor (growth 0) and the step "Discount factor from N + n to N" SHALL be equal
  (#302 item 4).
- **R9** — THE explain step of each present value SHALL show the division actually performed, with
  the numbers substituted, for example `1000000 / (1 + 0.05)^1000`. For a curve of period rates
  (rates that are not all equal) the explain SHALL be a chain, linear in the horizon (decision
  D24): each period has one step for the cumulative growth, `G_3 = G_2 × (1 + 0.15)`, whose
  formula is exact and refers to the step before it and whose value is the exact growth
  rounded once, and the discount factor and the present value of the flow divide by a `G`
  (`100 / G_3`; `100 / [G_2 × (1 + 0.15)^0.5]` at mid period). Every value is computed from the
  exact growth and rounded once. THE explain SHALL state in `explain.conventions`, and the
  methodology pages SHALL state, that recomputing the formulas exactly gives every value
  shown, and that recomputing a step from the rounded values of the steps it refers to gives
  its value within 0.5 + max(5, 4 / G) units of its last digit, where G is the value shown
  that the step divides or multiplies by: 5.5 units when that G is at least 0.8 (the proof is
  in decision D24). A G beyond the decimal range or below its precision is kept exact and its
  step says so; no step divides by a 0 shown. With one rate for every period the explain keeps
  the power, `100 / (1 + 0.1)^3`.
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
  inputs that set the size in a dedicated field of the entry, `inputs_to_change_pointers`
  (decision D6): `["/periods", "/rate", "/payment"]`, and `["/periods", "/rate", "/growth",
  "/payment"]` when the growth is given, because a lower growth also brings the value back into
  the range (decision D25); a growth left to its default is not named. `missing_any_of` and `permitted` of that entry are
  empty: no input is missing and no choice is asked. The field is written only on an entry whose
  reason code is `out_of_range`; an entry of another reason code does not carry the key. THE
  ENGINE SHALL also add one line to `explain.conventions` saying which output was left out and
  why. The event SHALL be explicit enough for an agent to explain it to the user and for the
  analyst to act on it (decision D1).

- **R19** — IF the level instalment of `loans.instalment` or `loans.amortisation_schedule` cannot
  be held because its annuity factor exceeds the decimal range (form (a) with a continuous rate
  of $-65$: the conversion is valid and the periodic rate is
  $-0.9999999999999999999999999999$), THEN THE ENGINE SHALL return `FM-E008` with `reason`
  `range`, `pointer` the rate field given (`/rate` in form (a), `/periodic_rate` in form (b)),
  the other fields the size depends on in `pointers` (`/number_of_instalments`; `/compounding`
  and `/payment_frequency` in form (a)), the limit in `expected`, and a fix that names the
  fields. It SHALL NOT return an `FM-E008` without a pointer, and SHALL NOT return an instalment
  of 0 (decision D14). An error report change only: it moves no version by itself.

### E. Versions
- **R15** — Every method whose results or output contract change for some valid input under this
  spec SHALL move exactly one version, which carries every change of this spec for the method.
  A method that returns the result of a method moved by this spec and pins its version moves
  with it: `tv.compare`, which runs `tv.limited_horizon` (decision D5). A method outside this
  spec whose numbers can move because its power, logarithm or exponential moves to the wide
  arithmetic (decision D13) moves one version as well, after task T7c has listed it and the
  maintainer has seen the list. Earlier schema snapshots SHALL NOT be edited.

### F. Text of a decimal (ADR 0019 part 1; delivered by issue #475, decision D9)
The three requirements below hold for every method of the engine. They are implemented and
verified in the pull request of issue #475, which is on `main` before task T8; this spec adds no
code for them and depends on them.

- **R16** — THE ENGINE SHALL write every decimal of a result and of an error report in one
  canonical text (ADR 0019 C1 to C5): an optional `-` only below zero, the integer digits
  without leading zeros, a decimal point and fractional digits only when the fraction is not
  zero, no trailing zeros, zero written `0`, never an exponent. An input the engine shows again
  follows the rule; the caller's own text appears only as a quotation. An amount rounded to the
  cent has no exception.
- **R17** — THE canonical text SHALL have one definition, applied where the result becomes JSON
  and where the error report is built, never in the calculation path; it SHALL change no number
  (ADR 0019 C6).
- **R18** — THE canonical text SHALL move no method version and no envelope version: it is a
  property of envelope version 2 (ADR 0019 C7).

### G. Amendment of 2026-12-25 — `tvm.mirr` version 4 (#556)
Approved by the maintainer on 2026-12-25, issue #556 (decision A-D2 of SPEC-0016 amendment A).
The promotion audit of SPEC-0016 found that `tvm.mirr` version 3 takes the root of the quotient
of the two sums shown, each sum of values rounded to at most 28 decimal places: a present value
that keeps a few significant digits leaves the growth with as few, and a sum below the
precision, rounded to 0, was refused as a result beyond the decimal range. Reproducer: flows
0, 0, −100, 50, 60, finance rate $10^{14}$, reinvestment rate 0.1, whose MIRR is
10355579.7634162728028881768… (50-digit reference); version 3 returns a value wrong from its
fourth significant digit.

- **R20** — Growth from the sums before their rounding. THE ENGINE SHALL compute the growth
  $q = FV^{+} / (-PV^{-})$ of `tvm.mirr` from the sums of the values of the shared present
  value function before their one rounding: each present value and compounded value held at the
  fixed working width of `wide.rs` with its proven error bound (the exact value of class 1 or 2,
  ADR 0019 P2; the series value of class 3), summed by sign, their quotient held at the same
  width. The rate $q^{1/n} - 1$ (and $\Phi(q, T)$ of `tvm.xmirr`) SHALL be computed from that
  quotient by one function of `rates` and rounded once: within one unit of its last digit
  (class 3); the proof is that of `rates::root_rate` with a growth within $2^{-196}$ of the
  exact quotient, and the guarantee is stated in `explain.conventions` and on the page. Each
  present value and compounded value is rounded once, as in version 3; `pv_negative_flows` and
  `fv_positive_flows` are the exact sums rounded once, the correctly rounded value (class 1):
  the terms added at the fixed width with a proven bound, the exact sum when the bound does not
  decide the rounding (ADR 0019 P2; SPEC-0016 R38). One line of `explain.conventions` states
  that the growth is computed from the sums before their rounding, never from the sums shown,
  and one that each sum shown is the exact sum rounded once.
- **R21** — Below the precision and beyond the range are distinct. A rate whose magnitude is
  below half of $10^{-28}$ SHALL be returned as 0 with its explain step marked "below the
  decimal precision" and one line of `explain.conventions`; a sum shown that is below the
  precision is 0 with its step so marked, and the rate is still computed. Only a rate that no
  decimal holds SHALL be `FM-E008`, worded as beyond the decimal range. No condition of the
  precision is reported as beyond the range.
- **R22** — Version. `tvm.mirr` SHALL move from version 3 to version 4 (numerical change; the
  commit trailer `Numerical-change: tvm.mirr v3 -> v4`); the input and output schemas keep their
  fields; `v3.json` and `v3.output.json` are not edited; the migration guide says what moves.

- **AC22** (R20) — Flows 0, 0, −100, 50, 60 at finance $10^{14}$ and reinvestment 0.1 give
  `mirr` 10355579.763416272802888176849… within one unit of the last digit (reference
  `scripts/reference_capital_budgeting.py`, closed form $1.15^{1/4} (1 + 10^{14})^{1/2} - 1$),
  while `pv_negative_flows` stays the decimal shown, −0.00000000000000000000000001.
- **AC23a** (R20) — Flows −10^-28, −10^-28, 1 at a finance rate of 1 show `pv_negative_flows`
  −0.0000000000000000000000000002, the exact −1.5 × 10^-28 rounded half to even by the exact
  fallback (SPEC-0016 AC37).
- **AC23** (R21) — A sum shown below the precision computes a rate (the XMIRR reproducers of
  SPEC-0016 AC26 and AC27, which use the same function); a rate beyond the range is `FM-E008`
  and its message says "exceeds the decimal range" only then; the three ECMA-376 golden cases of
  `tvm.mirr` pass unchanged, and `tvm.xmirr` equals `tvm.mirr` digit for digit on them (SPEC-0016
  R10).
- **AC24** (R22) — `schemas/tvm.mirr/history.json` lists version 4 as `unreleased`, with
  `v4.json` and `v4.output.json`.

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
| `loans.instalment` | 2 | 3 | R5 (present value of the balloon), R12 (annuity factor at negative rates); D32 (periodic rate of a whole ratio in rate form (a)) | numerical |
| `loans.amortisation_schedule` | 2 | 3 | as `loans.instalment` (same level instalment and periodic rate) | numerical |
| `loans.number_of_instalments` | 2 | 3 | D13, D15: the logarithm of `ln(1 + x) / x` moves to the wide arithmetic; R5: the division `P / (1 + i)` through the shared function; R1, R2, R4 for its error report (T8f: 3 values moved); D32 (periodic rate of a whole ratio in rate form (a)) | numerical |
| `rates.convert` | 2 | 3 | R4: a boundary rate becomes an error (decision D3); D20, D22: the same compounding is the identity and `annual_growth_factor` is nullable; D32: a whole ratio of frequencies is one exact expression rounded once | contract; breaking output; numerical |
| `tvm.mirr` | 2 | 3 | D13, D15: the root `ratio^(1/n)` moves to the wide arithmetic, its present values and compounded values to the shared function (T8f: 3 values moved) | numerical |
| `tvm.mirr` (amendment of 2026-12-25) | 3 | 4 | R20, R21: the growth from the sums before their rounding; below the precision never reported as beyond the range | numerical |
| `series.project` | 2 | 3 | D13, D15: the whole powers and the conversion `CompoundRoot` move to the wide arithmetic (T8f: 136 values moved) | numerical |
| `dates.year_fraction` | 1 | 2 | D31: under Actual/Actual (ISDA) across years the year fraction is one exact rational rounded once, not the sum of rounded fractions | numerical |
| `dates.schedule` | 1 | 2 | D31: its year fractions, and the total year fraction of its explain, are those of `dates.year_fraction` | numerical |
| `tvm.perpetuity`, `rates.real_nominal` | 2 | 2 | no change (see Scope) | none |

Twenty methods move one version each: the fifteen of the first rows, `rates.convert`
(decision D3) and `tv.compare` (decision D5) included, the three methods of decision D13
that the maintainer approved (decision D15), and the two methods of decision D31. The plan confirms each row
from the call graph of the shared function, `tvm::newton`, `rates::period_base` and
`tvm::annuity_factor`, before any code is written.
Note (2026-12-16): the table listed `loans.number_of_instalments` and `tvm.mirr` as 2 to 2 and
left out `series.project` until task T8g. T7c listed the three callers, T8f measured a moved
digit in each, and T8g moved all three to version 3 (decision D15); the rows and the count
(eighteen, earlier "fifteen" and "seventeen") are updated here to agree.

## Conventions and parameters
| Convention | Options | Default | Source |
| --- | --- | --- | --- |
| Domain of a rate with m periods a year | $r > -m$, compared on the rate as read | the only rule | #203; SPEC-0002 decision on the guess; SPEC-0010 R21 |
| Present value of an amount | amount divided by the compounding factor, in one shared function | the only computation | ECMA-376 NPV and XNPV definitions; SPEC-0001 (numerical audit, finding 1) |
| Value below the decimal precision | 0, its limit, with an explain step | the only reading | ADR 0002; issue #282 |
| Year fraction of a dated flow in its compounding factor | the exact ratio of the day count, raised in the wide arithmetic; the output `year_fraction` is that ratio rounded once, half to even, to at most 28 places, across years under Actual/Actual (ISDA) too | the only reading | decisions D23 and D31 |
| Output beyond the decimal range | `FM-E008` naming the inputs and the limit; `future_value` of `tvm.annuity` not computed instead (decision D1) | the only reading | ADR 0014 G2 and G5; SPEC-0012 R5 |

No new input parameter: every convention above is fixed and reported.

## Computability, defaults and checks
Three outputs can be not computed: the future value of `tvm.annuity` (decision D1), the
annual growth factor of `rates.convert` with the same compounding on both sides (decision
D22) and a discount factor of `tvm.present_value` (decision D26). Decision D27 adds the
discount factors of `dcf.fcff`, `dcf.fcfe` and `tvm.xnpv`, the ratios of
`ratios.debt_service` and the effective annual growth of `series.project`, each `null` with an
`out_of_range` entry when beyond the decimal range.

| Output | Inputs it needs | When an input is missing or the value cannot be held | Checks it takes part in |
| --- | --- | --- | --- |
| `tvm.annuity` `/value/present_value`, `/value/factor` | `payment`, `rate`, `periods`, `timing`; `growth` (documented default 0, already in `meta.defaults_applied`) | a missing required input is `FM-E001`; beyond the decimal range `FM-E008` (R13) | none |
| `tvm.annuity` `/value/future_value` | the present value and $(1 + r)^n$ | beyond the decimal range: `null`, listed in `not_computed` with `out_of_range` and `inputs_to_change_pointers` (R14, decisions D1 and D6); never zero | none |
| `rates.convert` `/value/annual_growth_factor`, same compounding on both sides | `rate`, `from` | beyond the decimal range: `null`, listed in `not_computed` with `out_of_range` and `inputs_to_change_pointers` `["/rate", "/from"]` (decision D22); never zero; the rate is returned as given. Below the precision: 0 with the step of R7. With another compounding the growth is the base of the conversion and a growth beyond the range is `FM-E008` (D19) | none |
| `tvm.present_value` `/value/discount_factors/k` | the rates up to flow k and `timing` | beyond the decimal range (a cumulative growth below about 1.26 × 10^-29): `null`, listed in `not_computed` with `out_of_range` and `inputs_to_change_pointers` `["/rate"]` or `["/period_rates"]` (decision D26); never zero. The present value of the flow is computed from the exact factor; beyond the range it is `FM-E008` at `/cash_flows/k` | none |
| `dcf.fcff`, `dcf.fcfe` `/value/periods/k/discount_factor` | the discount rates of periods 1 to k+1 as given (`/wacc` or `/wacc_per_period`; `/cost_of_equity` or `/cost_of_equity_per_period`), `timing` and, with a conversion of terms, the expected inflation | beyond the decimal range (a cumulative growth below about 1.26 × 10^-29): `null`, listed in `not_computed` with `out_of_range` and `inputs_to_change_pointers` the rate field given, `["/wacc"]` or `["/wacc_per_period"]` (`["/cost_of_equity"]` or `["/cost_of_equity_per_period"]`) (decision D27); never zero. The present value of the period is computed from the exact factor; beyond the range it is `FM-E008` at the rate field, with the flow input in `pointers` | none |
| `dcf.fcff`, `dcf.fcfe` `/value/terminal/discount_factor` | the discount rates of the N explicit periods as given; under `mid_period` timing with `terminal_discount_time` `mid_period`, also the terminal rate | beyond the decimal range: `null`, listed in `not_computed` with `out_of_range` and `inputs_to_change_pointers` the rate field given (`["/wacc"]`, `["/wacc_per_period"]`, `["/cost_of_equity"]` or `["/cost_of_equity_per_period"]`), followed by the terminal rate field (`/terminal_wacc` or `/terminal_cost_of_equity`) when the half-period shift uses it and it is another field (decision D27); never zero. The present value of the terminal value is computed from the exact factor; beyond the range it is `FM-E008` at the rate field | none |
| `tvm.xnpv` `/value/flows/j/discount_factor` | `rate`, `compounding`, `day_count`, the date of flow j and `valuation_date` | beyond the decimal range: `null`, listed in `not_computed` with `out_of_range` and `inputs_to_change_pointers` `["/rate"]` (decision D27); never zero. The present value of the flow is computed from the exact factor; beyond the range it is `FM-E008` at `/cash_flows/j/amount` with `/rate` in `pointers` | none |
| `ratios.debt_service` `RatioValue.value` of `/value/interest_cover_ebit`, `/value/interest_cover_ebitda`, `/value/nfp_to_ebitda`, `/value/dscr/k`, `/value/llcr` | the numerator and the denominator of the ratio | a quotient beyond the decimal range (a denominator too small against its numerator): `null`, listed in `not_computed` with `out_of_range` and `inputs_to_change_pointers`: `["/income_statement/ebit", "/income_statement/interest"]`; `["/income_statement/ebitda", "/income_statement/interest"]`; `["/closing/net_financial_position", "/income_statement/ebitda"]`, with `/opening/net_financial_position` after the closing one on the average basis; `["/debt_schedule/periods/k/cfads", "/debt_schedule/periods/k/debt_service"]`; `["/debt_schedule/periods", "/debt_schedule/discount_rate", "/debt_schedule/reserve_balance", "/debt_schedule/debt_outstanding"]`, without `/debt_schedule/reserve_balance` when it is not given (decision D27); never zero. A missing input or a ratio not defined keeps its own entry (`missing_input`, `not_defined`) | none |
| `series.project` `/value/periods/k/effective_annual_growth` | the growth per period of row k and the number m of periods a year of the timeline (when the months per period divide 12) | beyond the decimal range, $(1 + g)^m − 1$: `null`, listed in `not_computed` with `out_of_range` and `inputs_to_change_pointers` the stated growth of the step (`/growth/constant/growth`, `/growth/linear` or `/growth/per_period/growth_rates/i`), followed by `/growth_basis` when it is given (decision D27); never zero. The value of the period is returned | none |
| every other output of the methods above | unchanged | beyond the decimal range `FM-E008` (R13); below the decimal precision 0 with an explain step (R7) | unchanged |

## Acceptance criteria
Status on 2026-12-17: every criterion below is verified by the gate (T18), the review (T19)
and three passes of the independent numerical audit (T20).

- **AC1** (R1) — Unit test on the domain helper with decimals built directly (no reading), for every
  compounding with $m > 1$: a rate within $m \times 10^{-28}$ above $-m$ is never refused with
  `FM-E003`; $-m$ and any rate below it always are. The verdict equals the exact comparison.
  Until the helper exists the test asserts the rule through `rates::growth_factor`; task T9
  moves the assertion onto the helper.
- **AC2** (R2) — For such a rate whose base is not representable, `rates.convert`, `tvm.xnpv` and
  `loans.instalment` (form a) return `FM-E008` at `/rate`, with the precision limit in the message.
- **AC3** (R3) — Unit test on the solver: with $m = 12$ an iterate of $-1.5$ is accepted and $-12$
  rejected; with continuous compounding $-20$ is accepted; with $m = 1$, $-1$ is rejected.
  Until the solver takes its domain the test asserts the rule through `tvm.xirr` and `tvm.irr`;
  task T9 moves the assertion onto the solver.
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
- **AC7** (R5, R6) — The cases of #175, from the 50-digit reference, correctly rounded (at most
  half a unit of the 26th decimal place for these values, as the tests assert): flows 0, 120,
  135, 150, 160, 170 at 15% in `tvm.npv` and in `dcf.fcff` (flows only) give the same correctly
  rounded value; `tvm.npv` at $-2\%$ over 5 periods; `tvm.present_value` at 10% over 50 and 300
  periods. New golden files `tvm.npv/rounded-once-15-percent.yaml`,
  `tvm.npv/negative-rate-five-periods.yaml`, `tvm.present_value/long-horizon-300-periods.yaml`.
- **AC8** (R6) — Property test over a seeded sample of rates in $[-0.9, 1]$, horizons from 1 to
  10,000 and amounts from $10^{-6}$ to $10^{12}$: every present value of the shared function is
  the correctly rounded value of the 50-digit reference, at most half a unit of its last
  representable digit away, at every horizon. As a consequence the signed errors at a fixed
  negative rate show no trend in $t$: for $100 / 0.98^t$ the mean signed relative error over the
  horizons 1,101 to 1,200 differs from the one over 1 to 100 by at most $10^{-27}$, which is
  twice the half unit of a value with 28 significant digits ($5 \times 10^{-28}$). The same test
  measures fractional times and continuous compounding against one unit of the last
  representable digit, and mid-period timing against half a unit; the measurement confirms the
  guarantee of R8 and is recorded for the methodology pages (decision D8 as amended). Restated
  on 2026-12-13 with ADR 0019: the earlier text, "do not grow with $t$", gave no number.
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
  next version in the table, the methods of decision D13 included once listed, and none for the
  others; earlier snapshots are unchanged (CI).
- **AC18** (R16; verified in the pull request of #475) — Every decimal field of the result and of
  the error report of every golden input matches the canonical grammar of ADR 0019 C1 and equals
  the number of the baseline.
- **AC19** (R16, R17; verified in the pull request of #475) — No decimal outside a quotation, in
  any text of those results, breaks the canonical form.
- **AC20** (R17, R18; verified in the pull request of #475) — The CLI, the Python SDK and the MCP
  server return the text of the core unchanged; no method version and no envelope version moves.
- **AC21** (R19, decision D14) — `loans.instalment` and `loans.amortisation_schedule` in form (a)
  with a continuous rate of $-65$ and annual payments (principal 1000, 5 instalments, ordinary)
  return `FM-E008` with `reason` `range`, `pointer` `/rate`, `pointers` holding `/rate`,
  `/compounding`, `/payment_frequency` and `/number_of_instalments`, the limit in `expected` and
  a fix that names the fields; never an `FM-E008` without a pointer, never `FM-E012`, never an
  instalment of 0. `rates.convert` with the same rate still returns a rate (AC5).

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

After ADR 0019 (2026-12-13):
- The three files whose text changed in T1 (`tvm.npv/negative-rate`,
  `tvm.present_value/thousands-group-amount-warning`, `analysis.scenarios/zero-base`) pass
  unchanged under the canonical text: the runners compare a decimal as a number. None is edited
  (ADR 0019 C8).
- T1 is repeated once the building blocks of the wide arithmetic exist (task T8f), because more
  last digits move than the first spike measured, possibly in the methods of decision D13. The
  same rule applies: an existing golden value outside its tolerance stops the work and is put to
  the maintainer by file name, with the old and the new value.

New golden cases (AC4, AC7, AC9, AC10, AC13, AC14, AC16) are added on the branch with their
independent source written in the file: the 50-digit reference script of the method and the closed
form written out.

## Interfaces
- Contract: follows ADR 0014 G1 to G10 as amended by ADR 0019. No departure.
- Text of outputs: every decimal of every method has the canonical text of R16, without a
  version (R18); delivered by #475.
- Arithmetic: `meta.arithmetic` reports the wide intermediate, its working precision, the number
  of terms of the series and the tie rule of the one rounding (R8, decisions D11 and D12).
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
- Each methodology page states the guarantee of its class of operation (R8) and, beside it, the
  value measured after the change (decision D8 as amended).
- `loans-instalment.md` and `loans-amortisation-schedule.md`: the report of R19.
- Delivered with #475, not here: the sentence of ADR 0014 G7 on the canonical text,
  `docs/en/concepts/audit-trail.md`, the regenerated examples and one release note fragment.
- Italian edition through `/translate`.

## Sources
- ECMA-376 Part 1, 5th edition (2016), §18.17.7, functions NPV, XNPV, XIRR (to verify: section
  numbers in this edition). Supports the definition of a present value as an amount divided by its
  compounding factor (R5).
- ADR 0002 (decimal arithmetic, 28 significant digits): the precision limits of R2, R4, R6, R7.
- ADR 0019 (one canonical text for a decimal; the precision of present values): R16 to R18, the
  classes of R8, the wide intermediate of R6.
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
  version, so it moves with it (R15, version table: fifteen methods; eighteen with the methods
  of decision D15, note of 2026-12-16 under the version table).
- **D6 — Inputs to change of an `out_of_range` entry: a dedicated field.** Not `missing_any_of`
  and not the reason text alone: one name, one meaning (constitution IX). The field is
  `inputs_to_change_pointers` (R14), present only on an entry it applies to.
- **D7 — R8 reads "within one unit of the last representable digit of the value"** instead of
  "the 28th decimal place".
- **D8 — Fractional times and continuous compounding are measured.** XNPV, XIRR, mid-period
  timing and continuous compounding are measured in task T4, and the methodology pages state the
  measured bound (R6, AC8). Amended the same day with ADR 0019: the measurement is the check of
  the guarantee, not the promise. It is run again after the wide arithmetic, and the pages state
  the guarantee of the class (decision D11) and the measured value.

## Decisions (maintainer, 13 December 2026, after ADR 0019)
- **D9 — One canonical text for every decimal of a result,** for all methods, with no exception
  for amounts rounded to the cent. It is delivered by issue #475 in its own pull request before
  task T8; the maintainer delegated the choice of delivery, with the criterion of stability,
  scalability, maintainability and value for analysts and agents. The open question on trailing
  zeros is closed. This spec depends on #475 being on `main`; its tests may then assert
  canonical text (R16 to R18).
- **D10 — The precision promises are kept as written.** R6, and R8 as decision D7 reads it, are
  part of the value proposition. A departure is allowed only when keeping them would undermine
  the stability or the scalability of the project. An undecided choice goes to the solution that
  lets the analyst and the agent correct themselves.
- **D11 — ADR 0019 part 2, option (a).** One wide exact integer arithmetic inside the core for
  the building blocks (an in-crate limb integer, no `unsafe`, no new dependency), rounded once
  to a `Decimal`. Principle I of the constitution is reworded to "exact decimal or integer
  arithmetic; every value that enters or leaves a building block is a `Decimal`". Guarantees by
  class as the table of the ADR states them: rational operations and the square root are
  correctly rounded; series (fractional powers, the exponential, the logarithm) are within one
  unit of the last place, with a fixed number of terms and a fixed working precision, reported
  as the constitution requires of iterative algorithms (R6, R8).
- **D12 — The tie rule of the single rounding** is the one the division of `Decimal` applies
  today, so that results that are exact today do not move. Task T8b verifies from the source of
  `rust_decimal` 1.43.0 (`ops/div.rs`) which rule that is and states it as a convention.
- **D13 — One implementation only.** The other callers of the logarithm, the exponential and
  fractional powers move to the wide arithmetic too (candidates named by the ADR: the number of
  instalments at `loans.rs:433`, MIRR at `tvm.rs:1263` to `1266`, `rates::equivalent_rate` as
  used by `series.project`), each as a numerical change with its own version bump. Task T7c
  lists every caller from the code and the methods whose numbers can move; the orchestrator
  shows the list to the maintainer before those methods are touched (R15, version table).
- **D14 — The error of `loans.instalment` at a continuous rate of $-65$ is fixed in this pull
  request** (an `FM-E008` without a pointer after a valid conversion): the report names the
  field and the fix (R19, AC21).

## Decisions (maintainer, 13 December 2026, after the plan of ADR 0019)
- **D15 — The methods of D13 are listed and approved.** `loans.number_of_instalments` moves from
  version 2 to 3 and `tvm.mirr` from 2 to 3: their logarithm, exponential and root move to the
  one wide implementation. `series.project` uses the same powers on exact bases: it moves from
  version 2 to 3 only if T8f shows a moved digit. Seventeen methods change version.
  Note (2026-12-16): T8f moved 136 values of `series.project`, so T8g moved it to version 3
  with the other two: eighteen methods change version (version table).
- **D16 — The whole annuity factor and the accumulation are computed exactly** (question Q6 of
  the plan, option (a)): one rational expression in the wide arithmetic, rounded once. The
  direct sum, its threshold and its explain step are removed from `tvm.annuity`,
  `tvm.future_value`, the loans and `tv.limited_horizon`.

## Decisions (maintainer, 13 December 2026, on the cost of the wide arithmetic)
- **D17 — The new arithmetic is not slower than the engine of today** on the case of 10,000
  periods with the rate solver (gate G6 of `tasks.md`). The criterion is the one of decision
  D9: the stability, the scalability and the maintainability of the platform. The threshold is
  no longer provisional. `analysis_budget.rs` guards it by a comparison with the current
  implementation in the same run where that is possible, otherwise with a recorded baseline,
  a stated margin and the caveat that the number depends on the machine; it does not assert
  an absolute number of seconds. A measurement that cannot meet the threshold goes to the
  maintainer and reopens option (b) of ADR 0019; no bound is weakened to meet it.
- **D18 — Dated flows may cost more than today** (maintainer, 15 December 2026). T8e measured
  1,000 dated flows at 24 ms against 17 ms today (monthly) and 18 ms against 5 ms (continuous
  compounding), release build: each flow costs one 256-bit exponential. The maintainer chose
  precision first: the precision promise of D10 is kept and the series is not shortened. A
  shorter series would need the proof of T8d to be redone; it is considered only if a
  measured case of use shows a cost that matters to an analyst or an agent.

## Decisions (orchestrator, 16 December 2026, under the maintainer's standing criterion)
Taken under the criterion the maintainer set for undecided choices (decision D10): the
solution that lets the analyst and the agent correct themselves, stable and scalable.

- **D19 — A growth beyond the range in `rates.convert` gets the report of the lower bound.**
  A rate whose growth over one year exceeds the decimal range (a large positive continuous
  rate, or a periodic rate whose $(1 + r/m)^m$ exceeds about $7.9 \times 10^{28}$) returns the
  same report as the lower bound of T9: `FM-E008` at the rate, `reason` `range`, the
  compounding field in `pointers`, `expected` stating the largest rate for which the growth is
  representable, and a `fix` that names the condition (for a continuous rate: $e^{rate}$ at
  most about $7.9 \times 10^{28}$, so the rate at most its natural logarithm). The largest rate
  is a number computed by the engine, not written by hand. It closes the known gap of the plan
  ("Differences between the spec and the code") and of `golden-impact.md` (T9).
- **D20 — The same compounding on both sides is the identity.** `rates.convert` returns the
  rate as given, exactly, without computing a growth, and `explain` states one step "same
  compounding: the rate is unchanged". The step of R7 ("taken as 0") does not apply. R4 reads
  only for a change of compounding.
  Open point (2026-12-16, task T10), closed the same day by decision D22: the output
  `annual_growth_factor` is always present in version 3 and is a growth; "without computing a
  growth" left it without a value. D22 keeps the growth computed for that output only; the
  rate is not derived from it.
- **D21 — The `expected` of R19 is the text specific to R19:** "a periodic rate whose annuity
  factor is at most about 7.9 × 10^28", because it names the quantity the analyst can change.
  The test that asserts the `expected` of R13 for it (`tests/rate_errors.rs`,
  `ac21_loan_form_a_at_a_continuous_rate_of_minus_65_names_the_rate`) is corrected in task
  T13, where R19 is implemented.
- **D22 — Same compounding in `rates.convert` version 3 (question Q7).** Taken on 2026-12-16
  under the maintainer's rule: keep the precision promises of the value proposition; depart
  only if stability or scalability is at risk; when undecided, the solution that lets the
  analyst and the agent correct themselves. The rate is returned exactly as given (the
  identity of D20). `annual_growth_factor` stays in the output and is computed as before, the
  correctly rounded growth over one year, 0 with the step of R7 below the precision. When it
  is not representable (beyond the decimal range), it follows the pattern decision D1 chose
  for the annuity: the field is nullable in version 3, the value is `null`, and one
  `diagnostics.not_computed` entry at `/value/annual_growth_factor` with reason code
  `out_of_range` names the rate, the limit (the largest rate whose growth a decimal holds, as
  computed for D19) and `inputs_to_change_pointers` `["/rate", "/from"]` (D2, D6), with one
  line of `explain.conventions`; the rate result itself is not an error. Version 3 is not
  released, so the nullable field is part of version 3 and needs no further bump. When the
  compounding changes, D19 stays: the conversion is impossible and the report is `FM-E008`.
- **D23 — Fractional times in `tvm.xnpv` and `tvm.xirr` (question Q8): option (b).** Taken on
  2026-12-16 under the same rule. The discount factor uses the exact year fraction as the
  rational number the day count defines (`days / 365` under Actual/365 (Fixed), `days / 360`
  under Actual/360, the sum of the two fractions and the whole years under Actual/Actual
  (ISDA), the adjusted day count over 360 under 30/360 and 30E/360), raised in the wide
  arithmetic, so that the promise of D11 (within one unit of the last representable digit)
  holds against the formula itself and not against a rounded input. The output
  `year_fraction` stays the decimal rounded once to 28 places; `explain` writes the exponent
  of every factor with that exact ratio (for example `(1 + 0.1)^(181 / 365)`), next to the
  step that gives its decimal value, so whoever recomputes from `explain` uses the same exact
  input. The tests of D8 measure against the exact day count, as they did. The cost of D18 is
  measured before and after.

## Decisions (maintainer, 16 December 2026)
- **D24 — The explain of a curve is a chain, linear in the horizon** (`tvm.present_value` and
  the DCF engine of `dcf.fcff` and `dcf.fcfe` with a rate per period; `tvm.npv` has no curve).
  Before it, each step of period k wrote the whole product of the k period bases: 1,000
  periods gave about 1,000,000 factors in the explain. Each period now has one step for the
  cumulative growth, `G_k = G_(k−1) × (1 + r_k)`, labelled with its symbol, whose formula is
  exact and refers to the step before it and whose value is the exact growth rounded once; the
  discount factor and the present value of the flow divide by `G_k` (end of the period), by
  `G_(k−1)` (beginning) or by `G_(k−1) × (1 + r_k)^0.5` (mid period), and `G_0` is 1 with no
  step. The value returned is the exact value rounded once, computed from the exact growth
  (rule 7). A G beyond the decimal range is kept exact: its step says so and shows the largest
  decimal, a lower bound; a G below the precision is kept exact: its step says so and shows 0,
  its limit (R7); a step that divides by such a G says in its label that it divides by the
  exact G, so no step divides by a value shown as 0. With one rate for every period the
  explain is unchanged. One implementation, in the shared function (`present_value::Curve`).
  The promise, stated in R9 and as one line of `explain.conventions`: recomputing the
  formulas exactly gives every value shown; recomputing a step from the rounded values it
  refers to gives its value within 0.5 + max(5, 4 / G) units of its last digit, G being the
  value shown that it divides or multiplies by, plus less than 10^-27 of a unit. Proof: let v
  be the value of the step, the nearest decimal to the exact value x, and u the unit of its
  last digit; the recomputation from Ĝ, the nearest decimal to the exact G, gives
  x' = x G / Ĝ, so |x' − v| ≤ |x| |G − Ĝ| / Ĝ + u / 2. A decimal has a mantissa below 2^96, so
  |x| < (2^96 + 1.5) u. When Ĝ is at least 1 its mantissa is at least 2^96 / 10 or it has 28
  decimals, so |G − Ĝ| / Ĝ ≤ 5 × 2^-96; below 1 it has 28 decimals and fewer significant
  digits, so |G − Ĝ| / Ĝ ≤ 0.5 × 10^-28 / Ĝ. Hence |x' − v| ≤ (0.5 + max(5, 3.97 / Ĝ)) u plus
  less than 10^-27 u: 5.5 units when Ĝ is at least 0.8, and more below, as a G below 1 has
  fewer significant digits. The same bound holds for the step of G_k recomputed from the G_(k−1)
  shown. Correction: the first wording of this decision given by the orchestrator promised the
  recomputation from the rounded values "within one unit"; the probe of task T13 found 4
  units on a curve of three periods, because a growth rounded to the decimal grid has a
  relative error of up to 6.3 × 10^-29, which a value of 29 significant digits turns into up
  to 5 units, so the bound above replaces it.
- **D25 — The inputs to change of a future value not computed name the growth when it is
  given.** In the `out_of_range` entry of `tvm.annuity` (R14), `/growth` follows `/rate` in
  `inputs_to_change_pointers` when the growth is given, because a lower growth is a real lever
  to bring the value back into the range: `["/periods", "/rate", "/growth", "/payment"]`. A
  growth left to its default is not named. R14 is rewritten to read that way; the
  implementation of T12 already does it.

## Decisions (orchestrator, 16 December 2026, under the maintainer's rule)
Taken under the rule of decision D10: the solution that lets the analyst and the agent correct
themselves.

- **D26 — The two choices of T13 are confirmed, and its two open points are fixed in this pull
  request.** (1) A cumulative growth `G_k` that a decimal cannot represent keeps the form of
  decision D24: its step shows the largest decimal (beyond the range) or 0 (below the
  precision) with the label "kept exact", and a step that divides by it says "(divided by the
  exact G_k)". The R13 report of `tv.limited_horizon` names `/residual_value` where the
  residual value or the terminal value is the value refused. (2) The two open points of T13
  were an `FM-E008` without a field, the defect of R13 and R19, so they get the same report
  shape and no new code (one condition, one code):
  (a) a balloon amount of `loans.instalment` or `loans.amortisation_schedule` whose present
  value `B / (1 + i)^n` exceeds the decimal range (a periodic rate close to -100%) is
  `FM-E008` with `reason` `range` at the rate field given, as R19: `pointers` the rate field,
  `/compounding` and `/payment_frequency` in form (a), `/number_of_instalments` and
  `/balloon_amount`; `expected` "a present value of the balloon amount of at most about
  7.9 × 10^28"; a `fix` that asks to raise the periodic rate or to reduce
  `/number_of_instalments` or `/balloon_amount`. The report stands even where the instalment
  itself would fit (it is then close to minus the balloon): the present value of the balloon
  and the amount financed are values the explain shows, and neither can be held.
  (b) In `tvm.present_value` a cumulative growth below about 1.26 × 10^-29 makes the discount
  factor 1 / G beyond the range, while the present value of its flow, computed from the same
  exact factor, may fit (a flow of 0, or a small one). The discount factor is an output that
  can be left out and the present value a headline output, so the choice is the partial
  result of decision D1, not an error: the factor is `null` (the items of `discount_factors`
  are nullable in version 3, which is unreleased), one `diagnostics.not_computed` entry per
  factor at `/value/discount_factors/k` with the reason code `out_of_range`, a reason naming
  the period and the limit, and `inputs_to_change_pointers` the rate field (`/rate`, or
  `/period_rates`: every rate up to the flow sets its factor, and naming the list keeps the
  entries linear in the horizon); one line of `explain.conventions` counts the factors left
  out; no step shows them. When the present value of a flow exceeds the range the result
  cannot be given: `FM-E008` with `reason` `range` at `/cash_flows/k` with the rate field in
  `pointers` (`/cash_flows` for a sum beyond the range), the `expected` and `fix` of R13. The
  DCF engine, which shares the curve, keeps its report of today for a factor beyond the range;
  this decision does not change it.

- **D27 — No `FM-E008` without a field in the methods of this spec** (2026-12-16, taken by
  the orchestrator under the rule of decision D10). The last two cases of the defect of R13 and
  R19, and every further path a scan of the version table found (rates near the lower bound
  and up to the largest decimal, horizons of 10000 periods, amounts near 10^28), get the report
  shape of R13, R19 and D26, with no new code. The rule: an amount beyond the decimal range is
  `FM-E008` with `reason` `range` at the input that drives it, the other inputs given that set
  its size in `pointers`, the limit in `expected` and a `fix` that names them; a discount
  factor, a ratio or an effective growth that can be left out is `null`, listed in
  `diagnostics.not_computed` with `out_of_range` and its inputs in `inputs_to_change_pointers`,
  with one line of `explain.conventions` that counts them (decision D1). A field left to its
  default is never named.
  (1) `dcf.fcff` and `dcf.fcfe`: the split of D26. A discount factor of a period or of the
  terminal value beyond the range while the present value fits is `null` (the period factor is
  nullable in versions 5 and 3, unreleased), with the discount rate input given (`/wacc`,
  `/cost_of_equity`, or the list of rates per period). A present value names the discount rate
  first, then the input of its flow (`/stages/i/flows/j`, `/stages/i/lines/j`, `/stages/i`);
  the present value of the explicit flows, the value of operations, the enterprise value and
  the equity value name the discount rate, `/stages`, the terminal value when one is included
  and the bridge lines given; a terminal technique names the terminal rate, then its own
  fields at their place in the DCF input. Projected and built-up flows, the totals of the bridge
  and the exact Fisher conversion name their inputs. This replaces the sentence of D26 that kept
  the report of the DCF for a factor beyond the range.
  (2) `loans.instalment` and `loans.amortisation_schedule`: an instalment, a row or a total
  beyond the range is the report of R13 at `/principal`, with the rate fields,
  `/number_of_instalments` and `/balloon_amount` when given; in a rounded schedule whose
  unrounded twin fits, at `/rounding` first, since the rounding error compounds every period.
  (3) From the scan, in the methods of the version table and of D15: `tvm.npv`, `tvm.xnpv`
  (its discount factor nullable in version 3), `tvm.xirr` (the flows of one time netted),
  `tvm.mirr`, `tvm.perpetuity`, `ratios.debt_service` (a ratio beyond the range is `null`),
  `series.project` (an effective annual growth beyond the range is `null`), `rates.real_nominal`
  and `loans.number_of_instalments`, whose exact number of periods beyond the range is the
  existing refusal of more than 10000 instalments (`FM-E001` at `/instalment`, one condition,
  one code). A rate whose base `1 + rate / m` exceeds the range is `FM-E008` at the rate field
  (`RateLimit::BaseBeyondRange`, a new variant under the same code). The terminal value weight
  of the DCF cannot exceed the range (its quotient is bounded by the 96-bit mantissa) and is
  unchanged. Methods outside the version table that the scan found are listed in
  `golden-impact.md` ("Decision D27") and are not changed. An error report change only: no
  version moves beyond those of this branch.
  (4) Completed on 2026-12-17: `tvm.irr`. The two paths that could still return `FM-E008`
  without a field, a trial rate of the bisection and the check of the NPV at the rate found,
  now give the report of this decision at `/cash_flows` (`reason` `range`, `expected` "flows
  whose net present value at the rates searched is at most about 7.9 × 10^28 in absolute
  value", a `fix` that names `/cash_flows`). The guess is not named: it only starts Newton's
  method and moves neither the root nor the grid interval that holds it. The grid and Newton's
  method still skip a rate they cannot evaluate, and no input found reaches either path, so
  the unit test `irr_locates_a_value_beyond_the_range` (`tvm.rs`) calls the inner function
  with values that force them. No version bump. Gate G1: `golden_impact.py compare` reports
  700 golden files and 4,681 values moved, as after D27; no `tvm.irr` golden value or error
  moves; the one error report it lists is `series.project/error-overflow.yaml`, cleared on
  2026-12-16.
  (5) Completed on 2026-12-17: `tvm.xirr`. It uses the same solver and had the same two paths
  (a trial rate of the bisection and the check of the XNPV at the rate found); they now give
  the same report at `/cash_flows` (`reason` `range`, the same `expected` and `fix`, same
  code). One function, `search_value` (`tvm.rs`), locates the value for both `tvm.irr` and
  `tvm.xirr`; the guess is not named, for the reason of item (4). The unit test
  `xirr_locates_a_value_beyond_the_range` (`tvm.rs`) forces both paths through the inner
  functions, with annual and monthly compounding, and failed before the change. No version
  bump. Gate G1: the `tvm.xirr` golden cases pass and `golden_impact.py compare` gives output
  identical to the run before the change (700 golden files, 4,681 values moved, the one error
  report `series.project/error-overflow.yaml`, cleared on 2026-12-16).

## Decisions (orchestrator, 17 December 2026)

- **D28 — The closure of an amortisation schedule keeps the promise of SPEC-0009 AC14**
  (2026-12-17, taken by the orchestrator). Finding: the methodology page of
  `loans.amortisation_schedule` said that the principal portions add up to the principal, read
  as exactly. They do not: a closing balance `opening − principal portion` whose exact value
  needs more digits than a decimal holds is rounded once at the decimal precision, and no row
  repays that residual (345 of the 360 rows of 150,000 at 0.5% over 360 periods). The total of
  the residuals is within the promise the maintainer approved in SPEC-0009 AC14 (amendment of
  2026-11-08): the sum of the principal portions equals the principal to the last of the
  engine's 28 significant digits, read as the tests of AC14 read it, within 10^-26 of the
  principal. Measured on 512 seeded schedules (the three types, grace periods, balloon amounts
  and rounding, up to 120 periods): the exact sum differs from the principal in 246, by at most
  2.2 × 10^-27 of the principal, 9 units of its 28th significant digit; 5.6 × 10^-23 in the
  case of 360 periods. The closing balance of the last row is exactly 0, by construction.
  Options considered and not taken: (a) changing the row identities so that each row carries
  its residual into the principal portion; (b) a fixed decimal grid for every amount of a
  schedule. Reason: the approved promise is met and the closing balance is exact, so a change
  of method, with its version bump and golden impact, is not justified. No change to the code.
  The page now states the AC14 promise, the exact zero closing balance and the measured
  deviation; the property test `schedule_principal_portions_sum_to_the_principal`
  (`tests/properties.rs`) checks both on the 512 seeded loans.
  Note for the maintainer: read strictly, "to the last of 28 significant digits" would mean at
  most one unit of that digit; the measured deviation reaches 9 units, so the strict reading
  does not hold. The tests of AC14 have applied 10^-26 of the principal since SPEC-0009; that
  reading is the one recorded here. On 2026-12-17 the maintainer chose to restate AC14 with
  that one reading (amendment recorded in SPEC-0009).
- **D29 — The public discount factor helpers return the value of the building block**
  (2026-12-17, taken by the orchestrator under the maintainer's standing criterion; code review
  of T19, finding S2). Finding: `tvm::discount_factor`, `rates::discount_factor` and
  `rates::discount_factor_derivative`, public Rust functions, rounded twice (`1 / base` or the
  power, then a division, through `rates::inverse_pow`), against ADR 0019 P2 (one
  implementation per quantity). At −2% over 100 periods `tvm::discount_factor` returned
  7.540366073866206384434347618, 271 units of the last place below the value of the shared
  function, 7.5403660738662063844343476451, which `tvm.npv` and `tvm.present_value` report.
  Decision: the three helpers keep their signatures and delegate to the shared function:
  `CompoundingFactor::periodic` or `CompoundingFactor::dated`, then
  `present_value::discount_factor`; the slope is the present value of `−t` one compounding
  period later, `−t (1 + r/m)^(−m t − 1)`, or of `−t` at `t` under continuous compounding,
  rounded once. `rates::inverse_pow` is removed, with its exception in the source test of AC6
  (`tests/present_value_single_source.rs`). Effect: the helpers return the correctly rounded
  value of the building block (class 1 for a whole exponent, class 3 otherwise); their values
  move by a few units of the last place. No method result changes, because no method calls
  them (the source test of AC6 checks it); no golden case changes. The test
  `d29_the_public_discount_factors_are_the_value_of_the_building_block` (`tests/mutants_tvm.rs`)
  failed before the change.
- **D30 — One wide integer arithmetic in the core** (2026-12-17, taken by the orchestrator;
  code review of T19, finding S3). Finding: `ratios.covenants` kept its own unsigned wide
  integer, its own exact comparison and its own rounding division beside `wide.rs`, against
  ADR 0019 P1 and P2 and constitution I. Decision: in this pull request `ratios.covenants`
  uses `wide::Exact` for the exact comparison of the tested value with the threshold and
  `wide::Exact::round_to` for the contractual rounding, with the tie rule as a parameter
  (`wide::Tie`: half up for a covenant that states it, half even for the building blocks and
  for a covenant that states it). Its private wide integer is removed. Effect: none on any
  result, since both computations are exact; the proof is the golden cases of
  `ratios.covenants`, unchanged, its tests, and a seeded comparison of the two
  implementations run before the old one was removed (200,000 triples of decimals of every
  sign and scale, and constructed ties, for both tie rules and 0 to 6 places: identical
  values, mantissas and scales). No version bump.
- **D31 — Every year fraction of a day count is one exact rational rounded once**
  (2026-12-17, approved by the maintainer; numerical audit T20, finding B1). Finding: under
  Actual/Actual (ISDA) across years, `DayCount::year_fraction` rounded the two partial-year
  fractions and added them to the whole years (for example 316/365 + 3 + 206/365), so the
  result was up to 1.04 units of the last place away from the correctly rounded value, on 22%
  of random Actual/Actual (ISDA) date pairs (1954-02-19 to 1958-07-26 gave
  4.4301369863013698630136986302 for 4.4301369863013698630136986301), against D23, the
  methodology page of `tvm.xnpv` and "Dated flows" in `docs/en/concepts/determinism.md`. The
  total year fraction of a schedule in its explain (`DayCount::year_fraction_sum`) added one
  rounded quotient per denominator in the same way. Decision: the fix is in the one shared
  function of `dates.rs`. The year fraction is formed as one exact rational, the whole years
  plus the two partial-year fractions over their year lengths, with a common exact
  denominator in integer arithmetic (`YearRatio::exact`, `wide::Exact`), and rounded once,
  half to even, by the one rounding of ADR 0019 (`Exact::round`); no new rounding helper.
  Every caller uses that function: `dates.year_fraction`, the year fractions and the total of
  `dates.schedule`, the timeline of `series.project` and the reported `year_fraction` of
  `tvm.xnpv` (the factors of `tvm.xnpv` and `tvm.xirr` already used the exact ratio, D23).
  Effect: a year fraction across years under Actual/Actual (ISDA) can move by one unit of its
  last digit, to the correctly rounded value; the other day counts were already one division
  rounded once and do not move. Versions: `dates.year_fraction` 1 to 2 and `dates.schedule`
  1 to 2 (version table); `tvm.xnpv` (3), `series.project` (3) and `tvm.xirr` (4) are already
  bumped in this branch and stay there. Golden impact: one value moves inside its tolerance,
  `dates.schedule/day-count-act-act-isda.yaml` `/year_fractions/3`, by one unit of the last
  place (`golden-impact.md`). Tests, failing before the change: the two reference pairs and a
  total of two periods in `dates.rs` (`d31_act_act_across_years_is_rounded_once`), and the
  seeded comparison with an exact rational reference in
  `python/tests/test_reference_year_fraction.py` (3,000 pairs of `dates.year_fraction`, 200
  schedules, 300 flows of `tvm.xnpv`).

- **D32 — A conversion between frequencies with a whole ratio is one exact expression rounded
  once** (2026-12-17, taken by the orchestrator under the maintainer's standing criterion:
  precision promises kept, one implementation; numerical audit T20, second pass). Finding:
  when the source compounding frequency $m$ is a whole multiple of the target frequency $m'$
  ($k = m / m'$ a whole number: monthly to quarterly, semi-annual, four-monthly or annual;
  bimonthly to four-monthly; and so on), the converted nominal rate
  $m' ((1 + r/m)^k - 1)$ is a rational expression of the input, so R8 and
  `docs/en/concepts/determinism.md` promise its correctly rounded value. The engine computed it
  as a root of the growth over one year already rounded, a series result: up to 0.84 units of
  the last place away, on 43 of 300 targeted pairs (seed 5). Examples: monthly to semi-annual,
  0.177156 gave 0.1838245200934048015573542018 for 0.1838245200934048015573542019; monthly to
  semi-annual, −0.292385 gave −0.2751429274203682754665953937 for
  −0.2751429274203682754665953938; monthly to quarterly, 0.116957 gave
  0.1181006150053979617893518518 for 0.1181006150053979617893518519. The periodic rate of the
  rate form (a) of `loans.*`, the nominal rate rounded and then divided by $m'$, had the same
  defect (13 of 300; bimonthly to four-monthly, 0.059353 gave 0.0198821882946944444444444445,
  0.556 units above 0.0198821882946944444444444444). Decision: for a whole ratio above 1 the
  rate is computed as one exact expression of the given rate through the building block of
  ADR 0019 (`wide::round_once`: exact integer power, rounded once, half to even):
  $m' ((1 + r/m)^k - 1)$ for the nominal rate and $(1 + r/m)^k - 1$ for the rate per period.
  One shared type of `rates.rs`, `WholeRatio`, serves `rates.convert`, `rates::equivalent_rate`
  and the rate per period of `loans.*` (`rates::periodic_equivalent_rate`, also used by the
  division of `series.project`); no arithmetic is duplicated. The growth over one year is still
  computed first, reported in `annual_growth_factor` and checked as before (R4, D19); the
  explain step "Equivalent rate" shows the expression computed, for example
  `2 × ((1 + 0.177156 / 12)^6 − 1)`, and for a periodic compounding to annual
  `(1 + 0.12 / 12)^12 − 1` instead of `G − 1`; the step "Periodic rate" of `loans.*` shows
  `(1 + 0.059353 / 6)^2 − 1`. `explain.conventions` states the exact arithmetic only, with no
  series line, for these pairs. The other pairs (a ratio that is not whole, and continuous
  compounding on either side) are unchanged: series results within one unit of the last place.
  Other callers checked: `series.project` and the solver grid of `tvm.irr` and `tvm.xirr`
  convert from annual compounding, whose ratio is never whole, and `tvm.mirr` takes a root of
  its own ratio; the `dcf.*` methods do not convert. Their results do not change. Versions:
  `rates.convert` (3) and `loans.instalment`, `loans.amortisation_schedule` and
  `loans.number_of_instalments` (3) are already bumped in this branch and stay there; no other
  method changes an output. Golden impact: none; `scripts/golden_impact.py compare` gives the
  same report before and after, and no golden value or error code moves. Measured after the
  change on the seeded samples of the audit (seed 5, rates of six places from −0.5 to 1): 300
  conversions with a whole ratio and 300 periodic rates of `loans.instalment`, every one the
  correctly rounded value (at most 0.4996 units); 300 conversions of the other pairs, within
  one unit (at most 0.93 units). Tests, failing before the change: the three conversions and
  the periodic rate above (`d32_a_whole_ratio_conversion_is_rounded_once` in `rates.rs`,
  `d32_a_whole_ratio_periodic_rate_is_rounded_once` in `loans.rs`) and the seeded comparison
  with an exact rational reference over the twelve pairs with a whole ratio in
  `python/tests/test_reference_rate_conversion.py` (600 conversions, 300 periodic rates).

- **D33 — A converted rate below the decimal precision says so** (2026-12-17, taken by the
  orchestrator under constitution IX). Finding: a nonzero rate whose converted value is below
  half of 10^-28 became 0 with no report, before D32 as after it. It happens to the rate per
  period of `loans.*` in rate form (a), for a rate within about $p \times 10^{-28} / 2$ of zero
  ($p$ payments a year): monthly to quarterly, 10^-28 gives `(1 + 0.0000000000000000000000000001
  / 12)^3 − 1`, about 2.5 × 10^-29, shown as 0 in a step "Periodic rate" without a note.
  Decision: when the conversion of a nonzero rate gives 0, the value is below the precision
  (a conversion maps 0 to 0 and keeps the sign, so its exact value is not zero), and the step
  carries the one wording of that condition, `below_precision!` of `present_value.rs` (R7):
  "Periodic rate (below the decimal precision (10^-28), taken as 0, its limit)". The rule is
  written once, `rates::converted`, and reported by `present_value::step` with the shared
  `Reported`; `rates::periodic_equivalent_rate` (both of its branches, the whole ratio and the
  division) and the step "Equivalent rate" of `rates.convert` use it. The nominal rate of
  `rates.convert` is never below the precision for a nonzero rate, since near zero it is about
  the rate itself (tested for ±10^-28 between every pair of compoundings); its step would carry
  the same note. No value changes, no error is added, no version moves: `rates.convert` (3) and
  `loans.*` (3) are unpublished versions of this branch. Golden impact: none;
  `scripts/golden_impact.py compare` gives the same report before and after. Tests, failing
  before the change: `d33_a_periodic_rate_below_the_precision_is_reported` in `rates.rs` and
  in `loans.rs`, and `d33_a_converted_rate_of_the_smallest_rates_is_a_value` in `rates.rs`.
  Extension (2026-12-17, the orchestrator: a defect is fixed now, not deferred): the growth per
  period of `series.project` follows the same rule. A nonzero growth within about
  $m \times 10^{-28} / 2$ of zero ($m$ periods a year) gave a growth per period of 0 with no
  report, with `annual_compound` (the root of `rates`, 10^-28 with bimonthly periods) and with
  `annual_simple` (the division $g / m$). Every conversion of a stated growth now goes through
  `rates::converted` (no second implementation): the step "Growth per period, first step"
  carries the wording of `below_precision!` through `present_value::step`, and, since the
  explain shows only the first growth step, a convention names the growth steps affected with
  the same wording, bounded to their count and the first period they grow into (R19): "growth
  per period below the decimal precision (10^-28), taken as 0, its limit: 1 of 2 growth steps,
  the first into period 2 (stated growth 0.0000000000000000000000000001); their rows report 0".
  A growth used as given, the power $(1 + g)^k - 1$ and the multiple $g \times k$ of a period
  of whole years cannot become 0 for a nonzero growth. The scan of `loans`, `tvm`, `dcf`,
  `series` and `rates` finds no other division or conversion of a rate or a growth to a
  per-period value: the base $1 + r / m$ of the shared function is computed exactly inside it
  and not reported. No value, error or version changes (`series.project` 3 is an unpublished
  version of this branch); `scripts/golden_impact.py compare` gives the same report before and
  after. Tests, failing before the change:
  `d33_a_growth_per_period_below_the_precision_is_reported` and
  `d33_a_later_growth_step_below_the_precision_is_reported` in `series.rs`.
  Outside D33 (orchestrator, 2026-12-17): a growth of the `linear` rule of `series.project`
  is an interpolation, not a conversion of a stated rate, and can be exactly 0. When its exact
  value is nonzero and rounds to 0, the step "Stated growth" shows the formula with the numbers
  substituted and the correctly rounded result, as for every other rounding of the engine at the
  decimal precision; no further declaration is added, because 0 is then the correctly rounded
  value and not a limit taken in place of one.

- **D34 — A converted rate comes from the rate given, never from the rounded growth**
  (2026-12-29, issue #561, defect D-R of the final audit of ade1d08; decision of the
  orchestrator under the maintainer rule of 2026-12-26 that every value is exact and rounded
  once). Finding: for the pairs without a whole ratio, D32 kept the root
  $m' (G^{1/m'} - 1)$ and the logarithm $\ln G$ of the growth $G$ as shown, rounded to 28
  places. When that growth is tiny its rounding is far from the exact growth in relative
  terms: −64.5 compounded continuously to monthly gave −11.944300933996646653291079084, the
  exact rate is −11.944428975197601046887750884, wrong from the fifth decimal, and every
  continuous rate from −64.2 to −64.5 gave the same monthly rate, the one of the growth
  10^-28. Decision: the rate is computed from the exact quantities of the rate given and
  rounded once (`rates::Direct`): $m' ((1 + r/m)^{m/m'} - 1)$ from the exact base for two
  periodic compoundings, $m \ln(1 + r/m)$ to continuous compounding, $m' (e^{r/m'} - 1)$ from
  continuous compounding, and the rate per period without the factor $m'$
  (`rates::periodic_equivalent_rate`, never the nominal rate divided by $m'$). Each is one of
  the two decimals next to the exact rate, by the proof of `rates::root_rate`: within one unit
  of its last place when its magnitude is below 7, where every decimal of 28 places can hold it,
  and within at most ten units of its last place otherwise, where the places of two
  neighbouring decimals differ by at most one (restated on 2026-12-29 by maintainer decision,
  after the coherence review of that day; SPEC-0009 R36 item 7 states the same bound; the first
  text claimed one unit in every case). The growth over one year is
  still computed first, reported in `annual_growth_factor` and checked as before (R4, D19);
  nothing is computed from its rounded value. The step "Equivalent rate" writes the exact
  expression, for example `12 × (e^((-64.5) / 12) − 1)` or `ln(1 + 0.12)`, and a negative
  rate after an operator is written between parentheses. Callers: `rates.convert` (3 → 4),
  the rate form (a) of `loans.*` and the rate per period of `series.project` (versions already
  moved by issue #561), the solver grid of `tvm.xirr` (effective annual rates of two places
  converted from annual compounding, whose base 1 + r is exact either way: no value moves).
  Golden impact: none; every golden case gives the same values. The release 0.1.0-alpha.2 has
  the same defect (`rates.convert` version 3 and the rate form (a) of `loans.*`). Tests,
  failing before the change: `crates/fairmark-core/tests/rate_conversion_exact.rs`, expected
  values from Python `decimal` at 90 digits.

## Open questions
Q7 and Q8 were answered on 2026-12-16 by decisions D22 and D23; they are kept below as the
record of the options.

- **Q7 (decision D20), answered by D22.** With the same compounding on both sides, what does
  `annual_growth_factor` hold when no growth is computed: `null` with a `not_computed` entry,
  or the growth computed for the output only? See D20.
- **Q8 (task T10, 2026-12-16), answered by D23: option (b). Against which year fraction is the guarantee of a dated flow
  measured?** The engine computes the year fraction of a date as a decimal, rounded once to
  28 places, reports it (`year_fraction`) and substitutes it in the explain; the factor of
  class 3 is then within half a unit of the last place of the formula at that year fraction
  (measured on the samples of D8). The tests of decision D8 (T7b, item 3) compare with the
  exact day count, `days / 365` at 50 digits: up to 24 units away for `tvm.xnpv`, because the
  rounding of the year fraction moves the exponent `m t`.
  (a) The guarantee holds for the formula as the result shows it, at the reported year
  fraction; the tests measure there, and the methodology pages state that the year fraction
  is rounded once to 28 places before the factor. Every number of the explain reproduces the
  result.
  (b) The factor carries the exact year fraction (a rational of the day count) into the
  series; the reported `year_fraction` stays rounded, and the explain writes the exponent as
  `m × days / basis`. The value is within one unit of the factor of the dates themselves.
  Functional impact: the difference is below 2.5 × 10^-27 of the value in the sample; (a)
  needs no code, (b) changes the factor of `tvm.xnpv` and `tvm.xirr` (versions 3 and 4 of
  this branch) and the dated path of the shared function. Recommendation: (a), because an
  analyst or an agent who recomputes a discount factor from the explain gets the engine's
  number, and the rounding of the year fraction is a stated input of the formula.

## Approval
- 2026-12-13: the maintainer approved the whole spec as written, with decisions D1 to D4. The
  approval names no golden file: an existing golden case changes only after a separate yes for
  the named files (AGENTS.md, "How an approved golden change is made").
- 2026-12-13, after task T1: decisions D5 to D8 recorded, and the statements that the
  measurement of T1 contradicted corrected in place, each marked "corrected after T1" (Problem,
  R4, R11, AC5, AC10, AC13, AC15, AC16). No requirement was added; R4 and R14 were rewritten so
  that one reading remains.
- 2026-12-13, after ADR 0019: decisions D9 to D14 recorded. Added: R16 to R18 with AC18 to AC20
  (the canonical text, delivered by #475) and R19 with AC21 (decision D14). Changed: R4 (one
  sentence on periodic rates), R6 (its last sentence), R8 (the meaning of "within one unit" by
  class), R15 and the version table (the methods of D13, to be listed), AC1 and AC3 (how they
  are tested until the helpers exist), AC7 (correctly rounded), AC8 (a number for "do not
  grow").
- 2026-12-16: decisions D19 to D21 recorded by the orchestrator under the maintainer's standing
  criterion. Changed: R4 (it reads for a change of compounding only, decision D20). Added: Q7
  (the output of D20).
- 2026-12-16: decisions D22 and D23 recorded by the orchestrator under the maintainer's rule
  (keep the precision promises; depart only if stability or scalability is at risk; when
  undecided, the solution that lets the analyst and the agent correct themselves). Q7 and Q8
  closed. Changed: the table "Computability, defaults and checks" (the row of
  `rates.convert`), the version table (the kind of `rates.convert`) and the conventions (the
  year fraction of a dated flow).
- 2026-12-16: decisions D24 and D25 of the maintainer recorded. Changed: R9 (the chain form of
  the explain of a curve and the promise of its recomputation, decision D24) and R14 (`/growth`
  in `inputs_to_change_pointers` when given, decision D25).
- 2026-12-16: decision D26 recorded by the orchestrator under the maintainer's rule. It
  confirms the two choices of T13 and fixes its two open points (the balloon of a loan and a
  discount factor of `tvm.present_value` beyond the range) with the report shape of R13 and
  R19 and the partial result of D1; no requirement is added.
- 2026-12-16: decision D27 recorded by the orchestrator under the maintainer's rule. It closes
  the defect of an `FM-E008` without a field in the DCF and the loans and in every path the
  scan of the version table found. Changed: the introduction of "Computability, defaults and
  checks" (the outputs that can be not computed).
- 2026-12-17: decision D28 recorded by the orchestrator: the closure of a schedule keeps the
  promise of SPEC-0009 AC14; the methodology page is corrected, the code is unchanged; no
  requirement is added.
- 2026-12-17: decisions D29 and D30 recorded by the orchestrator (code review of T19, findings
  S2 and S3): the public discount factor helpers return the value of the shared function, and
  `ratios.covenants` uses the wide arithmetic of the core. No requirement is added; no method
  result and no golden case changes.
- 2026-12-17: decision D31 approved by the maintainer (numerical audit T20, finding B1): every
  year fraction is one exact rational rounded once. Changed: the version table (two rows,
  twenty methods) and the conventions (the year fraction of a dated flow). No requirement is
  added; no golden file changes, one golden value moves inside its tolerance.
- 2026-12-17: decision D32 recorded by the orchestrator under the maintainer's standing
  criterion (numerical audit T20, second pass): a conversion between frequencies with a whole
  ratio is one exact expression rounded once, for `rates.convert` and the periodic rate of
  `loans.*`. Changed: the version table (the reasons of `rates.convert` and of the three
  `loans.*` rows; no new bump). No requirement is added; no golden value moves.
- 2026-12-17: decision D33 recorded by the orchestrator under constitution IX: a converted
  rate below the decimal precision is 0 and its explain step says so, in `rates.convert` and
  the periodic rate of `loans.*`. No requirement is added; no value, version or golden value
  moves.
- 2026-12-17: decision D33 extended by the orchestrator (a defect is fixed now, not deferred):
  the growth per period of `series.project` below the decimal precision is reported by the
  same rule. No requirement is added; no value, version or golden value moves.
