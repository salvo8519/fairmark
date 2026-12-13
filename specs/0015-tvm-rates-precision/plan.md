# SPEC-0015 — Plan

Status: active (SPEC-0015 approved by the maintainer on 2026-12-13, decisions D1 to D4). Issues
#217, #175, #302 and #189. The spec is the source of truth; this plan says how, in which order
and in which pull request. Line numbers refer to the code of the branch on 2026-12-13. Four
points where the spec reads two ways, or does not match the code, are in "Open questions" at the
end; each names the task it blocks. Nothing in them is decided here.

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

Result: every row of the spec's version table is confirmed. Two callers are not in the table:

- `tv.compare` runs `tv.limited_horizon` (`tv/compare.rs:430`) and its test
  `technique_versions_are_pinned_with_the_compare_version` (`tv/compare.rs:588` to `614`)
  requires a bump of `tv.compare` when a technique version changes. See open question Q1.
- `series.project` calls `rates::equivalent_rate` from annual compounding only, where the base
  `1 + g` is exact and positive. No result changes; T1 runs its golden cases to confirm.

`tvm.mirr` divides by an exact integer power itself (`tvm.rs:1214`) and stays as it is, as the
spec's scope states. `loans.number_of_instalments` divides the principal by `1 + i` once
(`loans.rs:677`): it is routed through the shared function, which performs the same single
division, and T1 proves that no digit changes. If one does, work stops (the method would need a
row in the version table).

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
  over one year that rounds to 0 is refused before the target rate is computed, for every
  target. Today the three targets differ: annual returns the boundary rate -1, a periodic
  target fails in `checked_ln` with `FM-E008` without a pointer, and `loans.rs:286` to `291`
  turns the boundary rate into `FM-E012`. After the change all three are the same `FM-E008` at
  the pointer of the given rate. The "not reached" branch of `loans.rs:286` stays as a defect
  guard.

Texts of the two reports (decision D3). `reason` is `range`; the wording is guidance, the
pointers and `expected` are contract.

| Condition | `pointer`, `pointers` | `message` | `expected` | `fix` |
| --- | --- | --- | --- | --- |
| R2: base not representable | the rate; with its compounding field when given (`/from`, `/compounding`) | `` `/rate` is {rate}: it is greater than -{m}, as {m} compounding periods a year require, but 1 + rate / {m} is smaller than a decimal can hold (28 decimal places) `` | `a rate whose base 1 + rate / {m} is at least 10^-28` | `raise the rate: its distance from -{m} is below the precision of a decimal` |
| R4: growth over one year rounds to 0 | the given rate; with `/from` (`rates.convert`) or `/compounding` (loans) | `` `/rate` is {rate} with {from}: its growth over one year is smaller than a decimal can hold (28 decimal places), so the equivalent rate with {to} would reach the bound of its domain only through the finite precision `` | `a rate whose growth over one year is at least 10^-28` | `raise the rate: no equivalent rate with {to} can be represented for it` |

Current outcome of the AC5 inputs, measured by T1 on the baseline (commit `da74a63`, engine
built from unchanged code, 2026-12-13):

| Input | Outcome on `main` (measured by T1) | Outcome after |
| --- | --- | --- |
| `rates.convert`, continuous rate -100 to monthly | `FM-E008`, no pointer, `pointers` empty, "arithmetic overflow while computing exponential" | `FM-E008` at `/rate`, `pointers` `/rate`, `/from` |
| `loans.instalment`, form (a), continuous rate -100, annual payments | `FM-E008` at `/rate`, `pointers` `/rate`, `/compounding`, "arithmetic overflow while computing exponential" | `FM-E008` at `/rate`, `pointers` `/rate`, `/compounding` |
| `rates.convert`, continuous rate -65 to monthly | a value, no error: `rate` -11.944300933996646653291079083, `annual_growth_factor` 0.0000000000000000000000000001 | as above |
| `loans.instalment`, form (a), continuous rate -65, annual payments | `FM-E008`, no pointer, "arithmetic overflow while computing power" (the periodic rate is -0.9999999999999999999999999999, inside its domain) | as above |
| `rates.convert`, continuous rate -66 to monthly (added by T1) | `FM-E008`, no pointer, "arithmetic overflow while computing rate conversion" (`checked_ln` of a growth of 0) | not stated by the plan |
| `loans.instalment`, form (a), continuous rate -66, annual payments (added by T1) | `FM-E012`, no pointer, "periodic rate at or below -1 after a valid rate conversion" | not stated by the plan |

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

