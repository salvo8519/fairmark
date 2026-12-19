"""scripts/contract_window.py: the pure functions of the SPEC-0014 inventory (task T1)."""

from __future__ import annotations

import json
import subprocess
from pathlib import Path
from typing import Any

import pytest
from conftest import git, load_script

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


def _index(versions: dict[str, tuple[str, list[str]]], envelope: str, codes: str = "1") -> Any:
    def entry(current: str, known: list[str]) -> dict[str, Any]:
        return {"current": current, "versions": {v: {} for v in known}}

    return {
        "methods": {m: entry(c, known) for m, (c, known) in versions.items()},
        "envelope": entry(envelope, [envelope]),
        "codes": entry(codes, [codes]),
    }


TABLE = """
| Method | Now | Next | Input change | Output change |
| --- | --- | --- | --- | --- |
| `tvm.npv`, `tvm.xirr` | 2 | 3 | yes (A) | no |
| `dates.schedule` | 1 | 1 | no | no |
| Envelope | 1 | 2 | — | yes (R18) |
"""


def test_the_version_table_is_read_per_method() -> None:
    assert cw.version_table(TABLE) == {
        "tvm.npv": ("2", "3"),
        "tvm.xirr": ("2", "3"),
        "dates.schedule": ("1", "1"),
        "envelope": ("1", "2"),
    }


def test_versions_follow_the_table_exactly() -> None:
    table = cw.version_table(TABLE)
    before = _index(
        {
            "tvm.npv": ("2", ["1", "2"]),
            "tvm.xirr": ("2", ["1", "2"]),
            "dates.schedule": ("1", ["1"]),
        },
        "1",
    )
    after = _index(
        {
            "tvm.npv": ("3", ["1", "2", "3"]),
            "tvm.xirr": ("3", ["1", "2", "3"]),
            "dates.schedule": ("1", ["1"]),
        },
        "2",
    )
    assert cw.version_findings(table, before, after) == []
    # Before the bump: every moving method and the envelope are reported.
    found = cw.version_findings(table, before, before)
    assert "tvm.npv: version 2, the table says 3" in found
    assert "envelope: version 1, expected 2" in found
    # Two new versions, a method moved outside the table, the catalogue moved.
    after["methods"]["tvm.npv"] = {"current": "3", "versions": {"1": {}, "2": {}, "3": {}, "4": {}}}
    after["methods"]["series.project"] = {"current": "2", "versions": {"1": {}, "2": {}}}
    before["methods"]["series.project"] = {"current": "1", "versions": {"1": {}}}
    after["codes"]["current"] = "2"
    found = cw.version_findings(table, before, after)
    assert "tvm.npv: new versions ['3', '4']" in found
    assert "series.project: 1 -> 2, not in the table of R30" in found
    assert "codes: version 2, expected 1" in found


def test_the_window_holds_after_later_bumps() -> None:
    table = cw.version_table(TABLE)
    index = _index(
        {
            "tvm.npv": ("4", ["1", "2", "3", "4"]),  # a later bump keeps the window
            "tvm.xirr": ("2", ["1", "2"]),  # never moved
            "dates.schedule": ("1", ["1"]),
        },
        "2",
    )
    index["envelope"]["versions"] = {"1": {}, "2": {}}
    assert cw.window_findings(table, index) == [
        "tvm.xirr: no snapshot of version 3",
        "tvm.xirr: version 2, below 3 of the window",
    ]
    index["envelope"] = {"current": "1", "versions": {"1": {}}}
    del index["methods"]["dates.schedule"]
    found = cw.window_findings(table, index)
    assert "dates.schedule: in the table of R30, not in the schema history" in found
    assert "envelope: version 1, below 2 of the window" in found


def test_p21_pairs_count_only_pairs_on_one_pointer() -> None:
    f = "tests/golden/statements.reorganise/x.yaml"
    g = "tests/golden/statements.reorganise/y.yaml"
    block = "/value/years/0/current_non_current"
    lines = [
        f"{f}: not_computed removed: {block}/cash not_applicable",
        f"{f}: not_computed added: {block}/cash missing_input",
        f"{g}: not_computed added: {block}/cash missing_input",  # no pair: unexplained
        f"{f}: not_computed removed: {block}/total_assets missing_input",  # wrong way
        f"{f}: not_computed added: {block}/total_assets not_applicable",
        f"{f}: value changed",
    ]
    counts, rest = cw.p21_pairs(lines)
    assert counts == {f: 1}
    assert rest == [
        f"{f}: value changed",
        f"{f}: not_computed added: {block}/total_assets not_applicable",
        f"{f}: not_computed removed: {block}/total_assets missing_input",
        f"{g}: not_computed added: {block}/cash missing_input",
    ]


