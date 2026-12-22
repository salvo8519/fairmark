# SPEC-0008 — Plan

Status: active (SPEC-0008 approved on 2026-11-07); changes to the spec are reflected here first.

## Design

### Structural decision (ADR 0010, before any code)
ADR 0009 states that composition between methods goes through typed Rust calls, not JSON. That
holds when a method composes known methods (DCF using `coc`). Generic analysis composes an
inner method chosen at run time, so it must go through the registry on JSON values. ADR 0010
records this as a second, bounded form of composition: allowed only for the `analysis` theme,
inside `fairmark-core`, one level deep (R2), with the inner id and version recorded (R1). The
`architect` writes it; the maintainer accepts it before T11 (`tasks.md`).

### Module layout in `crates/fairmark-core`
| File | Content |
| --- | --- |
| `src/analysis/mod.rs` | Shared input pieces (`method`, `base_input`), nested-analysis check, evaluation cap, `InnerMethod {id, version}`, per-cell outcome type |
| `src/analysis/pointer.rs` | Resolve and set RFC 6901 pointers on `serde_json::Value`, decimal checks (R3, R4) |
| `src/analysis/goal_seek.rs` | `GoalSeek` method (R10 to R14) |
| `src/analysis/sensitivity.rs` | `Sensitivity` method (R15 to R17) |
| `src/analysis/scenarios.rs` | `Scenarios` method (R18, R19) |
| `src/analysis/tornado.rs` | `Tornado` method (R20, R21) |
| `src/solver.rs` | `brent`: generic, `Fn(Decimal) -> Result<Decimal>`, no knowledge of methods; reusable by later methods |
| `src/registry.rs` | `pub(crate) fn evaluate(id, &Value) -> Result<Evaluation>`; four lines in the registry list |
| `src/error.rs` | Five variants, `FM-E013` to `FM-E017` (provisional) |

Type paths such as `fairmark_core::analysis::goal_seek::GoalSeek` satisfy the ADR 0009 test
(the path starts with `fairmark_core::analysis::`).

### Internal entry point
`registry::evaluate(id, input: &Value) -> Result<Evaluation>` where `Evaluation` holds the inner
`method`, `version`, `value: Value`, `explain` and `meta`. The macro gains a `dispatch_value_to`
arm next to `dispatch_to`, sharing the body of `execute` through a helper that takes an already
parsed input, so the envelope (including `input_hash`) is identical to `run` on the same JSON.
`run` keeps its `catch_unwind`; `evaluate` is only called from inside a `run`, so one guard
covers the whole analysis. A test asserts `evaluate(id, v)` equals `run(id, v.to_string())` for
every golden case of every non-analysis method.

### Pointers and values
- `serde_json::Value::pointer` and `pointer_mut` implement RFC 6901 (escapes `~0`, `~1`, no
  leading zeros, `-` not an index). They are reused; no new dependency.
- A leaf is a decimal when `serde_json::from_value::<Decimal>(leaf)` succeeds, the same
  deserialiser the inner methods use, so accepted spellings cannot diverge.
- `serde_json` is built with `arbitrary_precision`, so numbers in `base_input` keep their text
  and stay exact; overrides are written as `Value::String(decimal.to_string())`.

### Canonical `base_input` (R7)
`BaseInput` is a newtype over `serde_json::Map`. `preserve_order` is enabled in the workspace, so
its `Serialize` implementation sorts keys recursively to give the canonical form used by
`meta.input_hash`. Its `JsonSchema` implementation emits `{"type": "object"}` with a
description stating that the inner method validates it at run time (R8).

### Output types
Every output embeds `inner_method: InnerMethod`. Inner values travel as `serde_json::Value`
(goal seek `inner_result`, `solved_input`), and selected outputs as `Decimal`. A table cell is an
enum serialised untagged as `{"value": "..."}` or `{"error": {"code", "message"}}`, reusing
`ErrorReport`.

## Schema changes
Additive only: four new methods at version 1, `schemas/analysis.goal_seek/v1.json` and the
three others, four entries in `schemas/index.json`. No existing method version changes. An inner
method version bump never changes an analysis schema (R8). Optional fields with defaults:
`tolerance` (0.000000001) and `max_iterations` (100) in goal seek, documented in the schema.

## Numerical approach
- **Brent's method** on `Decimal` with checked arithmetic, following its common formulation:
  keep a bracketing pair with the best point `b`; try inverse quadratic interpolation when three
  distinct function values exist, otherwise the secant step; accept the step only if it stays
  within the usual bounds (inside the bracket, smaller than half the previous step, at least the
  minimum step 10^-24 × max(1, |b|)), otherwise bisect. Any checked operation that fails in an
  interpolation (division by a near-zero difference, overflow) falls back to bisection, so the
  path stays deterministic and never errors for arithmetic reasons inside the bracket.
