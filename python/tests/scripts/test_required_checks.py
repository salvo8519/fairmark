"""The status checks required on main stay in step with the workflows and the ruleset."""

from __future__ import annotations

import importlib.util
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
_spec = importlib.util.spec_from_file_location(
    "required_checks", ROOT / "scripts/required_checks.py"
)
assert _spec and _spec.loader
rc = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(rc)

WORKFLOW = """
name: CI
on:
  push:
    branches: [main]
  pull_request:
jobs:
  rust:
    name: Rust · MSRV 1.88
    runs-on: ubuntu-latest
    steps: [{run: "true"}]
  python:
    name: Python ${{ matrix.python }} · ${{ matrix.os }}
    runs-on: ${{ matrix.os }}
    strategy:
      matrix:
        os: [ubuntu-latest, windows-latest]
        python: ["3.12", "3.15"]
        exclude:
          - {os: windows-latest, python: "3.12"}
    steps: [{run: "true"}]
  deploy:
    name: Deploy
    if: github.event_name != 'pull_request'
    runs-on: ubuntu-latest
    steps: [{run: "true"}]
"""

FILTERED = """
name: Docs
on:
  pull_request:
    paths: ["docs/**"]
jobs:
  build:
    name: Build docs
    runs-on: ubuntu-latest
    steps: [{run: "true"}]
"""


def workflows(tmp_path: Path) -> Path:
    (tmp_path / "ci.yml").write_text(WORKFLOW, encoding="utf-8")
    (tmp_path / "docs.yml").write_text(FILTERED, encoding="utf-8")
    return tmp_path


def test_matrix_names_are_expanded(tmp_path: Path) -> None:
    produced = rc.produced_on_pull_requests(workflows(tmp_path))
    assert {"Python 3.12 · ubuntu-latest", "Python 3.15 · ubuntu-latest"} <= set(produced)
    assert "Python 3.15 · windows-latest" in produced
    assert "Python 3.12 · windows-latest" not in produced  # excluded


def test_jobs_that_never_run_on_pull_requests_do_not_count(tmp_path: Path) -> None:
    produced = rc.produced_on_pull_requests(workflows(tmp_path))
    assert "Deploy" not in produced
    assert "Build docs" not in produced  # path filter: skipped on some pull requests


RELEASE_ONLY = """
name: CI
on:
  pull_request:
jobs:
  windows:
    name: Python 3.12 · windows-latest
    if: github.event_name != 'pull_request' || startsWith(github.head_ref, 'release/')
    runs-on: ${{ matrix.os }}
    strategy:
      matrix:
        os: [windows-latest]
    steps: [{run: "true"}]
  templated:
    name: Python ${{ matrix.python }} · macos-15
    if: >-
      github.event_name == 'workflow_dispatch'
      || (github.event_name == 'pull_request' && startsWith(github.head_ref, 'release/'))
    runs-on: macos-15
    strategy:
      matrix:
        python: ["3.12"]
    steps: [{run: "true"}]
"""


def test_a_static_job_that_runs_only_on_release_pull_requests_still_reports(
    tmp_path: Path,
) -> None:
    """ADR 0021, amendment of 2026-12-21: a job skipped by its condition reports success under
    its name, so a static name skipped on ordinary pull requests and run on release pull
    requests can stay required. A templated name is never expanded when skipped: it cannot."""
    (tmp_path / "ci.yml").write_text(RELEASE_ONLY, encoding="utf-8")
    produced = rc.produced_on_pull_requests(tmp_path)
    assert produced == {"Python 3.12 · windows-latest": "ci.yml"}
    assert rc.skipped_on_ordinary_pull_requests(tmp_path) == {"Python 3.12 · windows-latest"}


def test_only_the_release_branch_condition_counts(tmp_path: Path) -> None:
    """Security review of #513, N1: the condition is matched exactly, not any use of
    github.head_ref."""
    other = RELEASE_ONLY.replace("startsWith(github.head_ref, 'release/')", "github.head_ref != ''")
    (tmp_path / "ci.yml").write_text(other, encoding="utf-8")
    assert rc.produced_on_pull_requests(tmp_path) == {}


def test_a_renamed_job_is_reported(tmp_path: Path) -> None:
    produced = rc.produced_on_pull_requests(workflows(tmp_path))
    problems = rc.check(["Rust · MSRV 1.86", "Python 3.15 · ubuntu-latest"], produced)
    assert len(problems) == 1 and "Rust · MSRV 1.86" in problems[0]


def test_duplicates_are_reported() -> None:
    problems = rc.check(["Area labels", "Area labels"], {"Area labels": "pr.yml"})
    assert problems == ["'Area labels' is listed more than once"]


def test_comparison_with_the_ruleset() -> None:
    assert rc.compare(["A", "B"], {"A", "B"}) == []
    problems = rc.compare(["A", "B"], {"A", "C"})
    assert any("'B' is listed but the ruleset does not require it" in p for p in problems)
    assert any("'C' is required by the ruleset but missing" in p for p in problems)


def test_the_committed_list_matches_the_workflows() -> None:
    assert rc.check(rc.required(), rc.produced_on_pull_requests()) == []


def test_macos_is_never_a_required_check() -> None:
    """ADR 0021, amendment of 2026-12-22 (#518): the macOS jobs run only on release pull
    requests and on demand, with templated names: no pull request reports them, so the ruleset
    cannot require them and an ordinary pull request never waits for a macOS runner."""
    assert not [n for n in rc.produced_on_pull_requests() if "macos" in n]
    assert not [n for n in rc.required() if "macos" in n]
