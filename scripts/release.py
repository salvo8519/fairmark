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
request carries `numerical-change`, and the roadmap agrees with GitHub. Exit 1 when any check fails.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

import yaml
from _common import REPO, ROOT, GhApiError, gh_api, git, load_roadmap, load_script

SEMVER = re.compile(r"^(\d+)\.(\d+)\.(\d+)(?:-((?:alpha|beta|rc)\.\d+))?\Z")


def key(version: str) -> tuple[int, int, int, int, str]:
    """Order of versions: a pre-release comes before its release."""
    m = SEMVER.match(version)
    if not m:
        raise ValueError(version)
    major, minor, patch, pre = m.groups()
    return (int(major), int(minor), int(patch), 0 if pre else 1, pre or "")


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
    decision 3)."""
    snap = load_script("schema_snapshots")
    out = []
    for manifest in snap.manifests(snap.schema_history(schemas)).values():
        for record in manifest["versions"].values():
            stamped = record.get("introduced_in")
            if stamped == snap.UNRELEASED:
                continue
            if isinstance(stamped, str) and SEMVER.match(stamped) and key(stamped) <= key(version):
                continue
            out.append(f"{record['file']} (introduced_in {stamped})")
    return sorted(out)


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
