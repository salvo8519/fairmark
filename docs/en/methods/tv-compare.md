# Terminal value, comparison of techniques (`tv.compare`)

Runs several terminal value techniques on one consistent set of inputs and returns each
terminal value at the horizon N with its implied assumptions, side by side. The conclusion of
a valuation often depends more on the technique than on any single input; this method shows by
how much. Consistency is by construction: the rate of the terminal phase, the growth cap and
the basis (enterprise or equity) are given once and apply to every technique.

## How it works

Each technique is written as `{"<method id>": {terms}}`, where the terms are the inputs of
that method without `rate` and `growth_cap`:

| Technique | Terms | Shared inputs used |
| --- | --- | --- |
| [`tv.gordon`](tv-gordon.md) | `growth`, `next_flow` or `last_flow` | rate, growth cap |
| [`tv.value_driver`](tv-value-driver.md) | `nopat_next`, `growth`, `ronic` | rate, growth cap |
| [`tv.h_model`](tv-h-model.md) | `last_flow`, `short_term_growth`, `long_term_growth`, `half_life` | rate, growth cap |
| [`tv.exit_multiple`](tv-exit-multiple.md) | `multiple`, `metric`, `metric_value`, optional `next_flow` | rate and growth cap when `next_flow` is given; the metric must be on the declared basis |
| [`tv.limited_horizon`](tv-limited-horizon.md) | `flow`, `periods`, optional `growth`, `residual_value` | rate, growth cap |
| [`tv.normalised_income`](tv-normalised-income.md) | `income`, `capitalisation_rate`, `basis`, optional `growth` | growth cap; the capitalisation rate stays its own; `basis` must match the declared basis |
| [`tv.liquidation`](tv-liquidation.md) | `assets`, `liabilities`, `liquidation_costs`, `tax_on_gains`, `basis` | none; `basis` must match the declared basis |

Each technique is computed by its own method, so a row of the comparison equals the result of
that method run alone. Steps and conventions of each technique appear in `explain`, prefixed
with its position and id, for example `[1] tv.gordon: Terminal value at N`. The first technique
that fails returns its error; there are no partial results. A technique entry must have
exactly one key, the method id. An entry with two keys or more of the techniques is one error,
`length` at the entry, whose message lists the keys in alphabetical order; nothing within the
entry is reported, and a key that is not a technique is reported apart, at the key. An empty
entry or a key repeated within one entry is refused too. When the shared rate is refused (by a
technique that checks its range), no technique compares its growth with it (ADR 0014 G5,
maintainer decision of 2026-11-17).

A technique whose terminal value exceeds the decimal range, about 7.9 × 10^28, is reported as
inside `dcf.fcff` (`FM-E008`, SPEC-0015 decision D27): `reason` `range`, the limit in
`expected` and a `fix` that names every field in `pointers`. The fields are the shared `/rate`
first when the technique uses it, then the fields the technique names in its own report, moved
under its entry (for example `/techniques/1/tv.limited_horizon/periods`), or else the entry of
the technique itself (for example `/techniques/0/tv.gordon`).

