"""Mutation testing of fairmark-core: exclusions, per-module summary and the pull-request gate.

cargo-mutants (configured in `.cargo/mutants.toml`) writes one `mutants.out` directory per
run or shard. This script reads their `outcomes.json` files and:

    python scripts/mutants.py check-exclusions
        validate tests/mutants/equivalent.toml (every entry names one mutant, a reason and a
        reviewer; no blanket exclusions)
    python scripts/mutants.py summary DIR [DIR ...] [--gate] [--full] [--json FILE]
        print a Markdown table per module (caught, missed, equivalent, unviable, timeout) and
        the missed mutants; with --gate exit 1 when a missed mutant is not recorded as
        equivalent; with --full also report equivalent entries that no longer match a missed
        mutant (stale entries: the mutant is now caught, unviable or gone; only meaningful on a run
        of the whole core); with --stale-in FILE ... the same, limited to entries of those files
        (a run that tested every mutant of them); with --json FILE also write the result of the
        run (slice, commit, counts, unexplained missed mutants, coverage), which
        `scripts/release.py ready` reads (ADR 0021)
    python scripts/mutants.py check-slices [--list FILE] [--require-cargo-mutants] [--table]
        validate tests/mutants/budget.toml: the budgets, the weekly slices cover every source
        file of the core exactly once, and every slice (or part) fits the shards of the weekly
        budget, counted from `cargo mutants --list` (run here, or read from FILE); without
        cargo-mutants the capacity is skipped with a message, or fails with
        --require-cargo-mutants (CI)
    python scripts/mutants.py slice [--date YYYY-MM-DD | --index N]
        the slice of the weekly rotation for a date (default today, UTC) or by index
    python scripts/mutants.py plan --kind pr|nightly|weekly --list FILE [--part K/M]
        the shards of a run: their number from the mutants listed in FILE (`cargo mutants
        --list`) and the time budget, and the `--shard` argument of each; a pull request takes
        `long_run_minutes` shards when `run_minutes` shards would exceed `max_shards`
    python scripts/mutants.py nightly-base --repo OWNER/NAME [--input-base REF] [--input-head REF]
        the range of the nightly run of main: from the end of the covered chain (the clean
        nightly results since the last release tag, `covered_to` of scripts/mutation_results.py,
        the definition Prepare release and release.py use) to HEAD; a manual range has its own
        label and is verified (base before head, head on main)
    python scripts/mutants.py verify-head --head REF [--checkout]
        the full SHA of REF when it is an ancestor of origin/main, otherwise exit 1; with
        --checkout, check it out after the verification (a run that tests another head than
        its own commit: no code of that head runs before it is verified)
    python scripts/mutants.py nightly-head --base SHA --diff FILE
        within the nightly budget: the furthest commit after the base whose changed core lines
        fit; checks it out, rewrites FILE and declares the commits left to the next run
    python scripts/mutants.py coverage EXPECTED DIR --exit-status N --run-minutes M
        one shard: exit 1 with "mutation coverage incomplete" and the untested mutants when DIR
        has no outcome for a mutant listed in EXPECTED
    python scripts/mutants.py completeness --plan DIR --shards DIR [--jobs FILE --logs DIR]
        the whole run: every shard of the plan reported every mutant; otherwise exit 1 and say,
        per shard, whether it stopped at its time budget, hit the job time limit, lost its runner
        (infrastructure) or failed, with the untested mutants

Equivalent mutants are applied after the run, not passed to cargo-mutants as exclusions: they
are still built and tested, so an entry that stops being equivalent (because a test now
catches the mutant, or the code changed) is visible in the next full run.

Policy and triage rules: docs/en/project/mutation-testing.md.
"""

from __future__ import annotations

import argparse
import dataclasses
import datetime as dt
import json
import math
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from collections import Counter
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import mutation_results as mr
from _common import ROOT

EXCLUSIONS = ROOT / "tests" / "mutants" / "equivalent.toml"
BUDGET = ROOT / "tests" / "mutants" / "budget.toml"
# The pinned cargo-mutants (CI installs this version; docs/en/project/mutation-testing.md).
CARGO_MUTANTS_VERSION = "27.1.0"
CARGO_MUTANTS = (
    "cargo",
    "mutants",
    "--package",
    "fairmark-core",
    "--no-shuffle",
    "--colors",
    "never",
)
CORE_SRC = "crates/fairmark-core/src/"
SRC = ROOT / CORE_SRC
# The weeks of the rotation are counted from this Monday (ISO weeks, Monday to Sunday, UTC).
EPOCH_MONDAY = dt.date(1970, 1, 5)
# Exit status of `timeout` when it stopped cargo-mutants at the end of the time budget (SIGINT),
# and when cargo-mutants ended by SIGKILL (128 + 9). `--kill-after` sends SIGKILL
# KILL_AFTER_MINUTES after the budget, but 137 alone does not say who sent it: in the nightly run
# 51314900802 a shard ended with 137 within a second of its 30-minute budget (issue #544). The
# reason reports the elapsed time of the command when the workflow passes it, never a guess.
TIMEOUT_EXIT = 124
KILLED_EXIT = 137
KILL_AFTER_MINUTES = 2
# The status file a shard writes beside outcomes.json.
STATUS_FILE = "shard-status.json"
# How a lost runner and a job time limit appear in the log of a GitHub Actions job.
RUNNER_LOST = (
    "The runner has received a shutdown signal",
    "lost communication with the server",
)
JOB_TIME_LIMIT = "has exceeded the maximum execution time"
OUTCOMES = ("caught", "missed", "equivalent", "unviable", "timeout", "failure")
SUMMARY_TO_OUTCOME = {
    "CaughtMutant": "caught",
    "MissedMutant": "missed",
    "Unviable": "unviable",
    "Timeout": "timeout",
    "Failure": "failure",
}
REQUIRED_KEYS = ("file", "function", "mutation", "line", "reason", "reviewer")
# The reviewer is the GitHub login of the maintainer who approved the entry, nothing else: a
# placeholder such as "pending" is rejected, so an entry cannot pass unapproved. The
# maintainers are the owners named in CODEOWNERS (one source of truth).
GITHUB_LOGIN = re.compile(r"^[A-Za-z0-9-]+$")
CODEOWNERS = ROOT / ".github" / "CODEOWNERS"


def maintainers(path: Path | None = None) -> set[str]:
    """The GitHub logins that own paths in CODEOWNERS (`@login`; teams `@org/team` excluded)."""
    path = path or CODEOWNERS
    out: set[str] = set()
    for line in path.read_text(encoding="utf-8").splitlines():
        fields = line.split("#", 1)[0].split()
        for owner in fields[1:]:
            login = owner.removeprefix("@")
            if owner.startswith("@") and GITHUB_LOGIN.match(login):
                out.add(login)
    return out


ALLOWED_KEYS = set(REQUIRED_KEYS)


@dataclass(frozen=True)
class Mutant:
    """One tested mutant, as reported by cargo-mutants."""

    file: str
    line: int
    function: str
    mutation: str
    outcome: str

    @property
    def module(self) -> str:
        return module_of(self.file)

    def describe(self) -> str:
        return f"{self.file}:{self.line}: {self.mutation}"


@dataclass(frozen=True)
class Equivalent:
    """A reviewed equivalent mutant: one mutation in one function at one line.

    Matching is by exact text and line, never by pattern, so an entry cannot exclude more than
    the one mutation it names.
    """

    file: str
    function: str
    mutation: str
    reason: str
    reviewer: str
    line: int

    def matches(self, m: Mutant) -> bool:
        return (
            m.file == self.file
            and m.function == self.function
            and m.mutation == self.mutation
            and m.line == self.line
        )


def module_of(path: str) -> str:
    """`crates/fairmark-core/src/dcf/engine.rs` -> `dcf/engine`; `tv/mod.rs` -> `tv`."""
    rel = path.removeprefix(CORE_SRC).removesuffix(".rs")
    return rel.removesuffix("/mod") if rel.endswith("/mod") else rel


