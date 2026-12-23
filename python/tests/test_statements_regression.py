"""SPEC-0005 R34, AC17, AC24: amendment H changes no existing result of `statements.reorganise`;
R42, AC32: neither does amendment I (version 4), beyond what R42 item 4 adds. R47, AC41: nor
amendment J, since no input of the base gives an amount of R43 as zero without its split.

Every golden case of the method that exists on `origin/main` before amendment H, and every
seeded call of `test_reference_statements.py` (which gives none of the new inputs), is run and
reduced to what an existing input may not change: the value, the checks, the outputs not
computed, the defaults applied, the warnings, the conventions (less the two lines R34 allows to
change: the C17-bis convention of R28 and the payables convention of R27) and, for a refusal,
the error report (code, pointers, reason, fix, missing inputs, for every error), and the label
and value of every step of `explain` (less the one label R34 allows to change: the C17-bis
part of R28). The digest of
each is compared with the digest recorded from the engine of `main` before any code of the
amendment existed (`fixtures/statements_regression_base.json`, written by this file with
`--write` on 2026-12-19 from commit 553af43, whose engine equals `origin/main`).

A difference here is a numerical or contract change: work stops and the change goes through the
numerical-change path (plan.md, "Review tier and audit"). The fixture is never rewritten to make
this test pass.

The message and the accepted values (`expected`) of a refusal are not compared: an additive
input lists its new field or value among those accepted, by construction (R34).

Amendment I (R42 item 4) adds, for every input, `value.changes`, the relation and the outputs not
computed of each pair (below `/value/changes`), the steps of the changes and the conventions K1 to
K7; they are removed before the digest, so that every other part of the result is compared with
the base unchanged (AC32).
"""

from __future__ import annotations

import hashlib
import importlib.util
import json
import re
import subprocess
import sys
from pathlib import Path
from typing import Any

import pytest
from golden_yaml import load_case
from test_reference_statements import RNG, call, version_3

import fairmark as fm

ROOT = Path(__file__).resolve().parents[2]
GOLDEN = ROOT / "tests" / "golden" / "statements.reorganise"
BASE = Path(__file__).with_name("fixtures") / "statements_regression_base.json"
SEEDS = range(400)
# R34: the two lines of `explain.conventions` that may change for an existing input.
CHANGED_CONVENTIONS = ("C17-bis is a net amount", "payables to group companies")
# R34: the one step label that may change for an existing input, the part of C17-bis moved by a
# `non_recurring` adjustment (R28 names the gain or the loss), written back as before.
CHANGED_STEP = re.compile(r"C17-bis part of an exchange (gain|loss) to ")
# R42 item 4 (c): the conventions K1 to K4 of amendment I, by their first words, and K5 to K7,
# which end with their reference to R40.
ADDED_CONVENTIONS = (
    "changes between consecutive years (`changes`)",
    "one year: `changes` is empty (R23)",
    "capital expenditure is not estimated from the changes",
    "the change in total funds invested equals the change in total sources",
)
ADDED_STEP = re.compile(
    r"Change in (operating fixed assets|operating working capital|operating provisions|"
    r"invested capital|non-operating assets|total funds invested|equity|quasi-equity items|"
    r"net financial position|debt-like items|total sources) \(.+ to .+\)"
)
CHANGES = "/value/changes/"
REPORT_FIELDS = ("code", "pointer", "pointers", "reason", "fix", "missing_any_of")


def canonical(data: Any) -> str:
    return json.dumps(data, sort_keys=True, ensure_ascii=False, separators=(",", ":"))


def digest(data: Any) -> str:
    return hashlib.sha256(canonical(data).encode()).hexdigest()


def outcome(sent: dict[str, Any]) -> dict[str, Any]:
    """What an existing input may not change, for one call."""
    try:
        raw = fm.run_json("statements.reorganise", sent)
    except fm.FairmarkError as e:
        errors = [{k: err.get(k) for k in REPORT_FIELDS} for err in e.report["errors"]]
        return {"error": {k: e.report.get(k) for k in REPORT_FIELDS}, "errors": errors}
    conventions = [
        c
        for c in raw["explain"]["conventions"]
        if not c.startswith(CHANGED_CONVENTIONS + ADDED_CONVENTIONS)
        and not c.endswith(("(R40)", "(R4, R40)"))
    ]
    steps = [
        {"label": CHANGED_STEP.sub("C17-bis part to ", st["label"]), "value": st["value"]}
        for st in raw["explain"]["steps"]
        if not ADDED_STEP.fullmatch(st["label"])
    ]
    value = {k: v for k, v in raw["value"].items() if k != "changes"}
    diagnostics = raw["diagnostics"]
    return {
        "value": value,
        "steps": steps,
        "checks": [c for c in diagnostics["checks"] if not c["pointer"].startswith(CHANGES)],
        "not_computed": [
            e for e in diagnostics["not_computed"] if not e["pointer"].startswith(CHANGES)
        ],
        "warnings": raw["diagnostics"]["warnings"],
        "defaults_applied": raw["meta"]["defaults_applied"],
        "conventions": conventions,
    }


def seeded(seed: int) -> dict[str, Any]:
    RNG.seed(20261108 + seed)
    sent, _ = version_3(call())
    return sent


