"""Rules of the roadmap file (scripts/roadmap.py), offline."""

from __future__ import annotations

import copy
import importlib.util
from pathlib import Path
from typing import Any

import pytest

ROOT = Path(__file__).resolve().parents[3]
_spec = importlib.util.spec_from_file_location("roadmap", ROOT / "scripts/roadmap.py")
assert _spec and _spec.loader
roadmap = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(roadmap)


def data() -> dict[str, Any]:
    return copy.deepcopy(roadmap.load())


def test_committed_roadmap_is_consistent() -> None:
    assert roadmap.problems_of(data()) == []


def test_every_task_needs_a_unique_issue() -> None:
    d = data()
    first = d["milestones"][0]["epics"][0]["tasks"]
    first[1]["issue"] = first[0]["issue"]
    assert any("appears twice" in p for p in roadmap.problems_of(d))
    del first[0]["issue"]
    assert any("needs an issue" in p for p in roadmap.problems_of(d))


def test_specs_must_exist_and_be_referenced() -> None:
    d = data()
    task = d["milestones"][0]["epics"][0]["tasks"][0]
    task["spec"] = "9999"
    assert any("spec 9999 does not exist" in p for p in roadmap.problems_of(d))
    for m in d["milestones"]:
        for e in m["epics"]:
            for t in e["tasks"]:
                if t.get("spec") == "0008":
                    del t["spec"]
    assert any("spec 0008 is not referenced" in p for p in roadmap.problems_of(d))


def test_unknown_status_and_keys_are_refused() -> None:
    d = data()
    task = d["milestones"][0]["epics"][0]["tasks"][0]
    task["status"] = "almost"
    task["owner"] = "someone"
    problems = roadmap.problems_of(d)
    assert any("status must be" in p for p in problems)
    assert any("unknown keys" in p for p in problems)


def test_a_pull_request_must_close_a_planned_issue() -> None:
    d = data()
    task = d["milestones"][0]["epics"][0]["tasks"][0]
    planned = task["issue"]
    task["status"] = "open"
    assert any("mark its task done" in p for p in roadmap.problems_of(d, f"Closes #{planned}."))
    task["status"] = "done"
    problems = roadmap.problems_of(d, f"Summary.\n\nCloses #{planned}.")
    assert not [p for p in problems if "closes" in p]
    assert any("#99999" in p for p in roadmap.problems_of(d, "Closes #99999"))


def test_dropped_work_stays_visible_and_is_not_counted() -> None:
    d = data()
    task = d["milestones"][0]["epics"][0]["tasks"][0]
    task["status"] = "dropped"
    block = roadmap.page_block(d)
    assert "| Dropped |" in block
    assert not [p for p in roadmap.problems_of(d) if "status" in p]


def test_the_page_states_the_progress_towards_the_next_release() -> None:
    """One sentence, generated from the plan: done tasks of the first release with open work."""
    d = data()
    for m in d["milestones"]:
        for e in m["epics"]:
            for t in e["tasks"]:
                t["status"] = "done"
    assert roadmap.progress_line(d) == ""
    first = d["milestones"][0]
    same = [m for m in d["milestones"] if m["release"] == first["release"]]
    tasks = [t for m in same for e in m["epics"] for t in e["tasks"]]
    tasks[0]["status"] = "open"
    tasks[1]["status"] = "dropped"
    first_name = first["title"].split(" · ")[0]
    last_name = same[-1]["title"].split(" · ")[0]
    span = first_name if len(same) == 1 else f"{first_name} to {last_name}"
    expected = (
        f"Progress towards release {first['release']} (milestones {span}): "
        f"{len(tasks) - 2} of {len(tasks) - 1} tasks done."
    )
    assert roadmap.progress_line(d) == expected
    assert expected in roadmap.page_block(d)


def test_the_page_includes_the_generated_tables() -> None:
    """The tables are generated at build time; a change to the plan needs no page change."""
    d = data()
    d["milestones"][0]["gate"] = "A different gate."
    assert not [p for p in roadmap.problems_of(d) if "roadmap.md" in p]
    assert roadmap.INCLUDE in roadmap.PAGE.read_text(encoding="utf-8")


