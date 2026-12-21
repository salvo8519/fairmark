"""The mutation results of main, read one way by every user (ADR 0021, amendment of 2026-12-21).

The nightly run (`scripts/mutants.py nightly-base`), the final run of Prepare release and
`scripts/release.py ready` all ask the same question: up to which commit of main is every line
of the core mutation-tested clean? This module is the one answer, so "the clean base" has one
meaning:

- `read_result` reads and validates the result file of a run (`scripts/mutants.py summary
  --json`), from its artifact `mutants-result`; `latest_result` takes the newest artifact of a
  run (a re-run attempt replaces the result);
- `read_nightly_runs` lists the completed nightly runs of main since a time, with their results;
- `covered_to` follows the clean intervals (base, head) of those runs from a start commit (the
  last release tag): an interval extends the covered range when its base is in the range, by
  git ancestry. A run whose base is not in the range (a manual run over another range) never
  moves it.

The standard library only, and the GitHub CLI through `_common`: it runs in workflow jobs with
`python3`, before any dependency is installed.
"""

from __future__ import annotations

import io
import json
import subprocess
import zipfile
from collections.abc import Callable, Iterable, Iterator
from dataclasses import dataclass
from datetime import datetime
from pathlib import Path
from typing import Any

import _common
from _common import ROOT, GhApiError
from _common import gh_api as gh_api  # re-exported: the API of scripts/mutants.py nightly-base

CORE_SRC = "crates/fairmark-core/src/"
NIGHTLY_WORKFLOW = "mutants-nightly.yml"
RESULT_ARTIFACT = "mutants-result"
RESULT_FILE = "result.json"
RESULT_VERSION = 1  # RESULT_VERSION of scripts/mutants.py
RESULT_MAX_BYTES = 1024 * 1024
RESULT_KINDS = ("pr", "nightly", "weekly")
PER_PAGE = 100
# The label of the result of a scheduled nightly run (and of a manual run without a range):
# its section of the issue "Mutation survivors on main". A manual run over a range has its own.
NIGHTLY_LABEL = "nightly"

Api = Callable[[str], Any]
Download = Callable[[str], bytes]
Ancestor = Callable[[str, str], bool]


class ResultError(ValueError):
    """A result artifact that cannot be read; the message is the reason."""


# Keys of the result file and their types (scripts/mutants.py write_result).
RESULT_TYPES: dict[str, tuple[type, ...]] = {
    "version": (int,),
    "slice_label": (str,),
    "files": (list,),
    "commit": (str,),
    "coverage_complete": (bool,),
    "baseline_ok": (bool,),
    "unexplained": (list,),
}


def gh_download(path: str) -> bytes:
    """The raw answer of `gh api <path>` (an artifact archive); a failure raises GhApiError."""
    out = subprocess.run([*_common.GH, "api", path], capture_output=True)
    if out.returncode != 0:
        raise GhApiError([path], out.returncode, out.stderr.decode("utf-8", "replace"))
    return out.stdout


def when(text: str) -> datetime:
    """A time of the GitHub API or of git (ISO 8601, `Z` or an offset)."""
    return datetime.fromisoformat(text)


def pages(api: Api, path: str, key_name: str | None = None) -> Iterator[Any]:
    """The items of every page of a list of the REST API, one page at a time."""
    page = 1
    sep = "&" if "?" in path else "?"
    while True:
        answer = api(f"{path}{sep}per_page={PER_PAGE}&page={page}")
        items = answer[key_name] if key_name else answer
        if not isinstance(items, list):
            raise TypeError(f"{path}: expected a list, got {type(items).__name__}")
        yield from items
        if len(items) < PER_PAGE:
            return
        page += 1


def read_result(blob: bytes) -> dict[str, Any]:
    """The result file of a run, from its artifact archive, validated."""
    try:
        with zipfile.ZipFile(io.BytesIO(blob)) as z:
            try:
                info = z.getinfo(RESULT_FILE)
            except KeyError:
                raise ResultError(f"no {RESULT_FILE} in the artifact") from None
            if info.file_size > RESULT_MAX_BYTES:
                raise ResultError(f"{RESULT_FILE} larger than {RESULT_MAX_BYTES} bytes")
            raw = z.read(info)[: RESULT_MAX_BYTES + 1]
    except zipfile.BadZipFile:
        raise ResultError("not a zip archive") from None
    if len(raw) > RESULT_MAX_BYTES:
        raise ResultError(f"{RESULT_FILE} larger than {RESULT_MAX_BYTES} bytes")
    try:
        data = json.loads(raw)
    except (ValueError, UnicodeDecodeError) as err:
        raise ResultError(f"malformed JSON: {err}") from None
    if not isinstance(data, dict):
        raise ResultError("not a JSON object")
    if data.get("version") != RESULT_VERSION:
        raise ResultError(f"version {data.get('version')}, expected {RESULT_VERSION}")
    missing = sorted(set(RESULT_TYPES) - set(data))
    if missing:
        raise ResultError(f"missing keys {missing}")
    for k, types in RESULT_TYPES.items():
        value = data[k]
        # bool is an int in Python: a boolean is accepted only where one is expected.
        if not isinstance(value, types) or (isinstance(value, bool) and bool not in types):
            raise ResultError(f"{k} must be {' or '.join(t.__name__ for t in types)}")
    if not data["slice_label"].strip():
        raise ResultError("slice_label must be a non-empty string")
    if not all(isinstance(x, str) for x in [*data["files"], *data["unexplained"]]):
        raise ResultError("files and unexplained must be lists of strings")
    # Added for the nightly run: a result without them is a weekly one.
    data.setdefault("kind", "weekly")
    data.setdefault("base", "")
    if data["kind"] not in RESULT_KINDS or not isinstance(data["base"], str):
        raise ResultError(f"kind must be one of {list(RESULT_KINDS)} and base a string")
    return data


