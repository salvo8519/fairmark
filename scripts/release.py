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
import zipfile
from collections.abc import Callable, Iterator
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
WEEKLY_WORKFLOW = "mutants.yml"
RESULT_ARTIFACT = "mutants-result"
RESULT_VERSION = 1  # RESULT_VERSION of scripts/mutants.py
# The run name of a manual run of one slice (mutants.yml, run-name).
RUN_SLICE = re.compile(r"slice (\d+)$")
PER_PAGE = 100

Api = Callable[[str], Any]
Download = Callable[[str], bytes]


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
    """The commit time of a tag: what is merged after it ships in the next release."""
    return when(git("log", "-1", "--format=%cI", tag, cwd=ROOT).strip())


def pages(api: Api, path: str, key_name: str | None = None) -> Iterator[Any]:
    """The items of every page of a list of the REST API, one page at a time."""
    page = 1
    while True:
        answer = api(f"{path}&per_page={PER_PAGE}&page={page}" if "?" in path else
                     f"{path}?per_page={PER_PAGE}&page={page}")  # fmt: skip
        items = answer[key_name] if key_name else answer
        yield from items
        if len(items) < PER_PAGE:
            return
        page += 1


def pr_mutation_gaps(api: Api, repo: str, since: datetime) -> tuple[list[str], int]:
    """Pull requests merged into main after `since` that changed the core without a successful
    mutation check on their head commit, and the number of core pull requests checked. A gap is a
    merge that bypassed the required check (ADR 0021 D6, check 1)."""
    gaps: list[str] = []
    checked = 0
    listing = f"repos/{repo}/pulls?state=closed&base=main&sort=updated&direction=desc"
    for pr in pages(api, listing):
        # Sorted by last update: a pull request merged after `since` was updated after it.
        if when(pr["updated_at"]) <= since:
            break
        if not pr.get("merged_at") or when(pr["merged_at"]) <= since:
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
        name = quote(PR_MUTATION_CHECK, safe="")
        runs = api(f"repos/{repo}/commits/{sha}/check-runs?check_name={name}&per_page={PER_PAGE}")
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


def read_result(blob: bytes) -> dict[str, Any]:
    with zipfile.ZipFile(io.BytesIO(blob)) as z:
        data: dict[str, Any] = json.loads(z.read("result.json"))
    return data


def weekly_mutation_gaps(
    api: Api, download: Download, repo: str, since: datetime, slices: list[str]
) -> list[str]:
    """Slices of the weekly rotation whose latest run on main after `since` is not clean
    (ADR 0021 D6, check 2). `slices` are the labels of the current rotation, by index.

    A run without its result (artifact expired, or never written) is attributed to its slice:
    the index in its run name for a manual run of one slice, the slice of its week otherwise. It
    fails only when no newer result of that slice exists."""
    latest: dict[str, tuple[dict[str, Any], dict[str, Any]]] = {}
    missing: list[tuple[dict[str, Any], int]] = []
    problems: list[str] = []
    listing = f"repos/{repo}/actions/workflows/{WEEKLY_WORKFLOW}/runs?branch=main&status=completed"
    for run in pages(api, listing, "workflow_runs"):  # newest first
        created = when(run["created_at"])
        if created <= since:
            break
        where = f"{run['html_url']} ({created.date().isoformat()})"
        found = api(f"repos/{repo}/actions/runs/{run['id']}/artifacts?name={RESULT_ARTIFACT}")
        usable = [a for a in found["artifacts"] if not a.get("expired")]
        if not usable:
            m = RUN_SLICE.search(str(run.get("display_title") or ""))
            index = int(m.group(1)) if m else week_slice(created, len(slices))
            missing.append((run, index))
            continue
        data = read_result(download(f"repos/{repo}/actions/artifacts/{usable[0]['id']}/zip"))
        if data.get("version") != RESULT_VERSION:
            problems.append(
                f"{where}: result file of version {data.get('version')}, expected "
                f"{RESULT_VERSION} (scripts/mutants.py)"
            )
            continue
        latest.setdefault(str(data.get("slice_label")), (run, data))
    for label in slices:
        if label not in latest:
            continue
        run, data = latest[label]
        where = f"{run['html_url']} ({when(run['created_at']).date().isoformat()})"
        if not data.get("coverage_complete") or not data.get("baseline_ok", True):
            problems.append(
                f"slice {label!r}: coverage incomplete or baseline failed in {where}: "
                "re-run the slice"
            )
        elif data.get("unexplained"):
            found_list = "; ".join(str(m) for m in data["unexplained"])
            problems.append(
                f"slice {label!r}: {len(data['unexplained'])} unexplained missed mutant(s) in "
                f"{where}: {found_list}; fix them, then re-run the slice"
            )
    for run, index in missing:
        created = when(run["created_at"])
        label = slices[index] if 0 <= index < len(slices) else f"slice {index}"
        newer = latest.get(label)
        if newer and when(newer[0]["created_at"]) > created:
            continue
        problems.append(
            f"slice {label!r}: {run['html_url']} ({created.date().isoformat()}) has no result "
            f"(artifact expired or never written): re-run slice {index} (workflow Mutation "
            "testing, input slice)"
        )
    return problems


def mutation_checks(last: str | None, record: Callable[[bool, str], None]) -> None:
    """The two online checks of mutation testing since the last tag (ADR 0021 D6)."""
    if last is None:
        record(True, "mutation testing: no earlier tag, no result to read")
        return
    since = tag_time(f"v{last}")
    gaps, checked = pr_mutation_gaps(gh_api, REPO, since)
    record(
        not gaps,
        f"every pull request merged since v{last} that changed the core passed mutation testing "
        f"({checked} checked)" + (f": {'; '.join(gaps)}" if gaps else ""),
    )
    slices = [s.label for s in load_script("mutants").load_slices()]
    problems = weekly_mutation_gaps(gh_api, gh_download, REPO, since, slices)
    record(
        not problems,
        f"every weekly mutation slice run since v{last} is clean"
        + (f": {' | '.join(problems)}" if problems else ""),
    )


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
            ci = [r for r in runs["workflow_runs"] if r["name"] == "CI"]  # type: ignore[index]
            latest = ci[0] if ci else None
            record(
                bool(latest) and latest["conclusion"] == "success",
                f"main is green (CI on {latest['head_sha'][:7] if latest else 'none'}: "
                f"{latest['conclusion'] if latest else 'no run'})",
            )
            pulls = gh_api(f"repos/{REPO}/pulls?state=open&per_page=100")
            numerical = [
                p["number"]
                for p in pulls  # type: ignore[union-attr]
                if any(lbl["name"] == "numerical-change" for lbl in p["labels"])
            ]
            record(not numerical, f"no open numerical-change pull request {numerical or ''}")
            ok, last_line = run(sys.executable, "scripts/roadmap.py", "sync")
            record(ok, "roadmap agrees with GitHub" + ("" if ok else f": {last_line}"))
            mutation_checks(last, record)
        except GhApiError as err:
            record(False, f"online checks failed: {err}")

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
