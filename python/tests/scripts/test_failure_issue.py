"""scripts/failure_issue.py: one issue per failing workflow, updated and closed (#399).

The GitHub CLI is replaced by a fake that keeps the issues in memory: a forced failure on `main`
opens one issue, a second updates it, a green run closes it.
"""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any

import pytest
import yaml
from conftest import ROOT, load_script

failure_issue = load_script("failure_issue")
WORKFLOWS = ROOT / ".github" / "workflows"

RUN = "https://github.com/o/r/actions/runs/"


class FakeGh:
    """The subset of the GitHub CLI that the script calls, on an in-memory issue list."""

    def __init__(self, failed_jobs: list[str] | None = None) -> None:
        self.issues: dict[int, dict[str, Any]] = {}
        self.comments: dict[int, list[str]] = {}
        self.failed_jobs = failed_jobs or []
        self.calls: list[list[str]] = []
        self.runs: list[dict[str, Any]] = []  # newest completed run first, as gh run list

    @staticmethod
    def flag(args: list[str], name: str) -> str:
        return args[args.index(name) + 1]

    @staticmethod
    def body(args: list[str], stdin: str | None) -> str:
        assert FakeGh.flag(args, "--body-file") == "-"
        assert stdin is not None
        return stdin

    def __call__(self, args: list[str], stdin: str | None = None) -> str:
        self.calls.append(args)
        match args[:2]:
            case ["issue", "list"]:
                label = self.flag(args, "--label")
                return json.dumps(
                    [
                        {"number": n, "title": i["title"], "body": i["body"]}
                        for n, i in self.issues.items()
                        if i["state"] == "open"
                        and label in i["labels"]
                        and i.get("author", "app/github-actions") == self.flag(args, "--author")
                    ]
                )
            case ["issue", "create"]:
                number = len(self.issues) + 1
                self.issues[number] = {
                    "title": self.flag(args, "--title"),
                    "body": self.body(args, stdin),
                    "labels": [self.flag(args, "--label")],
                    "state": "open",
                }
                return f"https://github.com/o/r/issues/{number}"
            case ["issue", "edit"]:
                self.issues[int(args[2])]["body"] = self.body(args, stdin)
                return ""
            case ["issue", "comment"]:
                self.comments.setdefault(int(args[2]), []).append(self.body(args, stdin))
                return ""
            case ["issue", "close"]:
                self.issues[int(args[2])]["state"] = "closed"
                self.comments.setdefault(int(args[2]), []).append(self.flag(args, "--comment"))
                return ""
            case ["api", path] if path.endswith("/jobs?per_page=100"):
                return "\n".join(self.failed_jobs)
            case ["run", "list"]:
                assert self.flag(args, "--branch") == "main"
                return json.dumps(self.runs[:1])
        pytest.fail(f"unexpected gh call: {args}")


def report(gh: FakeGh, conclusion: str, run_id: int, **kw: Any) -> str:
    options: dict[str, Any] = {
        "repo": "o/r",
        "workflow": "CI",
        "run_id": run_id,
        "run_url": f"{RUN}{run_id}",
        "conclusion": conclusion,
        "event": "push",
        "branch": "main",
        "label": "bug",
        "title": None,
        "jobs": None,
        "details": "",
    }
    options.update(kw)
    return str(failure_issue.report(gh, **options))


def open_issues(gh: FakeGh) -> list[dict[str, Any]]:
    return [i for i in gh.issues.values() if i["state"] == "open"]


def test_a_failure_opens_one_issue_with_the_jobs_and_the_log() -> None:
    gh = FakeGh(failed_jobs=["House style, translations and Rust"])
    assert report(gh, "failure", 11) == "opened #1"
    (issue,) = open_issues(gh)
    assert issue["labels"] == ["bug"]
    assert issue["title"] == "CI passes again on main"
    assert "House style, translations and Rust" in issue["body"]
    assert f"{RUN}11" in issue["body"]


def test_a_second_failure_updates_the_same_issue() -> None:
    gh = FakeGh(failed_jobs=["Build"])
    report(gh, "failure", 11)
    gh.failed_jobs = ["Test"]
    assert report(gh, "timed_out", 12) == "updated #1"
    (issue,) = open_issues(gh)
    assert "Test" in issue["body"] and f"{RUN}12" in issue["body"]
    assert f"{RUN}12" in gh.comments[1][0]


