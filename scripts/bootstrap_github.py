"""Create labels, milestones, epics and tasks on GitHub from roadmap/roadmap.yaml.

Requires the GitHub CLI (`gh auth login`) and PyYAML. Idempotent: existing labels,
milestones and issues (matched by title) are left untouched.

    python scripts/bootstrap_github.py --repo salvo8519/fairmark --dry-run
    python scripts/bootstrap_github.py --repo salvo8519/fairmark
"""

from __future__ import annotations

import argparse
import json
import time
from typing import Any

from _common import ROADMAP, GhApiError, gh_api, gh_pages, load_roadmap

# Day-to-day changes go through scripts/roadmap.py (new, sync, check); this script only
# bootstraps a repository from scratch.
TAG_LABELS = {
    "parallel": "parallel",
    "gfi": "good first issue",
    "maintainer": "maintainer",
    "needs-methodology": "needs-methodology",
}


class GitHub:
    def __init__(self, repo: str, dry_run: bool) -> None:
        self.repo, self.dry_run = repo, dry_run

    def api(self, method: str, path: str, **fields: Any) -> Any:
        """Call `repos/<repo>/<path>`, three attempts; a GET reads every page of a list."""
        if self.dry_run and method != "GET":
            print(f"[dry-run] {method} {path} {json.dumps(fields)[:120]}")
            return {"number": 0, "id": 0}
        url = f"repos/{self.repo}/{path}"
        for attempt in range(3):
            try:
                if method == "GET":
                    return gh_pages(url)
                return gh_api(url, method, payload=fields)
            except GhApiError as err:
                failure = err
                time.sleep(2 * (attempt + 1))
        raise RuntimeError(f"{method} {path} failed: {failure.stderr.strip()}")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo", required=True)
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()

    gh = GitHub(args.repo, args.dry_run)
    roadmap = load_roadmap(ROADMAP)

    existing_labels = {lbl["name"] for lbl in gh.api("GET", "labels")}
    for lbl in roadmap["labels"]:
        if lbl["name"] not in existing_labels:
            gh.api("POST", "labels", name=lbl["name"], color=lbl["color"])

    milestones = {m["title"]: m["number"] for m in gh.api("GET", "milestones?state=all")}
    issues = {i["title"]: i for i in gh.api("GET", "issues?state=all")}

    for ms in roadmap["milestones"]:
        if ms["title"] not in milestones:
            created = gh.api(
                "POST", "milestones", title=ms["title"], description=f"Gate: {ms['gate']}"
            )
            milestones[ms["title"]] = created["number"]
        number = milestones[ms["title"]]

        for epic in ms["epics"]:
            epic_title = f"[Epic] {epic['title']}"
            parent = issues.get(epic_title)
            if parent is None:
                body = f"Milestone gate: {ms['gate']}\n\nTasks are linked as sub-issues."
                parent = gh.api(
                    "POST",
                    "issues",
                    title=epic_title,
                    body=body,
                    milestone=number,
                    labels=["epic", *epic.get("labels", [])],
                )
            for task in epic["tasks"]:
                if task["title"] in issues:
                    continue
                labels = [*epic.get("labels", []), *(TAG_LABELS[t] for t in task.get("tags", []))]
                child = gh.api(
                    "POST",
                    "issues",
                    title=task["title"],
                    milestone=number,
                    labels=labels,
                    body=f"Part of #{parent['number']}.",
                )
                gh.api("POST", f"issues/{parent['number']}/sub_issues", sub_issue_id=child["id"])
                if task.get("status") == "done":
                    gh.api("PATCH", f"issues/{child['number']}", state="closed")


if __name__ == "__main__":
    main()
