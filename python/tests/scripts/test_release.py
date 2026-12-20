"""Version ordering and release checks of scripts/release.py."""

from __future__ import annotations

import importlib.util
import io
import json
import re
import zipfile
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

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


# ADR 0021 D6: the release reads the mutation results that already exist. The GitHub API is
# replaced by recorded answers; no test touches the network.


SINCE = datetime(2026, 12, 1, tzinfo=UTC)
CORE = "crates/fairmark-core/src/dcf.rs"
CHECK = "Mutation%20testing%20%C2%B7%20changed%20lines%20of%20the%20core%20%2F%20Summary"


class RecordedApi:
    """GET answers by path; pages beyond those recorded are empty."""

    def __init__(self, answers: dict[str, Any], blobs: dict[str, bytes] | None = None) -> None:
        self.answers, self.blobs, self.calls = answers, blobs or {}, []  # type: list[str]

    def __call__(self, path: str) -> Any:
        self.calls.append(path)
        if path in self.answers:
            return self.answers[path]
        later = re.search(r"&page=(\d+)$", path)
        if later and int(later.group(1)) > 1:
            return {"workflow_runs": []} if "/workflows/" in path else []
        raise AssertionError(f"unrecorded GET {path}")

    def download(self, path: str) -> bytes:
        self.calls.append(path)
        return self.blobs[path]


def pull(number: int, merged: str | None, updated: str, sha: str) -> dict[str, Any]:
    return {"number": number, "merged_at": merged, "updated_at": updated, "head": {"sha": sha}}


PULLS = "repos/o/r/pulls?state=closed&base=main&sort=updated&direction=desc&per_page=100&page=1"


def files(number: int) -> str:
    return f"repos/o/r/pulls/{number}/files?per_page=100&page=1"


def checks(sha: str) -> str:
    return f"repos/o/r/commits/{sha}/check-runs?check_name={CHECK}&per_page=100"


def test_every_core_pull_request_merged_since_the_tag_needs_its_mutation_check() -> None:
    api = RecordedApi(
        {
            PULLS: [
                pull(10, "2026-12-10T10:00:00Z", "2026-12-10T10:00:00Z", "a" * 40),  # core, green
                pull(11, "2026-12-09T10:00:00Z", "2026-12-09T10:00:00Z", "b" * 40),  # core, red
                pull(12, "2026-12-08T10:00:00Z", "2026-12-08T10:00:00Z", "c" * 40),  # docs only
                pull(13, None, "2026-12-07T10:00:00Z", "d" * 40),  # closed unmerged
                pull(14, "2026-12-06T10:00:00Z", "2026-12-06T10:00:00Z", "e" * 40),  # core, none
                pull(9, "2026-11-30T10:00:00Z", "2026-11-30T10:00:00Z", "f" * 40),  # before tag
            ],
            files(10): [{"filename": CORE}],
            files(11): [{"filename": "docs/x.md"}, {"filename": CORE}],
            files(12): [{"filename": "docs/x.md"}],
            # A file moved out of the core is a change of the core.
            files(14): [{"filename": "crates/other.rs", "previous_filename": CORE}],
            checks("a" * 40): {"check_runs": [{"conclusion": "success"}]},
            checks("b" * 40): {
                "check_runs": [{"conclusion": "failure"}, {"conclusion": "cancelled"}]
            },
            checks("e" * 40): {"check_runs": []},
        }
    )
    gaps, checked = release.pr_mutation_gaps(api, "o/r", SINCE)
    assert checked == 3
    assert gaps == [
        "#11 (bbbbbbb): no successful check (failure, cancelled)",
        "#14 (eeeeeee): no successful check (none)",
    ]
    assert files(9) not in api.calls  # the listing stops at the tag


def result_zip(label: str, unexplained: list[str], complete: bool = True) -> bytes:
    data = {
        "version": 1,
        "slice_index": 0,
        "slice_label": label,
        "commit": "abc",
        "coverage_complete": complete,
        "baseline_ok": True,
        "counts": {},
        "unexplained": unexplained,
    }
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr("result.json", json.dumps(data))
    return buf.getvalue()


RUNS = (
    "repos/o/r/actions/workflows/mutants.yml/runs?branch=main&status=completed&per_page=100&page=1"
)


def weekly_run(run_id: int, created: str, event: str = "schedule", title: str = "") -> dict:
    return {
        "id": run_id,
        "created_at": created,
        "event": event,
        "display_title": title or "Mutation testing",
        "html_url": f"https://github.com/o/r/actions/runs/{run_id}",
    }


def artifacts(run_id: int) -> str:
    return f"repos/o/r/actions/runs/{run_id}/artifacts?name=mutants-result"


def artifact(art_id: int, expired: bool = False) -> dict[str, Any]:
    return {"artifacts": [{"id": art_id, "expired": expired}]}


def zip_path(art_id: int) -> str:
    return f"repos/o/r/actions/artifacts/{art_id}/zip"


SLICES = ["a", "b", "c", "d"]


