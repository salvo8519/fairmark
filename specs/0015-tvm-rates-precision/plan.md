# SPEC-0015 — Plan

Status: active (SPEC-0015 approved by the maintainer on 2026-12-13, decisions D1 to D4). Issues
#217, #175, #302 and #189. The spec is the source of truth; this plan says how, in which order
and in which pull request. Line numbers refer to the code of the branch on 2026-12-13. The four
open questions of the first version of this plan were answered by the maintainer on 2026-12-13
(decisions D5 to D8 of the spec, section "Decisions of 2026-12-13" below). Task T1 has run: its
record is `golden-impact.md`. Tasks T2 to T7 then measured the bounds of the first design
(`golden-impact.md`, "Bounds measured by T4" and "Bounds measured by T5"), and two of its rules
could not keep R6 and R8. ADR 0019 and the maintainer's decisions D9 to D14 of 2026-12-13
answer that: one canonical text for a decimal, delivered by issue #475 before T8, and one wide
exact integer arithmetic inside the core for the building blocks. The sections below are
rewritten for them; where a rule of the first design is replaced, the text says so. Question
Q6, on the annuity factor, was answered on 2026-12-13: option (a), decision D16.

## Delivery: one branch, one pull request

| | |
| --- | --- |
| Branch | `fix/217-tvm-rates-precision`, in its own worktree, from an up-to-date `main` |
| Title | `fix(tvm)!: rate domains, one present value function, range of intermediate values` |
| Body | `Closes #217`, `Closes #175`, `Closes #302`, `Closes #189`; tier; the version table; `golden-impact.md` |
| Tier | Numerical change: one `code-reviewer` pass and one `numerical-auditor` audit before merge |
| Labels | `numerical-change` |

Why one pull request and not one per section of the spec:

- R15 gives each method exactly one version. Seven methods are changed by more than one section
  (`tvm.xnpv`: A and B; `tvm.xirr`: A and B; `tvm.annuity`: C and D; `tv.limited_horizon`: B and
  C; `loans.instalment` and `loans.amortisation_schedule`: A, B and C; `tvm.future_value`: C and
  D). A pull request per section would either bump these methods twice or leave a numerical
  change on `main` under the old version, and `scripts/schema_snapshots.py --diff-against`
  refuses a later change to a version already on `main` unless it is additive.
- The spec asks for one numerical audit. One branch gives the auditor one diff and one set of
  golden cases.
- The steps below are still separate commits, one per task, so the review can follow them.

Order of work on the branch, six steps:

1. **Golden impact (T1).** Done: baseline of every existing golden case and a first spike.
2. **Tests (T2 to T7, then T7b).** Written by the `test-engineer`, committed failing; T7b
   corrects them for ADR 0019.