def clean(data: dict[str, Any]) -> bool:
    return bool(data["coverage_complete"] and data["baseline_ok"] and not data["unexplained"])


def latest_result(
    api: Api, download: Download, repo: str, run_id: int
) -> tuple[dict[str, Any] | None, str]:
    """The result of a run and, without one, the reason. The newest artifact decides: a re-run
    attempt uploads its result again (`overwrite: true` in mutants-run.yml)."""
    found = api(f"repos/{repo}/actions/runs/{run_id}/artifacts?name={RESULT_ARTIFACT}")
    usable = [a for a in found["artifacts"] if not a.get("expired")]
    if not usable:
        return None, "artifact expired or never written"
    newest = max(usable, key=lambda a: (str(a.get("created_at") or ""), int(a["id"])))
    try:
        return read_result(download(f"repos/{repo}/actions/artifacts/{newest['id']}/zip")), ""
    except ResultError as err:
        return None, f"unreadable result: {err}"


@dataclass(frozen=True)
class NightlyRun:
    """A completed nightly run of main and its result."""

    run: dict[str, Any]
    created: datetime
    data: dict[str, Any] | None
    reason: str

    @property
    def clean(self) -> bool:
        return (
            self.run.get("conclusion") == "success"
            and self.data is not None
            and self.data["kind"] == "nightly"
            and clean(self.data)
        )

    @property
    def where(self) -> str:
        return f"{self.run['html_url']} ({self.created.date().isoformat()})"


def read_nightly_runs(api: Api, download: Download, repo: str, since: datetime) -> list[NightlyRun]:
    """The completed nightly runs of main created after `since`, newest first."""
    out = []
    listing = f"repos/{repo}/actions/workflows/{NIGHTLY_WORKFLOW}/runs?branch=main&status=completed"
    for run in pages(api, listing, "workflow_runs"):
        created = when(run["created_at"])
        if created <= since:
            break
        data, reason = latest_result(api, download, repo, int(run["id"]))
        out.append(NightlyRun(run, created, data, reason))
    return out


def intervals(runs: Iterable[NightlyRun]) -> list[tuple[str, str]]:
    """The (base, head) intervals of the clean runs, oldest first."""
    ordered = sorted((r for r in runs if r.clean), key=lambda r: r.created)
    return [(str(r.data["base"]), str(r.data["commit"])) for r in ordered if r.data]


def covered_to(chain: Iterable[tuple[str, str]], start: str, ancestor: Ancestor) -> str:
    """The last commit up to which the intervals cover the core contiguously from `start`.

    An interval extends the covered range when its base is in the range (an ancestor of the
    covered end, or the end itself) and its head is beyond it. The intervals are taken again
    until none extends the range, so an interval that closes a gap counts whatever its order.
    """
    covered = start
    pending = list(chain)
    moved = True
    while moved:
        moved = False
        for base, head in pending:
            if ancestor(base, covered) and not ancestor(head, covered):
                covered = head
                moved = True
    return covered


def is_ancestor(a: str, b: str, repo: Path = ROOT) -> bool:
    """Whether commit `a` is `b` or an ancestor of it. An unknown commit is not: the range it
    would close stays uncovered rather than assumed."""
    out = subprocess.run(
        ["git", "merge-base", "--is-ancestor", a, b], cwd=repo, capture_output=True
    )
    return out.returncode == 0


def core_changed(a: str, b: str, repo: Path = ROOT) -> bool:
    """Whether a file of crates/fairmark-core/src differs between commits `a` and `b`. Any
    other exit of git (an unknown commit: 128) raises: it is never read as a change."""
    out = subprocess.run(
        ["git", "diff", "--quiet", a, b, "--", CORE_SRC], cwd=repo, capture_output=True
    )
    if out.returncode not in (0, 1):
        raise RuntimeError(f"git diff {a} {b}: {out.stderr.decode('utf-8', 'replace').strip()}")
    return out.returncode == 1
