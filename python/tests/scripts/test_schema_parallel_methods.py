"""Two branches that each add a method merge without conflict (#335 acceptance criterion 3).

A temporary repository holds a copy of `schemas/`. Two branches each add one synthetic method
with `schema_snapshots.py` as `uv run just generate` runs it, the two methods next to each
other in the order of the history. Both branches merge into `main` without a conflict, and the
merged history holds both methods and passes the check. The same two changes on the layout
before ADR 0020, one `schemas/index.json` for every method, conflict: that is the control.

The methods reference is not committed (ADR 0020 decision 5) and the README lists themes, so
adding a method writes nothing outside `schemas/<method>/`, which the test asserts too.
"""

from __future__ import annotations

import os
import shutil
import subprocess
from collections.abc import Callable
from pathlib import Path
from typing import Any

import pytest
from conftest import GIT_ENV, ROOT, git, load_script

snap = load_script("schema_snapshots")
METHODS = ("zz.alpha", "zz.beta")  # adjacent: one line apart in a single history file


@pytest.fixture(scope="module")
def engine() -> dict[str, tuple[str, str, str]]:
    engine: dict[str, tuple[str, str, str]] = snap.current()
    return engine


def synthetic(method: str) -> tuple[str, str, str]:
    """Version 1 of a method with an empty input and output, as the engine would write it."""
    schema: dict[str, Any] = {"type": "object", "properties": {}}
    return (
        "1",
        snap.dump(snap.snapshot(method, "1", schema)),
        snap.dump(snap.output_snapshot(method, "1", schema)),
    )


def repository(tmp_path: Path) -> Path:
    repo = tmp_path / "repo"
    shutil.copytree(ROOT / "schemas", repo / "schemas")
    git(repo, "init", "-q", "-b", "main")
    git(repo, "add", "-A")
    git(repo, "commit", "-q", "-m", "main")
    return repo


def add_method(
    repo: Path,
    method: str,
    engine: dict[str, tuple[str, str, str]],
    monkeypatch: pytest.MonkeyPatch,
    write: Callable[[], object],
) -> list[str]:
    """On a new branch from `main`, add `method` and commit; the paths the branch changed."""
    git(repo, "switch", "-q", "-c", method, "main")
    monkeypatch.setattr(snap, "SCHEMAS", repo / "schemas")
    monkeypatch.setattr(snap, "current", lambda: {**engine, method: synthetic(method)})
    write()
    git(repo, "add", "-A")
    git(repo, "commit", "-q", "-m", f"add {method}")
    return git(repo, "diff", "--name-only", "main", method).split()


def merge(repo: Path, branch: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["git", "merge", "--no-ff", "-q", "-m", f"merge {branch}", branch],
        cwd=repo,
        env={**os.environ, **GIT_ENV},
        capture_output=True,
        text=True,
        check=False,
    )


def test_two_methods_added_on_two_branches_merge_without_conflict(
    tmp_path: Path, engine: dict[str, tuple[str, str, str]], monkeypatch: pytest.MonkeyPatch
) -> None:
    repo = repository(tmp_path)
    for method in METHODS:
        changed = add_method(repo, method, engine, monkeypatch, snap.write)
        assert sorted(changed) == [
            f"schemas/{method}/{snap.HISTORY}",
            f"schemas/{method}/v1.json",
            f"schemas/{method}/v1.output.json",
        ]
    git(repo, "switch", "-q", "main")
    for method in METHODS:
        result = merge(repo, method)
        assert result.returncode == 0, result.stdout + result.stderr
    monkeypatch.setattr(snap, "current", lambda: {**engine, **{m: synthetic(m) for m in METHODS}})
    history = snap.schema_history(repo / "schemas")
    for method in METHODS:
        assert history["methods"][method]["current"] == "1"
        assert history["methods"][method]["versions"]["1"]["introduced_in"] == snap.UNRELEASED
    assert snap.check() == 0


def test_the_same_methods_conflict_in_a_single_history_file(
    tmp_path: Path, engine: dict[str, tuple[str, str, str]], monkeypatch: pytest.MonkeyPatch
) -> None:
    """The control: one history file for every method, as before ADR 0020."""
    repo = tmp_path / "repo"
    (repo / "schemas").mkdir(parents=True)
    legacy = repo / "schemas" / snap.LEGACY_INDEX
    legacy.write_text(snap.dump_index(snap.schema_history()), encoding="utf-8")
    git(repo, "init", "-q", "-b", "main")
    git(repo, "add", "-A")
    git(repo, "commit", "-q", "-m", "main")

    def write_single_file() -> None:
        history = snap.build_history(snap.current(), snap.schema_history(repo / "schemas"))
        legacy.write_text(snap.dump_index(history), encoding="utf-8")

    for method in METHODS:
        add_method(repo, method, engine, monkeypatch, write_single_file)
    git(repo, "switch", "-q", "main")
    assert merge(repo, METHODS[0]).returncode == 0
    assert merge(repo, METHODS[1]).returncode != 0


def test_generation_leaves_unchanged_snapshots_alone_on_a_crlf_checkout(
    tmp_path: Path, engine: dict[str, tuple[str, str, str]], monkeypatch: pytest.MonkeyPatch
) -> None:
    """A checkout with CRLF line endings (Git for Windows) is not rewritten by generation.

    Only the files of a method whose contract changed are written; the snapshots of every
    other method keep their bytes, whatever their line endings.
    """
    schemas = tmp_path / "schemas"
    shutil.copytree(ROOT / "schemas", schemas)
    before = {}
    for path in schemas.rglob("*.json"):
        crlf = path.read_bytes().replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
        path.write_bytes(crlf)
        before[path] = crlf
    monkeypatch.setattr(snap, "SCHEMAS", schemas)
    monkeypatch.setattr(snap, "current", lambda: {**engine, "zz.alpha": synthetic("zz.alpha")})
    assert snap.write() == 0
    rewritten = sorted(
        p.relative_to(schemas).as_posix() for p, data in before.items() if p.read_bytes() != data
    )
    assert rewritten == []
    added = sorted(
        p.relative_to(schemas).as_posix() for p in schemas.rglob("*.json") if p not in before
    )
    assert added == [f"zz.alpha/{snap.HISTORY}", "zz.alpha/v1.json", "zz.alpha/v1.output.json"]
