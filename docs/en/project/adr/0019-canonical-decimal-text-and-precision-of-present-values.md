# ADR 0019 — One canonical text for a decimal, and the precision of present values

Status: accepted · 2026-12-13 (#217, SPEC-0015; accepted by the maintainer on 2026-12-13, with
the decisions recorded at the end; part 1 is delivered by #475, part 2 is not implemented yet)

## Context
Two structural questions came out of SPEC-0015 (rates and present values). The documents of
SPEC-0015 (`specs/0015-tvm-rates-precision/`: the spec, the plan, the tasks and the measurements
of `golden-impact.md`) are not on `main` yet: they arrive with #217. This ADR cites them by
requirement, decision, task and section name, never by line.

**Part 1, the text of a decimal.** ADR 0002 and ADR 0014 G7 say that decimals are returned as
strings. Neither says which string. The envelope is serialised as its types are
(`registry::execute`, `crates/fairmark-core/src/registry.rs:643`), so the text of a decimal is
the scale its last operation left. Task T1 of SPEC-0015 measured the effect: a division returns
`906.25` where a multiplication returned `906.250000`, and `0.00000000000000000000000000`
becomes `0` (`specs/0015-tvm-rates-precision/golden-impact.md`, "Trailing zeros"). The number
is the same and the text is not. A client that compares the text of a result (a snapshot test,
a hash of the JSON, a textual diff in an audit file) sees a difference that no version
explains. On 2026-12-13 the maintainer chose one canonical text, applied now to every method,
over a statement that the scale carries no meaning.

**Part 2, two promises that 96-bit arithmetic does not keep together.** SPEC-0015 promises
that a reported discount factor is within one unit of its last representable digit (R8,
decision D7) and that the error of a present value does not grow with the horizon in one
direction (R6, AC8). Task T4 measured both on the engine, against the 50-digit references
(`golden-impact.md`, "Bounds measured by T4"):

- with the order of division that rule 5 of the plan keeps, about 3% of the factors of curves
  of up to 60 periods are more than one unit away (up to 1.69 units at positive rates, 3.06 at
  negative rates); at 300 periods and 10%, 43 of 300, at most 1.51 units;
- at a rate of −2% the signed relative error grows by −3.4 × 10^-29 a period today; a model of
  rule 1 of the plan gives −3.5 × 10^-30 a period, ten times slower and still in one direction;
- the square root of a half period alone leaves 2.1 × 10^-28, and the series functions
  (`powd`, `exp`, `ln`) leave up to 9.4 × 10^-26 on fractional times.

The cause is the same in each case: every `Decimal` operation rounds to 96 bits, a chain of
them rounds many times, and no order of operations is correctly rounded in every case. The
plan rejected a wider intermediate type because "stepwise division reaches the bound with
`Decimal`"; the measurement contradicts that reason.

Constraints: constitution I (decimal arithmetic; iterative algorithms with a fixed method and
cap; the same input and versions give the same output bit for bit), II and IX (every
convention and every rounding is visible; one reading of every rule; documentation states only
what is verified), IV (adapters never compute, and never format), VI (golden cases change only
with a named approval); ADR 0002; ADR 0008 ("exact" applies to rational operations only); the
dependency policy for the core (`docs/en/project/dependencies.md`, "What may be added").

## Decision

### Part 1. One canonical text (decided by the maintainer; design proposed here)

**C1. The canonical form.** A decimal the engine writes in a result or in an error report is
written as:

- an optional `-`, only when the number is below zero;
- the integer digits without leading zeros, `0` when the integer part is zero;
- a decimal point and the fractional digits only when the fraction is not zero, without
  trailing zeros.

As a grammar: `^-?(0|[1-9]\d*)(\.\d*[1-9])?$`, and never `-0`. So zero is `0`, whatever its
scale or sign; a whole number has no point (`96`, never `96.0`); `0.5`, never `.5`; never an
exponent, a `+`, a separator or a currency symbol. Two equal numbers have the same text, and
two different texts are two different numbers.

**C2. Decimal or integer is told by the schema, never by the text.** A field the schema types
as an integer (a count of periods, of iterations) stays a JSON number. A decimal field stays a
string, also when its value is whole. The canonical form is a subset of the pattern every
output schema already publishes for a decimal (`^-?\d+(\.\d+)?$`), so no schema changes.

**C3. The same rule everywhere in the output.** `value`; the `value`, `formula` and `label` of
every `explain` step; `explain.formula` and `explain.conventions`; every field and message of
`diagnostics`; `meta.defaults_applied`; the error report (`message`, `expected`, `fix`, and its
decimal fields); the cells of an analysis.

**C4. An echoed input follows the rule; a quotation does not.** A value of the input that the
engine shows again (an input repeated in the output, a rate substituted in a formula, a value
named in an error) is the number the engine read, in canonical text: `"0.050"` is shown as
`0.05`. The reasons: the engine holds numbers, not the caller's text, which is already not
reproduced today (a JSON number, `1e-1`, the Italian format, a value rounded as it is read);
one number then has one text in the whole result; and a result fed back as an input is read
unchanged (G7). The caller's own text appears only as a quotation: between double quotes,
character for character, where a message reports what was sent (the value given of `FM-W001`,
the string of `FM-W018`, a refused text). `FM-W018` already follows both halves of this rule
(`reading.rs:289` to `294`).

Double quotes around a decimal mean the caller's text, with two stated exceptions, where the
engine writes the quotes itself and the decimal between them is canonical like any other: a
documented default shown as it would be written in the input, which is JSON (`set to "0"` in
the conventions, the `value` of `meta.defaults_applied`), and the example of a decimal string
in an `expected` entry (`a string such as "0.1"`). A number the engine proposes in the Italian
number format (the fix of a string refused under `number_format` `it`: `write 0,095 for
"0.095"`) is written without quotes, as the canonical text of the value with a comma as the
decimal separator; a fixed example of that format (`1.000,5`) is not a decimal of the standard
grammar and is outside C1. The test of C6 exempts only the quotations of the caller's text,
which it recognises by the words that introduce them, and checks every other decimal, between
quotes or not.

**C5. One consequence stated, not hidden.** The scale of an output carries no information. An
amount rounded to the cent is written `100.5`, not `100.50`; that it was rounded, and how, is
told by the convention and by the input that asked for it. Presentation with a fixed number of
decimals belongs to the client.

**C6. One definition, applied at the boundary, never in the calculation.** The definition is
one function, `num::canonical`, in `crates/fairmark-core/src/num.rs` (new, beside `add`, `sub`,
`mul`, `div`): the same number with the canonical scale, zero as an unsigned zero.

- *Decimal fields.* It is applied in one place, where a result becomes JSON:
  `registry::execute` (`registry.rs:591` to `644`), which every run reaches, an analysis and
  the methods it evaluates included. The serialised envelope is walked against the result
  schema of the method, as the input is already walked against the input schema to find its
  decimal fields (`reading::read_findings`, called at `registry.rs:693`), and every decimal
  leaf is rewritten through `num::canonical`. The error report takes the same step where it is
  built (`FairmarkError::to_report`). No method and no output type carries code for it.
- *Decimals inside text* (formulas, conventions, messages). A text has no type to walk, so no
  single place can find its numbers without guessing which characters are a number; a caller's
  label such as `Rev 1.50` must never be rewritten (constitution IX). The rule is therefore:
  a decimal enters a text only through the one formatter built on `num::canonical`, and a test
  over the results and error reports of every golden input fails on a decimal outside a
  quotation that is not canonical.
- *Never in the calculation path.* Operands keep the scale they have. Rescaling an operand
  could change how a later 96-bit operation rounds, which would be a numerical change; the
  canonical form is a property of the text and moves no number. `meta.input_hash` is not
  changed by this ADR.
- Adapters pass the text of the core and never format (constitution IV).

**C7. Versions: neither a method version nor the envelope version moves.** The rules read:

- "The same input and versions always produce the same output, bit for bit"
  (`specs/constitution.md:11`). A result reports three versions in `meta`: engine, envelope and
  method.
- "Method versions: bump on any numerical change, breaking input change or breaking output
  change (an output field removed, renamed, retyped, made nullable or no longer always
  present" (`AGENTS.md:58` to `60`; ADR 0014 G8). A change of text is none of these, and
  `scripts/schema_snapshots.py:40` to `43` lists nothing else as breaking for an output.
- "A change to `meta`, `explain` or `diagnostics` follows G8 against the envelope version"
  (ADR 0014 G4). Envelope version 2 is `unreleased` (`schemas/index.json:13` to `24`), and an
  unreleased version is still open to the changes of its window (SPEC-0014 R30 and R31,
  `specs/0014-contract-window/spec.md:303` to `309`).

The canonical form is therefore a property of envelope version 2: a result of envelope version
2 or later has canonical decimals, a result of version 1 (0.1.0-alpha.1) does not. No published
result carries the versions of a result that changes. `dates.schedule` and `dates.year_fraction`
are the only methods whose current version was published (`schemas/index.json:228` to `251`);
SPEC-0014 R31 already changed their envelope from 1 to 2 without moving them, which is the
precedent. After the release that publishes envelope version 2, a change of the canonical form
is a breaking change of the envelope. The output pattern is not tightened to the grammar of C1:
`pattern` is a constraint keyword (`schema_snapshots.py:81` to `88`), so that would move every
method one version for no gain; the test of C6 holds the guarantee.

**C8. Golden cases: no existing file changes.** Both runners compare a decimal expectation as
a number within the tolerance (`crates/fairmark-core/tests/golden.rs:347` to `367`, with the
digit-by-digit `within`; `python/tests/test_golden.py:161` to `177`), and they compare as text
only what is not a decimal or belongs to an error report. The three files whose text changed
in T1 pass as they are, tolerance 0 included. A search of `tests/golden/` found no text
expectation that holds a decimal with trailing zeros. Count of existing golden files to edit:
0. The golden runners on the changed engine are the proof; a failure there stops the work and
is put to the maintainer by file name.

**C9. Amendment of ADR 0014 G7** (one sentence, after "Decimals are returned as strings."):
"Each decimal the engine writes has one canonical text: no trailing zeros, no decimal point
for a whole number, zero written `0` without a sign, never an exponent (ADR 0019)."

### Part 2. The precision promises are kept, with wider intermediate arithmetic

**Direction of the maintainer, 2026-12-13.** The precision promises of SPEC-0015 (R6, and R8
as decision D7 reads it) are part of the value proposition and are kept. Fairmark does not
restate them as weaker measured bounds. A departure from a principle or from the value
proposition is allowed only when keeping it would undermine the stability or the scalability
of the project. When a choice stays undecided, the solution taken is the one that lets both
the analyst and the agent correct themselves. The design must be stable: no binary floating
point, bit-for-bit determinism on every platform, no duplicated arithmetic, the dependency
policy respected.

**P1. What "kept" means.** (Amended on 2026-12-25 by decision 8: the exact fraction is a
third building block.) A *building block* is one of the two shared calculations through
which every method discounts or compounds: the present value function (SPEC-0015 R5) and the
powers of rates (`rates::pow`: an integer power, a fractional power, `exp` and `ln`). This is
the definition that principle I of the constitution and the first hard rule of `AGENTS.md`
refer to: exact integers wider than a `Decimal` may live inside these two calculations and
nowhere else, and every value that enters or leaves one is a `Decimal`. The exact value of a
building block is the value of its formula on
its decimal arguments as the engine holds them (amount, rate, number of compounding periods,
time), in real-number arithmetic. Any result is a `Decimal`, so it is a rounding of that value.
Three classes of operation differ in what can be guaranteed:

| Class | Operations | The exact value | What is guaranteed | How |
| --- | --- | --- | --- | --- |
| 1. Rational | `1 + r/m`, the product of the period bases, an integer power, the division of an amount by a factor | a rational number | **the correctly rounded value**: at most half a unit of the last representable digit, a tie decided by one stated rule | exact integer arithmetic; the rounding is decided on the exact remainder |
| 2. Square root | the half period of mid-period timing, alone or combined with class 1 | the square root of a rational number, irrational in general | **the correctly rounded value** | a candidate is compared with the exact value by squaring, which is a comparison of integers |
| 3. Series | a fractional power (dated flows), `exp` and `ln` (continuous compounding, conversions) | irrational in general; it can lie arbitrarily close to a rounding boundary | **within one unit of the last representable digit**, always: the returned value is one of the two decimals next to the exact value. It is the correctly rounded value whenever the error interval of the computation holds no rounding boundary; correct rounding in every case is not guaranteed | a fixed working width and a fixed number of terms, with a proven error bound far below one unit, then one rounding |

Class 3 cannot promise more: no computation of a fixed size decides the rounding for every
input, and a loop that widens the precision until it decides has no fixed cap, which
constitution I refuses. Its guarantee is exactly R8 as decision D7 reads it. Classes 1 and 2
give more than R8 asks. In every class a present value is rounded once, from an intermediate
wider than a `Decimal`, so its error does not accumulate with the horizon and has no direction
(R6, AC8). A quantity shown in two places is computed once (R8), and the same quantity has the
same value in every method: the stated limit of rule 3 of the plan disappears.

**P2. Option (a), recommended: one wide arithmetic in the core for every building block.**

- One module of `fairmark-core`: an unsigned integer of 64-bit limbs with 128-bit intermediate
  products, no `unsafe`, no dependency, as ADR 0008 did for `Date`. It offers the exact
  operations of classes 1 and 2 (multiply, divide with remainder, integer square root,
  compare), the fixed-width `exp` and `ln` of class 3 (a power is `exp(e × ln b)`), the
  conversions from and to `Decimal`, and the one rounding function.
- Why not the existing tools. The Rust standard library stops at 128 bits, and the product of
  two 96-bit mantissas needs 192. The core uses of `rust_decimal` only `Decimal` and its
  checked operations; the 192-bit intermediate that T1 found inside `checked_powi` is internal
  to the library. A crate for wide integers would be a new runtime dependency of the core and
  would have to meet every criterion of the dependency policy; none is proposed here, and the
  fallback the policy asks for would be this same code.
- No duplicated arithmetic. The shared present value function of SPEC-0015 R5 and `rates::pow`
  are the only callers; `powi`, `powd`, `exp`, `ln` and `sqrt` of `rust_decimal` are no longer
  called in any calculation path of the engine. Two implementations of the same function would
  give two values for one quantity.
- Determinism. Integer operations only, of explicit widths, with fixed term counts and no
  dependence on the order of operations or on the platform. The width, the term count and the
  rounding rule are reported (`meta.arithmetic`, `explain.conventions`), as constitution I and
  IX ask.
- Cost. The exact integers of class 1 grow with the horizon. Engineering may add a fixed-width
  path with a proven error bound that falls back to the exact path whenever the bound does not
  decide the rounding; the guarantee of P1 is the same either way. `analysis_budget.rs` is the
  check.

**P3. Rejected: (b), keep 96-bit arithmetic and restate R6 and R8 as measured bounds.** The
pages would say "within about 3 units" and "a drift of about 3.5 × 10^-30 of the value a period
at negative rates, as measured on a sample". That withdraws D7, states an observation where a
guarantee was promised, and leaves results dependent on the order of operations and on the
power algorithm of the pinned library. It is reopened only on a demonstrated risk to stability
or scalability, put to the maintainer with its measurement:

- the cost of a call at the longest horizons the methods accept (10,000 periods, the rate
  solver included) cannot be brought within the budget of `analysis_budget.rs`; or
- the wide arithmetic cannot be written without a dependency that the policy refuses; or
- bit-for-bit equality across the platforms of CI cannot be shown.

**P4. Rejected: (c), wide arithmetic for classes 1 and 2, the series functions of
`rust_decimal` with a measured bound for class 3.** Less code, but the floor measured by T4
(9.4 × 10^-26) is hundreds of units on a reported factor of a dated flow, so R8 would be
restated for `tvm.xnpv` and `tvm.xirr`, and two implementations of a power would live in the
engine. Reopened under the conditions of P3, for class 3 alone.

| | (a) recommended | (b) rejected | (c) rejected |
| --- | --- | --- | --- |
| What an analyst can state | "every reported factor and present value is the correctly rounded value of its formula; with a fractional time or continuous compounding, within one unit of its last digit" | "within about 3 units; a small one-sided drift at negative rates, as measured" | as (a) for whole periods and mid period; a measured bound for dated flows |
| R6, R8, D7 | kept as written | rewritten | R8 rewritten for dated flows |
| Method versions | the fifteen of R15, one bump each; plus any other method that calls a function of class 3 today, to be listed from the call graph | the fifteen | the fifteen |
| Existing golden cases | last digits move towards the 50-digit values; T1 is repeated on a spike; a file outside its tolerance needs the maintainer's approval by name | none outside its tolerance (T1) | as (a), fewer methods |
| Effort | one module, its series and their error bounds, differential tests against the integer arithmetic of the reference scripts; rules 1, 5, 6 and 7 of the plan are replaced by it | none beyond the plan | the module without the series |
| Bit-for-bit determinism | by construction; independent of operation order and of the library | unchanged; depends on operation order and on the library's power | mixed |
| Principle and policy | wording of principle I and ADR 0002; no dependency | none | as (a) |

**P5. A principle is clarified, and that needs the maintainer's approval.** Constitution I, ADR
0002 and the first hard rule of AGENTS.md name `rust_decimal` for every calculation and
`Decimal` for every value. Inside a building block an intermediate value becomes an integer
wider than a `Decimal`. The substance is kept and strengthened (no binary floating point,
decimal values, one stated rounding). Proposed wording of the first line of principle I: "All
calculations use exact decimal or integer arithmetic; every value that enters or leaves a
building block is a `Decimal` (`rust_decimal`). No `f32`/`f64` in any calculation path, in any
language."

**P6. Who decides what.** For the maintainer: the wording of P5; the rounding rule of the one
rounding function, which changes a last digit on a tie (recommended: the rule the division of
`Decimal` applies today, so that results that are exact today stay as they are); the methods
added to the version table of R15 by the rule "no duplicated arithmetic" (candidates read from
the code: the `ln` of `loans.rs:433`, the `ln` and `exp` of `tvm.rs:1263` to `1266`, the
conversions of `rates::equivalent_rate` used by `series.project`), each a numerical change; any
existing golden file that leaves its tolerance. Engineering: the layout and width of the type,
the algorithms and their error bounds, whether a fixed-width path is added, the tests and the
performance budget.

## Consequences
+ One number, one text: snapshots, hashes and textual diffs of results are stable across
  refactorings, and an agent can compare two results as text.
+ The text rule has one definition and one point of application for typed fields; methods
  carry no formatting rule.
+ No number, schema, method version or existing golden file changes for part 1.
+ The promises of R6 and R8 hold as written, and for whole periods and mid period the engine
  gives more: the correctly rounded value, equal to the 50-digit references at the last digit.
+ A result is defined by its formula and one rounding. A refactoring or an update of
  `rust_decimal` cannot move a last digit, and the same quantity agrees across methods.
+ An analyst or an agent can check any figure with any exact tool and expect the same digits.
− The text of results of every method changes once. A client that stored result text refreshes
  it once; the release note says so.
− An amount rounded to the cent no longer shows its trailing zero (C5).
− Decimals inside text are guarded by a test, not by a single point of application (C6).
− Every example in the documentation that shows a result is regenerated, in both editions.
− The core owns a wide integer type with its own `exp` and `ln`: more code under mutation
  testing and audit, each error bound to be proven and tested.
− Last digits move in more results than T1 measured, possibly in methods outside the fifteen;
  T1 is repeated before any other task.
− The wording of principle I, ADR 0002 and AGENTS.md changes.

### Changes to the documents of SPEC-0015
The documents named here arrive with #217, and these changes are made there, not in the pull
request of part 1 (#475).

Part 1.

`spec.md`:
- Status and Related: add ADR 0019.
- New section "F. Text of a decimal" with R16 (C1 to C5, for every method), R17 (C6: one
  definition, applied where the result becomes JSON; no number changes) and R18 (C7: no method
  version and no envelope version moves for the text).
- New AC18 (every decimal field of the result and error report of every golden input matches
  C1 and equals the number of the baseline), AC19 (no decimal outside a quotation in any text
  of those results breaks C1) and AC20 (the CLI, the Python SDK and the MCP server return the
  text of the core unchanged).
- "Golden impact": the three files with changed text pass unchanged; none is edited (C8).
- "Interfaces": contract follows ADR 0014 as amended by ADR 0019; "Output changes" names the
  canonical text for every method, without a version.
- "Documentation impact": the sentence of ADR 0014 G7, `docs/en/concepts/audit-trail.md`, the
  regenerated examples, one release note fragment.
- "Decisions": D9, canonical form now, for every method (maintainer, 2026-12-13).
- "Open questions": the entry on trailing zeros is removed.

`plan.md`:
- Header and "Open questions": Q5 is answered by D9 and moves to "Decisions of 2026-12-13".
- Section B, rule 8: "The function returns the value of P1 of ADR 0019; its text is the
  canonical form, applied where the result becomes JSON. Nothing is padded."
- "Existing tests that must be updated": `present_value_steps_show_the_numbers` reads `96`;
  the words "its final text depends on Q5" are removed.
- "Test strategy": rows for AC18 to AC20. "Documentation": the items above.

`tasks.md`:
- Header: Q5 is no longer cited as open.
- Gate G2 becomes "canonical text (ADR 0019, D9)": the block on T14 and T15 is lifted.
- New T7a (`test-engineer`): the tests of AC18 to AC20, failing on the baseline.
- New T7b (`core-engineer`), before T8: `num::canonical`, its application in
  `registry::execute` and in the error report, the formatter for texts and the sweep of the
  core; done when `golden_impact.py compare` shows no number moved in the 684 golden files and
  both golden runners pass without an edited file.
- T11: the text `96` is final; "gate G2" is removed.
- T14: the clause "no sentence on the text of outputs before Q5" is replaced by the sentence of
  C1 and C5. T15: add ADR 0014 G7, `audit-trail.md` and the release note fragment. T16: their
  translations. T20: the audit confirms AC18 and AC19.

Part 2.

`spec.md`:
- R6: the last sentence (the bound of fractional times is the one measured by T4) is replaced
  by: "Every present value is rounded once from the wide intermediate of ADR 0019: the
  correctly rounded value for whole periods and mid-period timing, within one unit of its last
  representable digit for fractional times and continuous compounding."
- R8: add the three classes of P1 as the meaning of "within one unit".
- AC8: "do not grow with $t$" becomes "the signed error of every present value is within one
  unit of its last representable digit at every horizon"; the measurement of fractional times
  confirms the bound of class 3 instead of defining it.
- R15 and the version table: the methods added under P6, once listed and approved.
- Decisions: D10, the direction of 2026-12-13; D8 is amended: the measurement of T4 is the
  check of the guarantee, not the promise. The decisions of P6 are added when taken.
- "Sources": ADR 0019.

`plan.md`:
- Section B: rules 1, 5, 6 and 7 and the stated limit of rule 3 are replaced by the wide
  arithmetic of P2; rule 4 uses its square root.
- Section C, "Integer power: the library's, in one place": `rates::pow` stays the one place
  and calls the wide arithmetic; the measured basis on `checked_powi` no longer carries the
  design.
- "Numerical approach", items 1 to 3, and the bounds to prove: as P1.
- "Risks and alternatives": the entries "The series functions limit the bound", "Rule 5 was
  not in the spike" and "`rust_decimal` changes its power" are removed; "a wider intermediate
  type" moves from rejected to chosen, with P3 and P4 as the rejected alternatives and their
  conditions; a new risk, the cost at long horizons, with `analysis_budget.rs` as its check.
- "Version table confirmed from the call graph": a row for every call of `powd`, `exp`, `ln`
  and `sqrt` outside the building blocks.

`tasks.md`:
- New T8a (`test-engineer`): differential tests of the wide arithmetic against the integer
  arithmetic of the reference scripts, the error bounds of class 3, and equality of results
  across the platforms of CI.
- New T8b (`core-engineer`), before T8: the module of P2; then T1 is repeated on a spike of the
  call sites, under gate G1.
- T4: the ceilings of `D8_CEILING` become one unit of the last digit; the R8 tests stay as
  written and pass.
- T8: "implements rules 1 to 8 of plan section B" follows the rewritten rules.
- T10 and T11: "do not move from the baseline (rule 5)" becomes "equal the 50-digit reference
  at the last digit".
- T14: the pages state the guarantee of P1 by class. T20: the audit confirms the three classes
  on a seeded sample and the determinism across platforms.

### Follow-up work
| Task | Tier | Depends on |
| --- | --- | --- |
| Canonical decimal text in the core, with its tests (T7a, T7b) | Substantial | part 1 |
| ADR 0014 G7 sentence, audit trail page, regenerated examples, release note, Italian edition | Small | the task above |
| Check that `fairmark verify` and the cross-channel tests compare what the core returns | Small | the task above |
| Whether `meta.input_hash` should cover canonical decimals: first prove that the scale of an input never changes a result | Substantial | maintainer |
| Wording of constitution I, ADR 0002 and AGENTS.md (P5) | Small, with the maintainer's approval | part 2 |
| Wide arithmetic module and its tests (T8a, T8b), repeated T1 | Numerical change | P5 approved |
| Call graph of the class 3 functions and the extended version table | Numerical change | maintainer, P6 |

## Decisions of the maintainer
All of 2026-12-13.

1. **The canonical form, for every decimal, now.** One canonical text for every decimal the
   engine writes, applied to every method, with no exception for an amount rounded to the cent:
   `100.5`, not `100.50`. Presentation with a fixed number of decimals belongs to the client
   (C5).
2. **Part 1 in its own pull request, before the numerical work of SPEC-0015** (#475). The
   maintainer delegated this choice with one criterion: stability, scalability, maintainability
   and value for analysts and agents. A change of text that moves no number is then reviewed
   apart from the changes that move last digits.
3. **`meta.input_hash` is not changed** (C6).
4. **Part 2, option (a), approved.** One wide exact integer arithmetic inside the core (P2).
   The tie rule of the single rounding is the rule the division of `Decimal` applies today
   (P6). The other callers of `ln`, `exp` and fractional powers move to the one implementation,
   each with its own version bump; the exact list is shown to the maintainer before those
   methods are touched (P6).
5. **The precision promises are part of the value proposition and are kept** (SPEC-0015 R6, and
   R8 as D7 reads it); they are not restated as measured bounds. A departure is allowed only
   when keeping them would undermine the stability or the scalability of the project. An
   undecided choice goes to the solution that lets the analyst and the agent correct
   themselves.
6. **The wording of principle I** (P5), approved as: "All calculations use exact decimal or
   integer arithmetic (`rust_decimal`, and exact integers inside a building block); every value
   that enters or leaves a building block is a `Decimal`. No `f32`/`f64` in any calculation
   path, in any language." The first hard rule of `AGENTS.md` and ADR 0002 carry the matching
   sentence.
7. **"Building block" is defined by reference** (amendment approved by the maintainer on
   2026-12-13, after the review of #475). Principle I and the first hard rule of `AGENTS.md`
   name the term as "building block (ADR 0019: the present value function and the powers of
   rates)"; the definition is in this ADR, part 2, P1. Amended on 2026-12-25 (decision 8).
8. **The exact fraction is a building block** (amendment approved by the maintainer on
   2026-12-25, issues #552 and #553). P1 is amended: a *building block* is a shared calculation
   of the core whose result is a `Decimal` rounded once from an exact or wider intermediate.
   There are three: the present value function (SPEC-0015 R5), the powers of rates
   (`rates::pow`), and the exact fraction (`wide::Exact` with its one rounding, `Exact::round`
   and `Exact::round_to`): sums, differences, products and quotients of decimals held exactly
   and rounded once. A method that computes a quantity as one rational expression of its
   decimal inputs uses the exact fraction and no other wide arithmetic; the series functions
   (`exp`, `ln`, a fractional power) remain inside the powers of rates. Exact integers wider
   than a `Decimal` live inside these three and nowhere else; every value that enters or
   leaves one is a `Decimal`. A result computed with the exact fraction states its rounding in
   `explain.conventions` (`wide::ROUNDING_CONVENTION`). The engine already used the exact
   fraction in dates, covenants, rounding, loans and the capital budgeting indicators before
   this amendment; it now also computes the ratios of SPEC-0007 and the WACC of SPEC-0003. No
   number changes by this amendment, which aligns the written rule with the engine. Principle
   I of the constitution, the first hard rule of `AGENTS.md` and ADR 0002 name the term as
   "building block (ADR 0019: the present value function, the powers of rates and the exact
   fraction)".

## Delivery of part 1 (#475)
What was verified on the code, and where the design above was made more precise.

- **The schema marks every decimal of a result** (assumption of C6): every decimal field
  carries the pattern `^-?\d+(\.\d+)?$`, and three fields have no schema of their own.
  `inner_value` of `analysis.goal_seek` (`x-fairmark-output-of`) is walked against the output
  schema of the method it names. `value` of an entry of `meta.defaults_applied` holds constants
  of the engine, already canonical. `solved_input` of `analysis.goal_seek`
  (`x-fairmark-input-of`) is the third: see the limit below. A further test holds the set of
  schema keywords the walk understands and fails when a schema starts to use another one. The tests of
  `crates/fairmark-core/src/decimal_text.rs` hold this list and fail on a new field without a
  schema, and on a composition that could hold either a decimal or a free string.
- **Applied to the result that leaves the engine, not to the result an analysis evaluates.**
  An analysis reads the value of the method it evaluates as numbers. Rewriting that value
  before the analysis reads it would rescale operands of a calculation, which C6 forbids. The
  walk therefore runs in `registry::execute` for a caller's run only; the value of the inner
  method reaches the caller inside the result of the analysis and is walked there.
- **`Decimal::normalize`** turns a zero of any sign and scale into the unsigned zero of scale 0
  and strips trailing zeros; `num::canonical` is that function, held by its tests.
- **The error report has no decimal field**: its decimals are inside its texts. A test fails
  when a decimal field is added to it.
- **Decimals inside text.** Every decimal written in a formula, a step, a convention, a message,
  an `expected` entry or a fix goes through the one formatter, `num::text`. The sweep was
  driven by the compiler: built against a copy of `rust_decimal` without `Display` for
  `Decimal`, the core has three places left that write a decimal as text: the formatter
  itself, the decimal an analysis writes into the input of the method it evaluates (a
  calculation path, unchanged), and a comparison inside the reading.
- **Quotations.** `FM-W001` now quotes the value given between double quotes, as `FM-W018` does,
  and the fix of a refused decimal string quotes the string refused; the exceptions are stated
  in C4. A fix proposes a rewritten value only when a decimal holds it exactly.
- **Limit: `solved_input` is not rewritten.** It is an input to run again, not a result. The
  decimals of `base_input` keep the digits the caller wrote (a JSON number becomes a string of
  the same digits), and the solved variable is written by the engine with the scale the search
  produced: a bracket of `"0.1000"` and `"0.3"` can give `solved_input` a rate of `"0.1000"`
  where `solution` is `"0.1"`, the same number in canonical text. Rewriting `solved_input`
  belongs to the open question on `meta.input_hash` and on the scale of an input (follow-up
  work, above): it is left as it is until that question is answered.
- **Limit: the typed functions of the Rust crate return numbers.** A `Decimal` returned by a
  function of `fairmark-core` called directly keeps the scale its last operation left; the
  canonical text is the text of `run`, which every adapter uses.
- **`fairmark verify` compares the canonical text of the stored value.** The core offers
  `registry::canonical_value`, which rewrites the decimals of a stored `value` against the
  output schema of its method; `verify` calls it on the stored value and then compares it with
  the value of a new run as JSON. A result stored before this change, whose decimals had
  trailing zeros, verifies when its numbers and its `input_hash` are the same; a different
  number, or a different text in a field that is not a decimal, does not.
