# SPEC-0015 — Tasks

Status: active (SPEC-0015 approved on 2026-12-13, amended the same day by decisions D5 to D8,
the corrections after T1, and decisions D9 to D14 after ADR 0019). Issues #217, #175, #302,
#189; depends on #475. Plan: `plan.md`; its question Q6 was answered on 2026-12-13 (decision D16).

Rules: test first (a test task is committed failing, or shown to fail on a mutation when the
property already holds, before the task that makes it pass); one task per commit; `[P]` tasks
touch files disjoint from every other task open at the same time and can run in parallel. At
most three agents at once.

Ticking a task: on this branch a task is ticked when its own done condition holds and
`uv run just lint` and `uv run just check-generated` pass. `uv run just check` is not the
condition of a task before T18: the tests written by T2 to T7b fail by design until the code of
T9 to T13 makes them pass, so the full gate cannot pass earlier. The full gate is the done
condition of T18, and the pull request is not opened before it passes.
Note (2026-12-16): this rule replaces "tick a task only when `uv run just check` passes", which
contradicted the ticks of T2 to T8f, all made while the tests of T2 to T7 failed by design.
The ticks of T8a to T8f were also made while `just lint` failed on `mutants.py check-slices`
(recorded in the result of T7b); the slice of `wide.rs` and `present_value*` is added the same
day, before T8g, and every task from T8g on is ticked under the rule above.

One branch, `fix/217-tvm-rates-precision`, one pull request, tier Numerical change.

Gates:

