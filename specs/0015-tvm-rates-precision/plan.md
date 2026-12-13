# SPEC-0015 — Plan

Status: active (SPEC-0015 approved by the maintainer on 2026-12-13, decisions D1 to D4). Issues
#217, #175, #302 and #189. The spec is the source of truth; this plan says how, in which order
and in which pull request. Line numbers refer to the code of the branch on 2026-12-13. The four
open questions of the first version of this plan were answered by the maintainer on 2026-12-13
(decisions D5 to D8 of the spec, section "Decisions of 2026-12-13" below). Task T1 has run: its
record is `golden-impact.md`, and the design below follows what it measured. One question
remains open, Q5, on the text of a decimal output.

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

Order of work on the branch, five steps:

1. **Golden impact (T1).** Baseline of every existing golden case, then the new arithmetic run on
   them. Any difference stops the work.
2. **Tests (T2 to T7).** Written by the `test-engineer`, committed failing.
3. **Core (T8 to T13).** Building blocks first, then the methods, one bump per method.
4. **Documentation (T14 to T17).** Methodology pages, references, release notes, Italian edition.
5. **Verification (T18 to T20).** Gate, review, audit.

The squash commit of the merge carries one trailer `Numerical-change: <method> v<N> -> v<N+1>`
per bumped method, copied from the commits of T9 to T13.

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

`tvm.mirr` divides by an exact integer power itself (`tvm.rs:1214`) and stays as it is, as the
spec's scope states. `loans.number_of_instalments` divides the principal by `1 + i` once
(`loans.rs:677`): it is routed through the shared function, which performs the same single
division. T1 measured it: no digit changes in its 15 golden files.

### A. Rate domains (R1 to R4)
- **One domain helper.** `rates::in_domain(rate, compounding) -> bool`: `rate > -m` compared on
  the decimal as read, always true for continuous compounding. `tvm::check_guess`
  (`tvm.rs:267`) already holds this comparison for the guess: it calls the helper, so the rule
  is written once (R1; AC1).
- **`rates::period_base`** asks the helper first. Outside the domain: `RateOutOfRange`
  (`FM-E003`), as today. Inside the domain with a base that rounds to 0 or below: a new
  internal condition, reported as `FM-E008` (R2). It is built with the existing builders of
  `error.rs` (`at`, `between`, `expected`, `fix`) on `FairmarkError::Overflow`, so no variant
  and no code are added; `rate_field` (`error.rs:539`) gains the case that names the field.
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
column "Outcome after".

### B. One present value function (R5 to R10)
New module `crates/fairmark-core/src/present_value.rs`, `pub(crate)`. It is the only place of
the core that turns an amount and a compounding factor into a present value.

