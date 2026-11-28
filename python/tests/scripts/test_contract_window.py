"""scripts/contract_window.py: the pure functions of the SPEC-0014 inventory (task T1)."""

from __future__ import annotations

from pathlib import Path
from typing import Any

from conftest import load_script

cw = load_script("contract_window")

DECIMAL = {"type": ["string", "number"], "pattern": cw.DECIMAL_NOW}
SCHEMA = {
    "title": "ToyInput",
    "type": "object",
    "required": ["principal"],
    "properties": {
        "principal": {**DECIMAL, "description": "Amount borrowed, in currency units."},
        "rate": {
            "type": ["string", "number", "null"],
            "pattern": cw.DECIMAL_NOW,
            "description": "Annual rate, decimal fraction.",
        },
        "flows": {"type": "array", "items": DECIMAL, "description": "Cash flows."},
        "line": {"anyOf": [{"$ref": "#/$defs/Line"}, {"type": "null"}], "default": None},
        "timing": {"type": "string", "default": "end_of_period"},
    },
    "$defs": {
        "Line": {
            "type": "object",
            "properties": {
                "amounts": {
                    "type": "array",
                    "items": {"type": ["string", "number", "null"], "pattern": cw.DECIMAL_NOW},
                    "description": "Amounts in currency units, or null where it does not apply.",
                },
            },
        }
    },
}


def by_path() -> dict[str, Any]:
    return {f.path: f for f in cw.input_fields(SCHEMA)}


def test_fields_follow_references_arrays_and_nullable_branches() -> None:
    fields = by_path()
    assert set(fields) == {"/principal", "/rate", "/flows", "/line", "/timing", "/line/amounts"}
    principal, rate, flows = fields["/principal"], fields["/rate"], fields["/flows"]
    assert (principal.required, principal.nullable, principal.decimal) == (
        True,
        False,
        "/principal",
    )
    assert (rate.required, rate.nullable) == (False, True)
    assert flows.decimal == "/flows/*"
    line, amounts = fields["/line"], fields["/line/amounts"]
    assert (line.nullable, line.default, line.decimal) == (True, "null", None)
    assert (amounts.owner, amounts.items_nullable, amounts.decimal) == (
        "Line",
        True,
        "/line/amounts/*",
    )
    assert fields["/timing"].nullable is False


def test_unit_classification() -> None:
    assert cw.unit_of("Amount borrowed, in currency units.") == ("amount", "currency units")
    assert cw.unit_of("Annual rate, decimal fractions.")[0] == "not an amount"
    assert cw.unit_of("Levered beta, dimensionless.")[0] == "not an amount"
    assert cw.unit_of("The multiple, greater than 0.")[0] == "not an amount"
    assert cw.unit_of("Cash flows.") == ("uncertain", "no unit stated")
    assert cw.unit_of("High value of the input, in its units.")[0] == "uncertain"
    mixed = cw.unit_of("Flow, in currency units, a multiple (3x) or a decimal fraction.")
    assert mixed[0] == "uncertain"


def test_thousands_group_and_local_strings() -> None:
    assert cw.THOUSANDS_GROUP.match("12.500")
    assert cw.THOUSANDS_GROUP.match("-1.000")
    assert not cw.THOUSANDS_GROUP.match("0.095")
    assert not cw.THOUSANDS_GROUP.match("1.15")
    assert not cw.THOUSANDS_GROUP.match("1250.000")
    assert cw.LOOKS_LOCAL.match("1.000,5")
    assert cw.LOOKS_LOCAL.match("1.000.000")
    assert not cw.LOOKS_LOCAL.match("1000.5")


def test_pointers_and_leaves() -> None:
    assert cw.normalise("/stages/0/flows/12") == "/stages/*/flows/*"
    assert cw.normalise("/terminal/tv.gordon/growth") == "/terminal/tv.gordon/growth"
    data = {"a/b": [None, {"x": "1"}]}
    assert list(cw.leaves(data)) == [("/a~1b/0", None), ("/a~1b/1/x", "1")]
    assert cw._edited(data, "/a~1b/1/x", remove=True) == {"a/b": [None, {}]}
    assert cw._edited(data, "/a~1b/1/x", remove=False) == {"a/b": [None, {"x": None}]}


def test_flat_adjustments_drop_null_years_and_keep_lease_fields() -> None:
    data = {
        "adjustments": [
            {"kind": "dividends_declared", "amounts": [None, "10"]},
            {"kind": "lease", "amounts": [{"payments": "5"}]},
            {"kind": "debt_like_provision", "amounts": ["7", "8"], "interest_cost": ["1", None]},
        ]
    }
    assert cw.flat_adjustments(data) == {
        "/adjustments/0/amounts/1": "/adjustments/0/amount",
        "/adjustments/1/amounts/0": "/adjustments/1",
        "/adjustments/2/amounts/0": "/adjustments/2/amount",
        "/adjustments/2/interest_cost/0": "/adjustments/2/interest_cost",
        "/adjustments/2/amounts/1": "/adjustments/3/amount",
    }


def test_statements_findings() -> None:
    undated = {"years": [{"date": "2023-12-31"}, {"label": "2024"}]}
    assert cw.statements_findings(undated) == {"statements-undated-years": ["/years/1: no date"]}
    newest_first = {"years": [{"date": "2024-12-31"}, {"date": "2023-12-31"}]}
    assert "statements-year-order" in cw.statements_findings(newest_first)
    assert cw.statements_findings({"years": [{"label": "single"}]}) == {}


def test_differences_name_every_change() -> None:
    before = {"files": {"a": {"value": {"/x": "1"}, "warnings": ["FM-W001 /y"]}, "b": {}}}
    after = {"files": {"a": {"value": {"/x": "2"}, "warnings": ["FM-W018 /y"]}, "c": {}}}
    assert cw.differences(before, before) == []
    assert cw.differences(before, after) == [
        "a: value /x: 1 -> 2",
        "a: warnings removed: FM-W001 /y",
        "a: warnings added: FM-W018 /y",
        "b: missing on this branch",
        "c: new golden file",
    ]


def test_yaml_dates_stay_text(tmp_path: Path) -> None:
    case = tmp_path / "case.yaml"
    case.write_text("method: m\ninput: {date: 2024-12-31, rate: 0.095}\n", encoding="utf-8")
    assert cw.load_case(case)["input"] == {"date": "2024-12-31", "rate": 0.095}