def weekly(answers: dict[str, Any], blobs: dict[str, bytes]) -> list[str]:
    api = RecordedApi(answers, blobs)
    found: list[str] = release.weekly_mutation_gaps(api, api.download, "o/r", SINCE, SLICES)
    return found


def test_a_slice_with_survivors_blocks_the_release_until_a_later_clean_run() -> None:
    survivor = "crates/fairmark-core/src/a.rs:1: replace + with - in f"
    answers: dict[str, Any] = {
        RUNS: {
            "workflow_runs": [
                weekly_run(
                    4, "2026-12-15T01:41:00Z", "workflow_dispatch", "Mutation testing · slice 0"
                ),
                weekly_run(3, "2026-12-14T01:41:00Z"),
                weekly_run(2, "2026-12-07T01:41:00Z"),
                weekly_run(1, "2026-11-30T01:41:00Z"),  # before the tag: not read
            ]
        },
        artifacts(4): artifact(40),
        artifacts(3): artifact(30),
        artifacts(2): artifact(20),
    }
    blobs = {
        zip_path(40): result_zip("a", []),
        zip_path(30): result_zip("b", [], complete=False),
        zip_path(20): result_zip("a", [survivor]),
    }
    # Slice a: the survivor of run 2 is superseded by the clean re-run 4. Slice b: incomplete.
    assert weekly(answers, blobs) == [
        "slice 'b': coverage incomplete or baseline failed in "
        "https://github.com/o/r/actions/runs/3 (2026-12-14): re-run the slice"
    ]
    blobs[zip_path(40)] = result_zip("a", [survivor])
    blobs[zip_path(30)] = result_zip("b", [])
    assert weekly(answers, blobs) == [
        "slice 'a': 1 unexplained missed mutant(s) in https://github.com/o/r/actions/runs/4 "
        f"(2026-12-15): {survivor}; fix them, then re-run the slice"
    ]


def test_a_run_without_its_result_fails_unless_a_newer_result_of_its_slice_exists() -> None:
    # 2026-12-07 is in week 2970 since 1970-01-05: slice 2970 mod 4 = 2, "c".
    answers: dict[str, Any] = {
        RUNS: {
            "workflow_runs": [
                weekly_run(3, "2026-12-14T01:41:00Z"),
                weekly_run(2, "2026-12-07T01:41:00Z"),
            ]
        },
        artifacts(3): artifact(30),
        artifacts(2): artifact(20, expired=True),
    }
    blobs = {zip_path(30): result_zip("d", [])}
    assert weekly(answers, blobs) == [
        "slice 'c': https://github.com/o/r/actions/runs/2 (2026-12-07) has no result (artifact "
        "expired or never written): re-run slice 2 (workflow Mutation testing, input slice)"
    ]
    # A newer result of slice c (a manual re-run) supersedes the run without a result.
    blobs[zip_path(30)] = result_zip("c", [])
    assert weekly(answers, blobs) == []


def test_a_manual_run_without_a_slice_in_its_title_is_reported() -> None:
    answers: dict[str, Any] = {
        RUNS: {"workflow_runs": [weekly_run(5, "2026-12-14T01:41:00Z", "workflow_dispatch")]},
        artifacts(5): {"artifacts": []},
    }
    found = weekly(answers, {})
    # A manual run without an index tests the slice of its week (2971 mod 4 = 3), as a
    # scheduled one.
    assert found == [
        "slice 'd': https://github.com/o/r/actions/runs/5 (2026-12-14) has no result (artifact "
        "expired or never written): re-run slice 3 (workflow Mutation testing, input slice)"
    ]


def test_a_manual_run_of_one_slice_is_attributed_by_its_run_name() -> None:
    title = "Mutation testing · slice 1"
    answers: dict[str, Any] = {
        RUNS: {
            "workflow_runs": [weekly_run(6, "2026-12-14T01:41:00Z", "workflow_dispatch", title)]
        },
        artifacts(6): artifact(60, expired=True),
    }
    assert weekly(answers, {}) == [
        "slice 'b': https://github.com/o/r/actions/runs/6 (2026-12-14) has no result (artifact "
        "expired or never written): re-run slice 1 (workflow Mutation testing, input slice)"
    ]


def test_a_result_of_another_version_is_refused() -> None:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr("result.json", json.dumps({"version": 2}))
    answers = {
        RUNS: {"workflow_runs": [weekly_run(3, "2026-12-14T01:41:00Z")]},
        artifacts(3): artifact(30),
    }
    found = weekly(answers, {zip_path(30): buf.getvalue()})
    assert found == [
        "https://github.com/o/r/actions/runs/3 (2026-12-14): result file of version 2, "
        "expected 1 (scripts/mutants.py)"
    ]


def test_the_slice_of_a_week_matches_the_rotation_of_mutants_py() -> None:
    mutants = release.load_script("mutants")
    day = datetime(2026, 12, 7, tzinfo=UTC)
    assert release.week_slice(day, len(SLICES)) == mutants.week_number(day.date()) % len(SLICES)
