# SPEC-0009 — Plan

Status: active (SPEC-0009 approved on 2026-11-08); changes to the spec are reflected here first.
Two phases on one branch: phase A (issue #136: `loans.instalment`,
`loans.number_of_instalments`, `tvm.future_value`) and phase B (issue #137:
`loans.amortisation_schedule`).

## Design

### Module layout in `crates/fairmark-core`
| File | Content |
| --- | --- |
| `src/loans.rs` (new, theme `loans`) | `PaymentFrequency`, `Rounding`, `RoundingMode`, `AmortisationType`; the shared rate-form helper (R1, R1a, R5); `instalment`, `number_of_instalments`, `amortisation_schedule` with their input and output types; unit types `Instalment`, `NumberOfInstalments`, `AmortisationSchedule` implementing `Method` |
| `src/tvm.rs` | `tvm.future_value` (`FutureValueInput`, `FutureValueOutput`, unit type `FutureValue`); the annuity factor of `tvm.annuity` extracted into `pub(crate) fn annuity_factor`, so that the loan methods and the future value reuse it (no change to the numbers or the explain of `tvm.annuity`) |
| `src/rates.rs` | Unchanged; `rates::convert` is called by the rate-form helper |
| `src/error.rs` | Four variants `FM-E020` to `FM-E023` |
| `src/registry.rs` | One line per new method: `tvm::FutureValue` in the `tvm` group, the three `loans::*` lines in a new `loans` group after `tvm` |

Type paths `fairmark_core::loans::Instalment` and `fairmark_core::tvm::FutureValue` satisfy the
ADR 0009 test (the path starts with the theme module).

### Reuse, no duplication
- **Periodic rate (R1)**: form (a) calls `rates::convert` with `from` = the given compounding
  and `to` = the compounding equal to the payment frequency, then divides by the payments per
  year. The steps of `rates.convert` are copied into the loan explain, followed by the
  division step. Form (b) uses the rate as given.
- **Annuity factor (R6)**: the instalment is `(P − B v^n) / a`, where `a` is the factor of
  `tvm.annuity` with payment 1, growth 0 and the same timing; `v^n` is
  `tvm::discount_factor`. The near-zero-rate branch of the annuity factor (direct sum when
  |i| < 1e-9) is inherited. Rate exactly zero uses the limit form of R4 as its own step.
- **Future value (R10)**: the payment term is `PMT × a × (1 + r)^n`, the same annuity factor
  accumulated to t = n; `(1 + r)^n` is `rates::pow` (exact repeated multiplication).
- **Schedule (R13)**: the French instalment calls the same function as `loans.instalment`
  (ordinary timing, `n − g` periods, balloon `B`).

### Shared rate inputs
Each loan input carries `rate`, `compounding`, `payment_frequency` (form a) and
`periodic_rate` (form b) as optional fields; one helper validates that exactly one complete form
is given (`FM-E001` naming the missing or conflicting fields, R1a), checks that the periodic
rate exceeds −1 (`FM-E003`) and reports the conventions and steps of R5. `serde(flatten)` is
not used because it does not combine with `deny_unknown_fields`.

### Error codes
`FM-E018` and `FM-E019` belong to SPEC-0006 (terminal value), merged first. This spec adds:

| Code | Variant | Requirement |
| --- | --- | --- |
| `FM-E020` | `BalloonOutOfRange` | R7, R15, R17 |
| `FM-E021` | `LoanNeverRepaid` | R9 |
| `FM-E022` | `GracePeriodOutOfRange` | R15, R16 |
| `FM-E023` | `RoundingTooCoarse` | R21 |

Error messages name the input field or fields involved and state the valid range or the fix,
for example "`balloon_amount` must be at least 0 and below `principal` (1000); got -1".

## Schema changes
All additive: four new methods at version 1, snapshots `schemas/<id>/v1.json`, entries in
`schemas/index.json` with `introduced_in: unreleased`. No existing method changes version:
the extraction of the annuity factor is a refactoring with identical numbers and explain
(the golden cases of `tvm.annuity` prove it).

