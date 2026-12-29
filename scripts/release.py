"""Whether a version can be released, decided by checks rather than by memory.

Version policy (docs/en/project/releases.md): each milestone in roadmap/roadmap.yaml names the
release that ships it. A release X.Y.Z requires every milestone with release <= X.Y.Z to be
complete; a pre-release (X.Y.Z-alpha.N, -beta.N, -rc.N) can be cut at any time and reports the
open work instead of requiring it.

    python scripts/release.py ready 0.1.0-alpha.1 [--offline]

Checks: the version is valid and newer than the last tag; the required milestones are
complete; there are release notes to publish (fragments in changes/); the roadmap, the
translations and the generated files are current; every version of the schema history is
unreleased or dated with this release or an earlier one; every available method meets the promotion
rule and none is available on legacy grounds (ADR 0012); online: main is green, the full OS
matrix of CI (Linux, Windows, macOS) is green on the release commit, no open pull request
carries `numerical-change`, the roadmap agrees with GitHub, and mutation testing since the last
tag is clean (ADR 0021, amendment of 2026-12-21): every nightly run since the tag succeeded or
is followed by a clean run covering it, clean nightly runs (and the final run of Prepare
release, `--nightly-result`) cover every core line changed since the tag, and the latest run of
every weekly slice since the tag is complete with no unexplained missed mutant (results read
from the artifact `mutants-result`). Exit 1 when any check fails.

    python scripts/release.py ready 0.1.0 --nightly-result result.json
"""

from __future__ import annotations

import argparse
import io
import re
import subprocess
import sys
import tomllib
import zipfile
from collections.abc import Callable
from dataclasses import dataclass, field
from datetime import datetime
from pathlib import Path
from typing import Any

import yaml
from _common import (
    REPO,
    ROOT,
    SEMVER,
    GhApiError,
    gh_api,
    git,
    is_release,
    load_roadmap,
    load_script,
)
from _common import release_key as key
from mutation_results import (
    PER_PAGE,
    RESULT_FILE,
    Api,
    Download,
    ResultError,
    clean,
    core_changed,
    covered_to,
    gh_download,
    intervals,
    is_ancestor,
    latest_result,
    pages,
    read_nightly_runs,
    read_result,
    when,
)

# Mutation testing (ADR 0021 D6 and its amendment of 2026-12-21). The results of main are read
# by scripts/mutation_results.py, shared with the nightly run and Prepare release.
WEEKLY_WORKFLOW = "mutants.yml"
CI_WORKFLOW = ROOT / ".github" / "workflows" / "ci.yml"
BUDGET_FILE = "tests/mutants/budget.toml"
# The run name of a manual run of one slice (mutants.yml, run-name).
RUN_SLICE = re.compile(r"slice\s*(\d+)\s*$")
# Windows and macOS run on pull requests from branches with this prefix only (ci.yml); Prepare
# release opens the release pull request from such a branch (prepare-release.yml).
RELEASE_BRANCH_PREFIX = "release/"
# The runs whose Python test jobs count on the release commit, as (workflow name, event): CI of
# a push (Linux and Windows), CI run by hand (the full matrix) and Prepare release (macOS, ADR
# 0021 amendment of 2026-12-22). A pull request run tests a merge commit, not this one.
OS_MATRIX_RUNS = frozenset(
    {("CI", "push"), ("CI", "workflow_dispatch"), ("Prepare release", "workflow_dispatch")}
)
Rotation = Callable[[str], list[Any]]  # commit -> the slices of tests/mutants/budget.toml there
# The Python test steps of every job counted above (.github/actions/python-tests) set this
# variable with this expression: `1`, both HTTP entries of the MCP server take every input of
# python/tests/test_adapter_consistency.py, in every run but an ordinary pull request (ADR 0022,
# clarification of 2026-12-23). The readiness check requires the line, unchanged.
PYTHON_TESTS_ACTION = ROOT / ".github" / "actions" / "python-tests" / "action.yml"
FULL_ADAPTER_MATRIX = "FAIRMARK_FULL_ADAPTER_MATRIX"
# The full seeded sample of the round trip of SPEC-0009 AC3 (python/tests/test_reference_loans.py),
# set by the same step with the same expression.
FULL_LOAN_SAMPLE = "FAIRMARK_FULL_LOAN_SAMPLE"
# Built from RELEASE_BRANCH_PREFIX, so the release branches of Prepare release and the full
# matrix of their pull requests cannot drift apart.
FULL_ADAPTER_MATRIX_EXPRESSION = (
    "${{ (github.event_name != 'pull_request' || startsWith(github.head_ref, "
    f"'{RELEASE_BRANCH_PREFIX}')) && '1' || '0' }}}}"
)