def test_a_page_without_the_include_is_refused(monkeypatch, tmp_path) -> None:  # type: ignore[no-untyped-def]
    page = tmp_path / "roadmap.md"
    page.write_text("# Roadmap\n\nTables pasted by hand.\n", encoding="utf-8")
    monkeypatch.setattr(roadmap, "PAGE", page)
    assert any("must include the generated tables" in p for p in roadmap.problems_of(data()))


def test_write_page_produces_the_tables(monkeypatch, tmp_path) -> None:  # type: ignore[no-untyped-def]
    target = tmp_path / ".generated" / "ROADMAP.md"
    monkeypatch.setattr(roadmap, "GENERATED_PAGE", target)
    d = data()
    roadmap.write_page(d)
    assert target.read_text(encoding="utf-8") == roadmap.page_block(d) + "\n"


# ---- sync, offline: GitHub issues are given as data


def github_view(d: dict[str, Any]) -> dict[int, dict[str, Any]]:
    """Issues as GitHub would report them if it agreed with the roadmap `d`."""
    issues: dict[int, dict[str, Any]] = {}
    for m, _e, t in roadmap.tasks(d):
        status = t.get("status", "open")
        issues[t["issue"]] = {
            "number": t["issue"],
            "title": t["title"],
            "state": "open" if status == "open" else "closed",
            "state_reason": "not_planned" if status == "dropped" else "completed",
            "milestone": {"title": m["title"]},
        }
    for m, e in roadmap.epics_with_issue(d):
        issues[e["issue"]] = {
            "number": e["issue"],
            "title": e["title"],
            "state": "open",
            "milestone": {"title": m["title"]},
        }
    return issues


def test_sync_agrees_with_a_matching_github() -> None:
    d = data()
    drift, untriaged = roadmap.differences(copy.deepcopy(d), github_view(d))
    assert drift == [] and untriaged == []


def test_an_epic_in_another_milestone_on_github_is_a_difference() -> None:
    # Moving an epic in the file moves its issue too: an epic left behind on GitHub is reported.
    d = data()
    issues = github_view(d)
    m, epic = roadmap.epics_with_issue(d)[0]
    other = next(x["title"] for x in d["milestones"] if x["title"] != m["title"])
    issues[epic["issue"]]["milestone"] = {"title": other}
    drift, _ = roadmap.differences(copy.deepcopy(d), issues)
    assert [n for n, _ in drift] == [epic["issue"]]
    assert "(epic)" in drift[0][1]
    # A closed epic keeps the milestone it was closed in.
    issues[epic["issue"]]["state"] = "closed"
    assert roadmap.differences(copy.deepcopy(d), issues)[0] == []


def test_an_epic_without_its_issue_on_github_is_a_difference() -> None:
    d = data()
    issues = github_view(d)
    _m, epic = roadmap.epics_with_issue(d)[0]
    del issues[epic["issue"]]
    drift, _ = roadmap.differences(copy.deepcopy(d), issues)
    assert [n for n, _ in drift] == [epic["issue"]]


def test_new_issue_is_pending_while_its_pull_request_is_open() -> None:
    main = data()
    branch = copy.deepcopy(main)
    epic = branch["milestones"][0]["epics"][0]
    epic["tasks"].append({"issue": 99999, "title": "New task", "status": "open"})
    issues = github_view(branch)
    drift, _ = roadmap.differences(copy.deepcopy(main), issues)
    assert [n for n, _ in drift] == [99999]
    assert roadmap.pending_in(drift, {7: (branch, set())}, issues) == {99999: 7}
    # Without the pull request the difference stands.
    assert roadmap.pending_in(drift, {}, issues) == {}


def test_a_pull_request_that_does_not_resolve_leaves_the_difference() -> None:
    main = data()
    issues = github_view(main)
    task = main["milestones"][0]["epics"][0]["tasks"][0]
    issues[task["issue"]]["state"] = "open" if task.get("status") != "open" else "closed"
    drift, _ = roadmap.differences(copy.deepcopy(main), issues)
    assert [n for n, _ in drift] == [task["issue"]]
    unrelated = copy.deepcopy(main)
    assert roadmap.pending_in(drift, {8: (unrelated, set())}, issues) == {}


