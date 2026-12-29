# The determinism contract

Fairmark promises that the same input produces the same output, to the last digit, on every
supported platform and Python version, for a given engine and method version. This document is
the contract; CI enforces it on every commit.

## Rules

1. **Decimal arithmetic, one rounding.** Every value that enters or leaves a calculation is a
   decimal of `rust_decimal` (96-bit mantissa, 28–29 significant digits, at most 28 decimal
   places). Inside the three shared building blocks, the present value function, the powers
   of rates and the exact fraction (ADR 0019), the engine computes with exact integers wider than a decimal and rounds the
   result once (see [precision](#precision-of-computed-values)). No `f32`/`f64` appears in any
   calculation path.
2. **Exact parsing.** JSON numbers are parsed directly into decimals (`arbitrary_precision`),
   never through binary floating point. Outputs serialize decimals as strings so that no
   consumer (JavaScript, spreadsheets) silently loses precision, each in one
   [canonical text](audit-trail.md#one-text-for-a-decimal): equal numbers have equal texts. A value with more digits than
   a decimal holds (more than 28 decimal places) is rounded half away from zero as it is read,
   and the result says so with warning `FM-W001` in `diagnostics.warnings`, at the field's
   pointer, with the value given and the value used (see the
   [warning codes](../reference/warnings.md) and the errors reference, number grammar).
3. **One implementation of every power.** Integer powers, square roots, fractional powers,
   exponentials and logarithms are computed in one place, with integer operations of fixed
   widths and a fixed number of terms. The same quantity has the same value in every method
   that uses it, on every platform, and an update of a library cannot move a last digit.
4. **Reproducible solvers.** Iterative methods (IRR, XIRR) use a fixed algorithm, starting
   point, tolerance and iteration cap. The solver used and the number of iterations are
   returned in the result.
5. **No silent defaults.** Defaults exist only where documented in the input schema. Unknown
   fields are rejected (`FM-E001`), so a typo never falls back to a default. A default that
   the engine fills in is reported in `meta.defaults_applied` and in `explain.conventions`.
   An item not given and an item given as zero are different: a value that a method reads as
   zero because an item is not given, without a default in the schema (for example item A or an
   "of which" part of a statutory balance sheet in `statements.reorganise`), is stated in
   `explain.conventions`, not in `meta.defaults_applied`, and never enters a check; a zero
   given is a datum, and enters every check it belongs to.
6. **Fingerprinting.** `meta.input_hash` is the SHA-256 of the canonical parsed input, with
   its documented defaults filled in: an input that omits a field and the same input with
   the default written out have the same hash and the same value. Two defaults are reported
   but not written into the input: the net financial position of `dcf.fcff` (zero, with the
   warning `FM-W012`) and the `reserve_balance` of the debt schedule of `ratios.debt_service`
   (zero, with the warning `FM-W014`), because a value given as zero carries no warning; an
   input that gives either as zero therefore has another hash.
   `fairmark verify` re-runs a saved result and checks hash and value; the decimals of the
   saved value are compared in their
   [canonical text](audit-trail.md#one-text-for-a-decimal), so a result saved with trailing
   zeros verifies when its numbers are the same.
7. **Numerical versioning.** If any golden case changes result for the same input, the PR
   carries the `numerical-change` label, bumps `method_version` and a commit trailer
   `Numerical-change: <method> v<N> -> v<N+1>`, which the generated CHANGELOG lists first.

## Precision of computed values

Every present value, discount factor, compounding factor, annuity factor and future value is
one expression of the inputs as the engine reads them. The engine computes that expression
exactly, with integers wider than a decimal, and rounds it once to a decimal (ADR 0019). What
is guaranteed depends on the operation:

| Operation | Examples | Guarantee |
| --- | --- | --- |
| Rational | $1 + r/m$, the product of the period bases of a curve, an integer power, the division of an amount by its compounding factor, the annuity factor and the value at $t = n$ of a level or growing annuity, a conversion between compoundings whose source frequency is a whole multiple of the target, $m' ((1 + r/m)^{m/m'} - 1)$, and its rate per period | The correctly rounded value: at most half a unit of the last digit from the exact value |
| Square root | The half period of mid-period timing, alone or with the factors of whole periods | The correctly rounded value |
| Series | A fractional power (a dated flow at a fraction of a year), the exponential (continuous compounding), the logarithm (any other conversion between compoundings: a root or a logarithm of the growth over one year; the number of instalments) | Within one unit of the last digit: one of the two decimals next to the exact value, and the correctly rounded value whenever the error of the computation leaves no doubt about the rounding |

- **The last digit** is the last digit a decimal can hold for the value: the 28th decimal place
  for a value below about 7.9, one place fewer for each further digit before the point.
- **Ties.** A value exactly halfway between two decimals is rounded to the one whose last digit
  is even (half to even), the rule of the division of `rust_decimal` 1.43.0, so a value that
  was exact before is unchanged.
- **Series.** The logarithm and the exponential are computed at a fixed working width of 256
  bits with a fixed number of terms, 60 for the logarithm and 50 for the exponential; a
  fractional power is $e^{e \ln b}$. The proven error before the one rounding is at most
  $2^{-200}$ of the value for the logarithm, the exponential and a fractional power, far below
  one unit of the last digit. No loop depends on the value being computed, so the cost and the
  result are fixed.
- **Dated flows.** The exponent of the factor of a dated flow is the exact year fraction of
  its day count, a ratio such as `181 / 365`, and the explain writes it as that ratio. The
  output `year_fraction` is the same ratio rounded once, half to even, to at most 28 decimal
  places; under Actual/Actual (ISDA) across years the two fractions and the whole years are
  added exactly before that one rounding.
- **Totals and formulas.** Every total that the explain shows line by line and every closed
  formula follow one rule (ADR 0019 decision 8; maintainer decisions of 2026-12-25 and
  2026-12-26). A total that the explain shows line by line is the exact sum of the values shown
  on its lines, rounded once, half to even (the totals rule): a reader who adds the lines shown
  exactly and rounds once gets the same digits, and no partial sum is rounded or can leave the
  decimal range when the total fits. A closed formula, such as CF_{N+1} / (r − g) or
  (1 + r) / (1 + i) − 1, is computed exactly from the values its step writes and rounded once:
  no operand is rounded first. A step of one operation is already rounded once, since the
  addition, subtraction, multiplication and division of the decimal type are correctly rounded.
  So every such step can be recomputed from what it writes. Each method names its totals and
  its closed formulas in `explain.conventions`. In a DCF the totals are the present value of the
  explicit flows, the value of operations, the total of the non-operating assets, the
  enterprise value, the net financial position, the totals of the debt-like items and of the
  non-controlling interests and the equity value, and in each period the EBIT after taxes, the
  adjustments, the FCFF, the interest after taxes and the FCFE (SPEC-0001 R56); the terminal
  value of a nested technique follows the rule of its technique (SPEC-0006 R11, R12); in the
  ratio methods the margins, the sum of equity and non-current liabilities, the net financial
  position, the present value of CFADS and the headroom of a covenant, the tested value as
  shown minus the threshold or the reverse (SPEC-0007 R17); in the time value of money the net
  present value of `tvm.npv`, `tvm.xnpv`, `tvm.profitability_index` and
  `tvm.equivalent_annual_annuity`, which is the same number in the last two as in `tvm.npv`,
  and the total of `tvm.present_value` (SPEC-0016 R42). The function that the solvers of
  `tvm.irr`, `tvm.xirr` and the acquisition of a DCF set to zero is that net present value, so
  `npv_at_irr` is the `npv` of `tvm.npv` at the rate returned. Each total is one step that
  writes its lines: the present value of the explicit flows is the exact sum of the present
  values of the periods shown, and the value of operations the exact sum of that value and of
  the present value of the terminal value. The same rule holds in the terminal value
  techniques, the loans, the cost of capital, the projection of a series and the reorganised
  statements (issue #561): each methodology page lists the totals and the formulas of its
  method.
- **Sums of exact values.** A sum that is used to compute another result, not shown as a total
  of its lines, is the exact sum of the exact values of its terms, rounded once: the sums that
  `tvm.mirr` (version 4), `tvm.xmirr` and `tvm.profitability_index` show (`pv_negative_flows`,
  `fv_positive_flows`, `pv_future_flows`) and the cumulative values of `tvm.payback`. Each is
  correctly rounded when every term is of class 1, the exact total computed where the 256-bit
  bound does not decide the rounding. Its step is written with the rounded terms, but its value
  is the exact sum of the exact values rounded once, so it can differ in its last digit from
  the sum of the terms written.
- **Nets of one instant.** `tvm.xirr` (version 6) and `tvm.xmirr` net the flows of one instant
  under the day count as the exact sum of their amounts rounded once. The amounts have at most
  28 decimal places, so a net that is not zero never rounds to 0 and keeps its sign: the signs
  that decide whether a rate exists and is unique are those of the exact nets.
- **Signs decided exactly.** Where a result depends on the sign of a total, not on its value,
  the sign is that of the exact total: the recovery of `tvm.payback` is decided on the exact
  cumulative present value, so present values of 1/3 each that sum to exactly the investment
  recover it, although their rounded sum is short of it by one unit of the last digit. The
  cumulative values that `tvm.payback` shows are those exact totals rounded once, so the value
  shown and the decision agree. Each is held first at 256 bits with a proven error bound, and
  computed as an exact rational only where the bound does not decide its rounding or its sign.
- **Totals before their rounding.** Where a result is computed from totals, not shown as one,
  it is computed from the totals before their rounding: the growth of `tvm.mirr` (version 4) and
  `tvm.xmirr` is the quotient of the sum of the compounded inflows and the sum of the discounted
  outflows, each value held at 256 bits within $2^{-200}$ of its exact value, the quotient within
  $2^{-196}$ of the exact one. A total that keeps few significant digits once rounded, or that
  rounds to 0, takes nothing from the rate.
- **Below the precision.** A present value or a factor whose exact value is not zero but
  rounds to 0 (at most half of $10^{-28}$) is returned as 0, its limit, and its explain step
  says so.
- **Beyond the range.** A value above the largest decimal, about $7.9 \times 10^{28}$, is
  never returned silently: either the call is refused with `FM-E008` at the input that drives
  the value, or an output that can be left out is `null` and listed in
  `diagnostics.not_computed` with the reason code `out_of_range`
  ([audit trail](audit-trail.md), [error codes](../reference/errors.md)).

Each result states the arithmetic it used. `meta.arithmetic` reads:

```text
decimal, 96-bit mantissa (28-29 significant digits); wide building blocks: each result is
computed exactly and rounded once to a decimal (at most 28 decimal places, 96-bit mantissa),
a tie to the even last digit; logarithms, exponentials and fractional powers are computed at
256 bits with 60 terms (logarithm) and 50 terms (exponential), and are within one unit of the
last digit
```

(one line in the result). A method that uses a building block also writes the part that
applies to it in `explain.conventions`: the line on the one rounding, the line on the series,
or both.

**Measured.** The guarantees are checked against independent 50-digit references on seeded
samples. Every present value at whole periods returned on a sample of 300 draws (rates from
−0.9 to 1, horizons from 1 to 10,000 periods, amounts from $10^{-6}$ to $10^{12}$; a draw
beyond the decimal range is refused with `FM-E008`), and each of 26,172 reported discount
factors of curves of 1 to 60 periods, at the end, the beginning and the middle of the period,
is the correctly rounded value. Present values with fractional times (300 values), continuous compounding (250
values) and mid-period timing (6,084 values) are within half a unit of the last digit on their
samples, inside the one unit that the series guarantee.

## Golden cases

`tests/golden/<method>/*.yaml` hold reviewed input/expected pairs. Expected values come from
independent sources: reference implementations (`scripts/reference_values.py`), worked examples
from practitioners, or published examples re-derived by hand. Both the Rust and the Python
test-suites run every case.

Real client data must never be committed: anonymise or reconstruct cases.