def run(*cmd: str) -> tuple[bool, str]:
    out = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
    text = (out.stdout + out.stderr).strip().splitlines()
    return out.returncode == 0, text[-1] if text else ""


def legacy_methods(path: Path = ROOT / "specs/method-evidence.yaml") -> list[str]:
    """Methods available on legacy grounds (ADR 0012); a release requires none."""
    data = yaml.safe_load(path.read_text(encoding="utf-8")) or {}
    return list(data.get("legacy") or [])


def codes_added_later(version: str, entries: list[dict[str, str]]) -> list[str]:
    """The codes of the catalogue whose ``added_in`` is a later version than ``version``: a
    release must name the version that ships each code (SPEC-0014 decision P6)."""
    return [f"{e['code']} ({e['added_in']})" for e in entries if key(e["added_in"]) > key(version)]


def misdated_schema_versions(version: str, schemas: Path | None = None) -> list[str]:
    """Schema versions whose `introduced_in` is neither `unreleased` (stamped with `version` by
    `version.py bump`) nor a release up to `version`, in the history of `schemas` (this
    checkout's by default): the release would publish them with a wrong date (ADR 0020
    decision 3). `misdated()` of `scripts/schema_snapshots.py` decides."""
    snap = load_script("schema_snapshots")
    found: list[str] = snap.misdated(snap.schema_history(schemas), version)
    return found


def tag_time(tag: str) -> datetime:
    """The commit time of a tag: a lower bound of what can be merged after it."""
    return when(git("log", "-1", "--format=%cI", tag, cwd=ROOT).strip())


def week_slice(day: datetime, cycle: int) -> int:
    """The index of the slice a scheduled run of `day` tests (scripts/mutants.py slice)."""
    week: int = load_script("mutants").week_number(day.date())
    return week % cycle


@dataclass
class WeeklyReport:
    """What the weekly check read and found."""

    runs: int = 0
    slices: int = 0
    problems: list[str] = field(default_factory=list)
    notes: list[str] = field(default_factory=list)


