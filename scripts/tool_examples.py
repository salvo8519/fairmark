"""Input examples of the tool definitions, copied from golden cases (issue #264, ADR 0014 G1).

`tests/tool_examples/<method>.yaml` names, for one method, the golden case whose input is the
minimal example (`minimal`) and, where a larger input shows fields the minimal one does not,
the golden case whose input is the maximal example (`maximal`). This script copies those inputs
into `python/fairmark/tool_examples/<method>.json`, which ships with the Python package (golden
cases do not), and records the source of each example next to it. One file per method on both
sides, so two pull requests that add different methods change different files (ADR 0017
decision 7, ADR 0020). `choices()` is the one reader of `tests/tool_examples/`.

    python scripts/tool_examples.py           # write python/fairmark/tool_examples/*.json
    python scripts/tool_examples.py --check   # fail if a file is stale, missing or stray

The examples are adapter output only: the method input schemas (`schemas/`) are unchanged.
`python/tests/test_tool_definitions.py` checks that every example validates against its
method's schema and runs through the engine without error.

YAML timestamps are kept as the ISO 8601 strings they are written as, and YAML floats as the
decimal strings they are written as (the exact representation the tools recommend).
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from typing import Any

import yaml
from _common import ROOT

GOLDEN = ROOT / "tests" / "golden"
# One file per method: the golden cases chosen as its examples. Outside tests/golden/, whose
# every `*.yaml` is a golden case.
CHOICES = ROOT / "tests" / "tool_examples"
OUTPUT = ROOT / "python" / "fairmark" / "tool_examples"
KINDS = ("minimal", "maximal")


def choices(folder: Path | None = None) -> dict[str, dict[str, str]]:
    """method id -> {"minimal": case, "maximal": case}, `maximal` only where chosen: every
    `<method>.yaml` of `folder` (`tests/tool_examples/` by default)."""
    folder = CHOICES if folder is None else folder
    out: dict[str, dict[str, str]] = {}
    for path in sorted(folder.glob("*.yaml")):
        data = yaml.safe_load(path.read_text(encoding="utf-8"))
        if (
            not isinstance(data, dict)
            or "minimal" not in data
            or set(data) - set(KINDS)
            or not all(isinstance(v, str) and v for v in data.values())
        ):
            raise SystemExit(f"{path}: expected `minimal: <case>` and optionally `maximal: <case>`")
        out[path.stem] = {kind: data[kind] for kind in KINDS if kind in data}
    return out


class _Loader(yaml.SafeLoader):
    """Safe loader that keeps timestamps and floats as the text they are written as."""


_Loader.yaml_implicit_resolvers = {
    key: [(tag, regexp) for tag, regexp in resolvers if tag != "tag:yaml.org,2002:timestamp"]
    for key, resolvers in yaml.SafeLoader.yaml_implicit_resolvers.items()
}
_Loader.add_constructor(
    "tag:yaml.org,2002:float",
    lambda loader, node: loader.construct_scalar(node),  # type: ignore[arg-type]
)


def golden_input(method: str, case: str) -> dict[str, Any]:
    """The input of `tests/golden/<method>/<case>.yaml`, which must be a successful case."""
    path = GOLDEN / method / f"{case}.yaml"
    data = yaml.load(path.read_text(encoding="utf-8"), Loader=_Loader)
    if data.get("method") != method or "expect_error" in data:
        raise SystemExit(f"{path}: not a successful golden case of {method}")
    value: dict[str, Any] = data["input"]
    return value


def build(folder: Path | None = None) -> dict[str, Any]:
    """method id -> {kind: {"source", "input"}}, from the choices of `folder`."""
    out: dict[str, Any] = {}
    for method, chosen in choices(folder).items():
        out[method] = {
            kind: {
                "source": f"tests/golden/{method}/{case}.yaml",
                "input": golden_input(method, case),
            }
            for kind, case in chosen.items()
        }
    return out


def render(entry: dict[str, Any]) -> str:
    return json.dumps(entry, ensure_ascii=False, indent=2) + "\n"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--check", action="store_true", help="fail if a file is stale")
    args = parser.parse_args(argv)
    expected = {f"{method}.json": render(entry) for method, entry in build().items()}
    present = {p.name for p in OUTPUT.glob("*.json")} if OUTPUT.exists() else set()
    stale = sorted(
        n
        for n, text in expected.items()
        if not (OUTPUT / n).exists() or (OUTPUT / n).read_text(encoding="utf-8") != text
    )
    stray = sorted(present - expected.keys())
    if args.check:
        if stale or stray:
            print(
                f"Tool examples stale {stale}, stray {stray}: run python scripts/tool_examples.py"
            )
            return 1
        print("Tool examples are current.")
        return 0
    OUTPUT.mkdir(parents=True, exist_ok=True)
    for name in stale:
        (OUTPUT / name).write_text(expected[name], encoding="utf-8", newline="\n")
    for name in stray:
        (OUTPUT / name).unlink()
    print(f"Wrote {len(stale)} and removed {len(stray)} of {len(expected)} tool example files.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