- **Stopping rule:** |f(b)| ≤ tolerance, with f(x) = output(x) − target. The cap counts new
  evaluations after the two bracket ends. A discontinuous output never meets the rule at a jump,
  so it ends in `FM-E014` rather than a false root (AC4).
- **Deltas:** delta = scenario − base and swing = high − low are exact decimal subtractions;
  relative delta is one decimal division at the engine's documented precision.
- **No floats anywhere.** `argmin` is not used: its `ArgminFloat` bound requires
  `num_traits::Float`, which `Decimal` does not implement.

## Test strategy
| Test | Source of expected values | Proves |
| --- | --- | --- |
| Golden `analysis.goal_seek/irr-via-npv.yaml` | `tvm.irr` result and `scipy.optimize.brentq` (xtol 1e-15) | AC1, AC5 |
| Golden `analysis.goal_seek/dcf-implied-discount-rate.yaml` | `scripts/reference_values.py` (decimal, 50 digits, bisection) and `brentq` | AC2 |
| Golden `analysis.sensitivity/wacc-g-5x5.yaml` | reference script; numpy-financial recomputation; hand-built spreadsheet data table | AC6, AC7 |
| Golden `analysis.scenarios/dcf-three-cases.yaml` | reference script | AC9 |
| Golden `analysis.tornado/dcf-four-drivers.yaml`, `npv-tie.yaml` | reference script; tie by construction | AC10 |
| Unit tests `solver.rs` | closed-form roots (linear, quadratic), step function | AC3, AC4 |
| Unit tests `pointer.rs` | RFC 6901 examples and the cases of AC11 | AC11, AC15 |
| Contract cases `tests/contracts/analysis.*.yaml` | constructed | AC12, AC13, AC16, AC18, AC19 |
| Property tests (proptest, already planned in M1) | `registry::run` on the overridden input | AC8, AC14 |
| Integration test `tests/analysis_budget.rs` | wall-clock ceiling | AC17 |

The scipy and numpy-financial checks are cross-checks run by `scripts/cross_check_analysis.py`;
their outputs are recorded in the golden file comments. They are not CI dependencies unless the
maintainer adds them under `docs/en/project/dependencies.md`. The golden runner currently
compares flat fields; tables need nested expectations, so T2 extends it to accept JSON Pointer
keys in `expect` (additive, existing cases unaffected).

## Documentation
- Methodology pages in `docs/en/methods/` for the four methods, with formula, conventions, an
  example on `dcf.fcff` and a short "Verified against" section.
- A concept page `docs/en/concepts/analysis.md`: pointers, overrides as strings, caps, order,
  per-cell errors, why analysis does not nest.
- `docs/en/reference/errors.md`: five codes. `methods.md` regenerated.
- Python helpers in `python/fairmark/analysis.py` (translate only).
- Release note fragment in `changes/`; Italian edition through `/translate`.

## Risks and alternatives
- **Error code collision.** Other specs in progress may take `FM-E013` and above first. Codes
  are assigned at implementation in merge order; the spec lists them as provisional.
- **Cost of discarded inner explains.** Each inner evaluation builds its explain, then the
  analysis keeps only one number. Accepted in v1 for simplicity; an `explain: false` internal
  flag is a later optimisation behind the same contract.
- **Parallel evaluation rejected for v1.** Results are order-independent, so parallelism can be
  added later; the explain order and a dependency-free core weigh more today.
- **Typed composition rejected.** Generic analysis over typed inputs would need one analysis
  type per inner method; the registry already validates every input through its schema.
- **criterion rejected for v1.** A new dev-dependency for a non-gating number; the ignored
  release-mode test records the target instead.
- **Integer variables.** A pointer to `periods` passes the decimal check (it is a JSON number)
  and the inner method then rejects the string with `FM-E001`. Documented as out of scope.

## Amendment A (issue #200) — Draft, written for review with the amendment

Status: Draft. This plan applies only once the maintainer approves Amendment A of the spec and
answers its open questions; it is written now so that the decisions can be judged with their
cost. It follows the recommended answers (A1 b, A2 a, A3 a, A4 a, A5 a, A6 a, A7).

### Design
- **One rewriting function.** `FairmarkError::under(prefix)` is today
  `map_pointers(|p| prefix + p)`. Add in `analysis/mod.rs` a value type
  `Written { pairs: Vec<(String, String)> }` (inner pointer, analysis field) with one method
  `locate(&self, inner: &str) -> String` (the pair's field on equality, `/base_input` + inner
  otherwise, `/base_input` for `""`). Every place that calls `under("/base_input")` or
  `nested("/base_input", ...)` calls the same function with the `Written` of its evaluation;
  `Written::none()` gives today's behaviour. `Warning::nested`, `NotComputed::nested` and
  `Check::nested` take `&dyn Fn(&str) -> String` instead of a prefix string (their callers are
  the four analyses only). No second path is kept beside it (AGENTS.md, maintainer decision of
  2026-12-16).