def weekly_mutation_gaps(
    api: Api,
    download: Download,
    repo: str,
    since: datetime,
    current: list[Any],
    rotation_at: Rotation,
) -> WeeklyReport:
    """Slices of the weekly rotation whose latest run on main after `since` is not clean
    (ADR 0021 D6, check 2). `current` are the slices of the rotation now; `rotation_at(sha)`
    the slices at a commit.

    Results are attributed by their slice label. A run without a readable result is attributed
    with the rotation of the commit it tested (the index in its run name for a manual run of one
    slice, the slice of its week otherwise) and fails unless a newer result of that slice exists.
    A slice no longer in the rotation is reported, never dropped: when its latest run is not
    clean it fails until every slice that now covers its files has a newer clean run."""
    report = WeeklyReport()
    labels = [s.label for s in current]
    latest: dict[str, tuple[dict[str, Any], datetime, dict[str, Any]]] = {}
    unread: list[tuple[dict[str, Any], datetime, str]] = []
    listing = f"repos/{repo}/actions/workflows/{WEEKLY_WORKFLOW}/runs?branch=main&status=completed"
    for run in pages(api, listing, "workflow_runs"):  # newest first
        created = when(run["created_at"])
        if created <= since:
            break
        report.runs += 1
        data, reason = latest_result(api, download, repo, int(run["id"]))
        if data is None:
            unread.append((run, created, reason))
            continue
        latest.setdefault(data["slice_label"], (run, created, data))
    report.slices = len(latest)
    if report.runs == 0:
        report.problems.append(
            "no weekly run of Mutation testing on main since the tag: run the workflow (input "
            "slice) before the release"
        )

    def where(run: dict[str, Any], created: datetime) -> str:
        return f"{run['html_url']} ({created.date().isoformat()})"

    def covering(files: list[str]) -> list[Any]:
        return [s for s in current if set(s.paths()) & set(files)]

    def superseded(files: list[str], created: datetime) -> bool:
        """Every slice that now covers one of `files` has a newer clean run."""
        return all(
            s.label in latest and latest[s.label][1] > created and clean(latest[s.label][2])
            for s in covering(files)
        )

    for label in labels:
        if label not in latest:
            continue
        run, created, data = latest[label]
        if not data["coverage_complete"] or not data["baseline_ok"]:
            report.problems.append(
                f"slice {label!r}: coverage incomplete or baseline failed in "
                f"{where(run, created)}: re-run the slice"
            )
        elif data["unexplained"]:
            report.problems.append(
                f"slice {label!r}: {len(data['unexplained'])} unexplained missed mutant(s) in "
                f"{where(run, created)}: {'; '.join(data['unexplained'])}; fix them, then re-run "
                "the slice"
            )
    for label in sorted(set(latest) - set(labels)):
        run, created, data = latest[label]
        if clean(data):
            report.notes.append(
                f"slice {label!r} is no longer in the rotation; its latest run is clean"
            )
        elif superseded(data["files"], created):
            report.notes.append(
                f"slice {label!r} is no longer in the rotation; superseded by newer clean runs"
            )
        else:
            names = ", ".join(repr(s.label) for s in covering(data["files"])) or "none"
            report.problems.append(
                f"slice {label!r} is no longer in the rotation and its latest run "
                f"{where(run, created)} is not clean: re-run the slices that now cover its "
                f"files: {names}"
            )
    for run, created, reason in unread:
        try:
            rotation = rotation_at(str(run["head_sha"]))
        except Exception as err:  # any failure is reported, the check fails
            report.problems.append(
                f"{where(run, created)}: {reason}; its slice is unknown (the rotation at "
                f"{str(run['head_sha'])[:7]} could not be read: {err})"
            )
            continue
        m = RUN_SLICE.search(str(run.get("display_title") or ""))
        index = int(m.group(1)) if m else week_slice(created, len(rotation))
        if not 0 <= index < len(rotation):
            report.problems.append(
                f"{where(run, created)}: {reason}; slice {index} is not in the rotation of "
                f"{str(run['head_sha'])[:7]}"
            )
            continue
        then = rotation[index]
        newer = latest.get(then.label)
        if then.label in labels and newer and newer[1] > created:
            continue
        if then.label not in labels and superseded(then.paths(), created):
            report.notes.append(
                f"slice {then.label!r} of {where(run, created)} is no longer in the rotation; "
                "superseded by newer clean runs"
            )
            continue
        report.problems.append(
            f"slice {then.label!r}: {where(run, created)} has no readable result ({reason}): "
            f"re-run slice {index} (workflow Mutation testing, input slice)"
        )
    return report


def rotation_at_commit(sha: str) -> list[Any]:
    """The slices of the weekly rotation in tests/mutants/budget.toml at commit `sha`."""
    mutants = load_script("mutants")
    text = git("show", f"{sha}:{BUDGET_FILE}", cwd=ROOT)
    slices: list[Any] = mutants.slices_from(tomllib.loads(text))
    return slices


@dataclass
class NightlyReport:
    """What the nightly check read and found."""

    runs: int = 0
    covered_to: str = ""
    failures: list[str] = field(default_factory=list)
    problems: list[str] = field(default_factory=list)


