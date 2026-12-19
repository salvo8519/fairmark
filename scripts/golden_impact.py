"""Golden impact of SPEC-0015: a value baseline of every golden case and its comparison.

    uv run --no-sync python scripts/golden_impact.py baseline
    uv run --no-sync python scripts/golden_impact.py compare
    uv run --no-sync python scripts/golden_impact.py compare --write

Read-only on the golden files: the script writes only into
`specs/0015-tvm-rates-precision/`, and `compare` without `--write` writes nothing.

- `baseline` runs every golden case through the engine installed in the environment and writes
  `values-before.json`: the decimal leaves of `value` by pointer, the warnings, outputs not
  computed, checks, defaults applied and error reports (`collect_values` of
  `scripts/contract_window.py`, the one implementation of that snapshot).
- `compare` runs every golden case again and compares with `values-before.json`. A value that
  moved is measured in units of its last place and, when the golden file asserts it, against
  the expected value and the tolerance of the file. A value whose text changes while the
  number does not (trailing zeros) is listed with 0 units. The exit status is 1 when a value leaves
  its tolerance, an error or a diagnostic changes, or a file of the baseline is missing (gate
  G1 of the tasks); digits that move inside a tolerance are listed and do not fail.
- `compare --write` also writes `golden-impact.md`. The text from the heading
  `## Measurement record` to the end of that file is written by hand and is kept.

The engine compared is the one the environment imports: build it first
(`uv run --no-sync maturin develop --release`). The golden runners of Rust and Python remain the
judges of a golden case; this script adds what they do not show, the digits that move inside a
tolerance. It reads the expectations of `expect` only: a decimal asserted inside a semantic
section (`expect_checks`, `expect_warnings`) is judged by the runners alone.
"""

from __future__ import annotations

import argparse
import json
import sys
from dataclasses import dataclass, field
from decimal import Decimal, InvalidOperation
from pathlib import Path
from typing import Any

from _common import ROOT, load_script

cw = load_script("contract_window")

OUT = Path("specs/0015-tvm-rates-precision")
BASELINE = "values-before.json"
REPORT = "golden-impact.md"
# Everything from this heading to the end of the report is written by hand and kept.
RECORD = "## Measurement record"
# The methods T1 runs: the version table of the spec, the callers the plan adds, and the
# analyses (decision D4), which are matched by their prefix.
SCOPE = (
    "tvm.npv",
    "tvm.present_value",
    "tvm.xnpv",
    "tvm.irr",
    "tvm.xirr",
    "tvm.annuity",
    "tvm.future_value",
    "tv.limited_horizon",
    "dcf.fcff",
    "dcf.fcfe",
    "ratios.debt_service",
    "loans.instalment",
    "loans.amortisation_schedule",
    "loans.number_of_instalments",
    "rates.convert",
    "tvm.mirr",
    "tvm.perpetuity",
    "rates.real_nominal",
    "tv.compare",
    "series.project",
)
SCOPE_PREFIX = "analysis."

IDENTICAL = "identical"
INSIDE = "moved inside the tolerance"
REWRITTEN = "same numbers, trailing zeros changed"
UNASSERTED = "moved, value not asserted by the file"
OUTSIDE = "outside the tolerance"
CHANGED = "changed"
NEW = "new on this branch, no earlier value"
# Outcomes that stop the work under gate G1.
STOP = (OUTSIDE, CHANGED)

Json = Any


def method_of(name: str) -> str:
    """The method of a golden file, from its folder: `tests/golden/<method>/<case>.yaml`."""
    return Path(name).parent.name


def in_scope(name: str) -> bool:
    method = method_of(name)
    return method in SCOPE or method.startswith(SCOPE_PREFIX)


def decimal_of(text: Json) -> Decimal | None:
    """The finite decimal a golden expectation or an engine value states, or None."""
    if isinstance(text, bool) or text is None:
        return None
    try:
        value = Decimal(str(text))
    except InvalidOperation:
        return None
    return value if value.is_finite() else None


def units_of_last_place(old: str, new: str) -> int:
    """`new - old` in units of the last decimal place either text holds."""
    a, b = Decimal(old), Decimal(new)
    places = max(-int(a.as_tuple().exponent), -int(b.as_tuple().exponent), 0)
    return int((b - a).scaleb(places))


def asserted(case: dict[str, Json]) -> dict[str, str]:
    """Pointer into `value` and expected text of every decimal expectation of `expect`.

    A key starting with `/` is a pointer, any other key a field of the value, as the golden
    runners read them.
    """
    out = {}
    for key, expected in (case.get("expect") or {}).items():
        if decimal_of(expected) is not None:
            pointer = key if str(key).startswith("/") else f"/{cw.escape(key)}"
            out[pointer] = str(expected)
    return out


