"""Version ordering and release checks of scripts/release.py."""

from __future__ import annotations

import importlib.util
import io
import json
import re
import sys
import tomllib
import zipfile
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

import pytest

ROOT = Path(__file__).resolve().parents[3]
_spec = importlib.util.spec_from_file_location("release", ROOT / "scripts/release.py")
assert _spec and _spec.loader
release = importlib.util.module_from_spec(_spec)
sys.modules["release"] = release  # dataclasses resolve types through sys.modules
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


def test_release_versions_match_the_grammar_of_the_cli() -> None:
    """The cases that pin the version grammar of `fairmark verify` (SPEC-0008 R31) are those of
    this script: one grammar for the release and its Python spelling."""
    cases = json.loads(
        (ROOT / "crates/fairmark-cli/tests/fixtures/release_versions.json").read_text(
            encoding="utf-8"
        )
    )
    for semver, python in cases["valid"]:
        assert version_script.pep440(semver) == python
    for bad in cases["invalid"]:
        with pytest.raises(SystemExit):
            version_script.pep440(bad)
        assert not release.SEMVER.match(bad), bad
    for semver, _ in cases["valid"]:
        assert release.SEMVER.match(semver), semver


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
    """release.py, schema_snapshots.py and version.py share the grammar of `_common.py`, and
    the stricter check of a tagged release on top of it (review of #532)."""
    snap = release.load_script("schema_snapshots")
    assert release.is_release is snap.is_release
    assert version_script.SEMVER.pattern == release.SEMVER.pattern
    assert not release.SEMVER.match("1.2.0-dev.1")
    # A tag or a stamp writes the number of its pre-release; the grammar alone does not need it.
    assert release.SEMVER.match("1.0.0-rc") and not release.is_release("1.0.0-rc")
    assert release.is_release("1.0.0-rc.1") and release.is_release("1.0.0")


# ADR 0021 D6: the release reads the mutation results that already exist. The GitHub API is
# replaced by recorded answers; no test touches the network.

SINCE = datetime(2026, 12, 1, tzinfo=UTC)
CORE = "crates/fairmark-core/src/dcf.rs"
CHECK = "Mutation%20testing%20%C2%B7%20changed%20lines%20of%20the%20core%20%2F%20Summary"


class RecordedApi:
    """GET answers by path; pages beyond those recorded are empty."""

    def __init__(self, answers: dict[str, Any], blobs: dict[str, bytes] | None = None) -> None:
        self.answers, self.blobs = answers, blobs or {}
        self.calls: list[str] = []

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
    return {
        "number": number,
        "merged_at": merged,
        "updated_at": updated,
        "merge_commit_sha": None if merged is None else f"m{number}",
        "head": {"sha": sha},
    }


PULLS = "repos/o/r/pulls?state=closed&base=main&sort=updated&direction=desc&per_page=100&page=1"


def files(number: int) -> str:
    return f"repos/o/r/pulls/{number}/files?per_page=100&page=1"


def checks(sha: str) -> str:
    return f"repos/o/r/commits/{sha}/check-runs?check_name={CHECK}&app_id=15368&per_page=100"


# ---- nightly runs on main (ADR 0021, amendment of 2026-12-21)

# A linear history of main: c0 is the tag, c9 the release commit; commits c3, c5 and c8 change
# the core.
HISTORY = [f"c{i}" for i in range(10)]
CORE_COMMITS = {"c3", "c5", "c8"}
NIGHTLY = (
    "repos/o/r/actions/workflows/mutants-nightly.yml/runs"
    "?branch=main&status=completed&per_page=100&page=1"
)


def is_ancestor(a: str, b: str) -> bool:
    return HISTORY.index(a) <= HISTORY.index(b)


def core_changed(a: str, b: str) -> bool:
    return any(c in CORE_COMMITS for c in HISTORY[HISTORY.index(a) + 1 : HISTORY.index(b) + 1])


def nightly_run(run_id: int, created: str, head: str, conclusion: str = "success") -> dict:
    return {
        "id": run_id,
        "created_at": created,
        "head_sha": head,
        "conclusion": conclusion,
        "html_url": f"https://github.com/o/r/actions/runs/{run_id}",
    }


def nightly_result(base: str, head: str, unexplained: list[str] | None = None) -> dict:
    return result_json("nightly", unexplained or [], kind="nightly", base=base, commit=head)