def nightly_mutation_gaps(
    api: Api,
    download: Download,
    repo: str,
    since: datetime,
    tag_commit: str,
    release_commit: str,
    ancestor: Callable[[str, str], bool],
    changed: Callable[[str, str], bool],
    local: list[dict[str, Any]],
) -> NightlyReport:
    """The nightly runs of main since the tag (ADR 0021, amendment of 2026-12-21).

    (a) A nightly run that did not succeed is covered by a later clean run whose base is not
    newer than its base and whose head is not older than its head. (b) The clean runs cover the
    core from the tag (`covered_to` of scripts/mutation_results.py, the definition the nightly
    run and Prepare release use); every core line changed after the covered range fails the
    release. `local` holds the results of the final run of Prepare release."""
    report = NightlyReport(covered_to=tag_commit)
    runs = read_nightly_runs(api, download, repo, since)
    report.runs = len(runs)
    chain = intervals(runs)
    for run in runs:
        if run.run.get("conclusion") == "success" and not run.clean:
            state = (
                f"no readable result ({run.reason})" if run.data is None else "a result not clean"
            )
            report.problems.append(f"nightly run {run.where}: {state}; its range is not counted")
    for data in local:
        if clean(data):
            chain.append((str(data["base"]), str(data["commit"])))
        else:
            report.problems.append(
                f"the final mutation run of Prepare release on {data['commit'][:7]} is not clean: "
                f"{'; '.join(data['unexplained']) or 'coverage incomplete or baseline failed'}"
            )
    clean_runs = sorted((r for r in runs if r.clean), key=lambda r: r.created)
    for run in runs:
        if run.run.get("conclusion") == "success":
            continue
        head = str(run.run["head_sha"])
        base = str(run.data["base"]) if run.data else ""
        later = [
            (str(c.data["base"]), str(c.data["commit"]))
            for c in clean_runs
            if c.created > run.created and c.data
        ] + [(str(d["base"]), str(d["commit"])) for d in local if clean(d)]
        if not any(
            ancestor(head, c_head) and (not base or ancestor(c_base, base))
            for c_base, c_head in later
        ):
            report.failures.append(
                f"nightly run {run.where} on {head[:7]} failed and no later clean run covers "
                "it: fix the cause, then run the workflow Mutation testing nightly"
            )
    report.covered_to = covered_to(chain, tag_commit, ancestor)
    if changed(report.covered_to, release_commit):
        report.problems.append(
            f"core lines changed after {report.covered_to[:7]} (the last commit covered by a clean "
            "nightly run) have no clean mutation run: Prepare release runs the final run, or run "
            "the workflow Mutation testing nightly by hand"
        )
    report.problems[:0] = report.failures
    return report


def python_matrix_jobs() -> list[str]:
    """The names of the Python test jobs of CI: every OS of the matrix (read from ci.yml, the
    one source; the macOS job of prepare-release.yml has the same names)."""
    checks = load_script("required_checks")
    workflow = yaml.safe_load(CI_WORKFLOW.read_text(encoding="utf-8"))
    names = [
        name
        for job_id, job in workflow["jobs"].items()
        for name in checks.job_names(job_id, job)
        if name.startswith("Python ")
    ]
    return sorted(set(names))


def full_adapter_matrix_gaps(action: Path = PYTHON_TESTS_ACTION) -> list[str]:
    """Why the Python test jobs counted on the release commit might not run the full adapter
    matrix: the pytest step of the action must set FULL_ADAPTER_MATRIX, and FULL_LOAN_SAMPLE for
    the full sample of the loans, with FULL_ADAPTER_MATRIX_EXPRESSION, which is `1` for every
    event of OS_MATRIX_RUNS (none is a pull request)."""
    gaps = [
        f"{name} counts a pull request run"
        for name, event in OS_MATRIX_RUNS
        if event == "pull_request"
    ]
    steps = yaml.safe_load(action.read_text(encoding="utf-8"))["runs"]["steps"]
    pytest_steps = [s for s in steps if "pytest" in str(s.get("run", ""))]
    if len(pytest_steps) != 1:
        return [*gaps, f"{action.name}: {len(pytest_steps)} pytest steps, expected 1"]
    env = pytest_steps[0].get("env") or {}
    value = env.get(FULL_ADAPTER_MATRIX)
    if value != FULL_ADAPTER_MATRIX_EXPRESSION:
        gaps.append(f"{action.name}: {FULL_ADAPTER_MATRIX} is {value!r}, not the full matrix")
    sample = env.get(FULL_LOAN_SAMPLE)
    if sample != FULL_ADAPTER_MATRIX_EXPRESSION:
        gaps.append(f"{action.name}: {FULL_LOAN_SAMPLE} is {sample!r}, not the full sample")
    return gaps


def os_matrix_gaps(api: Api, repo: str, sha: str) -> list[str]:
    """Python test jobs (Linux, Windows and macOS) that did not succeed in any run of
    OS_MATRIX_RUNS on `sha`. Pull requests run Linux only (ADR 0021, amendment of 2026-12-21);
    pushes to main add Windows, and macOS runs in Prepare release or in CI run by hand
    (amendment of 2026-12-22). A job counts as green when it succeeded in one of those runs;
    otherwise the conclusion of its newest run is reported."""
    found = api(f"repos/{repo}/actions/runs?head_sha={sha}&per_page={PER_PAGE}")
    runs = [r for r in found["workflow_runs"] if (r.get("name"), r.get("event")) in OS_MATRIX_RUNS]
    if not runs:
        return [f"no run of CI or Prepare release on {sha[:7]}"]
    seen: dict[str, str] = {}  # job name -> "success", or the conclusion of its newest run
    for run in runs:  # newest first
        for job in pages(api, f"repos/{repo}/actions/runs/{run['id']}/jobs", "jobs"):
            conclusion = job.get("conclusion") or "not finished"
            if job["name"] not in seen or conclusion == "success":
                seen[job["name"]] = conclusion
    return [
        f"{name}: {seen.get(name, 'not run')}"
        for name in python_matrix_jobs()
        if seen.get(name) != "success"
    ]