@dataclass
class Moved:
    """One decimal leaf of `value` that differs from the baseline."""

    pointer: str
    old: str
    new: str
    units: int
    expected: str | None = None
    distance_old: Decimal | None = None
    distance_new: Decimal | None = None
    within: bool | None = None


@dataclass
class FileImpact:
    name: str
    tolerance: str
    outcome: str
    moved: list[Moved] = field(default_factory=list)
    other: list[str] = field(default_factory=list)


def tolerance_of(case: dict[str, Json], snapshot: dict[str, Json]) -> str:
    if "error" in snapshot:
        return f"none (error case, {snapshot['error']['code']})"
    return str(case.get("tolerance", "none"))


def moved_values(
    before: dict[str, str], after: dict[str, str], expected: dict[str, str], tolerance: Decimal
) -> list[Moved]:
    """The leaves present on both sides whose text differs, each measured."""
    out = []
    for pointer in sorted(before.keys() & after.keys()):
        old, new = before[pointer], after[pointer]
        if old == new:
            continue
        item = Moved(pointer, old, new, units_of_last_place(old, new))
        want = decimal_of(expected.get(pointer))
        if want is not None:
            item.expected = expected[pointer]
            item.distance_old = abs(Decimal(old) - want)
            item.distance_new = abs(Decimal(new) - want)
            item.within = item.distance_new <= tolerance
        out.append(item)
    return out


def file_impact(
    name: str, case: dict[str, Json], before: dict[str, Json] | None, after: dict[str, Json]
) -> FileImpact:
    """The impact on one golden file, from its two snapshots."""
    tolerance = tolerance_of(case, after)
    if before is None:
        return FileImpact(name, tolerance, NEW)
    old, new = before.get("value") or {}, after.get("value") or {}
    moved = moved_values(old, new, asserted(case), decimal_of(case.get("tolerance")) or Decimal(0))
    # Everything that is not a moved digit: a leaf added or removed, an error, a diagnostic.
    other = [f"value {p}: {old.get(p)} -> {new.get(p)}" for p in sorted(old.keys() ^ new.keys())]
    rest = cw.differences(
        {"files": {name: {k: v for k, v in before.items() if k != "value"}}},
        {"files": {name: {k: v for k, v in after.items() if k != "value"}}},
    )
    other += [line.removeprefix(f"{name}: ") for line in rest]
    if other:
        outcome = CHANGED
    elif any(m.within is False for m in moved):
        outcome = OUTSIDE
    elif all(m.units == 0 for m in moved) and moved:
        outcome = REWRITTEN
    elif any(m.within for m in moved if m.units):
        outcome = INSIDE
    elif moved:
        outcome = UNASSERTED
    else:
        outcome = IDENTICAL
    return FileImpact(name, tolerance, outcome, moved, other)


def impacts(root: Path, before: dict[str, Json], after: dict[str, Json]) -> list[FileImpact]:
    """One entry per golden file of either snapshot, in the order of the file names."""
    out = []
    for name in sorted(before["files"].keys() | after["files"].keys()):
        if name not in after["files"]:
            out.append(FileImpact(name, "unknown", CHANGED, other=["missing on this branch"]))
            continue
        case = cw.load_case(root / name)
        out.append(file_impact(name, case, before["files"].get(name), after["files"][name]))
    return out


def _code(text: str) -> str:
    return f"`{text}`"


def _table(header: list[str], rows: list[list[str]]) -> list[str]:
    lines = ["| " + " | ".join(header) + " |", "| " + " | ".join("---" for _ in header) + " |"]
    return lines + ["| " + " | ".join(row) + " |" for row in rows]


def _show(value: Decimal | str | None) -> str:
    return "not asserted" if value is None else _code(format(Decimal(value), "f"))


def moved_rows(found: list[FileImpact]) -> list[list[str]]:
    return [
        [
            _code(f.name.removeprefix("tests/golden/")),
            _code(m.pointer),
            _code(m.old),
            _code(m.new),
            f"{m.units:+d}",
            _show(m.expected),
            _show(m.distance_old),
            _show(m.distance_new),
            f.tolerance,
        ]
        for f in found
        for m in f.moved
    ]


MOVED_HEADER = [
    "File",
    "Pointer",
    "Before",
    "After",
    "Units of the last place",
    "Expected",
    "Distance before",
    "Distance after",
    "Tolerance",
]


