# SPEC-0016 — Capital budgeting indicators: payback, profitability index, XMIRR, equivalent annual annuity, DCF entry price

| | |
| --- | --- |
| Status | Implementing — approved by the maintainer on 2026-12-19. Amendment A of 2026-12-25 (R23 to R49, AC25 to AC49, tasks T17 to T34; issue #556; decisions A-D1 and A-D2, and the maintainer answers and decisions of 2026-12-25 on the classes of the sums, `tvm.npv`, `tvm.xnpv` and the totals rule, and of 2026-12-26 confirming the versions of R37 and the fixes of the audit and the review of that day): Approved by the maintainer on 2026-12-25; implementing since 2026-12-25 in pull request #557 |
| Milestone | M1 · Numerical core (roadmap epic "Time value of money", #20) |
| Owner | @salvo8519 |
| Formula basis | Commonly adopted capital budgeting formulations: payback and discounted payback on cumulative flows, with linear interpolation inside the period of recovery or whole periods as the analyst chooses; profitability index as the present value of the future flows over the initial investment; XMIRR as the MIRR of ECMA-376 with dated flows and the day counts of `tvm.xnpv`; equivalent annual annuity as the NPV divided by the ordinary annuity factor; the NPV and IRR of an acquisition at a stated price on the flows of the DCF. Verified against an independent 50-digit reference, closed forms written out in each golden file, the ECMA-376 MIRR examples re-dated, `numpy-financial` (`npv`, `irr`, `pmt`) and chained golden cases with `tvm.npv`, `tvm.irr`, `tvm.mirr` and `tvm.annuity` |
| Related | Issue #222 and its maintainer decisions of 2026-11-08 and 2026-12-19; ADR 0008 (time axis, rates, solver), ADR 0012 (method status), ADR 0014 (contract, G1 to G10), ADR 0018 (sources), ADR 0019 (precision, building blocks); SPEC-0001 (`dcf.fcff`, `dcf.fcfe`), SPEC-0002 (`tvm.npv`, `tvm.irr`, `tvm.mirr`, `tvm.xnpv`, `tvm.xirr`, `tvm.annuity`), SPEC-0012 (envelope, diagnostics), SPEC-0015 (shared present value function, powers, annuity factor) |
| Commit scope | Existing scopes: `tvm` for the four new methods, `dcf` for the entry price, `specs` for this file. No new scope. |

## Problem
An analyst who screens an investment or an acquisition asks four questions after the NPV and
the IRR: how long until the money comes back (payback, discounted payback), how much value
each unit invested creates (profitability index), what return the project earns when its
financing and reinvestment rates are stated and its flows fall on calendar dates (XMIRR), and
how two projects of different lives compare (equivalent annual annuity). For an acquisition
the analyst also compares the value of the DCF with the price asked: the NPV of paying that
price and the return it implies. Today Fairmark computes NPV, IRR, MIRR on periodic flows and
XNPV and XIRR on dated flows, but none of these indicators, and the DCF returns a value with
no price beside it. Analysts compute them in spreadsheets, where the interpolation of the
payback, the sign of the initial investment and the bridge between enterprise and equity value
are silent choices; an LLM asked for them improvises the same choices. This spec adds them as
deterministic methods whose every choice is an input or a reported convention.

## Scope
**In scope:**
- `tvm.payback`: payback period and, when a rate is given, discounted payback period, on
  periodic flows (first at t = 0), with linear interpolation inside the period of recovery or
  whole periods, a choice the analyst always states; a series never recovered is a result, not
  an error; a cumulative value that turns negative again after recovery is reported.
- `tvm.profitability_index`: present value of the flows after t = 0 divided by the initial
  investment at t = 0, at one rate per period.
- `tvm.xmirr`: modified internal rate of return of dated flows, with an explicit finance rate
  and reinvestment rate, the day count and the compounding of `tvm.xnpv` and `tvm.xirr`.
- `tvm.equivalent_annual_annuity`: the level payment per period, over the life of the series,
  whose present value equals the NPV of the series.
- `dcf.fcff` and `dcf.fcfe`: an optional entry price, with the NPV and the IRR of the
  acquisition at that price as outputs distinct from the value.

**Out of scope:**
- A rate per period (a curve) or mid-period timing in the four new `tvm.*` methods: they take
  one rate per period and the time origin of `tvm.npv`, as `tvm.npv`, `tvm.irr` and `tvm.mirr`
  do. A curve is a later, additive input.
- Payback on dated flows (an "XPayback"): not asked by #222.
- The least common multiple of lives (replacement chain) approach: the equivalent annual
  annuity answers the same question in one number.
- Capital rationing (choosing a set of projects under a budget with the profitability index):
  an optimisation, not a calculation of one project.
- An entry price for `tv.*`, `coc.*` or the ratios, and exit proceeds other than the terminal
  value of the DCF.
- The implied discount rate of a DCF (the rate at which the DCF value equals a price, with the
  terminal value recomputed at that rate): the other reading of an acquisition return, which
  `analysis.goal_seek` on `/wacc` already computes (decision Q1).

## User stories
- As an analyst, I want the payback and the discounted payback of a plan with the fraction of
  the period stated, so that I can quote "2.6 years" and say how it was computed.
- As an analyst, I want a plan that never recovers its investment within the horizon to say so,
  so that I do not read a missing number as zero.
- As an analyst, I want the profitability index beside the NPV, so that I can rank projects of
  different sizes under a budget.
- As an analyst of a private equity fund, I want a MIRR on calendar dates with the fund's
  financing and reinvestment rates, so that I can report a return that does not assume
  reinvestment at the IRR.
- As an analyst comparing two machines with different lives, I want the equivalent annual
  annuity of each, so that I compare like with like.
- As an analyst of an acquisition, I want to give the price asked to the DCF and read the NPV and
  the IRR of buying at that price, next to the value and never in place of it.
- As an AI agent, I want every convention, default and value not computed reported with its
  reason, and every refusal to name the field to change, so that I can explain the result and
  correct my call without guessing.

## Requirements (EARS)

### A. Payback and discounted payback (`tvm.payback`)
- **R1** — WHEN given periodic `cash_flows` $CF_0, \ldots, CF_n$, the first at $t = 0$, and
  `interpolation`, THE ENGINE SHALL return the cumulative cash flow
  $C_k = \sum_{t \le k} CF_t$ of every period and the payback period: the first period $k$
  after the first negative cumulative cash flow at which $C_k \ge 0$. With `interpolation`
  `linear` the payback period is $(k - 1) + (-C_{k-1}) / CF_k$; with `whole_period` it is $k$.
  A cumulative cash flow that reaches exactly zero at $k$ gives $k$ under both options.
- **R1a** — `interpolation` SHALL be a required input with the values `linear` and
  `whole_period` and no default (maintainer decision of 2026-12-19, which supersedes the
  earlier "linear by default"). IF it is missing, THEN THE ENGINE SHALL return `FM-E001` with
  `reason` `missing` at `/interpolation` and both values in `expected`; an unknown value is
  `FM-E001` `enum`. The choice is reported in `explain.conventions` as given.
- **R2** — WHEN `rate` is given, THE ENGINE SHALL also return the present value of every flow,
  $PV_t = CF_t / (1 + r)^t$, computed by the shared present value function (SPEC-0015 R5) so
  that each equals the present value of `tvm.npv` at the same rate, the cumulative present value
  of every period, and the discounted payback period, defined as in R1 on the present values.
- **R3** — IF the cumulative cash flow (or the cumulative present value) never reaches zero
  after it first became negative, within the horizon given, THEN THE ENGINE SHALL return the
  payback period (or the discounted payback period) as `null`, `recovered` (or
  `discounted_recovered`) as `false`, an entry of `diagnostics.not_computed` with the reason
  code `not_defined` and a reason that states the cumulative value at the last period, and one
  line of `explain.conventions`. It SHALL NOT return an error, and SHALL NOT return the horizon
  or zero in place of the payback period.
- **R4** — IF `cash_flows` holds no negative amount (all zero included), THEN THE ENGINE SHALL
  return `FM-E006` at `/cash_flows` (nothing to recover). IF the first non-zero flow is
  positive, THEN THE ENGINE SHALL return `FM-E001` with `reason` `sign` at the pointer of that
  flow, `expected` `an outflow (a negative amount): the investment precedes its returns`: the
  payback is defined for an investment followed by its returns. IF `cash_flows` holds more
  than 10,001 flows (more than 10,000 periods after t = 0, the limit of
  `tvm.equivalent_annual_annuity`), THEN THE ENGINE SHALL return `FM-E001` with `reason`
  `length` at `/cash_flows` (second review of #496, N1).
- **R5** — WHEN the payback is recovered, THE ENGINE SHALL keep the payback period of R1 (the
  first recovery) and SHALL return `cumulative_negative_again`, `true` when the cumulative
  cash flow falls below zero in a later period of the horizon and `false` otherwise, and
  `cumulative_negative_again_period`, the first such later period, or `null` when there is none;
  with a `rate`, the same two fields on the cumulative present values
  (`discounted_cumulative_negative_again`, `discounted_cumulative_negative_again_period`). WHEN
  the cumulative value turns negative again, THE ENGINE SHALL add one line to
  `explain.conventions` naming the period and the cumulative value there. WHEN the payback is
  not recovered (R3), both fields SHALL be `null` and listed in `diagnostics.not_computed` with
  the reason code `not_applicable`. No warning code is added (maintainer decision of
  2026-12-19).

### B. Profitability index (`tvm.profitability_index`)
- **R6** — WHEN given `rate` and `cash_flows` with at least two flows, THE ENGINE SHALL return
  the present value of the flows after $t = 0$, $PV_{1..n} = \sum_{t=1}^{n} CF_t / (1 + r)^t$,
  each present value computed by the shared present value function, the initial investment
  $I_0 = -CF_0$, the profitability index $PI = PV_{1..n} / I_0$, and the NPV
  $PV_{1..n} - I_0$, equal to the `npv` of `tvm.npv` with the same input.
- **R7** — IF $CF_0$ is not negative (zero included), THEN THE ENGINE SHALL return `FM-E001`
  with `reason` `sign` at `/cash_flows/0`, `expected` `an amount less than 0 (the initial
  investment, an outflow)`. Later flows of either sign are accepted and enter
  $PV_{1..n}$ with their sign (maintainer decision on #222: present value of the future flows
  over the initial investment).

### C. XMIRR (`tvm.xmirr`)
- **R8** — WHEN given dated `cash_flows` `{date, amount}` in any order, a `finance_rate`, a
  `reinvest_rate`, a `day_count` and a `compounding`, THE ENGINE SHALL net the flows of each
  instant (amendment A, R23: the flows whose year fractions from the earliest date are equal),
  take the earliest date $D_0$ as the time origin and the latest date $D_N$ as the
  horizon, every date given counting, an instant whose flows net to zero included, as a leading
  or trailing zero period counts in `tvm.mirr` (maintainer decision of 2026-12-19, Q8); WHEN the
  flows of the instant of $D_0$ or $D_N$ net to zero, THE ENGINE SHALL add the warning
  `FM-W019`, at the first flow of that instant, naming the date and its effect on the rate (an earlier origin moves
  the XMIRR towards the finance rate, a later horizon towards the reinvestment rate); and
  return
  $PV^{-} = \sum_{CF_j < 0} CF_j \, / \, G_{\text{fin}}(\tau(D_0, D_j))$,
  $FV^{+} = \sum_{CF_j > 0} CF_j \, G_{\text{re}}(\tau(D_j, D_N))$ and
  $XMIRR = \Phi\big(FV^{+} / (-PV^{-}),\ \tau(D_0, D_N)\big)$, where $\tau$ is the year fraction
  of the day count, $G(t) = (1 + r/m)^{m t}$ or $e^{r t}$ the compounding factor of
  `tvm.xnpv`, and $\Phi(q, T)$ the rate of the chosen compounding that grows 1 into $q$ over
  $T$ years: $q^{1/T} - 1$ annual, $m (q^{1/(m T)} - 1)$ with $m$ periods a year,
  $\ln(q) / T$ continuous. Every discounted and compounded flow goes through the shared present
  value function, and the root or the logarithm through the powers of rates (ADR 0019 P1); the
  growth $q$ is the quotient of the sums before their rounding (amendment A, R24), as
  `tvm.mirr` version 4 computes it.
- **R8a** — THE ENGINE SHALL net the flows of each instant before it reads their signs, as
  `tvm.xirr` does, with the same netting function (maintainer decision of 2026-12-19, amended
  by A-D1 of 2026-12-25), and SHALL report the netting in `explain`: one step for every instant
  that holds more than one flow, labelled with its dates, with the amounts given and their net
  written out (for example `-100 + 40 = -60`), and one line of `explain.conventions` stating
  that flows of the same instant are netted and how many instants were netted. The output
  `flows` lists one entry per instant, with the net amount (R23).
- **R9** — THE ENGINE SHALL compute the time of a positive flow to the horizon as the year
  fraction from its date to $D_N$, $\tau(D_j, D_N)$, never as $\tau(D_0, D_N) - \tau(D_0, D_j)$,
  and SHALL report this in `explain.conventions` (the two differ under the 30/360 day counts at
  the end of a month and under Actual/Actual (ISDA) across years).
- **R10** — WHEN every year fraction is a whole number and the compounding is annual (for
  example yearly dates under `thirty_360`), THE ENGINE SHALL return the same `xmirr`,
  `pv_negative_flows` and `fv_positive_flows` as `tvm.mirr` with the same amounts in date order,
  digit for digit.
- **R11** — IF, after the flows of each instant are netted, `cash_flows` has no positive or no
  negative amount, THEN THE ENGINE SHALL return `FM-E006`, with the message saying whether the
  netting removed the missing sign (as `tvm.xirr`). IF the dates span no period under the day
  count ($\tau(D_0, D_N) = 0$: every flow on one instant, which every day count gives for flows
  of one date and the 30/360 day counts also for the 30th and the 31st of a month; amendment A,
  R26), THEN THE ENGINE SHALL return `FM-E001` with `reason` `range`
  at `/cash_flows`, `/day_count` in `pointers`, a message saying that the dates span no period
  under the day count and a fix naming the dates and the day count to change (maintainer
  decision of 2026-12-19, Q7; wording of R32). Every input error is reported in one report
  (ADR 0014 G5), the zero horizon beside `FM-E006` (R26). IF `finance_rate` or `reinvest_rate` is at
  or below $-m$, THEN THE ENGINE SHALL return `FM-E003` at the rate, with `/compounding` in
  `pointers` when given; both rates are checked before any calculation.

### D. Equivalent annual annuity (`tvm.equivalent_annual_annuity`)
- **R12** — WHEN given `rate` and `cash_flows` with at least two flows, THE ENGINE SHALL return
  the NPV of the series as `tvm.npv` computes it, the life $n$ (the number of periods after
  $t = 0$, trailing zero flows included), the ordinary annuity factor
  $AF = [1 - (1 + r)^{-n}] / r$ ($AF = n$ when $r = 0$) as `tvm.annuity` computes its factor
  (SPEC-0015 R11, R12), and the equivalent annual annuity $EAA = NPV / AF$: the level payment
  at the end of each period whose present value is the NPV.
- **R13** — THE ENGINE SHALL report in `explain.conventions` that the payments of the annuity
  are at the end of each period, that "annual" names the period of the flows (a year when the
  periods are years), and that the life is the number of periods given.

### E. Entry price in the DCF (`dcf.fcff`, `dcf.fcfe`)
- **R14** — WHEN `entry_price` is given with its basis, THE ENGINE SHALL return, beside the
  value and never in place of it, an `acquisition` block with the price, its basis, the value
  compared (the `enterprise_value` or the `equity_value` of the same result), the NPV of the
  acquisition (value compared minus entry price) and its IRR. Every other output of the method
  SHALL be identical, digit for digit, to the result of the same input without `entry_price`.
- **R15** — THE ENGINE SHALL compute the IRR of the acquisition on the flows of the DCF as
  computed: at $t = 0$ the amount $-\text{entry price} + (\text{value compared} -
  \text{value of the discounted flows})$, which carries the bridge lines at the valuation date;
  the flow of each period at its discounting time (end of period, or $k - 0.5$ under mid-period
  timing); and the terminal value at its discounting time, as a fixed inflow: the terminal value
  computed at the WACC (at the cost of equity in `dcf.fcfe`) by the DCF, never recomputed at a
  trial rate. The IRR is the rate at which the present value of these flows, the price
  included, is zero: the value of the flows minus the price (maintainer decision of
  2026-12-19). THE ENGINE SHALL state in `explain.conventions` that the terminal value enters
  as a fixed inflow and that the other reading, the discount rate at which the DCF value with
  its terminal value recomputed equals the price, is `analysis.goal_seek` on `/wacc` (on
  `/cost_of_equity` in `dcf.fcfe`). The solver, its
  grid, its tolerance, its iteration cap and its uniqueness rule SHALL be those of `tvm.irr`
  (SPEC-0002 R9, SPEC-0015 R3), with every evaluation through the shared present value function,
  and the result SHALL report `uniqueness_verified`, `solver`, `iterations`, `tolerance` and the
  NPV at the rate found.
- **R16** — IF the IRR of the acquisition cannot be isolated (several rates, a repeated root
  possible, no negative or no positive flow, or no convergence), THEN THE ENGINE SHALL return it
  as `null` with an entry of `diagnostics.not_computed` with the reason code `not_defined`, a
  reason that names the condition (and the intervals found, as the message of `FM-E011` does),
  and SHALL still return the value, the NPV of the acquisition and every other output. It SHALL
  NOT refuse the DCF for it. IF the NPV of the acquisition or a flow of its IRR exceeds the decimal range,
  THEN THE ENGINE SHALL return that field `null` with the reason code `out_of_range`,
  `/entry_price` and the bridge lines given that set its size in `inputs_to_change_pointers`,
  and every other output of the DCF as without the price (code review of #496, B1). The IRR is
  a rate per period in the terms of the cash flows, as `cash_flow_terms`; the starting point of
  its solver is fixed at 0.1.
- **R17** — IN `dcf.fcff`, IF `entry_price` is given without `entry_price_basis`, THEN THE
  ENGINE SHALL compute every other output and return the NPV and the IRR of the acquisition as
  `null`, with a `not_computed` entry with the reason code `choice_required` and `permitted`
  `[{pointer: "/entry_price_basis", values: ["enterprise", "equity"]}]`. IN `dcf.fcfe` the basis
  is `equity`, a documented default listed in `meta.defaults_applied`, and `enterprise` is
  `FM-E019` (enterprise and equity measures mixed) at `/entry_price_basis`.
- **R18** — IF `entry_price` is zero or negative, THEN THE ENGINE SHALL return `FM-E001` with
  `reason` `range` at `/entry_price`, `expected` `an amount greater than 0`. IF
  `entry_price_basis` is given without `entry_price`, THEN THE ENGINE SHALL return `FM-E001` with
  `reason` `requires` at `/entry_price_basis`.

### F. Common rules
- **R19** — THE four new methods SHALL be registered at method version 1 with status `preview`
  (ADR 0012) and listed in `specs/method-evidence.yaml`. `dcf.fcff` SHALL stay at version 5 and
  `dcf.fcfe` at version 3: `entry_price` and `entry_price_basis` are new optional inputs and
  `acquisition` a new output field, additive under ADR 0014 G8, and no number of an input
  without `entry_price` changes (R14).
- **R20** — THE ENGINE SHALL compute every present value and every compounded value of this
  spec in the shared present value function, and every power, root and logarithm in the powers
  of rates (ADR 0019 P1); it SHALL add no arithmetic of its own for them. Every present value, compounded value,
  cumulative value (amendment A, R25) and quotient of R1, R6 and R12 shown is rounded once; the
  NPV of R6 and R12 is the exact sum of the present values shown, rounded once (the totals rule,
  R42), and $PV_{1..n}$ of R6 the exact sum of the exact present values, rounded once (R38).
  In `tvm.payback` the recovery of R1 and the cumulative value negative again of R5 SHALL be
  decided on the sign of the exact cumulative value, held as a rational by the shared present
  value function, never on the sum of the rounded values shown; the linear period of R1 SHALL
  be computed from the same exact values and rounded once; a linear period below the decimal
  precision SHALL be `null` with the reason code `out_of_range`, never 0 (audit D1 and code
  review of #496, orchestrator decision of 2026-12-19). The exact values SHALL take memory
  linear in the horizon: a sign is read on the value shown when its error bound decides it,
  and the exact value is computed only where it decides (second review of #496, N1).
- **R21** — Every result SHALL list in `explain.conventions` the time origin, the interpolation
  or the timing, the day count and the compounding where they apply, every default applied,
  and every output not computed with its reason; and `explain.steps` SHALL show every number the
  user sees with the numbers substituted (each present value as a division, as SPEC-0015 R9).
- **R22** — THE errors of this spec SHALL use the existing codes where the condition exists
  (`FM-E001`, `FM-E002`, `FM-E003`, `FM-E006`, `FM-E008`, `FM-E009`, `FM-E019`), located by
  JSON pointer as ADR 0014 G5 states. No new error code is introduced. A value beyond the
  decimal range SHALL be `FM-E008` at the input that drives it, as for `tvm.npv`, `tvm.xnpv`
  and `tvm.mirr`.

### G. Amendment A of 2026-12-25 — promotion review and audit (#556)
Approved by the maintainer on 2026-12-25, issue #556: decisions A-D1 and A-D2 below, and every
finding of the promotion numerical audit (`numerical-auditor`, 2026-12-24, findings F1 to F10)
and of the promotion code review (`code-reviewer`, 2026-12-25, findings B1 to B3, S1 to S4 and
N1 to N4) of the four methods at `8acb85f`, fixed in the same pull request. The four methods
stay at version 1: each `schemas/<method>/history.json` records version 1 as `unreleased`, so
the changes below are made in place (ADR 0014 G8 applies to released versions). The precision
defect of `tvm.mirr` is fixed by the amendment of 2026-12-25 of SPEC-0015 (section G, `tvm.mirr` version 4); `tvm.xmirr`
follows it (R24). Where a requirement above is superseded, its text is rewritten to agree and
names this amendment.

Decisions of the maintainer of 2026-12-25:
- **A-D1** — `tvm.xmirr` nets the flows that fall at the same instant under the day count, as
  `tvm.xirr` does, not only the flows of the same date: one netting function serves both
  methods, and the flows of one instant share the same year fraction to the horizon.
- **A-D2** — `tvm.mirr` takes a new version that computes the growth, and the rate, from the
  sums before their rounding, rounded once; a value too small is reported as below the
  precision, never as beyond the decimal range. `tvm.xmirr` takes the same path, so R10 (equal
  to `tvm.mirr` digit for digit) holds with the new version of `tvm.mirr`.

- **R23** — Netting by instant (A-D1, supersedes the netting "of each date" of R8, R8a and R11).
  THE ENGINE SHALL measure every date of `tvm.xmirr` from the earliest date $D_0$ under the day
  count and SHALL net the flows whose year fractions $\tau(D_0, D_j)$ are equal, exactly as
  rationals: one instant. The netting function SHALL be the one of `tvm.xirr` (one
  implementation for both methods). The instants are listed in time order; an instant takes
  its earliest date as its `date`, the year fraction of that date from $D_0$ and the year
  fraction from that date to the horizon $D_N$, which every flow of the instant shares. The
  explain step of an instant with more than one flow is labelled with every date of the instant
  and writes the netting (R8a); the convention line counts the instants netted and says that
  flows of one instant are netted, as `tvm.xirr` does. `FM-W019` and the horizon of R8 read the
  instants. A sum of one instant beyond the decimal range is `FM-E008` at `/cash_flows`, with
  `/day_count` in `pointers` when it is given, as `tvm.xirr` reports it.
- **R24** — Growth from the sums before their rounding (A-D2; review B2; supersedes the last
  sentence of R8). THE ENGINE SHALL compute $q = FV^{+} / (-PV^{-})$ of `tvm.xmirr` from the
  sums of the values of the shared present value function before their one rounding, never from
  the sums shown, and SHALL compute $\Phi(q, T)$ from it, rounded once, by the one function that
  `tvm.mirr` version 4 uses (SPEC-0015 R20, R21). Each discounted or compounded value is
  rounded once; `pv_negative_flows` and `fv_positive_flows` are the exact sums rounded once
  (R38). A rate whose magnitude is
  below half of $10^{-28}$ SHALL be returned as 0 with its explain step marked "below the decimal
  precision" and one line of `explain.conventions`; a rate beyond the decimal range is `FM-E008`
  (R27). A sum shown that is below the precision is 0 with its step so marked, and the rate
  still computed from the sum before the rounding. No condition of the precision SHALL be
  reported as "exceeds the decimal range".
- **R25** — Cumulative values rounded once (audit F1; supersedes the cumulative values of R1,
  R2 and R20). THE ENGINE SHALL return each value of `cumulative_cash_flows` and
  `cumulative_present_values` as the exact cumulative value $C_k = \sum_{t \le k} CF_t$ (or
  $\sum_{t \le k} CF_t / (1 + r)^t$) rounded once, never as the decimal sum of the values shown;
  the recovery, the cumulative value negative again and the linear period SHALL be decided and
  computed from the same exact values, so a decision and the value shown never disagree in
  sign. A cumulative value whose magnitude is below half of $10^{-28}$ is shown as 0 with its
  explain step marked "below the decimal precision" and its sign stated where a decision or a
  reason reads it. The explain step of each cumulative value writes the cumulative value of the
  period before and the value of the period, as shown, and its value; one line of
  `explain.conventions` states that each cumulative value is the exact sum rounded once and may
  differ in its last digit from the sum of the rounded values written in its step. The cost of
  R20 holds: each value is first computed at the fixed working width with a proven error bound
  (ADR 0019 P2), and exactly only where the bound does not decide its rounding or its sign. A
  cumulative value beyond the decimal range is `FM-E008` at the flow of its period, with
  `/rate` in `pointers` for the present values.
- **R26** — Every input error of `tvm.xmirr` in one report (audit F3; supersedes the zero-horizon
  sentence of R11). IF the instants span no period ($\tau(D_0, D_N) = 0$), THEN THE ENGINE SHALL
  report the `FM-E001` `range` of R11 whatever the other errors, `FM-E006` included. A zero
  horizon is possible under any day count when every flow falls on one instant (every flow on
  one date), and under the 30/360 day counts also for different dates (the 30th and the 31st of
  a month).
- **R27** — `FM-E008` of `tvm.xmirr` located (audit F4). A discounted or compounded value of an
  instant beyond the decimal range SHALL be `FM-E008` at `/cash_flows/k`, `k` the index of the
  first flow of the instant, with the rate applied in `pointers`; its message SHALL name the
  value (the present value at $D_0$ of a negative net amount, or the value at $D_N$ of a positive
  one) and its fix the amount, the rate and the two dates that set the time. A sum beyond the
  range SHALL be `FM-E008` at `/cash_flows`, its message naming the sum. A rate $\Phi$ beyond the
  range is set by the dates when the horizon is short: it SHALL be `FM-E008` at `/cash_flows`
  with the pointers of the dates of $D_0$ and $D_N$ (`/cash_flows/i/date`), its message naming
  the XMIRR, its fix naming the two dates and the horizon in years, never the rates alone.
- **R28** — Messages of `tvm.profitability_index` and `tvm.equivalent_annual_annuity` (audit F5).
  An `FM-E008` of either method SHALL name the intermediate value beyond the range: the sum of
  the present values of the future flows, the profitability index, the net present value, the
  annuity factor or the equivalent annual annuity, never "the result".
- **R29** — Distance between the NPV and $PV_{1..n} - I_0$ (audit F6; supersedes the bound of
  the convention of R6; amended by R38 and by R42). THE ENGINE SHALL state in
  `explain.conventions` and on the page the bound it guarantees: the NPV is the exact sum of
  every present value shown, rounded once (R42); $PV_{1..n}$ is the exact sum of the exact
  present values after $t = 0$, rounded once (R38); $I_0 = -CF_0$ is exact. So
  $|NPV - (PV_{1..n} - I_0)|$ is at most half a unit in the last digit of the NPV, plus half a
  unit in the last digit of each present value shown after $t = 0$, plus half a unit in the last
  digit of $PV_{1..n}$: at most $(n + 2)/2$ units in the last digit of the largest of those
  values. Derivation: the NPV is $CF_0 + \sum_{t \ge 1} \widehat{PV}_t$ plus its one rounding,
  each $\widehat{PV}_t$ is the exact $PV_t$ plus its one rounding, and $PV_{1..n}$ is
  $\sum_{t \ge 1} PV_t$ plus its one rounding; the difference is the sum of these $n + 2$
  roundings, each at most half a unit in the last digit of its value.
- **R30** — Schema descriptions (audit F7). A year fraction of `tvm.xmirr`
  (`year_fraction`, `years_to_horizon`, `horizon_year_fraction`) SHALL be described as the
  exact ratio of the day count rounded once to a decimal: at most 28 decimal places and a
  96-bit mantissa, so a value above about 7.92 has fewer decimal places. `payback_period` and `discounted_payback_period` SHALL state that they are
  `null` with `out_of_range` for a linear period below the precision. `recovered` and
  `discounted_recovered` SHALL state the rule of R1: true when the cumulative value, after it
  first fell below zero, is at least zero again within the horizon (false for `[0, -100]`).
- **R31** — Sums with their numbers (audit F8, review S2). Every explain step of a sum that
  `tvm.profitability_index`, `tvm.equivalent_annual_annuity` and `tvm.xmirr` show
  ($PV_{1..n}$, the NPV, $PV^{-}$, $FV^{+}$) SHALL write its terms with the numbers
  substituted, a negative term after the first as a subtraction, through one shared helper.
  `tvm.npv` uses the same helper from version 5 (R39) and `tvm.xnpv` from version 4 (R41). Where the
  value of the step is the exact sum of the
  exact values rounded once (R38), it can differ in its last digit from the sum of the rounded
  terms written, and one line of `explain.conventions` says so; where it is the exact sum of the
  terms written rounded once (R42), a reader who adds them exactly and rounds once gets its
  digits.
- **R32** — The fix of the zero horizon (audit F9) SHALL ask for "dates whose year fraction
  under the day count is above zero, or a day count (`/day_count`) that counts the days between
  them".
- **R33** — Records (audit F10). `specs/method-evidence.yaml` and T15 SHALL record that the
  independent reference of the numerical audit of 2026-12-24 confirms the 26 golden cases of
  the four methods. The pages SHALL name `scripts/reference_capital_budgeting.py` as the 50-digit
  reference written from this spec and committed with the engine, not as independent of it, and
  the audit's reference as the independent check.
- **R34** — Two valuation dates, two fields (review S1). Each entry of `flows` of `tvm.xmirr`
  SHALL replace `value` with `present_value_at_origin` (the present value at $D_0$ of a negative
  net amount) and `value_at_horizon` (the value at $D_N$ of a positive net amount), in currency
  units. The field that does not apply is `null`, listed in `diagnostics.not_computed` with the
  reason code `not_applicable` and the reason (a negative amount is discounted to $D_0$ only, a
  positive amount compounded to $D_N$ only); a net amount of zero has both fields 0.
- **R35** — Conventions of the fields that follow a recovery (review S3). WHEN the payback (or
  the discounted payback) is not recovered, its convention line SHALL name
  `cumulative_negative_again` and `cumulative_negative_again_period` (or the `discounted_`
  pair) as `null` because no period follows a recovery; WHEN it is recovered and the cumulative
  value is never negative again, one line SHALL say that `cumulative_negative_again` is false
  and its period `null`.
- **R36** — Nits (review N1 to N4). The default day count and the default compounding of the
  dated methods SHALL have one definition each, read by `tvm.xnpv`, `tvm.xirr` and `tvm.xmirr`
  and by the schema; `XmirrInput.cash_flows` SHALL state its unit; the paragraph of the XMIRR
  page on every error in one report belongs to its Errors section (both editions); the Python
  helper `xmirr` SHALL carry Examples.
- **R37** — Versions. `tvm.payback`, `tvm.profitability_index` and
  `tvm.equivalent_annual_annuity` SHALL stay at version 1, changed in place while unreleased;
  `tvm.xmirr` moves from version 1 to version 2, because the output fields of R34 are a breaking
  change of its version 1 snapshot on `main`, which the contracts check keeps unchanged even
  before a release (CI of 2026-12-26 on pull request #557, as on #545); `tvm.mirr` moves from version 3 to version 4 (the amendment of 2026-12-25 of
  SPEC-0015), `tvm.npv` from 4 to 5 (R39), `tvm.xnpv` from 3 to 4 (R40) and
  `tvm.present_value` from 3 to 4 (R42); `tvm.irr` from 6 to 7, `tvm.xirr` from 5 to 6,
  `dcf.fcff` from 7 to 8 and `dcf.fcfe` from 5 to 6 (R42: the function their solvers set to
  zero), confirmed by the maintainer on 2026-12-26. `tvm.npv` version 5 and `tvm.xnpv` version
  4 are not yet on `main`, so the totals rule of R42 enters them in place; R19 (the versions of
  the DCF methods at the time of this spec) is superseded by the versions of this requirement.
- **R38** — Class of every value shown, and how its guarantee is met (maintainer answer of
  2026-12-25 on ADR 0019 P1 and P2). Every sum shown by `tvm.mirr`, `tvm.xmirr` and
  `tvm.profitability_index` SHALL be the exact sum of the exact values of its terms, rounded
  once:

  | Value shown | Class (ADR 0019 P1) | Guarantee | How it is met |
  | --- | --- | --- | --- |
  | each present value, discounted or compounded value at a whole number of compounding periods | 1 | correctly rounded | the shared present value function: fixed width with a proven bound, exact fallback (P2) |
  | the same at a fractional time or under continuous compounding (`tvm.xmirr`) | 3 | within one unit of the last digit | the shared function at 256 bits |
  | `pv_negative_flows`, `fv_positive_flows` of `tvm.mirr`; of `tvm.xmirr` when every term is of class 1; `pv_future_flows` of `tvm.profitability_index` | 1 | correctly rounded | the terms added at the fixed width with a proven bound (`ValueSum`); when the bound does not decide the rounding, the exact sum (`wide::Exact`, Horner's rule over the powers of the one period base) is rounded once |
  | `pv_negative_flows`, `fv_positive_flows` of `tvm.xmirr` with a term of class 3 | 3 | within one unit of the last digit | the sum of the terms at 256 bits, each within $2^{-200}$, terms of one sign |
  | each cumulative value of `tvm.payback` | 1 | correctly rounded | R25 |
  | `xmirr`, `mirr` | 3 | within one unit of the last digit | the growth within $2^{-196}$ of the exact quotient (each sum within $2^{-199}$, terms of one sign, the division $u = 2^{-254}$), the root at 256 bits: the proof of `rates::root_rate` and `rates::rate_of_growth` (error of the root below $2^{-186}$ of itself, far below a quarter of the last digit) |
  | the NPV of `tvm.npv`, `tvm.profitability_index`, `tvm.equivalent_annual_annuity`, the XNPV of `tvm.xnpv`, the total of `tvm.present_value` | exact sum of the values shown | the exact sum of the present values shown, rounded once (half to even) | the totals rule (R42): the shared `num::total` (`wide::Exact::sum`), the one implementation of the DCF and ratio methods (SPEC-0001 Decision 34) |
  | the profitability index, the equivalent annual annuity, the linear payback period | 1 | correctly rounded | one division of two values shown (or, for the payback, of exact values) rounded once |

  The pages and `explain.conventions` state these guarantees. The sums of the exact values of
  this table (`pv_negative_flows`, `fv_positive_flows`, `pv_future_flows`, the cumulative values
  of `tvm.payback`) stay as they are under R42: each is a sum used to compute another result
  (the growth of the MIRR, the profitability index, the recovery), so it is the exact sum of the
  exact values, not of the values shown.
- **R39** — `tvm.npv` version 5 (maintainer answer of 2026-12-25). The step "Net present value"
  SHALL write the present values with the numbers substituted through the helper of R31, and
  one line of `explain.conventions` SHALL state how the NPV is formed: the totals rule of R42,
  which supersedes the decimal sum of the first text of this requirement. Apart from R42, no
  number, input field or output field changes;
  `explain` follows G8 against the envelope version (ADR 0014 G4), so the change is not a
  breaking output change under G8; the maintainer gives it a version so that a result carries
  the explain of its version.
- **R40** — `tvm.xnpv` version 4 (maintainer answer of 2026-12-25). The description of
  `year_fraction` SHALL read "the exact ratio of the day count rounded once to a decimal (at
  most 28 decimal places and a 96-bit mantissa, so fewer decimal places above about 7.92
  years)". It is the only description of a released snapshot with the sentence "rounded once
  to 28 decimal places". No number changes.
- **R41** — The sum of `tvm.xnpv` version 4 (maintainer decision of 2026-12-25). The step "Net
  present value" of `tvm.xnpv` SHALL write the present values of the flows with the numbers
  substituted, in the order of `cash_flows`, through the helper of R31 that `tvm.npv` version 5
  uses (R39): a negative term after the first is written as a subtraction. One line of
  `explain.conventions` SHALL state how the XNPV is formed: the totals rule of R42, as R39
  states for the NPV. Apart from R42, no number, input field or output field changes; version 4
  of R40 carries this explain.
- **R42** — The totals rule in the time value of money (maintainer decision of 2026-12-25, the
  rule of SPEC-0001 Decision 34 and SPEC-0007 R17 extended to these methods). Every total that
  the explain shows line by line SHALL be the exact sum of the values shown on its lines, each
  with its sign, rounded once, half to even, to a decimal (at most 28 decimal places, 96-bit
  mantissa), through the shared `num::total` (no new implementation): the NPV of `tvm.npv`
  (version 5) and the NPV that `tvm.profitability_index` and `tvm.equivalent_annual_annuity`
  show, which SHALL stay the `npv` of `tvm.npv` digit for digit (R6, R12); the XNPV of
  `tvm.xnpv` (version 4); the total of `tvm.present_value`, which moves from version 3 to 4: its
  lines are the present values of its steps, and its step "Present value" keeps the formula
  `Σ present values`, as the DCF writes its present value of the explicit flows, so that every
  step of a curve stays bounded (SPEC-0015 decision D24). No partial sum is
  rounded, and none can leave the decimal range when the total fits: only the total is
  `FM-E008`, at `/cash_flows` with the rate field in `pointers`. The convention line SHALL be
  the one of the DCF methods (`num::totals_convention`), naming the total; no line states a
  decimal sum. The function that the solvers of `tvm.irr` and `tvm.xirr` set to zero is this
  total, so `npv_at_irr` stays the `npv` of `tvm.npv` at the rate returned, and `xnpv_at_xirr`
  the `xnpv` of `tvm.xnpv` (SPEC-0015 R10, which covers these two methods). The solver of the
  IRR of an acquisition in `dcf.fcff` and `dcf.fcfe` takes its function from the same sum,
  `PresentValueSum::total` (`dcf/acquisition.rs`), at end of period through the solver of
  `tvm.irr` and at mid period on the flows at their times: that shared implementation, not
  SPEC-0015 R10, is why it changes. `irr`, `xirr`, the IRR of the acquisition and the value at
  the rate can move in their last digits, so these four methods take new versions (R37),
  confirmed by the maintainer on 2026-12-26. The sums of the exact values of R38 are not totals
  of the values shown and keep their rule.

### H. The audit and the review of 2026-12-26 (#556)
Every finding of the numerical audit (`numerical-auditor`, 2026-12-26: B1, S1, N1 to N4) and of
the code review (`code-reviewer`, 2026-12-26: findings 1 to 11) of pull request #557, fixed in
the same pull request; the maintainer decision of 2026-12-26 confirms the versions of R37. The
second review (`code-reviewer`, 2026-12-26, at fccba08: S1, S2 and nits) and the second audit
(`numerical-auditor`, 2026-12-26, at fccba08: A1, A2) are fixed in the same pull request
(R46, R47 and R49 as amended below; the decision on A2 is the orchestrator's, under SPEC-0015
R10).

- **R43** — Exact nets (audit B1). THE ENGINE SHALL net the flows of one instant of `tvm.xirr`
  and `tvm.xmirr` (R23) as the exact sum of their amounts rounded once (`num::total`), never by
  decimal additions each rounded. The amounts have at most 28 decimal places, so a net that is
  not zero never rounds to 0 and keeps the sign of the exact net; the count of sign changes of
  `tvm.xirr`, its proof of uniqueness and the signs read by `tvm.xmirr` use these nets. Only a
  net can exceed the decimal range, never a partial sum. The netting step of `tvm.xmirr` writes
  its terms (R31) and its value is that net. `tvm.xirr` version 6 (R37) carries the change.
- **R44** — Conventions (audit S1, N1, N3). `tvm.irr` version 7, `tvm.xirr` version 6 and the
  IRR of an acquisition (`dcf.fcff` version 8, `dcf.fcfe` version 6) SHALL state in
  `explain.conventions` the function their solver sets to zero: the NPV (or the XNPV) of the
  totals rule, each present value rounded once and their exact sum rounded once. The line of
  the totals rule of `tvm.npv`, `tvm.xnpv`, `tvm.present_value`, `tvm.profitability_index` and
  `tvm.equivalent_annual_annuity` SHALL be one sentence about one total ("the NPV is the exact
  sum of the present values shown, rounded once, a tie to the even last digit"), without the
  rounding convention that another line already states. WHEN the last explicit flow and the
  terminal value of an acquisition fall at one time, THE ENGINE SHALL form that flow as their
  exact sum rounded once and state it in a convention line.
- **R45** — Sums written as subtractions (audit N2, review 5). The cumulative steps of
  `tvm.payback` and the sums of `tvm.mirr` SHALL be written through the helper of R31, a
  negative term after the first as a subtraction (`-70 − 5`, never `-70 + -5`).
- **R46** — Every rate step recomputable from what it writes (review 2; second audit A1;
  constitution II). The step of the rate of `tvm.mirr` and `tvm.xmirr` SHALL write the sums
  shown only when the root of their quotient, computed as the rate is and rounded once, gives
  the rate within one unit of its last digit. Otherwise it SHALL write symbols and its label
  SHALL say that the step takes the exact sums, as SPEC-0015 decision D24 does for a growth
  kept exact: a sum below the precision, shown as 0, is written `FV+` or `−PV−` ("computed from
  the exact FV+", "divided by the exact −PV−"); when no sum is below the precision, both are
  written by their symbols ("computed from the exact FV+ and −PV−"). Never a division by a 0
  shown, nor `ln(0 / x)`, nor numbers that do not give the rate.
- **R47** — Flows that lose a sign when netted (review 1). WHEN the flows of `tvm.xirr` or
  `tvm.xmirr` have both signs as given and lose one when the flows of one instant are netted,
  `FM-E006` SHALL read "after the flows of one instant under the day count are netted", point
  at the dates of the flows netted together and at `/day_count` when it is given, and its fix
  SHALL name those dates and, when an instant holds two dates, the day count. Only the
  instants whose flows have both signs are named (second review S1): an instant of one sign
  cannot have lost a sign by the netting. The description
  of `tvm.xmirr` SHALL say that the flows of one instant under the day count are netted first.
- **R48** — Records and pages (review 3, 6, 7, 9, 11; audit N4). The pages of `tvm.irr` and
  `tvm.xirr` SHALL say that present values below the precision are 0, which flattens the
  function at extreme scales, so the rate returned is then a root of the NPV of the rounded
  present values; the page of `tvm.npv` gives its example with its flows; the precision page
  says that a sum of exact values is written with the rounded terms while its value is the
  exact sum of the exact values rounded once; T14 and T15 stay open until the review and the
  audit of the last round are recorded.
- **R49** — The flows that `tvm.xirr` solves on (second audit A2; orchestrator decision of
  2026-12-26). The function the solver sets to zero SHALL stay the XNPV of the flows as given
  (SPEC-0015 R10), never of the nets. WHEN the solver does not converge and a flow of an
  instant of several flows has a present value beyond the decimal range at a rate of the grid,
  `FM-E005` SHALL name that flow (`pointer` `/cash_flows/k/amount`, the first such flow at the
  first such rate), say that its present value leaves the decimal range at the trial rates,
  and its fix SHALL ask for the flows of that instant netted in one amount, which lets the
  solver evaluate the XNPV there. Reproducer under Actual/Actual (ISDA): −66.9739 on
  2021-08-14, 11304 on 2023-07-01, +7 × 10^28 and −7 × 10^28 on 2026-06-30, 5067.17 on
  2029-10-29 gives `FM-E005` at `/cash_flows/2/amount`; the same flows netted give
  14.314174126752072893238970394. The page of `tvm.xirr` says so in both editions.

## Conventions and parameters
| Convention | Options | Default | Source |
| --- | --- | --- | --- |
| Time origin (`tvm.payback`, `tvm.profitability_index`, `tvm.equivalent_annual_annuity`) | `cash_flows[0]` at $t = 0$, not discounted | fixed | `tvm.npv` (SPEC-0002); `numpy_financial.npv` |
| Payback within the period of recovery (`interpolation`) | `linear` (flows spread evenly in the period), `whole_period` (recovery counted at the end of the period) | none: required input (decision Q3) | maintainer decisions on #222 of 2026-11-08 and 2026-12-19; CFA Institute curriculum, capital budgeting reading (to verify) |
| Payback definition | first period, after the first negative cumulative value, at which the cumulative value is at least zero | fixed; a later negative cumulative value reported in `cumulative_negative_again` and its period (decision Q2) | Brealey, Myers, Allen (to verify); CFA Institute curriculum (to verify) |
| Payback not reached in the horizon | `null`, `recovered: false`, `not_computed` `not_defined` | fixed | maintainer decision on #222 |
| Discounted payback | R1 applied to the present values at `rate`, end of period | computed only when `rate` is given | as above |
| Profitability index | $PV_{1..n} / (-CF_0)$; later outflows inside the numerator | fixed | maintainer decision on #222 |
| XMIRR day count | `act_365_fixed`, `act_360`, `act_act_isda`, `thirty_360`, `thirty_e_360` | `act_365_fixed` | `tvm.xnpv`, `tvm.xirr` (ECMA-376 spreadsheet default); ISDA 2006 §4.16 |
| XMIRR compounding (both rates and the result) | `annual`, `semi_annual`, `four_monthly`, `quarterly`, `bimonthly`, `monthly`, `continuous` | `annual` | `tvm.xnpv`, `tvm.xirr` |
| XMIRR time origin and horizon | earliest and latest date given, a date whose flows net to zero included; a zero net flow at either is warned (`FM-W019`) | fixed (decision Q8) | ECMA-376 MIRR re-dated; `tvm.mirr` (a leading zero period counts) |
| Payback recovery | decided on the exact cumulative value; each cumulative value shown is that exact value rounded once | fixed (R20, R25) | definition of R1 |
| XMIRR time of a positive flow to the horizon | $\tau(D_j, D_N)$ | fixed (R9) | definition of a compounded value over the time between two dates |
| XMIRR flows of the same instant | netted before the signs are read, by the netting function of `tvm.xirr`; the netting shown in `explain` | fixed (decision Q4, A-D1) | `tvm.xirr` |
| XMIRR growth | the quotient of the sums before their rounding; the rate rounded once | fixed (A-D2, R24) | `tvm.mirr` version 4 |
| Equivalent annual annuity | ordinary annuity (end of period) over the life of the series; limit $NPV / n$ at $r = 0$ | fixed | Brealey, Myers, Allen (to verify); CFA Institute curriculum (to verify) |
| Basis of the entry price (`dcf.fcff`) | `enterprise` (compared with `enterprise_value`), `equity` (compared with `equity_value`) | none: a choice (R17) | IVS 104 (value is not price, to verify) |
| Basis of the entry price (`dcf.fcfe`) | `equity` | `equity`, listed in `meta.defaults_applied` | the method values equity only (SPEC-0001) |
| Terminal value in the IRR of the acquisition | a fixed inflow at its discounting time, computed at the WACC (cost of equity in `dcf.fcfe`); the recomputed reading is `analysis.goal_seek` | fixed | decision Q1 (2026-12-19) |
| Bridge lines in the IRR of the acquisition | at $t = 0$, as stated at the valuation date | fixed | SPEC-0001 bridge |
| Rate solver (acquisition IRR) | grid, Newton, bisection, tolerance $10^{-18}$, 200 iterations | fixed | ADR 0008; `tvm.irr` |

No convention above is implicit: every default is in the schema and in
`meta.defaults_applied`; every fixed rule is one line of `explain.conventions`.

## Computability, defaults and checks
| Output | Inputs it needs | When an input is missing | Checks it takes part in |
| --- | --- | --- | --- |
| `tvm.payback` `/value/cumulative_cash_flows`, `/value/payback_period`, `/value/recovered` | `/cash_flows`, `/interpolation` | `cash_flows` missing: `FM-E001` `missing`; empty: `FM-E002`. `interpolation` missing: `FM-E001` `missing` at `/interpolation` (required, no default: decision Q3). Not recovered: `null` with `not_defined` (R3) | none |
| `tvm.payback` `/value/cumulative_negative_again`, `/value/cumulative_negative_again_period` (and the `discounted_` pair) | as the payback period it follows (with `/rate` for the discounted pair) | payback not recovered: `null`, `not_applicable` (R5); `rate` not given: the discounted pair `null` with `missing_input`, as the row below | none |
| `tvm.payback` `/value/present_values`, `/value/cumulative_present_values`, `/value/discounted_payback_period`, `/value/discounted_recovered` | `/cash_flows`, `/rate` | `rate` not given: `null`, listed in `not_computed` with `missing_input`, `missing_any_of` `[["/rate"]]`; the undiscounted payback is still returned. Not recovered: `null` with `not_defined` (R3) | none |
| `tvm.profitability_index` `/value/profitability_index`, `/value/pv_future_flows`, `/value/initial_investment`, `/value/npv`, `/value/present_values` | `/rate`, `/cash_flows` (at least two, the first negative) | either missing: `FM-E001` `missing` (no output without both: minimum input) | `npv` equals `tvm.npv` (AC) |
| `tvm.xmirr` `/value/xmirr`, `/value/pv_negative_flows`, `/value/fv_positive_flows`, `/value/horizon_year_fraction`, `/value/flows` | `/cash_flows`, `/finance_rate`, `/reinvest_rate` | any of them missing: `FM-E001` `missing` (no output without all three); `day_count`, `compounding` not given: documented defaults `act_365_fixed`, `annual` (ECMA-376, as `tvm.xnpv`), in `meta.defaults_applied`; dates that span no period under the day count: `FM-E001` `range` at `/cash_flows` (R11) | equals `tvm.mirr` on whole year fractions (R10) |
| `tvm.equivalent_annual_annuity` `/value/equivalent_annual_annuity`, `/value/npv`, `/value/annuity_factor`, `/value/life_periods` | `/rate`, `/cash_flows` (at least two) | either missing: `FM-E001` `missing` | `npv` equals `tvm.npv`; `annuity_factor` equals `tvm.annuity` ordinary `factor` (AC) |
| `dcf.fcff`, `dcf.fcfe` `/value/acquisition` | `/entry_price` | not given: `acquisition` is `null`, no `not_computed` entry (nothing was asked) | none |
| `dcf.fcff` `/value/acquisition/npv`, `/value/acquisition/irr` | `/entry_price`, `/entry_price_basis`, the inputs of the DCF | basis not given: `null`, `choice_required` with `permitted` (R17); IRR not isolated: `null`, `not_defined` (R16) | `npv` equals value compared minus price; the IRR equals `tvm.irr` on the flows of R15 at end-of-period timing (AC) |
| `dcf.fcfe` `/value/acquisition/npv`, `/value/acquisition/irr` | `/entry_price`, the inputs of the DCF | basis not given: documented default `equity` (the only basis of the method), in `meta.defaults_applied`; IRR not isolated: `null`, `not_defined` (R16) | as above |

Rules: no missing input is read as zero; `rate` of `tvm.payback` is the only input whose absence
leaves an output not computed; a default of this table never decides a headline result by
itself (ADR 0014 G10.2), because each needs the flows the user gives.

## Acceptance criteria
- [x] **AC1** (R1) — Golden case `tests/golden/tvm.payback/conventional-linear.yaml`: flows
  −1000, 300, 400, 500, 200 with `interpolation` `linear`; cumulative −1000, −700, −300, 200,
  400; payback 2.6 (exact, $2 + 300/500$); with `whole_period`, 3
  (`conventional-whole-period.yaml`). Source: the arithmetic written out in the file;
  cross-check with the 50-digit reference.
- [x] **AC1a** (R1a) — The flows of AC1 without `interpolation` return `FM-E001` `missing` at
  `/interpolation` with `linear` and `whole_period` in `expected`, and nothing in
  `meta.defaults_applied`; `interpolation` `whole_periods` returns `FM-E001` `enum`.
- [x] **AC2** (R1) — A cumulative value of exactly zero at period 3 gives 3 under both options;
  an investment spread over two periods (−600, −400, 300, 400, 500) measures the payback from
  $t = 0$.
- [x] **AC3** (R2) — Golden case `tvm.payback/discounted-10-percent.yaml`: the flows of AC1 at
  0.10, `interpolation` `linear`: every present value equals the present value of `tvm.npv` at 0.10, digit for digit;
  discounted payback about 3.154, the exact value from the 50-digit reference
  (`scripts/reference_npv_irr.py` or a new `scripts/reference_capital_budgeting.py`) written in
  the file, tolerance $10^{-20}$.
- [x] **AC4** (R3) — Flows −1000, 300, 300: `payback_period` `null`, `recovered` `false`, one
  `not_computed` entry at `/value/payback_period` with `not_defined` and the cumulative value
  −400 in the reason, the convention line present, no error. The same with a rate for the
  discounted payback, while the undiscounted one is recovered (−1000, 600, 500 at 0.20).
- [x] **AC5** (R4) — Flows 0, 0 and flows 100, 200 return `FM-E006` at `/cash_flows`; flows 100,
  −300, 400 return `FM-E001` `sign` at `/cash_flows/0`.
- [x] **AC6** (R5) — Flows −1000, 600, 600, −500, 100 with `linear`: cumulative −1000, −400, 200,
  −300, −200; payback $1 + 400/600$, `recovered` `true`, `cumulative_negative_again` `true`,
  `cumulative_negative_again_period` 3, and the convention line naming period 3 and −300. The
  flows of AC1: `cumulative_negative_again` `false` and its period `null`. The flows of AC4:
  both `null`, each with a `not_applicable` entry. No warning in `diagnostics.warnings`.
- [x] **AC7** (R6) — Golden case `tvm.profitability_index/ten-percent.yaml`: the flows of AC1 at
  0.10: $PV_{1..4}$ about 1115.5659, PI about 1.1155659, NPV equal to `tvm.npv` at 0.10, digit
  for digit; cross-check `numpy_financial.npv(0.1, [0, 300, 400, 500, 200]) / 1000` within
  $10^{-9}$.
- [x] **AC8** (R7) — $CF_0 = 0$ and $CF_0 = 500$ return `FM-E001` `sign` at `/cash_flows/0`; a later
  outflow (−1000, 800, −200, 700) is accepted and enters the numerator with its sign.
- [x] **AC9** (R8, R10) — Golden case `tvm.xmirr/ecma-376-mirr-yearly-dates.yaml`: the ECMA-376
  MIRR example (−120000, 39000, 30000, 21000, 37000, 46000; finance 0.10, reinvestment 0.12)
  dated 1 January of six consecutive years under `thirty_360`, annual compounding: 0.126094 as
  published to six decimals, and `xmirr`, `pv_negative_flows`, `fv_positive_flows` equal to
  `tvm.mirr` digit for digit. The same with the first three years (−0.048045) and reinvestment at
  0.14 (0.134759).
- [x] **AC10** (R8, R9) — Golden case `tvm.xmirr/irregular-dates-act-365.yaml`: the five flows of
  the ECMA-376 XIRR example (2008-01-01 to 2009-04-01) with finance 0.10 and reinvestment 0.12,
  `act_365_fixed`; expected from the 50-digit reference with the formula written in the file,
  tolerance $10^{-19}$. A second case under `thirty_360` with a flow on 31 January shows
  $\tau(D_j, D_N)$ used, not the difference of R9.
- [x] **AC11** (R8) — With `monthly` and `continuous` compounding, the result is the rate of that
  compounding of R8, from the reference; converting it with `rates.convert` to annual gives the
  annual-compounding result within one unit of its last digit.
- [x] **AC11a** (R8a) — Golden case `tvm.xmirr/same-date-flows-netted.yaml`: the flows of AC10
  with a second flow of +40 on the date of the first outflow: the result equals that of AC10
  with the outflow reduced by 40, digit for digit; `flows` has one entry for that date with the
  net amount; the explain shows the step `-10000 + 40 = -9960` and the convention line counts
  one netted date.
- [x] **AC12** (R11) — Flows of one sign after netting (−100 and +100 on the same date, +50 later)
  return `FM-E006` naming the netting; a `finance_rate` of −1 (annual) returns `FM-E003` at
  `/finance_rate`, and both rates out of range give two entries in `errors`.
- [x] **AC13** (R12) — Golden case `tvm.equivalent_annual_annuity/ten-percent-four-periods.yaml`:
  the flows of AC1 at 0.10: NPV equal to `tvm.npv`, `annuity_factor` equal to the `factor` of
  `tvm.annuity` (payment 1, rate 0.10, 4 periods, ordinary), EAA about 36.4577 from the
  reference; cross-check `-numpy_financial.pmt(0.1, 4, npv)` within $10^{-9}$. Rate 0 gives
  $NPV / n$ with its own explain step.
- [x] **AC14** (R12) — Two projects of lives 3 and 5 at the same rate (a chained case): EAA
  ranks them as the replacement chain over 15 periods does, each EAA equal to
  NPV(chain) / AF(15) within one unit of its last digit.
- [x] **AC15** (R14, R15) — Golden case `tests/golden/dcf.fcff/entry-price-enterprise.yaml`
  (chain with `tvm.irr`, ADR 0014 G9): a three-period DCF, end of period, one WACC, a Gordon
  terminal value, a net financial position and non-operating assets, with an entry price on the
  enterprise basis. Every output except `acquisition` equals the case without the price, digit
  for digit; `acquisition.npv` equals `enterprise_value` minus the price; `acquisition.irr`
  equals the `irr` of `tvm.irr` on the flows of R15, digit for digit, and
  `numpy_financial.irr` on the same flows within $10^{-9}$. The terminal value in those flows
  is the `terminal` value at N of the same result; the convention line names
  `analysis.goal_seek` on `/wacc` as the other reading.
- [x] **AC15a** (R15) — For the same DCF, `analysis.goal_seek` on `/wacc` with the target
  `enterprise_value` equal to the price returns a rate that differs from `acquisition.irr`
  whenever the terminal value depends on the rate: the two readings are distinct and both are
  reachable.
- [x] **AC16** (R15) — The same DCF on the `equity` basis: the flow at $t = 0$ carries the net
  financial position; and under `mid_period` timing the IRR is from the 50-digit reference with
  the times $k - 0.5$, tolerance $10^{-17}$.
- [x] **AC17** (R16) — An entry price so low that no outflow remains, and flows that give two
  rates, each return the value with `acquisition.irr` `null` and a `not_defined` entry, never
  an error.
- [x] **AC18** (R17) — `dcf.fcff` with `entry_price` and no basis: `npv` and `irr` `null`,
  `choice_required` with `permitted`; `dcf.fcfe` with no basis: `equity` in
  `meta.defaults_applied`; `dcf.fcfe` with `enterprise`: `FM-E019` at `/entry_price_basis`.
- [x] **AC19** (R18) — `entry_price` 0 and −5 return `FM-E001` `range`; `entry_price_basis` alone
  returns `FM-E001` `requires`.
- [x] **AC20** (R19) — `schemas/<method>/history.json` (ADR 0020) shows version 1 of each of the
  four new methods, and those of `dcf.fcff` and `dcf.fcfe` show no new version;
  `scripts/schema_snapshots.py --diff-against` the base branch reports the DCF changes as additive; every existing golden case of `dcf.fcff` and
  `dcf.fcfe` passes unchanged.
- [x] **AC21** (R20) — The review checklist and a unit test per method show that every present
  value, compounded value, power, root and logarithm of this spec is a call to the shared
  present value function or to the powers of rates; the explain names the shared formula.
- [x] **AC22** (R21) — One unit test per method asserts the convention lines, the defaults in
  `meta.defaults_applied` and the explain steps with the numbers substituted.
- [x] **AC23** (R22) — The coverage test of the code catalogue observes each code of this spec for
  each new method, with its reason; `docs/en/reference/errors.md` lists the new methods under
  each code.
- [x] **AC24** — For every row of the computability table, one case with the input missing, and
  for every documented default, one case that shows it in `meta.defaults_applied`.
- [x] **AC25** (R23) — `tvm.xmirr` under `thirty_360` with −100 on 2020-01-30, +50 on 2020-01-31
  and +100 on 2021-01-30: the first two flows are one instant, netted to −50, and `xmirr` is 1
  (closed form: $100 / 50 = 2$ over one year); `flows` has two entries, the first dated
  2020-01-30 with the amount −50; the netting step names both dates and writes `-100 + 50`;
  the convention counts one instant netted. `tvm.xirr` on the same flows still counts its sign
  changes on the same instants (its tests unchanged).
- [x] **AC26** (R24, SPEC-0015 R20) — `tvm.xmirr` with +1 on 1900-01-01 and −1 on 2199-12-31 under
  `act_365_fixed`, annual compounding, reinvestment 0.1: finance 0.2 gives 0.32 and finance 0.3
  gives 0.43 (closed form: $q = (1.1 \times (1 + f))^{T}$, so the rate is
  $1.1 (1 + f) - 1$; reference `scripts/reference_capital_budgeting.py`), within one unit of the
  last digit, never `FM-E008`.
- [x] **AC27** (R24) — `tvm.xmirr` with −100 on 2020-01-01, +1e-20 on 2020-01-02 and 0 on
  2030-01-01, finance 0.1, reinvestment −0.99: `fv_positive_flows` is 0 with its step marked
  below the precision, `xmirr` is about −0.99993656130662306393446212 from the 50-digit
  reference (within one unit of the last digit), `FM-W019` at the last date; no error.
- [x] **AC28** (R25) — The golden cases `discounted-exact-break-even-whole-period` and
  `discounted-exact-break-even-ten-percent` show the cumulative present value 0 at the period of
  recovery (3 and 2), where the sum of the rounded values gives −0.0000000000000000000000000001
  or a value of the same order; every cumulative value of every golden case of `tvm.payback`
  equals the exact cumulative value of the reference rounded once; a unit test shows a
  cumulative value below the precision shown as 0, marked, with the recovery decided on its
  sign.
- [x] **AC29** (R26) — Every flow of `tvm.xmirr` on one date gives `FM-E006` and the `FM-E001`
  `range` of the zero horizon in one report, under `act_365_fixed`.
- [x] **AC30** (R27) — An overflow of a compounded value of `tvm.xmirr` is `FM-E008` at
  `/cash_flows/k` of its flow with `/reinvest_rate` in `pointers` and a fix naming its date and
  $D_N$; an XMIRR beyond the range over a one-day horizon is `FM-E008` at `/cash_flows` whose
  fix names both dates and not the rates.
- [x] **AC31** (R28) — The `FM-E008` of `tvm.profitability_index` and of
  `tvm.equivalent_annual_annuity` name the value beyond the range in the message.
- [x] **AC32** (R29, as amended by R42) — On a series with present values of very different
  sizes, the NPV and $PV_{1..n} - I_0$ differ by more than one unit of the last digit of
  $PV_{1..n}$, and by no more than the bound of R29, which a unit test computes from the last
  digits of the values shown; the convention states that bound.
- [x] **AC33** (R30, R34, R36) — The output schemas of `tvm.payback` and `tvm.xmirr` carry the
  descriptions of R30 and the fields of R34; `[0, -100]` gives `recovered` false; a negative
  flow of `tvm.xmirr` has `value_at_horizon` null and listed `not_applicable`, a positive one
  `present_value_at_origin` null and listed.
- [x] **AC34** (R31) — The steps "Present value of the future flows" and "Net present value" of
  `tvm.profitability_index`, "Net present value" of `tvm.equivalent_annual_annuity`, and the two
  sums of `tvm.xmirr` write their terms (for −1000, 300, 400 at 0.1,
  `-1000 + 272.72727272727272727272727273 + 330.57851239669421487603305785`); the step "Net present
  value" of `tvm.npv` from version 5 writes its terms too (AC38, AC39).
- [x] **AC35** (R32, R35) — The fix of the zero horizon and the conventions of R35 are asserted
  by unit tests.
- [x] **AC36** (R37) — `history.json` of `tvm.payback`, `tvm.profitability_index` and
  `tvm.equivalent_annual_annuity` shows version 1 `unreleased`, that of `tvm.xmirr` versions 1
  and 2 `unreleased`, with version 1 as on `main`; that of `tvm.mirr` shows version 4, `tvm.npv` version 5, `tvm.xnpv` version 4 and
  `tvm.present_value` version 4, `tvm.irr` version 7, `tvm.xirr` version 6, `dcf.fcff` version
  8 and `dcf.fcfe` version 6 (R42).
- [x] **AC37** (R38) — `tvm.mirr` with flows −10^-28, −10^-28, 1 at a finance rate of 1: the exact
  present value of the outflows is −1.5 × 10^-28, halfway between two decimals, which the fixed
  width cannot decide; the exact fallback rounds it half to even, −0.0000000000000000000000000002,
  where the sum of the rounded values gives −0.0000000000000000000000000001. A unit test of the
  shared function shows that this sum takes the exact route.
- [x] **AC38** (R39, R40) — The step "Net present value" of `tvm.npv` writes its terms, its value
  unchanged; the output schema of `tvm.xnpv` version 4 describes `year_fraction` as R40 states.
- [x] **AC39** (R39, R41) — On flows with a payment after the first (`tvm.npv`: −1000, 300, −50,
  800 at 0.1; `tvm.xnpv`: the same amounts on 2024-01-01, 2025-01-01, 2025-07-01, 2026-01-01 at
  0.1), the step "Net present value" writes the present values shown, the payment as
  `− 43.34…`, its value equals `npv` (or `xnpv`) and the exact sum of the present values shown,
  rounded once, and the convention of the totals rule names the NPV (or the XNPV) (as amended by
  R42).
- [x] **AC40** (R42) — Expected values from exact rationals (Python `fractions`, each present
  value rounded once and checked against the engine, then the exact sum rounded once): `tvm.npv`
  on −1000, 1, 1, 1 at 0.1 gives −997.5131480090157776108189331 where the decimal additions in
  order gave −997.5131480090157776108189332; `tvm.xnpv` on the same amounts on 2025-01-01,
  2026-01-01, 2027-01-01 and 2028-01-01 (Actual/365 Fixed, whole years) gives the same value;
  `tvm.present_value` on 100, 1, 1, 1 at 0.1, end of period, gives 93.16986544634929308107369715
  where the additions gave 93.16986544634929308107369714, its step keeping `Σ present values`.
  Each
  states the convention of the totals rule and no decimal sum. The largest decimal twice, then
  minus itself, at a rate of 0 gives the largest decimal (`tvm.npv`, `tvm.present_value`), where
  the additions in order failed with `FM-E008`.
- [x] **AC41** (R42, R6, R12) — On −1000, 1, 1, 1 at 0.1, the `npv` of
  `tvm.profitability_index` and of `tvm.equivalent_annual_annuity` equals the `npv` of
  `tvm.npv`, −997.5131480090157776108189331, and each states the convention of the totals rule.
- [x] **AC42** (R43) — Python `fractions`: E − 0.4 − E + 0.3 on one date nets to −0.1 (the
  additions gave 0.3), so `tvm.xmirr` on −5 (2020-01-01), that instant (2021-01-01) and 7
  (2022-01-01) at 0.1 and 0.1 gives `pv_negative_flows` −5.0908853554826873823669371982 and
  `xmirr` 0.1723512796670523987794580238 (`decimal` at 60 digits, within one unit), the netting
  step writing `E − 0.4 − E + 0.3`; E + 0.4 + 0.4 nets to 10000000000000000000000000001;
  7 × 10^28 + 7 × 10^28 − 7 × 10^28 nets to 7 × 10^28 with no `FM-E008`; `tvm.xirr` on −5, the
  instant E + 0.4 − E − 0.3 = 0.1, −1 and 10 does not prove uniqueness (three sign changes).
- [x] **AC43** (R44) — The conventions of `tvm.irr`, `tvm.xirr` and of the acquisition of
  `dcf.fcff` and `dcf.fcfe` state the function set to zero; the acquisition with a Gordon
  terminal value at end of period states its last flow; the five methods of the totals rule
  have one totals line, in one sentence, without the rounding convention inside it.
- [x] **AC44** (R45) — `tvm.payback` on −70, −5, 100 writes `-70 − 5`; `tvm.mirr` on −100, −20,
  200 at a finance rate of 0.25 writes `-100 − 16`.
- [x] **AC45** (R46) — `tvm.mirr` on 0, −10^-28, 1 at a finance rate of 1 writes
  `(1 / −PV−)^(1/2) − 1` with "divided by the exact −PV−" in its label; the XMIRR of AC27, under
  annual and continuous compounding, takes the exact FV+, never `(0 /` nor `ln(0`.
- [x] **AC46** (R47) — Under 30/360, −100 on 2020-01-30, +50 on 2020-01-31, −10 on 2021-01-30:
  `tvm.xmirr` and `tvm.xirr` report `FM-E006` with the message of R47, the pointers
  `/cash_flows/0/date`, `/cash_flows/1/date` and `/day_count`, and a fix naming the two dates and
  `/day_count`; the description of `tvm.xmirr` says the flows of one instant are netted first.
  With a second instant of one sign (−10 and −20 on 2021-01-30), its dates are neither in
  `pointers` nor in the fix (second review S1).
- [x] **AC47** (R48) — The pages and records of R48 are in both editions; `i18n.py check` and
  `docs_sync.py impact` pass.
- [x] **AC48** (R46) — The reproducer of the second audit A1 (`tvm.mirr`, finance rate 0.15,
  reinvestment rate 0.19949095526427592): the sums shown give 199570.79134475493871569282…
  (`decimal` at 60 digits), not the rate 199570.795809397423281938592, so the step writes
  `(FV+ / −PV−)^(1/7) − 1` with "computed from the exact FV+ and −PV−"; −100, −20, 200 at 0.25
  and 0.1 writes `(200 / 116)^(1/2) − 1`; the case of SPEC-0015 AC22 writes the symbols.
- [x] **AC49** (R49) — The reproducer of R49 reports `FM-E005` at `/cash_flows/2/amount`, the
  message saying that its present value leaves the decimal range at the trial rates and the fix
  naming 2026-06-30 and the netting; the netted flows give 14.31417412675207289323897039
  (bisection in `decimal` at 60 digits on the exact year fractions), within 10^-18.

## Interfaces
- Contract: follows ADR 0014 G1 to G10 as amended by ADR 0019. No departure.
- Method ids (`preview`): `tvm.payback`, `tvm.profitability_index`, `tvm.xmirr`,
  `tvm.equivalent_annual_annuity`, at version 1, `tvm.xmirr` at version 2 (R37).
- Minimum input (G10.1): `tvm.payback`, `cash_flows` and `interpolation` (the headline, the
  payback period, cannot be computed without the choice; G1 is met); `tvm.profitability_index` and
  `tvm.equivalent_annual_annuity`, `rate` and `cash_flows` (two flows or more);
  `tvm.xmirr`, `cash_flows` (two dates or more), `finance_rate`, `reinvest_rate`. Each is the
  set of required fields, so a missing one is `FM-E001` `missing`; no new floor code is needed.
- Inputs (types reused, G9; every field with its unit in its doc comment):
  - `tvm.payback`: `cash_flows` (amounts per period, the first at $t = 0$), `rate` (optional,
    decimal fraction per period, greater than −1), `interpolation` (required, `linear` |
    `whole_period`, no default).
  - `tvm.profitability_index`: `rate`, `cash_flows`, as `tvm.npv`.
  - `tvm.xmirr`: `cash_flows` (`{date, amount}`, the type of `tvm.xirr`), `finance_rate`,
    `reinvest_rate` (annual decimal fractions in the chosen compounding), `day_count`,
    `compounding` (the enums of `tvm.xnpv`).
  - `tvm.equivalent_annual_annuity`: `rate`, `cash_flows`, as `tvm.npv`.
  - `dcf.fcff`, `dcf.fcfe`: `entry_price` (optional, currency amount greater than 0, the price
    of the enterprise or of the equity at the valuation date), `entry_price_basis` (optional,
    `enterprise` | `equity`).
- Outputs (every amount in the currency of the flows, every rate a decimal fraction per
  period, periods in periods of the flows):
  - `tvm.payback`: `cumulative_cash_flows`, `payback_period` (nullable), `recovered`,
    `present_values`, `cumulative_present_values`, `discounted_payback_period`,
    `discounted_recovered` (the last four nullable), `cumulative_negative_again` (nullable
    boolean), `cumulative_negative_again_period` (nullable, a period index),
    `discounted_cumulative_negative_again`, `discounted_cumulative_negative_again_period`
    (nullable).
  - `tvm.profitability_index`: `profitability_index`, `pv_future_flows`,
    `initial_investment` (positive), `npv`, `present_values`.
  - `tvm.xmirr`: `xmirr`, `pv_negative_flows`, `fv_positive_flows`,
    `horizon_year_fraction`, `flows` (per netted instant: `date`, `amount`, `year_fraction`,
    `years_to_horizon` $\tau(D_j, D_N)$, `rate_applied` (`finance_rate`, `reinvest_rate` or
    `none`), `present_value_at_origin` and `value_at_horizon`, each nullable (amendment A,
    R34)).
  - `tvm.equivalent_annual_annuity`: `equivalent_annual_annuity`, `npv`, `annuity_factor`,
    `life_periods`.
  - `dcf.fcff`, `dcf.fcfe`: `acquisition` (nullable; `null` without `entry_price`) with
    `entry_price`, `basis`, `value_compared`, `npv`, `irr` (nullable), `uniqueness_verified`,
    `npv_at_irr`, `solver`, `iterations`, `tolerance` (the last four `null` when `irr` is).
- Input schema changes: `dcf.fcff` v5 and `dcf.fcfe` v3, additive (two new optional fields);
  output, additive (one new field). `scripts/schema_snapshots.py` admits an additive change of
  the current version of a method, released or not; no version bump (R19).
- Error codes: none new. `docs/en/reference/errors.md` adds the new methods to `FM-E001`,
  `FM-E002`, `FM-E003`, `FM-E006`, `FM-E008`, `FM-E009`, `FM-E019`; the catalogue entries list
  them. The meaning of `FM-E006` is restated so that it reads for `tvm.payback` (no negative
  amount) as for the others (no positive or no negative amount).
- Warning codes: `FM-W019` (a zero net flow at the first or the last date of `tvm.xmirr`,
  decision Q8), added in 0.1.0; the code catalogue snapshot moves to version 2, version 1 being
  released. No warning for a cumulative value negative again (decision Q2).
- Diagnostics: existing reason codes only (`missing_input`, `choice_required`,
  `not_defined`, `not_applicable`, `out_of_range`); no envelope change.
- Adapters: Python helpers in `python/fairmark/tvm.py` and the `entry_price` arguments of the
  DCF helpers; the CLI, MCP and function calling take the methods from the registry.
- Building blocks: the shared present value function (SPEC-0015 R5), the powers of rates, the
  annuity factor of `tvm.annuity`, the rate solver of `tvm.irr`. No new arithmetic.

## Terminology and sources
Terms of the code, with the framework that defines them. Their Italian equivalents are in
`i18n/glossary.yaml` (the only place where Italian names live, AGENTS.md).

| Term (code) | Framework |
| --- | --- |
| payback period (`payback_period`) | CFA Institute curriculum |
| discounted payback period | CFA Institute curriculum |
| profitability index | CFA Institute curriculum |
| XMIRR | ECMA-376 MIRR extended to dated flows |
| equivalent annual annuity (EAA) | CFA Institute curriculum |
| entry price (`entry_price`) | IVS 104: value and price distinct |
| NPV of the acquisition | practice |

## Sources
No source in this table could be opened in the session that wrote this draft: the textbooks are
not in the repository and no network access was used. Each stays "to verify" until the passage is
read, and none reaches a public page before. The golden cases of the acceptance criteria rest on
the 50-digit reference, the closed forms written in each file, the ECMA-376 values already
verified for `tvm.mirr` and `tvm.xirr`, and chained cases: none needs an unverified source.

| Source | Edition, section | Supports | Status |
| --- | --- | --- | --- |
| CFA Institute, CFA Program Curriculum, Corporate Issuers, "Capital Investments and Capital Allocation" (Level I) and the Level II capital budgeting reading | edition and reading number to verify | payback, discounted payback, profitability index, equivalent annual annuity; linear interpolation of the payback; terms | to verify |
| Brealey, R. A., Myers, S. C., Allen, F., *Principles of Corporate Finance* | 13th or 14th edition; chapter 5 (payback, profitability index) and chapter 6 (equivalent annual cash flow); exact sections to verify | payback definition, profitability index, equivalent annual cash flow | to verify |
| Damodaran, A., *Corporate Finance: Theory and Practice* or *Applied Corporate Finance* | edition and chapter on investment decision rules to verify | profitability index, equivalent annuities | to verify |
| ECMA-376 Part 1, function MIRR | 5th edition (2016), §18.17.7 (section number to verify, as in SPEC-0015) | the MIRR definition extended in R8; the published values of AC9 | values verified in `tests/golden/tvm.mirr/`; section to verify |
| ECMA-376 Part 1, functions XNPV, XIRR | as above | day count and compounding defaults; the dates of AC10 | values verified in `tests/golden/tvm.xirr/`; section to verify |
| ISDA, 2006 ISDA Definitions | §4.16 | day counts of `tvm.xmirr` | verified for SPEC-0002 |
| IVS Council, International Valuation Standards, IVS 104 Bases of Value | edition and paragraph to verify | value and price as distinct quantities (R14) | to verify |
| SPEC-0002, SPEC-0015, ADR 0008, ADR 0014, ADR 0019 | this repository | solver, present value function, powers, contract, precision | verified |
| `scripts/reference_npv_irr.py`, `scripts/reference_time.py`, `scripts/reference_dcf.py` | this repository | 50-digit expected values (extended, or a new `scripts/reference_capital_budgeting.py`) | verified (exist) |
| `numpy-financial` (`npv`, `irr`, `pmt`) | version pinned in `uv.lock` (at least 1.0) | cross-check, not a source | oracle |

## Open questions
None open. The six questions of the first draft were decided by the maintainer on 2026-12-19
(Q5 by the orchestrator, within the conventions); the decisions are recorded below.

## Decisions (maintainer, 2026-12-19)
- [x] **Q1 — Terminal value in the IRR of the acquisition (decided 2026-12-19).** The terminal
      value is computed at the WACC by the DCF and enters as a fixed inflow at its discounting
      time; the IRR solves the value of the flows minus the price (R15). The other reading, the
      discount rate at which the DCF value with its terminal value recomputed equals the price,
      remains `analysis.goal_seek` on `/wacc`, and the result says so (R15, AC15a).
- [x] **Q2 — Cumulative value negative again after recovery (decided 2026-12-19).** The payback is
      the first recovery; the output says whether and when the cumulative value turns negative
      again (`cumulative_negative_again` and its period, and the discounted pair), with a
      convention line. No new warning code (R5, AC6).
- [x] **Q3 — Interpolation (decided 2026-12-19).** `interpolation` is a required input, `linear`
      or `whole_period`, with no default. This supersedes the "linear by default" wording of the
      decision of 2026-11-08; every requirement, criterion and example states the choice (R1,
      R1a, AC1, AC1a).
- [x] **Q4 — XMIRR flows of the same date (decided 2026-12-19).** Netted first, as `tvm.xirr`
      does, and the netting is reported in `explain` (R8a, AC11a).
- [x] **Q5 — Area of the methods (decided 2026-12-19, orchestrator).** `tvm.*`; no new commit
      scope.
- [x] **Q7 — XMIRR with a zero horizon (decided 2026-12-19).** Refused with `FM-E001` `range`
      at `/cash_flows`, the message saying that the dates span no period under the day count and
      the fix what to change (R11).
- [x] **Q8 — XMIRR dates whose flows net to zero (decided 2026-12-19).** Every date given counts
      for the origin and the horizon, as a leading zero period in `tvm.mirr`: one meaning across
      the two methods. A zero net flow at the first or the last date is warned (R8).
- [x] **Q6 — Issue text (decided 2026-12-19).** The orchestrator read the comments of #222: they
      match the decisions this spec implements.