def nightly(
    runs: list[dict[str, Any]],
    results: dict[int, dict[str, Any] | None],
    local: list[dict[str, Any]] | None = None,
    release_commit: str = "c9",
) -> Any:
    answers: dict[str, Any] = {NIGHTLY: {"workflow_runs": runs}}
    blobs: dict[str, bytes] = {}
    for run_id, data in results.items():
        answers[artifacts(run_id)] = artifact(run_id * 10) if data else {"artifacts": []}
        if data:
            blobs[zip_path(run_id * 10)] = zipped(data)
    api = RecordedApi(answers, blobs)
    return release.nightly_mutation_gaps(
        api, api.download, "o/r", SINCE, "c0", release_commit, is_ancestor, core_changed,
        local or [],
    )  # fmt: skip


def test_clean_nightly_runs_cover_every_core_change_since_the_tag() -> None:
    runs = [
        nightly_run(2, "2026-12-09T03:17:00Z", "c9"),
        nightly_run(1, "2026-12-05T03:17:00Z", "c4"),
    ]
    report = nightly(runs, {2: nightly_result("c4", "c9"), 1: nightly_result("c0", "c4")})
    assert (report.runs, report.covered_to, report.problems) == (2, "c9", [])


def test_a_core_change_after_the_last_clean_nightly_needs_a_final_run() -> None:
    runs = [nightly_run(1, "2026-12-05T03:17:00Z", "c4")]
    report = nightly(runs, {1: nightly_result("c0", "c4")})
    assert report.covered_to == "c4"
    assert report.problems == [
        "core lines changed after c4 (the last commit covered by a clean nightly run) have no "
        "clean mutation run: Prepare release runs the final run, or run the workflow Mutation "
        "testing nightly by hand"
    ]
    # The final run of Prepare release covers c4..c9.
    assert (
        nightly(runs, {1: nightly_result("c0", "c4")}, local=[nightly_result("c4", "c9")]).problems
        == []
    )
    # Without a core change after c4 nothing is missing.
    assert nightly(runs, {1: nightly_result("c0", "c4")}, release_commit="c4").problems == []


def test_a_failed_nightly_must_be_followed_by_a_clean_run_covering_it() -> None:
    survivor = "crates/fairmark-core/src/a.rs:1: replace + with - in f"
    failed = nightly_run(2, "2026-12-06T03:17:00Z", "c6", conclusion="failure")
    first = nightly_run(1, "2026-12-05T03:17:00Z", "c4")
    report = nightly(
        [failed, first], {2: nightly_result("c4", "c6", [survivor]), 1: nightly_result("c0", "c4")}
    )
    assert report.problems == [
        "nightly run https://github.com/o/r/actions/runs/2 (2026-12-06) on c6 failed and no later "
        "clean run covers it: fix the cause, then run the workflow Mutation testing nightly",
        "core lines changed after c4 (the last commit covered by a clean nightly run) have no "
        "clean mutation run: Prepare release runs the final run, or run the workflow Mutation "
        "testing nightly by hand",
    ]
    # The next clean run starts again from c4, the head of the last clean run, and covers c6.
    fixed = nightly_run(3, "2026-12-07T03:17:00Z", "c9")
    results = {
        3: nightly_result("c4", "c9"),
        2: nightly_result("c4", "c6", [survivor]),
        1: nightly_result("c0", "c4"),
    }
    assert nightly([fixed, failed, first], results).problems == []
    # A later clean run from a newer base does not cover the failed range.
    late = nightly_run(3, "2026-12-07T03:17:00Z", "c9")
    results[3] = nightly_result("c6", "c9")
    assert (
        "on c6 failed and no later clean run covers it"
        in nightly([late, failed, first], results).problems[0]
    )


def test_a_clean_run_whose_result_expired_leaves_a_gap() -> None:
    runs = [
        nightly_run(2, "2026-12-09T03:17:00Z", "c9"),
        nightly_run(1, "2026-12-05T03:17:00Z", "c4"),
    ]
    report = nightly(runs, {2: None, 1: nightly_result("c0", "c4")})
    assert report.problems[0] == (
        "nightly run https://github.com/o/r/actions/runs/2 (2026-12-09): no readable result "
        "(artifact expired or never written); its range is not counted"
    )
    assert report.covered_to == "c4"


