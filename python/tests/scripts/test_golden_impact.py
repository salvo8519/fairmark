"""scripts/golden_impact.py: the pure functions of the SPEC-0015 golden impact (task T1)."""

from __future__ import annotations

from decimal import Decimal
from typing import Any

from conftest import load_script

gi = load_script("golden_impact")

NAME = "tests/golden/tvm.npv/five-flows.yaml"
CASE: dict[str, Any] = {
    "method": "tvm.npv",
    "input": {},
    "expect": {"npv": "10.005", "/present_values/1": "2.5", "solver": "newton"},
    "tolerance": "0.001",
}


def snapshot(**value: str) -> dict[str, Any]:
    return {
        "value": value,
        "warnings": [],
        "not_computed": [],
        "checks": [],
        "defaults_applied": [],
    }


def test_the_scope_is_the_version_table_the_added_callers_and_the_analyses() -> None:
    assert gi.in_scope("tests/golden/tv.limited_horizon/horizon-600-near-perpetuity.yaml")
    assert gi.in_scope("tests/golden/loans.number_of_instalments/level.yaml")
    assert gi.in_scope("tests/golden/analysis.tornado/any.yaml")
    assert not gi.in_scope("tests/golden/coc.wacc/any.yaml")


def test_units_of_the_last_place_use_the_longer_text() -> None:
    assert gi.units_of_last_place("1.000", "1.003") == 3
    assert gi.units_of_last_place("1.25", "1.2491") == -9
    assert gi.units_of_last_place("100", "98") == -2


def test_asserted_reads_fields_and_pointers_and_skips_text() -> None:
    assert gi.asserted(CASE) == {"/npv": "10.005", "/present_values/1": "2.5"}


def test_a_value_that_moves_inside_the_tolerance_is_measured_and_does_not_stop() -> None:
    found = gi.file_impact(
        NAME, CASE, snapshot(**{"/npv": "10.0050"}), snapshot(**{"/npv": "10.0058"})
    )
    assert found.outcome == gi.INSIDE and found.outcome not in gi.STOP
    (moved,) = found.moved
    assert (moved.units, moved.within) == (8, True)
    assert (moved.distance_old, moved.distance_new) == (Decimal("0"), Decimal("0.0008"))


def test_a_value_that_leaves_the_tolerance_stops() -> None:
    found = gi.file_impact(
        NAME, CASE, snapshot(**{"/npv": "10.005"}), snapshot(**{"/npv": "10.007"})
    )
    assert found.outcome == gi.OUTSIDE and found.outcome in gi.STOP


def test_a_moved_value_the_file_does_not_assert_is_reported_apart() -> None:
    found = gi.file_impact(NAME, CASE, snapshot(**{"/other": "1.0"}), snapshot(**{"/other": "1.1"}))
    assert found.outcome == gi.UNASSERTED and found.moved[0].within is None


def test_a_changed_error_or_diagnostic_or_leaf_stops() -> None:
    error = {"error": {"code": "FM-E003", "errors": ["FM-E003 /rate range"]}}
    other = {"error": {"code": "FM-E008", "errors": ["FM-E008 /rate range"]}}
    assert gi.file_impact(NAME, {"expect_error": "FM-E003"}, error, other).outcome == gi.CHANGED
    warned = snapshot(**{"/npv": "10.005"}) | {"warnings": ["FM-W001 /rate"]}
    assert gi.file_impact(NAME, CASE, snapshot(**{"/npv": "10.005"}), warned).outcome == gi.CHANGED
    gone = gi.file_impact(
        NAME, CASE, snapshot(**{"/npv": "10.005", "/x": "1"}), snapshot(**{"/npv": "10.005"})
    )
    assert gone.outcome == gi.CHANGED and gone.other == ["value /x: 1 -> None"]


def test_trailing_zeros_alone_are_reported_as_the_same_number() -> None:
    found = gi.file_impact(
        NAME, CASE, snapshot(**{"/npv": "10.0050"}), snapshot(**{"/npv": "10.005"})
    )
    assert found.outcome == gi.REWRITTEN and found.moved[0].units == 0
    assert found.outcome not in gi.STOP


def test_identical_and_new_files() -> None:
    same = snapshot(**{"/npv": "10.005"})
    assert gi.file_impact(NAME, CASE, same, same).outcome == gi.IDENTICAL
    assert gi.file_impact(NAME, CASE, None, same).outcome == gi.NEW


def test_the_report_lists_the_file_its_tolerance_and_the_moved_digits() -> None:
    found = [
        gi.file_impact(NAME, CASE, snapshot(**{"/npv": "10.0050"}), snapshot(**{"/npv": "10.0058"}))
    ]
    text = gi.render(found)
    assert "| `five-flows.yaml` | 0.001 | moved inside the tolerance | 1 |" in text
    assert "| `tvm.npv/five-flows.yaml` | `/npv` | `10.0050` | `10.0058` | +8 |" in text
    assert "## Differences that stop the work (gate G1)\n\nNone." in text


def test_the_hand_written_record_is_kept() -> None:
    assert gi.kept_record("# t\n\ngenerated\n\n## Measurement record\n\nkept\n").endswith("kept\n")
    assert gi.kept_record("").startswith(gi.RECORD)


def test_the_record_starts_at_its_heading_not_where_the_introduction_names_it() -> None:
    """The generated introduction names the heading; cutting there would drop the tables or,
    on the next run, keep them twice."""
    found = [gi.file_impact(NAME, CASE, None, snapshot(**{"/npv": "10.005"}))]
    first = gi.render(found) + "\n" + gi.kept_record("")
    assert gi.kept_record(first) == f"{gi.RECORD}\n\nNot written yet.\n"
    written = first.replace("Not written yet.", "By hand.")
    again = gi.render(found) + "\n" + gi.kept_record(written)
    assert again == written and again.count("## Files run") == 1