def test_the_spec_table_covers_every_method_once() -> None:
    root = Path(__file__).resolve().parents[3]
    table = cw.version_table((root / cw.SPEC).read_text(encoding="utf-8"))
    assert len(table) == 45  # 44 methods and the envelope
    assert table["dates.schedule"] == ("1", "1")
    assert table["statements.reorganise"] == ("2", "3")


# ---- T42: the restatement of the statements golden cases (R22, R23)

V2 = {
    "years": [{"label": "2023", "date": "2023-12-31"}, {"label": "2024", "date": "2024-12-31"}],
    "adjustments": [
        {"kind": "operating_cash", "label": "Cash", "reason": "r", "amounts": [None, "10"]},
        {
            "kind": "lease",
            "label": "Lease",
            "reason": "r",
            "amounts": [{"asset": "1", "liability": "2"}, {"asset": "3", "liability": "4"}],
        },
        {
            "kind": "debt_like_provision",
            "label": "TFR",
            "reason": "r",
            "aggregate": "employee_severance_indemnity",
            "amounts": ["5", "6"],
            "interest_cost": [None, "7"],
        },
    ],
}


def test_restate_input_gives_one_dated_entry_per_adjustment_and_year() -> None:
    r = cw.restate_input(V2)
    entries = r.data["adjustments"]
    assert [(e["kind"], e["date"]) for e in entries] == [
        ("operating_cash", "2024-12-31"),
        ("lease", "2023-12-31"),
        ("lease", "2024-12-31"),
        ("debt_like_provision", "2023-12-31"),
        ("debt_like_provision", "2024-12-31"),
    ]
    assert entries[0]["amount"] == "10" and "amounts" not in entries[0]
    assert entries[2] == {
        "kind": "lease",
        "date": "2024-12-31",
        "label": "Lease",
        "reason": "r",
        "asset": "3",
        "liability": "4",
    }
    assert "interest_cost" not in entries[3] and entries[4]["interest_cost"] == "7"
    assert entries[4]["aggregate"] == "employee_severance_indemnity"
    assert r.undated == [] and r.data["years"] == V2["years"]


def test_restate_pointer_maps_every_v2_pointer() -> None:
    r = cw.restate_input(V2)
    assert cw.restate_pointer("/adjustments/0/amounts/1", r, None) == "/adjustments/0/amount"
    assert cw.restate_pointer("/adjustments/1/amounts/1/asset", r, None) == "/adjustments/2/asset"
    assert cw.restate_pointer("/adjustments/1/amounts/0", r, None) == "/adjustments/1"
    assert cw.restate_pointer("/adjustments/2/interest_cost/1", r, None) == (
        "/adjustments/4/interest_cost"
    )
    # A bare adjustment pointer names the entry of the year it is about.
    assert cw.restate_pointer("/adjustments/1", r, 0) == "/adjustments/1"
    assert cw.restate_pointer("/adjustments/1", r, 1) == "/adjustments/2"
    assert cw.restate_pointer("/adjustments/0", r, None) == "/adjustments/0"
    assert cw.restate_pointer("/adjustments/1", r, None) == "/adjustments/1"  # ambiguous
    assert cw.restate_pointer("/years/0/statutory", r, None) == "/years/0/statutory"
    assert cw.restate_pointer("Lease", r, None) == "Lease"


def test_flat_adjustments_and_restate_agree() -> None:
    """The restatement follows the convention the golden impact was computed with."""
    r = cw.restate_input(V2)
    for old, new in cw.flat_adjustments(V2).items():
        assert cw.restate_pointer(old, r, None) == new


def test_restate_expectations_maps_keys_values_and_the_applied_index() -> None:
    r = cw.restate_input(V2)
    expected = {
        "/years/1/balance_sheet/x/source_pointer": "/adjustments/1",
        "/years/1/adjustments_applied/0/index": 2,
        "/adjustments/1/amounts/0/asset": "/adjustments/1/amounts/0/liability",
        "/years/0/label": "2023",
    }
    assert cw.restate_expectations(expected, r) == {
        "/years/1/balance_sheet/x/source_pointer": "/adjustments/2",
        "/years/1/adjustments_applied/0/input_pointer": "/adjustments/4",
        "/adjustments/1/asset": "/adjustments/1/liability",
        "/years/0/label": "2023",
    }


def test_a_single_undated_year_gives_entries_without_date() -> None:
    v2 = {
        "years": [{"label": "2024"}],
        "adjustments": [{"kind": "operating_cash", "label": "c", "reason": "r", "amounts": ["1"]}],
    }
    r = cw.restate_input(v2)
    assert r.data["adjustments"] == [
        {"kind": "operating_cash", "label": "c", "reason": "r", "amount": "1"}
    ]
    # More amounts than years: no year to date the extra amount, reported.
    v2["adjustments"][0]["amounts"] = ["1", "2"]
    assert cw.restate_input(v2).undated == [(0, 1)]