def test_no_core_change_since_the_tag_needs_no_nightly_run() -> None:
    report = nightly([], {}, release_commit="c2")
    assert (report.runs, report.problems) == (0, [])


# ---- the full OS matrix on the release commit

CI_RUNS = "repos/o/r/actions/runs?head_sha=c9&per_page=100"


def ci_jobs(run_id: int) -> str:
    return f"repos/o/r/actions/runs/{run_id}/jobs?per_page=100&page=1"


def matrix_run(run_id: int, name: str = "CI", event: str = "push") -> dict[str, object]:
    return {"id": run_id, "name": name, "event": event, "conclusion": "success"}


def test_the_release_commit_needs_the_full_os_matrix_green() -> None:
    names = release.python_matrix_jobs()
    assert "Python 3.12 · windows-latest" in names and "Python 3.15 · macos-15" in names
    jobs = [{"name": n, "conclusion": "success"} for n in names]
    ok = RecordedApi({CI_RUNS: {"workflow_runs": [matrix_run(7)]}, ci_jobs(7): {"jobs": jobs}})
    assert release.os_matrix_gaps(ok, "o/r", "c9") == []
    jobs[0] = {"name": names[0], "conclusion": "skipped"}
    missing = RecordedApi(
        {CI_RUNS: {"workflow_runs": [matrix_run(7)]}, ci_jobs(7): {"jobs": jobs[:-1]}}
    )
    assert release.os_matrix_gaps(missing, "o/r", "c9") == [
        f"{names[0]}: skipped",
        f"{names[-1]}: not run",
    ]
    none = RecordedApi({CI_RUNS: {"workflow_runs": []}})
    assert release.os_matrix_gaps(none, "o/r", "c9") == ["no run of CI or Prepare release on c9"]


def test_macos_counts_from_prepare_release_or_a_manual_ci_run() -> None:
    """ADR 0021, amendment of 2026-12-22 (#518): the push run of main has no macOS job; the
    macOS jobs succeed in Prepare release, or in CI run by hand, on the same commit."""
    names = release.python_matrix_jobs()
    macos = [n for n in names if "macos" in n]
    others = [n for n in names if n not in macos]
    assert macos and others
    push = [{"name": n, "conclusion": "success"} for n in others]
    green = [{"name": n, "conclusion": "success"} for n in macos]
    for source in (
        matrix_run(8, "Prepare release", "workflow_dispatch"),
        matrix_run(8, event="workflow_dispatch"),
    ):
        api = RecordedApi(
            {
                CI_RUNS: {"workflow_runs": [source, matrix_run(7)]},  # newest first
                ci_jobs(8): {"jobs": green},
                ci_jobs(7): {"jobs": push},
            }
        )
        assert release.os_matrix_gaps(api, "o/r", "c9") == [], source
    # Without the macOS run, each macOS job is reported as not run.
    only_push = RecordedApi(
        {CI_RUNS: {"workflow_runs": [matrix_run(7)]}, ci_jobs(7): {"jobs": push}}
    )
    assert release.os_matrix_gaps(only_push, "o/r", "c9") == [f"{n}: not run" for n in macos]


def test_a_job_is_green_when_it_succeeded_in_any_counted_run() -> None:
    names = release.python_matrix_jobs()
    target = names[-1]
    green = [{"name": n, "conclusion": "success"} for n in names]
    cancelled = [{"name": target, "conclusion": "cancelled"}]
    # A newer cancelled attempt does not hide an older success, and the reverse.
    for newest, older in ((cancelled, green), (green, cancelled)):
        api = RecordedApi(
            {
                CI_RUNS: {
                    "workflow_runs": [matrix_run(9, event="workflow_dispatch"), matrix_run(7)]
                },
                ci_jobs(9): {"jobs": newest},
                ci_jobs(7): {"jobs": older},
            }
        )
        assert release.os_matrix_gaps(api, "o/r", "c9") == []
    # With no success anywhere, the conclusion of the newest run is reported.
    failing = RecordedApi(
        {
            CI_RUNS: {"workflow_runs": [matrix_run(9, event="workflow_dispatch"), matrix_run(7)]},
            ci_jobs(9): {"jobs": cancelled},
            ci_jobs(7): {"jobs": [{"name": target, "conclusion": "failure"}, *green[:-1]]},
        }
    )
    assert release.os_matrix_gaps(failing, "o/r", "c9") == [f"{target}: cancelled"]
    unfinished = RecordedApi(
        {
            CI_RUNS: {"workflow_runs": [matrix_run(7)]},
            ci_jobs(7): {"jobs": [{"name": target, "conclusion": None}, *green[:-1]]},
        }
    )
    assert release.os_matrix_gaps(unfinished, "o/r", "c9") == [f"{target}: not finished"]