| Method | Required | Optional (default) |
| --- | --- | --- |
| `loans.instalment` | `principal`, `number_of_instalments`, `timing`, one rate form | `balloon_amount` (0), `rounding` (none) |
| `loans.number_of_instalments` | `principal`, `instalment`, `timing`, one rate form | none |
| `tvm.future_value` | `rate`, `periods`, `timing`, at least one of `present_value`, `payment` | `present_value` (0), `payment` (0) |
| `loans.amortisation_schedule` | `principal`, `number_of_instalments`, `timing` (`ordinary` only), `amortisation_type`, one rate form | `principal_grace_periods` (0), `balloon_amount` (0), `rounding` (none) |

`rounding` is an object with two required fields, `decimal_places` (0 to 6) and `mode`
(`half_up`, `half_even`): a rounding without a mode is a missing field, `FM-E001` (AC9).

## Numerical approach
1. **Periodic rate**: form (a), `j = rates::equivalent_rate(rate, compounding, frequency)`,
   then `i = j / p`. When the compounding equals the payment frequency the conversion is the
   identity and `i = rate / p` exactly; otherwise it uses the `ln` and `exp` series of
   `rust_decimal` (relative error around 1e-26, verified by the `rates.convert` golden cases).
2. **Instalment**: `A = (P − B v^n) / a_n` (ordinary) or `/ ä_n` (due); `v^n` exact up to one
   division; limit `(P − B) / n` at `i = 0`. Rounding, when requested, is applied once to `A`
   with `round_dp_with_strategy` (`half_up`: halves away from zero; `half_even`: halves to the
   even digit). Totals: `n × A + B` with the instalment as returned, and `total_paid − P`.
3. **Number of instalments**: `n* = −ln(1 − i P' / A) / ln(1 + i)`, `P' = P` or `P / (1 + i)`;
   `n* = P / A` at `i = 0`; computed as `q × f(−i q) / f(i)` with `q = P' / A` and
   `f(x) = ln(1 + x) / x` summed from its series for |x| < 0.01. `N = ⌈n*⌉` (an `n*` within
   1e-20 of an integer taken as that integer) is confirmed by the exact balance recurrence
   (`b_k = (b_(k−1) − A) (1 + i)`), which also gives the final instalment, so it agrees with
   the schedule (decision 1).
4. **Future value**: `FV = PV (1 + r)^n + PMT × a × (1 + r)^n` with `a` the ordinary or due
   factor; `PV + n × PMT` at `r = 0`.
5. **Schedule**: one pass over the periods with checked arithmetic. Grace periods: interest
   only. French: constant (rounded) instalment, principal = instalment − interest. Fixed
   amortisation schedule: constant (rounded) principal `(P − B) / (n − g)`, instalment =
   principal + interest. Bullet: interest only, the principal with the last instalment. Last
   period: principal = opening balance (balloon included), `final_adjustment` = last
   instalment − balloon − regular instalment of that period (for the fixed schedule, regular
   principal + interest of the last period; for bullet it is 0). With rounding, a balance
   below zero before the last period, or a negative last principal or instalment, is
   `FM-E023`. Interest is never rounded (R19).
6. **Explain size (R22)**: a fixed number of steps independent of `n`: periodic rate, regular
   amount (and its rounding), the recurrence stated once, the first period (and, with a grace
   period, the first amortising period) with numbers, the last period and the final
   adjustment, the three totals. The rows carry every per-period number.

## Test strategy
- **Reference**: `scripts/reference_loans.py`, independent of the Rust code, 50 significant
  digits in a local `decimal` context (pattern of `scripts/reference_analysis.py`): periodic
  rate through `exp`/`ln` of the annual growth, closed-form instalment written from R6
  (not via an annuity factor), `n*` by `ln`, final instalment and schedules by the period
  recurrence, future value from R10 with the direct `((1 + r)^n − 1) / r` form.
- **Golden cases** (`tests/golden/<id>/`), each with its source:
  - ECMA-376 worked examples (AC1, AC4, AC5), tolerance 0.005 because they are published to
    two decimals;
  - the same loans against the 50-digit reference with the tightest tolerance the values
    allow (1e-20 for amounts up to 1e6; 0 for exact values such as zero-rate cases and
    fixed-principal schedules with terminating decimals);
  - textbook worked examples (AC15): Watts, *Business and Financial Mathematics*, section 6.1
    (50,000 business loan, 5% compounded quarterly, semi-annual payments, rounded to the
    cent) and Olivier, *Business Math: A Step-by-Step Handbook*, Example 13.3A (dishwasher
    loan), with edition and page in the file; tolerance 0.005 because the books print cents;
  - error cases with `expect_error` for every new code and for the `FM-E001` cases of AC12.
