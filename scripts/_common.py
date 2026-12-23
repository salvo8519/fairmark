"""Shared helpers of the process scripts in `scripts/` (issue #406).

One definition of each thing the process scripts used to repeat, each with one behaviour:

- `ROOT` and `ROADMAP`: the repository root and the roadmap file;
- `REPO`: `owner/name` of the repository on GitHub;
- `git`: run a git command and return its output; a failure raises
  `subprocess.CalledProcessError`;
- `gh_api` and `gh_pages`: the GitHub REST API through the GitHub CLI; a failure raises
  `GhApiError`, whatever the call;
- `repo_slug` and `origin_repo`: `owner/name` of a GitHub remote;
- `load_script`: import another script of `scripts/` by name, without running its main;
- `load_roadmap`: read `roadmap/roadmap.yaml`;
- `SEMVER` and `release_key`: the versions this project releases (X.Y.Z, or a pre-release
  X.Y.Z-alpha.N, -beta.N, -rc.N) and their order, for the release checks and the schema
  history.

A script that tolerates a failure (a best-effort briefing, a retried call) catches the exception
itself, where the reader of that script can see the choice.

Not used by these scripts, each for a reason:

- the reference oracles `scripts/reference_*.py` stay independent of every other file of the
  repository (constitution VI);
- `scripts/smoke_wheel.py`, and `scripts/version.py` which it loads, run under `python -I`,
  which keeps the scripts directory out of `sys.path`; `version.py` loads this module by its
  path for `SEMVER` alone, so that the grammar of release versions is one.

`scripts/schema_snapshots.py` takes the `schemas/` directory it reads as an argument
(`schema_history(schemas)`): a worktree of the base branch or a tag is read by the script of
this checkout, never by its own copy (ADR 0020).

Standard library only: some scripts run with a bare `python3` (pre-commit, CI). A script finds
this module because Python puts the directory of the script it runs first in `sys.path`; the
tests find it through `pythonpath` in `[tool.pytest.ini_options]`.
"""

from __future__ import annotations

import importlib.util
import json
import os
import re
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from types import ModuleType
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
ROADMAP = ROOT / "roadmap" / "roadmap.yaml"
# The repository a workflow runs in, or the upstream repository on a workstation. Commands that
# act on the checkout's own remote use `origin_repo()` instead.
REPO = os.environ.get("GITHUB_REPOSITORY", "salvo8519/fairmark")


# ---- release versions

# The one grammar of a release version of this project: X.Y.Z, optionally followed by a
# pre-release alpha, beta or rc with an optional .N; every number without leading zeros and of
# at most 9 digits, so that a command built from a version is valid for cargo and pip. Used by
# `scripts/version.py` (loaded by its path, since it runs under `python -I`), `release.py` and
# `schema_snapshots.py`; `fairmark verify` reads the same grammar
# (crates/fairmark-cli/src/verify.rs), and both are pinned by the cases of
# crates/fairmark-cli/tests/fixtures/release_versions.json.
_NUMBER = r"(?:0|[1-9]\d{0,8})"
SEMVER = re.compile(
    rf"^({_NUMBER})\.({_NUMBER})\.({_NUMBER})(?:-((?:alpha|beta|rc)(?:\.{_NUMBER})?))?\Z"
)


def is_release(version: str) -> bool:
    """A version this project tags and stamps: `SEMVER`, with the number of a pre-release
    written (`1.0.0-rc.1`, never `1.0.0-rc`), a stricter check on top of the one grammar."""
    m = SEMVER.match(version)
    return m is not None and (m.group(4) is None or "." in m.group(4))


def release_key(version: str) -> tuple[int, int, int, int, str]:
    """Order of release versions: a pre-release comes before its release. A version that is not
    a release (`is_release`) raises `ValueError`."""
    m = SEMVER.match(version)
    if not m or not is_release(version):
        raise ValueError(version)
    major, minor, patch, pre = m.groups()
    return (int(major), int(minor), int(patch), 0 if pre else 1, pre or "")


# ---- git


def git(*args: str, cwd: Path | None = None) -> str:
    """The standard output of `git <args>`, run in `cwd` (the current directory by default).

    A non-zero exit status raises `subprocess.CalledProcessError`, with git's message in
    `stderr`.
    """
    return subprocess.run(
        ["git", *args], cwd=cwd, capture_output=True, text=True, check=True, encoding="utf-8"
    ).stdout


# ---- GitHub

_SLUG = re.compile(r"github\.com[:/]([^/]+/[^/]+?)(?:\.git)?/?$")


