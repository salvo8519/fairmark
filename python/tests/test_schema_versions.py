"""Rules of the versioned schema snapshots (scripts/schema_snapshots.py, ADR 0009)."""

from __future__ import annotations

import importlib.util
import json
import shutil
import sys
from pathlib import Path
from typing import Any

import pytest

ROOT = Path(__file__).resolve().parents[2]
_spec = importlib.util.spec_from_file_location(
    "schema_snapshots", ROOT / "scripts/schema_snapshots.py"
)
assert _spec and _spec.loader
snap = importlib.util.module_from_spec(_spec)
# Registered before it runs: on Python 3.12 a dataclass looks up its module in sys.modules.
sys.modules[_spec.name] = snap
_spec.loader.exec_module(snap)


INDEX = json.loads((ROOT / "schemas/index.json").read_text(encoding="utf-8"))


def current_file(method: str, *, output: bool = False) -> str:
    """The snapshot of the current version of a method, as the committed index names it.

    Tests that edit "the current version" read it here, so a version bump does not move them
    onto an earlier, frozen version.
    """
    entry = INDEX["methods"][method]
    return entry["versions"][entry["current"]]["output_file" if output else "file"]


ENVELOPE_VERSION = INDEX["envelope"]["current"]
ENVELOPE_FILE = INDEX["envelope"]["versions"][ENVELOPE_VERSION]["file"]