3. **Dependency and list (T7c, and issue #475).** The canonical text of a decimal is on `main`
   through the pull request of #475 and is merged into this branch before T8. T7c lists every
   caller of a power, a root, `exp` or `ln` and the methods of decision D13; the orchestrator
   shows the list to the maintainer.
4. **Core (T8a to T8g, then T9 to T13).** The wide arithmetic and the shared present value
   function; T1 repeated on them (T8f); then the methods, one bump per method.
5. **Documentation (T14 to T17).** Methodology pages, references, release notes, Italian edition.
6. **Verification (T18 to T20).** Gate, review, audit.

The pull request of #475 is separate because the text rule concerns every method and moves no
number, no schema and no version (ADR 0019 C7): mixed with eighteen numerical bumps, a reviewer
could not tell a changed text from a changed number. This branch needs it first because its
tests assert canonical text and its explain steps are written through the one formatter.

The squash commit of the merge carries one trailer `Numerical-change: <method> v<N> -> v<N+1>`
per bumped method, copied from the commits of T8g and T9 to T13.

## Design

### Version table confirmed from the call graph
Read from the code; T1 confirms it by running the engine.

| Building block | Callers found | Methods reached |
| --- | --- | --- |
| `rates::period_base` (`rates.rs:100`) | `growth_factor`, `discount_factor`, `discount_factor_derivative` | `rates.convert`; `tvm.xnpv` (`tvm.rs:955`, `989`); `tvm.xirr` (`dated_npv`, `dated_npv_derivative`, `solver_grid_for`); `loans.*` form (a) through `rates::convert` (`loans.rs:218`, `271`); `series.project` through `rates::equivalent_rate` (`series.rs:373`) |
| `tvm::newton` (`tvm.rs:509`) | `solve_rate` | `tvm.irr` (`tvm.rs:208`), `tvm.xirr` (`tvm.rs:1124`) |
| `tvm::discount_factor` (`tvm.rs:31`) | `npv_raw`, `npv_derivative`, `npv`, `level_instalment` (`loans.rs:384`), `ratios/debt_service.rs:207` and `403` | `tvm.npv`, `tvm.irr`, `loans.instalment`, `loans.amortisation_schedule`, `ratios.debt_service` |
| `tvm::period_discount_factors` (`tvm.rs:618`) | `present_value` (`tvm.rs:704`), `dcf/engine.rs:2213` | `tvm.present_value`, `dcf.fcff`, `dcf.fcfe` |
| division written in the DCF | `dcf/engine.rs:2254` to `2296`, `dcf/terminal.rs:1267` to `1327` | `dcf.fcff`, `dcf.fcfe` |
| `rates::discount_factor` multiplication | `dated_npv` (`tvm.rs:859`), `xnpv` (`tvm.rs:995`) | `tvm.xnpv`, `tvm.xirr` |
| `rates::inverse_pow` used directly | `tv/limited_horizon.rs:157` | `tv.limited_horizon` |
| `tvm::annuity_factor` (`tvm.rs:1365`) | `annuity`, `future_value` (`tvm.rs:1732`), `level_instalment` (`loans.rs:404`), `tv/limited_horizon.rs:126` | `tvm.annuity`, `tvm.future_value`, `loans.instalment`, `loans.amortisation_schedule`, `tv.limited_horizon` |

Result: every row of the spec's version table is confirmed. Two more callers were found:

- `tv.compare` runs `tv.limited_horizon` (`tv/compare.rs:430`) and its test
  `technique_versions_are_pinned_with_the_compare_version` (`tv/compare.rs:588` to `614`)
  requires a bump of `tv.compare` when a technique version changes. Decision D5: `tv.compare`
  moves from version 3 to 4; the spec's table now holds it.
- `series.project` calls `rates::equivalent_rate` from annual compounding only, where the base
  `1 + g` is exact and positive. No result changes; T1 confirmed it (0 values moved).

`loans.number_of_instalments` divides the principal by `1 + i` once (`loans.rs:677`): it is
routed through the shared function, which performs the same single division. T1 measured it: no
digit changes in its 15 golden files.

Calls of a power, a square root, `exp` or `ln` of `rust_decimal` in a calculation path
(decision D13: one implementation, so each moves to the wide arithmetic). The table was read
from the code on 2026-12-13 and confirmed by the search of task T7c the same day; the full
list, with every method reached through a technique or an analysis, is the section "Callers
of decision D13" of `golden-impact.md`.

| Call | Where | Building block after (class) | Methods reached | In the version table |
| --- | --- | --- | --- | --- |
| `checked_powi` in `rates::pow` | `rates.rs:92` | `Exact::powi`, rounded once (1) | every method of section B and C; `tvm.mirr` (`tvm.rs:1214`, `1224`) | yes; `tvm.mirr` by decision D15 |
| `checked_powd` in `rates::pow` | `rates.rs:94` | `wide::pow`, `exp(e × ln b)` (3) | `tvm.xnpv`, `tvm.xirr` (dated flows) | yes |
| `checked_exp` | `rates.rs:117`, `175` | `wide::exp` (3) | `rates.convert`, `tvm.xnpv`, `tvm.xirr`, loans in form (a) | yes; `loans.number_of_instalments` by decision D15 |
| `checked_ln`, `checked_exp` in `rates::equivalent_rate` | `rates.rs:208` to `215` | `wide::pow` with exponent `1/m`, `wide::ln` (3) | `rates.convert`, loans in form (a) (`loans.number_of_instalments` included), the solver grid of `tvm.xirr` (`tvm.rs:290`), `series.project` (`series.rs:373`, conversion `CompoundRoot`) | yes; `series.project` and `loans.number_of_instalments` by decision D15 |
| `checked_ln` in `ln_1p_over_x`, and the series the same function sums on `Decimal` below 0.01 | `loans.rs:433`, `436` onwards | `wide::ln`, then one rounding (3) | `loans.number_of_instalments` | decision D15 |
| `checked_ln`, `checked_exp` of the MIRR root | `tvm.rs:1263` to `1266` | `wide::pow` with exponent `1/n` (3) | `tvm.mirr` | decision D15 |
| `checked_powi` | `series.rs:383`, `397` | `Exact::powi`, rounded once (1) | `series.project` | decision D15 |
| `sqrt` | `tvm.rs:634`, `dcf/engine.rs:2262`, `dcf/terminal.rs:1233` | `Exact::sqrt` with the factor of class 1 (2) | `tvm.present_value`, `dcf.fcff`, `dcf.fcfe` | yes |

Result of T7c: no method outside the fifteen of the table (before decision D15) and the three of decision D15
(`tvm.mirr`, `loans.number_of_instalments`, `series.project`) has such a call in its
calculation path. Two points differ from what this plan had read:

- `series.project` does not only use powers on exact bases. Its conversion `CompoundRoot`
  takes the root `(1 + g)^(1/m)` through `rates::equivalent_rate`, a series of class 3, so a
  moved last digit is expected in T8f. Decision D15 bumps the method in that case.
- `loans::ln_1p_over_x` holds a second logarithm, a series on `Decimal` that stops when a term
  vanishes. It moves to `wide::ln` with the call next to it (T8g).

`tvm.mirr` stops being the exception of R5: its present values of negative flows go through
the shared function.

### A. Rate domains (R1 to R4)
- **One domain helper.** `rates::in_domain(rate, compounding) -> bool`: `rate > -m` compared on
  the decimal as read, always true for continuous compounding. `tvm::check_guess`
  (`tvm.rs:267`) already holds this comparison for the guess: it calls the helper, so the rule
  is written once (R1; AC1). Until T9 writes the helper, the tests of AC1 and AC3 assert the
  rule through `rates::growth_factor`, `tvm.xirr` and `tvm.irr`; T9 moves those assertions onto
  the helper and the solver.
- **Validation checks.** Three input checks use a discount factor only to raise the domain
  error: `check_npv` (`tvm.rs:108`, `tvm.rs:111` at T10), `check_xnpv` (`tvm.rs:955`,
  `tvm.rs:1015` at T10) and the rate check of
  `ratios.debt_service` (`ratios/debt_service.rs:207`). T10 and T11 move them onto
  `rates::in_domain` and `rates::period_base`, so that `tvm::discount_factor` and
  `rates::discount_factor` keep no caller but the solver derivatives.
- **`rates::period_base`** asks the helper first. Outside the domain: `RateOutOfRange`
  (`FM-E003`), as today. Inside the domain with a base that rounds to 0 or below: a new
  internal condition, reported as `FM-E008` (R2). It is built with the existing builders of
  `error.rs` (`at`, `between`, `expected`, `fix`) on `FairmarkError::Overflow`, so no variant
  and no code are added; `rate_field` (`error.rs:539`) gains the case that names the field.
  Corrected by T9 (2026-12-16): `Overflow` holds a fixed `&'static str` and cannot quote the
  rate, as the message of the table below requires, nor be renamed by `rate_field`. T9 adds
  the variant `FairmarkError::RateBelowPrecision { field, rate, limit }`, with `limit` the base
  (R2) or the growth of a conversion (R4). It keeps the code `FM-E008` and the class of
  `Overflow` (an error of the computation): it adds only the location of an existing condition
  (AGENTS.md, Errors). No code is added.
- **Solver (R3).** `solve_rate` and `newton` receive the compounding of the rate being solved
  (annual for `tvm.irr`). The test `next <= -1` (`tvm.rs:523`) becomes
  `!rates::in_domain(next, compounding)`. Grid, tolerance, iteration cap and uniqueness rule are
  untouched.
- **Conversion at the precision limit (R4, decision D3).** In `rates::equivalent_rate`, a growth
  over one year that is 0 as a decimal is refused before the target rate is computed, for every
  target. Two causes give that one condition and one report: the growth rounds to 0 (a
  continuous rate of -66), or the exponential of a negative rate cannot be evaluated because
  its reciprocal leaves the range (-67 and below, -100 in AC5). Today the outcomes differ by
  target and by cause: at -66 annual returns the boundary rate -1, a periodic target fails in
  `checked_ln` with `FM-E008` without a pointer, and `loans.rs:286` to `291` turns the boundary
  rate into `FM-E012`; at -100 the exponential fails with `FM-E008`, without a pointer in
  `rates.convert`. After the change all are the same `FM-E008` at the pointer of the given
  rate. A growth of $10^{-28}$ or more as a decimal is converted (-65). The "not reached"
  branch of `loans.rs:286` stays as a defect guard.

Texts of the two reports (decision D3). `reason` is `range`; the wording is guidance, the
pointers and `expected` are contract.

| Condition | `pointer`, `pointers` | `message` | `expected` | `fix` |
| --- | --- | --- | --- | --- |
| R2: base not representable | the rate; with its compounding field when given (`/from`, `/compounding`) | `` `/rate` is {rate}: it is greater than -{m}, as {m} compounding periods a year require, but 1 + rate / {m} is smaller than a decimal can hold (28 decimal places) `` | `a rate whose base 1 + rate / {m} is at least 10^-28` | `raise the rate: its distance from -{m} is below the precision of a decimal` |
| R4: growth over one year is 0 as a decimal (rounded to 0, or too small for the exponential) | the given rate; with `/from` (`rates.convert`) or `/compounding` (loans) | `` `/rate` is {rate} with {from}: its growth over one year is smaller than a decimal can hold (28 decimal places), so the equivalent rate with {to} would reach the bound of its domain only through the finite precision `` | `a rate whose growth over one year is at least 10^-28` | `raise the rate: no equivalent rate with {to} can be represented for it` |

Current outcome of the AC5 inputs, measured by T1 on the baseline (commit `da74a63`, engine
built from unchanged code, 2026-12-13):

| Input | Outcome on `main` (measured by T1) | Outcome after |
| --- | --- | --- |
| `rates.convert`, continuous rate -100 to monthly | `FM-E008`, no pointer, `pointers` empty, "arithmetic overflow while computing exponential" | the R4 report: `FM-E008` at `/rate`, `reason` `range`, `pointers` `/rate`, `/from`, texts of D3 |
| `loans.instalment`, form (a), continuous rate -100, annual payments | `FM-E008` at `/rate`, `pointers` `/rate`, `/compounding`, "arithmetic overflow while computing exponential" | the R4 report at `/rate`, `pointers` `/rate`, `/compounding`, texts of D3 |
| `rates.convert`, continuous rate -65 to monthly | a value, no error: `rate` -11.944300933996646653291079083, `annual_growth_factor` 0.0000000000000000000000000001 | the same value: valid for R4 (growth $10^{-28}$ as a decimal) |
| `loans.instalment`, form (a), continuous rate -65, annual payments | `FM-E008`, no pointer, "arithmetic overflow while computing power" (the periodic rate is -0.9999999999999999999999999999, inside its domain) | not the R4 report and not `FM-E012`: the conversion is valid. What the instalment then returns is not fixed by the spec (see "Differences"); T13 records it |
| `rates.convert`, continuous rate -66 to monthly (added by T1) | `FM-E008`, no pointer, "arithmetic overflow while computing rate conversion" (`checked_ln` of a growth of 0) | the R4 report at `/rate`, `pointers` `/rate`, `/from` |
| `loans.instalment`, form (a), continuous rate -66, annual payments (added by T1) | `FM-E012`, no pointer, "periodic rate at or below -1 after a valid rate conversion" | the R4 report at `/rate`, `pointers` `/rate`, `/compounding`; never `FM-E012` |

The loan input of the measurement: principal 1000, 5 instalments, ordinary, `payment_frequency`
`annual`. Before the measurement this plan read from the code that a rate of -100 would fail in
`checked_exp` and that the `FM-E012` of the spec would be reached at about -65. The measurement
confirms the first part and corrects the second:

- At -100 `checked_exp` fails (`rates.rs:115` to `118`), so the `FM-E012` of the spec is not
  reached there, as read. For the loans the `FM-E008` already carries `/rate` and
  `/compounding`; for `rates.convert` it carries no pointer.
- At -65 the growth $e^{-65} \approx 6.0 \times 10^{-29}$ rounds to $10^{-28}$, not to 0:
  `rates.convert` returns a rate for every target (to annual:
  -0.9999999999999999999999999999), and the loans fail later, in a power. The condition of R4,
  "the growth over one year rounds to 0", does not hold at -65.
- The growth rounds to 0 while `checked_exp` succeeds at -66 only, among the integer rates:
  `rates.convert` to annual returns the boundary rate -1 with `annual_growth_factor` 0, to
  monthly it returns the `FM-E008` of `checked_ln`, and the loans return `FM-E012`. From -67
  down every case is the `FM-E008` of the exponential, as at -100.

Consequence, applied on 2026-12-13 after the measurement: R4 and AC5 of the spec were rewritten
so that one reading remains. The condition is the growth as a decimal: 0 is refused, whether it
was rounded to 0 (-66) or is too small for the exponential to be evaluated (-100); $10^{-28}$ or
more is valid (-65). The test input for the boundary error of decision D3 is -66. The `expected`
text of the report, "a rate whose growth over one year is at least 10^-28", now agrees with the
column "Outcome after". R4 holds for a periodic rate as well: a rate with $m$ periods a year
whose growth $(1 + r/m)^m$ is 0 as a decimal gets the same report (the test
`r4_rates_convert_refuses_a_periodic_rate_whose_growth_is_zero` stays). With the wide arithmetic
the growth is the correctly rounded value for a periodic rate and within one unit for a
continuous one, so "0 as a decimal" no longer depends on how a library evaluates $e^{r}$.

Decision D14 changes the row of `loans.instalment` at -65: after the change it is the report of
R19, `FM-E008` at `/rate` with the fix (section D), not an outcome left unstated.

### B. One present value function (R5 to R10)
New module `crates/fairmark-core/src/present_value.rs`, `pub(crate)`. It is the only place of
the core that turns an amount and a compounding factor into a present value.

```rust
/// The compounding factor of an amount: (1 + r)^t, Π (1 + r_i) (× (1 + r_k)^0.5 at mid period),
/// (1 + r/m)^(m t) or e^(r t). Held in the wide arithmetic of `wide.rs` (ADR 0019), never as a
/// rounded `Decimal`, so a factor beyond the decimal range can still be divided by.
pub(crate) struct CompoundingFactor { /* wide value, text of the factor for the explain */ }

impl CompoundingFactor {
    pub(crate) fn periodic(rate: Decimal, t: Decimal) -> Result<Self>;
    pub(crate) fn dated(rate: Decimal, compounding: Compounding, t: Decimal) -> Result<Self>;
    pub(crate) fn one() -> Self;                            // start of a curve
    pub(crate) fn then(&self, rate: Decimal) -> Result<Self>;       // one more period
    pub(crate) fn half_period(&self, rate: Decimal) -> Result<Self>; // mid period
}

pub(crate) struct PresentValue {
    pub value: Decimal,
    pub formula: String,        // the division performed, numbers substituted (R9)
    pub below_precision: bool,  // exact value below 10^-28, returned as 0 (R7)
}

pub(crate) fn present_value(amount: Decimal, factor: &CompoundingFactor) -> Result<PresentValue>;
pub(crate) fn discount_factor(factor: &CompoundingFactor) -> Result<PresentValue>; // amount 1
pub(crate) fn step(ex: &mut Explain, label: impl Into<String>, pv: &PresentValue);
```

As built by T8e (2026-12-15). The names above stand, with these differences:

- The numbers are in a private submodule, `present_value/arithmetic.rs`, which depends on
  `wide.rs` only: the tests and the cost guard compile it from its source. `present_value.rs`
  adds the errors, the text of a formula and the explain step.
- `dated` takes the periods a year (`None` for continuous) in the submodule; many times of
  one rate go through `Basis::new(rate, periods)` and `Basis::factor(time)`, which computes
  the logarithm of the base once for an evaluation.
- A factor holds what defines it (rates and numbers of periods) and its value at 256 bits
  with an error bound, not a wide exact value: the exact value is formed only when the bound
  cannot decide a rounding. The text of the factor is built when a step asks for it
  (`CompoundingFactor::description`), never for the sums of a solver.
- `present_value::value(amount, &factor)` returns the decimal alone, for a solver.
- `compounded(amount, &factor)` is the amount times the factor, for a future value.
- The annuity factor, `((1 + g) / (1 + r))^n` and the accumulation are
  `Annuity { rate, growth, periods, due }` with `factor()`, `ratio_power()` and
  `accumulation(payment)`: section C calls them `tvm::annuity_factor` and
  `tvm::accumulation`, which become their callers in T12.
- A value beyond the range is `FM-E008` naming what was computed; the report of R13 is
  `error::beyond_range`, which the methods of T12 and T13 raise with their pointers.

- `step` writes the explain step of R9 and, when `below_precision` is set, the step of R7. The
  wording of the R7 step is written once, there.
- The domain of the rate is checked by the constructors through `rates::in_domain` and
  `rates::period_base`; the errors are those of section A.

#### The wide arithmetic (ADR 0019 part 2, decisions D10 to D13)
New module `crates/fairmark-core/src/wide.rs`, `pub(crate)`: an unsigned integer of 64-bit limbs
with 128-bit intermediate products, no `unsafe`, no dependency. It holds the intermediate values
of the building blocks; every value that enters or leaves a building block is a `Decimal`.

```rust
pub(crate) struct Wide { /* limbs */ }   // T8a: add, checked_sub, mul, div_rem, cmp, shifts, pow, isqrt
pub(crate) struct Exact { /* sign, Wide numerator, Wide denominator */ }  // T8b: a rational
impl Exact {
    pub(crate) fn of(value: Decimal) -> Self;
    pub(crate) fn add(&self, o: &Self) -> Self;        // also sub, neg, compare
    pub(crate) fn mul(&self, o: &Self) -> Self;
    pub(crate) fn div(&self, o: &Self) -> Option<Self>;  // None for a divisor of zero
    pub(crate) fn powi(&self, n: u32) -> Self;
    pub(crate) fn sqrt(&self) -> Option<Root>;         // T8c: None below zero
    pub(crate) fn round(&self) -> Rounded;             // T8b: the one rounding, tie rule of D12
}
pub(crate) enum Rounded { Value(Decimal), BelowPrecision, BeyondRange }
pub(crate) struct Root { /* sign, Exact radicand */ } // T8c: mul(&Exact), recip(), round()
pub(crate) struct Series { /* sign, 256-bit mantissa, binary exponent */ }  // T8d
impl Series { /* of(&Exact), add, sub, mul, div, round() */ }
pub(crate) fn ln(x: &Exact) -> Option<Series>;         // T8d: None at zero and below
pub(crate) fn exp(x: &Series) -> Series;               // T8d
pub(crate) fn pow(base: &Exact, exponent: &Exact) -> Option<Series>;  // T8d: exp(e × ln b)
```

As built by T8a to T8d (2026-12-13). Three points differ from the first sketch of this plan:

- `Rounded` is an enumeration and not a value with two flags, so that a value beyond the
  range cannot be read by mistake; `Rounded::value()` gives 0 below the precision and nothing
  beyond the range.
- The operations that can fail return `Option`, not `Result`: the module depends on nothing
  else in the crate, so that `tests/wide.rs` compiles it from its source. The callers map
  `None` to the errors of section A and D.
- The series return a `Series`, a value at the fixed working width, and not a rounded
  decimal, so that an amount is divided by a factor of class 3 before the one rounding (rule
  7). `wide::arithmetic()` is the text of `meta.arithmetic`; `wide::ROUNDING_CONVENTION` and
  `wide::series_convention()` are the lines of `explain.conventions`.

The names are a proposal of this plan; the layout and the widths are engineering (ADR 0019 P6).
What is fixed:

| Class (ADR 0019 P1) | Operations | Guarantee | Task |
| --- | --- | --- | --- |
| 1. Rational | `1 + r/m`, the product of the period bases, an integer power, the division of an amount by a factor | the correctly rounded value: at most half a unit of the last representable digit | T8b |
| 2. Square root | the half period of mid-period timing, alone or with class 1 | the correctly rounded value | T8c |
| 3. Series | a fractional power as `exp(e × ln b)`, `exp`, `ln` | within one unit of the last representable digit, always; a fixed working width and a fixed number of terms | T8d |

- **One rounding, one tie rule (decision D12).** `Exact::round` is the only place a wide value
  becomes a `Decimal`. Its tie rule is the one the division of `Decimal` applies today, so a
  result that is exact today does not move. Read by T8b from the source of `rust_decimal`
  1.43.0, `src/ops/div.rs`: the rule is **half to even**. When no further digit fits, the
  quotient is rounded up if twice the remainder exceeds the divisor, or equals it while the
  quotient is odd (lines 398 to 408 for a divisor of 32 bits, 483 to 494 for 64 bits, 569 to
  590 for 96 bits); a quotient that overflows 96 bits by its last digit drops that digit by
  the same rule with a sticky remainder (`unscale_from_overflow`, line 684). The result keeps
  as many decimal places as fit 96 bits, 28 at most, which is what "the last representable
  digit" means. The rule is stated in the doc comment of `Exact::round` and as the convention
  `wide::ROUNDING_CONVENTION`, and tested on ties built by hand for the three sizes of
  divisor. On a seeded sample of 30,000 quotients the wide division and the division of
  `Decimal` return the same decimal in every case, the two flags included: the division of
  `Decimal` is correctly rounded on that sample, so no quotient of today moves.
- **Reported as the constitution asks.** The working width and the number of terms of class 3
  and the tie rule are reported in `meta.arithmetic` and, where a series is used, as one line
  of `explain.conventions`.
- **No duplicated arithmetic (decision D13).** `rates::pow` (`rates.rs:89`) stays the one entry
  for a power and calls `wide`; `powi`, `powd`, `exp`, `ln` and `sqrt` of `rust_decimal` are no
  longer called in any calculation path. A source test fails on such a call outside `wide.rs`.
- **Cost.** The exact integers of class 1 grow with the horizon. Engineering may add a
  fixed-width path with a proven error bound that falls back to the exact path whenever the
  bound does not decide the rounding; the guarantee is the same either way. The test
  `analysis_budget.rs` is the guard: a budget that cannot be met at 10,000 periods, the rate
  solver included, is one of the three conditions that reopen option (b) of ADR 0019 (P3), and
  is put to the maintainer with its measurement.

#### Rules of the shared function
They replace the eight rules of the version of this plan that preceded ADR 0019. Rules 1, 5, 6
and 7 of that version (a factor held in decimal parts, the order of division of the baseline for
reported factors, the library's series power, $e^{60}$ parts) and the stated limit of its rule 3
are withdrawn: T4 measured that they do not keep R6 and R8.

1. **The factor is exact.** A compounding factor of class 1 is held as an `Exact`, whatever its
   size; nothing is split in parts and no order of operations matters.
2. **One quantity, one value.** One rate for every period and a rate per period give the same
   factor for the same rates, because the product and the integer power are the same exact
   number. The same quantity has the same value in every method.
3. **Mid period.** The factor at the start of the period times the square root of the base of
   the period; the present value is the correctly rounded value of the amount divided by that
   product (class 2).
4. **Reported discount factors.** A discount factor that a method outputs or shows in the
   explain is `present_value::discount_factor(factor)`: the rounding of 1 divided by the exact
   factor, the correctly rounded value for classes 1 and 2 and within one unit for class 3. It
   is computed once and used in every place that shows it (R8, decision D7).
5. **Fractional times** (dated flows, exponent $m t$): the factor is $\exp(m t \ln(1 + r/m))$
   in the fixed working width of class 3; a whole exponent is class 1. The time $t$ of a dated
   flow is the exact ratio of its day count, never its rounded decimal (decision D23); the
   explain writes it as that ratio.
6. **Continuous compounding.** $\exp(r t)$ in the fixed working width; a value below the decimal
   precision is 0 with the R7 flag, a value beyond the range is the error of R13.
7. **One rounding.** A present value is rounded once, by `Exact::round` or from the series
   intermediate, never from a rounded factor.
8. **Text.** The function returns the value; its text is the canonical form of ADR 0019,
   applied where the result becomes JSON (issue #475). Nothing is padded.

The measurement of fractional times and continuous compounding (decision D8) is run again after
T10 and T11: it is the check of the guarantee of class 3, not the promise.

Call sites after the change:

| Method | Today | After |
| --- | --- | --- |
| `tvm.npv` | `cf × discount_factor` (`tvm.rs:122` to `124`) | `present_value(cf, periodic(r, i))` |
| `tvm.irr` | `npv_raw` (`tvm.rs:50`) | `npv_raw` sums the same present values in the same order as `npv`; both call one private helper, so `npv_at_irr` equals `npv` exactly (R10) |
| `tvm.present_value` | `cf × df` (`tvm.rs:708`) | curve built with `one`, `then`, `half_period`; the output `discount_factors` come from `present_value::discount_factor` on the same factor |
| `tvm.xnpv`, `tvm.xirr` | `amount × rates::discount_factor` (`tvm.rs:859`, `995`) | `present_value(amount, dated(r, c, t))`; `dated_npv` and `xnpv` share one helper (R10) |
| `dcf.fcff`, `dcf.fcfe` | division by `growth_factors`, fallback to multiplication (`dcf/engine.rs:2220` to `2320`); terminal value in `dcf/terminal.rs:1267` to `1327` | the curve of `CompoundingFactor`; the fallback branch and its convention text are removed, because the factor no longer leaves the range; `TerminalContext.g_n` carries the factor |
| `ratios.debt_service` | `flow × discount_factor` (`ratios/debt_service.rs:403`) | `present_value(flow, periodic(r, t))` |
| `loans.instalment`, `loans.amortisation_schedule` | `b × v_n` (`loans.rs:384` to `395`) | `present_value(b, periodic(i, n))` in `level_instalment` |
| `tv.limited_horizon` | `rv × inverse_pow` (`tv/limited_horizon.rs:157` to `164`) | `present_value(rv, periodic(r, n))`; the reported `discount_factor` from `present_value::discount_factor` |
| `loans.number_of_instalments` | `p / (1 + i)` (`loans.rs:677`) | `present_value(p, periodic(i, 1))`, same digits (T1) |

Removed or narrowed: `tvm::discount_factor` and `rates::inverse_pow` lose every caller that
multiplies an amount; they stay as public Rust functions. Corrected by T10 (2026-12-16): the
solvers take their slope from the present values (item 7 of "Numerical approach"), so
`npv_derivative` and `dated_npv_derivative` are removed and `rates::discount_factor_derivative`
has no caller in a method; the three validation checks that used them move to the domain helper
(section A). `tvm::period_discount_factors` stays public and becomes a thin wrapper over the
curve of `CompoundingFactor` and `present_value::discount_factor` (rule 4), so the reported
factors have one source. If decision D13 confirms `tvm.mirr`, its present values of negative
flows (`tvm.rs:1214` to `1215`) call the shared function as well.

As built by decision D24 (2026-12-16): the curve of `tvm.present_value` and of the DCF engine is
`present_value::Curve` (`tvm::period_curve` returns it). It holds the factor of each flow and of
the end of each period, and writes the explain as a chain: one step for each cumulative growth
`G_k = G_(k−1) × (1 + r_k)`, the discount factor and the present value divided by a `G`, with
one line of `explain.conventions` stating the recomputation of D24. The text of a factor
(`CompoundingFactor::description`) is no longer written for a curve of different rates; one
rate for every period keeps `(1 + r)^k`.

### C. Annuities and future values (R11, R12)
- **Integer power: one place, the wide arithmetic.** Every power goes through `rates::pow`
  (`rates.rs:89`), which calls `wide` (class 1 for a whole exponent, class 3 otherwise). The
  behaviour of `checked_powi` that T1 measured no longer carries the design, and an update of
  `rust_decimal` can no longer move a last digit of a power.
- **Annuity factor.** `tvm::annuity_factor` returns a struct instead of a tuple:
  `AnnuityFactor { factor, steps, ratio_power }`. `ratio_power` is $((1 + g)/(1 + r))^n$,
  the rounding of the exact quotient of the two powers (for growth 0 it is
  `present_value::discount_factor(periodic(r, n))`), never a rounded ratio raised to $n$.
  `tv.limited_horizon` shows that same number in "Discount factor from N + n to N" when the
  growth is 0 (R8; AC10: at rate 0.01 and 6,600 periods both show 0, the correctly rounded
  value).
- **The factor itself, and the direct sum: open question Q6.** Recommended, and written below
  as the design: the whole factor $[1 - ((1 + g)/(1 + r))^n] / (r - g)$ is a rational
  expression, so it is computed as an `Exact` and rounded once (class 1). The subtraction is
  then exact and nothing cancels, so the direct sum and its threshold (`NEAR_EQUAL`,
  `tvm.rs:1291`; the rule $n \lvert r - g \rvert < 10^{-6} (1 + r)$ of the earlier version of
  this plan) are removed, and with them the explain step "direct sum". R12 then holds with the
  half unit of class 1. The existing test
  `annuity_closed_form_applies_at_a_rate_gap_of_exactly_one_billionth`
  (`tests/mutants_tvm.rs`) is rewritten in T12 to assert that the closed form applies at every
  gap other than zero. The case $r = g$ keeps its own form, $n / (1 + r)$.
- **Accumulation.** One helper `tvm::accumulation(payment, r, g, n, timing)` returns the value
  at $n$ of the payments, $P \,[(1 + r)^n - (1 + g)^n] / (r - g)$ ($\times (1 + r)$ if due), as
  an `Exact` rounded once. `tvm.future_value` and the future value of `tvm.annuity` both call
  it; neither multiplies a present value by $(1 + r)^n$ any more. No intermediate can leave the
  range, which removes the false `FM-E008` of R11, and nothing cancels at negative rates (R12).
- **Exact cases stay exact.** `tvm.future_value` with a present value only is
  `pv × (1 + r)^n` rounded once, exact when it fits (`present-value-only`, tolerance 0).
- **As built by T12 (2026-12-16).** No `AnnuityFactor` struct and no `tvm::accumulation`:
  the one implementation is `present_value::Annuity`, whose `factor`, `ratio_power`,
  `present_value(payment)`, `accumulation(payment)` and `future_value(present_value,
  payment)` are each one rational expression rounded once. `tvm::annuity_factor` keeps its
  tuple `(factor, steps)` and calls `Annuity::factor`. Corrected by T13: `tv.limited_horizon`
  does not take `ratio_power`; its step "Discount factor from N + n to N" is `(1 + r)^−n` at
  every growth, `present_value::discount_factor`, and equals the power inside the factor at
  growth 0 because both round the same exact value. The future value of `tvm.future_value` is the whole
  expression `PV (1 + r)^n + A [(1 + r)^n − 1] / r` (× (1 + r) on the payment term if due),
  not the sum of two rounded terms.

### D. Results beyond the decimal range (R13, R14)
- **One builder.** `error::beyond_range(pointer, others)` builds the `FM-E008` of R13:
  `reason` `range`, `pointer` `/periods`, the other size inputs in `pointers`, `expected`
  `["a result of at most about 7.9 × 10^28 in absolute value"]`, and a fix that names the
  fields. Used by `tvm.annuity` (present value, factor), `tvm.future_value` and
  `tv.limited_horizon`. An input left to its default is not named (ADR 0014 G5). The condition
  is `Rounded::beyond_range` of the one rounding, so a result is refused for its own size and
  never for an intermediate.
- **Level instalment that cannot be held (R19, decision D14).** `loans::level_instalment`
  (`loans.rs:364`) raises the same builder when its annuity factor is beyond the range: `reason`
  `range`, `pointer` the rate field given (`/rate` in form (a), `/periodic_rate` in form (b)),
  `pointers` that field and `/number_of_instalments` (with `/compounding` and
  `/payment_frequency` in form (a), as the rule of the rate depends on them), `expected`
  `["a periodic rate whose annuity factor is at most about 7.9 × 10^28"]`, and a fix that names
  every field (AC21): as built by T13 (`error::instalment_beyond_range`), `raise the periodic
  rate (change ...), or reduce ...: at this rate the annuity factor of the instalments exceeds
  the decimal range`. The wording first written here ("each period multiplies the debt by less
  than a decimal can hold") named no field and is withdrawn. Measured before T13 (AC5 table,
  -65): `FM-E008` without a pointer, from a power. The instalment is never returned as 0.
- **`tvm.annuity` v3.** `AnnuityOutput.future_value` becomes `Option<Decimal>`, always present,
  `null` when the value exceeds the range while `present_value` and `factor` fit. The method
  then calls `Explain::not_computed` with one entry at `/value/future_value` and adds the
  convention line, as built by T12: `future value at t = n not computed: it exceeds the
  decimal range (about 7.9 × 10^28); fewer periods, a lower rate or a smaller payment bring it
  into the range` (`, a lower growth` after the rate when a growth is given).
- **Reason code.** `ReasonCode::OutOfRange` in `diagnostics.rs`, serialised `out_of_range`, with
  a doc comment stating its meaning.
- **Field of the entry (decision D6): `inputs_to_change_pointers`.** A list of JSON pointers,
  from the root of the input sent, of the inputs given whose change can bring the output into
  the range: `["/periods", "/rate", "/payment"]` for `tvm.annuity`. The name ends in
  `_pointers` because ADR 0014 G4 requires it of every field that holds pointers, and the test
  `is_pointer_name` enforces it (`registry.rs:2094` to `2106`); `inputs_to_change` alone would
  fail that test. On `NotComputed` (`diagnostics.rs:67`) it is declared
  `#[serde(default, skip_serializing_if = "Vec::is_empty")]`, as `Meta.evaluated_method_status`
  already is (`explain.rs:198`): the key is written only on an `out_of_range` entry. One
  constructor, `NotComputed::out_of_range(pointer, inputs)`, writes the reason with the limit;
  the three places that build an entry (`not_computed.rs:59`, `ratios/mod.rs:472` and `483`)
  and `NotComputed::nested` (`diagnostics.rs:361`, which puts the pointers under `/base_input`)
  carry the field.
- **Catalogue.** The entry of `FM-E008` in `codes.rs` (`codes.rs:284`) states the pointer and the
  conditions of R2, R4 and R13 in its meaning; the entries of `FM-E003` and `FM-E012` need no
  change of meaning. `schemas/codes/v1.json` holds the code lists only and does not change.

## Schema changes

### Methods
One bump per method, in the task that first changes its results. Inputs are identical; each
bump writes `schemas/<method>/v<N+1>.json` and `v<N+1>.output.json` with `uv run just generate`.

| Method | Bump | Task | Input | Output |
| --- | --- | --- | --- | --- |
| `rates.convert` | 2 to 3 | T9 | unchanged | breaking: `annual_growth_factor` nullable (decision D22, applied with T10); a boundary result becomes an error |
| `tvm.npv` | 3 to 4 | T10 | unchanged | unchanged |
| `tvm.present_value` | 2 to 3 | T10 | unchanged | unchanged |
| `tvm.xnpv` | 2 to 3 | T10 | unchanged | unchanged; the description of `year_fraction` states that the factor uses the exact ratio (decision D23) |
| `tvm.irr` | 4 to 5 | T10 | unchanged | unchanged |
| `tvm.xirr` | 3 to 4 | T10 | unchanged | unchanged |
| `dcf.fcff` | 4 to 5 | T11 | unchanged | unchanged |
| `dcf.fcfe` | 2 to 3 | T11 | unchanged | unchanged |
| `ratios.debt_service` | 4 to 5 | T11 | unchanged | unchanged |
| `tvm.annuity` | 2 to 3 | T12 | unchanged | breaking: `future_value` nullable (ADR 0014 G8) |
| `tvm.future_value` | 2 to 3 | T12 | unchanged | unchanged |
| `tv.limited_horizon` | 2 to 3 | T13 | unchanged | unchanged |
| `loans.instalment` | 2 to 3 | T13 | unchanged | unchanged |
| `loans.amortisation_schedule` | 2 to 3 | T13 | unchanged | unchanged |
| `tv.compare` | 3 to 4 (decision D5) | T13 | unchanged | unchanged |
| `tvm.mirr` | 2 to 3 (decisions D13 and D15) | T8g | unchanged | unchanged |
| `loans.number_of_instalments` | 2 to 3 (decisions D13 and D15) | T8g | unchanged | unchanged |
| `series.project` | 2 to 3 (decision D15; T8f moved 136 of its values) | T8g | unchanged | unchanged |
| `dates.year_fraction` | 1 to 2 (decision D31) | T20, finding B1 | unchanged | unchanged |
| `dates.schedule` | 1 to 2 (decision D31) | T20, finding B1 | unchanged | unchanged |

Fifteen methods, plus the three methods of decisions D13 and D15, plus the two methods of
decision D31 (the year fraction rounded once, 2026-12-17): twenty. Not bumped:
`tvm.perpetuity`, `rates.real_nominal`, `analysis.*` (decision D4). No method and no envelope
version moves for the canonical text (ADR 0019 C7).
Note (2026-12-16): this paragraph read "seventeen, or eighteen with `series.project`" until
T8f moved digits of `series.project` and T8g bumped it; the spec's version table now holds the
three rows of decision D15.
Earlier snapshots are never edited. Golden files hold no method version, so a bump alone edits
no golden file.

### Envelope (decision D2): no new envelope version
`out_of_range` is added to envelope version 2. `ENVELOPE_VERSION` stays 2 (`explain.rs:183`),
`schemas/envelope/v2.json` is regenerated in place with a fifth value in `$defs.ReasonCode`,
and `schemas/envelope/v1.json` is untouched. Evidence:

- `scripts/schema_snapshots.py:53` to `55`: a value added to an output enumeration is additive
  (maintainer decision of 2026-11-09, ADR 0014 G8: clients accept enumeration values they do not
  know).
- `scripts/schema_snapshots.py:198` to `214`: the envelope is registered with
  `frozen_when_released=False`, "the current version may change additively (the envelope, G8)".
- `scripts/schema_snapshots.py:346` to `357`: for a `oneOf` of `const` members, which is how
  `ReasonCode` is published (`schemas/envelope/v2.json:512` to `536`), only a removed value or a
  changed type is breaking.
- `schemas/index.json:12` to `25`: version 2 is the current envelope version and is
  `unreleased`.
- `crates/fairmark-core/src/diagnostics.rs:38`: "Values may be added, never renamed (ADR 0014
  G8)".

What this implies for the methods: none. No method is bumped because of the reason code; the
result schema of every method lists the new value because it is generated from the same type;
only `tvm.annuity` v3 writes it. An analysis that evaluates `tvm.annuity` passes the entry
through `NotComputed::nested`.

### Envelope (decision D6): the field can be absent on other entries
The key `inputs_to_change_pointers` is present only when it applies. Nothing in the code or in
the envelope rules requires it on every entry, and no existing golden file changes, in shape or
in value. Evidence:

- **Schema.** With `skip_serializing_if` and `default` the property is not in `required`. A new
  output field is additive (ADR 0014 G8; `scripts/schema_snapshots.py:53`), and `classify` for
  an output reports only a field removed, a field no longer required and a changed constraint
  (`scripts/schema_snapshots.py:327` to `343`). `schemas/envelope/v2.json` gains one property
  in `$defs.NotComputed`; its `required` list (`schemas/envelope/v2.json:473` to `479`) is
  unchanged.
- **Rule "always present".** Decision 1 of SPEC-0012 (`specs/0012-envelope-diagnostics/spec.md:57`
  to `58`) and the doc comment of `Diagnostics` (`diagnostics.rs:22` to `23`) require the lists
  `not_computed`, `warnings`, `checks` and `meta.defaults_applied` to be always present. They
  say nothing of the fields of an entry.
- **Reading.** `NotComputed` has `deny_unknown_fields` and is read back by the analyses
  (`analysis/mod.rs:212`); `default` lets an entry without the key be read.
- **Golden cases.** The runners assert an entry by its `pointer` and by the sub-pointers the
  file names, not by its whole shape (`crates/fairmark-core/tests/golden.rs:51` to `79`,
  `python/tests/test_golden.py:41` to `47`). The 25 golden files that assert `missing_any_of`
  pass unchanged. Count of existing golden files that change: 0. This would also hold if the
  key were on every entry.
- **One unit test** pins the exact keys of a `missing_input` entry
  (`crates/fairmark-core/tests/diagnostics.rs:63` to `72`). It passes unchanged because the key
  is absent there, and it proves the rule of R14 for the other reason codes.

One point of form, stated and not hidden: the sibling fields `missing_any_of` and `permitted`
are written on every entry, empty when they do not apply (`diagnostics.rs:74` to `78`). The new
field follows the other pattern, as decision D6 asks. Documentation of the entry
(`docs/en/concepts/audit-trail.md`, `python/fairmark/_core.py:406` to `410`) says that the key
appears only with `out_of_range`.

## Numerical approach
In implementation order.

1. **Wide integer** (T8a): limbs, exact add, subtract, multiply, divide with remainder,
   compare. Integer operations only, of explicit widths: bit-for-bit equal on every platform.
2. **Rational operations and the one rounding** (T8b): `Exact`, the integer power by squaring
   on exact integers, and `round`, which decides the last digit on the exact remainder with the
   tie rule of decision D12.
3. **Square root** (T8c): a candidate decimal is compared with the exact value by squaring, a
   comparison of integers, so the returned value is the correctly rounded one.
4. **Series** (T8d): `ln` and `exp` at a fixed working width with a fixed number of terms and
   a proven error bound far below one unit of the last digit; a fractional power is
   `exp(e × ln b)`. No loop widens the precision until it decides: constitution I asks for a
   fixed cap.
5. **Present value** (T8e): the amount as an `Exact` divided by the factor, rounded once. A
   value below $10^{-28}$ is 0 with the R7 flag.
6. **Annuity factor and accumulation** as in section C.
7. **Solver.** Unchanged algorithm; its function is the sum of item 5. Corrected by T10
   (2026-12-16): the slope is taken from the same present values, `−Σ t · PV_t / (1 + r/m)`
   (`−Σ t · PV_t` with continuous compounding), and Newton's method receives the value and the
   slope from one evaluation. The discount factor form of the earlier text would compute a
   second factor through `rates::pow` on the exact path, minutes at 10,000 periods (T8e).

What is guaranteed, and how it is proved:

- Class 1 and class 2: the relative error of a single value is at most half a unit of its last
  representable digit at any horizon and any rate. For a value that holds 28 or more
  significant digits that is at most $5 \times 10^{-28}$ of the value. R6
  ($\max(10^{-24} \lvert PV \rvert, 10^{-28})$) and R12 ($\max(10^{-22} \lvert v \rvert,
  10^{-28})$) are kept as written (decision D10) and are met with a wide margin.
- Class 3: within one unit of the last representable digit, R8 as decision D7 reads it. The
  error bound of each series is proved in the doc comment of its function and tested.
- Proof by test: the property tests of T8a to T8d against the integer arithmetic of the
  50-digit reference scripts, then the tests of T4 and T5 on the methods. The measurements of
  T4 and T5 before the change (`golden-impact.md`) are the baseline: about 3% of reported
  factors more than one unit away, a signed drift of $-3.4 \times 10^{-29}$ a period at -2%,
  $9.4 \times 10^{-26}$ from the library's series, 495 of 1,080 outputs of `tv.limited_horizon`
  outside R12 near $r = g$.

## Test strategy
Tests are written by the `test-engineer` before the `core-engineer` implements. Each test task
is committed failing against the engine of the T1 baseline, or shown to fail on a mutation when
the property already holds.

### T1: existing golden cases
`scripts/golden_impact.py` (read-only; it imports `collect_values` from
`scripts/contract_window.py`, no second copy) with `baseline` and `compare`. Outputs in this
folder: `values-before.json`, `golden-impact.md`. T1 then applies the arithmetic of sections B
and C to the call sites as a spike (no explain text, no version, no error report), runs the
golden runners of Rust and Python and `compare`, and reverts the spike commit so that the tests
of T2 to T7 are written against unchanged code. `tv.limited_horizon/horizon-600-near-perpetuity`
is run first. Files run: every golden case of the methods of the version table, of `tv.compare`,
`series.project`, `loans.number_of_instalments` and `analysis.*` (decision D4). A value outside
its tolerance, or a changed error, stops the work: the report to the orchestrator names the
file, the old value and the new value. A subagent never edits an existing golden file.
`golden-impact.md` also lists the digits that moved inside the tolerance, for the auditor.

Done on 2026-12-13: 316 golden files in scope, 0 outside tolerance, no error or diagnostic
changed, `horizon-600-near-perpetuity` identical digit for digit, 368 files of the other methods
identical. The script has its own test, `python/tests/scripts/test_golden_impact.py`.

**T1 is repeated (T8f).** The first spike ran the first design. With the wide arithmetic more
last digits move than it measured, possibly in the methods of D13. When the building blocks of
T8a to T8e exist, T8f applies them to the call sites as a spike, the callers of D13 included,
runs both golden runners and `golden_impact.py compare --write`, and reverts the spike. Same
gate G1: any existing golden value outside its tolerance stops the work and goes to the
maintainer by file name, with the old and the new value. Every task from T8g to T13 also ends
with `compare`.

### New golden cases
Each file states its independent source: the 50-digit reference script and the closed form.

| AC | File | Source |
| --- | --- | --- |
| AC4 | `tvm.xirr/monthly-rate-below-minus-one.yaml` | closed form $12 (0.31^{1/12} - 1)$; `scripts/reference_time.py` |
| AC7 | `tvm.npv/rounded-once-15-percent.yaml`, `tvm.npv/negative-rate-five-periods.yaml`, `tvm.present_value/long-horizon-300-periods.yaml` | `scripts/reference_npv_irr.py` |
| AC7 | `dcf.fcff/flows-only-rounded-once-15-percent.yaml` | `scripts/reference_dcf.py`; same value as the `tvm.npv` case |
| AC9 | `tvm.xnpv/continuous-rate-10-from-1900-to-2199.yaml` | `scripts/reference_time.py` |
| AC10 | `tv.limited_horizon/horizon-6600-discount-factor.yaml` | `scripts/reference_tv.py` |
| AC13 | `tvm.future_value/small-payment-6600-periods.yaml`, `tvm.future_value/power-near-the-range.yaml` and `tvm.annuity/future-value-near-the-range.yaml` (both with rate 0.93 and 100 periods: $1.93^{100}$, about $3.60 \times 10^{28}$) | `scripts/reference_loans.py` (future value, SPEC-0009), `scripts/reference_npv_irr.py` |
| AC15 | `tvm.future_value/error-result-beyond-the-range.yaml` (present value 1, rate 0.9458, 100 periods: $1.9458^{100}$, about $8.12 \times 10^{28}$, `FM-E008` of R13) | the power at 50 digits, compared with $2^{96} - 1$ in the file |
| AC14 | `tvm.future_value/negative-rate-53-periods.yaml`, `tvm.annuity/due-negative-rate-20-periods.yaml`, `tv.limited_horizon/rate-close-to-growth.yaml` | `scripts/reference_loans.py`, `scripts/reference_npv_irr.py`, `scripts/reference_tv.py` |
| AC16 | `tvm.annuity/long-horizon-future-value-not-computed.yaml` | closed form $100 (1 - 1.05^{-1300}) / 0.05$ at 50 digits |
| AC16 | `tvm.annuity/future-value-beyond-the-range.yaml` (payment 1, rate 0.9458, 100 periods, ordinary: present value and factor returned, future value about $8.59 \times 10^{28}$ not computed) | closed form $(1 - 1.9458^{-100}) / 0.9458$ at 50 digits; the future value at 50 digits, compared with $2^{96} - 1$ in the file |

Where a reference script does not yet compute a quantity (the annuity and the future value at
50 digits), the `test-engineer` extends that script. The spec fixes every file name above except
`dcf.fcff/flows-only-rounded-once-15-percent`, `tv.limited_horizon/horizon-6600-discount-factor`
and `tvm.future_value/error-result-beyond-the-range`, which this plan names. The cases of
$1.93^{100}$ are returned by the code before the change as well: they guard R11 against a
regression and are shown to fail on a mutation of the power, not on the baseline.

### Unit, property and error tests
| AC | Test | Where |
| --- | --- | --- |
| AC1 | the domain rule on decimals built from parts, every compounding with $m > 1$, against the exact comparison; asserted through `rates::growth_factor` until T9 writes `rates::in_domain`, then on the helper | `rates.rs` tests |
| AC2, AC5 | `FM-E008` at `/rate` with `pointers`, `expected` and the texts of section A; never `FM-E003` or `FM-E012`; continuous rates -66 and -100 refused with the R4 report in `rates.convert` and `loans.instalment`; -65 accepted by `rates.convert` with the value of the AC5 table, and in `loans.instalment` neither the R4 report nor `FM-E012` | `crates/fairmark-core/tests/rate_errors.rs` |
| AC3 | iterates accepted and rejected by compounding; asserted through `tvm.xirr` and `tvm.irr` until T9 gives the solver its domain, then on `newton` | `tvm.rs` tests |
| AC7 | the cases of #175 are correctly rounded: at most half a unit of the 26th decimal place for these values, which hold three integer digits | the golden files of AC7 and `test_ac7_present_values_at_10_percent_meet_r6_at_every_period` |
| AC6 | per method of R5, the explain names the division of the shared function; a source test fails when a file other than `present_value.rs` and the listed exceptions (`tvm.mirr`, the solver derivatives) calls `tvm::discount_factor`, `rates::discount_factor` or `rates::inverse_pow` | `crates/fairmark-core/tests/present_value_single_source.rs` |
| AC8 | seeded property against the 50-digit reference: every present value at whole periods is within half a unit of its last representable digit, at every horizon from 1 to 10,000; as a consequence the trend check stays, with its limit confirmed (below); fractional times, mid-period timing and continuous compounding are measured again after T10 and T11 against the guarantee of their class, with `D8_CEILING` at one unit of the last digit (half a unit for mid period), and the values found are recorded in `golden-impact.md` (decision D8) | `python/tests/test_reference_present_value.py` with `scripts/reference_npv_irr.py` and `scripts/reference_time.py` |
| R8 | every reported discount factor of whole periods and of mid-period timing equals the 50-digit value rounded at its last digit (the correctly rounded square root included); the three factors of `dcf.fcff` named in `golden-impact.md` are among them; factors of fractional times and continuous compounding are within one unit (decision D7) | `python/tests/test_reference_present_value.py` |
| AC21 | `loans.instalment` and `loans.amortisation_schedule`, form (a), continuous rate -65: the report of R19 | `crates/fairmark-core/tests/rate_errors.rs` |
| wide arithmetic | differential tests of T8a to T8d against the integer arithmetic of the reference scripts; ties of the one rounding built by hand; the error bound of each series; equal results on the platforms of CI | `crates/fairmark-core/tests/wide.rs`, `python/tests/test_reference_wide.py` |
| AC18 to AC20 | the tests of the text rule itself are written and passed in the pull request of #475 (decision D9); once #475 is on `main` and merged into the branch, the tests of this spec may assert the canonical text of a decimal | the tests of #475; the tests above |
| AC11 | explain steps of `tvm.npv`, `tvm.present_value`, `tvm.xnpv` show the division | `crates/fairmark-core/tests/properties.rs` |
| AC12 | over the golden inputs of `tvm.irr` and `tvm.xirr`, exact equality with `tvm.npv` and `tvm.xnpv` at the returned rate | `crates/fairmark-core/tests/properties.rs` |
| AC13, AC14 | seeded property for R12 over negative rates and $\lvert r - g \rvert$ around the direct-sum rule | `python/tests/test_reference_present_value.py` |
| AC15 | `FM-E008` report of R13 for `tvm.annuity` (present value beyond the range), `tvm.future_value`, `tv.limited_horizon` | `crates/fairmark-core/tests/error_reports.rs` |
| AC16 | the `not_computed` entry with `inputs_to_change_pointers`, the convention line, `null`, no error; the entry nested by an analysis, its pointers under `/base_input`; an entry of another reason code has no such key | `crates/fairmark-core/tests/diagnostics.rs` |
| AC17 | `schemas/index.json`: one new version for each of the twenty methods of the version table (the three of decision D15 and the two of decision D31 included), none for the others; envelope still 2 with five reason codes and the new property outside `required` | `scripts/schema_snapshots.py --check` and `--diff-against`, plus a test in `registry.rs` |

**The trend limit of AC8, confirmed.** The test
`test_ac8_signed_errors_at_a_negative_rate_do_not_grow_with_t` compares the mean signed
relative error of the horizons 1,101 to 1,200 with that of 1 to 100 and allows a difference of
$10^{-27}$ (`TREND_LIMIT`). With class 1 each value of that test, $100 / 0.98^t$, is at least
100 and holds 28 or more significant digits, so each signed relative error lies within
$\pm 5 \times 10^{-28}$; each mean lies in the same interval, and two means differ by at most
$10^{-27}$. The limit of the test is therefore exactly what the class table implies, in the
worst case, and it is kept. It is a consequence and not the criterion: the criterion of AC8 is
the half unit on every value, which is stricter (the baseline fails the trend check with
$4.0 \times 10^{-26}$ and would fail the half unit from a few periods on).

Existing tests that must be updated with the code, not before:

- `ratios::debt_service::tests::present_value_steps_show_the_numbers`: the explain text reads
  `96` (T11; the canonical text, decision D9).
- `annuity_closed_form_applies_at_a_rate_gap_of_exactly_one_billionth` in
  `tests/mutants_tvm.rs`: it pins the direct-sum rule that section C removes (T12, after Q6).
- Unit tests that compute an expected value with `powi` of `rust_decimal` (`tvm.rs:2150`,
  `2195`, `2218`, `loans.rs:1687`, `series.rs:924`): they stay as independent checks where the
  power is exact, and are given a tolerance of half a unit where it is not.
- The pinned versions of `tv/compare.rs:602` to `613` (T13, decision D5).
- `registry.rs` tests that read `envelope/v2.json`, `codes_coverage.rs` for the cases of
  `FM-E008` now observed, and the mutation test files `mutants_tvm.rs` and `mutants_loans.rs`
  where they name `discount_factor`.

## Documentation
- Methodology pages in `docs/en/methods/`: `tvm-npv.md`, `tvm-present-value.md`, `tvm-xnpv.md`
  (accuracy, explain example, continuous underflow), `tvm-irr.md`, `tvm-xirr.md` (solver
  domain), `tvm-annuity.md` (the section "Long horizons" rewritten for decision D1, the
  `FM-E008` row at line 101), `tvm-future-value.md`, `tv-limited-horizon.md` (the bound
  measured, line 92; the direct-sum rule), `dcf-fcff.md` and `dcf-fcfe.md` ("Accuracy"),
  `ratios-debt-service.md`, `loans-instalment.md`, `loans-amortisation-schedule.md`,
  `loans-number-of-instalments.md` (the `FM-E008` of R2 and R4 only), `rates-convert.md`. A
  version line and a migration note for each bumped method. Each page states the guarantee of
  its class (ADR 0019 P1; decision D11): the correctly rounded value for whole periods and mid
  period, within one unit of the last digit for fractional times and continuous compounding,
  with the working width and the number of terms. Beside the guarantee, the value measured
  after the change by T4 and T5 (decision D8). The pages of the methods of D13 once listed.
- `docs/en/reference/errors.md`: the generated rows follow `codes.rs` (`uv run just generate`);
  prose for the conditions of `FM-E008`. `i18n/codes.it.yaml` for the Italian meaning.
- `docs/en/reference/migration.md`: `tvm.annuity` v3 (`future_value` may be `null`),
  `rates.convert` v3.
- `docs/en/concepts/audit-trail.md` (the list of reason codes, line 36) and the docstring of
  `python/fairmark/_core.py:408`: `out_of_range` added, and `inputs_to_change_pointers` with the
  sentence that the key appears only with that reason code.
- `loans-instalment.md` and `loans-amortisation-schedule.md`: the report of R19.
- `tvm-annuity.md`, `tv-limited-horizon.md`, the loans pages: the direct sum is removed from the
  conventions if Q6 is answered as recommended.
- Not in this pull request: the sentence of ADR 0014 G7 on the canonical text, the audit trail
  page and the regenerated examples for the text belong to #475; the wording of constitution I,
  ADR 0002 and AGENTS.md arrives by a merge of `main`. The examples of the pages of this spec
  are regenerated after that merge.
- `docs/en/reference/methods.md` and `schemas/`: generated.
- Release notes: `changes/217.numerical.md` with the text of the spec, and
  `changes/189.breaking.md` for the nullable `future_value`; translations with the same names in
  `changes/it/`.
- Italian edition of every page above through the `translator` (`/translate`).

## Risks and alternatives
- **An existing golden case moves.** The spec predicts none; `horizon-600-near-perpetuity` is
  the tight one. T1 finds it before anything else is written. The answer is never an edit by a
  subagent: the orchestrator asks the maintainer for the named files.
- **More last digits move than T1 measured.** Every value becomes the correctly rounded one, in
  the eighteen methods of the version table. T8f repeats T1 on the building blocks before any
  method is changed; gate G1 applies.
- **Cost at long horizons.** The exact integers of class 1 grow with the horizon, and the
  solver evaluates the sum on 77 grid points and up to 200 iterations. The check is
  `analysis_budget.rs`, extended in T8e with a case at 10,000 periods through the solver. If the
  budget cannot be met, also with a fixed-width path that falls back to the exact one, the
  finding goes to the maintainer with its measurement: it is a condition that reopens option
  (b) of ADR 0019. No bound is weakened silently.
- **The error bound of a series is wrong.** A bound proved on paper and not met in code would
  break R8 without a failing golden case. T8d tests each bound against the 50-digit reference
  on seeded samples and at the edges of the argument reduction; the audit of T20 repeats it.
- **More code under mutation testing and audit.** The core owns a wide integer type with its
  own `exp` and `ln` (ADR 0019, consequences).
- **Chosen: a wider intermediate type inside the core** (ADR 0019 P2, decision D11). The
  earlier version of this plan rejected it because "stepwise division reaches the bound with
  `Decimal`"; T4 measured that it does not.
- **Alternative rejected: keep 96-bit arithmetic and restate R6 and R8 as measured bounds**
  (ADR 0019 P3). It withdraws decision D7 and states an observation where a guarantee was
  promised. Reopened only on a demonstrated risk: the budget of `analysis_budget.rs` cannot be
  met, the arithmetic needs a dependency the policy refuses, or bit-for-bit equality across the
  platforms of CI cannot be shown.
- **Alternative rejected: wide arithmetic for classes 1 and 2, the library's series for class 3**
  (ADR 0019 P4). Two implementations of a power, and R8 restated for dated flows. Reopened
  under the same conditions, for class 3 alone.
- **Alternative rejected: one pull request per issue.** Two bumps for seven methods, against R15.
- **Alternative rejected: the shared function in `tvm.rs` or `rates.rs`.** `tvm.rs` holds the
  methods and `rates.rs` the conventions; the function is used by five modules and needs both,
  so it has its own module and the search of AC6 has one file to exempt.
- **Alternative rejected: a new envelope version for `out_of_range`.** The snapshot rules class
  the change as additive; a version 3 would be the first envelope bump that breaks nothing.

## Decisions of 2026-12-13
The maintainer's answers to the questions of the earlier versions of this plan and to ADR 0019;
they are decisions D5 to D14 of the spec.

| Question | Decision | Where it is applied |
| --- | --- | --- |
| Q1, `tv.compare` missing from the version table | D5: `tv.compare` moves from 3 to 4; fifteen methods (eighteen with decision D15, note of 2026-12-16) | spec R15 and version table; "Schema changes"; T13 |
| Q2, where an `out_of_range` entry names the inputs to change | D6: a new dedicated field, not `missing_any_of`, not the text alone. This plan had recommended `missing_any_of`; that recommendation is withdrawn, and its remark that a new field would touch 25 golden files was wrong: the runners assert named sub-pointers only | spec R14, AC16; section D; "Envelope (decision D6)"; T7, T12 |
| Q3, R8 and the 28th decimal place | D7: one unit of the last representable digit of the value | spec R8, AC10; rule 4 of section B; T4, T7b, T14 |
| Q4, R6 for fractional times and continuous compounding | D8: measured in T4, stated on the methodology pages; amended with ADR 0019: the measurement checks the guarantee of class 3, it does not define the promise, and it is run again after the wide arithmetic | spec R6, AC8; T7b, T14 |
| Q5, the text of a decimal output | D9: one canonical text for every decimal of a result, for all methods, with no exception for amounts rounded to the cent; delivered by issue #475 in its own pull request before T8. This plan had recommended a statement that the scale carries no meaning; the maintainer chose the canonical text | spec section F; rule 8 of section B; gate G2 |
| ADR 0019, the precision promises | D10: R6 and R8 are kept as written; a departure only when keeping them would undermine the stability or the scalability of the project; an undecided choice takes the solution that lets the analyst and the agent correct themselves | "Numerical approach"; "Risks and alternatives" |
| ADR 0019 part 2 | D11: option (a), one wide exact integer arithmetic inside the core, rounded once to a `Decimal`; guarantees by class | section B; T8a to T8e |
| ADR 0019 P6, the tie rule | D12: the rule the division of `Decimal` applies today; T8b verifies it from the source of `rust_decimal` 1.43.0 and states it as a convention | section B; T8b |
| ADR 0019 P6, the other callers | D13: one implementation; every caller of `ln`, `exp` and a fractional power moves, each a numerical change with its own bump; the list is shown to the maintainer first | call graph; "Schema changes"; T7c, T8g |
| The known gap of `loans.instalment` at -65 | D14: fixed in this pull request; the report names the field and the fix | spec R19, AC21; section D; T7b, T13 |

## Decisions of 2026-12-16
Taken by the orchestrator under the maintainer's rule (keep the precision promises of the value
proposition; depart only if stability or scalability is at risk; when undecided, the solution
that lets the analyst and the agent correct themselves); they are decisions D22 and D23 of the
spec.

| Question | Decision | Where it is applied |
| --- | --- | --- |
| Q7 of the spec, `annual_growth_factor` with the same compounding | D22: the rate is returned as given; the growth is computed as before; beyond the range it is `null` with an `out_of_range` entry that names the rate, the limit and `["/rate", "/from"]`; another compounding stays `FM-E008` (D19) | `rates.rs` (`convert`); the diagnostics part of section D (reason code, field, constructor), done with D22 because `rates.convert` is its first user; T10 |
| Q8 of the spec, the year fraction of a dated flow | D23: option (b), the factor takes the exact ratio of the day count; `explain` writes that ratio in every factor; the output `year_fraction` stays rounded | rule 5 of section B; `dates.rs` (the exact ratio), `present_value/arithmetic.rs` (`Basis::factor_at`), `tvm.rs` (`xnpv`, `xirr`); T10 |

## Open questions
Q6 was answered by the maintainer on 2026-12-13: option (a), the whole factor is exact (decision
D16). The methods of D13 were approved the same day (decision D15). The question is kept below
as the record of the options. Q7 and Q8, which the spec asked on 2026-12-16 and this plan did
not list, were closed the same day by decisions D22 and D23 (section above): the spec keeps
their record.

- **Q6. Does the wide arithmetic compute the whole annuity factor and the accumulation, which
  removes the direct sum?** ADR 0019 names as class 1 "the product of the period bases, an
  integer power, the division of an amount by a factor". The annuity factor
  $[1 - ((1 + g)/(1 + r))^n] / (r - g)$ and the accumulation are rational expressions of the
  same kind, shared by `tvm.annuity`, `tvm.future_value`, the loans and `tv.limited_horizon`,
  but the ADR does not list them.
  (a) Compute them as an `Exact`, rounded once. The values are correctly rounded for every
  rate and growth. The direct sum, its threshold and its explain step disappear, because
  nothing cancels in exact arithmetic; a documented convention of four methodology pages is
  removed.
  (b) Compute only the power in the wide arithmetic and keep the subtraction and the division
  on `Decimal`. The cancellation near $r = g$ remains, so the direct sum stays with the
  threshold $n \lvert r - g \rvert < 10^{-6} (1 + r)$, which T5 has not yet confirmed: before
  the change 495 of 1,080 outputs of `tv.limited_horizon` near $r = g$ are outside R12.
  Recommendation: (a). It is decision D11 applied to a building block ("rounded once to a
  `Decimal`"), it leaves one rule instead of two forms and a constant, and it gives the analyst
  the same guarantee for an instalment as for a present value. Functional impact: with (a) the
  explain of an annuity, an instalment or a limited-horizon value never shows "direct sum", and
  a value near $r = g$ can be checked with any exact tool to its last digit; with (b) the
  accuracy near $r = g$ stays a measured bound of about $10^{-22}$ and depends on a constant.
  Section C is written for (a). Blocks T12 and the annuity part of T8e and T8f; nothing else.

## Differences between the spec and the code
Found while reading and by the measurement of T1. Those of T1 were corrected in the spec on
2026-12-13, each marked "corrected after T1".

- **Corrected: $1.9458^{100}$.** It is about $8.12 \times 10^{28}$, beyond the range. AC13 now
  uses $1.93^{100}$; the two earlier inputs are cases of R13 (AC15) and R14 (AC16).
- **Corrected: #302 item 4.** $1.01^{-6600}$ rounds to 0; the $10^{-28}$ of the annuity factor
  was the wrong one (AC10).
- **Corrected: AC5.** -66 is the input of the boundary error; -65 is valid; -100 gets the same
  report as -66 (R4 rewritten).
- **Closed by decision D14.** `loans.instalment` in form (a) with a continuous rate of -65 has
  a valid conversion and a periodic rate of -0.9999999999999999999999999999; today the
  instalment then fails with `FM-E008` without a pointer, in a power. R19 gives that report its
  field and its fix (section D).
- **Closed by decision D19 (2026-12-16).** A rate whose growth over one year exceeds the
  decimal range in `rates.convert` (a large positive continuous rate) was `FM-E008` without a
  pointer, then, after T9, at the rate without a limit or a fix. It now gets the report of the
  lower bound: `expected` the largest rate whose growth is representable, computed by the
  engine, and a fix that names the condition.
- **Corrected by ADR 0019.** The earlier version of this plan stated that stepwise division on
  `Decimal` reaches the bounds of R6 and R8, and that the order of division of the baseline
  keeps reported factors within one unit. T4 measured both false (`golden-impact.md`, "Bounds
  measured by T4"); the rules were withdrawn, not adjusted.
- The spec describes the `FM-E012` of the loans as the conversion "not reached"; in the code it
  is the guard of `loans.rs:286` to `291`, reached when `rates.convert` returns exactly -1.
- R5 says that no method computes its own division; `tvm.mirr` does and was out of scope by the
  spec's own "Out of scope". Decision D13 names it as a candidate: if T7c and the maintainer
  confirm it, it is no longer an exception of AC6.
- The catalogue entry of `FM-E008` reads "Arithmetic overflow" with pointer `null`
  (`docs/en/reference/errors.md:264`); R2 and R4 put conditions of precision under it and R13
  gives it a pointer. The spec decides this (no new code); the meaning text is extended in T9.