def repo_slug(url: str) -> str | None:
    """`owner/name` of a GitHub remote URL (HTTPS or SSH), or None for any other URL."""
    m = _SLUG.search(url.strip())
    return m.group(1) if m else None


def origin_repo(cwd: Path | None = None) -> str:
    """`owner/name` of the `origin` remote of the repository in `cwd`.

    Raises `ValueError` when `origin` is not on GitHub, and `subprocess.CalledProcessError`
    when there is no `origin`.
    """
    url = git("remote", "get-url", "origin", cwd=cwd).strip()
    slug = repo_slug(url)
    if slug is None:
        raise ValueError(f"the origin remote is not a GitHub repository: {url}")
    return slug


class GhApiError(RuntimeError):
    """A `gh api` call that exited with a non-zero status."""

    def __init__(self, shown: list[str], returncode: int, stderr: str) -> None:
        self.shown, self.returncode, self.stderr = shown, returncode, stderr
        super().__init__(f"gh api {' '.join(shown)} failed: {stderr.strip()}")

    @property
    def reason(self) -> str:
        """The first line of the message of the GitHub CLI, for one-line reports."""
        lines = self.stderr.strip().splitlines()
        return lines[0] if lines else "no reason given"


# The GitHub CLI, as a command line prefix. The tests replace it with a Python stand-in, which
# runs the same way on every operating system (a script on PATH is not found on Windows).
GH: tuple[str, ...] = ("gh",)


def gh_api(
    path: str,
    method: str = "GET",
    *,
    fields: dict[str, str] | None = None,
    payload: Any = None,
) -> Any:
    """Call `gh api <path>` and return the decoded JSON answer, or None for an empty answer.

    `fields` are sent as `-f key=value` (query parameters for GET), `payload` as a JSON body on
    standard input. A failure raises `GhApiError`.
    """
    shown = [path] if method == "GET" and not fields else ["-X", method, path]
    cmd = [*GH, "api", *shown]
    for key, value in (fields or {}).items():
        cmd += ["-f", f"{key}={value}"]
    if payload is not None:
        cmd += ["--input", "-"]
    out = subprocess.run(
        cmd,
        input=json.dumps(payload) if payload is not None else None,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    if out.returncode != 0:
        raise GhApiError(shown, out.returncode, out.stderr)
    return json.loads(out.stdout) if out.stdout.strip() else None


def gh_pages(path: str, fetch: Callable[[str], Any] = gh_api, per_page: int = 100) -> list[Any]:
    """Every item of a paginated list endpoint, not only the first page.

    Explicit `page` parameters, not `gh api --paginate`: that follows links of the form
    `repositories/<id>/...`, which some proxies refuse, and prints one JSON array per page.
    An empty answer ends the list.
    """
    sep = "&" if "?" in path else "?"
    items: list[Any] = []
    page = 1
    while True:
        batch = fetch(f"{path}{sep}per_page={per_page}&page={page}") or []
        items.extend(batch)
        if len(batch) < per_page:
            return items
        page += 1


# ---- Other scripts and files


def load_script(name: str, root: Path = ROOT) -> ModuleType:
    """`<root>/scripts/<name>.py` imported as the module `name`, without running its main.

    The module is registered in `sys.modules` before it runs (a dataclass looks itself up
    there). A module of that name already loaded from the same file is returned as it is. A
    missing file raises `ModuleNotFoundError`, as `import` does.
    """
    path = (root / "scripts" / f"{name}.py").resolve()
    loaded = sys.modules.get(name)
    file = getattr(loaded, "__file__", None)
    if loaded is not None and file and Path(file).resolve() == path:
        return loaded
    spec = importlib.util.spec_from_file_location(name, path)
    if not path.is_file() or spec is None or spec.loader is None:
        raise ModuleNotFoundError(f"cannot load {path}", name=name)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    try:
        spec.loader.exec_module(module)
    except BaseException:
        sys.modules.pop(name, None)
        raise
    return module


def load_roadmap(path: Path = ROADMAP) -> dict[str, Any]:
    """The roadmap file as a mapping; anything else stops the script with its name."""
    import yaml  # not at the top: the scripts that never read the roadmap stay stdlib-only

    data = yaml.safe_load(path.read_text(encoding="utf-8"))
    if not isinstance(data, dict):
        shown = path.relative_to(ROOT) if path.is_relative_to(ROOT) else path
        sys.exit(f"{shown.as_posix()}: not a mapping")
    return data