def belongs_to(mutation: str, function: str) -> bool:
    """The mutation text names its function: "... in <function>" for a change inside the body,
    "replace <function> -> <type> with ..." or "replace <function> with ..." for the whole body.
    """
    return (
        mutation.endswith(f" in {function}")
        or mutation.startswith(f"replace {function} -> ")
        or mutation.startswith(f"replace {function} with ")
    )


def load_exclusions(path: Path | None = None) -> tuple[list[Equivalent], list[str]]:
    """Read and validate the exclusions file; return the entries and the problems found."""
    path = path or EXCLUSIONS
    data = tomllib.loads(path.read_text(encoding="utf-8"))
    problems: list[str] = []
    owners = maintainers()
    if not owners:
        problems.append("no maintainer login in .github/CODEOWNERS: no entry can be approved")
    unknown = set(data) - {"equivalent"}
    if unknown:
        problems.append(f"unknown top-level keys: {sorted(unknown)}")
    entries: list[Equivalent] = []
    seen: set[tuple[str, str, str, int]] = set()
    for i, raw in enumerate(data.get("equivalent", [])):
        where = f"equivalent[{i}]"
        if not isinstance(raw, dict):
            problems.append(f"{where}: must be a table")
            continue
        missing = [k for k in REQUIRED_KEYS if not str(raw.get(k, "")).strip()]
        extra = sorted(set(raw) - ALLOWED_KEYS)
        if missing:
            problems.append(f"{where}: missing or empty {missing}")
        if extra:
            problems.append(f"{where}: unknown keys {extra}")
        if missing or extra:
            continue
        file, function, mutation = str(raw["file"]), str(raw["function"]), str(raw["mutation"])
        if not file.startswith(CORE_SRC) or not file.endswith(".rs"):
            problems.append(f"{where}: file must be a source file under {CORE_SRC}")
        if not (ROOT / file).is_file():
            problems.append(f"{where}: file {file} does not exist")
        if not mutation.startswith(("replace ", "delete ")):
            problems.append(f"{where}: mutation must be the text cargo-mutants prints")
        if not belongs_to(mutation, function):
            problems.append(f"{where}: mutation does not belong to function {function}")
        reviewer = str(raw["reviewer"]).strip()
        if reviewer not in owners:
            problems.append(
                f"{where}: reviewer must be the GitHub login of the maintainer who approved the "
                f"entry, one of the owners in .github/CODEOWNERS ({', '.join(sorted(owners))}); "
                f"found {reviewer!r}"
            )
        line = raw["line"]
        if not isinstance(line, int) or isinstance(line, bool) or line < 1:
            problems.append(f"{where}: line must be a positive integer")
            continue
        key = (file, function, mutation, line)
        if key in seen:
            problems.append(f"{where}: duplicate of an earlier entry")
        seen.add(key)
        entries.append(
            Equivalent(
                file=file,
                function=function,
                mutation=mutation,
                reason=str(raw["reason"]).strip(),
                reviewer=str(raw["reviewer"]).strip(),
                line=line,
            )
        )
    return entries, problems


def outcomes_path(directory: Path) -> Path | None:
    """The `outcomes.json` of a `mutants.out` directory, or of its parent; None when absent."""
    for path in (directory / "outcomes.json", directory / "mutants.out" / "outcomes.json"):
        if path.is_file():
            return path
    return None


def read_outcomes(directory: Path, allow_empty: bool) -> tuple[list[Mutant], bool]:
    """Mutants tested in one `mutants.out` (or its parent) and whether its baseline passed."""
    path = outcomes_path(directory)
    if path is None:
        if allow_empty:  # --in-diff with no mutable line: cargo-mutants tests nothing
            return [], True
        raise SystemExit(f"No outcomes.json in {directory}: the run did not complete.")
    data: dict[str, Any] = json.loads(path.read_text(encoding="utf-8"))
    mutants: list[Mutant] = []
    baseline_ok = True
    for item in data.get("outcomes", []):
        scenario = item["scenario"]
        summary = item["summary"]
        if scenario == "Baseline":
            baseline_ok = summary == "Success"
            continue
        m = scenario["Mutant"]
        function = (m.get("function") or {}).get("function_name", "")
        # The name is "<file>:<line>:<col>: <mutation>"; the mutation is the stable part.
        mutation = m["name"].split(": ", 1)[1] if ": " in m["name"] else m["name"]
        mutants.append(
            Mutant(
                file=m["file"],
                line=int(m["span"]["start"]["line"]),
                function=function,
                mutation=mutation,
                outcome=SUMMARY_TO_OUTCOME.get(summary, "failure"),
            )
        )
    return mutants, baseline_ok


def mutant_seconds(directory: Path) -> list[tuple[float, float]]:
    """(build, test) seconds of each mutant tested in a `mutants.out`, baseline excluded."""
    path = outcomes_path(directory)
    if path is None:
        return []
    data: dict[str, Any] = json.loads(path.read_text(encoding="utf-8"))
    times = []
    for item in data.get("outcomes", []):
        if item["scenario"] == "Baseline":
            continue
        phases = {p["phase"]: float(p.get("duration", 0)) for p in item.get("phase_results", [])}
        times.append((phases.get("Build", 0.0), phases.get("Test", 0.0)))
    return times


def timing_line(times: list[tuple[float, float]]) -> str:
    """One line with the mean time per mutant, to keep `seconds_per_mutant` measured."""
    n = len(times)
    build = sum(b for b, _ in times) / n
    test = sum(t for _, t in times) / n
    return (
        f"Mean time per mutant: {build + test:.0f} s (build {build:.0f} s, test {test:.0f} s) "
        f"over {n} mutants; compare with `seconds_per_mutant` in tests/mutants/budget.toml."
    )


def classify(mutants: list[Mutant], entries: list[Equivalent]) -> list[Mutant]:
    """Missed mutants that a reviewed entry records as equivalent become `equivalent`."""
    out = []
    for m in mutants:
        if m.outcome == "missed" and any(e.matches(m) for e in entries):
            m = Mutant(m.file, m.line, m.function, m.mutation, "equivalent")
        out.append(m)
    return out


def table(mutants: list[Mutant]) -> str:
    """Markdown table: one row per module, then the total."""
    per_module: dict[str, Counter[str]] = {}
    for m in mutants:
        per_module.setdefault(m.module, Counter())[m.outcome] += 1
    head = "| Module | Mutants | " + " | ".join(o.capitalize() for o in OUTCOMES) + " |"
    rows = [head, "| --- " * (len(OUTCOMES) + 2) + "|"]
    total: Counter[str] = Counter()
    for module in sorted(per_module):
        c = per_module[module]
        total.update(c)
        cells = " | ".join(str(c[o]) for o in OUTCOMES)
        rows.append(f"| {module} | {sum(c.values())} | {cells} |")
    cells = " | ".join(str(total[o]) for o in OUTCOMES)
    rows.append(f"| Total | {sum(total.values())} | {cells} |")
    return "\n".join(rows)


# Version of the result file: `scripts/release.py` refuses a file of another version.
RESULT_VERSION = 1


def unexplained(mutants: list[Mutant]) -> list[Mutant]:
    """Missed mutants not recorded as equivalent, and mutants the tool failed to test."""
    return sorted((m for m in mutants if m.outcome in ("missed", "failure")), key=Mutant.describe)