Consequence for T2 and T9, for the maintainer (nothing is decided here): the column "Outcome
after" says "as above" for -65, and the `expected` text of R4 is "a rate whose growth over one
year is at least 10^-28". The growth at -65, as the engine holds it, is exactly $10^{-28}$, so
that text accepts -65 while the column refuses it. Either -66 replaces -65 in AC5 and in the
tests, or R4 refuses a growth whose exact value is below $10^{-28}$ whatever its rounding, which
needs a test on the rate and not on the rounded growth. At -100 and below, R4 as written (the
growth "rounds to 0") is not the condition met: the exponential fails first, and the report of
R4 has to be attached to that failure too.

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

- `discount_factor` is the present value of 1 through the same division, so a reported factor
  and the value it explains come from one computation (R8).
- `step` writes the explain step of R9 and, when `below_precision` is set, the step of R7. The
  wording of the R7 step is written once, there.
- The domain of the rate is checked by the constructors through `rates::in_domain` and
  `rates::period_base`; the errors are those of section A.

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
the curve of `CompoundingFactor`, so the reported factors have one source.

### C. Annuities and future values (R11, R12)
- **Integer power.** `num::powi(base, n)`: exact while the product fits, with no squaring beyond
  the exponent, so $1.9458^{100}$ is computed (today `checked_powi` fails on it, issue #302).
  `rates::pow` calls it for integer exponents.
- **Annuity factor.** `tvm::annuity_factor` returns a struct instead of a tuple:
  `AnnuityFactor { factor, steps, ratio_power }`. `ratio_power` is $((1 + g)/(1 + r))^n$,
  computed as the present value of $(1 + g)^n$ through `present_value` (for growth 0 it is
  `present_value::discount_factor(periodic(r, n))`), never as a rounded ratio raised to $n$.
  `tv.limited_horizon` shows that same number in "Discount factor from N + n to N" when the
  growth is 0 (R8; AC10).
- **Direct sum.** The rule that chooses the direct sum (`NEAR_EQUAL`, `tvm.rs:1291`) is restated
  on the quantity that cancels: direct sum when $n \lvert r - g \rvert < 10^{-6} (1 + r)$,
  closed form otherwise. With the closed form the relative error is then at most about
  $10^{-22}$; with the direct sum it is at most about $n \times 10^{-28}$. The constant is
  confirmed by the property test of T5 before T10 is ticked; the explain step already names the
  form used. The existing golden cases with $\lvert r - g \rvert \ge 10^{-9}$ and ordinary
  horizons stay on the closed form.
- **Accumulation.** One helper `tvm::accumulation(payment, r, g, n, timing)` returns the value
  at $n$ of the payments as $P \,[(1 + r)^n - (1 + g)^n] / (r - g)$ ($\times (1 + r)$ if due),
  ordered so that no intermediate exceeds the result: the payment is divided by $r - g$ before
  it meets the power. `tvm.future_value` and the future value of `tvm.annuity` both call it;
  neither multiplies a present value by $(1 + r)^n$ any more. This removes the false `FM-E008`
  of R11 and the loss of digits at negative rates of R12.
- **Exact cases stay exact.** `tvm.future_value` with a present value only keeps
  `pv × num::powi(1 + r, n)`, exact when it fits (`present-value-only`, tolerance 0).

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
  a doc comment stating its meaning. How the entry names the inputs to change is open question
  Q2; T12 does not start before the answer.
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
| `tv.compare` | open question Q1 | T13 | unchanged | unchanged |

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
through `NotComputed::nested` unchanged. The description of `missing_any_of` may change with
Q2; a description is documentation and is additive.

## Numerical approach
In implementation order.

1. **Integer powers** (`num::powi`): square-and-multiply from the most significant bit, each
   product checked; exact while the digits fit, rounded once per product beyond that.
2. **Compounding factor.** Integer exponent: `num::powi` on the exact base. Fractional exponent
   and continuous compounding: the `rust_decimal` series functions, as today. A factor that
   would leave the range, or a base below 1 whose power would lose significant digits, is held
   as several parts, each a decimal with all its significant digits.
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
10^{-28})$). Open questions Q3 and Q4 concern two places where the bound as written may not be
reachable with a 96-bit decimal.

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

### New golden cases
Each file states its independent source: the 50-digit reference script and the closed form.