- **Contract cases** `tests/contracts/<id>.yaml`: extreme inputs (MAX, MIN) and the
  conventions of R5, R11, R19.
- **Rust unit tests** in `loans.rs`: AC12a (form a versus the equivalent form b), AC13
  (bounded explain), AC14 properties on a grid of loans (sum of principal portions, sum of
  instalments, non-increasing balances, present value of the instalments equals the
  principal within 1e-18 without rounding), AC8 (time k), AC10.
- **Python**: `python/tests/test_reference_loans.py` compares the engine with the reference
  on seeded random loans (instalments, schedules); `python/tests/test_cross_check.py` gains
  `numpy_financial` checks (`pmt`, `nper` on ten random loans, `fv`, `ipmt`, `ppmt`) at the
  usual relative tolerance 1e-9.

## Documentation
- Methodology pages `docs/en/methods/loans-instalment.md`,
  `loans-number-of-instalments.md`, `loans-amortisation-schedule.md`, `tvm-future-value.md`,
  with runnable examples; nav entries in `zensical.toml`; rows in `docs/en/methods/index.md`.
- `docs/en/reference/errors.md` rows for `FM-E020` to `FM-E023`.
- Italian edition of every changed page with `i18n/glossary.yaml` (new terms added to the
  glossary) and the hash stamps of `scripts/i18n.py`.
- `uv run just generate` for the schema snapshots and the methods reference.
- Release note fragments `changes/136.feature.md` and `changes/137.feature.md`.
- The pages cite only the regulatory definitions of the amortisation types (the Banca d'Italia
  quotations once listed in the spec were removed on 2026-12-29: only verified sources).

## Risks and alternatives
- **Logarithm accuracy and the ceiling of `n*`**: `N` from the closed form is confirmed by the
  recurrence with a tolerance of 1e-20 × principal, so a last-digit excess never becomes an
  extra instalment of 1e-20 and a logarithm error never changes `N`.
- **Final adjustment on long terms at high rates**: the instalment is stored with 28
  significant digits; without rounding the final adjustment is that storage error amplified by
  (1 + i)^n: below 1e-18 of the principal while (1 + i)^n <= 1e10, about 4e2 on 150,000 at 5%
  over 1200 periods. This is a property of the stored instalment, not of the recurrence.
- **Rate conversion accuracy**: conversions between different compoundings use series
  functions; golden tolerances on such cases are 1e-19 or looser where stated.
- **Explain size**: one step per period was rejected (decision 8); rows carry the numbers.
- **Final adjustment definition with a balloon**: the balloon is excluded from
  `final_adjustment`, so that without rounding the adjustment is zero up to the arithmetic,
  as AC9 requires, also when a balloon is paid.
- **Error numbering**: final after the rebase on SPEC-0006 (`FM-E018`, `FM-E019` on main).
- **Shared annuity factor**: SPEC-0006 extracted `tvm::annuity_factor` (with the underflow of
  long horizons taken as 0); the loan methods and `tvm.future_value` use that one function.
  The outputs of `tvm.annuity` and `tv.limited_horizon` are byte-identical to `main` on a grid
  of 960 inputs.
- **FM-E003 message**: the message of `RateOutOfRange` is shared by every method and names the
  rate value, not the field (`rate` or `periodic_rate`); changing it is outside this spec.

## Implementation decisions (confirmed by the maintainer, 2026-11-08)
Choices where the spec is silent, taken during the implementation and confirmed by the
maintainer on 2026-11-08 (the library is used mainly by AI agents: one condition, one error
code; explicit, machine-readable conventions; error messages that name the field and the fix).

1. **Whole number of periods.** `loans.number_of_instalments` takes an exact number of periods
   within 1e-20 of an integer as that integer (tightened from 1e-15 after the numerical audit
   of 2026-11-08), then confirms the number of instalments with the exact balance recurrence:
   N is the first instalment whose amount owed exceeds the instalment by at most 1e-20 ×
   principal (corrected down or up from the closed form); the limit of 10000 applies to the
   corrected N. Both are reported in `explain.conventions`. n* is computed with the series of
   ln(1 + x) / x for |x| < 0.01, so small rates keep every digit (about 1e-24 against the
   reference). Confirmed by the maintainer; tolerance and recurrence check after the audit
   (B1: small negative rates gave n + 1 instalments, an internal error or a false limit error).