Method version: 5. Version 5 computes the techniques at their versions of the same change
(`tv.gordon`, `tv.h_model`, `tv.value_driver`, `tv.normalised_income` and `tv.liquidation` 3), each
exactly and rounded once (issue #561; see the [migration
guide](../reference/migration.md#every-shown-value-exact-and-rounded-once)). Version 4 runs
`tv.limited_horizon` version 3, whose outputs are each one expression of the inputs computed exactly
and rounded once, its residual value divided by its compounding factor: the row of
`tv.limited_horizon` can move in its last digits, the rows of the other techniques are unchanged.
Version 3 changes the contract, not the numbers: `null` is read as not given, decimal strings follow
the number grammar published in the input schema and it marks the amount fields with
`x-fairmark-unit`. See the [migration from 0.1.0-alpha.1](../reference/migration.md). Version 2
refuses a key repeated within one technique entry (`{"tv.gordon": {...}, "tv.gordon": {...}}`) with
`FM-E001`; version 1 accepted it and used its last value. Results for every other input are
unchanged.

Each row records `method_version`, the version of the technique that produced it. A numerical
change in any `tv.*` method therefore requires a new version of `tv.compare` as well; a test
pins the technique versions together with the version of `tv.compare`.

`tv.normalised_income` and `tv.liquidation` declare their own `basis`, checked against the
basis of the comparison like the exit multiples (`FM-E019` when they differ). Inside the
comparison, `tv.normalised_income` keeps its own capitalisation rate, which is not the shared
discount rate; `explain.conventions` states it. An exit multiple without `next_flow` has
no implied growth, so it is not checked against the growth cap; `explain.conventions` states
it when it applies.

## Example

```python
from decimal import Decimal

import fairmark as fm

r = fm.tv.compare(
    "0.10",
    "enterprise",
    [
        {"tv.gordon": {"growth": "0.02", "last_flow": 100}},
        {"tv.value_driver": {"nopat_next": 150, "growth": "0.02", "ronic": "0.12"}},
        {"tv.exit_multiple": {"multiple": "7.5", "metric": "ebitda", "metric_value": 180,
                              "next_flow": 95}},
    ],
    growth_cap="0.03",
)
values = [row["terminal_value"] for row in r.results]
assert r.results[0]["method_version"] == "3"
assert values[0] == Decimal("1275")
assert values[2] == Decimal("1350")
assert round(r.results[2]["output"]["implied_growth"], 6) == Decimal("0.029630")

try:  # P/E is an equity measure: never mixed into an enterprise comparison
    fm.tv.compare("0.10", "enterprise", [
        {"tv.exit_multiple": {"multiple": 12, "metric": "earnings", "metric_value": 50}},
    ])
except fm.FairmarkError as err:
    assert err.code == "FM-E019"
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `rate` | Discount rate of the terminal phase, decimal fraction per period, shared | required |
| `basis` | `enterprise` or `equity`, shared by every terminal value compared | required |
| `growth_cap` | Upper bound for the perpetual growth, decimal fraction per period, shared | none, reported as absent |
| `techniques` | List of `{"<method id>": {terms}}`, at least one; a technique may appear more than once | required |

A default applied to a field not given is listed in `meta.defaults_applied` and reported
first in `explain.conventions` (see [audit trail](../concepts/audit-trail.md)).

## Outputs

| Field | Meaning |
| --- | --- |
| `basis` | The declared basis |
| `results` | One row per technique, in the order requested: `method`, `method_version`, `terminal_value` and `output`, the technique's own output with its implied assumptions |

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Basis | enterprise or equity, declared once | none: must be given |
| Rate | one rate for every technique that discounts; the capitalisation rate of `tv.normalised_income` is its own | none: must be given |
| Growth cap | one value for every growth-based technique, or none | none, reported as absent |
| Closed formulas and totals | each computed exactly from the values its step writes and rounded once, half to even (issue #561) | fixed |

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | The list of techniques is empty, an entry is empty, has more than one distinct key (`length` at the entry, for example `/techniques/0`) or repeats a key, a technique id is unknown, or a field is missing or unknown; the message names the field by its JSON pointer, for example `/techniques/1/tv.gordon/next_flow`, `/techniques/0/tv.gordo` for an unknown id, or ``invalid input at `/techniques/0`: duplicate key `tv.gordon`; keep one`` |
| `FM-E019` | An exit multiple, a normalised income or a liquidation is on the other basis than the one declared |
| Any code of a technique | The first technique that fails returns its own error (for example `FM-E004`, `FM-E018`) |

## Accuracy

Each row has the accuracy of its method; the comparison adds no arithmetic.

## Verified against

- `tests/golden/tv.compare/`: seven techniques on one rate, basis and cap, each expected value
  computed on its own by an independent 50-digit script (`scripts/reference_tv.py`).
- A Python test checks that each row equals the method run alone.
