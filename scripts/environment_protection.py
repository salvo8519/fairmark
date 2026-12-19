"""Report an environment that lost the protection of its secrets (issues #372 and #425).

The environment `fairmark-app` holds the private key of the GitHub App that writes to the
repository. The key stays away from branches only while two settings hold: deployments are
limited to selected branches, with `main` as the only rule, and administrators cannot bypass
the rules (docs/en/project/releases.md). The weekly maintenance workflow runs

    python3 scripts/environment_protection.py check --repo "$GITHUB_REPOSITORY"

which prints one `::error::` line for each setting that differs and fails when there is one.
A setting that cannot be read is a finding too: an answer such as "Not Found (HTTP 404)" is
reported with the path that gave it, never a crash.

Standard library only: the job that runs it installs nothing.
"""

from __future__ import annotations

import argparse
import sys
from typing import Any

from _common import GhApiError, gh_api

ENVIRONMENT = "fairmark-app"
EXPECTED_RULES = [{"name": "main", "type": "branch"}]
EXPECTED = "expected: selected branches, with the branch main as the only rule"


def shown(rules: list[dict[str, Any]]) -> str:
    """Deployment rules on one line, for example `main (branch), v* (tag)`."""
    return ", ".join(f"{r.get('name')} ({r.get('type')})" for r in rules) or "none"


def setting_problems(environment: dict[str, Any]) -> list[str]:
    """What differs in the settings of the environment itself, one line each."""
    found = []
    if environment.get("can_admins_bypass") is not False:
        found.append("administrators can bypass the protection rules (expected: off)")
    policy = environment.get("deployment_branch_policy")
    if not isinstance(policy, dict):
        found.append(f"deployments are allowed from every branch and tag ({EXPECTED})")
    elif policy.get("custom_branch_policies") is not True:
        found.append(f"deployments are allowed from every protected branch ({EXPECTED})")
    return found


def has_selected_branches(environment: dict[str, Any]) -> bool:
    """Whether the environment has its own list of deployment rules; GitHub answers 404 to a
    request for the list of an environment that has none."""
    policy = environment.get("deployment_branch_policy")
    return isinstance(policy, dict) and policy.get("custom_branch_policies") is True


def rule_problems(answer: Any) -> list[str]:
    """What differs in the list of deployment rules, one line each."""
    rules = answer.get("branch_policies") if isinstance(answer, dict) else None
    if not isinstance(rules, list):
        return ["the list of deployment rules has no `branch_policies`"]
    found = [{"name": r.get("name"), "type": r.get("type")} for r in rules]
    if found == EXPECTED_RULES:
        return []
    return [f"the deployment rules are {shown(found)} (expected: main (branch) only)"]


def problems(repo: str, environment: str) -> list[str]:
    """Every problem of the environment; a request that fails is one of them."""
    base = f"repos/{repo}/environments/{environment}"
    try:
        settings = gh_api(base)
    except GhApiError as error:
        return [f"the environment cannot be read: {error.reason} ({base})"]
    if not isinstance(settings, dict):
        return [f"the environment cannot be read: empty answer ({base})"]
    found = setting_problems(settings)
    if has_selected_branches(settings):
        path = f"{base}/deployment-branch-policies"
        try:
            found += rule_problems(gh_api(path))
        except GhApiError as error:
            found.append(f"the deployment rules cannot be read: {error.reason} ({path})")
    return found


def check(repo: str, environment: str) -> int:
    found = problems(repo, environment)
    for line in found:
        print(f"::error::{environment}: {line}")
    if not found:
        print(f"{environment}: deployments from the branch main only, no bypass.")
    return 1 if found else 0


def main() -> None:
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n", 1)[0])
    sub = parser.add_subparsers(dest="cmd", required=True)
    cmd = sub.add_parser("check")
    cmd.add_argument("--repo", required=True)
    cmd.add_argument("--environment", default=ENVIRONMENT)
    args = parser.parse_args()
    sys.exit(check(args.repo, args.environment))


if __name__ == "__main__":
    main()