2. **Final adjustment.** `final_adjustment` excludes the balloon amount (last instalment −
   balloon − regular instalment of the last period); for a fixed amortisation schedule it is
   measured on the principal portion; for bullet it is 0. Confirmed.
3. **Instalment that never repays the loan.** `FM-E021` whatever the sign of the rate: an
   instalment of 0 or below, or not above the interest of the first period. With a negative
   rate and an instalment of 0 or below the balance never reaches zero either. Changed by the
   maintainer from the first implementation (`FM-E001` for a non-positive instalment with a
   negative rate); golden case `error-negative-rate-instalment-zero.yaml`.
4. **Bullet with a balloon amount or a grace period.** Any `balloon_amount` or
   `principal_grace_periods` field given with `bullet` is refused, even 0 (`FM-E020`,
   `FM-E022`): "given" is read literally. Confirmed.
5. **Totals of `loans.instalment`.** `total_paid` = n × instalment as returned (rounded when
   rounding is chosen) + balloon amount; the final adjustment belongs to the schedule.
   Confirmed.
6. **Timing in the Python helpers.** `timing` is required in every helper, including
   `amortisation_schedule`, where only `ordinary` is accepted: no adapter default. Confirmed.

## Amendment B: contractual and analytical regimes, schedules in advance (issue #580)

Status: active (SPEC-0009 Amendment B approved on 2026-12-29, decisions B1 to B14 and the
decisions after the coherence review of the same day). Tier: numerical change
(`code-reviewer` and `numerical-auditor` before merge).

### Design
One code path for `every_amount` and the analytical regime: the regime only chooses the places
and the mode passed to the path that `every_amount` already uses. `constant_amount` keeps its
own path (`InterestRule::Unrounded` with a rounded regular amount), unchanged (decision B2).
Nothing is duplicated.

New, in `crates/fairmark-core/src/loans.rs` unless stated:
- `Regime` (`contractual`, `analytical`) and its checks (R38), in `check_instalment`,
  `check_number_of_instalments` and `check_amortisation_schedule`; `rounding` (places and mode)
  in the input of `loans.number_of_instalments`; `rounding.applies_to` required under
  `contractual` in the schedule (R39).
- `fn analytical_scale(p, b, i, n, a) -> u32` (R40): one function for the three methods;
  X = n × P × max(1 + max(i, 0), |w|) with `wide::Exact`, the digit count on its integer part;
  n = 10000 in `loans.number_of_instalments`.
- `fn declared_uncertainty(regime, grid) -> Decimal` (R45): e_A = 10^−d / 2 or 10^−s / 2 from
  the declaration, replacing the reading of e_A from the digits of the instalment in version 5;
  the corners (`Corner`) and the amounts owed (`Owed`) unchanged.
- The count of version 5 (R45, decision D1): N0 from the bisection on the closed form of the
  amount owed that `number_of_instalments` already runs (R36 item 2b, the `Decision::First`
  path), always returned; the final instalment b_N0 rounded once to a decimal; the interval
  at the two corners kept, but mapped to diagnostics only: `FM-W025` when n_lo = n_hi = N0 − 1
  (with X = b_(N0−1), one more evaluation of `Owed`), `FM-W022` when it does not determine the
  count. The branch that returned n with the final adjustment is removed from the current
  version (it stays in the history of the spec).
- `FM-W025` (R51) and the rewritten meaning and fix of `FM-W022` in `diagnostics.rs`; the
  explain step of a final instalment below the precision of a decimal (R54).
- `Grid { places, tie }`: the places and the mode of a result, built from `rounding`
  (contractual) or from the scale and `Tie::HalfEven` (analytical).
- The discount rate w = i / (1 + i) of R47 as an exact rational, beside `ExactRate` (the exact
  quotient r / m in form (a) when the compounding equals the payment frequency gives
  w = r / (m + r)).
- Rows in advance (R46, R47): the amortising rows with the interest of the previous period, the
  interest-only rows with w × D, and the maturity row at t = n (for `bullet` the principal P;
  with a balloon amount the payment B, principal the balance left, about B v, and interest
  i × that balance in arrears).
- The constant principal portion in advance with a balloon amount, (P − B v) / (n − g), an exact
  `Amount::Ratio`-like quotient rounded once (R46); the French instalment stays R6 (decision (a)).
