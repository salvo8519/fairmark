"""scripts/mutation_results.py: the one definition of the mutation results of main (ADR 0021).

The nightly run, Prepare release and `release.py ready` read the same result artifacts and
compute the same covered range, so "the clean base" has one meaning.
"""

from __future__ import annotations

import io
import json
import subprocess
import zipfile
from pathlib import Path
from typing import Any

import pytest
from conftest import load_script

mr = load_script("mutation_results")

HISTORY = [f"c{i}" for i in range(10)]


def ancestor(a: str, b: str) -> bool:
    return HISTORY.index(a) <= HISTORY.index(b)


def test_covered_to_follows_contiguous_intervals_only() -> None:
    assert mr.covered_to([], "c0", ancestor) == "c0"
    assert mr.covered_to([("c0", "c3"), ("c3", "c6")], "c0", ancestor) == "c6"
    # A gap stops the chain: c4..c9 does not start in the covered range c0..c3.
    assert mr.covered_to([("c0", "c3"), ("c4", "c9")], "c0", ancestor) == "c3"
    # An interval that starts before the covered end and ends after it extends the range.
    assert mr.covered_to([("c0", "c5"), ("c2", "c8")], "c0", ancestor) == "c8"
    # An interval inside the covered range changes nothing.
    assert mr.covered_to([("c0", "c8"), ("c2", "c5")], "c0", ancestor) == "c8"
    # Order matters only through contiguity: a later interval that closes a gap is used.
    assert mr.covered_to([("c3", "c6"), ("c0", "c3")], "c0", ancestor) == "c6"


def result(base: str, head: str, label: str = "nightly", **extra: Any) -> dict[str, Any]:
    data = {
        "version": 1,
        "kind": "nightly",
        "base": base,
        "slice_index": None,
        "slice_label": label,
        "files": [],
        "commit": head,
        "coverage_complete": True,
        "baseline_ok": True,
        "counts": {},
        "unexplained": [],
    }
    data.update(extra)
    return data


def zipped(data: dict[str, Any]) -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr("result.json", json.dumps(data))
    return buf.getvalue()


RUNS = (
    "repos/o/r/actions/workflows/mutants-nightly.yml/runs"
    "?branch=main&status=completed&per_page=100&page=1"
)


def test_the_latest_artifact_of_a_run_is_read() -> None:
    """A re-run attempt uploads the result again (overwrite): the newest artifact decides."""
    answers = {
        RUNS: {
            "workflow_runs": [
                {
                    "id": 5,
                    "created_at": "2026-12-20T03:47:00Z",
                    "conclusion": "success",
                    "head_sha": "c4",
                    "html_url": "u5",
                }
            ]
        },
        "repos/o/r/actions/runs/5/artifacts?name=mutants-result": {
            "artifacts": [
                {"id": 50, "created_at": "2026-12-20T04:00:00Z", "expired": False},
                {"id": 51, "created_at": "2026-12-20T05:00:00Z", "expired": False},
            ]
        },
    }
    blobs = {
        "repos/o/r/actions/artifacts/50/zip": zipped(result("c0", "c4", unexplained=["x"])),
        "repos/o/r/actions/artifacts/51/zip": zipped(result("c0", "c4")),
    }
    since = mr.when("2026-12-01T00:00:00Z")
    (run,) = mr.read_nightly_runs(answers.__getitem__, blobs.__getitem__, "o/r", since)
    assert run.data is not None and mr.clean(run.data) and run.clean


def git(repo: Path, *args: str) -> str:
    return subprocess.run(
        ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", *args],
        cwd=repo, capture_output=True, text=True, check=True,
    ).stdout.strip()  # fmt: skip


def test_core_changed_raises_on_an_unknown_commit(tmp_path: Path) -> None:
    repo = tmp_path / "repo"
    (repo / "crates/fairmark-core/src").mkdir(parents=True)
    git(repo, "init", "-q", "-b", "main")
    (repo / "crates/fairmark-core/src/a.rs").write_text("1\n", encoding="utf-8")
    git(repo, "add", "-A")
    git(repo, "commit", "-q", "-m", "one")
    head = git(repo, "rev-parse", "HEAD")
    assert mr.core_changed(head, head, repo) is False
    with pytest.raises(RuntimeError, match="git diff"):
        mr.core_changed("0" * 40, head, repo)
    assert mr.is_ancestor(head, head, repo)
    assert not mr.is_ancestor("0" * 40, head, repo)
