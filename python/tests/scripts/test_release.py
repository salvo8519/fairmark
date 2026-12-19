"""Version ordering and release checks of scripts/release.py."""

from __future__ import annotations

import importlib.util
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[3]
_spec = importlib.util.spec_from_file_location("release", ROOT / "scripts/release.py")
assert _spec and _spec.loader
release = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(release)


def test_pre_releases_come_before_their_release() -> None:
    order = ["0.1.0-alpha.1", "0.1.0-alpha.2", "0.1.0-beta.1", "0.1.0-rc.1", "0.1.0", "0.1.1"]
    assert sorted(order, key=release.key) == order
    assert release.key("0.10.0") > release.key("0.9.0")


@pytest.mark.parametrize("bad", ["1.0", "v1.0.0", "1.0.0-preview", "1.0.0-alpha"])
def test_invalid_versions_are_refused(bad: str) -> None:
    with pytest.raises(ValueError):
        release.key(bad)


_vspec = importlib.util.spec_from_file_location("version", ROOT / "scripts/version.py")
assert _vspec and _vspec.loader
version_script = importlib.util.module_from_spec(_vspec)
_vspec.loader.exec_module(version_script)


@pytest.mark.parametrize("bad", ["1.2.3\n", "0.1.0-alpha.1\n"])
def test_trailing_newline_is_refused(bad: str) -> None:
    """`$` matches before a final newline; the patterns must anchor at the end (#154)."""
    with pytest.raises(ValueError):
        release.key(bad)
    assert release.ready(bad, offline=True) == 1
    with pytest.raises(SystemExit):
        version_script.pep440(bad)
    assert not release.SEMVER.match(bad)


def test_valid_versions_still_pass() -> None:
    assert release.key("1.2.3") == (1, 2, 3, 1, "")
    assert version_script.pep440("0.1.0-alpha.1") == "0.1.0a1"


def test_a_release_needs_an_empty_legacy_list(tmp_path: Path) -> None:
    """ADR 0012: no release ships a method available on legacy grounds."""
    evidence = tmp_path / "method-evidence.yaml"
    evidence.write_text("specs: {}\nlegacy: [tvm.npv]\n", encoding="utf-8")
    assert release.legacy_methods(evidence) == ["tvm.npv"]
    evidence.write_text("specs: {}\nlegacy: []\n", encoding="utf-8")
    assert release.legacy_methods(evidence) == []
    assert release.legacy_methods() == [], "the repository's legacy list must be empty"


def test_a_code_added_in_a_later_version_blocks_the_release() -> None:
    entries = [
        {"code": "FM-E001", "added_in": "0.1.0-alpha.1"},
        {"code": "FM-E028", "added_in": "0.1.0"},
    ]
    assert release.codes_added_later("0.1.0", entries) == []
    assert release.codes_added_later("0.1.0-alpha.2", entries) == ["FM-E028 (0.1.0)"]


def test_the_catalogue_names_only_released_or_planned_versions() -> None:
    for entry in release.catalogue_entries():
        assert release.SEMVER.match(entry["added_in"]), entry


def test_a_schema_version_dated_after_the_release_blocks_it(tmp_path: Path) -> None:
    """ADR 0020 decision 3: every `introduced_in` is `unreleased` (stamped by the bump) or a
    release up to the one being made; anything else would be published as it is."""
    snap = release.load_script("schema_snapshots")
    history = snap.schema_history()
    snap.write_history(history, tmp_path)
    assert release.misdated_schema_versions("0.1.0", tmp_path) == []
    versions = history["methods"]["tvm.npv"]["versions"]
    versions["1"]["introduced_in"] = "0.2.0"  # a later release than the one being made
    versions["2"]["introduced_in"] = "soon"  # not a release
    versions["3"]["introduced_in"] = snap.UNRELEASED  # stamped by version.py bump: allowed
    snap.write_history(history, tmp_path)
    assert release.misdated_schema_versions("0.1.0", tmp_path) == [
        "tvm.npv/v1.json (introduced_in 0.2.0)",
        "tvm.npv/v2.json (introduced_in soon)",
    ]
    assert release.misdated_schema_versions("0.2.0", tmp_path) == [
        "tvm.npv/v2.json (introduced_in soon)"
    ]


def test_one_pattern_of_release_versions() -> None:
    """release.py and schema_snapshots.py share the pattern of `_common.py`."""
    snap = release.load_script("schema_snapshots")
    assert release.SEMVER is snap.SEMVER
    assert not release.SEMVER.match("1.2.0-dev.1")