- Output fields `regime` and `scale` (nullable) in the three output types (R43).
- `FM-W024` (R50, R51) in `diagnostics.rs` and `codes.rs`; the catalogue test counts one code
  more than `main` at the time (the number before it comes with issue #577).

Reused, unchanged in their arithmetic:
- the regular amount rounded once (R19): `Quotient::rounded`, `round_regular`, with `Grid`;
- the interest rounded once from the exact product (R27): `InterestRule::EveryAmount`,
  `ExactRate`;
- amounts in integer units and the refusal beyond the range (R26, F6): `Amounts::Exact`,
  `check_places`, with `places = s` under `analytical`;
- closing balances (R35) and the net rounding of interest (R29): `wide::RunningSum`,
  `Openings`;
- the level instalment in advance, with or without a balloon amount: `level_instalment` with
  `AnnuityTiming::Due` (`Amount::Level { due }`), R6 unchanged;
- the final instalment of the number of instalments (R45): `Owed` and `round_once`, rounded to
  the grid instead of to a decimal; the decision of R36 untouched but for e_A.

Removed: the refusal of `due` in `check_amortisation_schedule` and its message. The unrounded
path (`rounding` absent, 28 significant digits) is replaced by the analytical regime in the new
versions and removed from the code when no current version uses it (maintainer decision of
2026-12-16 on internal code that a shared implementation replaces); no public field goes.

### Schema changes
- `loans.instalment` 5 → 6. Input breaking: required `regime`; `rounding` required or refused
  by the regime. Output additive: `regime`, `scale`. Numerical: the analytical instalment.
- `loans.amortisation_schedule` 5 → 6. Input breaking: required `regime`; `rounding.applies_to`
  kept and required under `contractual` (no default). Input additive: `timing` `due` with
  every type, grace period and balloon amount. Output additive: `regime`, `scale` (null under
  `constant_amount`); in advance up to n + 1 rows, with the descriptions of `period` and `time`
  stating it.
- `loans.number_of_instalments` 4 → 5. Input breaking: required `regime`. Input additive:
  `rounding` under `contractual`. Output additive: `regime`, `scale`. Numerical: e_A from the
  declaration (the decision and `FM-W022` can move), the final instalment on the grid, a final
  instalment of 0 not counted.

Earlier snapshots are not touched (CI). Each `history.json` gains one version,
`introduced_in: unreleased`.

### Numerical approach
1. **Scale (R40).** X = n × P × max(1 + max(i, 0), |w|) as `wide::Exact`, exact; the digit
   count q of its integer part from the exact value (never from a rounded decimal, so
   9999.9999… below 10^4 counts 4 digits); s = max(0, 28 − q), raised to the places of P, B
   (and A) read after `normalize()`. In the number of instalments n = 10000, so the scale and
   e_A are known before the count is decided. One step in the explain with X, q, s0 and s.
2. **Schedule.** The `every_amount` loop with `places = s` (analytical) or d (contractual,
   `every_amount`). In advance: rows at time k − 1; the first amortising row with interest 0;
   interest-only rows with round(w × D); every amortising row regular; the maturity row at
   t = n, whose principal is the balance left and whose interest is round(i × balance), with the
   final adjustment against B. Every amount is an integer of units, totals included: the
   identities are exact by construction (R42 (a), (b)) and everything fits at s0 (R42 (c), at
   every rate above −100%), so the totals need no separate rule.
3. **Number of instalments.** N0 on exact values (decisions B8 and D1), its final instalment
   b_N0 rounded once to a decimal (0 with an explain step only below the precision of a
   decimal, R54); then the interval at the two corners with e_A from the declaration, for
   `FM-W025` or `FM-W022` only; X = b_(N0−1) exact for the message of `FM-W025`.
4. **Financial equivalence (R48).** Not computed by the engine: a property of the construction,
   tested on exact fractions (AC48).
5. **Warning (R50).** Raised once per result of the three methods, at the rate field, when the
   periodic rate as used is below zero.

### Test strategy
- **Reference first.** `scripts/reference_loans.py` gains exact-rational functions written from
  R39 to R53 without reading the Rust code: the scale, the schedule on a grid (both regimes,
  both timings, every type, grace periods, balloon amounts, interest in advance, maturity row),
  the present value of R48, the analytical instalment and final instalment. They reproduce the
  eight hand derivations of the amendment exactly before any golden case is written.
- **Golden cases.** New files only for AC33 to AC36, AC40 and AC44 to AC47, tolerance 0.
  Existing files change only through the two lists of task T38 and the maintainer's yes for the
  named files, made by the orchestrator (AGENTS.md).
- **Properties** in `crates/fairmark-core/tests/loans_regimes.rs` (AC37, AC38, AC48, AC50,
  AC52), exact values in `tests/exact_values.rs` (AC42), e_A, the count N0, `FM-W025`,
  `FM-W022` and the restated AC31 in `tests/mutants_loans.rs` (AC53, AC56, AC57), the seeded
  comparison in
  `python/tests/test_reference_loans.py` (AC34, AC43, AC48, AC54, both regimes), and the
  measured shares of `FM-W025` and `FM-W022` on the 520 seeded loans, asserted against the
  page (AC55).
- **Contract cases** for the conventions, the output fields and the absence of conformity claims
  (AC41); the text of `FM-W024` (AC36).
- **Accuracy measurement**: the final adjustment of the analytical regime on the seeded grid,
  against the bound u × Σ (1 + i)^m, recorded on the methodology page (AC9 restated).

### Documentation
- The three methodology pages: the two regimes (and the two modes of the contractual schedule)
  with a worked example each (the derivations of the amendment), the scale and its rule,
  schedules in advance with interest in advance (a Fairmark convention, with the two textbook
  readings, R47) and the maturity row (principal B v and interest i × B v with a balloon
  amount), the financial equivalence, the statement that `constant_amount` does not close at
  exactly zero and `every_amount` does (R39), the limits of the analytical scale (R40), the
  question the number of instalments answers (the mathematical count N0, and the contractual
  reading of `FM-W025`), the round trip with its conditions and the measured shares of
  `FM-W025` and `FM-W022` (R45, AC55), the list of guarantees at a negative rate (R50), the
  sources in one line each (ADR 0018), only verified ones and named documents, never
  "practice" (decisions B14 and D2); no conformity claim. The page of `rates.convert` and the
  loan pages state the bound of D34 as restated (one unit below a magnitude of 7, at most ten
  above).
- `docs/en/reference/migration.md`: one section per new method version, with the mapping of
  version 5 inputs to the regimes (`applies_to` written explicitly), the behaviour of the
  number of instalments 4 → 5 (spec, Migration impact), and the golden cases that changed.
- `docs/en/reference/errors.md`: `FM-W024`; `FM-W025`; `FM-W022` with its new meaning and fix;
  `FM-E001`
  no longer lists timing `due` for the schedule. Release note fragments `changes/580.*.md` and
  their Italian translations; the Italian edition of every page; `i18n/glossary.yaml` (regime
  terms, interest in advance).

### Risks
- **Every existing input refused** (decision B1): agents and notebooks break loudly. The
  migration guide and the `FM-E001` fix carry the one-line remedy.
- **Number of instalments 4 → 5 changes results** (decision D1): every result whose version 4
  count carried a final adjustment becomes N0 = n + 1 with a tiny final instalment and
  `FM-W025`; the declared e_A moves some `FM-W022`; a loan answered with 10000 instalments by
  the interval becomes `FM-E001`. Callers reading the count as the contractual number of
  payments must read `FM-W025` or use the schedule. Golden files of `main` affected:
  `recompute-ecma-376.yaml` and `small-negative-rate-minus-1e-9-1200-due.yaml`, and two more to
  be decided by the reference (spec, Migration impact); T38 lists them for the maintainer.
- **Final adjustment larger than in version 5** under `analytical` on long loans at high rates:
  s now also loses the digits of n (decision B4), and rounding every interest to s places adds
  up to u per period, compounded. Measured and documented, not hidden.
- **Coarser scale at rates below −50%**: the factor |w| of decision (b) lowers s for every loan
  at such a rate, also in arrears, where it is not needed. Accepted for one rule in every case.
- **Maturity row**: a schedule in advance with a principal left at t = n − 1 has n + 1 rows; a
  consumer that assumes n rows must read `period` and `time`. Stated in the schema and the
  migration guide.
- **Scale at the top of the range**: q ≥ 28 gives s = 0, and amounts above 2^96 − 1 units are
  `FM-E008`, as today.
