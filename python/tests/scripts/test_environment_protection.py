"""scripts/environment_protection.py: an environment that lost its protection is reported."""

from __future__ import annotations

from typing import Any

import pytest
import yaml
from conftest import ROOT, load_script

environment_protection = load_script("environment_protection")

BASE = "repos/o/r/environments/fairmark-app"
RULES = f"{BASE}/deployment-branch-policies"
PROTECTED = {
    "can_admins_bypass": False,
    "deployment_branch_policy": {"protected_branches": False, "custom_branch_policies": True},
}
MAIN_ONLY = {"total_count": 1, "branch_policies": [{"id": 1, "name": "main", "type": "branch"}]}


def not_found(path: str) -> Exception:
    return environment_protection.GhApiError([path], 1, "gh: Not Found (HTTP 404)\n")


def answers(monkeypatch: pytest.MonkeyPatch, table: dict[str, Any]) -> list[str]:
    """Replace the GitHub API by `table` (an exception is raised); return the paths asked."""
    asked: list[str] = []

    def fake(path: str) -> Any:
        asked.append(path)
        answer = table[path]
        if isinstance(answer, Exception):
            raise answer
        return answer

    monkeypatch.setattr(environment_protection, "gh_api", fake)
    return asked


def test_a_protected_environment_has_no_problem(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    answers(monkeypatch, {BASE: PROTECTED, RULES: MAIN_ONLY})
    assert environment_protection.check("o/r", "fairmark-app") == 0
    assert "::error::" not in capsys.readouterr().out


def test_an_environment_open_to_every_branch_is_reported_without_asking_for_its_rules(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """Without a branch limit GitHub answers 404 to a request for the list of rules: the step
    of 2026-12-14 asked for it all the same and stopped on the answer (#425)."""
    settings = {"can_admins_bypass": True, "deployment_branch_policy": None}
    asked = answers(monkeypatch, {BASE: settings, RULES: not_found(RULES)})
    assert environment_protection.check("o/r", "fairmark-app") == 1
    assert asked == [BASE]
    lines = capsys.readouterr().out.splitlines()
    assert len(lines) == 2 and all(line.startswith("::error::fairmark-app: ") for line in lines)
    assert "administrators can bypass" in lines[0]
    assert "every branch and tag" in lines[1]


def test_protected_branches_only_is_not_selected_branches() -> None:
    settings = {
        "can_admins_bypass": False,
        "deployment_branch_policy": {"protected_branches": True, "custom_branch_policies": False},
    }
    found = environment_protection.setting_problems(settings)
    assert len(found) == 1 and "every protected branch" in found[0]


def test_a_missing_bypass_field_is_not_read_as_off() -> None:
    settings = {"deployment_branch_policy": PROTECTED["deployment_branch_policy"]}
    assert len(environment_protection.setting_problems(settings)) == 1


@pytest.mark.parametrize(
    "rules",
    [
        [],
        [{"name": "main", "type": "branch"}, {"name": "release/*", "type": "branch"}],
        [{"name": "main", "type": "tag"}],
    ],
)
def test_any_rule_but_the_branch_main_alone_is_reported(rules: list[dict[str, str]]) -> None:
    found = environment_protection.rule_problems({"branch_policies": rules})
    assert len(found) == 1 and "expected: main (branch) only" in found[0]


def test_an_answer_without_rules_is_reported() -> None:
    assert len(environment_protection.rule_problems({"message": "odd"})) == 1
    assert len(environment_protection.rule_problems(None)) == 1


def test_rules_that_cannot_be_read_are_a_finding(monkeypatch: pytest.MonkeyPatch) -> None:
    answers(monkeypatch, {BASE: PROTECTED, RULES: not_found(RULES)})
    assert environment_protection.problems("o/r", "fairmark-app") == [
        f"the deployment rules cannot be read: gh: Not Found (HTTP 404) ({RULES})"
    ]


def test_an_environment_that_cannot_be_read_is_a_finding(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    answers(monkeypatch, {BASE: not_found(BASE)})
    assert environment_protection.check("o/r", "fairmark-app") == 1
    assert capsys.readouterr().out.splitlines() == [
        f"::error::fairmark-app: the environment cannot be read: gh: Not Found (HTTP 404) ({BASE})"
    ]


def test_the_weekly_maintenance_workflow_runs_the_script() -> None:
    path = ROOT / ".github" / "workflows" / "maintenance.yml"
    job = yaml.safe_load(path.read_text(encoding="utf-8"))["jobs"]["environments"]
    commands = [step.get("run", "") for step in job["steps"]]
    assert any("scripts/environment_protection.py check" in run for run in commands)
    assert not any("jq" in run for run in commands)
