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
rule and none is available on legacy grounds (ADR 0012); online: main is green, no open pull
request carries `numerical-change`, the roadmap agrees with GitHub, and mutation testing since the
last tag is clean (ADR 0021): every pull request merged since the tag that changed the core has a
successful mutation check on its head commit, and the latest run of every weekly slice since the
tag is complete with no unexplained missed mutant (results read from the artifact
`mutants-result`; no run is started). Exit 1 when any check fails.
"""

from __future__ import annotations

import argparse
import io
import json
import re
import subprocess
import sys
import tomllib
import zipfile
from collections.abc import Callable, Iterator
from dataclasses import dataclass, field
from datetime import datetime
from pathlib import Path
from typing import Any
from urllib.parse import quote

import _common
import yaml
from _common import REPO, ROOT, SEMVER, GhApiError, gh_api, git, load_roadmap, load_script
from _common import release_key as key

# Mutation testing (ADR 0021 D6).
CORE_SRC = "crates/fairmark-core/src/"
PR_MUTATION_CHECK = "Mutation testing · changed lines of the core / Summary"
# Check runs created by GitHub Actions only: another app cannot publish a check of that name.
GITHUB_ACTIONS_APP_ID = 15368
WEEKLY_WORKFLOW = "mutants.yml"
RESULT_ARTIFACT = "mutants-result"
RESULT_FILE = "result.json"
RESULT_VERSION = 1  # RESULT_VERSION of scripts/mutants.py
RESULT_MAX_BYTES = 1024 * 1024
BUDGET_FILE = "tests/mutants/budget.toml"
# The run name of a manual run of one slice (mutants.yml, run-name).
RUN_SLICE = re.compile(r"slice\s*(\d+)\s*$")
PER_PAGE = 100

Api = Callable[[str], Any]
Download = Callable[[str], bytes]
Rotation = Callable[[str], list[Any]]  # commit -> the slices of tests/mutants/budget.toml there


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


def gh_download(path: str) -> bytes:
    """The raw answer of `gh api <path>` (an artifact archive); a failure raises GhApiError."""
    out = subprocess.run([*_common.GH, "api", path], capture_output=True)
    if out.returncode != 0:
        raise GhApiError([path], out.returncode, out.stderr.decode("utf-8", "replace"))
    return out.stdout


def when(text: str) -> datetime:
    """A time of the GitHub API or of git (ISO 8601, `Z` or an offset)."""
    return datetime.fromisoformat(text)


def tag_time(tag: str) -> datetime:
    """The commit time of a tag: a lower bound of what can be merged after it."""
    return when(git("log", "-1", "--format=%cI", tag, cwd=ROOT).strip())


def in_tag(sha: str, tag: str) -> bool:
    """Whether commit `sha` is in `tag` (an ancestor of it). An unknown commit is not: it is
    checked rather than skipped."""
    out = subprocess.run(
        ["git", "merge-base", "--is-ancestor", sha, tag], cwd=ROOT, capture_output=True
    )
    return out.returncode == 0


def pages(api: Api, path: str, key_name: str | None = None) -> Iterator[Any]:
    """The items of every page of a list of the REST API, one page at a time."""
    page = 1
    sep = "&" if "?" in path else "?"
    while True:
        answer = api(f"{path}{sep}per_page={PER_PAGE}&page={page}")
        items = answer[key_name] if key_name else answer
        if not isinstance(items, list):
            raise TypeError(f"{path}: expected a list, got {type(items).__name__}")
        yield from items
        if len(items) < PER_PAGE:
            return
        page += 1


def pr_mutation_gaps(
    api: Api, repo: str, since: datetime, merged_in_tag: Callable[[str], bool]
) -> tuple[list[str], int]:
    """Pull requests merged into main after the last tag that changed the core without a
    successful mutation check on their head commit, and the number of core pull requests checked
    (ADR 0021 D6, check 1). A gap is a merge that bypassed the required gate.

    A pull request is after the tag when its merge commit is not in the tag; `since`, the commit
    time of the tag, only ends the listing (sorted by last update, newest first)."""
    gaps: list[str] = []
    checked = 0
    listing = f"repos/{repo}/pulls?state=closed&base=main&sort=updated&direction=desc"
    name = quote(PR_MUTATION_CHECK, safe="")
    for pr in pages(api, listing):
        if when(pr["updated_at"]) <= since:
            break
        if not pr.get("merged_at"):
            continue
        merge = pr.get("merge_commit_sha")
        if merge and merged_in_tag(merge):
            continue
        number = pr["number"]
        changed = pages(api, f"repos/{repo}/pulls/{number}/files")
        if not any(
            str(f.get(k) or "").startswith(CORE_SRC)
            for f in changed
            for k in ("filename", "previous_filename")
        ):
            continue
        checked += 1
        sha = pr["head"]["sha"]
        runs = api(
            f"repos/{repo}/commits/{sha}/check-runs?check_name={name}"
            f"&app_id={GITHUB_ACTIONS_APP_ID}&per_page={PER_PAGE}"
        )
        conclusions = [str(r.get("conclusion")) for r in runs["check_runs"]]
        if "success" not in conclusions:
            gaps.append(
                f"#{number} ({sha[:7]}): no successful check ({', '.join(conclusions) or 'none'})"
            )
    return gaps, checked


def week_slice(day: datetime, cycle: int) -> int:
    """The index of the slice a scheduled run of `day` tests (scripts/mutants.py slice)."""
    week: int = load_script("mutants").week_number(day.date())
    return week % cycle


class ResultError(ValueError):
    """A result artifact that cannot be read; the message is the reason."""


# Keys of the result file and their types (scripts/mutants.py write_result).
RESULT_TYPES: dict[str, tuple[type, ...]] = {
    "version": (int,),
    "slice_label": (str,),
    "files": (list,),
    "commit": (str,),
    "coverage_complete": (bool,),
    "baseline_ok": (bool,),
    "unexplained": (list,),
}


def read_result(blob: bytes) -> dict[str, Any]:
    """The result file of a weekly run, from its artifact archive, validated."""
    try:
        with zipfile.ZipFile(io.BytesIO(blob)) as z:
            try:
                info = z.getinfo(RESULT_FILE)
            except KeyError:
                raise ResultError(f"no {RESULT_FILE} in the artifact") from None
            if info.file_size > RESULT_MAX_BYTES:
                raise ResultError(f"{RESULT_FILE} larger than {RESULT_MAX_BYTES} bytes")
            raw = z.read(info)[: RESULT_MAX_BYTES + 1]
    except zipfile.BadZipFile:
        raise ResultError("not a zip archive") from None
    if len(raw) > RESULT_MAX_BYTES:
        raise ResultError(f"{RESULT_FILE} larger than {RESULT_MAX_BYTES} bytes")
    try:
        data = json.loads(raw)
    except (ValueError, UnicodeDecodeError) as err:
        raise ResultError(f"malformed JSON: {err}") from None
    if not isinstance(data, dict):
        raise ResultError("not a JSON object")
    if data.get("version") != RESULT_VERSION:
        raise ResultError(f"version {data.get('version')}, expected {RESULT_VERSION}")
    missing = sorted(set(RESULT_TYPES) - set(data))
    if missing:
        raise ResultError(f"missing keys {missing}")
    for k, types in RESULT_TYPES.items():
        value = data[k]
        # bool is an int in Python: a boolean is accepted only where one is expected.
        if not isinstance(value, types) or (isinstance(value, bool) and bool not in types):
            raise ResultError(f"{k} must be {' or '.join(t.__name__ for t in types)}")
    if not data["slice_label"].strip():
        raise ResultError("slice_label must be a non-empty string")
    if not all(isinstance(x, str) for x in [*data["files"], *data["unexplained"]]):
        raise ResultError("files and unexplained must be lists of strings")
    return data


def clean(data: dict[str, Any]) -> bool:
    return bool(data["coverage_complete"] and data["baseline_ok"] and not data["unexplained"])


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
        found = api(f"repos/{repo}/actions/runs/{run['id']}/artifacts?name={RESULT_ARTIFACT}")
        usable = [a for a in found["artifacts"] if not a.get("expired")]
        if not usable:
            unread.append((run, created, "artifact expired or never written"))
            continue
        try:
            data = read_result(download(f"repos/{repo}/actions/artifacts/{usable[0]['id']}/zip"))
        except ResultError as err:
            unread.append((run, created, f"unreadable result: {err}"))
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


def mutation_checks(
    last: str | None,
    record: Callable[[bool, str], None],
    *,
    api: Api = gh_api,
    download: Download = gh_download,
    rotation_at: Rotation = rotation_at_commit,
    current: list[Any] | None = None,
) -> None:
    """The two online checks of mutation testing since the last tag (ADR 0021 D6). Each records
    one line; any failure records FAIL with its reason, so the report of every check prints."""
    if last is None:
        record(True, "mutation testing: no earlier tag, no result to read")
        return
    tag = f"v{last}"
    try:
        since = tag_time(tag)
        gaps, checked = pr_mutation_gaps(api, REPO, since, lambda sha: in_tag(sha, tag))
        record(
            not gaps,
            f"every pull request merged since {tag} that changed the core passed mutation "
            f"testing ({checked} checked)" + (f": {'; '.join(gaps)}" if gaps else ""),
        )
    except Exception as err:  # recorded as a failing check with its reason
        record(False, f"merged pull requests could not be checked: {type(err).__name__}: {err}")
    try:
        since = tag_time(tag)
        slices = current if current is not None else load_script("mutants").load_slices()
        report = weekly_mutation_gaps(api, download, REPO, since, slices, rotation_at)
        notes = f"; {'; '.join(report.notes)}" if report.notes else ""
        record(
            not report.problems,
            f"weekly mutation slices since {tag}: {report.runs} runs and {report.slices} "
            f"slices read"
            + (f": {' | '.join(report.problems)}" if report.problems else ", all clean")
            + notes,
        )
    except Exception as err:  # recorded as a failing check with its reason
        record(False, f"weekly mutation slices could not be checked: {type(err).__name__}: {err}")


def catalogue_entries() -> list[dict[str, str]]:
    """The entries of the code catalogue, as the engine builds it."""
    import fairmark

    entries: list[dict[str, str]] = fairmark.codes()["entries"]
    return entries


def ready(version: str, offline: bool) -> int:
    results: list[tuple[bool, str]] = []

    def record(ok: bool, text: str) -> None:
        results.append((ok, text))

    if not SEMVER.match(version):
        print(f"FAIL  {version} is not X.Y.Z or X.Y.Z-(alpha|beta|rc).N")
        return 1
    pre = SEMVER.match(version).group(4)  # type: ignore[union-attr]

    try:
        tags = git("tag", "-l", "v*", cwd=ROOT)
    except subprocess.CalledProcessError:
        tags = ""  # no tags readable: the version is checked as the first one
    previous = [t[1:] for t in tags.split() if SEMVER.match(t[1:])]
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
        mutation_checks(last, record)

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
    args = parser.parse_args()
    sys.exit(ready(args.version, args.offline))


if __name__ == "__main__":
    main()