def test_issue_closed_by_an_open_pull_request_is_pending() -> None:
    # The pull request adds the task as done (check --pr-body requires it); the issue is still
    # open on GitHub until the merge closes it.
    main = data()
    branch = copy.deepcopy(main)
    branch["milestones"][0]["epics"][0]["tasks"].append(
        {"issue": 99998, "title": "Closed by the pull request", "status": "done"}
    )
    issues = github_view(branch)
    issues[99998]["state"] = "open"
    drift, _ = roadmap.differences(copy.deepcopy(main), issues)
    assert [n for n, _ in drift] == [99998]
    assert roadmap.pending_in(drift, {9: (branch, {99998})}, issues) == {99998: 9}
    # A pull request that does not close the issue leaves the difference.
    assert roadmap.pending_in(drift, {9: (branch, set())}, issues) == {}


def test_closed_by_reads_the_closing_keywords() -> None:
    body = "Closes #12\nfixes #7\n  Resolves #3\nSee #99\nRelated: closes #5 later"
    assert roadmap.closed_by(body) == {12, 7, 3}


def _unplanned(created_at: str) -> tuple[list[tuple[int, str]], dict[int, dict[str, Any]]]:
    main = data()
    issues = github_view(main)
    issues[99997] = {
        "number": 99997,
        "title": "Just created",
        "state": "open",
        "milestone": {"title": main["milestones"][0]["title"]},
        "created_at": created_at,
    }
    drift, _ = roadmap.differences(copy.deepcopy(main), issues)
    return drift, issues


def test_issue_created_moments_ago_is_within_the_grace_period() -> None:
    now = roadmap.parse_time("2026-11-19T22:00:00Z")
    drift, issues = _unplanned("2026-11-19T21:55:00Z")
    assert [n for n, _ in drift] == [99997]
    assert roadmap.recently_created(drift, issues, now) == {99997}


def test_issue_created_hours_ago_is_a_difference() -> None:
    now = roadmap.parse_time("2026-11-19T22:00:00Z")
    drift, issues = _unplanned("2026-11-19T20:00:00Z")
    assert roadmap.recently_created(drift, issues, now) == set()


def test_an_issue_without_a_creation_time_is_never_in_the_grace_period() -> None:
    now = roadmap.parse_time("2026-11-19T22:00:00Z")
    drift, issues = _unplanned("2026-11-19T21:55:00Z")
    del issues[99997]["created_at"]
    assert roadmap.recently_created(drift, issues, now) == set()


def _open_issue(n: int, login: str, labels: list[str]) -> dict[str, Any]:
    return {
        "number": n,
        "title": f"Issue {n}",
        "state": "open",
        "milestone": None,
        "user": {"login": login},
        "labels": [{"name": label} for label in labels],
    }


def test_reports_of_the_automation_are_not_untriaged() -> None:
    d = data()
    issues = github_view(d)
    issues[99990] = _open_issue(99990, "github-actions[bot]", ["bug"])
    issues[99991] = _open_issue(99991, "github-actions[bot]", ["maintenance"])
    issues[99992] = _open_issue(99992, "someone", ["bug"])
    _, untriaged = roadmap.differences(copy.deepcopy(d), issues)
    assert [u.split()[0] for u in untriaged] == ["#99992"]


def test_a_token_that_cannot_read_issues_stops_the_sync(monkeypatch) -> None:  # type: ignore[no-untyped-def]
    # A GITHUB_TOKEN without `issues: read` sees only pull requests on the issues endpoint.
    # Without this check every task would look missing, and `--write` would act on that.
    only_pulls = [{"number": 1, "pull_request": {}, "state": "open"}]
    monkeypatch.setattr(roadmap, "gh_api", lambda *a, **k: only_pulls)
    with pytest.raises(SystemExit) as stop:
        roadmap.github_issues()
    assert "issues: read" in str(stop.value.code)


def test_new_issue_refuses_a_label_not_declared(monkeypatch: pytest.MonkeyPatch) -> None:
    # GitHub would create the unknown label on the spot, with no colour and no meaning.
    def no_github(*args: Any, **kwargs: Any) -> Any:
        raise AssertionError("GitHub must not be called")

    monkeypatch.setattr(roadmap, "github_milestones", no_github)
    monkeypatch.setattr(roadmap, "gh_api", no_github)
    first = data()["milestones"][0]
    args = roadmap.argparse.Namespace(
        milestone=first["title"][:2],
        epic=first["epics"][0]["title"],
        title="A task",
        labels="area:infra,ci",
        body=None,
        spec=None,
    )
    with pytest.raises(SystemExit, match=r"labels not declared in roadmap/roadmap\.yaml: ci"):
        roadmap.new_issue(args)