def test_a_success_closes_the_issue_and_a_later_failure_opens_a_new_one() -> None:
    gh = FakeGh(failed_jobs=["Build"])
    report(gh, "failure", 11)
    assert report(gh, "success", 13) == "closed #1"
    assert open_issues(gh) == []
    assert f"{RUN}13" in gh.comments[1][-1]
    assert report(gh, "failure", 14) == "opened #2"


def test_a_success_without_an_open_issue_changes_nothing() -> None:
    gh = FakeGh()
    assert report(gh, "success", 13) == "nothing to close"
    assert all(call[:2] in (["issue", "list"], ["run", "list"]) for call in gh.calls)  # reads only


def test_each_workflow_has_its_own_issue() -> None:
    gh = FakeGh(failed_jobs=["Build"])
    report(gh, "failure", 11)
    assert report(gh, "failure", 12, workflow="Security", event="schedule") == "opened #2"
    assert report(gh, "success", 13) == "closed #1"
    assert [i["title"] for i in open_issues(gh)] == ["Security passes again on main"]


@pytest.mark.parametrize(
    ("conclusion", "event", "branch"),
    [
        ("cancelled", "push", "main"),
        ("skipped", "schedule", "main"),
        ("failure", "pull_request", "main"),
        ("failure", "push", "feature/1-x"),
    ],
)
def test_runs_that_are_not_failures_on_main_are_ignored(
    conclusion: str, event: str, branch: str
) -> None:
    gh = FakeGh(failed_jobs=["Build"])
    assert report(gh, conclusion, 11, event=event, branch=branch).startswith("ignored")
    assert gh.calls == []


def test_explicit_jobs_and_details_and_a_legacy_issue_found_by_title() -> None:
    gh = FakeGh()
    gh.issues[1] = {
        "title": "Weekly maintenance report",
        "body": "older report",
        "labels": ["maintenance"],
        "state": "open",
    }
    result = report(
        gh,
        "failure",
        21,
        workflow="Weekly maintenance",
        event="schedule",
        label="maintenance",
        title="Weekly maintenance report",
        jobs=["mutants=failure"],
        details="Surviving mutants:\n- lib.rs:3: replace f with true",
    )
    assert result == "updated #1"
    body = gh.issues[1]["body"]
    assert "mutants=failure" in body and "replace f with true" in body
    assert not any(call[0] == "api" for call in gh.calls)


def test_long_details_are_cut_to_the_size_of_an_issue_body() -> None:
    gh = FakeGh(failed_jobs=["Build"])
    report(gh, "failure", 11, details="x" * 100_000)
    assert len(open_issues(gh)[0]["body"]) <= failure_issue.MAX_BODY


