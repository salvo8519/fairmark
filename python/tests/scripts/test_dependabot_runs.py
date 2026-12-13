"""scripts/dependabot_runs.py: a Dependabot run that did not succeed is reported."""

from __future__ import annotations

from typing import Any

import pytest
from conftest import ROOT, load_script

dependabot_runs = load_script("dependabot_runs")

DIRECTORIES = {"/", "/packaging/release-images"}


def run(job: str, conclusion: str | None, created: str, **changes: Any) -> dict[str, Any]:
    number = created.replace("-", "")
    return {
        "name": f"{job} - Update #{number}",
        "path": dependabot_runs.WORKFLOW_PATH,
        "status": "completed" if conclusion else "in_progress",
        "conclusion": conclusion,
        "created_at": f"{created}T11:31:00Z",
        "html_url": f"https://example.invalid/runs/{number}",
        **changes,
    }


def test_the_newest_run_of_each_job_decides() -> None:
    runs = [
        run("cargo in /.", "failure", "2026-12-05"),
        run("cargo in /.", "success", "2026-12-12"),
        run("docker in /packaging/release-images", "success", "2026-12-05"),
        run("docker in /packaging/release-images", "failure", "2026-12-12"),
    ]
    assert dependabot_runs.problems(runs, DIRECTORIES) == [
        "docker in /packaging/release-images: failure (https://example.invalid/runs/20261212)"
    ]


@pytest.mark.parametrize("conclusion", ["failure", "timed_out", "cancelled", "startup_failure"])
def test_every_conclusion_but_a_pass_is_reported(conclusion: str) -> None:
    found = dependabot_runs.problems([run("pip in /.", conclusion, "2026-12-12")], DIRECTORIES)
    assert found == [f"pip in /.: {conclusion} (https://example.invalid/runs/20261212)"]


def test_a_run_in_progress_does_not_hide_the_failure_before_it() -> None:
    runs = [run("pip in /.", "failure", "2026-12-05"), run("pip in /.", None, "2026-12-12")]
    assert len(dependabot_runs.problems(runs, DIRECTORIES)) == 1


def test_no_completed_run_is_a_problem() -> None:
    expected = ["no Dependabot update run completed in the last 8 days"]
    assert dependabot_runs.problems([], DIRECTORIES) == expected
    assert dependabot_runs.problems([run("pip in /.", None, "2026-12-12")], DIRECTORIES) == expected


def test_a_removed_entry_and_other_dynamic_workflows_are_left_out() -> None:
    runs = [
        run("docker in /.github/release/images", "failure", "2026-12-12"),
        run("pip in /.", "failure", "2026-12-12", path="dynamic/copilot/agent"),
        run("cargo in /.", "success", "2026-12-12"),
    ]
    assert dependabot_runs.problems(runs, DIRECTORIES) == []


def test_the_directories_of_the_repository_configuration_are_read() -> None:
    text = (ROOT / ".github" / "dependabot.yml").read_text(encoding="utf-8")
    found = dependabot_runs.configured_directories(text)
    assert {"/", "/packaging/release-images"} <= found
    assert all((ROOT / directory.lstrip("/")).is_dir() for directory in found)