- **G1, existing golden files.** No existing golden file is edited by any task. A difference
  found by T1, by the repeated run T8f, or by the `compare` run that ends each of T8g and T9 to
  T13, stops the work: the agent reports the file name, the old value and the new value to the
  orchestrator, who asks the maintainer for the named files (AGENTS.md, "How an approved golden
  change is made").
- **G2, canonical text (ADR 0019, decision D9).** The pull request of issue #475 is on `main`
  and merged into this branch before T8a starts. From then on the tests of this spec may assert
  the canonical text of a decimal, and every explain step is written through the one formatter.
  No task of this spec implements the text rule.
  Note (2026-12-13): T8a to T8d ran before #475 reached `main`. They neither produce nor
  assert the text of a decimal (their vectors are read with `from_str_exact` and compared as
  values), so the gate had nothing to protect in them. The gate stands for the tasks that
  write or assert decimal text: item 5 of T7b and T8f still wait for #475 on `main`, and so
  does every explain step written by T8g and T9 to T13.
- **G3, snapshots.** Earlier snapshots are never edited. Each bump is made once, in the task
  named below, with `uv run just generate` and the trailer
  `Numerical-change: <method> v<N> -> v<N+1>` in that commit.
- **G4, the methods of decision D13.** No method outside the fifteen of the version table (as it
  stood before decision D15) is touched before the orchestrator has shown the list of T7c to
  the maintainer. T8g changes only the methods on the list the maintainer has seen.
- **G5, lifted.** Q6 was answered on 2026-12-13 (decision D16, the whole annuity factor is
  exact); the list of T7c was shown and approved the same day (decision D15).
- **G6, cost.** If the budget of `analysis_budget.rs` cannot be met by T8e, work stops and the
  measurement goes to the maintainer: it is a condition that reopens option (b) of ADR 0019. No
  bound is weakened and no budget is raised without that decision.
  Threshold (decision D17, confirmed by the maintainer on 2026-12-13): on the case of 10,000
  periods with the rate solver, the new arithmetic is not slower than the engine of today.
  The guard compares the two in the same run, on the same machine and in the same build
  profile, where both exist; once the method itself has moved (T10) and no second
  implementation is left to compare with, it compares with a recorded baseline, with a stated
  margin and the caveat on the machine written in the test. It never asserts an absolute
  number of seconds.

## Preparation
- [x] T1 Golden impact run, before any other task [Golden impact; D4; AC5 baseline].
  Role: `core-engineer`.
  Files: `scripts/golden_impact.py` (read-only, reuses `collect_values` of
  `scripts/contract_window.py`), `python/tests/scripts/test_golden_impact.py`,
  `specs/0015-tvm-rates-precision/values-before.json`,
  `specs/0015-tvm-rates-precision/golden-impact.md`, the table "Current outcome of the AC5
  inputs" of `plan.md`.
  Steps: baseline on unchanged code; spike of the arithmetic of the first design on the call
  sites (no explain text, no version bump, no error report change); run
  `tv.limited_horizon/horizon-600-near-perpetuity` first, then every golden case of the methods
  of the version table, of `tv.compare`, `series.project`, `loans.number_of_instalments` and
  `analysis.*`, with the Rust and Python runners and `golden_impact.py compare`; measure the
  AC5 inputs on the baseline; revert the spike commit.
  Done when: `golden-impact.md` lists every file run with its tolerance and outcome and every
  digit that moved inside a tolerance; the AC5 table is filled; `loans.number_of_instalments`
  shows no changed digit; the spike is reverted.
  Result (2026-12-13): 316 files in scope, 0 outside tolerance; AC5 measured at -100, -65 and
  -66; four statements of the spec contradicted and corrected in the spec the same day. The run
  measured the first design: T8f repeats it on the wide arithmetic.

## Tests (write first, they must fail)
Role for T2 to T7b: `test-engineer`. Each new golden file names its independent source (the
50-digit reference script and the closed form). T2 to T7 were delivered on 2026-12-13, before
ADR 0019. A task is ticked where its done condition, as rewritten below, holds for what was
delivered; what ADR 0019 and decisions D9 to D14 change in the tests is T7b.

- [x] T2 [P] Rate domain and conversion errors [R1, R2, R4; AC1, AC2, AC5].
  Files: tests in `crates/fairmark-core/src/rates.rs`,
  `crates/fairmark-core/tests/rate_errors.rs`.
  Done when: the tests assert the verdict of the exact comparison for every compounding with
  m > 1, through `rates::growth_factor` until the helper `rates::in_domain` exists (T9 moves
  the assertions onto it); `FM-E008` at `/rate` with the `pointers`, `expected` and texts of
  plan section A for `rates.convert`, `tvm.xnpv` and `loans.instalment` form (a); for AC5,
  continuous rates of -66 and -100 give the R4 report in `rates.convert` and
  `loans.instalment`, never `FM-E012` and never a boundary rate, and -65 gives the value of the
  plan's AC5 table in `rates.convert`; R4 for a periodic rate
  (`r4_rates_convert_refuses_a_periodic_rate_whose_growth_is_zero`); they fail on the baseline
  or on a mutation.
- [x] T3 [P] Solver domain [R3; AC3, AC4].
  Files: tests in `crates/fairmark-core/src/tvm.rs`,
  `tests/golden/tvm.xirr/monthly-rate-below-minus-one.yaml`, `scripts/reference_time.py`.
  Done when: the rule of AC3 is asserted through `tvm.xirr` and `tvm.irr` until the solver takes
  its domain (T9 moves the assertions onto `newton`); the golden value is reproduced by the
  reference at 50 digits, tolerance 1e-17.
- [x] T4 [P] Present values rounded once [R5 to R10; AC6 to AC9, AC11, AC12].
  Files: `tests/golden/tvm.npv/rounded-once-15-percent.yaml`,
  `tests/golden/tvm.npv/negative-rate-five-periods.yaml`,
  `tests/golden/tvm.present_value/long-horizon-300-periods.yaml`,
  `tests/golden/dcf.fcff/flows-only-rounded-once-15-percent.yaml`,
  `tests/golden/tvm.xnpv/continuous-rate-10-from-1900-to-2199.yaml`,
  `crates/fairmark-core/tests/present_value_single_source.rs`,
  `crates/fairmark-core/tests/properties.rs`,
  `python/tests/test_reference_present_value.py`, `scripts/reference_npv_irr.py`,
  `scripts/reference_time.py`, `scripts/reference_dcf.py`.
  Delivered; three of its assertions changed with ADR 0019 and are items 1 to 3 of T7b,
  ticked with it on 2026-12-15.
  Done when: every expected value comes from a reference script; the cases of AC7 are asserted
  as correctly rounded (half a unit of the 26th decimal place); AC8 asserts half a unit of the
  last representable digit on every present value at whole periods, horizons 1 to 10,000, rates
  in [-0.9, 1], amounts 1e-6 to 1e12, and keeps the trend check with `TREND_LIMIT` 1e-27; R8 is
  asserted as the correctly rounded value for whole periods and mid period and as one unit for
  fractional times and continuous compounding; the tests fail on the baseline or on a mutation.
- [x] T5 [P] Annuity, future value and limited horizon at the limits [R8, R11, R12; AC10, AC13,
  AC14].
  Files: `tests/golden/tvm.future_value/small-payment-6600-periods.yaml`,
  `tests/golden/tvm.future_value/power-near-the-range.yaml`,
  `tests/golden/tvm.future_value/negative-rate-53-periods.yaml`,
  `tests/golden/tvm.annuity/future-value-near-the-range.yaml`,
  `tests/golden/tvm.annuity/due-negative-rate-20-periods.yaml`,
  `tests/golden/tv.limited_horizon/rate-close-to-growth.yaml`,
  `tests/golden/tv.limited_horizon/horizon-6600-discount-factor.yaml`,
  `python/tests/test_reference_tv.py`, `python/tests/test_reference_loans.py`,
  `scripts/reference_tv.py`, `scripts/reference_loans.py`.
  Done when: the references compute the annuity and the future value at 50 digits; the two
  cases near the range use rate 0.93 and 100 periods and are shown to fail on a mutation; a
  seeded property covers negative rates and values of |r − g| close to 0 and prints the bound
  found against R12; AC10 asserts that the two steps are equal and are 0; the other tests fail
  on the baseline. The sample of the property stays as delivered whatever the answer to Q6: it
  is where the closed form loses the most digits.
- [x] T6 [P] Results beyond the range, error report [R13; AC15].
  Files: `crates/fairmark-core/tests/error_reports.rs`,
  `tests/golden/tvm.future_value/error-result-beyond-the-range.yaml`.
  Done when: the tests assert `reason` `range`, `pointer` `/periods`, the other size inputs
  given in `pointers`, the limit in `expected` and a fix naming the fields, for `tvm.annuity`
  (present value beyond the range), `tvm.future_value` and `tv.limited_horizon`; the golden
  case is `tvm.future_value` with present value 1, rate 0.9458 and 100 periods; they fail on
  the baseline, where the report has no pointer.
- [x] T7 Future value not computed, versions [R14, R15; AC16, AC17; D1, D2, D5, D6].
  Files: `tests/golden/tvm.annuity/long-horizon-future-value-not-computed.yaml`,
  `tests/golden/tvm.annuity/future-value-beyond-the-range.yaml`,
  `crates/fairmark-core/tests/diagnostics.rs`, a version test in
  `crates/fairmark-core/src/registry.rs`.
  Done when: each golden case holds the present value of its closed form at 50 digits,
  `future_value` `null`, one `not_computed` entry with `out_of_range`,
  `inputs_to_change_pointers` equal to `["/periods", "/rate", "/payment"]`, `missing_any_of`
  and `permitted` empty, the convention line and no error; a test asserts the entry as nested
  by an analysis; a test asserts that an entry of another reason code has no key
  `inputs_to_change_pointers`; a test pins the fifteen versions of the plan's table and the
  envelope at version 2 with five reason codes and the new property outside `required`. The
  versions of the methods of D13 are added to that test in T8g.
- [x] T7b Test corrections after ADR 0019 [R6, R8, R19; AC7, AC8, AC21; D7 to D11, D14]. After
  #475 is merged into the branch for item 5; the other items do not wait.
  Files: `python/tests/test_reference_present_value.py`,
  `crates/fairmark-core/tests/rate_errors.rs`, `crates/fairmark-core/tests/properties.rs`,
  `specs/0015-tvm-rates-precision/golden-impact.md` (the tables of T4, by a note, not by a
  rewrite of the measurements).
  Items:
  1. AC8: add the assertion of half a unit of the last representable digit on every present
     value at whole periods; keep `test_ac8_signed_errors_at_a_negative_rate_do_not_grow_with_t`
     with `TREND_LIMIT` 1e-27 and say in its doc comment that the limit is twice the half unit
     of a value with 28 significant digits.
  2. R8: `test_r8_reported_discount_factors_*` expect the correctly rounded value for whole
     periods, and for half-period factors the correctly rounded square root; one unit only for
     fractional times and continuous compounding.
  3. D8: `D8_CEILING` becomes one unit of the last representable digit for fractional times and
     continuous compounding and half a unit for mid-period timing; the test of the library's
     series alone (`test_d8_accuracy_of_the_series_functions`) becomes a test of the series of
     `wide`.
  4. AC21 (decision D14): `loans.instalment` and `loans.amortisation_schedule`, form (a),
     continuous rate -65, expect the report of R19;
     `ac5_loan_form_a_at_a_valid_conversion_is_neither_refused_as_r4_nor_a_defect` is replaced
     by it.
  5. Canonical text: where a test of T2 to T7 compares the text of a decimal, of an explain
     formula or of a message, it asserts the canonical form.
  Done when: items 1 to 4 fail on the baseline for the reason they name; item 5 passes on the
  branch after the merge of #475; T4 is ticked with this task.
  Result (2026-12-15, after the merge of `main` with #475): "correctly rounded" is asserted as
  equality with the nearest decimal of the engine, computed from the exact rational value or
  the exact radicand by `round_once` and `round_root` of `scripts/reference_wide.py`; the unit
  of the last place is the grid of a decimal of 96 bits (29 significant digits up to about
  7.9), not 28 significant digits. Item 1: AC7 and both AC8 tests assert every present value
  at whole periods correctly rounded, before R6; on the engine of today 44 of 50, 294 of 300,
  126 of 236 and 1,199 of 1,201 values are not. Item 2:
  `test_r8_reported_discount_factors_are_correctly_rounded` adds mid period (the correctly
  rounded square root); 1,132 to 3,475 factors of each sample are not correctly rounded today,
  up to 22 units. Item 3: `D8_CEILING` is in units of the last place (1, 1/2 at mid period),
  the series test is `test_d8_accuracy_of_the_series_of_wide`; today 1.4 × 10^9, 1.5 × 10^11,
  1,442 and 2,609 units. Item 4: `ac21_loan_form_a_at_a_continuous_rate_of_minus_65_names_the_rate`
  replaces the AC5 test of the loans; both methods return `FM-E008` without a pointer today.
  Item 5: the AC11 tests of `properties.rs` compare the canonical text of the amount and the
  rate; `ac11_npv_steps_show_the_division`, which the merge of #475 broke (`0.0000` is now
  written `0`), passes again; the other two still fail on the multiplication of today (T10).
  The R6 assertions stay. `uv run just lint` passes except `mutants.py check-slices`, which
  fails on `wide.rs` and `present_value*` since T8a and T8e; the test suite fails by design.
- [x] T7c Callers of a power, a root, the exponential and the logarithm [R15; D13]. Role:
  `core-engineer`. Before T8a; changes no code.
  Files: `specs/0015-tvm-rates-precision/golden-impact.md` (a section "Callers of decision
  D13"), the call table of `plan.md`.
  Done when: every call of `checked_powi`, `checked_powd`, `powi`, `powd`, `checked_exp`,
  `checked_ln`, `exp`, `ln` and `sqrt` of `rust_decimal` in a calculation path of
  `fairmark-core` is listed with file and line, the building block it will call, and every
  method that reaches it, directly, through a technique or through an analysis; for each method
  outside the fifteen the list says whether its numbers can move and why; the candidates of the
  plan (`tvm.mirr`, `loans.number_of_instalments`, `series.project`) are confirmed or removed
  with the evidence. The orchestrator shows the list to the maintainer (gate G4); the spec's
  version table and R15 are updated with the answer.

## Implementation
Role for T8a to T13: `core-engineer`, except where a test part names the `test-engineer`. Each
task of T8a to T8d has two commits: the property test against the 50-digit references, written
first by the `test-engineer` and failing, then the code. Each task from T8g on ends with
`golden_impact.py compare` and the golden runners (G1).

- [x] T8a Wide integer type [R6, R8; D11]. After gate G2.
  Files: `crates/fairmark-core/src/wide.rs` (new), `crates/fairmark-core/src/lib.rs`,
  `crates/fairmark-core/tests/wide.rs`, `python/tests/test_reference_wide.py`.
  Done when: an unsigned integer of 64-bit limbs with 128-bit intermediate products offers
  exact add, subtract, multiply, divide with remainder, compare and the conversions from and to
  the mantissa of a `Decimal`; no `unsafe`, no dependency, no `f32` or `f64`; a seeded property
  test compares each operation with the integers of Python on operands of up to 100,000 bits;
  the tests give the same results on every platform of CI.
  Result (2026-12-13): `Wide` in `wide.rs`; `t8a_*` of `tests/wide.rs` pass on 326 pairs
  of operands (seeded, with 18 chosen by hand), eight of them of 20,000 to 100,000 bits, against the integers of Python.
  CI runs the Rust tests on Linux x86-64 only, the platform of this run, and no run exists
  before the pull request: equality on other platforms holds by construction (limbs of `u64`,
  products in `u128`, no result depends on `usize`) and is not shown by a run.
- [x] T8b Rational operations and the one rounding [R6, R8; D11, D12]. After T8a.
  Files: `crates/fairmark-core/src/wide.rs`, the same two test files. `rates.rs` is not a
  file of this task: `rates::pow` calls `wide` from T8g on, with the methods (line corrected on
  2026-12-13 to agree with the done condition below).
  Done when: `Exact` offers add, multiply, divide and the integer power; `round` returns the
  correctly rounded `Decimal` with the flags below the precision and beyond the range; the tie
  rule is the one read from `ops/div.rs` of `rust_decimal` 1.43.0, named in the doc comment
  with the lines read, written as a convention, and tested on ties built by hand against
  `Decimal` division; a seeded property test shows at most half a unit of the last
  representable digit against the 50-digit reference for `1 + r/m`, a product of period bases,
  an integer power up to 10,000 and the division of an amount by a factor, at rates from -0.9
  to 1; `compare` shows no difference from the baseline (no call site of a method is switched;
  `rates::pow` is switched in T8g with the methods).
  Result (2026-12-13): `Exact`, `Rounded` and `Exact::round` in `wide.rs`. The tie rule read
  is half to even (`ops/div.rs`, lines 398 to 408, 483 to 494, 569 to 590, and 684). `Rounded`
  is an enumeration (`Value`, `BelowPrecision`, `BeyondRange`) and not a value with two flags,
  so a value beyond the range cannot be read by mistake. `rates.rs` is not touched: the done
  condition leaves `rates::pow` to T8g; no call site moves, so
  `compare` has nothing to show and was not run. Cost: `golden-impact.md`, "Cost of the wide
  arithmetic (gate G6)".
- [x] T8c Square root [R8; D11]. After T8b.
  Files: `crates/fairmark-core/src/wide.rs`, the same two test files.
  Done when: the square root of an `Exact`, alone and multiplied by a factor of class 1, is
  rounded correctly by comparing the candidate with the exact value by squaring; a seeded
  property test shows at most half a unit against the 50-digit reference for half-period
  factors of curves of 1 to 300 periods.
  Result (2026-12-13): `Wide::isqrt` (Newton on integers, a number of steps fixed by the bit
  length, then one correction), `Exact::sqrt` and `Root` with `mul`, `recip` and `round`. The
  factor at mid period is `base.sqrt().mul(&factor_at_start)`; a discount factor is its
  `recip()`, a present value that times the amount. `t8c_*` pass on 373 roots and 150 curves
  of 1 to 300 periods, ties included.
- [x] T8d Series: logarithm, exponential, fractional power [R8; D11]. After T8b.
  Files: `crates/fairmark-core/src/wide.rs`, the same two test files.
  Done when: `ln`, `exp` and a fractional power as `exp(e × ln b)` run at a fixed working width
  with a fixed number of terms, both stated as constants with the proof of the error bound in
  the doc comment; no loop depends on the value of a remainder; a seeded property test shows
  every result within one unit of the last representable digit of the 50-digit reference, on
  the families of `golden-impact.md` ("Bounds measured by T4") and at the edges of the argument
  reduction; `wide::arithmetic()` holds the text of the width, the number of terms and the
  tie rule, with its test.
  Note (2026-12-13, correction made with T8e): the condition "`meta.arithmetic` reports the
  width, the number of terms and the tie rule" is taken out of this task and moved to T8g. No
  method calls the building blocks before T8g, and a result states only what the engine did
  (constitution IX).
  Result (2026-12-13): `Series`, `ln`, `exp` and `pow` in `wide.rs`, at 256 bits with 60 and
  50 terms. Proven relative errors before the rounding: 2^-242 (`ln`), 2^-220 (`exp`), 2^-200
  (`pow`); the largest measured against 80-digit values are 2^-253, 2^-249 and 2^-246. On the
  2,341 values of the sample every result is one of the two neighbours and also the nearest
  decimal. The commit of T8d switched `meta.arithmetic` to `wide::arithmetic()` for every
  result although no method calls the building blocks before T8g to T13; that switch was
  reverted on 2026-12-13 with T8e (see the note above), and `meta.arithmetic` is again the
  text of `main`. `wide::arithmetic()` and its test stay ready for T8g. The line of
  `explain.conventions` is `wide::series_convention()`, written by the methods that use a
  series. Cost: `golden-impact.md`.
- [x] T8e Shared present value function and building blocks, no method changed [R1, R5 to R9,
  R11, R13; D7, D16, D17]. After T8c and T8d. The annuity part waits for Q6 (gate G5).
  Files: `crates/fairmark-core/src/present_value.rs` and
  `crates/fairmark-core/src/present_value/arithmetic.rs` (new), `crates/fairmark-core/src/wide.rs`
  (the fixed width with a bound), `crates/fairmark-core/src/lib.rs`,
  `crates/fairmark-core/src/rates.rs` (`in_domain`), `crates/fairmark-core/src/error.rs`
  (`beyond_range`, the precision condition of R2 on the existing builders; the one of R4
  belongs to the conversion and is written in T9), `crates/fairmark-core/tests/analysis_budget.rs`,
  `crates/fairmark-core/tests/present_value.rs`, `crates/fairmark-core/tests/wide_single_source.rs`,
  `scripts/reference_present_value_blocks.py`, `python/tests/test_reference_present_value_blocks.py`.
  Done when: the module implements rules 1 to 8 of plan section B as rewritten after ADR 0019,
  each with a unit test that names its rule; `analysis_budget.rs` has a case at 10,000 periods
  through the rate solver and passes within the budget (gate G6); a source test fails on a call
  of a power, a root, `exp` or `ln` of `rust_decimal` in a calculation path outside `wide.rs`,
  with the callers not yet migrated listed as its exceptions; no call site is switched;
  `compare` shows no difference from the baseline.
  Result (2026-12-15): `present_value.rs` (errors, text of a formula, explain step) over
  `present_value/arithmetic.rs` (the numbers, which depends on `wide.rs` only so that the
  tests and the cost guard compile it from its source). Classes 1 and 2 are computed at 256
  bits with a proven error bound (`wide::Bounded`) and rounded when the bound holds no
  rounding boundary; otherwise that value is computed again exactly, once. The result is the
  one of the exact path in every case: proof in the doc comments of `Bounded`,
  `Bounded::round` and `Series::round_within`; tests `t8e_*` of `tests/present_value.rs`
  (18,680 values against the exact path, 37 values on a rounding boundary that all take the
  fallback, 24 next to one, the error bound itself on 2,263 random expressions). The annuity
  factor and the accumulation are one expression written once over the trait `Rational` and
  evaluated by both arithmetics (decision D16): 928 and 446 values of the reference, the gaps
  of T5 included, all correctly rounded. Rules 1 to 8 have the tests `rule_1_*` to `rule_8_*`.
  Gate G6, decision D17: 1.9 s against 5.1 s in release mode and 10.1 s against 26.2 s in the
  test profile, measured in the same run (`golden-impact.md`, "Fixed-width path with the
  exact fallback"). Not within the case of D17 and slower than today: dated flows at
  fractional times, by 1.4 to 3.6 in release mode; put to the maintainer. No call site moved:
  the changes to `rates.rs` and `error.rs` add functions that nothing calls yet;
  `golden_impact.py compare` on the engine built from this commit reports 700 golden files,
  0 values moved, and the tests of the core fail on the same 34 tests of T2 to T7 as before
  the task (878 pass, 849 before). Open points for the tasks that follow:
  the text of a formula is written with the `Display` of `Decimal` until #475 is merged
  (gate G2); the message of the R2 report cannot quote the rate while it is built on
  `FairmarkError::Overflow`, whose text is fixed (T9); the slope of the solver is to be taken
  from the same present values, since a slope computed through `rates::pow` on the exact path
  would cost minutes (T10; `plan.md`, "Numerical approach", item 7).
- [x] T8f T1 repeated on the wide arithmetic [Golden impact; G1]. After T8e.
  Files: `specs/0015-tvm-rates-precision/golden-impact.md` (generated part and a second
  measurement record).
  Steps: spike of the building blocks on every call site of plan sections B and C and on the
  callers of the list of T7c; `tv.limited_horizon/horizon-600-near-perpetuity` first; both
  golden runners and `golden_impact.py compare --write` on the 684 golden files; revert the
  spike.
  Done when: the record lists every moved value with its distance from the expected value
  before and after; for each method of D13 it says whether a value moved; the spike is
  reverted. Any existing golden value outside its tolerance, or any changed error: stop under
  G1, by file name, before T8g and T9.
  Result (2026-12-15): spike `d769618`, reverted by `23c717d`. Gate G1: no value of a golden
  file of `main` outside its tolerance, no error changed; `horizon-600-near-perpetuity`
  identical. 2,541 values moved in the scope of T1, at most 576 units of the last place for a
  single result (`loans.instalment`) and 129,547 units (1.3 × 10^-23) for a row of an
  amortisation schedule after the periodic rate moved to its nearest decimal. The methods of
  D13 all move: `tvm.mirr` (3 values), `loans.number_of_instalments` (3) and `series.project`
  (136 values, at most 14 units), which therefore moves to version 3 (decision D15). 4 files
  of the branch fail on the spike and wait for T9 and T12. Record: `golden-impact.md`, "T8f,
  on the wide arithmetic".
- [x] T8g Migration of the callers of decision D13 [R5, R15; D13]. After T8f and gate G4.
  Files: as the list of T7c names them (candidates: `crates/fairmark-core/src/tvm.rs` for the
  MIRR root and its present values, `crates/fairmark-core/src/loans.rs` for `ln_1p_over_x`,
  `crates/fairmark-core/src/series.rs` for its powers and conversions), the `schemas/` folders
  of the methods on the list, `schemas/index.json`, the version test of T7, the methodology
  pages of those methods (version line and migration note).
  Done when: every caller on the list the maintainer has seen calls `wide` through `rates::pow`
  or the shared function; each method whose numbers can move is bumped once, with its snapshots
  and its trailer; a property test per migrated function shows the guarantee of its class
  against the 50-digit reference; the exceptions of the source test of T8e that belong to these
  methods are removed; `meta.arithmetic` is switched to `wide::arithmetic()` in the commit
  that moves the first call site (`registry.rs`, one line), the test
  `t8d_a_result_reports_the_wide_arithmetic_only_once_a_method_uses_it` of `tests/wide.rs`
  becomes an equality with that text, and `docs/en/concepts/audit-trail.md` is updated with it
  (T15); `compare` under G1.
  Result (2026-12-16): `rates::pow` is the one entry for a power: a whole exponent is the
  exact power rounded once through `wide::round_once` (fixed width, exact fallback), any
  other exponent `wide::pow`. The continuous growth and discount factors are `wide::exp`;
  `rates::equivalent_rate` takes `ln g` from `wide::ln` and the root from the new
  `rates::rate_from_growth`, `m × (g^(1/m) − 1)` carried at the working width and rounded
  once, with the proof of the one-unit bound in its doc comment. The MIRR is
  `rate_from_growth` on the exact quotient of the two sums, and its present values and
  compounded values are the shared function (`present_value::compounded` is new; the struct
  `PresentValue` of the shared function is renamed `Reported`, since it now also holds a value
  carried forward). `loans::ln_1p_over_x` is `wide::ln` divided at the working width; its
  series on `Decimal` and `LN_1P_SERIES` are removed. The whole powers of `series.project` call
  `rates::pow`. No power, root, `exp` or `ln` of `rust_decimal` is left in `rates.rs`,
  `loans.rs`, `tvm::mirr` or `series.rs`; the source test keeps three exceptions, all of T10
  and T11. Two items of later tasks are done here because their method or function moved in
  this task: the continuous factors and `equivalent_rate` on `wide` (listed in T9 and T10),
  and the division `P / (1 + i)` of `loans.number_of_instalments` through the shared function
  (listed in T13; R15, one version carries every change of the method). Every method that
  uses a building block states it in `explain.conventions` (`rates::BuildingBlocks`):
  `rates.convert`, the three loans methods in form (a), `tvm.mirr`,
  `loans.number_of_instalments` and `series.project`. `meta.arithmetic` is
  `wide::arithmetic()` from this task on. Versions: `loans.number_of_instalments` 3,
  `tvm.mirr` 3, `series.project` 3. Tests: `t8g_*` of `rates.rs` against the vectors of
  `scripts/reference_wide.py`, `python/tests/test_reference_d13_callers.py` at 80 digits;
  written by the same agent as the code, so the independent check is T20. Gate G1:
  `golden_impact.py compare` reports 700 golden files and 0 that stop the work; the golden
  runners fail on 12 files, all added by this branch and asserting what T9 to T13 write, and on
  no file of `main`. Values moved by a number of units other than zero, by method:
  `loans.amortisation_schedule` 951 (at most 129,547 units of the last place,
  `french-rounded-converted-rate`, `/rows/238/interest_portion`), `series.project` 184 (14),
  `tvm.xnpv` 36 (13), `loans.instalment` 23 (148), `dcf.fcff` 11 (20), `tvm.xirr` 5 (10),
  `rates.convert` 5 (4), `tvm.future_value` 4 (43), `tv.limited_horizon` 3 (25),
  `loans.number_of_instalments` 3 (569), `tvm.mirr` 3 (3), `tvm.irr` 1 (4); all inside their
  tolerance or not asserted. Every method that moves is in the version table or in decision
  D15; the methods of the table are bumped by their own tasks. One contract case changes its
  outcome: the extreme input of `tvm.mirr` (the largest decimal as every flow and rate), which
  was `FM-E008` on `1 + rate`, is now the MIRR 0, since no factor other than 1 is needed;
  `FM-E008` of `tvm.mirr` is kept observed by a fixture of `codes_coverage.yaml`. Cost: on the
  case of D17, `tvm.irr` takes 4.7 s in release mode (32.9 units against the 30 recorded);
  one whole power costs 1.7 to 2.9 µs against 0.6 to 1.6 µs, and one root 35 µs against
  12 µs.
- [x] T9 Rate domains and `rates.convert` v3 [R1 to R4; AC1 to AC5; D3].
  Files: `crates/fairmark-core/src/rates.rs` (`period_base`, `growth_factor`,
  `equivalent_rate` on `wide`), `crates/fairmark-core/src/tvm.rs` (`check_guess`, `solve_rate`,
  `newton`), `crates/fairmark-core/src/loans.rs` (form (a) error mapping),
  `crates/fairmark-core/src/codes.rs` (meaning and pointer of `FM-E008`),
  `schemas/rates.convert/`, `schemas/index.json`, generated references.
  Done when: T2 and the unit test of T3 pass; the assertions of AC1 are moved onto
  `rates::in_domain` and those of AC3 onto the solver; R4 holds for continuous and periodic
  rates; the outcome of a growth beyond the range in `rates.convert` is recorded in
  `golden-impact.md` (the known gap of the plan); `rates.convert` is version 3 with its
  snapshots and the trailer `Numerical-change: rates.convert v2 -> v3`; `tvm.xirr` is not
  bumped yet.
  Note (2026-12-16): T8g already moved the continuous growth and discount factors to
  `wide::exp` and `equivalent_rate` to `wide::ln` and `rates::rate_from_growth`, because
  `series.project` and the loans moved in that task (R15). T9 does not repeat them: what it
  changes in `rates.rs` is the domain (R1), the base of a compounded rate (R2) and the growth of
  a conversion (R4).
  Result (2026-12-16): `rates::in_domain` is the one rule of R1, called by `check_guess`,
  `newton` and, through the shared function, by every check of a compounded rate. `newton`
  and `solve_rate` take the compounding of the rate solved (annual for `tvm.irr`); the
  convention of the solver states the domain. `rates::period_base` is the base rounded once
  by the shared function (`present_value::period_base`); `growth_factor` is the shared
  function (`CompoundingFactor::dated`, `present_value::growth`), so the growth of a periodic
  rate is the correctly rounded value of `(1 + r/m)^(m t)`, no longer a power of a rounded
  base. R2 and R4 are the new variant `FairmarkError::RateBelowPrecision` (code `FM-E008`,
  plan section A as corrected); R4 is checked in `rates::conversion_growth`, before any target
  rate, so it holds for every target and for periodic rates; the loans get it through
  `rates.convert` and never reach `FM-E012`. With the same compounding `rates.convert`
  returns the rate as given and reports its growth, with the step of R7 when it is 0, and
  states the arithmetic of the growth (`conversion_blocks`). AC1 is asserted on
  `rates::in_domain`, with a test tying the conversion to it; AC3 on `newton`, with a function
  defined at every rate so that only the domain can refuse an iterate; the earlier method
  tests stay as `r3_*`. Tests: every test of T2 passes except
  `ac21_loan_form_a_at_a_continuous_rate_of_minus_65_names_the_rate` (R19, T13); the unit
  tests of T3 pass, and `tvm.xirr/monthly-rate-below-minus-one` passes. `FM-E008` gains
  `reason` `range` in the catalogue (`codes.rs`, `i18n/codes.it.yaml`, `errors.md`).
  Gate G1 and the growth beyond the range: `golden-impact.md`, "T9, rate domains and
  `rates.convert` version 3". `rates.convert` is version 3; `tvm.xirr` is not bumped (T10).
  Open: the Italian prose of `errors.md` is stale until T16.
- [x] T10 Present values of `tvm` through the shared function [R5 to R10; AC4, AC6 to AC9, AC11,
  AC12].
  Files: `crates/fairmark-core/src/tvm.rs` (`npv`, `npv_raw`, `check_npv`, `present_value`,
  `period_discount_factors`, `xnpv`, `check_xnpv`, `dated_npv`, `irr`, `xirr`),
  `schemas/tvm.npv/`, `schemas/tvm.present_value/`, `schemas/tvm.xnpv/`, `schemas/tvm.irr/`,
  `schemas/tvm.xirr/`, `schemas/index.json`, `crates/fairmark-core/tests/mutants_tvm.rs`.
  Done when: T3 and the `tvm` part of T4 and T7b pass; the validation checks at `tvm.rs:108`
  and `tvm.rs:955` call the domain helper and no longer a discount factor; every reported
  discount factor of `tvm.present_value` equals the 50-digit reference at its last digit;
  versions `tvm.npv` 4, `tvm.present_value` 3, `tvm.xnpv` 3, `tvm.irr` 5, `tvm.xirr` 4, with
  one trailer each.
  Note (2026-12-16): the continuous discount factor `e^(−r t)` of `rates::discount_factor` is
  `wide::exp` since T8g; T10 does not repeat it and routes the present values through the
  shared function.
  Result (2026-12-16, not ticked: one condition waits for question Q8 of the spec): `tvm.npv`,
  `tvm.present_value` and `tvm.xnpv` take every present value and reported discount factor
  from the shared function (`present_value::present_value_over` keeps the divisor as the
  formula of the method writes it, `(1 + r)^t` at every t and the year fraction of a dated
  flow); `period_discount_factors` is a wrapper over the curve. `tvm.irr` and `tvm.xirr` walk
  the same curve and the same basis (`for_each_period`, `for_each_dated_flow`), so AC12 holds;
  Newton's method takes value and slope from one evaluation, the slope `−Σ t · PV_t / (1 +
  r/m)` from the same present values. The validation checks of `check_npv` and `check_xnpv`
  (`tvm.rs:111` and `tvm.rs:1015` before the change) call `rates::check_rate`, the domain
  helper and the base (R1, R2). Versions: `tvm.npv` 4, `tvm.present_value` 3, `tvm.xnpv` 3,
  `tvm.irr` 5, `tvm.xirr` 4, one trailer each; none of them is touched by a later task.
  `dcf.fcff` and `dcf.fcfe` read `period_discount_factors`, so their reported factors move
  here and they are bumped once, in T11. Tests: T3, AC6 of the three methods, AC7, AC8, AC9,
  AC11, AC12, R8 (`test_r8_reported_discount_factors_*`) and the mid-period sample of
  `tvm.present_value` pass. Not passing: `test_d8_bound_of_fractional_times`,
  `test_d8_bound_of_continuous_compounding` and `test_d8_accuracy_of_the_series_of_wide`
  (up to 24 units against the exact day count, at most 0.5 unit against the year fraction the
  engine reports and shows: question Q8), and the `dcf.fcff` half of
  `test_d8_bound_of_mid_period_timing` (T11). Gate G6, decision D17: `tvm.irr` at 10,000
  periods takes 12.6 units in release mode against the recorded 30 (2.0 s), 15.7 against 41 in
  the test profile, no margin; the guard of `analysis_budget.rs` now times the method. Gate
  G1: `golden-impact.md`, "T10".
  Closed (2026-12-16, after decisions D22 and D23): Q8 was answered by D23, option (b). The
  factor of a dated flow takes the exact ratio of the day count (`YearRatio`,
  `Basis::factor_of_ratio`, `DayCount::year_fraction_exact`), and `explain` writes that ratio
  in every factor. `test_d8_bound_of_fractional_times`, `test_d8_bound_of_continuous_compounding`
  and `test_d8_accuracy_of_the_series_of_wide` pass against the exact day count; the tests of
  `tests/dated_year_fraction.rs` assert the text. `test_d8_bound_of_mid_period_timing` fails on
  its `dcf.fcff` half only, which is T11. Q7 was answered by D22, applied in `rates.convert`
  version 3 (no further bump). The cost of D18 did not move (`golden-impact.md`, "Decisions D22
  and D23"); gate G1 holds. Ticked under the rule of 2026-12-16: the done condition holds and
  `uv run just lint` and `uv run just check-generated` pass.
- [x] T11 DCF engine and debt service through the shared function [R5, R6; AC6, AC7]. After T10.
  Files: `crates/fairmark-core/src/dcf/engine.rs`, `crates/fairmark-core/src/dcf/terminal.rs`,
  `crates/fairmark-core/src/dcf/fcff.rs`, `crates/fairmark-core/src/dcf/fcfe.rs`,
  `crates/fairmark-core/src/ratios/debt_service.rs`, `schemas/dcf.fcff/`, `schemas/dcf.fcfe/`,
  `schemas/ratios.debt_service/`, `crates/fairmark-core/tests/mutants_dcf_engine.rs`.
  Not parallel with T12: both regenerate `schemas/index.json`.
  Done when: the DCF part of T4 and T7b passes; the fallback branch and its convention are
  removed; the validation check at `ratios/debt_service.rs:207` calls the domain helper; every
  reported discount factor of the DCF equals the 50-digit reference at its last digit, the
  three named in `golden-impact.md` included; the unit test
  `ratios::debt_service::tests::present_value_steps_show_the_numbers` reads `96`, the canonical
  text; `long-horizon-400-periods` and `long-horizon-300-periods-mid-period` still pass;
  versions `dcf.fcff` 5, `dcf.fcfe` 3, `ratios.debt_service` 5, with one trailer each.
  Result (2026-12-16): the engine takes the curve of the shared function
  (`tvm::period_curve`, which also returns the factor at N); every present value and reported
  discount factor of a period is rounded once from its exact factor; the fallback and its
  convention are removed. The terminal value at N − 0.5 is divided by the factor at N divided
  by the square root of the base of the terminal rate, a new building block of class 2
  (`CompoundingFactor::half_period_earlier`, tested against the 50-digit vectors of mid
  period, written by the same agent as the code). `ratios.debt_service` divides each CFADS by
  `(1 + r)^t` and checks its rate with `rates::check_rate`. `wide_single_source.rs` has no
  exception left. Tests: the DCF half of `test_d8_bound_of_mid_period_timing`, the three named
  factors, `ac6_debt_service_shows_the_division` and the unit test pass; the golden cases
  `flows-only-rounded-once-15-percent`, `long-horizon-400-periods` and
  `long-horizon-300-periods-mid-period` pass. Tests on `main` changed with the versions:
  `mutants_dcf_engine.rs` (the chain DF_(k−1) / (1 + r_k) is now 1 / (1 + r)^k),
  `ratios_partial.rs`, `test_providers.py`. Versions `dcf.fcff` 5, `dcf.fcfe` 3,
  `ratios.debt_service` 5, one trailer each. Gate G1 and cost: `golden-impact.md`, "T11".
  Ticked under the rule of 2026-12-16.
- [x] T12 Annuity and future value [R11 to R14; AC13 to AC16; D1, D2, D6]. After the answer to
  Q6 (gate G5).
  Note (2026-12-16, decision D22): `rates.convert` is the first method with an `out_of_range`
  entry, so the diagnostics part of this task is done with D22: `ReasonCode::OutOfRange`, the
  field `inputs_to_change_pointers` with `skip_serializing_if`, `NotComputed::out_of_range`,
  `nested`, the field in `not_computed.rs` and `ratios/mod.rs`, the docstring of `_core.py`,
  the reason codes of `docs/en/concepts/audit-trail.md`, and `schemas/envelope/v2.json`
  regenerated (`spec_0015_envelope_stays_at_version_two_with_additive_changes` passes). T12
  keeps the annuity and the future value and uses that constructor; it does not repeat the
  diagnostics part.
  Files: `crates/fairmark-core/src/tvm.rs` (`annuity_factor`, `accumulation`, `annuity`,
  `future_value`, `level_factor_steps`), `crates/fairmark-core/src/diagnostics.rs`
  (`ReasonCode::OutOfRange`, the field `inputs_to_change_pointers` with
  `skip_serializing_if`, `NotComputed::out_of_range`, `nested`),
  `crates/fairmark-core/src/not_computed.rs` and `crates/fairmark-core/src/ratios/mod.rs` (the
  three places that build an entry), `crates/fairmark-core/tests/mutants_tvm.rs`,
  `python/fairmark/tvm.py` and `python/fairmark/_core.py` (docstrings only),
  `schemas/tvm.annuity/`, `schemas/tvm.future_value/`, `schemas/envelope/v2.json`,
  `schemas/index.json`.
  Done when: T6 for the two methods, the `tvm` part of T5 and the golden cases of T7 pass; the
  property of T5 prints a bound within R12 on its whole sample; the test
  `annuity_closed_form_applies_at_a_rate_gap_of_exactly_one_billionth` is rewritten as Q6
  decides (with the recommended answer: the closed form at every gap other than zero, no direct
  sum); `AnnuityOutput.future_value` is nullable with its doc comment and units; the key
  `inputs_to_change_pointers` is written only on `out_of_range` entries and the existing key
  test of `tests/diagnostics.rs` passes unchanged; `ENVELOPE_VERSION` is 2,
  `schemas/envelope/v1.json` is unchanged and `--diff-against` classes the change of `v2.json`
  as additive; versions `tvm.annuity` 3 and `tvm.future_value` 3, with one trailer each.
  Result (2026-12-16): every value of an annuity is one rational expression of the inputs,
  rounded once, through `present_value::Annuity` (decision D16): the factor, the present value
  (`Annuity::present_value`, the payment times the exact factor), the value at n of the
  payments (`accumulation`) and the future value of `tvm.future_value`
  (`Annuity::future_value`, `PV (1 + r)^n` plus the accumulation). `tvm::annuity_factor` keeps
  its signature and computes the same expression, so the direct sum, `NEAR_EQUAL` and the step
  "direct sum" are removed for every caller; `level_factor_steps` relabels the factor of an
  annuity due as one step. `explain` writes each value as its expression with the numbers
  substituted, one term for each amount given in `tvm.future_value`. R13 is
  `error::beyond_range` at `/periods` with `/rate`, `/growth`, `/payment` and `/present_value`
  as given; R14 is `NotComputed::out_of_range` with `inputs_to_change_pointers`
  `["/periods", "/rate", "/payment"]` (`/growth` after `/rate` when given, the reading of "the
  inputs that set the size" that R13 uses), the reason and the convention line in `error.rs`.
  The catalogue entry of `FM-E008`, its Italian text and `errors.md` state the report of R13.
  Tests: T6 for the two methods, the `tvm` golden cases of T5 and T7, the AC16 tests of
  `tests/diagnostics.rs` (the key test unchanged), the property of T5 (worst bounds 5.99 ×
  10^-29, 6.14 × 10^-29 and 5.81 × 10^-29 of the value; 2.04 × 10^-26 for
  `tv.limited_horizon`, all within R12) and the three rewritten tests of `mutants_tvm.rs`
  (`annuity_closed_form_applies_at_every_gap_other_than_zero`,
  `annuity_long_horizon_returns_the_present_value_without_the_future_value`,
  `future_value_shows_one_expression_of_the_inputs`). The factor of `tv.limited_horizon` and
  of the loans moves with it; their versions are bumped once in T13, as `dcf.fcff` moved in
  T10 and was bumped in T11. `schemas/envelope/v1.json` is unchanged and `--diff-against` the
  schemas of `main` reports additive changes and new versions only. Gate G1:
  `golden-impact.md`, "T12". Written by the same agent as the code of T8e to T11: the
  independent check is T20. Ticked under the rule of 2026-12-16.
- [x] T13 Limited horizon, `tv.compare` and loans [R5, R8, R12, R13, R15, R19; AC6, AC10, AC14,
  AC15, AC17, AC21; D5, D14]. After T10 and T12.
  Files: `crates/fairmark-core/src/tv/limited_horizon.rs`,
  `crates/fairmark-core/src/tv/compare.rs` (`Compare::VERSION` 4 and the pinned versions of its
  test), `crates/fairmark-core/src/loans.rs` (`level_instalment` with the report of R19, the
  division of `number_of_instalments`), `schemas/tv.limited_horizon/`,
  `schemas/loans.instalment/`, `schemas/loans.amortisation_schedule/`, `schemas/tv.compare/`,
  `schemas/index.json`, `docs/en/methods/tv-compare.md` if the page states a version,
  `crates/fairmark-core/tests/mutants_loans.rs`, `crates/fairmark-core/tests/codes_coverage.rs`.
  Done when: the rest of T5, T6, T7 and item 4 of T7b pass; `loans.instalment` and
  `loans.amortisation_schedule` at a continuous rate of -65 return the report of R19, with its
  pointer and its fix; `present_value_single_source.rs` passes with the solver derivatives as
  its only exceptions (and `tvm.mirr` only if the list of T7c left it out); the source test of
  T8e has no exception left; versions `tv.limited_horizon` 3, `tv.compare` 4,
  `loans.instalment` 3, `loans.amortisation_schedule` 3, with one trailer each;
  `schemas/index.json` matches AC17 with the eighteen methods of the version table.
  Note (2026-12-16): the division `P / (1 + i)` of `loans.number_of_instalments` goes through
  the shared function since T8g, which moved the method to version 3 (R15: one version carries
  every change of the method). T13 neither repeats that division nor bumps that method again.
  Note (2026-12-16, decision D21): the `expected` of the report of R19 is "a periodic rate
  whose annuity factor is at most about 7.9 × 10^28", the text specific to R19, and not the
  `expected` of R13. `tests/rate_errors.rs` (the constant `BEYOND_RANGE`, line 341, used by
  `ac21_loan_form_a_at_a_continuous_rate_of_minus_65_names_the_rate`) is corrected to it in
  this task.
  Note (2026-12-16, decision D24, applied before T13): the explain of a curve of period rates
  is a chain, `present_value::Curve` (`tvm.present_value`, the DCF engine); `tvm::period_curve`
  returns it. Tests `tests/curve_explain.rs` and `python/tests/test_reference_curve_explain.py`,
  written by the same agent as the code. Record: `golden-impact.md`, "Decision D24".
  Result (2026-12-16): `tv.limited_horizon` takes every output from the shared function: the
  value of the flows is `tvm::annuity_present_value` (the flow times the exact factor, shared
  with `tvm.annuity`), the discount factor `present_value::discount_factor` of `(1 + r)^n`, the
  residual value its division; `ratio_power` is not needed, because the step "Discount factor
  from N + n to N" is `(1 + r)^−n` at every growth and the power inside the factor is the step
  of `annuity_factor`. R13 names the inputs of the value refused (`/rate`, `/growth`, `/flow`
  for the flows; `/rate` for the discount factor; `/rate`, `/residual_value` for the residual
  value; all for the terminal value). `level_instalment` divides the balloon by `(1 + i)^n`
  in the shared function, computes the factor first, and raises `error::instalment_beyond_range`
  (R19, D21) at the rate field of the form; the step "Discount factor of period n" is removed.
  Versions `tv.limited_horizon` 3, `tv.compare` 4, `loans.instalment` 3,
  `loans.amortisation_schedule` 3, one trailer each. Tests: every test of T2 to T7b passes,
  the Rust suite of the core in full; `present_value_single_source.rs` keeps the helpers and
  the slope as its only exceptions, `wide_single_source.rs` none. Tests changed with the
  versions: the pinned versions of `tv.compare`, the technique version of the DCF terminal
  (`dcf::terminal::tests`), the label of the discount factor below the precision in
  `test_reference_tv.py` (R7 says so in the label). `mutants_loans.rs` and `codes_coverage.rs`
  needed no change. Gate G1: `golden-impact.md`, "T13". Ticked under the rule of 2026-12-16.
  Note (2026-12-16, decision D26): the two open points of T13 are fixed in the same branch,
  tests first (`tests/range_reports.rs`, written by the same agent as the code). The present
  value of a balloon beyond the range is `error::balloon_beyond_range`, the report of R19 with
  `/balloon_amount`; both share `error::loan_beyond_range`. In `tvm.present_value` a discount
  factor beyond the range is `null` with an `out_of_range` entry (`Curve::discount` returns it
  as `None`; the DCF engine keeps its `FM-E008`), a present value or a sum beyond the range is
  `error::beyond_range` at `/cash_flows/k` or `/cash_flows`. The items of `discount_factors`
  are nullable in `schemas/tvm.present_value/v3.output.json` (version 3, unreleased);
  `errors.md`, the catalogue entry of `FM-E008` and its Italian text are updated. Gate G1:
  `golden-impact.md`, "Decision D26".
  Note (2026-12-16, decision D27): the last two cases of an `FM-E008` without a field, the DCF
  and the amounts of the loans, and every further path of the scan of the version table, get
  the report shape of R13, R19 and D26. Tests first (`tests/range_reports.rs`, section D27, and
  `tests/range_scan.rs`, written by the same agent as the code; each failed on the code before
  it). One helper, `error::locate_overflow`, gives the bare `FM-E008` of an arithmetic step its
  report; the DCF engine reports through `EngineOutput::beyond_range` and
  `TerminalContext::technique_beyond_range`. Schemas: the discount factors of `dcf.fcff` v5,
  `dcf.fcfe` v3 and `tvm.xnpv` v3 nullable (unreleased). `errors.md`, the catalogue entry of
  `FM-E008` and its Italian text updated; the Italian page `reference/errors.md` was already
  stale before this change and is left to the translation of T14. Gate G1: `golden-impact.md`,
  "Decision D27".

## Documentation
- [x] T14 Methodology pages [Documentation impact; R6, R8, R12, R19; D7, D8, D11]. Role:
  `docs-writer`.
  Files: `docs/en/methods/tvm-npv.md`, `tvm-present-value.md`, `tvm-xnpv.md`, `tvm-irr.md`,
  `tvm-xirr.md`, `tvm-annuity.md`, `tvm-future-value.md`, `tv-limited-horizon.md`,
  `dcf-fcff.md`, `dcf-fcfe.md`, `ratios-debt-service.md`, `loans-instalment.md`,
  `loans-amortisation-schedule.md`, `loans-number-of-instalments.md`, `rates-convert.md`, and
  the pages of the methods of D13.
  Done when: each bumped method has its version line and migration note; each page states the
  guarantee of its class (correctly rounded for whole periods and mid period; within one unit
  of the last digit, with the working width and the number of terms, for fractional times and
  continuous compounding) and, beside it, the value measured after the change by T4, T5 and
  T7b; the tie rule of the one rounding is stated once and linked; the loans pages state the
  report of R19; the direct sum is described or removed as Q6 decides; "Long horizons" of
  `tvm-annuity.md` describes decisions D1 and D6; the examples are regenerated from the engine,
  in canonical text; `uv run just docs` passes.
  Result (2026-12-17): the eighteen pages of the version table (`tv-compare.md` already had its
  version line from T13) state the version, the change it carries, the guarantee of the class
  of each output and the error reports of R13, R19 and D27; the not-computed outputs of D1, D22,
  D26 and D27 are described where they occur. The tie rule, the three classes, the series
  constants, the totals and `meta.arithmetic` are stated once, in
  `docs/en/concepts/determinism.md` ("Precision of computed values"), and linked from every
  page; the chain explain of D24 with its bound is in `docs/en/concepts/audit-trail.md` ("The
  explain of a curve") and on `tvm-present-value.md`. Measured values quoted are those the
  tests of T4, T5 and T7b print on the engine of this branch (`pytest -s`): whole periods and
  the 26,172 reported factors correctly rounded; fractional times, continuous compounding and
  mid period within 0.5 unit; R12 at most 6.14 × 10^-29 of the value (annuity, future value)
  and 4.8 × 10^-28 (`tv.limited_horizon`; corrected on 2026-12-17 to 1.0 × 10^-28: the
  test divided its reference annuity factor at 28 digits and measured its own rounding). Every Python snippet of the pages was run against
  the engine and every shown output equals the engine's text; `tvm-annuity.md` printed the
  wrong convention (`conventions[-1]`), corrected to `conventions[1]`. The English part of
  `docs_sync.py coverage` passes, and both sites build in strict mode
  (`scripts/docs.py build`); `uv run just docs` stops on the Italian version lines and the
  stale Italian pages, which are T16.
- [x] T15 [P] References and release notes [Interfaces; Documentation impact]. Role:
  `docs-writer`.
  Files: `docs/en/reference/errors.md` (prose; generated rows through `uv run just generate`),
  `i18n/codes.it.yaml`, `docs/en/reference/migration.md`, `docs/en/concepts/audit-trail.md`
  (reason codes and `meta.arithmetic` only), `changes/217.numerical.md`,
  `changes/189.breaking.md`.
  Done when: `FM-E008` states its conditions and pointer, R19 included; `out_of_range` is in
  the list of reason codes and `inputs_to_change_pointers` is described as present only with
  it; the release note says that every reported present value and discount factor is the
  correctly rounded value of its formula, or within one unit of its last digit with a
  fractional time or continuous compounding; nothing on the canonical text is written here
  (it belongs to #475); `scripts/docs_sync.py impact` and `coverage` pass.
  Result (2026-12-17): `errors.md` reads as one page (the example of R13 moved under its
  paragraph, references to the spec and to past behaviour removed from the prose; the generated
  catalogue rows are unchanged). `migration.md` gains the versions of the eighteen methods, the
  nullable outputs and a section "Precision of present values and powers". `audit-trail.md`
  describes `meta.arithmetic` and the chain explain; its list of reason codes already had
  `out_of_range` and `inputs_to_change_pointers` (D22). Fragments: `217.numerical.md`,
  `217.fix.md`, `189.breaking.md`, `189.improvement.md`, each with its Italian translation in
  `changes/it/`. `uv run just generate` leaves no difference. `docs_sync.py impact` passes;
  `coverage` fails only on the version lines of `docs/it/`, which are T16.
- [x] T16 Italian edition. Role: `translator`. After T14 and T15.
  Files: the pages of T14 and T15 under `docs/it/`, `changes/it/217.numerical.md`,
  `changes/it/189.breaking.md`.
  Done when: `uv run just i18n` reports no stale or missing translation; the terms follow
  `i18n/glossary.yaml`.
  Done on 2026-12-17: 23 Italian pages updated and stamped, glossary extended with twelve terms;
  the four Italian release-note fragments were already in the branch and current.
- [x] T17 Regeneration check. Role: `core-engineer`.
  Files: `schemas/`, `docs/en/reference/methods.md`, `.claude/` if touched,
  `specs/method-evidence.yaml` if it names a version.
  Done when: `uv run just generate` leaves no difference;
  `scripts/schema_snapshots.py --check` and `--diff-against` the schemas of `main` report new
  versions and additive changes only.
  Done on 2026-12-17 by the orchestrator: `just generate` leaves no difference; the snapshots
  are current (44 methods) and the diff against `main` reports additive changes and new
  versions only.

## Verification
- [x] T18 Full gate. Role: orchestrator.
  Done when: `uv run just check` passes; `main` with the reworded principle I, ADR 0002 and
  AGENTS.md is merged into the branch; `golden_impact.py compare` is attached to the pull
  request with `golden-impact.md`; the pull request body states the tier, the version table and
  one `Numerical-change` trailer per bumped method for the squash commit.
- [x] T19 [P] Review of the whole branch. Role: `code-reviewer`.
  Done when: every finding is fixed in the branch; the checklist of AC6 (a search for a present
  value computed outside `present_value.rs`, and for a power, a root, `exp` or `ln` of
  `rust_decimal` outside `wide.rs`) is recorded in the review.
- [x] T20 [P] Numerical audit. Role: `numerical-auditor`.
  Done when: every new golden case and every existing case listed in "Golden impact" is
  recomputed independently at 50 digits; the three classes are confirmed on a seeded sample
  (half a unit for rational operations and the square root, one unit for the series), and the
  bounds of R6, R8 and R12 with them; the error bound of each series is checked; determinism
  across the platforms of CI is checked; AC18 and AC19 are confirmed on the results of this
  branch; every finding is fixed; all AC are ticked in `spec.md` by the orchestrator.
  Note (2026-12-17): finding B1 of the audit (the Actual/Actual (ISDA) year fraction rounded
  piece by piece) is fixed by decision D31: `dates.year_fraction` and `dates.schedule` move to
  version 2, with the trailers `Numerical-change: dates.year_fraction v1 -> v2` and
  `Numerical-change: dates.schedule v1 -> v2` in the commit of the fix. The reference test and
  the code were written by the same agent; the independent check is the audit's own script.
  Done on 2026-12-17. T18: `uv run just check` passes on the branch with `main` merged; the
  pull request carries `golden-impact.md`, the tier, the version table of 20 methods and one
  `Numerical-change` trailer per bumped method. T19: one review round, no blocking finding;
  findings S1 to S7 and N1 to N7 fixed (decisions D29 and D30). T20: three passes; the
  blocking finding B1 fixed by D31 (`dates.year_fraction` 2, `dates.schedule` 2), the
  rate-conversion finding by D32, the silent zero by D33; the two equivalent mutants decided
  by the maintainer; the third pass found nothing. Every acceptance criterion is verified.

## Amendment of 2026-12-25 (issue #556, approved by the maintainer on 2026-12-25)
- [ ] T21 Tests first: AC22 to AC24 in `crates/fairmark-core/tests/capital_budgeting_promotion.rs`,
      expected values from `scripts/reference_capital_budgeting.py`. Done: they fail on the
      engine of `8acb85f`.
- [ ] T22 `tvm.mirr` version 4: the growth from the sums before their rounding through one
      function shared with `tvm.xmirr` (R20), the outcomes below the precision and beyond the
      range kept apart (R21), registry version 4, `uv run just generate`. Done: AC22 to AC24 and
      the golden cases of `tvm.mirr` and `tvm.xmirr` pass.
- [ ] T23 Documentation: `docs/en/methods/tvm-mirr.md`, the migration guide and the release note
      fragment, both editions. Done: `docs_sync.py impact` and `i18n.py check` pass.