```rust
/// The compounding factor of an amount: (1 + r)^t, Π (1 + r_i) (× (1 + r_k)^0.5 at mid period),
/// (1 + r/m)^(m t) or e^(r t). Held as parts that each fit a decimal, so that a factor beyond
/// the decimal range is still exact enough to divide by.
pub(crate) struct CompoundingFactor { /* parts, text of the factor for the explain */ }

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

- `step` writes the explain step of R9 and, when `below_precision` is set, the step of R7. The
  wording of the R7 step is written once, there.
- The domain of the rate is checked by the constructors through `rates::in_domain` and
  `rates::period_base`; the errors are those of section A.

Rules T8 implements. Each was a choice of the T1 spike (`golden-impact.md`, "Choices the spike
had to make"); each changes last digits, so each is fixed here and none is left to the
implementer. The gate of T1 was measured with these rules, except rule 5, which T8 changes.

1. **When a factor is held in parts.** One part while the power fits a decimal and is exact or
   at least 0.1. Beyond the decimal range: the exponent is halved, and each half follows the
   same rule. For a base below 1 whose power is inexact and below 0.1: the largest power that
   is at least 0.1, repeated, then the remainder. An amount is divided by the parts in turn.
2. **One rate for every period** (`tvm.npv`, `tvm.irr`, `ratios.debt_service`, the loans,
   `tv.limited_horizon`): `periodic(r, t)`, the integer power.
3. **Rates held per period** (`tvm.present_value`, the DCF engine, also when one rate is given
   for every period, because both hold a rate per period): the product $\prod (1 + r_i)$, one
   multiplication per period, as the DCF does today. The present values of the DCF are
   therefore unchanged wherever the factor fits. Stated limit: for the same flat rate, rule 2
   and rule 3 can differ in the last place once the product has been rounded; both meet R6.
4. **Mid period.** The factor at the start of the period times the square root of the base of
   the period (`Decimal::sqrt`, as today).
5. **Reported discount factors.** A discount factor that a method outputs or shows in the
   explain is `present_value::discount_factor(factor)`: the present value of 1 from the shared
   function, computed once and used in every place that shows it (R8). For a factor of rule 2
   it is 1 divided by the parts, the correctly rounded quotient whenever the factor is one exact
   part. For a factor of rule 3 it is 1 divided by the base of each period in turn, which is the
   order `tvm::period_discount_factors` uses today, now inside the shared function. Reason: the
   spike reported 1 divided by the rounded product, and 12 reported factors of `dcf.fcff` moved
   one unit of the last place away from their expected value; in three of them the baseline
   equals the expected value at all 28 places (`golden-impact.md`, "For the auditor"). With
   this rule the reported factors of a curve are expected not to move from the baseline; the
   `compare` run of T10 and T11 checks it, and T4 asserts the three factors against the
   50-digit reference. Stated limit: with a product that no decimal holds exactly, no order of
   division is correctly rounded in every case, and for a curve the reported factor and the
   division applied to an amount are two computations of the same quantity. The bound claimed
   is that of R8 as decision D7 reads it, one unit of the last representable digit.
6. **Fractional times** (dated flows, exponent $m t$): the integer power of the whole periods
   times the series power (`checked_powd`) of the fraction, in one part when the product fits.
7. **Continuous compounding.** $e^{\lvert r t \rvert}$ is computed for the magnitude of $r t$,
   in parts of $e^{60}$ when it exceeds the range. For a positive $r t$ the amount is divided by
   the parts; for a negative $r t$ it is multiplied by them, never divided by a small number.
8. **Text of a present value.** The function returns the quotient as the decimal division gives
   it and does not pad it to the scale the multiplication had. This is open question Q5.

Bounds of rules 4, 6 and 7 are measured by T4 and stated on the methodology pages (decision D8).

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
multiplies an amount; what remains of them is used only by the solver derivatives
(`npv_derivative`, `rates::discount_factor_derivative`), which are slopes of Newton's method and
not present values. `tvm::period_discount_factors` stays public and becomes a thin wrapper over
the curve of `CompoundingFactor` and `present_value::discount_factor` (rule 5), so the reported
factors have one source.

### C. Annuities and future values (R11, R12)
- **Integer power: the library's, in one place.** Every integer power goes through
  `rates::pow` (`rates.rs:89`), which calls `Decimal::checked_powi`. No power is written in
  `num.rs`. Measured basis (T1, `golden-impact.md`, "What the measurement contradicts", item
  2): `rust_decimal` 1.43.0 squares only up to the highest bit of the exponent and uses a
  192-bit intermediate from an exponent of 1024, so a square-and-multiply of 96-bit products
  written here would be less accurate above 1024 periods. The first version of this plan
  proposed `num::powi` on the premise that the library squares beyond the exponent and fails on
  $1.9458^{100}$; both parts were false: that power is about $8.12 \times 10^{28}$ and does not
  fit. An update of `rust_decimal` runs `golden_impact.py compare` again
  (`docs/en/project/dependencies.md`).
- **Annuity factor.** `tvm::annuity_factor` returns a struct instead of a tuple:
  `AnnuityFactor { factor, steps, ratio_power }`. `ratio_power` is $((1 + g)/(1 + r))^n$,
  computed as the present value of $(1 + g)^n$ through `present_value`, the parts taken in the
  order that keeps every significant digit (for growth 0 it is
  `present_value::discount_factor(periodic(r, n))`), never as a rounded ratio raised to $n$.
  `tv.limited_horizon` shows that same number in "Discount factor from N + n to N" when the
  growth is 0 (R8; AC10: at rate 0.01 and 6,600 periods both show 0, the correctly rounded
  value).
- **Direct sum.** The rule that chooses the direct sum (`NEAR_EQUAL`, `tvm.rs:1291`) is restated
  on the quantity that cancels: direct sum when $n \lvert r - g \rvert < 10^{-6} (1 + r)$,
  closed form otherwise. With the closed form the relative error is then at most about
  $10^{-22}$; with the direct sum it is at most about $n \times 10^{-28}$. The spike of T1 ran
  with this rule and no golden case left its tolerance; the constant is confirmed by the
  property test of T5 before T12 is ticked; the explain step already names the form used. The
  existing test `annuity_closed_form_applies_at_a_rate_gap_of_exactly_one_billionth`
  (`tests/mutants_tvm.rs`) pins the old rule and is rewritten for the new one in T12.
- **Accumulation.** One helper `tvm::accumulation(payment, r, g, n, timing)` returns the value
  at $n$ of the payments as $P \,[(1 + r)^n - (1 + g)^n] / (r - g)$ ($\times (1 + r)$ if due),
  ordered so that no intermediate exceeds the result: the payment is divided by $r - g$ before
  it meets the power. `tvm.future_value` and the future value of `tvm.annuity` both call it;
  neither multiplies a present value by $(1 + r)^n$ any more. This removes the false `FM-E008`
  of R11 (the product of payment and factor) and the loss of digits at negative rates of R12.
  Where the direct-sum rule applies, the closed form cancels: the accumulation is then the
  directly summed factor times $(1 + r)^n$.
- **Exact cases stay exact.** `tvm.future_value` with a present value only keeps
  `pv × rates::pow(1 + r, n)`, exact when it fits (`present-value-only`, tolerance 0).

### D. Results beyond the decimal range (R13, R14)
- **One builder.** `error::beyond_range(pointer, others)` builds the `FM-E008` of R13:
  `reason` `range`, `pointer` `/periods`, the other size inputs in `pointers`, `expected`
  `["a result of at most about 7.9 × 10^28 in absolute value"]`, and a fix that names the
  fields. Used by `tvm.annuity` (present value, factor), `tvm.future_value` and
  `tv.limited_horizon`. An input left to its default is not named (ADR 0014 G5).
- **`tvm.annuity` v3.** `AnnuityOutput.future_value` becomes `Option<Decimal>`, always present,
  `null` when the value exceeds the range while `present_value` and `factor` fit. The method
  then calls `Explain::not_computed` with one entry at `/value/future_value` and adds the
  convention line `future value at t = n not computed: it exceeds the decimal range (about
  7.9 × 10^28); shorten periods, or lower rate or payment`.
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
| `rates.convert` | 2 to 3 | T9 | unchanged | unchanged; a boundary result becomes an error |
| `tvm.npv` | 3 to 4 | T10 | unchanged | unchanged |
| `tvm.present_value` | 2 to 3 | T10 | unchanged | unchanged |
| `tvm.xnpv` | 2 to 3 | T10 | unchanged | unchanged |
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

Not bumped: `loans.number_of_instalments`, `tvm.mirr`, `tvm.perpetuity`, `rates.real_nominal`,
`series.project`, `analysis.*` (decision D4). Earlier snapshots are never edited. Golden files
hold no method version, so a bump alone edits no golden file.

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

1. **Integer powers**: `Decimal::checked_powi` through `rates::pow`, exact while the digits fit
   (section C states the measured basis).
2. **Compounding factor.** Integer exponent: `rates::pow` on the exact base. Fractional exponent
   and continuous compounding: the `rust_decimal` series functions, as today. A factor that
   would leave the range, or a base below 1 whose power would lose significant digits, is held
   as several parts, each a decimal with all its significant digits (rules 1 to 7 of section
   B).
3. **Division.** `present_value` divides the amount by each part in turn. Each division rounds
   once, with a relative error of about $10^{-28}$ and no fixed sign, so the error does not grow
   in one direction with $t$ (R6; AC8). A quotient below $10^{-28}$ is 0 with the R7 flag.
   When the factor is one exact part the result is the correctly rounded quotient, which is
   what the DCF computes today up to about 14 periods at 15%.
4. **Annuity factor and accumulation** as in section C.
5. **Solver.** Unchanged algorithm; its function is the sum of item 3, its derivative keeps the
   discount factor form.

Bounds to prove, by the property tests of T4 and T5 against the 50-digit references: R6
($\max(10^{-24} \lvert PV \rvert, 10^{-28})$) and R12 ($\max(10^{-22} \lvert v \rvert,
10^{-28})$). R8 is checked as decision D7 reads it. For fractional times, mid-period timing and
continuous compounding T4 records the bound found, and the pages state it (decision D8). The
informal probes of T1 on the spike (`golden-impact.md`, last table) gave relative errors of at
most $2.3 \times 10^{-28}$ on the inputs of #175 and #302; they are not the proof.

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
identical. The script has its own test, `python/tests/scripts/test_golden_impact.py`. Every task
from T8 to T13 ends with `golden_impact.py compare` under gate G1, because rule 5 of section B
and the explain text were not in the spike.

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
| AC1 | domain helper on decimals built from parts, every compounding with $m > 1$, against the exact comparison | `rates.rs` tests |
| AC2, AC5 | `FM-E008` at `/rate` with `pointers`, `expected` and the texts of section A; never `FM-E003` or `FM-E012`; continuous rates -66 and -100 refused with the R4 report in `rates.convert` and `loans.instalment`; -65 accepted by `rates.convert` with the value of the AC5 table, and in `loans.instalment` neither the R4 report nor `FM-E012` | `crates/fairmark-core/tests/rate_errors.rs` |
| AC3 | iterates accepted and rejected by compounding | `tvm.rs` tests |
| AC6 | per method of R5, the explain names the division of the shared function; a source test fails when a file other than `present_value.rs` and the listed exceptions (`tvm.mirr`, the solver derivatives) calls `tvm::discount_factor`, `rates::discount_factor` or `rates::inverse_pow` | `crates/fairmark-core/tests/present_value_single_source.rs` |
| AC8 | seeded property against the 50-digit reference: R6, and signed errors at a fixed negative rate without trend in $t$; the bound found for fractional times, mid-period timing and continuous compounding is recorded in `golden-impact.md` for the pages (decision D8) | `python/tests/test_reference_present_value.py` with `scripts/reference_npv_irr.py` and `scripts/reference_time.py` |
| R8 | the three reported discount factors of `dcf.fcff` named in `golden-impact.md` equal the 50-digit value at their last digit; a seeded property checks one unit of the last representable digit for factors below and above 1 (decision D7) | `python/tests/test_reference_present_value.py` |
| AC11 | explain steps of `tvm.npv`, `tvm.present_value`, `tvm.xnpv` show the division | `crates/fairmark-core/tests/properties.rs` |
| AC12 | over the golden inputs of `tvm.irr` and `tvm.xirr`, exact equality with `tvm.npv` and `tvm.xnpv` at the returned rate | `crates/fairmark-core/tests/properties.rs` |
| AC13, AC14 | seeded property for R12 over negative rates and $\lvert r - g \rvert$ around the direct-sum rule | `python/tests/test_reference_present_value.py` |
| AC15 | `FM-E008` report of R13 for `tvm.annuity` (present value beyond the range), `tvm.future_value`, `tv.limited_horizon` | `crates/fairmark-core/tests/error_reports.rs` |
| AC16 | the `not_computed` entry with `inputs_to_change_pointers`, the convention line, `null`, no error; the entry nested by an analysis, its pointers under `/base_input`; an entry of another reason code has no such key | `crates/fairmark-core/tests/diagnostics.rs` |
| AC17 | `schemas/index.json`: one new version for each of the fifteen methods of the table, none for the others; envelope still 2 with five reason codes and the new property outside `required` | `scripts/schema_snapshots.py --check` and `--diff-against`, plus a test in `registry.rs` |

Existing tests that must be updated with the code, not before:

- `ratios::debt_service::tests::present_value_steps_show_the_numbers`: the explain text shows
  `96` where it showed `96.0` (T11; its final text depends on Q5).
- `annuity_closed_form_applies_at_a_rate_gap_of_exactly_one_billionth` in
  `tests/mutants_tvm.rs`: it pins the direct-sum rule that section C replaces (T12).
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
  version line and a migration note for each bumped method; every bound stated is the one
  measured by T4 and T5.
- `docs/en/reference/errors.md`: the generated rows follow `codes.rs` (`uv run just generate`);
  prose for the conditions of `FM-E008`. `i18n/codes.it.yaml` for the Italian meaning.
- `docs/en/reference/migration.md`: `tvm.annuity` v3 (`future_value` may be `null`),
  `rates.convert` v3.
- `docs/en/concepts/audit-trail.md` (the list of reason codes, line 36) and the docstring of
  `python/fairmark/_core.py:408`: `out_of_range` added, and `inputs_to_change_pointers` with the
  sentence that the key appears only with that reason code.
- The measured bounds of decision D8 on `tvm-xnpv.md`, `tvm-xirr.md`, `tvm-present-value.md`,
  `dcf-fcff.md` and `dcf-fcfe.md` (mid period). The stated limit of rule 3 of section B on
  `tvm-npv.md` and `tvm-present-value.md`.
- `docs/en/reference/methods.md` and `schemas/`: generated.
- Release notes: `changes/217.numerical.md` with the text of the spec, and
  `changes/189.breaking.md` for the nullable `future_value`; translations with the same names in
  `changes/it/`.
- Italian edition of every page above through the `translator` (`/translate`).

## Risks and alternatives
- **An existing golden case moves.** The spec predicts none; `horizon-600-near-perpetuity` is
  the tight one. T1 finds it before anything else is written. The answer is never an edit by a
  subagent: the orchestrator asks the maintainer for the named files.
- **The series functions limit the bound.** `powd`, `exp` and `ln` of `rust_decimal` are
  approximations; dated flows and continuous compounding may not reach $10^{-24}$. Decision D8:
  T4 measures them and the pages state the bound found.
- **Rule 5 of section B was not in the spike.** The reported factors of a curve follow the order
  of the baseline, which T1 did not run on the new function. The `compare` run of T10 and T11
  is the check; a reported factor that leaves a tolerance stops the work under G1.
- **`rust_decimal` changes its power.** The design rests on the behaviour of version 1.43.0
  measured by T1; the version is pinned by `Cargo.lock`, and an update is a numerical review.
- **Solver cost.** The solver evaluates the sum on 77 grid points and up to 200 iterations; a
  factor in several parts costs more divisions per flow. The test `analysis_budget.rs` and the
  mutation run in CI show a regression; parts are used only when one decimal cannot hold the
  factor.
- **The direct-sum rule moves a result inside its tolerance.** Reported by T1 in
  `golden-impact.md`; the auditor reads it.
- **Alternative rejected: an integer power written in `num.rs`.** Less accurate than the library
  above 1024 periods (T1), and a second implementation of the same arithmetic.
- **Alternative rejected: one rule for a flat rate in every method** (the integer power also in
  the DCF and in `tvm.present_value`). It would remove the limit stated in rule 3, but it moves
  the present values of the DCF wherever the product has been rounded, which T1 did not
  measure. It can be asked for as a later numerical change.
- **Alternative rejected: one pull request per issue.** Two bumps for seven methods, against R15.
- **Alternative rejected: the shared function in `tvm.rs` or `rates.rs`.** `tvm.rs` holds the
  methods and `rates.rs` the conventions; the function is used by five modules and needs both,
  so it has its own module and the search of AC6 has one file to exempt.
- **Alternative rejected: a new envelope version for `out_of_range`.** The snapshot rules class
  the change as additive; a version 3 would be the first envelope bump that breaks nothing.
- **Alternative rejected: a wider intermediate type.** No dependency is added
  (`docs/en/project/dependencies.md`); stepwise division reaches the bound with `Decimal`.

## Decisions of 2026-12-13
The maintainer's answers to the four questions of the first version of this plan; they are
decisions D5 to D8 of the spec.

| Question | Decision | Where it is applied |
| --- | --- | --- |
| Q1, `tv.compare` missing from the version table | D5: `tv.compare` moves from 3 to 4; fifteen methods | spec R15 and version table; "Schema changes"; T13 |
| Q2, where an `out_of_range` entry names the inputs to change | D6: a new dedicated field, not `missing_any_of`, not the text alone. This plan had recommended `missing_any_of`; that recommendation is withdrawn, and its remark that a new field would touch 25 golden files was wrong: the runners assert named sub-pointers only | spec R14, AC16; section D; "Envelope (decision D6)"; T7, T12 |
| Q3, R8 and the 28th decimal place | D7: one unit of the last representable digit of the value | spec R8, AC10; rule 5 of section B; T4, T14 |
| Q4, R6 for fractional times and continuous compounding | D8: measured in T4, stated on the methodology pages | spec R6, AC8; T4, T14 |

## Open questions
One question, for the maintainer. Nothing in it is decided by this plan.

- **Q5. The text of a decimal output (trailing zeros).** A division returns `906.25` where the
  multiplication by a discount factor returned `906.250000`. The numbers are equal; the text is
  not. T1 found it in three golden files (`tvm.npv/negative-rate`,
  `tvm.present_value/thousands-group-amount-warning`, `analysis.scenarios/zero-base`, where
  `0.00000000000000000000000000` becomes `0`); they pass because the runners compare numbers.
  What the code and the ADR say today: ADR 0014 G7 says "Decimals are returned as strings" and
  that an output always fits and is read back unchanged; it says nothing of the scale. In the
  core no output is normalised (the only `normalize` is in a warning message,
  `reading.rs:294`): the text is whatever scale the last operation left. So no rule fixes the
  text, and a method that divides (the DCF) and one that multiplied (`tvm.npv`) could already
  return two texts for one number. Options:
  (a) state that rule: the scale of a decimal output carries no meaning, clients compare
  numbers, never text; one sentence in ADR 0014 G7 and in the reference, no code.
  (b) one canonical text: every decimal output without trailing zeros, written in one place
  when the envelope is built. It changes the text of outputs of every method, not their
  numbers; it needs an amendment of ADR 0014 and its own roadmap task, outside this spec.
  (c) keep the earlier text by padding a quotient to the scale the multiplication had: the
  engine would imitate an accident of the old arithmetic.
  Recommendation: (a) in this pull request, with rule 8 of section B as written, and (b) as a
  separate task before the first stable release if text-stable outputs are wanted; (c) is not
  recommended. Functional impact: a client that compares the text of a result (a snapshot test,
  a hash of the JSON, a textual diff in an audit file) sees a difference for an equal number on
  the methods of this spec, and for `analysis.*` under an unchanged analysis version (decision
  D4), where only the inner method version tells the change. A client that compares numbers
  sees nothing. Blocks: the sentence on output text of T14 and T15, and the final text of the
  test `present_value_steps_show_the_numbers` (T11). T8 to T13 proceed with rule 8; only option
  (c) would change them.

## Differences between the spec and the code
Found while reading and by the measurement of T1. Those of T1 were corrected in the spec on
2026-12-13, each marked "corrected after T1".

- **Corrected: $1.9458^{100}$.** It is about $8.12 \times 10^{28}$, beyond the range. AC13 now
  uses $1.93^{100}$; the two earlier inputs are cases of R13 (AC15) and R14 (AC16).
- **Corrected: #302 item 4.** $1.01^{-6600}$ rounds to 0; the $10^{-28}$ of the annuity factor
  was the wrong one (AC10).
- **Corrected: AC5.** -66 is the input of the boundary error; -65 is valid; -100 gets the same
  report as -66 (R4 rewritten).
- **Not covered by the spec, recorded as a known gap.** `loans.instalment` in form (a) with a
  continuous rate of -65 has a valid conversion and a periodic rate of
  -0.9999999999999999999999999999; today the instalment then fails with `FM-E008` without a
  pointer, in a power. R13 names `tvm.annuity`, `tvm.future_value` and `tv.limited_horizon`,
  not the loans, so no requirement gives that report a pointer. The same holds for a rate whose
  growth over one year exceeds the range in `rates.convert` (a large positive continuous rate).
  T13 records the outcome after the change in `golden-impact.md`; a rule for it would be new
  scope.
- The spec describes the `FM-E012` of the loans as the conversion "not reached"; in the code it
  is the guard of `loans.rs:286` to `291`, reached when `rates.convert` returns exactly -1.
- R5 says that no method computes its own division; `tvm.mirr` does and stays out of scope by
  the spec's own "Out of scope". The search of AC6 lists it as the one exception among methods.
- The catalogue entry of `FM-E008` reads "Arithmetic overflow" with pointer `null`
  (`docs/en/reference/errors.md:264`); R2 and R4 put conditions of precision under it and R13
  gives it a pointer. The spec decides this (no new code); the meaning text is extended in T9.