| AC | File | Source |
| --- | --- | --- |
| AC4 | `tvm.xirr/monthly-rate-below-minus-one.yaml` | closed form $12 (0.31^{1/12} - 1)$; `scripts/reference_time.py` |
| AC7 | `tvm.npv/rounded-once-15-percent.yaml`, `tvm.npv/negative-rate-five-periods.yaml`, `tvm.present_value/long-horizon-300-periods.yaml` | `scripts/reference_npv_irr.py` |
| AC7 | `dcf.fcff/flows-only-rounded-once-15-percent.yaml` | `scripts/reference_dcf.py`; same value as the `tvm.npv` case |
| AC9 | `tvm.xnpv/continuous-rate-10-from-1900-to-2199.yaml` | `scripts/reference_time.py` |
| AC10 | `tv.limited_horizon/horizon-6600-discount-factor.yaml` | `scripts/reference_tv.py` |
| AC13 | `tvm.future_value/small-payment-6600-periods.yaml`, `tvm.future_value/power-near-the-range.yaml`, `tvm.annuity/future-value-near-the-range.yaml` | `scripts/reference_loans.py` (future value, SPEC-0009), `scripts/reference_npv_irr.py` |
| AC14 | `tvm.future_value/negative-rate-53-periods.yaml`, `tvm.annuity/due-negative-rate-20-periods.yaml`, `tv.limited_horizon/rate-close-to-growth.yaml` | `scripts/reference_loans.py`, `scripts/reference_npv_irr.py`, `scripts/reference_tv.py` |
| AC16 | `tvm.annuity/long-horizon-future-value-not-computed.yaml` | closed form $100 (1 - 1.05^{-1300}) / 0.05$ at 50 digits |

Where a reference script does not yet compute a quantity (the annuity and the future value at
50 digits), the `test-engineer` extends that script; the file names above are fixed by the spec
except the three the spec leaves unnamed (`dcf.fcff/flows-only-rounded-once-15-percent`,
`tv.limited_horizon/horizon-6600-discount-factor`, the two cases of $1.9458^{100}$).

### Unit, property and error tests
| AC | Test | Where |
| --- | --- | --- |
| AC1 | domain helper on decimals built from parts, every compounding with $m > 1$, against the exact comparison | `rates.rs` tests |
| AC2, AC5 | `FM-E008` at `/rate` with `pointers`, `expected` and the texts of section A; never `FM-E003` or `FM-E012`; rates -100 and -65 | `crates/fairmark-core/tests/rate_errors.rs` |
| AC3 | iterates accepted and rejected by compounding | `tvm.rs` tests |
| AC6 | per method of R5, the explain names the division of the shared function; a source test fails when a file other than `present_value.rs` and the listed exceptions (`tvm.mirr`, the solver derivatives) calls `tvm::discount_factor`, `rates::discount_factor` or `rates::inverse_pow` | `crates/fairmark-core/tests/present_value_single_source.rs` |
| AC8 | seeded property against the 50-digit reference: R6, and signed errors at a fixed negative rate without trend in $t$ | `python/tests/test_reference_present_value.py` with `scripts/reference_npv_irr.py` |
| AC11 | explain steps of `tvm.npv`, `tvm.present_value`, `tvm.xnpv` show the division | `crates/fairmark-core/tests/properties.rs` |
| AC12 | over the golden inputs of `tvm.irr` and `tvm.xirr`, exact equality with `tvm.npv` and `tvm.xnpv` at the returned rate | `crates/fairmark-core/tests/properties.rs` |
| AC13, AC14 | seeded property for R12 over negative rates and $\lvert r - g \rvert$ around the direct-sum rule | `python/tests/test_reference_present_value.py` |
| AC15 | `FM-E008` report of R13 for `tvm.annuity` (present value beyond the range), `tvm.future_value`, `tv.limited_horizon` | `crates/fairmark-core/tests/error_reports.rs` |
| AC16 | the `not_computed` entry, the convention line, `null`, no error; the entry nested by an analysis | `crates/fairmark-core/tests/diagnostics.rs` |
| AC17 | `schemas/index.json`: one new version for each method of the table, none for the others; envelope still 2 with five reason codes | `scripts/schema_snapshots.py --check` and `--diff-against`, plus a test in `registry.rs` |

Existing tests that must be updated with the code, not before: the pinned versions of
`tv/compare.rs:602` to `613` (Q1), `registry.rs` tests that read `envelope/v2.json`,
`codes_coverage.rs` for the cases of `FM-E008` now observed, the mutation test files
`mutants_tvm.rs` and `mutants_loans.rs` where they name `discount_factor`.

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
  `python/fairmark/_core.py:408`: `out_of_range` added.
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
  approximations; dated flows and continuous compounding may not reach $10^{-24}$ (Q4).