def test_restate_case_keeps_values_and_the_other_sections(tmp_path: Path) -> None:
    case: dict[str, Any] = {
        "method": "statements.reorganise",
        "description": "d",
        "input": V2,
        "expect": {"/years/1/x": "/adjustments/0/amounts/1", "/years/1/y": "12"},
        "tolerance": "0",
    }
    out, _ = cw.restate_case(case)
    assert list(out) == list(case)
    assert out["expect"] == {"/years/1/x": "/adjustments/0/amount", "/years/1/y": "12"}
    path = tmp_path / "case.yaml"
    path.write_text(cw.dump_case(out), encoding="utf-8")
    assert cw.load_case(path) == out


def test_versions_reads_the_base_in_a_worktree_removed_afterwards(tmp_path: Path) -> None:
    """ADR 0020 decision 4: `versions` reads the history of the base commit in a temporary
    worktree, the base still on the single `schemas/index.json` or already on the manifests,
    and removes the worktree whatever happens."""
    snap = load_script("schema_snapshots")
    history = {
        "format": 1,
        "methods": {
            "tvm.npv": {
                "current": "1",
                "versions": {"1": {"file": "tvm.npv/v1.json", "introduced_in": "unreleased"}},
            }
        },
    }
    repo = tmp_path / "repo"
    (repo / "schemas").mkdir(parents=True)
    (repo / "schemas" / snap.LEGACY_INDEX).write_text(json.dumps(history), encoding="utf-8")
    git(repo, "init", "-q", "-b", "main")
    git(repo, "add", "-A")
    git(repo, "commit", "-q", "-m", "single history file")
    first = git(repo, "rev-parse", "HEAD").strip()
    snap.write_history(history, repo / "schemas")
    git(repo, "add", "-A")
    git(repo, "commit", "-q", "-m", "one history per method")

    def worktrees() -> int:
        return git(repo, "worktree", "list", "--porcelain").count("worktree ")

    assert cw.base_schema_history(repo, first) == history
    assert cw.base_schema_history(repo, "HEAD") == history
    assert cw.schema_history(repo) == history
    assert worktrees() == 1
    with pytest.raises(subprocess.CalledProcessError):
        cw.base_schema_history(repo, "no-such-ref")
    assert worktrees() == 1


def test_a_base_that_looks_like_an_option_is_refused(tmp_path: Path) -> None:
    """The base is resolved to a commit before git sees it as an argument of `worktree add`."""
    repo = tmp_path / "repo"
    (repo / "schemas").mkdir(parents=True)
    load_script("schema_snapshots").write_history({"format": 1, "methods": {}}, repo / "schemas")
    (repo / "README.md").write_text("x\n", encoding="utf-8")
    git(repo, "init", "-q", "-b", "main")
    git(repo, "add", "-A")
    git(repo, "commit", "-q", "-m", "base")
    for base in ("--orphan=x", "-b", "--detach"):
        with pytest.raises(subprocess.CalledProcessError):
            cw.base_schema_history(repo, base)
    assert git(repo, "worktree", "list", "--porcelain").count("worktree ") == 1
    assert git(repo, "branch", "--list").split() == ["*", "main"]


def test_a_failed_removal_prunes_the_worktree_and_keeps_the_first_error(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """`git worktree remove` failing after a failed read: the worktree is pruned and the
    error of the read is the one raised."""
    repo = tmp_path / "repo"
    (repo / "schemas").mkdir(parents=True)
    (repo / "README.md").write_text("x\n", encoding="utf-8")
    git(repo, "init", "-q", "-b", "main")
    git(repo, "add", "-A")
    git(repo, "commit", "-q", "-m", "base")
    real_git = cw.git
    calls: list[tuple[str, ...]] = []

    def flaky_git(*args: str, cwd: Path | None = None) -> str:
        calls.append(args)
        if args[:2] == ("worktree", "remove"):
            raise subprocess.CalledProcessError(1, ["git", *args], stderr="locked")
        return str(real_git(*args, cwd=cwd))

    def broken_read(root: Path) -> dict[str, object]:
        raise RuntimeError("read failed")

    monkeypatch.setattr(cw, "git", flaky_git)
    monkeypatch.setattr(cw, "schema_history", broken_read)
    with pytest.raises(RuntimeError, match="read failed"):
        cw.base_schema_history(repo, "main")
    assert ("worktree", "prune") in calls
    assert git(repo, "worktree", "list", "--porcelain").count("worktree ") == 1