@pytest.fixture
def repo(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> tuple[Path, Path]:
    """A copy of the committed schemas as 'base' and as 'head', with the engine as built."""
    base = tmp_path / "base"
    head = tmp_path / "head"
    shutil.copytree(ROOT / "schemas", base)
    shutil.copytree(ROOT / "schemas", head)
    monkeypatch.setattr(snap, "SCHEMAS", head)
    monkeypatch.setattr(snap, "INDEX", head / "index.json")
    return base, head


def edit(path: Path, change: Any) -> None:
    data = json.loads(path.read_text(encoding="utf-8"))
    change(data)
    path.write_text(snap.dump(data), encoding="utf-8", newline="\n")


def test_committed_snapshots_are_current() -> None:
    assert snap.check() == 0


def test_unchanged_schemas_pass(repo: tuple[Path, Path]) -> None:
    base, _ = repo
    assert snap.diff_against(base) == 0


def test_removing_a_field_from_an_existing_version_is_breaking(repo: tuple[Path, Path]) -> None:
    base, _ = repo
    # The base had an optional field that the engine no longer accepts.
    edit(
        base / current_file("tvm.mirr"),
        lambda d: d["properties"].__setitem__("legacy_field", {"type": "string"}),
    )
    assert snap.diff_against(base) == 3


def test_earlier_versions_are_frozen(repo: tuple[Path, Path]) -> None:
    base, head = repo
    edit(head / "tvm.npv/v1.json", lambda d: d.__setitem__("description", "rewritten"))
    assert snap.diff_against(base) == 4


def test_removing_a_version_file_is_refused(repo: tuple[Path, Path]) -> None:
    base, head = repo
    (head / "tvm.irr/v1.json").unlink()
    assert snap.diff_against(base) == 4


def test_a_new_optional_field_in_the_current_version_is_additive(
    repo: tuple[Path, Path],
) -> None:
    base, _ = repo
    # The base lacked a field the engine now has as optional: additive, allowed.
    edit(base / current_file("tvm.xnpv"), lambda d: d["properties"].pop("compounding"))
    assert snap.diff_against(base) == 0


def test_every_snapshot_names_its_method_and_version() -> None:
    index = json.loads((ROOT / "schemas/index.json").read_text(encoding="utf-8"))
    for method, entry in index["methods"].items():
        for version, record in entry["versions"].items():
            data = json.loads((ROOT / "schemas" / record["file"]).read_text(encoding="utf-8"))
            assert data["$id"] == f"urn:fairmark:schema:{method}:v{version}"
            assert data["x-fairmark-method-version"] == version
            if "output_file" in record:
                assert record["output_file"] == f"{method}/v{version}.output.json"
                path = ROOT / "schemas" / record["output_file"]
                data = json.loads(path.read_text(encoding="utf-8"))
                assert data["$id"] == f"urn:fairmark:schema:{method}:v{version}:output"
                assert data["x-fairmark-method-version"] == version
        # ADR 0014 G8: the current version of every method has its output snapshot.
        assert "output_file" in entry["versions"][entry["current"]], method


def test_a_removed_definition_is_breaking(repo: tuple[Path, Path]) -> None:
    base, _ = repo
    edit(
        base / current_file("coc.wacc"),
        lambda d: d.setdefault("$defs", {}).__setitem__("Legacy", {"type": "string"}),
    )
    assert snap.diff_against(base) == 3


def test_documented_enumerations_may_widen_but_not_narrow() -> None:
    # schemars generates documented enums as oneOf of const members, as in rates.convert.
    real = json.loads((ROOT / "schemas/rates.convert/v1.json").read_text(encoding="utf-8"))
    name = next(n for n, d in real["$defs"].items() if snap.const_members(d.get("oneOf")))
    widened = json.loads(json.dumps(real))
    widened["$defs"][name]["oneOf"].append({"const": "new_value", "type": "string"})
    assert snap.classify("m", real, widened) == []
    assert snap.classify("m", widened, real)  # the reverse removes a value


@pytest.mark.parametrize(
    ("key", "value"),
    [
        ("additionalProperties", False),
        ("minimum", "0"),
        ("maximum", "1"),
        ("exclusiveMinimum", "0"),
        ("maxItems", 3),
        ("minLength", 1),
        ("multipleOf", "0.01"),
    ],
)
def test_new_constraints_are_breaking(key: str, value: Any) -> None:
    old = {"properties": {"x": {"type": "string"}}}
    new = {"properties": {"x": {"type": "string", key: value}}}
    assert snap.classify("m", old, new)


def test_introduced_in_is_stamped_only_with_a_release(repo: tuple[Path, Path]) -> None:
    base, head = repo
    edit(
        head / "index.json",
        lambda d: d["methods"]["tvm.irr"]["versions"]["1"].__setitem__("introduced_in", "soon"),
    )
    assert snap.diff_against(base) == 4


def test_a_narrowed_enumeration_inside_a_definition_is_breaking() -> None:
    old = {"$defs": {"Basis": {"enum": ["a", "b"]}}}
    assert snap.classify("m", old, {"$defs": {"Basis": {"enum": ["a"]}}})
    assert not snap.classify("m", old, {"$defs": {"Basis": {"enum": ["a", "b", "c"]}}})


def test_withdrawing_a_method_is_breaking(
    repo: tuple[Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    base, _ = repo
    engine = snap.current()
    engine.pop("tvm.mirr")
    monkeypatch.setattr(snap, "current", lambda: engine)
    assert snap.diff_against(base) == 3


def test_a_current_version_cannot_go_back(
    repo: tuple[Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    base, head = repo
    engine = snap.current()
    engine["tvm.npv"] = ("1", (head / "tvm.npv/v1.json").read_text(encoding="utf-8"), "{}\n")
    monkeypatch.setattr(snap, "current", lambda: engine)
    edit(head / "index.json", lambda d: d["methods"]["tvm.npv"].__setitem__("current", "1"))
    assert snap.diff_against(base) == 4
    # Generating snapshots from such an engine is refused too, before anything is written.
    shutil.copy(base / "index.json", head / "index.json")
    assert snap.write() == 4
    assert (head / "index.json").read_text(encoding="utf-8") == (base / "index.json").read_text(
        encoding="utf-8"
    )


def test_a_released_entry_of_the_index_is_immutable(repo: tuple[Path, Path]) -> None:
    base, head = repo
    released = lambda d: d["methods"]["tvm.irr"]["versions"]["1"].__setitem__(  # noqa: E731
        "introduced_in", "0.1.0"
    )
    edit(base / "index.json", released)
    assert snap.diff_against(base) == 4  # head says "unreleased": the history was altered
    edit(head / "index.json", released)
    assert snap.diff_against(base) == 0


def unreleased(index: dict[str, Any]) -> None:
    """Mark every version as not yet released, as on main between two releases."""
    for entry in [*index["methods"].values(), index["envelope"], index["codes"]]:
        for record in entry["versions"].values():
            record["introduced_in"] = snap.UNRELEASED


def test_stamping_a_release_is_allowed(repo: tuple[Path, Path]) -> None:
    # Independent of the committed index: on a release branch it is already stamped.
    base, head = repo
    edit(base / "index.json", unreleased)
    edit(head / "index.json", unreleased)
    index = json.loads((base / "index.json").read_text(encoding="utf-8"))
    # Every method version, the envelope version (SPEC-0012 R17) and the catalogue version
    # (SPEC-0014 R18).
    assert snap.stamp_release("0.1.0") == sum(
        len(e["versions"]) for e in index["methods"].values()
    ) + len(index["envelope"]["versions"]) + len(index["codes"]["versions"])
    assert snap.diff_against(base) == 0


def test_a_hash_rewritten_in_the_index_is_refused(repo: tuple[Path, Path]) -> None:
    base, head = repo
    edit(
        head / "index.json",
        lambda d: d["methods"]["tvm.irr"]["versions"]["1"].__setitem__("sha256", "0" * 64),
    )
    assert snap.diff_against(base) == 4


def test_stray_and_unindexed_files_fail_the_check(repo: tuple[Path, Path]) -> None:
    _, head = repo
    assert snap.check() == 0
    (head / "tvm.npv/v9.json").write_text("{}\n", encoding="utf-8", newline="\n")
    assert snap.check() == 1
    (head / "tvm.npv/v9.json").unlink()
    (head / "tvm.npv.json").write_text("{}\n", encoding="utf-8", newline="\n")
    assert snap.check() == 1


def test_flat_base_layout(repo: tuple[Path, Path], tmp_path: Path) -> None:
    flat = tmp_path / "flat"
    flat.mkdir()
    for method, (_, text, _output) in snap.current().items():
        (flat / f"{method}.json").write_text(text, encoding="utf-8", newline="\n")
    assert snap.diff_against(flat) == 0
    edit(flat / "tvm.npv.json", lambda d: d["properties"].__setitem__("gone", {"type": "string"}))
    assert snap.diff_against(flat) == 3


def test_version_keys_sort_numerically() -> None:
    index = {"format": 1, "methods": {"m.x": {"current": "10", "versions": {"10": {}, "9": {}}}}}
    text = snap.dump_index(index)
    assert text.index('"9": {') < text.index('"10": {')


# ---- output snapshots (issue #265, ADR 0014 G8)


def test_removing_an_output_field_is_breaking(repo: tuple[Path, Path]) -> None:
    base, _ = repo
    # The base had an output field that the engine no longer writes (removed or renamed).
    edit(
        base / current_file("tvm.npv", output=True),
        lambda d: d["properties"].__setitem__("legacy", {"type": "string"}),
    )
    assert snap.diff_against(base) == 3


def test_an_output_field_made_nullable_or_retyped_is_breaking() -> None:
    old = json.loads((ROOT / "schemas" / current_file("tvm.npv", output=True)).read_text())
    nullable = json.loads(json.dumps(old))
    nullable["properties"]["npv"]["type"] = ["string", "null"]
    assert snap.classify("tvm.npv", old, nullable, output=True) == ["tvm.npv.npv: 'type' changed"]
    retyped = json.loads(json.dumps(old))
    retyped["properties"]["npv"] = {"type": "number"}
    assert snap.classify("tvm.npv", old, retyped, output=True)


def test_an_output_field_that_may_be_absent_is_breaking() -> None:
    old = json.loads((ROOT / "schemas" / current_file("tvm.npv", output=True)).read_text())
    new = json.loads(json.dumps(old))
    new["required"].remove("npv")
    assert snap.classify("tvm.npv", old, new, output=True) == ["tvm.npv.npv: may now be absent"]
    # The same change to an input is additive: the field became optional.
    assert snap.classify("tvm.npv", old, new, output=False) == []


def test_a_new_output_field_is_additive(repo: tuple[Path, Path]) -> None:
    base, _ = repo

    # The base lacked an output field the engine now writes, even a required one.
    def drop(d: dict[str, Any]) -> None:
        field = next(iter(d["properties"]))
        d["properties"].pop(field)
        d["required"].remove(field)

    edit(base / current_file("tvm.irr", output=True), drop)
    assert snap.diff_against(base) == 0


def test_earlier_output_snapshots_are_frozen(
    repo: tuple[Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    base, head = repo
    # Pretend tvm.npv moved one version on: its output snapshot is now an earlier version.
    engine = snap.current()
    version, text, output = engine["tvm.npv"]
    now, later = f":v{version}", f":v{int(version) + 1}"
    engine["tvm.npv"] = (
        str(int(version) + 1),
        text.replace(now, later),
        output.replace(now, later),
    )
    monkeypatch.setattr(snap, "current", lambda: engine)
    assert snap.write() == 0
    assert snap.check() == 0
    assert snap.diff_against(base) == 0
    earlier = current_file("tvm.npv", output=True)
    edit(head / earlier, lambda d: d.__setitem__("description", "rewritten"))
    assert snap.diff_against(base) == 4
    assert snap.check() == 1


def test_a_stale_or_unindexed_output_snapshot_fails_the_check(repo: tuple[Path, Path]) -> None:
    _, head = repo
    output = current_file("tvm.npv", output=True)
    edit(head / output, lambda d: d.__setitem__("description", "stale"))
    assert snap.check() == 1
    (head / output).unlink()
    assert snap.check() == 1
    assert snap.write() == 0 and snap.check() == 0
    (head / "tvm.npv/v9.output.json").write_text("{}\n", encoding="utf-8", newline="\n")
    assert snap.check() == 1


def test_versions_without_an_output_snapshot_stay_valid(repo: tuple[Path, Path]) -> None:
    base, _ = repo
    # tvm.npv v1 was published before output snapshots existed: it has none, and needs none.
    index = json.loads((base / "index.json").read_text(encoding="utf-8"))
    assert "output_file" not in index["methods"]["tvm.npv"]["versions"]["1"]
    assert snap.check() == 0
    # A base without any output snapshot (main before #265) compares cleanly.
    for path in base.glob("*/v*.output.json"):
        path.unlink()
    for entry in index["methods"].values():
        for record in entry["versions"].values():
            record.pop("output_file", None)
            record.pop("output_sha256", None)
    (base / "index.json").write_text(snap.dump_index(index), encoding="utf-8", newline="\n")
    assert snap.diff_against(base) == 0


def test_output_enumerations_may_widen_but_not_narrow() -> None:
    # Maintainer decision of 2026-11-09 (ADR 0014 G8): a value added to an output enumeration
    # is additive, clients accept unknown values; a value removed is breaking.
    old = {"type": "object", "properties": {"s": {"type": "string", "enum": ["a", "b"]}}}
    wider = {"type": "object", "properties": {"s": {"type": "string", "enum": ["a", "b", "c"]}}}
    assert snap.classify("m output", old, wider, output=True) == []
    assert snap.classify("m output", wider, old, output=True) == ["m output.s: 'enum' changed"]
    documented = {"oneOf": [{"const": "a", "type": "string"}, {"const": "b", "type": "string"}]}
    added = {"oneOf": [*documented["oneOf"], {"const": "c", "type": "string"}]}
    assert snap.classify("m output", documented, added, output=True) == []
    assert snap.classify("m output", added, documented, output=True) == [
        "m output: value '\"c\"' removed"
    ]


def test_a_renamed_output_file_is_reported_and_the_input_still_checked(
    repo: tuple[Path, Path], capsys: pytest.CaptureFixture[str]
) -> None:
    base, head = repo

    def rewrite(d: dict[str, Any]) -> None:
        record = d["methods"]["tvm.npv"]["versions"]["2"]
        record["output_file"] = "tvm.npv/v2.out.json"
        record["sha256"] = "0" * 64  # the input record of the same version, also rewritten

    edit(head / "index.json", rewrite)
    assert snap.diff_against(base) == 4
    out = capsys.readouterr().out
    assert "tvm.npv/v2.output.json: file name changed in the index" in out
    assert "tvm.npv/v2.json: hash changed in the index" in out


# ---- SPEC-0012: the envelope snapshot (R17, AC15)


def test_the_envelope_has_its_snapshot() -> None:
    index = snap.load_index(snap.INDEX)
    entry = index["envelope"]
    assert entry["current"] == ENVELOPE_VERSION == "2"  # SPEC-0014 R30
    record = entry["versions"][ENVELOPE_VERSION]
    assert record["file"] == ENVELOPE_FILE == "envelope/v2.json"
    text = (snap.SCHEMAS / record["file"]).read_text(encoding="utf-8")
    assert snap.sha256(text) == record["sha256"]
    schema = json.loads(text)
    assert schema["$id"] == "urn:fairmark:schema:envelope:v2"
    assert schema["x-fairmark-envelope-version"] == 2
    assert set(schema["properties"]) == {"method", "value", "explain", "diagnostics", "meta"}
    assert schema["x-fairmark-error"].removeprefix("#/$defs/") in schema["$defs"]
    # `value` is the method's output, described by its own snapshot.
    assert schema["properties"]["value"]["type"] == "object"
    assert "x-fairmark-method" not in schema
    for name in ("Diagnostics", "NotComputed", "Warning", "Check", "Meta", "Explain"):
        assert name in schema["$defs"], name


def test_a_breaking_change_of_the_envelope_is_refused(repo: tuple[Path, Path]) -> None:
    base, _ = repo
    # The base envelope had a field the engine no longer writes.
    edit(
        base / ENVELOPE_FILE,
        lambda d: d["$defs"]["Meta"]["properties"].__setitem__("legacy", {"type": "string"}),
    )
    assert snap.diff_against(base) == 3


def test_a_new_envelope_field_is_additive(repo: tuple[Path, Path]) -> None:
    base, _ = repo
    edit(base / ENVELOPE_FILE, lambda d: d["$defs"]["Meta"]["properties"].pop("arithmetic"))
    assert snap.diff_against(base) == 0


def test_an_earlier_envelope_version_is_frozen(repo: tuple[Path, Path]) -> None:
    base, head = repo
    for root in (base, head):
        shutil.copy(root / "envelope/v1.json", root / "envelope/v0.json")
        record = {
            "file": "envelope/v0.json",
            "sha256": snap.sha256((root / "envelope/v0.json").read_text(encoding="utf-8")),
            "introduced_in": "0.0.1",
        }
        edit(root / "index.json", lambda d, r=record: d["envelope"]["versions"].__setitem__("0", r))
    edit(head / "envelope/v0.json", lambda d: d.__setitem__("description", "rewritten"))
    assert snap.diff_against(base) == 4


def test_a_stale_envelope_snapshot_fails_the_check(repo: tuple[Path, Path]) -> None:
    _, head = repo
    edit(head / ENVELOPE_FILE, lambda d: d.__setitem__("description", "stale"))
    assert snap.check() == 1


def fields(schema: Any) -> set[str]:
    """Every property name of a schema, `$defs` included."""
    found: set[str] = set()
    if isinstance(schema, dict):
        found |= set((schema.get("properties") or {}).keys())
        for value in schema.values():
            found |= fields(value)
    elif isinstance(schema, list):
        for value in schema:
            found |= fields(value)
    return found


def test_no_current_output_schema_holds_a_diagnostic() -> None:
    """AC15: `not_computed`, `checks` and `not_defined` live in the diagnostics only."""
    index = snap.load_index(snap.INDEX)
    for method, entry in index["methods"].items():
        record = entry["versions"][entry["current"]]
        schema = json.loads((snap.SCHEMAS / record["output_file"]).read_text(encoding="utf-8"))
        assert not fields(schema) & {"not_computed", "checks", "not_defined"}, method


# ---- the catalogue of codes (SPEC-0014 R18, decision 3)


def codes_snapshot(head: Path) -> tuple[str, dict[str, Any]]:
    index = snap.load_index(head / "index.json")
    version = index["codes"]["current"]
    return version, json.loads((head / f"codes/v{version}.json").read_text(encoding="utf-8"))


def engine_with_codes(monkeypatch: pytest.MonkeyPatch, version: str, change: Any) -> None:
    """An engine whose catalogue schema is the current one, changed by `change`."""
    data = json.loads(snap.current_codes()[1])
    change(data)
    data["$id"] = f"urn:fairmark:schema:codes:v{version}"
    data["x-fairmark-codes-version"] = int(version)
    monkeypatch.setattr(snap, "current_codes", lambda: (version, snap.dump(data)))


def add_code(data: dict[str, Any]) -> None:
    data["$defs"]["WarningCode"]["enum"].append("FM-W999")


def release_codes(index: dict[str, Any]) -> None:
    for record in index["codes"]["versions"].values():
        record["introduced_in"] = "0.1.0"


def test_the_catalogue_snapshot_lists_every_code_of_the_engine() -> None:
    """AC12 in part: `schemas/codes/v<N>.json` holds the enum of the error codes and the enum
    of the warning codes, and nothing else."""
    version, data = codes_snapshot(snap.SCHEMAS)
    assert data["$id"] == f"urn:fairmark:schema:codes:v{version}"
    assert set(data["$defs"]) == {"ErrorCode", "WarningCode"}
    errors, warnings = (data["$defs"][k]["enum"] for k in ("ErrorCode", "WarningCode"))
    assert all(c.startswith("FM-E") and len(c) == 7 for c in errors)
    assert all(c.startswith("FM-W") and len(c) == 7 for c in warnings)
    assert snap.current_codes() == (version, snap.dump(data))


def test_a_code_added_to_an_unreleased_catalogue_version_is_additive(
    repo: tuple[Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    base, head = repo
    edit(
        base / "index.json",
        lambda d: d["codes"]["versions"]["1"].__setitem__("introduced_in", snap.UNRELEASED),
    )
    shutil.copy(base / "index.json", head / "index.json")
    engine_with_codes(monkeypatch, "1", add_code)
    assert snap.check() == 1
    assert snap.write() == 0
    assert snap.check() == 0
    assert snap.diff_against(base) == 0


def test_a_code_removed_from_the_catalogue_is_breaking(
    repo: tuple[Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    # The version is unreleased in both copies, whatever the committed index says: once a
    # release stamps it, writing over it is refused before the diff runs.
    base, head = repo
    edit(
        base / "index.json",
        lambda d: d["codes"]["versions"]["1"].__setitem__("introduced_in", snap.UNRELEASED),
    )
    shutil.copy(base / "index.json", head / "index.json")
    engine_with_codes(monkeypatch, "1", lambda d: d["$defs"]["ErrorCode"]["enum"].remove("FM-E002"))
    assert snap.write() == 0
    assert snap.diff_against(base) == 3


def test_a_released_catalogue_version_never_changes(
    repo: tuple[Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    """Decision 3: a new code after a release needs the next catalogue version."""
    base, head = repo
    edit(base / "index.json", release_codes)
    edit(head / "index.json", release_codes)
    engine_with_codes(monkeypatch, "1", add_code)
    assert snap.check() == 1
    before = (head / "codes/v1.json").read_text(encoding="utf-8")
    assert snap.write() == 4
    assert (head / "codes/v1.json").read_text(encoding="utf-8") == before
    # Written by hand anyway, the history is rewritten.
    edit(head / "codes/v1.json", add_code)
    assert snap.diff_against(base) == 4
    # The next version is a new snapshot; the released one stays as it was.
    (head / "codes/v1.json").write_text(before, encoding="utf-8", newline="\n")
    engine_with_codes(monkeypatch, "2", add_code)
    assert snap.write() == 0
    assert snap.check() == 0
    assert (head / "codes/v1.json").read_text(encoding="utf-8") == before
    assert snap.load_index(head / "index.json")["codes"]["current"] == "2"
    assert snap.diff_against(base) == 0