def write() -> None:
    """Records the base: run on the engine of `main` (commit 553af43), for the golden cases that
    exist on `origin/main`."""
    listed = subprocess.run(
        ["git", "ls-tree", "--name-only", "origin/main", f"{GOLDEN.relative_to(ROOT)}/"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout.split()
    names = sorted(Path(p).name for p in listed if p.endswith(".yaml"))
    golden = {name: digest(outcome(load_case(GOLDEN / name)["input"])) for name in names}
    calls = {}
    for seed in SEEDS:
        sent = seeded(seed)
        calls[str(seed)] = {"input": digest(sent), "outcome": digest(outcome(sent))}
    BASE.parent.mkdir(exist_ok=True)
    BASE.write_text(
        json.dumps({"golden": golden, "seeded": calls}, indent=1, sort_keys=True) + "\n",
        encoding="utf-8",
    )


@pytest.fixture(scope="module")
def recorded() -> dict[str, Any]:
    return json.loads(BASE.read_text(encoding="utf-8"))


def test_every_golden_case_of_main_is_recorded(recorded: dict[str, Any]) -> None:
    assert len(recorded["golden"]) >= 172
    for name in recorded["golden"]:
        assert (GOLDEN / name).is_file(), f"{name}: a golden case of main is gone"


def test_no_golden_case_of_main_changes(recorded: dict[str, Any]) -> None:
    changed = [
        name
        for name, expected in recorded["golden"].items()
        if digest(outcome(load_case(GOLDEN / name)["input"])) != expected
    ]
    assert changed == [], f"R34: results of existing golden inputs changed: {changed}"


@pytest.mark.parametrize("seed", SEEDS)
def test_no_seeded_reference_call_changes(seed: int, recorded: dict[str, Any]) -> None:
    sent = seeded(seed)
    entry = recorded["seeded"][str(seed)]
    # The generator itself must not drift, or the comparison would prove nothing.
    assert digest(sent) == entry["input"], (
        "the seeded generator changed: the base no longer applies"
    )
    assert digest(outcome(sent)) == entry["outcome"], f"R34: seed {seed} gives another result"


def test_the_counts_asserted_by_golden_files_of_main_hold_under_version_4(
    recorded: dict[str, Any],
) -> None:
    """R42 item 6, AC32: the golden files of main with two or more years that assert a count of
    `diagnostics.not_computed` or `diagnostics.checks`, listed with their counts under version 4;
    each count still holds, so none of them is edited."""
    listed = {}
    for name in recorded["golden"]:
        case = load_case(GOLDEN / name)
        counts = case.get("expect_counts") or {}
        asserted = {k: v for k, v in counts.items() if k in ("not_computed", "checks")}
        if "expect_error" in case or len(case["input"]["years"]) < 2 or not asserted:
            continue
        raw = fm.run_json("statements.reorganise", case["input"])
        listed[name] = {k: str(len(raw["diagnostics"][k])) for k in asserted}
        assert listed[name] == asserted, name
    assert listed == {"reclassified-current-non-current.yaml": {"not_computed": "52"}}


def without_descriptions(node: Any) -> Any:
    """`node` with every `description` keyword removed (R47 items 4 and 5)."""
    if isinstance(node, dict):
        return {k: without_descriptions(v) for k, v in node.items() if k != "description"}
    if isinstance(node, list):
        return [without_descriptions(v) for v in node]
    return node


def test_version_4_snapshots_are_those_of_r42() -> None:
    """R42 items 1, 2 and 5 as amended by R47 items 4 and 5, AC32, AC41: `v4.json` has the
    content of `v3.json` except descriptions (its identifier and version differ too),
    `v4.output.json` is `v3.output.json` with `changes` and its item type, which
    `scripts/schema_snapshots.py` classifies as additive, and the history lists version 4
    unreleased."""
    spec = importlib.util.spec_from_file_location(
        "schema_snapshots", ROOT / "scripts" / "schema_snapshots.py"
    )
    assert spec and spec.loader
    snapshots = importlib.util.module_from_spec(spec)
    sys.modules.setdefault("schema_snapshots", snapshots)  # dataclasses resolve through it
    spec.loader.exec_module(snapshots)
    folder = ROOT / "schemas" / "statements.reorganise"

    def read(name: str) -> dict[str, Any]:
        return json.loads((folder / name).read_text(encoding="utf-8"))

    v3, v4 = read("v3.json"), read("v4.json")
    identity = ("$id", "x-fairmark-method-version")
    assert without_descriptions({k: v for k, v in v3.items() if k not in identity}) == (
        without_descriptions({k: v for k, v in v4.items() if k not in identity})
    )
    assert v4["x-fairmark-method-version"] == "4"
    old, new = read("v3.output.json"), read("v4.output.json")
    assert snapshots.classify("output", old, new, output=True) == []
    assert new["properties"].keys() - old["properties"].keys() == {"changes"}
    assert new["$defs"].keys() - old["$defs"].keys() == {"YearChange"}
    history = snapshots.schema_history()["methods"]["statements.reorganise"]
    assert history["current"] == "4"
    assert history["versions"]["4"]["introduced_in"] == "unreleased"


if __name__ == "__main__" and sys.argv[1:] == ["--write"]:
    write()