def mutation_checks(
    last: str | None,
    record: Callable[[bool, str], None],
    *,
    api: Api = gh_api,
    download: Download = gh_download,
    rotation_at: Rotation = rotation_at_commit,
    current: list[Any] | None = None,
    release_commit: str = "HEAD",
    nightly_local: list[dict[str, Any]] | None = None,
) -> None:
    """The online checks of mutation testing since the last tag (ADR 0021, amendment of
    2026-12-21): the nightly runs (failures covered, then the core covered) and the weekly
    slices. Each records one line; any failure records FAIL with its reason, so the report of
    every check prints."""
    if last is None:
        record(True, "mutation testing: no earlier tag, no result to read")
        return
    tag = f"v{last}"
    try:
        since = tag_time(tag)
        report = nightly_mutation_gaps(
            api, download, REPO, since, git("rev-list", "-n", "1", tag, cwd=ROOT).strip(),
            git("rev-parse", release_commit, cwd=ROOT).strip(), is_ancestor, core_changed,
            nightly_local or [],
        )  # fmt: skip
        record(
            not report.problems,
            f"nightly mutation runs since {tag}: {report.runs} read, core covered to "
            f"{report.covered_to[:7]}"
            + (f": {' | '.join(report.problems)}" if report.problems else ", all clean"),
        )
    except Exception as err:  # recorded as a failing check with its reason
        record(False, f"nightly mutation runs could not be checked: {type(err).__name__}: {err}")
    try:
        since = tag_time(tag)
        slices = current if current is not None else load_script("mutants").load_slices()
        weekly = weekly_mutation_gaps(api, download, REPO, since, slices, rotation_at)
        notes = f"; {'; '.join(weekly.notes)}" if weekly.notes else ""
        record(
            not weekly.problems,
            f"weekly mutation slices since {tag}: {weekly.runs} runs and {weekly.slices} "
            f"slices read"
            + (f": {' | '.join(weekly.problems)}" if weekly.problems else ", all clean")
            + notes,
        )
    except Exception as err:  # recorded as a failing check with its reason
        record(False, f"weekly mutation slices could not be checked: {type(err).__name__}: {err}")
    try:
        sha = git("rev-parse", release_commit, cwd=ROOT).strip()
        gaps = os_matrix_gaps(api, REPO, sha)
        record(
            not gaps,
            f"full OS matrix of CI green on the release commit {sha[:7]}"
            + (f": {'; '.join(gaps)}" if gaps else ""),
        )
    except Exception as err:  # recorded as a failing check with its reason
        record(False, f"the OS matrix could not be checked: {type(err).__name__}: {err}")


def catalogue_entries() -> list[dict[str, str]]:
    """The entries of the code catalogue, as the engine builds it."""
    import fairmark

    entries: list[dict[str, str]] = fairmark.codes()["entries"]
    return entries


