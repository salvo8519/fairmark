# Covenant tests (`ratios.covenants`)

Answers the question "does the company respect its covenants?". Tests a list of financial
covenants, each on the numerator and the denominator that the loan agreement defines, against
a threshold at a test date, and returns for each covenant an explicit outcome (`passed`,
`breached` or `not_tested` with a code and the reason), the tested value and the headroom.

The method does not compute the standard ratios of the other groups: a covenant is tested on
the agreement's own definitions (for example "consolidated EBITDA for the 12 months ending on
the test date, before non-recurring items"), which often differ from the reported figures. The
analyst computes the amounts under those definitions and gives them with the words of the
agreement; Fairmark echoes both in the audit trail.

Fairmark never decides what the loan agreement decides. Where agreements differ, the clause is
an explicit input with no default: the outcome when the denominator is zero or negative
(`if_denominator_not_positive`) and the rounding of the tested value (`rounding`). Every
outcome therefore traces back to a clause of the agreement.

Method version: 5. Version 5 fixes the findings of the promotion review and audit: every
`null` value, unrounded value, headroom and relative headroom is listed in
`diagnostics.not_computed` with its reason (`not_defined` for a covenant decided by its rule,
`out_of_range` on an overflow, `not_representable` for a rounded value the decimal type cannot
hold exactly); a relative headroom beyond the decimal range is `out_of_range`; the headroom
follows the totals rule; a rounding with too many decimal places has a fix. See the
[migration notes](../reference/migration.md#ratio-methods-ready-for-promotion).

## Covenant tests and analytical ratios

A covenant test can give a different number from the analytical ratio of the same name in
[`ratios.debt_service`](ratios-debt-service.md), and both are correct for their purpose. The
analytical ratio uses the reported aggregates under the conventions the analyst chooses
(balances, EBITDA and interest definitions). The covenant uses the definitions written in the
loan agreement, which commonly adjust EBITDA (non-recurring items, pro forma effect of
acquisitions and disposals), include or exclude items of debt (leases, shareholder loans),
cap the cash that may be netted, and fix the test period (often the 12 months ending on the
test date). The lender reads compliance only from the agreement's definitions, so the covenant
test never substitutes the analytical ratio for them.

## Formula

$$
\text{tested value} = \frac{\text{numerator}}{\text{denominator}}
\quad\text{(rounded as the agreement states, when rounding is given)}
$$

$$
\text{headroom} =
\begin{cases}
\text{threshold} - \text{rounded tested value} & \text{maximum (at\_most, less\_than)} \\
\text{rounded tested value} - \text{threshold} & \text{minimum (at\_least, greater\_than)}
\end{cases}
\qquad
\text{relative headroom} = \frac{\text{headroom}}{\text{threshold}}
$$

The rounded tested value is the tested value as shown: rounded as the agreement states when
`rounding` is given, otherwise to the precision of the decimal type. The headroom is positive
on the compliant side of the threshold and negative on the breach
side, whatever the direction of the covenant. At the threshold it is zero: an inclusive operator
(`at_most`, `at_least`) passes and a strict one (`less_than`, `greater_than`) breaches.

**Precision.** The outcome is decided exactly. Without `rounding`, it is the sign of
numerator − threshold × denominator, computed exactly in integer arithmetic (the denominator is
positive at that point), so a tested value that rounds to the threshold in the decimal type is
still classified on its exact value. The tested value is shown to the precision of the decimal
type (up to 28 decimal places within its 96-bit mantissa), computed exactly and rounded once,
half to even, not rounded to the decimals of the agreement. The headroom follows the totals
rule ([SPEC-0001 Decision 34](../concepts/determinism.md)): it is the exact difference of the
tested value as shown and the threshold, rounded once, so it can differ in its last digits
from the exact distance of the quotient from the threshold. For example 10000000000 / 3 is
shown as 3333333333.3333333333333333333 (29 significant digits); at least 3333333333, the
headroom is 0.3333333333333333333, not 0.333… to 28 decimal places. The relative headroom is
the exact quotient of that headroom and the threshold, rounded once. With `rounding`, the
tested value is
rounded as the agreement states, computed from the exact quotient (no intermediate rounding),
and the outcome is the exact comparison of that rounded value with the threshold; `value` is
the rounded value and `value_unrounded` the value before rounding. When the displayed headroom
is exactly 0 (the tested value as shown minus the threshold) or shows the other sign while the
exact comparison decides otherwise, a convention and an explain note say so: "displayed
headroom is exactly 0: it is the difference of the tested value as shown and the threshold,
and the tested value is shown at the precision of the decimal type; the exact comparison
decides breached".

**Zero or negative denominator.** The tested value is not computed: value and headroom are null
and the outcome is the one stated by `if_denominator_not_positive` (`breached`, `passed` or
`not_tested`), and `outcome_basis` is `if_denominator_not_positive`, so an agent can tell an
outcome set by the agreement's rule from one decided on a tested value (`tested_value`). With
`not_tested` the code is `denominator_not_positive` and the reason says
whether the denominator is zero or negative.

Note: `headroom_relative` is headroom / threshold. For a maximum covenant with a positive
tested value it is also the fraction by which the denominator can fall, the numerator
unchanged, before the covenant is breached. For a minimum covenant the fraction by which the
numerator can fall, the denominator unchanged, is headroom / value (for example a minimum
interest cover of 4 tested at 5: headroom 1, the numerator can fall by 1 / 5 = 20%, while
headroom / threshold is 25%). Fairmark does not return headroom / value as a separate field;
it follows from `headroom` and `value`.

## Example

```python
from decimal import Decimal

import fairmark as fm

ltm = "for the 12 months ending on the test date"
r = fm.ratios.covenants(
    covenants=[
        {
            "name": "net leverage",
            "test_date": "2026-12-31",
            "numerator": {"definition": "consolidated net financial debt", "amount": 1900},
            "denominator": {"definition": f"consolidated EBITDA {ltm}", "amount": 600},
            "operator": "at_most",
            "threshold": "3.5",
            "if_denominator_not_positive": "breached",
        },
        {
            "name": "interest cover",
            "test_date": "2026-12-31",
            "numerator": {"definition": f"consolidated EBITDA {ltm}", "amount": 600},
            "denominator": {"definition": f"net finance charges {ltm}", "amount": 175},
            "operator": "at_least",
            "threshold": "4",
            "if_denominator_not_positive": "passed",
        },
        {
            "name": "debt service cover",
            "test_date": "2026-12-31",
            "numerator": {"definition": f"cash flow available for debt service {ltm}", "amount": 700},
            "denominator": {"definition": f"debt service {ltm}", "amount": 0},
            "operator": "at_least",
            "threshold": "1.2",
            "if_denominator_not_positive": "not_tested",
        },
        {
            "name": "senior leverage",
            "test_date": "2026-12-31",
            "numerator": {"definition": "senior net financial debt", "amount": 3504},
            "denominator": {"definition": f"consolidated EBITDA {ltm}", "amount": 1000},
            "operator": "at_most",
            "threshold": "3.50",
            "if_denominator_not_positive": "breached",
            "rounding": {"decimal_places": 2, "mode": "half_up"},
        },
    ]
)
leverage, cover, dscr, senior = r.covenants
assert leverage["outcome"] == "passed"  # 1900 / 600 = 3.1666... <= 3.5
assert abs(leverage["headroom"] - Decimal("0.3333333333")) < Decimal("1e-10")
assert cover["outcome"] == "breached"  # 600 / 175 = 3.4285... < 4
assert cover["headroom"] < 0  # negative: on the breach side
assert dscr["outcome"] == "not_tested"  # zero debt service, as the agreement states
assert dscr["not_tested_code"] == "denominator_not_positive"
assert dscr["outcome_basis"] == "if_denominator_not_positive"
assert leverage["outcome_basis"] == "tested_value"
assert dscr["not_tested_reason"].startswith("denominator is zero")
# 3.504 rounds to 3.50 under the agreement, which passes at most 3.50
assert senior["outcome"] == "passed"
assert senior["value_unrounded"] == Decimal("3.504")
assert r.summary == {"passed": 2, "breached": 1, "not_tested": 1}
```

## Inputs

| Field | Meaning | Default |
| --- | --- | --- |
| `covenants` | List of covenants, at least one; each is tested on its own and the results keep the order | required |
| `covenants[].name` | Name of the covenant as in the loan agreement, not blank | required |
| `covenants[].test_date` | Test date, `YYYY-MM-DD`; the amounts refer to the period ending on it | required |
| `covenants[].numerator` | `definition` (the words of the agreement, not blank) and `amount` (currency units) | `definition` required; `amount` optional (see Partial input) |
| `covenants[].denominator` | Same as `numerator` | `definition` required; `amount` optional |
| `covenants[].operator` | `at_most` (≤), `less_than` (<), `at_least` (≥) or `greater_than` (>) | required, no default |
| `covenants[].threshold` | In the unit of the ratio: a multiple (`3.5`) or a decimal fraction (`0.30` for 30%) | required |
| `covenants[].if_denominator_not_positive` | Outcome when the denominator is zero or negative, as the agreement states: `breached`, `passed` or `not_tested` | required, no default |
| `covenants[].rounding` | Rounding of the tested value before the comparison, as the agreement states: `decimal_places` (0 to 6) and `mode` (`half_up`: halves away from zero; `half_even`: halves to the even digit), both required | optional: no rounding |

## Outputs

| Field | Meaning |
| --- | --- |
| `covenants` | One result per covenant, in the order of the input |
| `covenants[].name`, `test_date`, `operator`, `threshold` | Echoed from the input |
| `covenants[].outcome` | `passed`, `breached` or `not_tested`, decided exactly |
| `covenants[].outcome_basis` | What decided the outcome: `tested_value`, or `if_denominator_not_positive` when the denominator is zero or negative and the input rule applies; null when the covenant is not tested because a value does not fit the decimal type (`overflow` or `not_representable`) |
| `covenants[].value` | The value compared with the threshold: numerator / denominator to the precision of the decimal type (up to 28 decimal places within its 96-bit mantissa), or rounded as `rounding` states; null when the denominator is not positive or the covenant is not tested, and then listed in `diagnostics.not_computed` |
| `covenants[].value_unrounded` | With `rounding`: numerator / denominator before the rounding, to the precision of the decimal type; also returned when the covenant is not tested with `not_representable`, because the quotient fits; null without `rounding`, and, with `rounding`, when the quotient is not computed (then listed in `diagnostics.not_computed`) |
| `covenants[].headroom` | Distance of `value`, as shown, from the threshold in the unit of the ratio, positive on the compliant side: the exact difference rounded once (the totals rule); null when `value` is null or the headroom exceeds the decimal range, and then listed in `diagnostics.not_computed` |
| `covenants[].headroom_relative` | `{"value": ...}`: headroom / threshold; null when not defined or beyond the decimal range, with the reason in `diagnostics.not_computed`, decimal fraction, same sign as the headroom |
| `covenants[].not_tested_code` | `denominator_not_positive`, `overflow` (the tested value or the headroom exceeds the range of the decimal type), `not_representable` (the tested value rounded as the agreement states is not exactly representable in the decimal type, 28 to 29 significant digits) or `missing_input`; null when the outcome is `passed` or `breached` |
| `covenants[].not_tested_reason` | Why the covenant was not tested, in words; null when the outcome is `passed` or `breached` |
| `summary` | `passed`, `breached`, `not_tested`: how many covenants have each outcome |
| `diagnostics.not_computed` | In the envelope, not in `value` (SPEC-0012): every `null` output of a covenant, `value`, `value_unrounded` (with `rounding`), `headroom` and `headroom_relative`. A covenant not tested because an amount is missing: `missing_input`, the amounts it lacks in `missing_any_of`. A covenant decided by `if_denominator_not_positive`, or not tested on it: `value` and `headroom` (and `value_unrounded`) `not_defined` with the reason of the denominator, `headroom_relative` `not_defined` ("no tested value: ..."). A covenant not tested with `overflow` (a value beyond the decimal range): `value`, `value_unrounded` (with `rounding`), `headroom` and `headroom_relative` `out_of_range`, with the two amounts in `inputs_to_change_pointers`, and the threshold too for the headroom and the relative headroom, and for every output when the headroom is what exceeds the range. A covenant not tested with `not_representable` (the tested value rounded as the agreement states is not exactly representable in the decimal type, 28 to 29 significant digits): `value`, `headroom` and `headroom_relative` `not_representable`, with no input to change and a reason without a magnitude; `value_unrounded` is returned and not listed. A tested covenant whose relative headroom is not defined (threshold zero or negative): `not_defined`; beyond the decimal range: `out_of_range`. `pointer` from the envelope root (`/value/covenants/0/value`); ordered by pointer; empty otherwise |

## Partial input

The amounts are optional (version 2, SPEC-0007 R11). A covenant whose denominator amount is not
given, or whose denominator is positive and numerator amount is not given, is not tested with
`not_tested_code` `missing_input`, never breached, and its outputs are listed in
`diagnostics.not_computed`. A denominator given zero or negative gives the outcome of
`if_denominator_not_positive` whatever the numerator, also when the numerator amount is not
given, since the agreement decides that case without it: the covenant is decided, not listed.
A missing amount is never taken as zero. The floor: at least one covenant must be testable or
decided by its rule; otherwise the input is refused with `FM-E027`, whose message lists the
amounts that would lift it.

```python
r = fm.ratios.covenants(covenants=[
    {"name": "net leverage", "test_date": "2026-12-31",
     "numerator": {"definition": "net debt"},
     "denominator": {"definition": "EBITDA, last 12 months", "amount": 1000},
     "operator": "at_most", "threshold": "3.5",
     "if_denominator_not_positive": "breached"},
    {"name": "interest cover", "test_date": "2026-12-31",
     "numerator": {"definition": "EBITDA, last 12 months", "amount": 1000},
     "denominator": {"definition": "net finance charges", "amount": 200},
     "operator": "at_least", "threshold": "4",
     "if_denominator_not_positive": "breached"}])
c = r.covenants[0]
assert (c["outcome"], c["not_tested_code"]) == ("not_tested", "missing_input")
assert r.not_computed[0]["missing_any_of"] == [["/covenants/0/numerator/amount"]]
assert r.covenants[1]["outcome"] == "passed"  # 1000 / 200 = 5, at least 4
# With the first covenant alone the input would be below the floor (FM-E027).
```

## Conventions (explicit, reported in `explain.conventions`)

| Convention | Options | Default |
| --- | --- | --- |
| Definitions | numerator and denominator as defined by the loan agreement, given as amounts; no standard ratio is substituted | fixed |
| Test date | the amounts refer to the period ending on the test date | fixed |
| Operator | `at_most`, `less_than`, `at_least`, `greater_than`, stated per covenant | required |
| Denominator zero or negative | `breached`, `passed` or `not_tested`, stated per covenant; value and headroom null | required |
| Rounding | none, or `decimal_places` 0 to 6 with `half_up` or `half_even`, stated per covenant | none |
| Precision | the outcome is decided exactly: on the exact tested value, or on the value rounded as the agreement states when rounding is given; the tested value is shown to the precision of the decimal type (up to 28 decimal places within its 96-bit mantissa), and rounded to the decimals of the agreement only when rounding is given; the headroom is the exact difference of the tested value as shown and the threshold, rounded once (the totals rule) | fixed |
| Negative numerator | compared as computed | fixed |
| Headroom sign | positive on the compliant side, negative on the breach side | fixed |
| Relative headroom | headroom / threshold; not defined when the threshold is zero or negative, or when there is no tested value; beyond the decimal range: `null`, listed `out_of_range` | fixed |
| Overflow | the value or the headroom exceeds the range of the decimal type: not tested (`overflow`), never breached, and the other covenants are tested | fixed |
| Not representable | the tested value rounded as the agreement states is not exactly representable in the decimal type (28 to 29 significant digits), whatever its magnitude: not tested (`not_representable`), never breached, and the other covenants are tested | fixed |
| Missing amount | not tested (`missing_input`), never breached, unless a denominator given zero or negative decides by its rule; listed in `diagnostics.not_computed` | fixed |

Covenants are numbered from 1 in the audit trail. Each covenant adds its own test rule
("covenant 1, net leverage (2026-12-31): passes when the tested value ≤ 3.5 (maximum,
inclusive)"), its rule for a denominator that is not positive and its rounding rule, both
marked as coming from the input, a verdict step ("breached (600 / 175 at_least 4 is false,
decided exactly)"), the unrounded and rounded value when `rounding` is given and, when the
covenant is not tested, the reason; the three counts of the summary are steps too. A negative
numerator is compared as computed: a net cash position gives a negative leverage, which passes
a maximum; a negative EBITDA gives a negative cover, which breaches a minimum.

## Not covered

- Covenants on a single amount (minimum net worth, maximum capital expenditure) have no
  denominator and are not tested by this method; see the [roadmap](../project/roadmap.md).
- Equity cures are not modelled in this method version.
- Step-down schedules are expressed as one covenant per test date, each with its own threshold.
- The relative headroom on a negative threshold is not defined.

## Errors

| Code | When |
| --- | --- |
| `FM-E001` | `covenants` is empty; a blank `name` or `definition`; `rounding.decimal_places` above 6 (the fix asks for 0 to 6); a missing or unknown field (including `operator`, `if_denominator_not_positive`, or `rounding.mode` when `rounding` is given), or an unknown value |
| `FM-E027` | Below the minimum input: no covenant can be tested or decided by its rule, because each lacks an amount; the message lists the alternative sets of amounts (any one is enough) |
| `FM-E009` | A `test_date` that is not a valid `YYYY-MM-DD` date |

## Accuracy

The outcome is exact: without rounding it compares numerator and threshold × denominator as
integers; with rounding the rounded value is computed exactly from the quotient of the two
amounts and compared with the threshold. The tested value and the relative headroom are each
one exact quotient and the headroom one exact difference of the values shown, each rounded
once to the precision of the decimal type: up to 28 decimal places, fewer when the integer
part leaves less room in the 96-bit mantissa, ties to the even digit.

## Verified against

- Golden cases in `tests/golden/ratios.covenants/`, whose expected values come from
  `scripts/reference_ratios.py` (Python fractions for the outcome and the rounding, decimal at
  50 digits for the printed values): a covenant set with one breach and the headroom of the
  others, a zero and a negative denominator under each value of `if_denominator_not_positive`,
  3.504 tested at most 3.50 with and without rounding to 2 decimals, `half_up` against
  `half_even` on a half, both operators of each direction at the threshold, negative
  numerators and non-positive thresholds; a constructed case for overflow. Confirmed by the
  independent reference of the promotion audit of 2026-12-24.
- A golden case of the amendment of 2026-12-24, derived by hand in the file
  (`overflow-listed`): the null outputs of an overflow and of a covenant decided by its rule.
- A golden case with missing amounts (`missing-amounts`) and a seeded random comparison on
  partial inputs, against `scripts/reference_ratios_partial.py`.
- Unit tests on values that round to the threshold in the decimal type, for example
  3.0000000000000000000000000001 / 3 tested at most 1, which is breached, and on a quotient
  whose rounding in the decimal type would round the wrong way at 2 decimals.
