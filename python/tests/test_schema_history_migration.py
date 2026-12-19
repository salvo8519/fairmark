"""The migration to one history per method changed no snapshot and no hash (ADR 0020 decision 8).

`schemas/index.json` is read from the last commit that holds it, found with `git log`. While
nothing under `schemas/` has changed since the commit that deleted it (the migration itself),
the assembled history is that file byte for byte and every snapshot file is the same. Later,
the history may differ from it only as the rules of `--diff-against` allow.

The test needs the full git history: CI runs it in the job that fetches it (`contracts` in
`ci.yml`) with `FAIRMARK_REQUIRE_FULL_HISTORY=1`, which turns a missing history into a failure;
elsewhere, in a shallow clone, it is skipped.
"""

from __future__ import annotations

import io
import os
import subprocess
import tarfile
from pathlib import Path

import pytest
from _common import git, load_script

ROOT = Path(__file__).resolve().parents[2]
snap = load_script("schema_snapshots", ROOT)
LEGACY = f"schemas/{snap.LEGACY_INDEX}"


def full_history() -> bool:
    try:
        return git("rev-parse", "--is-shallow-repository", cwd=ROOT).strip() == "false"
    except (OSError, subprocess.CalledProcessError):
        return False


# Set by the CI step that runs this test: there a shallow clone is an error, never a skip.
REQUIRED = os.environ.get("FAIRMARK_REQUIRE_FULL_HISTORY") == "1"
pytestmark = pytest.mark.skipif(
    not REQUIRED and not full_history(), reason="needs the full git history"
)


def migration() -> tuple[str, str]:
    """(commit that holds the last `schemas/index.json`, commit that deleted it or '')."""
    deleted = git("log", "-1", "--diff-filter=D", "--format=%H", "--", LEGACY, cwd=ROOT).strip()
    return (f"{deleted}^" if deleted else "HEAD"), deleted


def schemas_changed_since(commit: str) -> bool:
    """Whether `schemas/` of the working tree differs from `commit`, untracked files included."""
    changed = subprocess.run(
        ["git", "diff", "--quiet", commit, "--", "schemas"], cwd=ROOT, check=False
    ).returncode
    untracked = git("ls-files", "--others", "--exclude-standard", "--", "schemas", cwd=ROOT)
    return changed != 0 or bool(untracked.strip())


def extract(commit: str, target: Path) -> Path:
    """`schemas/` of `commit`, written below `target`."""
    archive = subprocess.run(
        ["git", "archive", "--format=tar", commit, "schemas"],
        cwd=ROOT,
        check=True,
        capture_output=True,
    ).stdout
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        tar.extractall(target, filter="data")
    return target / "schemas"


def test_the_history_and_the_snapshots_are_those_of_the_last_index(tmp_path: Path) -> None:
    assert full_history(), "FAIRMARK_REQUIRE_FULL_HISTORY=1 but the clone has no full history"
    holder, deleted = migration()
    base = extract(holder, tmp_path)
    old_text = (base / snap.LEGACY_INDEX).read_text(encoding="utf-8")
    at_migration = not deleted or not schemas_changed_since(deleted)
    if at_migration:
        assert snap.dump_index(snap.schema_history()) == old_text
        old_files = sorted(p.relative_to(base) for p in base.glob("*/v*.json"))
        assert old_files, f"no snapshot in {holder}"
        for rel in old_files:
            assert (ROOT / "schemas" / rel).read_bytes() == (base / rel).read_bytes(), rel
    # At the migration and after it: the rules of decision 4, with the legacy reader on the
    # side of the base.
    assert snap.diff_against(base) == 0