def write_result(
    path: Path, args: argparse.Namespace, mutants: list[Mutant], baseline_ok: bool
) -> None:
    """The result of a run, read by `scripts/release.py ready` from the artifact
    `mutants-result` of the weekly runs (ADR 0021 D6)."""
    counts = Counter(m.outcome for m in mutants)
    data = {
        "version": RESULT_VERSION,
        "kind": args.kind,
        "base": args.base,
        "slice_index": args.slice_index,
        "slice_label": args.slice_label,
        "files": list(args.slice_files or []),
        "commit": args.commit,
        "coverage_complete": args.coverage == "complete" and not args.untested,
        "untested": args.untested,
        "deferred_commits": args.deferred_commits,
        "baseline_ok": baseline_ok,
        "counts": {o: counts[o] for o in OUTCOMES},
        "unexplained": [m.describe() for m in unexplained(mutants)],
    }
    path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def summary(args: argparse.Namespace) -> int:
    entries, problems = load_exclusions()
    if problems:
        print("\n".join(f"Exclusions file: {p}" for p in problems), file=sys.stderr)
        return 1
    mutants: list[Mutant] = []
    times: list[tuple[float, float]] = []
    baseline_failed = []
    for directory in args.dirs:
        found, ok = read_outcomes(Path(directory), args.allow_empty)
        mutants.extend(found)
        times.extend(mutant_seconds(Path(directory)))
        if not ok:
            baseline_failed.append(directory)
    mutants = classify(mutants, entries)
    lines = [f"## {args.title}", ""]
    if not mutants:
        lines.append("No mutant was tested (no mutable change in fairmark-core).")
    else:
        lines += [table(mutants), ""]
        missed = sorted((m for m in mutants if m.outcome == "missed"), key=Mutant.describe)
        timeouts = sorted((m for m in mutants if m.outcome == "timeout"), key=Mutant.describe)
        failures = sorted((m for m in mutants if m.outcome == "failure"), key=Mutant.describe)
        for label, items in (
            ("Missed mutants (triage: kill with a test or record as equivalent)", missed),
            ("Timed out (detected; check that the timeout is not too short)", timeouts),
            ("Failures of the tool (inspect the logs in the artifact)", failures),
        ):
            if items:
                lines += [f"### {label}", ""]
                lines += [f"- `{m.describe()}` in `{m.function}`" for m in items]
                lines.append("")
    if times:
        lines += [timing_line(times), ""]
    if args.full or args.stale_in:
        # Stale: no mutant it matches is still missed (caught now, unviable, or gone).
        scope = set(args.stale_in or [])
        stale = [
            e
            for e in entries
            if (args.full or e.file in scope)
            and not any(m.outcome == "equivalent" and e.matches(m) for m in mutants)
        ]
        if stale:
            lines += ["### Equivalent entries that match no missed mutant (review them)", ""]
            lines += [f"- `{e.file}`: `{e.mutation}` in `{e.function}`" for e in stale]
            lines.append("")
    for directory in baseline_failed:
        lines.append(f"Baseline tests failed in {directory}: no mutant there is meaningful.")
    if args.deferred_commits:
        lines += [
            "### Coverage partial",
            "",
            f"This run tested the lines changed up to {args.commit[:7]}; "
            f"{args.deferred_commits} later commits up to {args.deferred_to[:7]} are left to the "
            "next nightly run, which starts from the end of this one (ADR 0021).",
            "",
        ]
    if args.untested:
        lines += [
            "### Coverage partial",
            "",
            f"{args.untested} mutants of the changed lines were not tested in this run: the "
            "advisory run of a pull request has at most 6 shards (tests/mutants/budget.toml). "
            "The nightly run on main tests them (ADR 0021, amendment of 2026-12-21).",
            "",
        ]
    print("\n".join(lines))
    if args.json:
        write_result(Path(args.json), args, mutants, baseline_ok=not baseline_failed)
    if baseline_failed:
        return 1
    if args.gate:
        found = unexplained(mutants)
        if found:
            print(
                f"{len(found)} mutant(s) missed or failed on changed lines of "
                "fairmark-core. Kill each with a test, or record it as equivalent in "
                "tests/mutants/equivalent.toml with a reason and a reviewer.",
                file=sys.stderr,
            )
            return 1
    return 0


# ---------------------------------------------------------------- budget and weekly rotation