def test_pull_request_and_other_runs_do_not_count() -> None:
    """A pull request run tests a merge commit, and other workflows have no Python matrix: their
    jobs never count, even under a matching name."""
    names = release.python_matrix_jobs()
    green = [{"name": n, "conclusion": "success"} for n in names]
    for run in (
        matrix_run(7, event="pull_request"),
        matrix_run(7, "Prepare release", "push"),
        matrix_run(7, "Release", "workflow_dispatch"),
    ):
        api = RecordedApi({CI_RUNS: {"workflow_runs": [run]}, ci_jobs(7): {"jobs": green}})
        assert release.os_matrix_gaps(api, "o/r", "c9") == [
            "no run of CI or Prepare release on c9"
        ], run


# ---- weekly slices

SRC = "crates/fairmark-core/src/"


@pytest.fixture(autouse=True)
def core_tree(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """The slices of these tests cover a.rs to d.rs of a source tree of their own."""
    src = tmp_path / "src"
    src.mkdir()
    for name in "abcd":
        (src / f"{name}.rs").write_text("", encoding="utf-8")
    # The module that defined the Slice class of SLICES: another test file may have loaded a
    # second copy of scripts/mutants.py under the same name since.
    monkeypatch.setitem(type(SLICES[0]).paths.__globals__, "SRC", src)


SLICES = [
    release.load_script("mutants").Slice(name, (f"{name}.rs",)) for name in ("a", "b", "c", "d")
]


def result_json(label: str, unexplained: list[str], complete: bool = True, **extra: Any) -> dict:
    data = {
        "version": 1,
        "slice_index": 0,
        "slice_label": label,
        "files": [f"crates/fairmark-core/src/{label}.rs"],
        "commit": "abc",
        "coverage_complete": complete,
        "baseline_ok": True,
        "counts": {},
        "unexplained": unexplained,
    }
    data.update(extra)
    return data


def zipped(data: Any, name: str = "result.json") -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr(name, data if isinstance(data, (str, bytes)) else json.dumps(data))
    return buf.getvalue()


def result_zip(label: str, unexplained: list[str], complete: bool = True) -> bytes:
    return zipped(result_json(label, unexplained, complete))


RUNS = (
    "repos/o/r/actions/workflows/mutants.yml/runs?branch=main&status=completed&per_page=100&page=1"
)


def weekly_run(run_id: int, created: str, event: str = "schedule", title: str = "") -> dict:
    return {
        "id": run_id,
        "created_at": created,
        "event": event,
        "head_sha": f"h{run_id}",
        "display_title": title or "Mutation testing",
        "html_url": f"https://github.com/o/r/actions/runs/{run_id}",
    }


def artifacts(run_id: int) -> str:
    return f"repos/o/r/actions/runs/{run_id}/artifacts?name=mutants-result"


def artifact(art_id: int, expired: bool = False) -> dict[str, Any]:
    return {"artifacts": [{"id": art_id, "expired": expired}]}


def zip_path(art_id: int) -> str:
    return f"repos/o/r/actions/artifacts/{art_id}/zip"


def weekly(
    answers: dict[str, Any],
    blobs: dict[str, bytes],
    rotation: dict[str, list[Any]] | None = None,
) -> Any:
    api = RecordedApi(answers, blobs)

    def rotation_at(sha: str) -> list[Any]:
        return (rotation or {}).get(sha, SLICES)

    return release.weekly_mutation_gaps(api, api.download, "o/r", SINCE, SLICES, rotation_at)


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
    report = weekly(answers, blobs)
    assert (report.runs, report.slices) == (3, 2)
    assert report.problems == [
        "slice 'b': coverage incomplete or baseline failed in "
        "https://github.com/o/r/actions/runs/3 (2026-12-14): re-run the slice"
    ]
    blobs[zip_path(40)] = result_zip("a", [survivor])
    blobs[zip_path(30)] = result_zip("b", [])
    assert weekly(answers, blobs).problems == [
        "slice 'a': 1 unexplained missed mutant(s) in https://github.com/o/r/actions/runs/4 "
        f"(2026-12-15): {survivor}; fix them, then re-run the slice"
    ]


def test_no_weekly_run_since_the_tag_is_a_failure() -> None:
    report = weekly({RUNS: {"workflow_runs": [weekly_run(1, "2026-11-30T01:41:00Z")]}}, {})
    assert (report.runs, report.slices) == (0, 0)
    assert report.problems == [
        "no weekly run of Mutation testing on main since the tag: run the workflow (input "
        "slice) before the release"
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
    assert weekly(answers, blobs).problems == [
        "slice 'c': https://github.com/o/r/actions/runs/2 (2026-12-07) has no readable result "
        "(artifact expired or never written): re-run slice 2 (workflow Mutation testing, input "
        "slice)"
    ]
    # A newer result of slice c (a manual re-run) supersedes the run without a result.
    blobs[zip_path(30)] = result_zip("c", [])
    assert weekly(answers, blobs).problems == []


def test_a_run_without_a_result_is_attributed_with_the_rotation_of_its_commit() -> None:
    """The rotation had 3 slices when run 2 ran: week 2970 mod 3 = 0 is slice "a" there, not
    "c" as the current rotation of 4 would say."""
    answers: dict[str, Any] = {
        RUNS: {"workflow_runs": [weekly_run(2, "2026-12-07T01:41:00Z")]},
        artifacts(2): {"artifacts": []},
    }
    problems = weekly(answers, {}, rotation={"h2": SLICES[:3]}).problems
    assert problems == [
        "slice 'a': https://github.com/o/r/actions/runs/2 (2026-12-07) has no readable result "
        "(artifact expired or never written): re-run slice 0 (workflow Mutation testing, input "
        "slice)"
    ]


@pytest.mark.parametrize("title", ["Mutation testing · slice 1", "Mutation testing · slice  1 "])
def test_a_manual_run_of_one_slice_is_attributed_by_its_run_name(title: str) -> None:
    answers: dict[str, Any] = {
        RUNS: {
            "workflow_runs": [weekly_run(6, "2026-12-14T01:41:00Z", "workflow_dispatch", title)]
        },
        artifacts(6): artifact(60, expired=True),
    }
    assert weekly(answers, {}).problems == [
        "slice 'b': https://github.com/o/r/actions/runs/6 (2026-12-14) has no readable result "
        "(artifact expired or never written): re-run slice 1 (workflow Mutation testing, input "
        "slice)"
    ]


def test_a_slice_no_longer_in_the_rotation_is_reported_never_dropped() -> None:
    survivor = "crates/fairmark-core/src/a.rs:1: replace + with - in f"
    old = result_json("a (part 1 of 3)", [survivor], files=[f"{SRC}a.rs"])
    answers: dict[str, Any] = {
        RUNS: {
            "workflow_runs": [
                weekly_run(3, "2026-12-14T01:41:00Z"),
                weekly_run(2, "2026-12-07T01:41:00Z"),
            ]
        },
        artifacts(3): artifact(30),
        artifacts(2): artifact(20),
    }
    blobs = {zip_path(30): result_zip("d", []), zip_path(20): zipped(old)}
    report = weekly(answers, blobs)
    assert report.problems == [
        "slice 'a (part 1 of 3)' is no longer in the rotation and its latest run "
        "https://github.com/o/r/actions/runs/2 (2026-12-07) is not clean: re-run the slices that "
        "now cover its files: 'a'"
    ]
    # A clean newer run of every slice that now covers its files supersedes it.
    blobs[zip_path(30)] = result_zip("a", [])
    report = weekly(answers, blobs)
    assert report.problems == []
    assert report.notes == [
        "slice 'a (part 1 of 3)' is no longer in the rotation; superseded by newer clean runs"
    ]
    # A clean result of a slice no longer in the rotation is reported, not counted as a problem.
    blobs[zip_path(20)] = zipped(result_json("a (part 1 of 3)", [], files=[f"{SRC}a.rs"]))
    assert weekly(answers, blobs).notes == [
        "slice 'a (part 1 of 3)' is no longer in the rotation; its latest run is clean"
    ]


@pytest.mark.parametrize(
    ("blob", "reason"),
    [
        (b"not a zip", "not a zip archive"),
        (zipped({}, name="other.json"), "no result.json in the artifact"),
        (zipped("{"), "malformed JSON"),
        (zipped([]), "not a JSON object"),
        (zipped({"version": 2}), "version 2, expected 1"),
        (zipped({"version": 1}), "missing keys"),
        (zipped(result_json("a", [], coverage_complete="yes")), "coverage_complete must be"),
        (zipped(result_json("", [])), "slice_label must be a non-empty string"),
        (zipped(" " * (1024 * 1024 + 1)), "larger than 1048576 bytes"),
    ],
)
def test_an_unreadable_result_is_a_problem_with_its_reason(blob: bytes, reason: str) -> None:
    with pytest.raises(release.ResultError, match=reason):
        release.read_result(blob)
    answers: dict[str, Any] = {
        RUNS: {"workflow_runs": [weekly_run(3, "2026-12-14T01:41:00Z")]},
        artifacts(3): artifact(30),
    }
    problems = weekly(answers, {zip_path(30): blob}).problems
    assert len(problems) == 1 and reason in problems[0] and "slice 'd'" in problems[0]


def test_every_failure_of_the_mutation_checks_is_recorded_and_the_others_still_run(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setattr(release, "tag_time", lambda tag: SINCE)
    results: list[tuple[bool, str]] = []

    def api(path: str) -> Any:
        return None  # an empty answer

    release.mutation_checks("0.1.0", lambda ok, text: results.append((ok, text)), api=api,
                            download=lambda path: b"", rotation_at=lambda sha: SLICES,
                            current=SLICES, release_commit="c9", nightly_local=[])  # fmt: skip
    assert [ok for ok, _ in results] == [False, False, False]
    assert all("could not be checked" in text for _, text in results)
    assert any("TypeError" in text for _, text in results)


def test_the_slice_of_a_week_matches_the_rotation_of_mutants_py() -> None:
    mutants = release.load_script("mutants")
    day = datetime(2026, 12, 7, tzinfo=UTC)
    assert release.week_slice(day, len(SLICES)) == mutants.week_number(day.date()) % len(SLICES)


def test_the_rotation_of_a_commit_is_read_from_git() -> None:
    """The slices of budget.toml as committed at a commit, not as in the working tree."""
    mutants = release.load_script("mutants")
    committed = release.git("show", "HEAD:tests/mutants/budget.toml", cwd=release.ROOT)
    want = [s.label for s in mutants.slices_from(tomllib.loads(committed))]
    assert [s.label for s in release.rotation_at_commit("HEAD")] == want
    assert want


def test_a_final_result_file_is_read_with_the_same_validation() -> None:
    raw = json.dumps(nightly_result("c4", "c9")).encode()
    assert release.read_result(release._zip_bytes(raw))["kind"] == "nightly"
    with pytest.raises(release.ResultError, match="malformed JSON"):
        release.read_result(release._zip_bytes(b"{"))


def test_the_release_pull_request_comes_from_the_branch_the_os_matrix_runs_on() -> None:
    """ADR 0021, amendment of 2026-12-21: Windows and macOS run on pull requests only from
    release branches; Prepare release opens the release pull request from such a branch, so the
    release pull request always runs the full OS matrix before the tag."""
    import yaml

    prefix = release.RELEASE_BRANCH_PREFIX
    prepare = (ROOT / ".github/workflows/prepare-release.yml").read_text(encoding="utf-8")
    assert f'git switch -c "{prefix}v$VERSION"' in prepare
    ci = yaml.safe_load((ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8"))
    condition = f"startsWith(github.head_ref, '{prefix}')"
    for job_id in ("python-windows-312", "python-windows-315", "python-macos"):
        assert condition in ci["jobs"][job_id]["if"], job_id


def workflow(name: str) -> dict[str, Any]:
    import yaml

    data: dict[str, Any] = yaml.safe_load(
        (ROOT / ".github/workflows" / name).read_text(encoding="utf-8")
    )
    return data


def test_macos_runs_at_release_and_on_demand_never_on_pushes() -> None:
    """ADR 0021, amendment of 2026-12-22 (#518): macOS runs on the release pull request, in CI
    run by hand and in Prepare release, on the pinned macos-15 image; never on pushes to main,
    where missing runner capacity turned main red with no failing test."""
    ci = workflow("ci.yml")
    assert "workflow_dispatch" in ci[True]  # PyYAML reads the key `on` as True
    job = ci["jobs"]["python-macos"]
    condition = " ".join(job["if"].split())
    assert condition == (
        "github.event_name == 'workflow_dispatch' || (github.event_name == 'pull_request' && "
        f"startsWith(github.head_ref, '{release.RELEASE_BRANCH_PREFIX}'))"
    )
    assert job["strategy"]["matrix"]["os"] == ["macos-15"]
    # The Windows jobs run on pushes to main as before, and by hand.
    for job_id in ("python-windows-312", "python-windows-315"):
        assert ci["jobs"][job_id]["if"].startswith("github.event_name != 'pull_request' ||")


def test_prepare_release_runs_the_macos_job_of_ci_before_the_readiness_check() -> None:
    """The macOS job of Prepare release is the job of CI: same name, matrix and steps, so the
    readiness check finds it under the names it reads from ci.yml, and the steps are the one
    definition in .github/actions/python-tests."""
    ci = workflow("ci.yml")["jobs"]["python-macos"]
    prepare = workflow("prepare-release.yml")["jobs"]
    job = prepare["python-macos"]
    for key in ("name", "runs-on", "strategy", "steps"):
        assert job[key] == ci[key], key
    assert job["if"] == "github.ref == 'refs/heads/main'"
    assert job["permissions"] == {"contents": "read"} and "environment" not in job
    assert "python-macos" in prepare["prepare"]["needs"]
    uses = [step.get("uses", "") for step in job["steps"]]
    assert "./.github/actions/python-tests" in uses
    # Every Python job of CI uses the same steps.
    for job_id, other in workflow("ci.yml")["jobs"].items():
        if job_id.startswith("python"):
            assert other["steps"] == ci["steps"], job_id


def test_the_counted_python_jobs_run_the_full_adapter_matrix() -> None:
    """The Python test jobs counted on the release commit set FAIRMARK_FULL_ADAPTER_MATRIX to 1:
    the action holds the expression, and no counted run is a pull request (ADR 0022,
    clarification of 2026-12-23)."""
    assert release.full_adapter_matrix_gaps() == []
    assert all(event != "pull_request" for _, event in release.OS_MATRIX_RUNS)


@pytest.mark.parametrize(
    ("line", "found"),
    [("      FAIRMARK_FULL_ADAPTER_MATRIX: '0'\n", "'0'"), ("", "None")],
)
def test_a_changed_full_adapter_matrix_line_fails_the_readiness(
    tmp_path: Path, line: str, found: str
) -> None:
    action = tmp_path / "action.yml"
    sample = f'        FAIRMARK_FULL_LOAN_SAMPLE: "{release.FULL_ADAPTER_MATRIX_EXPRESSION}"\n'
    action.write_text(
        "runs:\n  using: composite\n  steps:\n    - run: uv run pytest\n      shell: bash\n"
        "      env:\n        OTHER: '1'\n" + sample + line.replace("      F", "        F"),
        encoding="utf-8",
    )
    gaps = release.full_adapter_matrix_gaps(action)
    assert gaps == [f"action.yml: FAIRMARK_FULL_ADAPTER_MATRIX is {found}, not the full matrix"]


@pytest.mark.parametrize(
    ("line", "found"),
    [("        FAIRMARK_FULL_LOAN_SAMPLE: '1'\n", "'1'"), ("", "None")],
)
def test_a_changed_full_loan_sample_line_fails_the_readiness(
    tmp_path: Path, line: str, found: str
) -> None:
    """The full sample of the round trip of SPEC-0009 AC3 is required where the full adapter
    matrix is: the same step, the same expression (security review of pull request #570)."""
    action = tmp_path / "action.yml"
    matrix = f'        FAIRMARK_FULL_ADAPTER_MATRIX: "{release.FULL_ADAPTER_MATRIX_EXPRESSION}"\n'
    action.write_text(
        "runs:\n  using: composite\n  steps:\n    - run: uv run pytest\n      shell: bash\n"
        "      env:\n" + matrix + line,
        encoding="utf-8",
    )
    gaps = release.full_adapter_matrix_gaps(action)
    assert gaps == [f"action.yml: FAIRMARK_FULL_LOAN_SAMPLE is {found}, not the full sample"]