def ready(version: str, offline: bool, nightly_local: list[dict[str, Any]] | None = None) -> int:
    results: list[tuple[bool, str]] = []

    def record(ok: bool, text: str) -> None:
        results.append((ok, text))

    if not is_release(version):
        print(f"FAIL  {version} is not X.Y.Z or X.Y.Z-(alpha|beta|rc).N")
        return 1
    pre = SEMVER.match(version).group(4)  # type: ignore[union-attr]

    try:
        tags = git("tag", "-l", "v*", cwd=ROOT)
    except subprocess.CalledProcessError:
        tags = ""  # no tags readable: the version is checked as the first one
    previous = [t[1:] for t in tags.split() if is_release(t[1:])]
    last = max(previous, key=key) if previous else None
    record(
        last is None or key(version) > key(last),
        f"newer than the last tag ({last or 'none'})",
    )

    roadmap = load_roadmap()
    target = key(version)[:3]
    for m in roadmap["milestones"]:
        if key(m["release"])[:3] > target:
            continue
        open_tasks = [
            t for e in m["epics"] for t in e["tasks"] if t.get("status", "open") == "open"
        ]
        if not open_tasks:
            record(True, f"{m['title']} complete")
        elif pre:
            record(True, f"{m['title']}: {len(open_tasks)} open tasks (allowed in a pre-release)")
        else:
            numbers = ", ".join(f"#{t['issue']}" for t in open_tasks[:8])
            record(False, f"{m['title']}: {len(open_tasks)} open tasks ({numbers})")

    fragments = [
        p for p in (ROOT / "changes").iterdir() if p.suffix == ".md" and p.name != "README.md"
    ]
    record(bool(fragments), f"{len(fragments)} release note fragments in changes/")

    for label, cmd in [
        ("roadmap consistent", ["python", "scripts/roadmap.py", "check"]),
        ("translations current", ["python", "scripts/i18n.py", "check"]),
        ("schemas current", ["python", "scripts/schema_snapshots.py", "--check"]),
        ("version files consistent", ["python", "scripts/version.py", "check"]),
        ("method status meets the promotion rule", ["python", "scripts/method_status.py", "check"]),
    ]:
        ok, last_line = run(sys.executable, *cmd[1:])
        record(ok, f"{label}" + ("" if ok else f": {last_line}"))

    matrix = full_adapter_matrix_gaps()
    record(
        not matrix,
        "the counted Python test jobs run every input on every MCP transport "
        f"({FULL_ADAPTER_MATRIX}=1)" + (f": {'; '.join(matrix)}" if matrix else ""),
    )

    misdated = misdated_schema_versions(version)
    record(
        not misdated,
        "every schema version is unreleased or introduced in this release or earlier"
        + (f": {', '.join(misdated)}" if misdated else ""),
    )

    later = codes_added_later(version, catalogue_entries())
    record(
        not later,
        "every code is added in this version or earlier"
        + (
            f": {', '.join(later)} (set `added_in` in crates/fairmark-core/src/codes.rs)"
            if later
            else ""
        ),
    )

    legacy = legacy_methods()
    record(
        not legacy,
        "no method available on legacy grounds"
        + (f": {', '.join(legacy)} (specs/method-evidence.yaml)" if legacy else ""),
    )

    if offline:
        record(True, "online checks skipped (--offline)")
    else:
        try:
            runs = gh_api(f"repos/{REPO}/actions/runs?branch=main&event=push&per_page=20")
            ci = [r for r in runs["workflow_runs"] if r["name"] == "CI"]
            latest = ci[0] if ci else None
            record(
                latest is not None and latest["conclusion"] == "success",
                f"main is green (CI on {latest['head_sha'][:7] if latest else 'none'}: "
                f"{latest['conclusion'] if latest else 'no run'})",
            )
            pulls = gh_api(f"repos/{REPO}/pulls?state=open&per_page=100")
            numerical = [
                p["number"]
                for p in pulls
                if any(lbl["name"] == "numerical-change" for lbl in p["labels"])
            ]
            record(not numerical, f"no open numerical-change pull request {numerical or ''}")
            ok, last_line = run(sys.executable, "scripts/roadmap.py", "sync")
            record(ok, "roadmap agrees with GitHub" + ("" if ok else f": {last_line}"))
        except GhApiError as err:
            record(False, f"online checks failed: {err}")
        mutation_checks(last, record, nightly_local=nightly_local)

    for ok, text in results:
        print(f"{'OK  ' if ok else 'FAIL'}  {text}")
    failed = sum(not ok for ok, _ in results)
    print(f"\n{version}: {'ready' if not failed else f'not ready ({failed} failing)'}")
    return 1 if failed else 0


def main() -> None:
    parser = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    sub = parser.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("ready")
    r.add_argument("version")
    r.add_argument("--offline", action="store_true")
    r.add_argument(
        "--nightly-result",
        action="append",
        default=[],
        type=Path,
        help="result.json of a final mutation run of the core (Prepare release), counted as a "
        "nightly run after the others",
    )
    args = parser.parse_args()
    local = []
    for path in args.nightly_result:
        try:
            local.append(read_result(_zip_bytes(path.read_bytes())))
        except (OSError, ResultError) as err:
            print(f"FAIL  {path}: {err}")
            sys.exit(1)
    sys.exit(ready(args.version, args.offline, local))


def _zip_bytes(raw: bytes) -> bytes:
    """A result file as the archive `read_result` reads, so one validation serves both."""
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr(RESULT_FILE, raw)
    return buf.getvalue()


if __name__ == "__main__":
    main()