- **`Inner` takes the pairs.** `Inner::evaluate`, `Inner::evaluate_reported` and
  `Inner::check_input` gain a `&Written` argument. Each analysis builds it where it already
  writes the values (`with_values`, `pointer::write_decimal`): sensitivity per cell, scenarios
  per scenario, tornado per shock, goal seek per point (`/bracket/0` when x = low exactly,
  `/bracket/1` when x = high, `/bracket` otherwise; the brent closure knows x, low and high).
  `with_values` returns the input and its `Written`, so the pairs cannot drift from the values
  written.
- **Scope clause (R26).** `FairmarkError::map_message` already rewrites the text of `FM-E001`
  and `FM-E018` only. Add `FairmarkError::scoped(clause)`, which prefixes the message of every
  variant through `Detailed` (a new `Details::scope: Option<String>` read by `Display` and by
  `ErrorEntry::new`), and the fix when it is `Some`. The clause text is built once by
  `Written::clause(method_id)`. Warnings: `Warning::nested` prefixes `message`.
- **Canonical order (R25).** The analysis error leaves through `registry::dispatch`, which
  already applies `FairmarkError::canonical`; add the merge of identical entries to
  `canonical` (an entry equal on every field to the previous one is dropped), with a unit test.
- **Recorded error (R27).** `CompactErrorReport` gains `pointer: Option<String>`,
  `pointers: Vec<String>` and `reason: Option<Reason>`, each with a doc comment (units: JSON
  pointers from the root of the analysis input). `to_compact_report` fills them from
  `to_report().first`. The comment that explains the schema name `ErrorReport` stays.
- **FM-W001 fix (R28, #516).** `registry::base_input_reading_fix` prefixes the fix it returns
  with `<method> on base_input: `.

### Schema changes
- `analysis.goal_seek` and `analysis.tornado`: `VERSION` "4"; `uv run just generate` writes
  `v4.json` and `v4.output.json` and appends version 4 to `history.json` (`unreleased`).
  Structure identical to version 3; descriptions of `variable_pointer`, `bracket` and
  `variables[].low/high` state where an error of the evaluated method at that value points.
- `analysis.sensitivity` and `analysis.scenarios`: version 3, `v3.output.json` regenerated
  with the three new properties of `ErrorReport`; `history.json` gets the new `output_sha256`;
  `scripts/schema_snapshots.py` must classify it as additive (a test of the script covers a new
  property in a `$defs` object).
- Input schemas: descriptions only. Envelope and codes: unchanged.

### Numerical approach
None: no value is computed differently. The canonical text of a value in the clause uses
`num::text`, as the explain labels of the cells already do.

### Test strategy
- Golden cases of AC22 to AC25 and AC30, written from the spec, with the direct run of the
  inner method as the independent check of code and reason (`test-engineer`).
- Unit tests in `analysis/mod.rs`: `Written::locate` (equality, prefix, empty pointer, an
  object above a written value), `Written::clause` (order of pairs, canonical decimals).
- Property tests in `crates/fairmark-core/tests/` (AC29, AC31): random cells, scenarios,
  shocks and brackets on the golden inputs; every reported input pointer resolves in the
  request, and at a written value equals the refused decimal.
- Regression: every existing analysis golden case passes unchanged (AC32); Python tests that
  compare whole analysis messages are updated with the clause.

### Documentation
`docs/en/reference/errors.md` (introduction, `pointer` row, a short example with a tornado),
`docs/en/reference/warnings.md` ("Warnings inside an analysis"), the four methodology pages
(section on errors), `docs/en/concepts/analysis.md`, `docs/en/reference/migration.md`
(section "Analyses: where the errors of the evaluated method point"), ADR 0014 G5 (maintainer
decision line), SPEC-0012 R14 (one line), release note fragment and its Italian translation;
`/translate` for the Italian edition.

### Risks and alternatives
- **Message wording in other tests.** The clause changes every message of an inner error; tests
  that compare whole messages break by design. They are unit and Python tests, not golden
  cases, and are updated in the same pull request.
- **Saved results.** Sensitivity and scenarios results with failed entries no longer pass
  `fairmark verify` against the new engine (stated in the migration page).
- **Alternative rejected: a second field instead of rewriting `pointer`** (for example
  `inner_pointer` beside `pointer`). It keeps two locations for one error, which ADR 0014 G5
  avoids, and the stable `pointer` would still name the wrong field.