def render(found: list[FileImpact]) -> str:
    """The generated part of `golden-impact.md`."""
    scope = [f for f in found if in_scope(f.name)]
    others = [f for f in found if not in_scope(f.name)]
    counts = {
        o: sum(f.outcome == o for f in scope)
        for o in (IDENTICAL, REWRITTEN, INSIDE, UNASSERTED, NEW)
    }
    stop = [f for f in found if f.outcome in STOP]
    lines = [
        "# SPEC-0015 — Golden impact",
        "",
        "Generated by `scripts/golden_impact.py compare --write` from `values-before.json` and",
        f"the engine of the environment. Do not edit above the heading `{RECORD}`.",
        "",
        f"- Golden files run in the scope of T1: {len(scope)}.",
        *[f"- {outcome.capitalize()}: {count}." for outcome, count in counts.items()],
        f"- Outside its tolerance or changed (gate G1): {len([f for f in stop if f in scope])}.",
        f"- Golden files of the other methods, run as a control: {len(others)}, "
        f"{sum(f.outcome != IDENTICAL for f in others)} not identical.",
        "",
        "A moved value is measured against the baseline in units of its last decimal place.",
        "`Distance` is the absolute difference from the expected value of the golden file.",
        "",
        "## Differences that stop the work (gate G1)",
        "",
    ]
    if stop:
        for f in stop:
            lines.append(f"- `{f.name}` (tolerance {f.tolerance}): {f.outcome}.")
            lines += [f"  - {line}" for line in f.other]
            lines += [
                f"  - `{m.pointer}`: {m.old} -> {m.new}, expected {m.expected}"
                for m in f.moved
                if m.within is False
            ]
    else:
        lines.append("None.")
    inside = [f for f in found if f.moved]
    lines += ["", "## Digits that moved", ""]
    lines += _table(MOVED_HEADER, moved_rows(inside)) if inside else ["None."]
    lines += ["", "## Files run", ""]
    for method in sorted({method_of(f.name) for f in scope}):
        rows = [
            [_code(Path(f.name).name), f.tolerance, f.outcome, str(len(f.moved))]
            for f in scope
            if method_of(f.name) == method
        ]
        lines += [f"### `{method}`", "", *_table(["File", "Tolerance", "Outcome", "Moved"], rows)]
        lines.append("")
    lines += ["## Files of the other methods", ""]
    changed = [f for f in others if f.outcome != IDENTICAL]
    lines.append(
        f"{len(others)} golden files of methods outside the scope were run as a control: "
        + ("all identical to the baseline." if not changed else "the files below differ.")
    )
    lines += [f"- `{f.name}`: {f.outcome}." for f in changed]
    return "\n".join(lines) + "\n"


def kept_record(existing: str) -> str:
    """The part of an existing report written by hand, or an empty section.

    The heading is looked for as a line of its own: the generated introduction names it too.
    """
    at = existing.find(f"\n{RECORD}\n")
    return existing[at + 1 :] if at >= 0 else f"{RECORD}\n\nNot written yet.\n"


def summary(found: list[FileImpact]) -> list[str]:
    """What `compare` prints: every moved digit, then every difference that stops the work."""
    lines = []
    for f in found:
        for m in f.moved:
            judged = {True: "inside", False: "OUTSIDE", None: "not asserted"}[m.within]
            lines.append(
                f"{f.name}: value {m.pointer}: {m.old} -> {m.new} "
                f"({m.units:+d} units of the last place; tolerance {f.tolerance}: {judged})"
            )
        lines += [f"{f.name}: {line}" for line in f.other]
    return lines


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n\n")[0])
    parser.add_argument("command", choices=["baseline", "compare"])
    parser.add_argument("--write", action="store_true", help=f"`compare` also writes {REPORT}")
    parser.add_argument("--root", type=Path, default=ROOT)
    args = parser.parse_args(argv)
    root: Path = args.root
    out = root / OUT
    if args.command == "baseline":
        values = cw.collect_values(root)
        (out / BASELINE).write_text(cw.dump(values), encoding="utf-8", newline="\n")
        print(f"wrote {OUT / BASELINE}: {len(values['files'])} golden files")
        return 0
    before = json.loads((out / BASELINE).read_text(encoding="utf-8"))
    found = impacts(root, before, cw.collect_values(root))
    for line in summary(found):
        print(line)
    if args.write:
        report = out / REPORT
        existing = report.read_text(encoding="utf-8") if report.is_file() else ""
        text = render(found) + "\n" + kept_record(existing)
        report.write_text(text, encoding="utf-8", newline="\n")
        print(f"wrote {OUT / REPORT}")
    stop = [f for f in found if f.outcome in STOP]
    moved = sum(len(f.moved) for f in found)
    print(f"{len(found)} golden files, {moved} values moved, {len(stop)} files stop the work")
    return 1 if stop else 0


if __name__ == "__main__":
    sys.exit(main())