@dataclass(frozen=True)
class Budget:
    """The time budget of one kind of run (tests/mutants/budget.toml)."""

    seconds_per_mutant: int
    baseline_minutes: int
    setup_minutes: int
    run_minutes: int
    max_shards: int
    # Pull requests only: the run of a shard when `run_minutes` shards would exceed
    # `max_shards` (ADR 0021 D3). None: the budget never scales (weekly slices).
    long_run_minutes: int | None = None
    # Time reserved for slow runners, in percent of `seconds_per_mutant`: a shard is filled to
    # the mean time raised by this share, not to the mean (issue #504).
    headroom_percent: int = 0
    # Pull requests only: above the capacity, run the first max_shards of the long shards and
    # leave the rest to the nightly run, instead of failing (ADR 0021, amendment of 2026-12-21).
    partial: bool = False
    # Weekly slices only: the share of `per_shard * max_shards` above which check-slices warns
    # that a slice or part has little room to grow; it fails only above the whole budget.
    fill_percent: int = 100

    @property
    def per_shard(self) -> int:
        """Mutants one shard tests within `run_minutes`, after the baseline, at
        `seconds_per_mutant` raised by `headroom_percent` (integer arithmetic)."""
        available = (self.run_minutes - self.baseline_minutes) * 60 * 100
        return max(1, available // (self.seconds_per_mutant * (100 + self.headroom_percent)))

    @property
    def timeout_minutes(self) -> int:
        """The limit of the shard job: the run and its setup."""
        return self.run_minutes + self.setup_minutes


@dataclass(frozen=True)
class Slice:
    """One slice of the weekly rotation: files of the core, or part k of m of their mutants."""

    name: str
    files: tuple[str, ...]
    part: int = 1
    parts: int = 1

    @property
    def label(self) -> str:
        return self.name if self.parts == 1 else f"{self.name} (part {self.part} of {self.parts})"

    @property
    def part_arg(self) -> str | None:
        """The `--shard` argument that selects the part from the mutants of the files."""
        return None if self.parts == 1 else f"{self.part - 1}/{self.parts}"

    def paths(self, src: Path | None = None) -> list[str]:
        """The source files of the slice, relative to the repository root, sorted."""
        src = src or SRC
        found = {p for glob in self.files for p in src.glob(glob) if p.suffix == ".rs"}
        return sorted(CORE_SRC + p.relative_to(src).as_posix() for p in found)

    def file_args(self) -> list[str]:
        """The cargo-mutants arguments that select the files of the slice."""
        out = []
        for path in self.paths():
            out += ["--file", path]
        return out


def shard_arg(index: int, shards: int, part: str | None) -> str:
    """The `--shard` argument of shard `index` of `shards`, round-robin, within `part` (k/m).

    Round-robin shard i of N takes the mutants whose position p in the list has p mod N = i.
    Shard j of S of part k of m (both zero-based) is therefore shard k + m * j of m * S: the
    positions p with p mod m = k and (p div m) mod S = j.
    """
    if part is None:
        return f"{index}/{shards}"
    k, m = (int(x) for x in part.split("/"))
    return f"{k + m * index}/{m * shards}"


def read_budget_file(path: Path | None = None) -> dict[str, Any]:
    return tomllib.loads((path or BUDGET).read_text(encoding="utf-8"))


def load_budget(kind: str, path: Path | None = None) -> Budget:
    data = read_budget_file(path)
    estimate, run = data["estimate"], data[kind]
    return Budget(
        seconds_per_mutant=int(estimate["seconds_per_mutant"]),
        baseline_minutes=int(estimate["baseline_minutes"]),
        setup_minutes=int(estimate["setup_minutes"]),
        run_minutes=int(run["run_minutes"]),
        max_shards=int(run["max_shards"]),
        long_run_minutes=int(run["long_run_minutes"]) if "long_run_minutes" in run else None,
        headroom_percent=int(estimate["headroom_percent"]),
        partial=run.get("partial", False) is True,
        fill_percent=int(run.get("fill_percent", 100)),
    )


def shard_plan(mutants: int, budget: Budget) -> tuple[Budget, int] | None:
    """The budget a run takes and its number of shards, or None when it does not fit.

    Shards of `run_minutes` first; when they would exceed `max_shards`, shards of
    `long_run_minutes` (pull requests, ADR 0021 D3); None above `max_shards` of those.
    """
    choices = [budget]
    if budget.long_run_minutes is not None:
        choices.append(dataclasses.replace(budget, run_minutes=budget.long_run_minutes))
    for b in choices:
        shards = math.ceil(mutants / b.per_shard)
        if shards <= b.max_shards:
            return b, shards
    return None


def load_slices(path: Path | None = None) -> list[Slice]:
    """The slices of the rotation, in order, with their parts expanded."""
    return slices_from(read_budget_file(path))


def slices_from(data: dict[str, Any]) -> list[Slice]:
    """The slices of a parsed budget file (also an earlier version of it, read from git by
    `scripts/release.py`), in order, with their parts expanded."""
    out = []
    for raw in data.get("slice", []):
        parts = int(raw.get("parts", 1))
        for part in range(1, parts + 1):
            out.append(Slice(str(raw["name"]), tuple(raw["files"]), part, parts))
    return out


def budget_problems(path: Path | None = None, src: Path | None = None) -> list[str]:
    """Problems of the budget file: missing or invalid values, and files of the core that are
    in no slice or in more than one."""
    src = src or SRC
    data = read_budget_file(path)
    problems: list[str] = []
    unknown = set(data) - {"estimate", "pr", "nightly", "weekly", "slice"}
    if unknown:
        problems.append(f"unknown top-level keys: {sorted(unknown)}")
    # [nightly] is checked when present (budget files of the tests may leave it out).
    kinds = ("pr", "nightly", "weekly") if "nightly" in data else ("pr", "weekly")
    for table, keys, optional in (
        ("estimate", ("seconds_per_mutant", "baseline_minutes", "setup_minutes"), ()),
        ("pr", ("run_minutes", "max_shards"), ("long_run_minutes",)),
        ("nightly", ("run_minutes", "max_shards"), ("long_run_minutes",)),
        ("weekly", ("run_minutes", "max_shards"), ()),
    ):
        if table not in ("estimate", *kinds):
            continue
        values = data.get(table, {})
        if table == "pr" and "partial" in values:
            if not isinstance(values["partial"], bool):
                problems.append("[pr] partial must be true or false")
            values = {k: v for k, v in values.items() if k != "partial"}
        if table == "estimate":
            headroom = values.get("headroom_percent")
            if (
                not isinstance(headroom, int)
                or isinstance(headroom, bool)
                or not 0 <= headroom <= 100
            ):
                problems.append("[estimate] headroom_percent must be an integer from 0 to 100")
            values = {k: v for k, v in values.items() if k != "headroom_percent"}
        if table == "weekly" and "fill_percent" in values:
            fill = values["fill_percent"]
            if not isinstance(fill, int) or isinstance(fill, bool) or not 50 <= fill <= 100:
                problems.append("[weekly] fill_percent must be an integer from 50 to 100")
            values = {k: v for k, v in values.items() if k != "fill_percent"}
        extra = sorted(set(values) - set(keys) - set(optional))
        if extra:
            problems.append(f"[{table}]: unknown keys {extra}")
        for key in (*keys, *(k for k in optional if k in values)):
            value = values.get(key)
            if not isinstance(value, int) or isinstance(value, bool) or value < 1:
                problems.append(f"[{table}] {key} must be a positive integer")
    if problems:
        return problems
    for kind in kinds:
        b = load_budget(kind, path)
        if b.run_minutes <= b.baseline_minutes:
            problems.append(f"[{kind}] run_minutes must exceed baseline_minutes")
        if b.long_run_minutes is not None and b.long_run_minutes <= b.run_minutes:
            problems.append(f"[{kind}] long_run_minutes must exceed run_minutes")
    raw_slices = data.get("slice", [])
    if not raw_slices:
        problems.append("no [[slice]]: the weekly rotation is empty")
    owner: dict[str, list[str]] = {}
    names = set()
    for i, raw in enumerate(raw_slices):
        where = f"slice[{i}]"
        extra = sorted(set(raw) - {"name", "files", "parts"})
        if extra:
            problems.append(f"{where}: unknown keys {extra}")
        name = str(raw.get("name", "")).strip()
        if not name:
            problems.append(f"{where}: name is required")
        if any(ord(c) < 32 or ord(c) == 127 for c in str(raw.get("name", ""))):
            problems.append(f"{where}: name must not contain control characters")
        if name in names:
            problems.append(f"{where}: duplicate name {name!r}")
        names.add(name)
        parts = raw.get("parts", 1)
        if not isinstance(parts, int) or isinstance(parts, bool) or parts < 1:
            problems.append(f"{where}: parts must be a positive integer")
        files = raw.get("files")
        if not isinstance(files, list) or not files:
            problems.append(f"{where}: files must be a non-empty list of globs")
            continue
        for glob in files:
            matched = sorted(p for p in src.glob(str(glob)) if p.suffix == ".rs")
            if not matched:
                problems.append(f"{where} ({name}): {glob} matches no source file")
            for f in matched:
                owner.setdefault(f.relative_to(src).as_posix(), []).append(name)
    for rel in sorted(p.relative_to(src).as_posix() for p in src.rglob("*.rs")):
        slices = sorted(set(owner.get(rel, [])))
        if not slices:
            problems.append(f"{CORE_SRC}{rel} is in no slice of the weekly rotation")
        elif len(owner[rel]) > 1:
            problems.append(f"{CORE_SRC}{rel} is in more than one slice: {slices}")
    return problems


def week_number(day: dt.date) -> int:
    """ISO weeks (Monday to Sunday) since Monday 5 January 1970."""
    return (day - EPOCH_MONDAY).days // 7


def github_output(path: str | None, values: dict[str, Any]) -> None:
    """Append `values` to a GitHub Actions output file, one `key=value` line each.

    A line break in a key or a value would start a new line of the file and so set another
    output (injection): it is refused, before anything is written.
    """
    if not path:
        return
    lines = []
    for key, value in values.items():
        text = value if isinstance(value, str) else json.dumps(value)
        if any(c in f"{key}{text}" for c in "\n\r"):
            raise SystemExit(f"Output {key!r} holds a line break: refused ($GITHUB_OUTPUT).")
        lines.append(f"{key}={text}\n")
    with Path(path).open("a", encoding="utf-8") as f:
        f.writelines(lines)


def count_mutants(names: list[str], src: Path | None = None) -> dict[str, int]:
    """Mutants per source file of the core, from the names of `cargo mutants --list`; a file
    without mutants counts 0."""
    src = src or SRC
    per_file = Counter(name.split(":", 1)[0] for name in names)
    files = sorted(CORE_SRC + p.relative_to(src).as_posix() for p in src.rglob("*.rs"))
    unknown = sorted(set(per_file) - set(files))
    if unknown:
        raise SystemExit(f"Mutants listed outside the source files of the core: {unknown}")
    return {f: per_file[f] for f in files}


def cargo_mutants_version() -> str | None:
    """The version of the installed cargo-mutants, or None when it is not installed."""
    if shutil.which("cargo-mutants") is None:
        return None
    out = subprocess.run(
        ["cargo", "mutants", "--version"], cwd=ROOT, check=True, capture_output=True, text=True
    ).stdout
    return out.split()[-1] if out.split() else "unknown"


def list_mutants() -> list[str]:
    """The mutants of the whole core, as the plan of the weekly run lists them."""
    out = subprocess.run(
        [*CARGO_MUTANTS, "--list"], cwd=ROOT, check=True, capture_output=True, text=True
    ).stdout
    return [line for line in ANSI.sub("", out).splitlines() if line.strip()]


@dataclass(frozen=True)
class SliceFit:
    """The size of one slice (or part) of the rotation against the weekly budget."""

    slice: Slice
    mutants: int
    shards: int


def slice_fits(
    counts: dict[str, int], path: Path | None = None, src: Path | None = None
) -> list[SliceFit]:
    """Mutants and weekly shards of each slice of the rotation, parts expanded, as the plan of
    the weekly run computes them: part k of m (from 1) holds the positions p of the list of
    the slice with p mod m = k - 1."""
    budget = load_budget("weekly", path)
    out = []
    for s in load_slices(path):
        n = sum(counts.get(f, 0) for f in s.paths(src))
        mutants = (n - s.part + s.parts) // s.parts
        out.append(SliceFit(s, mutants, math.ceil(mutants / budget.per_shard)))
    return out


def fit_problems(fits: list[SliceFit], budget: Budget) -> list[str]:
    """One problem per slice or part that needs more weekly shards than the budget allows."""
    problems = []
    capacity = budget.per_shard * budget.max_shards
    for f in fits:
        if f.shards > budget.max_shards:
            problems.append(
                f"slice {f.slice.label!r}: {f.mutants} mutants need {f.shards} shards of "
                f"{budget.per_shard} ({budget.run_minutes} minutes each at "
                f"{budget.seconds_per_mutant} s a mutant"
                + (f" plus {budget.headroom_percent} %" if budget.headroom_percent else "")
                + f"), more than the {budget.max_shards} of "
                f"the weekly budget ({capacity} mutants): raise its parts or move files to "
                "another slice"
            )
    return problems


def fill_warnings(fits: list[SliceFit], budget: Budget) -> list[str]:
    """One warning per slice or part above `fill_percent` of the weekly budget. A warning does
    not fail: the slice still fits, and fails only above the whole budget, so a pull request
    that adds a few lines to one of its files is not stopped; the slice is rebalanced in the
    next change of the rotation."""
    capacity = budget.per_shard * budget.max_shards
    limit = capacity * budget.fill_percent // 100
    return [
        f"slice {f.slice.label!r}: {f.mutants} mutants, more than {limit} "
        f"({budget.fill_percent} % of the {capacity} of the weekly budget): it still fits, but "
        "has little room to grow; raise its parts or move files to another slice"
        for f in fits
        if limit < f.mutants and f.shards <= budget.max_shards
    ]


def check_slices(args: argparse.Namespace) -> int:
    problems = budget_problems()
    if problems:
        print("\n".join(f"Budget file: {p}" for p in problems), file=sys.stderr)
        return 1
    if args.list:
        names, source = listed_names(Path(args.list)), args.list
    else:
        version = cargo_mutants_version()
        if version is None:
            message = (
                "cargo-mutants is not installed: the slices cover the core, but whether each fits "
                "its weekly shards was not checked (install cargo-mutants "
                f"{CARGO_MUTANTS_VERSION}; CI checks it on every pull request)."
            )
            if args.require_cargo_mutants:
                print(message, file=sys.stderr)
                return 1
            print(message)
            return 0
        if version != CARGO_MUTANTS_VERSION:
            mismatch = (
                f"cargo-mutants {version} is installed, but the pinned version is "
                f"{CARGO_MUTANTS_VERSION}: another version may count mutants differently from CI."
            )
            if args.require_cargo_mutants:
                print(mismatch, file=sys.stderr)
                return 1
            print(f"Note: {mismatch}")
        names, source = list_mutants(), f"cargo-mutants {version}"
    budget = load_budget("weekly")
    fits = slice_fits(count_mutants(names))
    if args.table:
        print("| Slice | Mutants | Shards |\n| --- | --- | --- |")
        print("\n".join(f"| {f.slice.label} | {f.mutants} | {f.shards} |" for f in fits))
    for warning in fill_warnings(fits, budget):
        print(f"warning: {warning}")
    problems = fit_problems(fits, budget)
    if problems:
        print("\n".join(f"Budget file: {p}" for p in problems), file=sys.stderr)
        return 1
    widest = max(fits, key=lambda f: f.mutants)
    print(
        f"Budget file valid: weekly rotation of {len(fits)} slices ({len(fits)} weeks); "
        f"{len(names)} mutants ({source}); every slice fits {budget.max_shards} shards of "
        f"{budget.per_shard} mutants, the widest is {widest.slice.label!r} with "
        f"{widest.mutants} mutants in {widest.shards} shards."
    )
    return 0


def slice_command(args: argparse.Namespace) -> int:
    slices = load_slices()
    if args.index is not None:
        index = args.index
    else:
        day = dt.date.fromisoformat(args.date) if args.date else dt.datetime.now(dt.UTC).date()
        index = week_number(day) % len(slices)
    if not 0 <= index < len(slices):
        print(
            f"No slice {index}: the rotation has {len(slices)} (0 to {len(slices) - 1}).",
            file=sys.stderr,
        )
        return 1
    s = slices[index]
    values = {
        "index": index,
        "cycle": len(slices),
        "label": s.label,
        "title": f"Mutation testing of the weekly slice {index + 1} of {len(slices)}: {s.label}",
        "files": " ".join(s.paths()),
        "part": s.part_arg or "",
        # Stale equivalent entries are checked only when the run covers whole files.
        "stale_in": " ".join(s.paths()) if s.parts == 1 else "",
    }
    print(json.dumps(values, indent=2))
    github_output(args.github_output, values)
    if args.args_file:
        Path(args.args_file).write_text("\n".join(s.file_args()) + "\n", encoding="utf-8")
    if args.part_file:
        Path(args.part_file).write_text(s.part_arg or "", encoding="utf-8")
    return 0


# Colour codes (ANSI escape sequences), present in `cargo mutants --list` when colours are on.
ANSI = re.compile(r"\x1b\[[0-9;]*m")


def listed_names(path: Path) -> list[str]:
    """The names of a `cargo mutants --list` output, one per line, without colour codes."""
    text = ANSI.sub("", path.read_text(encoding="utf-8"))
    return [line for line in text.splitlines() if line.strip()]


# The budget of each kind of run (tests/mutants/budget.toml): [pr] for the advisory run of a
# pull request (at most 6 shards, partial above), [nightly] for the nightly run of main (at most
# 16 shards), [weekly] for a slice (ADR 0021, amendment of 2026-12-21).
BUDGET_OF_KIND = {"pr": "pr", "nightly": "nightly", "weekly": "weekly"}


def plan(args: argparse.Namespace) -> int:
    budget = load_budget(BUDGET_OF_KIND[args.kind])
    n = len(listed_names(Path(args.list)))
    chosen = shard_plan(n, budget)
    if chosen is None and budget.partial:
        return partial_plan(args, budget, n)
    if chosen is None:
        # The longest shards the budget allows, to say how far the run is from fitting.
        widest = dataclasses.replace(
            budget, run_minutes=budget.long_run_minutes or budget.run_minutes
        )
        per = widest.per_shard
        print(
            f"{n} mutants need {math.ceil(n / per)} shards of {per} mutants "
            f"({widest.run_minutes} minutes each), more than the {budget.max_shards} of the "
            f"{args.kind} budget ({per * budget.max_shards} mutants, tests/mutants/budget.toml). "
            + (
                {
                    "pr": "Split the pull request.",
                    "nightly": "The nightly run tests the first commit after the covered range "
                    "(nightly-head), and that first commit after the covered range alone "
                    "exceeds the budget: the range cannot advance past it. Test it in parts "
                    "with the weekly slices of its files, and ask the maintainer (ADR 0021).",
                    "weekly": "Split this slice of the weekly rotation in "
                    "tests/mutants/budget.toml.",
                }[args.kind]
            ),
            file=sys.stderr,
        )
        return 1
    run, shards = chosen
    return write_plan(args, run, n, shards, shards, untested=0)


def write_plan(
    args: argparse.Namespace, run: Budget, n: int, jobs: int, of: int, untested: int
) -> int:
    """Write the plan: `jobs` shards to run, round-robin shards 0 to jobs - 1 of `of`."""
    values: dict[str, Any] = {
        "mutants": n,
        "shards": jobs,
        "per_shard": run.per_shard,
        "run_minutes": run.run_minutes,
        "timeout_minutes": run.timeout_minutes,
        "tested": n - untested,
        "untested": untested,
        "matrix": [{"index": j, "shard": shard_arg(j, of, args.part)} for j in range(jobs)],
    }
    print(json.dumps(values, indent=2))
    github_output(args.github_output, values)
    if args.shards_file:
        lines = [f"{m['index']} {m['shard']}\n" for m in values["matrix"]]
        Path(args.shards_file).write_text("".join(lines), encoding="utf-8")
    return 0


def partial_plan(args: argparse.Namespace, budget: Budget, n: int) -> int:
    """Above the capacity of a pull request: the list is split into round-robin shards of at
    most the long run, and the first `max_shards` of them run. The count left untested goes to
    the summary, which marks the coverage partial; the nightly run on main tests the rest."""
    run = dataclasses.replace(budget, run_minutes=budget.long_run_minutes or budget.run_minutes)
    of = math.ceil(n / run.per_shard)
    jobs = budget.max_shards
    tested = sum(n // of + (1 if j < n % of else 0) for j in range(jobs))
    print(
        f"Partial run: {n} mutants need {of} shards of {run.per_shard} ({run.run_minutes} "
        f"minutes each), more than the {jobs} of the {args.kind} budget; this run tests "
        f"{tested} in {jobs} shards, and the {n - tested} others are left to the nightly run "
        "on main.",
        file=sys.stderr,
    )
    return write_plan(args, run, n, jobs, of, untested=n - tested)


SHARD_JOB = re.compile(r"shard (\d+) of (\d+)$", re.IGNORECASE)


def shard_jobs(path: Path, shards: int | None = None) -> dict[int, dict[str, Any]]:
    """The shard jobs of a run (GitHub REST API, jobs of a run attempt), by shard index.

    The file holds one page (`{"jobs": [...]}`) or every page (`gh api --paginate --slurp`:
    a list of such objects).
    """
    data = json.loads(path.read_text(encoding="utf-8"))
    pages = data if isinstance(data, list) else [data]
    jobs: dict[int, dict[str, Any]] = {}
    for job in (j for page in pages for j in page.get("jobs", [])):
        m = SHARD_JOB.search(job.get("name", ""))
        if m and (shards is None or int(m.group(2)) == shards):
            jobs[int(m.group(1))] = job
    return jobs


def failed_jobs(args: argparse.Namespace) -> int:
    for job in shard_jobs(Path(args.jobs)).values():
        if job.get("conclusion") != "success":
            print(job["id"])
    return 0


def tested_names(directory: Path) -> set[str]:
    """The names (as `cargo mutants --list` prints them) of the mutants with an outcome."""
    path = outcomes_path(directory)
    if path is None:
        return set()
    data: dict[str, Any] = json.loads(path.read_text(encoding="utf-8"))
    return {
        item["scenario"]["Mutant"]["name"]
        for item in data.get("outcomes", [])
        if item["scenario"] != "Baseline"
    }


def stop_reason(status: int, run_minutes: int, elapsed_ms: int | None = None) -> str:
    """Why a shard stopped, from what was observed: the exit status of `timeout cargo mutants`
    and, when the workflow measured it, the milliseconds of that command (principle IX: no
    unverified claim). The measurement starts before `timeout` does, so it is never shorter
    than the time `timeout` counted."""
    if status == TIMEOUT_EXIT:
        return f"timeout: the time budget of {run_minutes} minutes was reached"
    if status == KILLED_EXIT:
        budget_ms = run_minutes * 60_000
        if elapsed_ms is None:
            return (
                "killed: cargo-mutants ended by SIGKILL (exit status 137); the elapsed time was "
                f"not measured, so whether the time budget of {run_minutes} minutes was reached "
                "is unknown"
            )
        killed = f"cargo-mutants ended by SIGKILL (exit status 137) after {elapsed_ms // 1000} s"
        if elapsed_ms < budget_ms:
            return f"killed: {killed}, before the time budget of {run_minutes} minutes"
        if elapsed_ms >= budget_ms + KILL_AFTER_MINUTES * 60_000:
            return (
                f"timeout: the time budget of {run_minutes} minutes was reached and {killed}: "
                f"it did not stop within {KILL_AFTER_MINUTES} minutes of the budget"
            )
        return f"timeout: the time budget of {run_minutes} minutes was reached and {killed}"
    if status in (0, 2, 3):
        return "cargo-mutants finished without an outcome for every mutant"
    return f"tool failure: cargo-mutants exited with status {status}"


def incomplete_lines(title: str, reason: str, untested: list[str], total: int) -> list[str]:
    lines = [
        f"### Mutation coverage incomplete: {title}",
        "",
        f"{reason}. {len(untested)} of {total} mutants were not tested:",
        "",
    ]
    return lines + [f"- `{name}`" for name in untested] + [""]


def coverage(args: argparse.Namespace) -> int:
    expected = listed_names(Path(args.expected))
    directory = Path(args.dir)
    tested = tested_names(directory)
    untested = [name for name in expected if name not in tested]
    reason = stop_reason(args.exit_status, args.run_minutes, args.elapsed_ms)
    status = {
        "exit_status": args.exit_status,
        "expected": len(expected),
        "tested": len(expected) - len(untested),
        "reason": reason if untested else "complete",
    }
    directory.mkdir(parents=True, exist_ok=True)
    (directory / STATUS_FILE).write_text(json.dumps(status, indent=2), encoding="utf-8")
    if not untested:
        print(f"Mutation coverage complete: {len(expected)} of {len(expected)} mutants tested.")
        return 0
    print("\n".join(incomplete_lines(args.title, reason, untested, len(expected))))
    return 1


def job_text(job: dict[str, Any] | None, logs: Path | None) -> str:
    """The log of a failed shard job and the messages of its annotations, as fetched by the
    workflow: `<id>.log` and `<id>.annotations.json` (GitHub REST API, check-runs/<id>/
    annotations, every page). A job time limit is reported in the annotations; a lost runner
    in the log."""
    if job is None or logs is None:
        return ""
    parts = []
    log = logs / f"{job['id']}.log"
    if log.is_file():
        parts.append(log.read_text(encoding="utf-8", errors="replace"))
    annotations = logs / f"{job['id']}.annotations.json"
    if annotations.is_file():
        data = json.loads(annotations.read_text(encoding="utf-8") or "[]")
        # `gh api --paginate --slurp` writes the list of pages, each a list of annotations.
        items = [a for page in data for a in (page if isinstance(page, list) else [page])]
        parts += [str(a.get("message", "")) for a in items if isinstance(a, dict)]
    return "\n".join(parts)


def job_reason(job: dict[str, Any] | None, log: str) -> str:
    """Why a shard job left no result, from its conclusion, its log and its annotations."""
    if any(marker in log for marker in RUNNER_LOST):
        return "infrastructure: the runner was lost (shutdown signal or lost communication)"
    if JOB_TIME_LIMIT in log:
        return "timeout: the job time limit was reached"
    if job is None:
        return "no result: the shard job was not found"
    conclusion = job.get("conclusion") or job.get("status") or "unknown"
    if conclusion == "cancelled":
        return "cancelled: the run was cancelled"
    return f"no result: the shard job ended with conclusion {conclusion}"


def completeness(args: argparse.Namespace) -> int:
    plan_dir, shards_dir = Path(args.plan), Path(args.shards)
    planned = json.loads((plan_dir / "plan.json").read_text(encoding="utf-8"))
    jobs: dict[int, dict[str, Any]] = {}
    if args.jobs and Path(args.jobs).is_file():
        jobs = shard_jobs(Path(args.jobs), planned["shards"])
    lines = [f"## Completeness of {args.title}", ""]
    rows = ["| Shard | Mutants | Tested | Result |", "| --- | --- | --- | --- |"]
    sections: list[str] = []
    for shard in range(planned["shards"]):
        expected = listed_names(plan_dir / f"shard-{shard}.txt")
        # out/shard-<n> of the shard job; the download puts it under shards/ directly (one
        # artifact) or under shards/mutants-shard-<n>/ (several).
        found = sorted(p for p in shards_dir.rglob(f"shard-{shard}") if p.is_dir())
        directory = found[0] if found else shards_dir / f"shard-{shard}"
        status_path = next(iter(sorted(directory.rglob(STATUS_FILE))), None)
        outcomes = next(iter(sorted(directory.rglob("outcomes.json"))), None)
        tested = tested_names(outcomes.parent) if outcomes else set()
        untested = [name for name in expected if name not in tested]
        if status_path is not None:
            reason = json.loads(status_path.read_text(encoding="utf-8"))["reason"]
        else:
            job = jobs.get(shard)
            text = job_text(job, Path(args.logs) if args.logs else None)
            reason = job_reason(job, text)
        if not untested:
            reason = "complete"
        rows.append(f"| {shard} | {len(expected)} | {len(expected) - len(untested)} | {reason} |")
        if untested:
            sections += incomplete_lines(f"shard {shard}", reason, untested, len(expected))
    lines += [*rows, "", *sections]
    if sections:
        lines.append(
            "Mutation coverage incomplete: the run did not test every mutant of its plan. An "
            "infrastructure failure is retried by re-running the failed jobs; a timeout means "
            "the budget in tests/mutants/budget.toml no longer fits "
            "(docs/en/project/mutation-testing.md)."
        )
    else:
        lines.append(f"Mutation coverage complete: {planned['mutants']} mutants tested.")
    print("\n".join(lines))
    return 1 if sections else 0


def _git(repo: Path, *args: str) -> str:
    return subprocess.run(
        ["git", *args], cwd=repo, capture_output=True, text=True, check=True, encoding="utf-8"
    ).stdout.strip()


class NightlyBaseError(ValueError):
    """A range of the nightly run that cannot be used; the message is the reason."""


def _commit(repo: Path, ref: str) -> str:
    """The commit `ref` names. `--end-of-options`: a ref is never read as an option."""
    try:
        return _git(repo, "rev-parse", "--verify", "--end-of-options", f"{ref}^{{commit}}")
    except subprocess.CalledProcessError:
        raise NightlyBaseError(f"{ref!r} is not a commit of this repository") from None


def chain_start(repo: Path) -> str:
    """Where the covered chain starts: the last release tag before HEAD, or the first commit."""
    try:
        tag = _git(repo, "describe", "--tags", "--abbrev=0", "--match", "v*")
        return _commit(repo, tag)
    except (subprocess.CalledProcessError, NightlyBaseError):
        return _git(repo, "rev-list", "--max-parents=0", "HEAD").splitlines()[0]


def nightly_base_values(
    repo: Path, runs: list[mr.NightlyRun], input_base: str, input_head: str
) -> dict[str, str]:
    """The range of a nightly run (ADR 0021, after the security review of #513).

    Without inputs: from `covered_to` of the clean nightly results (one definition, shared with
    Prepare release and release.py) to HEAD, label `nightly`. With a base or a head given by
    hand: that range, verified (the head is on main, the base before it), with a label of its
    own; its result extends the chain only when it is contiguous with it."""
    start = chain_start(repo)

    def ancestor(a: str, b: str) -> bool:
        return mr.is_ancestor(a, b, repo)

    covered = mr.covered_to(mr.intervals(runs), start, ancestor)
    main = _commit(repo, "HEAD")
    head = _commit(repo, input_head) if input_head else main
    if not ancestor(head, main):
        raise NightlyBaseError(f"head {head[:7]} is not on main")
    base = _commit(repo, input_base) if input_base else covered
    if not ancestor(base, head):
        raise NightlyBaseError(f"base {base[:7]} is not before head {head[:7]}")
    manual = bool(input_base or input_head)
    label = f"nightly manual {base[:7]}..{head[:7]}" if manual else mr.NIGHTLY_LABEL
    needed = mr.core_changed(base, head, repo)
    return {
        "base": base,
        "head": head,
        "label": label,
        "needed": "true" if needed else "false",
        "covered_to": covered,
    }


def nightly_base(args: argparse.Namespace) -> int:
    repo = Path(args.repo_dir)
    try:
        start = chain_start(repo)
        since = mr.when(_git(repo, "log", "-1", "--format=%cI", start))
        runs = mr.read_nightly_runs(mr.gh_api, mr.gh_download, args.repo, since)
        values = nightly_base_values(repo, runs, args.input_base, args.input_head)
    except (NightlyBaseError, RuntimeError, subprocess.CalledProcessError) as err:
        print(f"No range for the nightly run: {err}", file=sys.stderr)
        return 1
    print(json.dumps(values))
    github_output(args.github_output, values)
    return 0


def verify_head(repo: Path, head: str, main_ref: str = "origin/main") -> str:
    """The full SHA of `head` when it is an ancestor of `main_ref` (or that commit); otherwise
    NightlyBaseError. A run that tests a head other than its own commit checks out only this
    SHA, and only after this check, run by the code of its own commit (CodeQL on #513: no code
    of an unverified ref runs in the context of the default branch)."""
    if not head:
        raise NightlyBaseError("no head given")
    sha = _commit(repo, head)
    main = _commit(repo, main_ref)
    if not mr.is_ancestor(sha, main, repo):
        raise NightlyBaseError(f"{head!r} ({sha[:7]}) is not an ancestor of {main_ref}")
    return sha


def verify_head_command(args: argparse.Namespace) -> int:
    repo = Path(args.repo_dir)
    try:
        sha = verify_head(repo, args.head, args.main)
    except NightlyBaseError as err:
        print(f"Head refused: {err}", file=sys.stderr)
        return 1
    if args.checkout:
        _git(repo, "checkout", "-q", "--detach", sha)
    print(sha)
    github_output(args.github_output, {"head": sha})
    return 0


def choose_head(commits: list[str], count: Callable[[str], int], capacity: int) -> tuple[int, int]:
    """The index of the furthest commit whose changed lines (since the base) fit `capacity`, and
    its count: the last commit when it fits, otherwise a binary search (the count grows with the
    range). The first commit is returned when even it does not fit: the plan then says so."""
    last = count(commits[-1])
    if last <= capacity:
        return len(commits) - 1, last
    low, high, best = 0, len(commits) - 2, (0, -1)
    while low <= high:
        mid = (low + high) // 2
        n = count(commits[mid])
        if n <= capacity:
            best = (mid, n)
            low = mid + 1
        else:
            high = mid - 1
    if best[1] < 0:
        return 0, count(commits[0])
    return best


def nightly_head(
    repo: Path, base: str, capacity: int, count: Callable[[str], int], diff: Path
) -> dict[str, str]:
    """Move the checkout of the plan to the furthest commit within the budget, rewrite the diff
    of the run, and declare the commits left to the next nightly run."""
    requested = _commit(repo, "HEAD")
    commits = _git(repo, "rev-list", "--reverse", "--first-parent", f"{base}..{requested}")
    chain = commits.splitlines() or [requested]
    index, n = choose_head(chain, count, capacity)
    head = chain[index]
    if head != requested:
        _git(repo, "checkout", "-q", "--detach", head)
    diff.write_text(
        subprocess.run(
            ["git", "diff", base, head, "--", mr.CORE_SRC],
            cwd=repo, capture_output=True, text=True, check=True, encoding="utf-8",
        ).stdout,
        encoding="utf-8",
    )  # fmt: skip
    files = _git(repo, "diff", "--name-only", base, head, "--", mr.CORE_SRC).split()
    return {
        "head": head,
        "requested": requested,
        "deferred_commits": str(len(chain) - 1 - index),
        "mutants": str(n),
        "files": " ".join(files),
    }


def listed_count(repo: Path, base: str, commit: str) -> int:
    """The mutants of the core lines changed from `base` to `commit` (`cargo mutants --list` in
    a temporary worktree of `commit`; nothing is built)."""
    with tempfile.TemporaryDirectory() as tmp:
        tree = Path(tmp) / "tree"
        patch = Path(tmp) / "core.diff"
        _git(repo, "worktree", "add", "-q", "--detach", str(tree), commit)
        try:
            patch.write_text(
                _git(repo, "diff", base, commit, "--", mr.CORE_SRC) + "\n", encoding="utf-8"
            )
            out = subprocess.run(
                [*CARGO_MUTANTS, "--list", "--in-diff", str(patch)],
                cwd=tree, capture_output=True, text=True, check=True, encoding="utf-8",
            ).stdout  # fmt: skip
        finally:
            _git(repo, "worktree", "remove", "--force", str(tree))
    return len([line for line in out.splitlines() if line.strip()])


def nightly_head_command(args: argparse.Namespace) -> int:
    repo = Path(args.repo_dir)
    budget = load_budget("nightly")
    long = dataclasses.replace(budget, run_minutes=budget.long_run_minutes or budget.run_minutes)
    capacity = long.per_shard * budget.max_shards
    values = nightly_head(
        repo, args.base, capacity, lambda c: listed_count(repo, args.base, c), Path(args.diff)
    )
    if values["deferred_commits"] != "0":
        print(
            f"Partial nightly run: the lines changed up to {values['head'][:7]} fit the budget "
            f"({values['mutants']} of {capacity} mutants); {values['deferred_commits']} later "
            f"commits up to {values['requested'][:7]} are left to the next nightly run.",
            file=sys.stderr,
        )
    print(json.dumps(values))
    github_output(args.github_output, values)
    return 0


def check_exclusions(_: argparse.Namespace) -> int:
    entries, problems = load_exclusions()
    if problems:
        print("\n".join(f"Exclusions file: {p}" for p in problems), file=sys.stderr)
        return 1
    print(f"Exclusions file valid: {len(entries)} equivalent mutant(s) recorded.")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("check-exclusions", help="validate the exclusions file").set_defaults(
        func=check_exclusions
    )
    s = sub.add_parser("summary", help="per-module Markdown summary of one or more runs")
    s.add_argument("dirs", nargs="+", help="mutants.out directories (or their parents)")
    s.add_argument("--gate", action="store_true", help="exit 1 on unexplained missed mutants")
    s.add_argument("--full", action="store_true", help="the run covers the whole core")
    s.add_argument(
        "--allow-empty", action="store_true", help="a missing outcomes.json means no mutant"
    )
    s.add_argument(
        "--stale-in",
        nargs="+",
        metavar="FILE",
        help="report stale equivalent entries of these files (the run tested all their mutants)",
    )
    s.add_argument("--title", default="Mutation testing of fairmark-core")
    s.add_argument("--json", help="also write the result of the run to this file (ADR 0021)")
    s.add_argument("--slice-index", type=int, help="--json: the index of the weekly slice")
    s.add_argument("--slice-label", default="", help="--json: the label of the weekly slice")
    s.add_argument(
        "--kind", choices=("pr", "nightly", "weekly"), default="weekly", help="--json: the run"
    )
    s.add_argument("--base", default="", help="--json, kind nightly: the commit compared with")
    s.add_argument("--deferred-commits", type=int, default=0, help="nightly: commits left")
    s.add_argument("--deferred-to", default="", help="nightly: the head that was requested")
    s.add_argument(
        "--untested",
        type=int,
        default=0,
        help="mutants the plan left out (partial run of a pull request): reported, never silent",
    )
    s.add_argument("--slice-files", nargs="*", help="--json: the source files of the slice")
    s.add_argument("--commit", default="", help="--json: the commit tested")
    s.add_argument(
        "--coverage",
        choices=("complete", "incomplete"),
        default="complete",
        help="--json: whether every mutant of the plan was tested (the completeness step)",
    )
    s.set_defaults(func=summary)
    cs = sub.add_parser("check-slices", help="validate the budget and the weekly slices")
    cs.add_argument("--list", help="output of `cargo mutants --list` (default: run it)")
    cs.add_argument(
        "--require-cargo-mutants",
        action="store_true",
        help="fail when cargo-mutants is not installed (CI), instead of skipping the capacity",
    )
    cs.add_argument("--table", action="store_true", help="print the mutants and shards per slice")
    cs.set_defaults(func=check_slices)
    sl = sub.add_parser("slice", help="the slice of the weekly rotation for a date or an index")
    sl.add_argument("--date", help="YYYY-MM-DD (default: today, UTC)")
    sl.add_argument("--index", type=int, help="the slice by its position in the rotation")
    sl.add_argument("--github-output", help="also append the values to this file")
    sl.add_argument("--args-file", help="write the cargo-mutants arguments, one per line")
    sl.add_argument("--part-file", help="write the --shard argument of the part (or nothing)")
    sl.set_defaults(func=slice_command)
    pl = sub.add_parser("plan", help="the shards of a run within its time budget")
    pl.add_argument("--kind", choices=("pr", "nightly", "weekly"), required=True)
    pl.add_argument("--list", required=True, help="output of `cargo mutants --list`")
    pl.add_argument("--part", help="k/m: the part of the list a weekly slice tests")
    pl.add_argument("--github-output", help="also append the values to this file")
    pl.add_argument("--shards-file", help="write one line per shard: index and --shard argument")
    pl.set_defaults(func=plan)
    nb = sub.add_parser("nightly-base", help="the range of the nightly run of main")
    nb.add_argument("--repo", required=True, help="OWNER/NAME, to read the nightly results")
    nb.add_argument("--input-base", default="", help="a commit or tag given by hand")
    nb.add_argument("--input-head", default="", help="a commit of main given by hand")
    nb.add_argument("--repo-dir", default=str(ROOT), help="the repository (default: this one)")
    nb.add_argument("--github-output", help="also append the values to this file")
    nb.set_defaults(func=nightly_base)
    vh = sub.add_parser("verify-head", help="a head of the run, verified as a commit of main")
    vh.add_argument("--head", required=True, help="the head to verify (a commit of main)")
    vh.add_argument("--main", default="origin/main", help="the branch it must be part of")
    vh.add_argument("--checkout", action="store_true", help="check it out once verified")
    vh.add_argument("--repo-dir", default=str(ROOT), help="the repository (default: this one)")
    vh.add_argument("--github-output", help="also append the value to this file")
    vh.set_defaults(func=verify_head_command)
    nh = sub.add_parser("nightly-head", help="the furthest commit within the nightly budget")
    nh.add_argument("--base", required=True, help="the base commit of the run")
    nh.add_argument("--diff", required=True, help="the diff of the run, rewritten")
    nh.add_argument("--repo-dir", default=str(ROOT), help="the repository (default: this one)")
    nh.add_argument("--github-output", help="also append the values to this file")
    nh.set_defaults(func=nightly_head_command)

    fj = sub.add_parser("failed-jobs", help="ids of the shard jobs of a run that did not succeed")
    fj.add_argument("jobs", help="the jobs of the run (GitHub REST API)")
    fj.set_defaults(func=failed_jobs)
    cv = sub.add_parser("coverage", help="one shard tested every mutant it was given")
    cv.add_argument("expected", help="the mutants of the shard, one name per line")
    cv.add_argument("dir", help="the mutants.out directory of the shard")
    cv.add_argument("--exit-status", type=int, required=True, help="of timeout cargo mutants")
    cv.add_argument("--run-minutes", type=int, required=True)
    cv.add_argument(
        "--elapsed-ms", type=int, help="milliseconds of timeout cargo mutants, as the step measured"
    )
    cv.add_argument("--title", default="shard")
    cv.set_defaults(func=coverage)
    cp = sub.add_parser("completeness", help="every shard of a run tested every mutant")
    cp.add_argument("--plan", required=True, help="plan.json and shard-<n>.txt")
    cp.add_argument("--shards", required=True, help="the downloaded artifacts of the shards")
    cp.add_argument("--jobs", help="the jobs of the run (GitHub REST API)")
    cp.add_argument(
        "--logs",
        help="directory of <job id>.log and <job id>.annotations.json of the failed shard jobs",
    )
    cp.add_argument("--title", default="the run")
    cp.set_defaults(func=completeness)
    args = parser.parse_args(argv)
    result: int = args.func(args)
    return result


if __name__ == "__main__":
    sys.exit(main())