def test_main_reads_the_details_file(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    details = tmp_path / "missed.md"
    details.write_text("Surviving mutants: 2", encoding="utf-8")
    gh = FakeGh(failed_jobs=["Build"])
    monkeypatch.setattr(failure_issue, "gh_cli", gh)
    argv = [
        "report",
        "--repo=o/r",
        "--workflow=CI",
        "--run-id=5",
        f"--run-url={RUN}5",
        "--conclusion=failure",
        "--event=push",
        "--branch=main",
        f"--details={details}",
    ]
    assert failure_issue.main(argv) == 0
    assert "Surviving mutants: 2" in open_issues(gh)[0]["body"]


def test_issues_not_opened_by_the_workflow_are_never_touched() -> None:
    gh = FakeGh(failed_jobs=["Build"])
    marker = failure_issue.marker("CI")
    gh.issues[1] = {
        "title": "CI passes again on main",
        "body": marker,
        "labels": ["bug"],
        "state": "open",
        "author": "someone",
    }
    assert report(gh, "failure", 11) == "opened #2"
    assert report(gh, "success", 12) == "closed #2"
    assert gh.issues[1]["state"] == "open" and gh.issues[1]["body"] == marker


def test_the_body_says_how_to_reference_the_issue() -> None:
    gh = FakeGh(failed_jobs=["Build"])
    report(gh, "failure", 11)
    assert "Refs #1" not in open_issues(gh)[0]["body"]  # the number is not known yet
    assert "`Refs #<this issue>`" in open_issues(gh)[0]["body"]


def test_the_same_run_reported_twice_changes_nothing() -> None:
    gh = FakeGh(failed_jobs=["Build"])
    report(gh, "failure", 11)
    assert report(gh, "failure", 11) == "already reported in #1"
    assert 1 not in gh.comments


def test_an_empty_job_list_is_explicit(monkeypatch: pytest.MonkeyPatch) -> None:
    gh = FakeGh(failed_jobs=["Build"])
    monkeypatch.setattr(failure_issue, "gh_cli", gh)
    argv = ["report", "--repo=o/r", "--workflow=CI", "--run-id=5", f"--run-url={RUN}5"]
    argv += ["--conclusion=success", "--event=push", "--branch=main", "--jobs="]
    assert failure_issue.main(argv) == 0
    assert not any(call[0] == "api" for call in gh.calls)


def test_the_open_maintenance_issue_is_found_by_its_title_and_closed_when_green() -> None:
    """The issue opened before the marker existed (#256) is the one the next runs update."""
    gh = FakeGh()
    gh.issues[1] = {
        "title": "Weekly maintenance report",
        "body": "Weekly maintenance found problems: links=failure.",
        "labels": ["maintenance"],
        "state": "open",
    }
    options = {
        "workflow": "Weekly maintenance",
        "event": "schedule",
        "label": "maintenance",
        "title": "Weekly maintenance report",
        "jobs": [],
    }
    assert report(gh, "success", 31, **options) == "closed #1"
    assert open_issues(gh) == []


def load_workflow(path: Path) -> dict[Any, Any]:
    data = yaml.safe_load(path.read_text(encoding="utf-8"))
    assert isinstance(data, dict), path
    return data


def triggers(workflow: dict[Any, Any]) -> dict[str, Any]:
    # PyYAML reads the key `on` as the boolean True (YAML 1.1).
    on = workflow[True]
    return on if isinstance(on, dict) else {name: None for name in on}


def runs_on_main_or_schedule(workflow: dict[Any, Any]) -> bool:
    on = triggers(workflow)
    push = on.get("push") or {}
    return "schedule" in on or "main" in (push.get("branches") or [])


def watched() -> list[str]:
    trigger = load_workflow(WORKFLOWS / "failure-issue.yml")
    names = triggers(trigger)["workflow_run"]["workflows"]
    assert isinstance(names, list)
    return [str(n) for n in names]


def all_workflows() -> dict[str, dict[Any, Any]]:
    return {p.name: load_workflow(p) for p in sorted(WORKFLOWS.glob("*.yml"))}


def reports_itself(path_name: str) -> bool:
    return "scripts/failure_issue.py" in (WORKFLOWS / path_name).read_text(encoding="utf-8")


def test_every_watched_workflow_exists_under_its_exact_name() -> None:
    names = {w["name"] for w in all_workflows().values()}
    assert watched() and set(watched()) <= names, set(watched()) - names


def test_every_watched_workflow_runs_on_main_or_on_a_schedule() -> None:
    by_name = {w["name"]: w for w in all_workflows().values()}
    assert [n for n in watched() if not runs_on_main_or_schedule(by_name[n])] == []


def test_every_workflow_on_main_or_on_a_schedule_reports_its_failures_once() -> None:
    """Watched by failure-issue.yml, or reporting through the script itself: never both."""
    names = set(watched())
    missing, twice = [], []
    for file, workflow in all_workflows().items():
        if file == "failure-issue.yml" or not runs_on_main_or_schedule(workflow):
            continue
        is_watched, itself = workflow["name"] in names, reports_itself(file)
        if not (is_watched or itself):
            missing.append(workflow["name"])
        if is_watched and itself:
            twice.append(workflow["name"])
    assert missing == [] and twice == [], (missing, twice)


def test_workflows_that_report_themselves_use_distinct_issues() -> None:
    """Each keeps its own title, so a green run of one never closes the issue of another."""
    titles: dict[str, str] = {}
    for file in sorted(f for f in all_workflows() if reports_itself(f)):
        if file == "failure-issue.yml":
            continue
        text = (WORKFLOWS / file).read_text(encoding="utf-8")
        found = re.findall(r'--title "([^"]+)"', text)
        assert len(found) == 1, (file, found)
        titles[file] = found[0]
    assert titles["maintenance.yml"] == "Weekly maintenance report"  # the open issue #256
    assert len(set(titles.values())) == len(titles), titles


def test_the_failure_workflow_runs_only_for_this_repository_with_minimal_permissions() -> None:
    workflow = load_workflow(WORKFLOWS / "failure-issue.yml")
    assert workflow["permissions"] == {}
    assert triggers(workflow)["workflow_run"]["branches"] == ["main"]
    (job,) = workflow["jobs"].values()
    condition = " ".join(str(job["if"]).split())
    assert "github.event.workflow_run.head_repository.full_name == github.repository" in condition
    assert "github.event.workflow_run.event == 'push'" in condition
    assert "github.event.workflow_run.event == 'schedule'" in condition
    assert job["permissions"] == {"actions": "read", "contents": "read", "issues": "write"}


def test_a_slow_failure_never_reopens_after_a_newer_green_run() -> None:
    gh = FakeGh(failed_jobs=["Build"])
    report(gh, "failure", 11)
    assert report(gh, "success", 13) == "closed #1"
    gh.runs = [{"databaseId": 13, "conclusion": "success"}]
    assert report(gh, "failure", 12) == "superseded: the newer run 13 succeeded"
    assert open_issues(gh) == []


def test_a_slow_success_never_closes_after_a_newer_failure() -> None:
    gh = FakeGh(failed_jobs=["Build"])
    report(gh, "failure", 14)
    gh.runs = [{"databaseId": 14, "conclusion": "failure"}]
    assert report(gh, "success", 13) == "superseded: the newer run 14 failed"
    assert len(open_issues(gh)) == 1
    # The run itself, or an older one, being the newest changes nothing.
    gh.runs = [{"databaseId": 13, "conclusion": "success"}]
    assert report(gh, "success", 13) == "closed #1"


def test_the_title_never_adopts_an_issue_marked_for_another_workflow() -> None:
    gh = FakeGh(failed_jobs=["Mutants"])
    report(gh, "failure", 21, workflow="Mutation testing", title="Weekly maintenance report")
    assert (
        report(gh, "success", 22, workflow="Weekly maintenance", title="Weekly maintenance report")
        == "nothing to close"
    )
    assert len(open_issues(gh)) == 1


# ADR 0021 D6: one issue lists the unexplained missed mutants of the weekly slices on main.


def slice_result(label: str, index: int, unexplained: list[str], complete: bool = True) -> dict:
    return {
        "version": 1,
        "slice_index": index,
        "slice_label": label,
        "commit": "abc1234def",
        "coverage_complete": complete,
        "baseline_ok": True,
        "counts": {},
        "unexplained": unexplained,
    }


def survivors(gh: FakeGh, result: dict[str, Any], run_id: int) -> str:
    return str(
        failure_issue.survivors(
            gh, repo="o/r", label="maintenance", result=result, run_url=f"{RUN}{run_id}"
        )
    )


def test_survivors_of_slices_are_listed_and_the_issue_closes_when_every_slice_is_clean() -> None:
    gh = FakeGh()
    assert survivors(gh, slice_result("dates", 3, []), 1) == "nothing to close"
    assert gh.issues == {}
    a = "crates/fairmark-core/src/dates.rs:10: replace < with <= in f"
    b = "crates/fairmark-core/src/loans.rs:20: replace + with - in g"
    assert survivors(gh, slice_result("dates", 3, [a]), 2) == "opened #1"
    (issue,) = open_issues(gh)
    assert issue["title"] == "Mutation survivors on main"
    assert issue["labels"] == ["maintenance"]
    assert a in issue["body"] and f"{RUN}2" in issue["body"]
    assert survivors(gh, slice_result("loans", 9, [b]), 3) == "updated #1"
    body = gh.issues[1]["body"]
    assert a in body and b in body
    # A clean re-run of one slice removes its section only.
    assert survivors(gh, slice_result("dates", 3, []), 4) == "updated #1"
    body = gh.issues[1]["body"]
    assert a not in body and b in body
    assert survivors(gh, slice_result("loans", 9, []), 5) == "closed #1"
    assert open_issues(gh) == []
    assert f"{RUN}5" in gh.comments[1][-1]


def test_an_incomplete_slice_stays_listed_without_survivors() -> None:
    gh = FakeGh()
    assert survivors(gh, slice_result("dates", 3, [], complete=False), 1) == "opened #1"
    assert "incomplete" in gh.issues[1]["body"]


def test_the_survivors_issue_is_not_the_weekly_report_issue() -> None:
    gh = FakeGh()
    report(gh, "failure", 7, workflow="Mutation testing", label="maintenance",
           title="Weekly mutation testing report", jobs=["run=failure"])  # fmt: skip
    assert survivors(gh, slice_result("dates", 3, ["x.rs:1: replace a in f"]), 8) == "opened #2"
    assert survivors(gh, slice_result("dates", 3, []), 9) == "closed #2"
    assert gh.issues[1]["state"] == "open"


def test_main_reads_the_result_file(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    gh = FakeGh()
    monkeypatch.setattr(failure_issue, "gh_cli", gh)
    path = tmp_path / "result.json"
    path.write_text(json.dumps(slice_result("dates", 3, ["x.rs:1: replace a in f"])), "utf-8")
    args = ["survivors", "--repo", "o/r", "--label", "maintenance", "--result", str(path)]
    assert failure_issue.main([*args, "--run-url", f"{RUN}1"]) == 0
    assert "x.rs:1: replace a in f" in open_issues(gh)[0]["body"]


def test_a_long_survivors_body_is_cut_inside_each_section_never_at_its_markers() -> None:
    gh = FakeGh()
    many = [
        f"crates/fairmark-core/src/x.rs:{i}: replace + with - in f{'x' * 60}" for i in range(900)
    ]
    for n in range(3):
        survivors(gh, slice_result(f"slice{n}", n, many), 10 + n)
    body = gh.issues[1]["body"]
    assert len(body) <= failure_issue.MAX_BODY
    starts = re.findall(r"<!-- slice: (.+?) -->", body)
    assert starts == ["slice0", "slice1", "slice2"]
    assert body.count("<!-- end slice -->") == 3
    assert body.count("(cut to fit the issue body)") == 3
    # The sections still parse: a clean run of one slice removes only its own section.
    assert survivors(gh, slice_result("slice1", 1, []), 20) == "updated #1"
    assert re.findall(r"<!-- slice: (.+?) -->", gh.issues[1]["body"]) == ["slice0", "slice2"]


def test_the_nightly_run_keeps_one_section_replaced_by_each_run() -> None:
    """ADR 0021, amendment of 2026-12-21: the nightly run of main reports its survivors in the
    same issue, in one section that each nightly run replaces and a clean one removes."""
    gh = FakeGh()
    a = "crates/fairmark-core/src/dates.rs:10: replace < with <= in f"
    result = slice_result("nightly", None, [a])
    result.update(kind="nightly", base="b" * 40)
    assert survivors(gh, result, 1) == "opened #1"
    body = gh.issues[1]["body"]
    assert "### Nightly run of main (since bbbbbbb)" in body and a in body
    assert "nightly" in body.split("<!--", 2)[1]  # the introduction names the nightly run
    clean = slice_result("nightly", None, [])
    clean.update(kind="nightly", base="b" * 40)
    assert survivors(gh, clean, 2) == "closed #1"


def test_a_manual_nightly_run_has_its_own_section_and_never_clears_the_nightly_one() -> None:
    """Security review of #513, D1: a manual range writes a section of its own."""
    gh = FakeGh()
    a = "crates/fairmark-core/src/dates.rs:10: replace < with <= in f"
    scheduled = slice_result("nightly", None, [a])
    scheduled.update(kind="nightly", base="b" * 40, commit="c" * 40)
    assert survivors(gh, scheduled, 1) == "opened #1"
    label = f"nightly manual {'d' * 7}..{'e' * 7}"
    manual = slice_result(label, None, [])
    manual.update(kind="nightly", base="d" * 40, commit="e" * 40)
    assert survivors(gh, manual, 2) == "updated #1"  # nothing of its own to remove
    assert a in gh.issues[1]["body"]
    manual["unexplained"] = [a]
    assert survivors(gh, manual, 3) == "updated #1"
    body = gh.issues[1]["body"]
    assert "### Manual nightly run (ddddddd..eeeeeee)" in body
    assert "### Nightly run of main (since bbbbbbb)" in body
