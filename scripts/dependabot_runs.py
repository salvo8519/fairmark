"""Report Dependabot update runs that did not succeed (issue #471).

A Dependabot run that fails opens no pull request and tells nobody: the weekly update of the
release images failed for a month before it was seen. The weekly maintenance workflow runs

    python3 scripts/dependabot_runs.py check --repo "$GITHUB_REPOSITORY"

which fails when, in the last eight days:

- the newest completed run of a Dependabot job did not succeed (failure, timed out, cancelled,
  startup failure), or
- no Dependabot run completed at all (Dependabot disabled, or `.github/dependabot.yml` invalid).

A job is named `<ecosystem> in <directory>`. Jobs whose directory is no longer in
`.github/dependabot.yml` are left out: an entry that was removed or moved has no newer run, and
its last failure would be reported until it left the window.

Standard library only: the job that runs it installs nothing.
"""

from __future__ import annotations

import argparse
import datetime as dt
import re
import sys
from typing import Any

from _common import ROOT, GhApiError, gh_api

CONFIG = ROOT / ".github" / "dependabot.yml"
WORKFLOW_PATH = "dynamic/dependabot/dependabot-updates"
WINDOW_DAYS = 8  # Dependabot runs weekly; the check runs weekly, two days later
PAGE = 100
PASSED = {"success", "skipped", "neutral"}
DIRECTORY = re.compile(r"""^\s*directory:\s*["']?([^"'\s#]+)""", re.M)
JOB = re.compile(r"^(?P<job>.+ in (?P<directory>/\S*)) - Update #\d+$")


def configured_directories(text: str) -> set[str]:
    """The directories of the update entries of a `dependabot.yml`."""
    return set(DIRECTORY.findall(text))


def normalise(directory: str) -> str:
    """The directory of a run name, written as in the configuration (`/.` is the root)."""
    return "/" if directory == "/." else directory


def problems(runs: list[dict[str, Any]], directories: set[str]) -> list[str]:
    """What to report about the Dependabot runs of the window, one line each."""
    newest: dict[str, dict[str, Any]] = {}
    for run in runs:
        match = JOB.match(str(run.get("name", "")))
        if run.get("path") != WORKFLOW_PATH or run.get("status") != "completed" or not match:
            continue
        if normalise(match["directory"]) not in directories:
            continue
        job = match["job"]
        if job not in newest or run["created_at"] > newest[job]["created_at"]:
            newest[job] = run
    if not newest:
        return [f"no Dependabot update run completed in the last {WINDOW_DAYS} days"]
    return [
        f"{job}: {run['conclusion']} ({run['html_url']})"
        for job, run in sorted(newest.items())
        if run["conclusion"] not in PASSED
    ]


def fetch_runs(repo: str, since: dt.datetime) -> list[dict[str, Any]]:
    """The runs started by Dependabot on the default branch since `since`."""
    answer = gh_api(
        f"repos/{repo}/actions/runs",
        fields={
            "event": "dynamic",
            "created": f">{since:%Y-%m-%dT%H:%M:%SZ}",
            "per_page": str(PAGE),
        },
    )
    runs: list[dict[str, Any]] = answer["workflow_runs"]
    if answer["total_count"] > len(runs):
        raise SystemExit(
            f"{answer['total_count']} runs in the window, more than one page of {PAGE}: "
            "page the request before trusting this check"
        )
    return runs


def check(repo: str) -> int:
    since = dt.datetime.now(dt.UTC) - dt.timedelta(days=WINDOW_DAYS)
    try:
        runs = fetch_runs(repo, since)
    except GhApiError as error:
        print(f"::error::{error}")
        return 1
    found = problems(runs, configured_directories(CONFIG.read_text(encoding="utf-8")))
    for line in found:
        print(f"::error::Dependabot: {line}")
    if not found:
        print("The newest run of every Dependabot job succeeded.")
    return 1 if found else 0


def main() -> None:
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n", 1)[0])
    sub = parser.add_subparsers(dest="cmd", required=True)
    sub.add_parser("check").add_argument("--repo", required=True)
    args = parser.parse_args()
    sys.exit(check(args.repo))


if __name__ == "__main__":
    main()