- **Solver cost.** The solver evaluates the sum on 77 grid points and up to 200 iterations; a
  factor in several parts costs more divisions per flow. The test `analysis_budget.rs` and the
  mutation run in CI show a regression; parts are used only when one decimal cannot hold the
  factor.
- **The direct-sum rule moves a result inside its tolerance.** Reported by T1 in
  `golden-impact.md`; the auditor reads it.
- **Alternative rejected: one pull request per issue.** Two bumps for seven methods, against R15.
- **Alternative rejected: the shared function in `tvm.rs` or `rates.rs`.** `tvm.rs` holds the
  methods and `rates.rs` the conventions; the function is used by five modules and needs both,
  so it has its own module and the search of AC6 has one file to exempt.
- **Alternative rejected: a new envelope version for `out_of_range`.** The snapshot rules class
  the change as additive; a version 3 would be the first envelope bump that breaks nothing.
- **Alternative rejected: a wider intermediate type.** No dependency is added
  (`docs/en/project/dependencies.md`); stepwise division reaches the bound with `Decimal`.

## Open questions
For the maintainer. Each has a recommendation; none is decided by this plan.

- **Q1. `tv.compare` is missing from the version table.** `tv.compare` runs `tv.limited_horizon`
  and the code requires its bump when a technique version changes (`tv/compare.rs:588` to
  `614`). The table and AC17 ("none for the others") say otherwise, while R15 says every method
  whose results change moves. Recommendation: add the row `tv.compare` 3 to 4 to the spec, which
  makes fifteen methods. Functional impact: an analyst who compares terminal value techniques
  gets a limited-horizon row with new last digits; without the bump two different results would
  carry the same method version. Blocks T13.
- **Q2. Where the `out_of_range` entry names the inputs to change (R14, "`missing_any_of`-like
  form").** (a) In `missing_any_of`, as `[["/periods"], ["/rate"], ["/payment"]]`, with the
  field description extended to say that for `out_of_range` each set is an input to change, not
  a missing one. (b) In a new field of the entry. (c) In the `reason` text only.
  Recommendation: (a). It needs no new field, and agents already read `missing_any_of` to know
  what to act on; the cost is a field name that says "missing" for inputs that are given, which
  the description must state (constitution IX). Option (b) adds a key to every `not_computed`
  entry, and 25 existing golden files list such entries. Option (c) leaves an agent without
  pointers. Functional impact: what an agent tells the analyst to change when the future value
  of a long annuity is left out. Blocks T7 (AC16) and T12.
- **Q3. R8, "within one unit of the 28th decimal place".** A decimal holds 28 to 29 significant
  digits, so a discount factor of 10 or more (a negative rate over a long horizon) has fewer
  than 28 decimal places and cannot meet the rule as written. Recommendation: read R8 as one
  unit of the last place the decimal holds for that value, which is the 28th decimal place for
  every factor below 1. Functional impact: none on results; it decides what the methodology
  pages state and what AC10 and the audit check. Blocks the wording of T14.
- **Q4. R6 for fractional times and continuous compounding.** AC8 measures whole periods. For
  `tvm.xnpv`, `tvm.xirr`, mid-period timing and continuous compounding the factor comes from
  series approximations. Recommendation: T4 measures them as well; where the measured bound is
  weaker than $10^{-24}$, the methodology page states the measured bound for that case and the
  spec records it, instead of a wider arithmetic. Functional impact: the accuracy an analyst can
  claim for dated flows; no result changes because of the answer. Blocks T14 only.

## Differences between the spec and the code
Found while reading; none changes a requirement.

- AC5: the rate -100 may not reach the `FM-E012` the spec describes (section A above); T1
  measures it and the rate -65 is added to the tests.
- "Fourteen methods move" becomes fifteen if Q1 is answered as recommended.
- The spec describes the `FM-E012` of the loans as the conversion "not reached"; in the code it
  is the guard of `loans.rs:286` to `291`, reached when `rates.convert` returns exactly -1.
- R5 says that no method computes its own division; `tvm.mirr` does and stays out of scope by
  the spec's own "Out of scope". The search of AC6 lists it as the one exception among methods.
- The catalogue entry of `FM-E008` reads "Arithmetic overflow" with pointer `null`
  (`docs/en/reference/errors.md:264`); R2 and R4 put conditions of precision under it and R13
  gives it a pointer. The spec decides this (no new code); the meaning text is extended in T9.
