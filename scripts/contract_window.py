"""Inventory, golden impact and value baseline of the contract window (SPEC-0014, task T1).

    uv run --no-sync python scripts/contract_window.py inventory
    uv run --no-sync python scripts/contract_window.py golden
    uv run --no-sync python scripts/contract_window.py values
    uv run --no-sync python scripts/contract_window.py compare
    uv run --no-sync python scripts/contract_window.py restate <golden files>

Read-only: the script writes only into `specs/0014-contract-window/`, and `compare` writes
nothing.

- `inventory` reads the current input and output schema of every method in `schemas/` and
  writes `inventory.md`: the R30 table as derived from the schemas and its differences from the
  spec, every decimal field with the unit its description states (the candidate amount fields
  of R29, uncertain ones marked), the properties that refuse `null`, the `default` keywords, and
  the fields where `null` may mean something other than "not given". The last list combines
  the schema descriptions with a probe through the engine: for the first golden input holding a
  member, the member is set to `null` and, separately, removed, and the two results compared.
- `golden` classifies every golden file into the categories of the plan ("Golden case impact")
  and writes `golden-impact.md` (for the maintainer's named approval) and `golden-impact.json`.
- `values` runs every golden case and writes `values-before.json`: the decimal leaves of
  `value` by pointer, the warnings, outputs not computed, checks, defaults applied and error
  reports, in sorted order.
- `compare` runs every golden case again and compares with `values-before.json`; it exits with
  status 1 on any difference and lists them. Pointers into a statements input recorded before
  the restatement are mapped to their v3 position first (`restate_pointer`), and the differences
  authorised by the maintainer are listed in `AUTHORISED`, so only an unexplained difference
  fails.
- `restate` rewrites the named statements golden files from input v2 to input v3 (T42, R22,
  R23): flat adjustment entries in the convention of `flat_adjustments`, each with the date of
  its year, and every pointer of the expectations mapped to its v3 position. It edits golden
  files: run it only on files approved under G1 (AGENTS.md, "How an approved golden change is
  made"). Expected values are not touched.

Golden inputs reach the engine as JSON text, as the Rust golden runner sends them: YAML dates
stay text and YAML numbers stay JSON numbers.
"""

from __future__ import annotations

import argparse
import copy
import hashlib
import json
import re
import shutil
import subprocess
import sys
import tempfile
from collections import Counter
from collections.abc import Callable, Iterator
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import yaml
from _common import ROOT, git, load_script

OUT = Path("specs/0014-contract-window")
SCHEMAS = Path("schemas")
GOLDEN = Path("tests/golden")
CONTRACTS = Path("tests/contracts")
MIGRATED = Path("specs/0013-golden-values-schema-shape/golden-migration.json")
STATEMENTS = "statements.reorganise"

DECIMAL_NOW = r"^-?\d+(\.\d+)?([eE]\d+)?$"
G7 = r"^-?\d+(\.\d+)?([eE][+-]?\d+)?$"
THOUSANDS_GROUP = re.compile(r"^-?[1-9]\d{0,2}\.\d{3}$")
LOOKS_LOCAL = re.compile(r"^-?[\d.,]*,[\d.,]*$|^-?\d+(\.\d+){2,}$")
META_KEYS = {"method_version", "envelope_version", "engine_version", "input_hash"}
WORDING = {"message", "fix", "reason"}

Json = Any
Runner = Callable[[str, str], dict[str, Json]]


def _rows(
    methods: str, now: str, nxt: str, inputs: bool, outputs: bool
) -> dict[str, tuple[str, str, bool, bool]]:
    return {m: (now, nxt, inputs, outputs) for m in methods.split()}


# The table of R30 in specs/0014-contract-window/spec.md: method -> (now, next, input change,
# output change).
SPEC_R30: dict[str, tuple[str, str, bool, bool]] = {
    **_rows("analysis.goal_seek analysis.tornado", "2", "3", True, False),
    **_rows("analysis.scenarios analysis.sensitivity", "2", "3", True, True),
    **_rows(
        "coc.beta_peers coc.beta_relever coc.cost_of_debt coc.cost_of_equity coc.wacc",
        "1",
        "2",
        True,
        False,
    ),
    **_rows("dates.schedule dates.year_fraction", "1", "1", False, False),
    **_rows("dcf.fcfe", "1", "2", True, False),
    **_rows("dcf.fcff", "3", "4", True, False),
    **_rows("dcf.free_cash_flows", "2", "3", True, False),
    **_rows(
        "loans.amortisation_schedule loans.instalment loans.number_of_instalments",
        "1",
        "2",
        True,
        False,
    ),
    **_rows("rates.convert rates.real_nominal", "1", "2", True, False),
    **_rows(
        "ratios.capital_structure ratios.covenants ratios.debt_service ratios.liquidity "
        "ratios.profitability ratios.working_capital",
        "3",
        "4",
        True,
        False,
    ),
    **_rows("series.project", "1", "2", True, False),
    **_rows(STATEMENTS, "2", "3", True, True),
    **_rows("tv.compare", "2", "3", True, False),
    **_rows(
        "tv.exit_multiple tv.gordon tv.h_model tv.limited_horizon tv.liquidation "
        "tv.normalised_income tv.value_driver",
        "1",
        "2",
        True,
        False,
    ),
    **_rows(
        "tvm.annuity tvm.future_value tvm.mirr tvm.perpetuity tvm.present_value tvm.xnpv",
        "1",
        "2",
        True,
        False,
    ),
    **_rows("tvm.irr", "3", "4", True, False),
    **_rows("tvm.npv tvm.xirr", "2", "3", True, False),
}


# ---------------------------------------------------------------------------------------------
# Schemas


@dataclass(frozen=True)
class Field:
    """One property of an input schema, at its path (array positions are `*`)."""

    path: str
    owner: str  # the `$defs` entry (the Rust type) declaring it, or the title of the input
    required: bool
    nullable: bool
    default: str | None  # the `default` keyword as JSON text; None when absent
    decimal: str | None  # path of its decimal leaf: the path, or path + "/*" for decimal items
    items_nullable: bool
    description: str

    @property
    def name(self) -> str:
        return self.path.rsplit("/", 1)[1]


def _resolve(node: dict[str, Json], defs: dict[str, Json]) -> tuple[dict[str, Json], str | None]:
    """Follow `$ref`, keeping the keywords written beside the reference (its description)."""
    name = None
    while "$ref" in node:
        name = node["$ref"].rsplit("/", 1)[1]
        node = {**defs[name], **{k: v for k, v in node.items() if k != "$ref"}}
    return node, name


def _alternatives(
    node: dict[str, Json], defs: dict[str, Json]
) -> tuple[list[dict[str, Json]], bool]:
    """The node and its non-null `anyOf`/`oneOf` branches, and whether it admits `null`."""
    node, _ = _resolve(node, defs)
    types = node.get("type", [])
    nullable = "null" in ([types] if isinstance(types, str) else types)
    nodes = [node]
    for branch in node.get("anyOf", []) + node.get("oneOf", []):
        branch, _ = _resolve(branch, defs)
        if branch.get("type") == "null":
            nullable = True
        else:
            nodes.append(branch)
    return nodes, nullable


def _is_decimal(nodes: list[dict[str, Json]]) -> bool:
    return any(n.get("pattern") in (DECIMAL_NOW, G7) for n in nodes)


def input_fields(schema: dict[str, Json]) -> list[Field]:
    """Every property of an input schema, once per distinct declaration and path."""
    defs = schema.get("$defs", {})
    found: dict[Field, None] = {}

    def record(prop: dict[str, Json], path: str, owner: str, required: bool) -> None:
        nodes, nullable = _alternatives(prop, defs)
        items = [n["items"] for n in nodes if isinstance(n.get("items"), dict)]
        item_nodes: list[dict[str, Json]] = []
        items_nullable = False
        for item in items:
            more, admits = _alternatives(item, defs)
            item_nodes += more
            items_nullable |= admits
        decimal = path if _is_decimal(nodes) else (f"{path}/*" if _is_decimal(item_nodes) else None)
        default = json.dumps(nodes[0]["default"]) if "default" in nodes[0] else None
        description = " ".join(str(nodes[0].get("description", "")).split())
        field = Field(
            path, owner, required, nullable, default, decimal, items_nullable, description
        )
        found.setdefault(field, None)

    def visit(node: dict[str, Json], path: str, owner: str, stack: frozenset[str]) -> None:
        node, name = _resolve(node, defs)
        if name is not None:
            if name in stack:
                return
            owner, stack = name, stack | {name}
        required = set(node.get("required", []))
        for key, prop in node.get("properties", {}).items():
            record(prop, f"{path}/{key}", owner, key in required)
            visit(prop, f"{path}/{key}", owner, stack)
        if isinstance(node.get("items"), dict):
            visit(node["items"], f"{path}/*", owner, stack)
        if isinstance(node.get("additionalProperties"), dict):
            visit(node["additionalProperties"], f"{path}/{{}}", owner, stack)
        for key in ("anyOf", "oneOf", "allOf"):
            for branch in node.get(key, []):
                visit(branch, path, owner, stack)

    visit(schema, "", str(schema.get("title", "input")), frozenset())
    return list(found)


_NOT_AMOUNT = (
    (re.compile(r"\bdecimal fractions?\b"), "rate"),
    (re.compile(r"\bdimensionless\b"), "dimensionless (beta, exposure)"),
    (re.compile(r"^the multiple\b|\ba multiple \(|\bpure number\b"), "multiple"),
    (re.compile(r"\bdebt-to-equity ratio\b"), "ratio"),
    (re.compile(r"\bin periods\b"), "periods"),
)
_UNIT_ELSEWHERE = (
    "in its units",
    "in the output's units",
    "in the variable's units",
    "units of the series",
)


def unit_of(description: str) -> tuple[str, str]:
    """Classify a decimal field by the unit its description states (R29, decision 20).

    Returns (`amount` | `not an amount` | `uncertain`, detail)."""
    text = description.lower()
    if any(marker in text for marker in _UNIT_ELSEWHERE):
        return "uncertain", "unit of another field or of the series"
    amount = "currency unit" in text
    others = [kind for pattern, kind in _NOT_AMOUNT if pattern.search(text)]
    if amount and not others:
        return "amount", "currency units"
    if others and not amount:
        return "not an amount", ", ".join(dict.fromkeys(others))
    if amount:
        return "uncertain", "states currency units and " + others[0]
    return "uncertain", "no unit stated"


def schema_history(root: Path) -> dict[str, Json]:
    """The schema history of the checkout at `root`, through `schema_history()` of
    `scripts/schema_snapshots.py` (ADR 0020 decision 2)."""
    history: dict[str, Json] = load_script("schema_snapshots").schema_history(root / SCHEMAS)
    return history


def base_schema_history(root: Path, base: str) -> dict[str, Json]:
    """The schema history of the commit `base`, read in a temporary worktree of it, as the CI
    step on the schema history reads the base branch (ADR 0020 decision 4). `base` is resolved
    to a commit first; the worktree is removed, or pruned when removing it fails."""
    # Resolved first: a value that starts with `-` is never read by git as an option.
    commit = git("rev-parse", "--verify", "--end-of-options", f"{base}^{{commit}}", cwd=root)
    commit = commit.strip()
    with tempfile.TemporaryDirectory() as tmp:
        tree = Path(tmp) / "base"
        git("worktree", "add", "--detach", str(tree), commit, cwd=root)
        try:
            return schema_history(tree)
        finally:
            try:
                git("worktree", "remove", "--force", str(tree), cwd=root)
            except subprocess.CalledProcessError:
                # Delete the directory, then prune its registration. An error raised by the
                # read above stays the one the caller sees.
                shutil.rmtree(tree, ignore_errors=True)
                try:
                    git("worktree", "prune", cwd=root)
                except subprocess.CalledProcessError as err:
                    print(f"warning: git worktree prune failed: {err.stderr}", file=sys.stderr)


def current_schemas(root: Path) -> dict[str, dict[str, Json]]:
    """method -> {version, input, output}: the current snapshots of the schema history."""
    index = schema_history(root)
    out = {}
    for method, entry in sorted(index["methods"].items()):
        version = entry["current"]
        files = entry["versions"][version]
        out[method] = {
            "version": version,
            "input": json.loads((root / SCHEMAS / files["file"]).read_text(encoding="utf-8")),
            "output": json.loads(
                (root / SCHEMAS / files["output_file"]).read_text(encoding="utf-8")
            ),
        }
    return out


def _keys(node: Json) -> Iterator[tuple[str, Json]]:
    if isinstance(node, dict):
        for key, value in node.items():
            yield key, value
            yield from _keys(value)
    elif isinstance(node, list):
        for value in node:
            yield from _keys(value)


def output_changes(method: str, output: dict[str, Json]) -> list[str]:
    """Why the output schema changes in the window, derived from the schema."""
    reasons = []
    if any(k == "properties" and "code" in v for k, v in _keys(output)):
        reasons.append("R18: holds diagnostic codes")
    if any(k == "adjustments_applied" for k, _ in _keys(output)):
        reasons.append("R21 to R26: statements v3")
    return reasons


# ---------------------------------------------------------------------------------------------
# Golden cases


class _Loader(yaml.SafeLoader):
    """YAML as the Rust golden runner reads it: dates and times stay text."""


_Loader.yaml_implicit_resolvers = {
    ch: [(tag, rx) for tag, rx in resolvers if tag != "tag:yaml.org,2002:timestamp"]
    for ch, resolvers in yaml.SafeLoader.yaml_implicit_resolvers.items()
}


def load_case(path: Path) -> dict[str, Json]:
    case: dict[str, Json] = yaml.load(path.read_text(encoding="utf-8"), Loader=_Loader)
    return case


def golden_files(root: Path) -> list[Path]:
    return sorted((root / GOLDEN).rglob("*.yaml"))


def rel(root: Path, path: Path) -> str:
    return path.relative_to(root).as_posix()


def escape(token: str | int) -> str:
    return str(token).replace("~", "~0").replace("/", "~1")


def leaves(node: Json, at: str = "") -> Iterator[tuple[str, Json]]:
    """Every scalar of a JSON value, `null` included, with its pointer."""
    if isinstance(node, dict):
        for key, value in node.items():
            yield from leaves(value, f"{at}/{escape(key)}")
    elif isinstance(node, list):
        for i, value in enumerate(node):
            yield from leaves(value, f"{at}/{i}")
    else:
        yield at, node


def normalise(pointer: str) -> str:
    """The schema path of an input pointer: array positions become `*`."""
    return re.sub(r"/\d+(?=/|$)", "/*", pointer)


def expectations(case: dict[str, Json]) -> Iterator[tuple[str, str, Json]]:
    """(section, key, expected) for every expectation, entry fields as `key field`."""
    for section, entries in case.items():
        if not section.startswith("expect") or not isinstance(entries, dict):
            continue
        for key, expected in entries.items():
            if isinstance(expected, dict) and section != "expect":
                yield section, str(key), None
                for field, value in expected.items():
                    yield section, f"{key} {field}", value
            else:
                yield section, str(key), expected


def flat_adjustments(data: dict[str, Json]) -> dict[str, str]:
    """Proposed v3 pointer of every v2 adjustment amount (R22).

    Convention: adjustments in input order, then years in input order; a `null` amount (the
    adjustment does not apply that year) has no entry. A scalar amount becomes the field
    `amount` of its entry; a lease amount object becomes the entry, its fields keep their
    names; `interest_cost/<i>` becomes the field `interest_cost` of the same entry."""
    mapping: dict[str, str] = {}
    entry = 0
    adjustments = data.get("adjustments")
    for k, adjustment in enumerate(adjustments if isinstance(adjustments, list) else []):
        amounts = adjustment.get("amounts") if isinstance(adjustment, dict) else None
        costs = adjustment.get("interest_cost") or [] if isinstance(adjustment, dict) else []
        for i, amount in enumerate(amounts if isinstance(amounts, list) else []):
            if amount is None:
                continue
            old = f"/adjustments/{k}/amounts/{i}"
            mapping[old] = f"/adjustments/{entry}" + ("" if isinstance(amount, dict) else "/amount")
            if i < len(costs) and costs[i] is not None:
                mapping[f"/adjustments/{k}/interest_cost/{i}"] = (
                    f"/adjustments/{entry}/interest_cost"
                )
            entry += 1
    return mapping


_V2_POINTER = re.compile(r"^/adjustments/(\d+)(?:/(amounts|interest_cost)/(\d+)(/.*)?)?$")


@dataclass
class Restated:
    """A statements input in v3 and where each v2 adjustment went."""

    data: dict[str, Json]
    # (adjustment k, year i) -> entry e
    entries: dict[tuple[int, int], int]
    # entry e -> True when its amount object became the entry (lease)
    objects: dict[int, bool]
    # (adjustment k, year i) amounts with no year to date them
    undated: list[tuple[int, int]]


def restate_input(data: dict[str, Json]) -> Restated:
    """The v3 input of a v2 statements input (R22): one entry per adjustment and year.

    The order is the convention of `flat_adjustments`. An entry carries the date of its year,
    and no date when the single year has none. The v2 fields of an adjustment other than
    `amounts` and `interest_cost` are kept; a scalar amount becomes `amount`, a lease amount
    object gives its fields to the entry, and `interest_cost/<i>` becomes `interest_cost`."""
    years = data.get("years")
    years = years if isinstance(years, list) else []
    dates = [y.get("date") if isinstance(y, dict) else None for y in years]
    out = {k: v for k, v in data.items() if k != "adjustments"}
    restated = Restated(out, {}, {}, [])
    adjustments = data.get("adjustments")
    if not isinstance(adjustments, list):
        if adjustments is not None:
            out["adjustments"] = adjustments
        return restated
    entries: list[dict[str, Json]] = []
    for k, adjustment in enumerate(adjustments):
        common = {
            key: value
            for key, value in adjustment.items()
            if key not in {"kind", "label", "reason", "amounts", "interest_cost"}
        }
        costs = adjustment.get("interest_cost") or []
        for i, amount in enumerate(adjustment.get("amounts") or []):
            if amount is None:
                continue
            entry: dict[str, Json] = {"kind": adjustment["kind"]}
            if i >= len(dates):
                restated.undated.append((k, i))
            elif dates[i]:
                entry["date"] = dates[i]
            entry["label"] = adjustment.get("label")
            entry["reason"] = adjustment.get("reason")
            entry.update(common)
            restated.objects[len(entries)] = isinstance(amount, dict)
            if isinstance(amount, dict):
                entry.update(amount)
            else:
                entry["amount"] = amount
            if i < len(costs) and costs[i] is not None:
                entry["interest_cost"] = costs[i]
            restated.entries[(k, i)] = len(entries)
            entries.append(entry)
    out["adjustments"] = entries
    return restated


def restate_pointer(pointer: str, restated: Restated, year: int | None) -> str:
    """The v3 position of a pointer into a v2 statements input; other text is returned as is.

    A bare `/adjustments/<k>` names the entry of the year `year` (the input position of the
    year the expectation is about); without a year it stays as is when ambiguous."""
    match = _V2_POINTER.match(pointer)
    if not match:
        return pointer
    k, part, i, rest = match.groups()
    if part is None:
        found = [e for (kk, ii), e in restated.entries.items() if kk == int(k)]
        if year is not None and (int(k), year) in restated.entries:
            return f"/adjustments/{restated.entries[(int(k), year)]}"
        return f"/adjustments/{found[0]}" if len(found) == 1 else pointer
    e = restated.entries.get((int(k), int(i)))
    if e is None:
        return pointer
    if part == "interest_cost":
        return f"/adjustments/{e}/interest_cost"
    if restated.objects[e]:
        return f"/adjustments/{e}{rest or ''}"
    return f"/adjustments/{e}/amount{rest or ''}"


_YEAR = re.compile(r"/years/(\d+)/")
_APPLIED_INDEX = re.compile(r"^(.*/adjustments_applied/\d+)/index$")


def restate_expectations(node: Json, restated: Restated, key: str = "") -> Json:
    """Every pointer in an expectation, keys included, mapped to its v3 position (R23)."""
    year_match = _YEAR.search(key + "/")
    year = int(year_match.group(1)) if year_match else None
    if isinstance(node, dict):
        out: dict[str, Json] = {}
        for k, v in node.items():
            text = str(k)
            index = _APPLIED_INDEX.match(text)
            if index and isinstance(v, int):
                y = _YEAR.search(text + "/")
                pointer = restate_pointer(
                    f"/adjustments/{v}", restated, int(y.group(1)) if y else None
                )
                out[f"{index.group(1)}/input_pointer"] = pointer
                continue
            new_key = restate_pointer(text, restated, year) if text.startswith("/") else k
            out[new_key] = restate_expectations(v, restated, text if text.startswith("/") else key)
        return out
    if isinstance(node, list):
        return [restate_expectations(v, restated, key) for v in node]
    if isinstance(node, str):
        return restate_pointer(node, restated, year)
    return node


def restate_case(case: dict[str, Json]) -> tuple[dict[str, Json], Restated]:
    """A v2 statements golden case in v3: input restated, expectations remapped."""
    restated = restate_input(case["input"])
    out: dict[str, Json] = {}
    for section, value in case.items():
        if section == "input":
            out[section] = restated.data
        elif section.startswith("expect"):
            out[section] = restate_expectations(value, restated)
        else:
            out[section] = value
    return out, restated


def dump_case(case: dict[str, Json]) -> str:
    """A golden case as YAML, in the style of the earlier golden migrations."""
    text: str = yaml.safe_dump(case, sort_keys=False, allow_unicode=True, width=100)
    return text


def statements_findings(data: Json) -> dict[str, list[str]]:
    """Categories 1, 1b and 2 of the plan for one statements input."""
    found: dict[str, list[str]] = {}
    if not isinstance(data, dict):
        return found
    years = data.get("years")
    years = years if isinstance(years, list) else []
    undated = [
        f"/years/{i}" for i, y in enumerate(years) if not (isinstance(y, dict) and y.get("date"))
    ]
    if len(years) > 1 and undated:
        found["statements-undated-years"] = [f"{p}: no date" for p in undated]
    dates = [str(y["date"]) for y in years if isinstance(y, dict) and y.get("date")]
    if len(years) > 1 and not undated and dates != sorted(dates):
        found["statements-year-order"] = [f"dates as given: {', '.join(dates)}"]
    adjustments = data.get("adjustments")
    if isinstance(adjustments, list) and adjustments:
        found["statements-adjustments"] = [
            f"/adjustments/{k}: {a.get('kind')}, {len(a.get('amounts') or [])} amounts"
            + (
                f", {sum(x is None for x in a.get('amounts') or [])} null"
                if None in (a.get("amounts") or [])
                else ""
            )
            for k, a in enumerate(adjustments)
            if isinstance(a, dict)
        ]
    return found


class AmountIndex:
    """Unit class of every decimal leaf of every method, by schema path."""

    def __init__(self, schemas: dict[str, dict[str, Json]]) -> None:
        self.units = {
            method: {
                f.decimal: unit_of(f.description) for f in input_fields(s["input"]) if f.decimal
            }
            for method, s in schemas.items()
        }

    def at(self, method: str, data: Json, pointer: str) -> tuple[str, str] | None:
        path = normalise(pointer)
        if method.startswith("analysis.") and path.startswith("/base_input/"):
            inner = data.get("method") if isinstance(data, dict) else None
            return self.units.get(str(inner), {}).get(path.removeprefix("/base_input"))
        return self.units.get(method, {}).get(path)


def classify(
    case: dict[str, Json], name: str, amounts: AmountIndex, migrated: set[str]
) -> dict[str, list[str]]:
    """The categories of the plan that apply to one golden file, with the keys concerned."""
    method, data = str(case.get("method")), case.get("input")
    found: dict[str, list[str]] = {}
    if method == STATEMENTS:
        found |= statements_findings(data)
        named = [
            f"{section} {key}: {expected}"
            for section, key, expected in expectations(case)
            if "/adjustments/" in f"{key} {expected}"
            or re.search(r"adjustments_applied/\d+/index", key)
        ]
        if named:
            found["statements-adjustment-pointers"] = named
    asserts_warnings = bool(case.get("expect_warnings")) or "warnings" in (
        case.get("expect_counts") or {}
    )
    groups = []
    for pointer, value in leaves(data):
        if isinstance(value, str) and THOUSANDS_GROUP.match(value):
            unit = amounts.at(method, data, pointer)
            if unit and unit[0] != "not an amount":
                groups.append(f"{pointer} = {value!r} ({unit[0]})")
    if groups:
        found["amount-thousands-group" if asserts_warnings else "amount-thousands-group-info"] = (
            groups
        )
    nulls = [p for p, v in leaves(data) if v is None]
    local = [p for p, v in leaves(data) if isinstance(v, str) and LOOKS_LOCAL.match(v)]
    if "expect_error" in case and (nulls or local):
        wording = [
            f"{section} {key}: {expected}"
            for section, key, expected in expectations(case)
            if section in ("expect_error_report", "expect_errors")
            and key.rsplit("/", 1)[-1] in WORDING
        ]
        if wording:
            note = " (SPEC-0013 migrated case)" if name in migrated else ""
            found["legacy-wording"] = [w + note for w in wording]
    meta = [
        f"{section} {key}: {expected}"
        for section, key, expected in expectations(case)
        if key.split(" ")[-1].rsplit("/", 1)[-1] in META_KEYS
    ]
    if meta:
        found["meta-bookkeeping"] = meta
    outside = [p for p in nulls if not (method == STATEMENTS and p.startswith("/adjustments/"))]
    if outside:
        how = (
            "error case: refused today, reads as absent under R1"
            if "expect_error" in case
            else "value case"
        )
        found["null-in-input"] = [f"{p} ({how})" for p in outside]
    return found


CATEGORIES = {
    "statements-undated-years": (
        "1. Statements, undated multi-year input (R19)",
        "Dates are added to every year of `years`.",
    ),
    "statements-year-order": (
        "1b. Statements, dated years not in ascending order (R20)",
        "Refused in v2 (`years` newest first), valued in v3: the expectation changes from an "
        "error to values. Not listed in the plan; found by the script.",
    ),
    "statements-adjustments": (
        "2. Statements, adjustments (R22)",
        "Inputs restated as flat entries, one per adjustment and year; the proposed pointer "
        "mapping is in `golden-impact.json`.",
    ),
    "statements-adjustment-pointers": (
        "3. Statements, expected pointers into adjustments (R22, R23)",
        "Expected keys or texts naming `/adjustments/...` or the `index` of "
        "`adjustments_applied`; their new text comes from the mapping of category 2.",
    ),
    "amount-thousands-group": (
        "4. Any method, FM-W018 (R29)",
        "An amount field (or a field of uncertain unit) holding one Italian thousands group, in "
        "a case that asserts warnings or their count.",
    ),
    "amount-thousands-group-info": (
        "4b. Any method, FM-W018 in a case that asserts no warning (R29)",
        "The same input, in a case that asserts no warning: the file does not change, but from "
        "PR 2 its result gains one FM-W018 per entry, which `compare` must expect.",
    ),
    "legacy-wording": (
        "5. Any method, wording of a null or comma input (R3, R28)",
        "An error case whose input holds `null` or a comma or several points, asserting "
        "`message`, `fix` or `reason`.",
    ),
    "meta-bookkeeping": (
        "6. Any method, versions and hashes",
        "An expectation whose key ends in `method_version`, `envelope_version`, "
        "`engine_version` or `input_hash`: a version inside `value` moves with R30.",
    ),
    "null-in-input": (
        "8. Any method, `null` in the input outside the statements amounts (R1 to R4)",
        "Not listed in the plan; found by the script. A `null` refused today reads as absent "
        "under R1, so an error case becomes a value case.",
    ),
}
# Categories whose files are edited in the window, so they need the maintainer's approval.
NEEDS_APPROVAL = set(CATEGORIES) - {"amount-thousands-group-info"}


def golden_impact(root: Path, schemas: dict[str, dict[str, Json]]) -> dict[str, Json]:
    amounts = AmountIndex(schemas)
    migrated_files = json.loads((root / MIGRATED).read_text(encoding="utf-8"))["files"]
    migrated = set(migrated_files)
    files: dict[str, Json] = {}
    for path in golden_files(root):
        name = rel(root, path)
        case = load_case(path)
        found = classify(case, name, amounts, migrated)
        if not found:
            continue
        entry: dict[str, Json] = {
            "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
            "categories": found,
            "needs_approval": bool(NEEDS_APPROVAL & set(found)),
        }
        if "statements-adjustments" in found:
            entry["adjustment_pointers"] = flat_adjustments(case["input"])
        files[name] = entry
    contracts: dict[str, Json] = {}
    for path in sorted((root / CONTRACTS).glob("*.yaml")):
        case = load_case(path)
        if case.get("method") != STATEMENTS:
            continue
        for i, data in enumerate(case.get("extreme_inputs") or []):
            found = statements_findings(data)
            if found:
                contracts[f"{rel(root, path)} extreme_inputs/{i}"] = found
    counts = Counter(c for f in files.values() for c in f["categories"])
    return {
        "categories": {k: v[0] for k, v in CATEGORIES.items()},
        "counts": dict(sorted(counts.items())),
        "files": files,
        "contracts": contracts,
        "golden_files": len(golden_files(root)),
    }


def render_golden(impact: dict[str, Json]) -> str:
    files = impact["files"]
    approval = sorted(f for f, e in files.items() if e["needs_approval"])
    lines = [
        "# SPEC-0014 golden case impact",
        "",
        "Generated by `scripts/contract_window.py golden` from `tests/golden/` on `main`. Do not",
        "edit by hand. The maintainer approves the list below by name before any golden file is",
        "edited (spec decision 15; AGENTS.md: an approval covers only the files it names). If a",
        "golden file changes on `main` after the approval, the script runs again and a different",
        "list is approved again; `golden-impact.json` records the SHA-256 of every file listed.",
        "",
        f"Golden files read: {impact['golden_files']}. Files affected: {len(files)}. "
        f"Files that need approval: {len(approval)}.",
        "",
        "| Category | Files |",
        "| --- | --- |",
    ]
    for key, (title, _) in CATEGORIES.items():
        lines.append(f"| {title} | {impact['counts'].get(key, 0)} |")
    lines += ["", "## Files that need the maintainer's approval", ""]
    for name in approval:
        tags = ", ".join(
            CATEGORIES[c][0].split(" ", 1)[0].rstrip(".") for c in files[name]["categories"]
        )
        lines.append(f"- `{name}` (categories {tags})")
    for key, (title, explanation) in CATEGORIES.items():
        named = [f for f, e in files.items() if key in e["categories"]]
        lines += ["", f"## {title}", "", explanation, ""]
        if not named:
            lines.append("None.")
        for name in named:
            lines.append(f"- `{name}`")
            lines += [f"  - `{d}`" for d in files[name]["categories"][key]]
    lines += [
        "",
        "## 7. Contract cases (`tests/contracts/`)",
        "",
        "Not golden files; listed for visibility. Restated like categories 1 and 2.",
        "",
    ]
    if not impact["contracts"]:
        lines.append("None.")
    for name, found in impact["contracts"].items():
        details = "; ".join(f"{k}: {', '.join(v)}" for k, v in found.items())
        lines.append(f"- `{name}`: {details}")
    return "\n".join(lines) + "\n"


# ---------------------------------------------------------------------------------------------
# Engine: values, compare and the null probe


def engine() -> Runner:
    import fairmark

    def run(method: str, text: str) -> dict[str, Json]:
        try:
            result: dict[str, Json] = fairmark.run_json(method, text)
        except fairmark.FairmarkError as err:
            return {"error": err.report}
        return result

    return run


def _decimal_leaves(value: Json, decoded: Json, at: str = "") -> Iterator[tuple[str, str]]:
    from decimal import Decimal

    if isinstance(decoded, Decimal):
        yield at, str(value)
    elif isinstance(decoded, dict):
        for key in decoded:
            yield from _decimal_leaves(value[key], decoded[key], f"{at}/{escape(key)}")
    elif isinstance(decoded, list):
        for i, item in enumerate(decoded):
            yield from _decimal_leaves(value[i], item, f"{at}/{i}")


def snapshot(method: str, text: str) -> dict[str, Json]:
    """What `values` records for one golden case."""
    import fairmark

    def show(x: Json) -> str:
        return "-" if x is None else str(x)

    try:
        result = fairmark.run(method, text)
    except fairmark.FairmarkError as err:
        report = err.report
        errors = [f"{e['code']} {show(e['pointer'])} {show(e['reason'])}" for e in report["errors"]]
        return {"error": {"code": report["code"], "errors": sorted(errors)}}
    raw, diagnostics = result.raw, result.raw.get("diagnostics", {})
    return {
        "value": dict(sorted(_decimal_leaves(raw["value"], result.value))),
        "warnings": sorted(
            f"{w['code']} {show(w['pointer'])}" for w in diagnostics.get("warnings", [])
        ),
        "not_computed": sorted(
            f"{n['pointer']} {show(n.get('reason_code'))}"
            for n in diagnostics.get("not_computed", [])
        ),
        "checks": sorted(
            f"{c.get('pointer')} {c.get('id')} {show(c.get('status'))}"
            for c in diagnostics.get("checks", [])
        ),
        "defaults_applied": sorted(
            f"{d['pointer']} = {json.dumps(d.get('value'), sort_keys=True)}"
            for d in raw["meta"].get("defaults_applied", [])
        ),
    }


def collect_values(root: Path) -> dict[str, Json]:
    files = {}
    for path in golden_files(root):
        case = load_case(path)
        files[rel(root, path)] = snapshot(str(case["method"]), json.dumps(case["input"]))
    return {"format": 1, "files": files}


def dump(data: Json) -> str:
    return json.dumps(data, indent=1, sort_keys=True, ensure_ascii=False) + "\n"


def differences(before: dict[str, Json], after: dict[str, Json]) -> list[str]:
    """Readable differences between two `values` snapshots."""
    out = []
    old, new = before["files"], after["files"]
    for name in sorted(old.keys() | new.keys()):
        if name not in new or name not in old:
            out.append(f"{name}: {'missing on this branch' if name in old else 'new golden file'}")
            continue
        a, b = old[name], new[name]
        for part in sorted(a.keys() | b.keys()):
            x, y = a.get(part), b.get(part)
            if x == y:
                continue
            if isinstance(x, dict) and isinstance(y, dict) and part == "value":
                for pointer in sorted(x.keys() | y.keys()):
                    if x.get(pointer) != y.get(pointer):
                        out.append(f"{name}: value {pointer}: {x.get(pointer)} -> {y.get(pointer)}")
            elif isinstance(x, list) and isinstance(y, list):
                out += [f"{name}: {part} removed: {e}" for e in x if e not in y]
                out += [f"{name}: {part} added: {e}" for e in y if e not in x]
            else:
                out.append(f"{name}: {part}: {json.dumps(x)} -> {json.dumps(y)}")
    return out


# Differences of `compare` authorised by the maintainer, by golden file, with their decision.
AUTHORISED: dict[str, tuple[str, set[str]]] = {
    "tests/golden/dcf.free_cash_flows/full-precision-rate-form.yaml": (
        "FM-W018, PR 2 (#440), recorded after values-before.json",
        {
            "tests/golden/dcf.free_cash_flows/full-precision-rate-form.yaml: warnings added: "
            "FM-W018 /periods/0/other_adjustments/0/value"
        },
    ),
    "tests/golden/statements.reorganise/error-adjustment-on-reclassified.yaml": (
        "G1 restatement authorised on 2026-12-06; R22: an entry on a reclassified year is "
        "refused as a whole, at the entry; no expected value of the file changes",
        {
            "tests/golden/statements.reorganise/error-adjustment-on-reclassified.yaml: error: "
            '{"code": "FM-E001", "errors": ["FM-E001 /adjustments/0/amount requires"]} -> '
            '{"code": "FM-E001", "errors": ["FM-E001 /adjustments/0 requires"]}'
        },
    ),
}

# Decision P21 (R26): a reclassified year without the current and non-current block reports
# the outputs of the block `missing_input`, where v2 reported them `not_applicable`.
P21_BLOCK = re.compile(
    rf"^(tests/golden/{STATEMENTS}/[^:]+): not_computed "
    r"(removed|added): (\S+/current_non_current/\w+) (not_applicable|missing_input)$"
)


def p21_pairs(lines: list[str]) -> tuple[dict[str, int], list[str]]:
    """The reason codes P21 changes, by file, and the lines it does not explain.

    A change is P21 only as a pair on one pointer: `not_applicable` removed and `missing_input`
    added. A lone line, or a pair in the other direction, is an unexplained difference."""
    seen: dict[tuple[str, str], set[tuple[str, str]]] = {}
    rest = []
    for line in lines:
        match = P21_BLOCK.match(line)
        if match:
            name, change, pointer, code = match.groups()
            seen.setdefault((name, pointer), set()).add((change, code))
        else:
            rest.append(line)
    counts: dict[str, int] = {}
    for (name, pointer), changes in sorted(seen.items()):
        if changes == {("removed", "not_applicable"), ("added", "missing_input")}:
            counts[name] = counts.get(name, 0) + 1
        else:
            rest += [
                f"{name}: not_computed {change}: {pointer} {code}"
                for change, code in sorted(changes)
            ]
    return counts, rest


def added_on_branch(root: Path, base: str) -> set[str]:
    """Golden files added on the branch since `base`: they have no earlier value to compare."""
    listed = git(
        "diff", "--name-only", "--no-renames", "--diff-filter=A", f"{base}...HEAD", "--",
        "tests/golden", cwd=root,
    )  # fmt: skip
    return set(listed.split())


# Golden cases that v3 cannot express as they were, replaced by a new case under a new name
# (decision P21): old file -> new file. `compare` cannot match their values and lists them.
_S = f"tests/golden/{STATEMENTS}"
REPLACED = {
    f"{_S}/error-dates-newest-first.yaml": f"{_S}/dates-newest-first.yaml",
    f"{_S}/error-amounts-length.yaml": f"{_S}/error-adjustment-unknown-date.yaml",
    # PR 2 (#440), authorised by the maintainer: null reads as absent.
    "tests/golden/dcf.fcff/error-explicit-null-timing.yaml": (
        "tests/golden/dcf.fcff/defaults-null-timing-reads-as-absent.yaml"
    ),
}


def _base_case(root: Path, base: str, name: str) -> dict[str, Json] | None:
    try:
        shown = git("show", f"{base}:{name}", cwd=root)
    except subprocess.CalledProcessError:
        return None  # not on the base
    case: dict[str, Json] = yaml.load(shown, Loader=_Loader)
    return case


def restated_before(root: Path, base: str, before: dict[str, Json]) -> dict[str, Json]:
    """`values-before.json` with every pointer into a v2 statements input at its v3 position."""
    out = copy.deepcopy(before)
    for name, snap in out["files"].items():
        case = _base_case(root, base, name) if f"/{STATEMENTS}/" in name else None
        if case is None or not case["input"].get("adjustments"):
            continue
        restated = restate_input(case["input"])

        def mapped(line: str, r: Restated = restated) -> str:
            return " ".join(restate_pointer(token, r, None) for token in line.split(" "))

        for part, value in snap.items():
            if isinstance(value, list):
                snap[part] = sorted(mapped(line) for line in value)
            elif part == "error":
                value["errors"] = sorted(mapped(line) for line in value["errors"])
    return out


def _edited(data: Json, pointer: str, remove: bool) -> Json:
    copy_ = copy.deepcopy(data)
    tokens = [t.replace("~1", "/").replace("~0", "~") for t in pointer.split("/")[1:]]
    parent = copy_
    for token in tokens[:-1]:
        parent = parent[int(token)] if isinstance(parent, list) else parent[token]
    last: Any = int(tokens[-1]) if isinstance(parent, list) else tokens[-1]
    if remove:
        del parent[last]
    else:
        parent[last] = None
    return copy_


def _containers(node: Json, at: str = "") -> Iterator[tuple[str, bool]]:
    """(pointer, is an array element) of every member and element of a JSON value."""
    if isinstance(node, dict):
        for key, value in node.items():
            yield f"{at}/{escape(key)}", False
            yield from _containers(value, f"{at}/{escape(key)}")
    elif isinstance(node, list):
        for i, value in enumerate(node):
            yield f"{at}/{i}", True
            yield from _containers(value, f"{at}/{i}")


def _outcome(result: dict[str, Json]) -> str:
    if "error" in result:
        return "error " + " ".join(
            f"{e['code']} {e['pointer']} {e['reason']}" for e in result["error"]["errors"]
        )
    result = copy.deepcopy(result)
    result["meta"].pop("input_hash", None)
    return json.dumps(result, sort_keys=True)


def _first_difference(a: str, b: str) -> str:
    """The pointers (at most three) where two `_outcome` texts of value results differ."""
    left, right = dict(leaves(json.loads(a))), dict(leaves(json.loads(b)))
    absent = object()
    pointers = sorted(
        p for p in left.keys() | right.keys() if left.get(p, absent) != right.get(p, absent)
    )
    return ", ".join(f"`{p}`" for p in pointers[:3]) + (" and more" if len(pointers) > 3 else "")


def probe_nulls(root: Path, run: Runner) -> dict[tuple[str, str], tuple[str, str]]:
    """(method, path) -> (finding, witness file): `null` against absence, first witness only."""
    found: dict[tuple[str, str], tuple[str, str]] = {}
    for path in golden_files(root):
        case = load_case(path)
        method, data = str(case["method"]), case["input"]
        if "expect_error" in case:
            continue
        for pointer, element in _containers(data):
            key = (method, normalise(pointer))
            if key in found:
                continue
            as_null = _outcome(run(method, json.dumps(_edited(data, pointer, remove=False))))
            if element:
                finding = (
                    "element: null refused"
                    if as_null.startswith("error")
                    else "element: null accepted"
                )
            else:
                absent = _outcome(run(method, json.dumps(_edited(data, pointer, remove=True))))
                refused = (as_null.startswith("error"), absent.startswith("error"))
                if refused == (True, True):
                    finding = "required (null and absence refused)"
                elif refused == (True, False):
                    finding = "optional, refuses null"
                elif refused == (False, True):
                    finding = "null accepted where absence is refused"
                elif as_null == absent:
                    finding = "null equals absent"
                else:
                    finding = "null differs from absent at " + _first_difference(as_null, absent)
            found[key] = (finding, rel(root, path))
    return found


def defaults_seen(root: Path, run: Runner) -> dict[tuple[str, str], str]:
    """(method, path) -> witness file, for every pointer reported in `meta.defaults_applied`."""
    seen: dict[tuple[str, str], str] = {}
    for path in golden_files(root):
        case = load_case(path)
        result = run(str(case["method"]), json.dumps(case["input"]))
        for d in [] if "error" in result else result["meta"].get("defaults_applied", []):
            seen.setdefault((str(case["method"]), normalise(d["pointer"])), rel(root, path))
    return seen


# ---------------------------------------------------------------------------------------------
# Inventory


def _table(header: list[str], rows: list[list[str]]) -> list[str]:
    lines = ["| " + " | ".join(header) + " |", "|" + " --- |" * len(header)]
    return lines + ["| " + " | ".join(r) + " |" for r in rows]


def _yes(flag: bool) -> str:
    return "yes" if flag else "no"


def _code(text: str) -> str:
    return f"`{text}`" if text else ""


def render_inventory(
    schemas: dict[str, dict[str, Json]],
    probe: dict[tuple[str, str], tuple[str, str]],
    defaults: dict[tuple[str, str], str],
) -> str:
    fields = {m: input_fields(s["input"]) for m, s in schemas.items()}
    lines = [
        "# SPEC-0014 inventory of the input contracts",
        "",
        "Generated by `scripts/contract_window.py inventory` from the current snapshots of",
        "`schemas/` and the golden cases on `main`. Do not edit by hand.",
        "",
        "## R30 versioning table, derived from the schemas",
        "",
        f"Decimal pattern published today: `{DECIMAL_NOW}`. G7 (R7): `{G7}`. Every input with a",
        "decimal field therefore changes. An input also changes when a property that is not",
        "required refuses `null` (R6) or a `default` keyword holds `null` (R6, R27). An output",
        "changes when it holds diagnostic codes (R18) or is the statements output (R21 to R26).",
        "",
    ]
    rows, differs = [], []
    for method, s in schemas.items():
        own = fields[method]
        decimals = [f for f in own if f.decimal]
        refusing = [f for f in own if not f.required and not f.nullable]
        null_defaults = [f for f in own if f.default == "null"]
        input_change = bool(decimals or refusing or null_defaults)
        reasons = output_changes(method, s["output"])
        spec = SPEC_R30.get(method)
        same = spec is not None and (spec[0], spec[2], spec[3]) == (
            s["version"],
            input_change,
            bool(reasons),
        )
        if not same:
            differs.append(method)
        rows.append(
            [
                _code(method),
                s["version"],
                str(len(decimals)),
                str(len(refusing)),
                str(len(null_defaults)),
                "yes" if input_change else "no",
                "; ".join(reasons) or "no",
                f"{spec[0]} -> {spec[1]}, input {_yes(spec[2])}, output {_yes(spec[3])}"
                if spec
                else "missing",
                "confirmed" if same else "differs",
            ]
        )
    lines += _table(
        [
            "Method",
            "Current version",
            "Decimal fields",
            "Optional, refusing null",
            "`default: null`",
            "Input changes",
            "Output changes",
            "Spec R30",
            "Result",
        ],
        rows,
    )
    changed_in = sum(r[5] == "yes" for r in rows)
    changed_out = sum(r[6] != "no" for r in rows)
    lines += [
        "",
        f"Derived: {len(rows)} methods; {changed_in} change their input schema, "
        f"{changed_out} their output schema, "
        f"{sum(r[5] == 'no' and r[6] == 'no' for r in rows)} neither. "
        + (
            "Every row confirms the spec."
            if not differs
            else f"Rows that differ: {', '.join(differs)}."
        ),
        "",
    ]
    lines += _amounts_section(fields)
    lines += _null_section(fields, probe)
    lines += _defaults_section(fields, defaults)
    lines += ["## Decimal fields of every method", ""]
    for method, own in fields.items():
        decimals = [f for f in own if f.decimal]
        lines += [f"### `{method}`", ""]
        if not decimals:
            lines += ["No decimal field.", ""]
            continue
        lines += _table(
            ["Path", "Declared in", "Unit", "Required", "Admits null", "Default"],
            [
                [
                    _code(str(f.decimal)),
                    _code(f"{f.owner}.{f.name}"),
                    " ".join(unit_of(f.description))
                    if unit_of(f.description)[0] != "amount"
                    else "amount",
                    "yes" if f.required else "no",
                    "yes" if f.nullable or f.items_nullable else "no",
                    _code(f.default or ""),
                ]
                for f in decimals
            ],
        )
        lines.append("")
    return "\n".join(lines).rstrip() + "\n"


def _amounts_section(fields: dict[str, list[Field]]) -> list[str]:
    units = [(m, f, unit_of(f.description)) for m, own in fields.items() for f in own if f.decimal]
    amounts = [(m, f) for m, f, u in units if u[0] == "amount"]
    uncertain = [(m, f, u) for m, f, u in units if u[0] == "uncertain"]
    # A declaration is a field of one Rust type: same `$defs` name, field and description.
    # Types of the same name in different modules stay apart when their descriptions differ.
    declarations: dict[tuple[str, str], set[str]] = {}
    for method, f in amounts:
        declarations.setdefault((f"{f.owner}.{f.name}", f.description), set()).add(method)
    lines = [
        "## Candidate amount fields (R29, decision 20)",
        "",
        "Classified from the unit stated in each decimal field's description: `amount` when it",
        'says "currency units" and states no other unit; `not an amount` for a rate (decimal',
        "fraction), a dimensionless beta or exposure, a multiple, a debt-to-equity ratio or a",
        "number of periods; `uncertain` otherwise. The mark of PR 2 goes on the declaration, so",
        "the review is a review of the declarations.",
        "",
        f"Decimal leaves: {len(units)}. Amount leaves (paths over all methods): {len(amounts)}, "
        f"from {len(declarations)} declarations. Not an amount: "
        f"{sum(u[0] == 'not an amount' for _, _, u in units)}. Uncertain: {len(uncertain)}.",
        "",
        "### Uncertain decimal fields, for the maintainer",
        "",
    ]
    lines += _table(
        ["Method", "Path", "Declared in", "Why", "Description"],
        [
            [
                _code(m),
                _code(str(f.decimal)),
                _code(f"{f.owner}.{f.name}"),
                u[1],
                f.description or "(none)",
            ]
            for m, f, u in uncertain
        ],
    )
    lines += ["", "### Amount declarations", ""]
    lines += _table(
        ["Declared in", "Methods", "Description"],
        [
            [_code(d), ", ".join(_code(m) for m in sorted(methods)), description]
            for (d, description), methods in sorted(declarations.items())
        ],
    )
    return [*lines, ""]


def _null_section(
    fields: dict[str, list[Field]], probe: dict[tuple[str, str], tuple[str, str]]
) -> list[str]:
    static = []
    for method, own in fields.items():
        for f in own:
            if f.items_nullable:
                static.append(
                    [
                        _code(method),
                        _code(f.path + "/*"),
                        "array element admits null",
                        f.description,
                    ]
                )
            if f.required and f.nullable:
                static.append(
                    [_code(method), _code(f.path), "required and admits null", f.description]
                )
            if f.nullable and f.default not in (None, "null"):
                static.append(
                    [
                        _code(method),
                        _code(f.path),
                        f"admits null, default {f.default}",
                        f.description,
                    ]
                )
            words = re.sub(
                r"(absent or null|null or absent)[^.;]*not given|null[^.;]*means? \"?not given",
                "",
                f.description.replace("`", ""),
                flags=re.I,
            )
            words = re.sub(r"absent or null: (no |none|the )", "", words, flags=re.I)
            if re.search(r"\bnull\b", words, re.I) and not f.items_nullable:
                static.append(
                    [
                        _code(method),
                        _code(f.path),
                        "description gives null a meaning",
                        f.description,
                    ]
                )
    counts = Counter(v[0].split(" at ")[0] for v in probe.values())
    notable = sorted(
        (k, v)
        for k, v in probe.items()
        if v[0] not in ("null equals absent", "required (null and absence refused)")
    )
    lines = [
        '## Fields where `null` may mean something other than "not given"',
        "",
        "From the schemas: array elements that admit `null`, required properties that admit",
        "`null`, nullable properties with a non-null `default`, and descriptions that give `null`",
        'a meaning other than "not given" ("Absent or null: not given" and its variants are',
        "read as not given).",
        "",
    ]
    # One row per method, path and finding: a path shared by several variants appears once.
    static = list({tuple(row[:3]): row for row in static}.values())
    lines += _table(["Method", "Path", "Finding", "Description"], static) if static else ["None."]
    lines += [
        "",
        "From the engine: for the first value case of `tests/golden/` holding each member, the",
        "member set to `null` and the member removed, results compared without",
        "`meta.input_hash`; for each array element, the element set to `null`. Paths probed: "
        + ", ".join(f"{k} {v}" for k, v in sorted(counts.items()))
        + ".",
        "",
        'Every finding other than "null equals absent" and "required":',
        "",
    ]
    lines += _table(
        ["Method", "Path", "Finding", "Witness"],
        [[_code(m), _code(p), finding, _code(w)] for (m, p), (finding, w) in notable],
    )
    return [*lines, ""]


def _defaults_section(
    fields: dict[str, list[Field]], defaults: dict[tuple[str, str], str]
) -> list[str]:
    null_defaults = [(m, f) for m, own in fields.items() for f in own if f.default == "null"]
    refusing = [
        (m, f) for m, own in fields.items() for f in own if not f.required and not f.nullable
    ]
    by_path = {(m, f.path): f for m, own in fields.items() for f in own}
    missing = sorted(
        (m, p, w)
        for (m, p), w in defaults.items()
        if (m, p) in by_path and by_path[(m, p)].default in (None, "null")
    )
    unknown = sorted((m, p, w) for (m, p), w in defaults.items() if (m, p) not in by_path)
    documented = [
        (m, f)
        for m, own in fields.items()
        for f in own
        if "Default:" in f.description and f.default is None
    ]
    lines = [
        "## Properties not required that refuse `null` (R6)",
        "",
        f"{len(refusing)} properties.",
        "",
    ]
    lines += _table(
        ["Method", "Path", "Default"],
        [[_code(m), _code(f.path), _code(f.default or "")] for m, f in refusing],
    )
    lines += [
        "",
        "## `default` keywords holding `null` (R6, R27)",
        "",
        f"{len(null_defaults)} properties.",
        "",
    ]
    lines += _table(["Method", "Path"], [[_code(m), _code(f.path)] for m, f in null_defaults])
    lines += [
        "",
        "## Defaults applied without a real `default` keyword (R6)",
        "",
        "Pointers reported in `meta.defaults_applied` by the golden cases whose property has no",
        "`default` keyword, or `default: null`.",
        "",
    ]
    lines += _table(
        ["Method", "Path", "Witness"], [[_code(m), _code(p), _code(w)] for m, p, w in missing]
    )
    if unknown:
        lines += ["", "Reported pointers with no property in the schema:", ""]
        lines += [f"- `{m}` `{p}` (`{w}`)" for m, p, w in unknown]
    lines += [
        "",
        "## Descriptions stating a default without a `default` keyword (R6)",
        "",
        f"{len(documented)} properties.",
        "",
    ]
    lines += _table(
        ["Method", "Path", "Description"],
        [[_code(m), _code(f.path), f.description] for m, f in documented],
    )
    return [*lines, ""]


# ---------------------------------------------------------------------------------------------
# Commands


def write(root: Path, name: str, text: str) -> None:
    target = root / OUT / name
    target.write_text(text, encoding="utf-8")
    print(f"wrote {rel(root, target)}")


SPEC = Path("specs/0014-contract-window/spec.md")


def version_table(spec_text: str) -> dict[str, tuple[str, str]]:
    """``{method: (now, next)}`` from the version table of R30, the envelope under
    ``"envelope"``."""
    table: dict[str, tuple[str, str]] = {}
    for line in spec_text.splitlines():
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) != 5 or not cells[1].isdigit() or not cells[2].isdigit():
            continue
        names = re.findall(r"`([a-z_]+\.[a-z_]+)`", cells[0])
        if cells[0] == "Envelope":
            names = ["envelope"]
        for name in names:
            table[name] = (cells[1], cells[2])
    return table


def version_findings(
    table: dict[str, tuple[str, str]], before: dict[str, Json], after: dict[str, Json]
) -> list[str]:
    """Differences between the versions of ``after`` (an index of ``schemas/``) and R30, with
    ``before`` the index the window started from (AC21): one new version for each method of the
    table that moves, none for the others, the envelope 1 to 2 and the code catalogue at 1."""
    found: list[str] = []
    methods_before: dict[str, Json] = before["methods"]  # type: ignore[assignment]
    methods_after: dict[str, Json] = after["methods"]  # type: ignore[assignment]
    for method in sorted(set(methods_before) | set(methods_after)):
        old = methods_before.get(method, {}).get("current")  # type: ignore[union-attr]
        new = methods_after.get(method, {}).get("current")  # type: ignore[union-attr]
        if method not in table:
            if old != new:
                found.append(f"{method}: {old} -> {new}, not in the table of R30")
            continue
        now, next_ = table[method]
        if old != now:
            found.append(f"{method}: the window starts from {old}, the table says {now}")
        if new != next_:
            found.append(f"{method}: version {new}, the table says {next_}")
        added = set(methods_after.get(method, {}).get("versions", {})) - set(  # type: ignore[union-attr]
            methods_before.get(method, {}).get("versions", {})  # type: ignore[union-attr]
        )
        if len(added) != (0 if now == next_ else 1):
            found.append(f"{method}: new versions {sorted(added)}")
    for name, want in (("envelope", table.get("envelope", ("1", "2"))[1]), ("codes", "1")):
        got = after[name]["current"]  # type: ignore[index]
        if got != want:
            found.append(f"{name}: version {got}, expected {want}")
    return found


def window_findings(table: dict[str, tuple[str, str]], index: dict[str, Json]) -> list[str]:
    """What the window left in the schema history that must hold for good (AC21, gate).

    Every method of the table of R30 keeps the snapshots of its version before and after the
    window, and is at its version after the window or a later one; the envelope likewise. Unlike
    `versions`, this needs no earlier commit and stays true after later version bumps."""
    found: list[str] = []
    entries: dict[str, Json] = dict(index["methods"])  # type: ignore[arg-type]
    entries["envelope"] = index["envelope"]
    for name, (now, next_) in sorted(table.items()):
        entry = entries.get(name)
        if not isinstance(entry, dict):
            found.append(f"{name}: in the table of R30, not in the schema history")
            continue
        known = set(entry["versions"])  # type: ignore[arg-type]
        missing = sorted({now, next_} - known)
        if missing:
            found.append(f"{name}: no snapshot of version {', '.join(missing)}")
        if int(str(entry["current"])) < int(next_):
            found.append(f"{name}: version {entry['current']}, below {next_} of the window")
    return found


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument(
        "command",
        choices=["inventory", "golden", "values", "compare", "versions", "window", "restate"],
    )
    parser.add_argument("files", nargs="*", type=Path, help="golden files for `restate`")
    parser.add_argument("--base", default="origin/main", help="ref the window starts from")
    parser.add_argument("--root", type=Path, default=ROOT)
    args = parser.parse_args(argv)
    root: Path = args.root
    if args.command == "inventory":
        run = engine()
        schemas = current_schemas(root)
        write(
            root,
            "inventory.md",
            render_inventory(schemas, probe_nulls(root, run), defaults_seen(root, run)),
        )
    elif args.command == "golden":
        impact = golden_impact(root, current_schemas(root))
        write(root, "golden-impact.json", dump(impact))
        write(root, "golden-impact.md", render_golden(impact))
    elif args.command == "window":
        index = schema_history(root)
        table = version_table((root / SPEC).read_text(encoding="utf-8"))
        found = window_findings(table, index)
        for line in found:
            print(line)
        if found:
            return 1
        print(f"contract window held: {len(table)} entries of R30 at or above their version")
    elif args.command == "versions":
        before = base_schema_history(root, args.base)
        after = schema_history(root)
        table = version_table((root / SPEC).read_text(encoding="utf-8"))
        found = version_findings(table, before, after)
        for line in found:
            print(line)
        if found:
            print(f"{len(found)} differences from the version table of R30")
            return 1
        print(f"versions as R30: {len(table) - 1} methods in the table, envelope 2, codes 1")
    elif args.command == "restate":
        for path in args.files:
            case, restated = restate_case(load_case(path))
            if restated.undated:
                print(f"{path}: amounts with no year to date them: {restated.undated}")
                return 1
            path.write_text(dump_case(case), encoding="utf-8", newline="\n")
            print(f"{path}: {len(restated.entries)} adjustment entries")
    elif args.command == "values":
        write(root, "values-before.json", dump(collect_values(root)))
    else:
        before = json.loads((root / OUT / "values-before.json").read_text(encoding="utf-8"))
        before = restated_before(root, args.base, before)
        after = collect_values(root)
        for old, new in REPLACED.items():
            if before["files"].pop(old, None) is not None and after["files"].pop(new, None):
                print(f"replaced: {old} -> {new}")
        new = added_on_branch(root, args.base) - set(REPLACED.values())
        for name in sorted(new & set(after["files"])):
            print(f"new on this branch, no earlier value: {name}")
            after["files"].pop(name)
        found = []
        p21, lines = p21_pairs(differences(before, after))
        for name, count in p21.items():
            print(f"authorised (decision P21): {name}: {count} outputs of the block of R26")
        for line in lines:
            name = line.split(":", 1)[0]
            decision, lines = AUTHORISED.get(name, ("", set()))
            if line in lines:
                print(f"authorised ({decision}): {line}")
            else:
                found.append(line)
        for line in found:
            print(line)
        leaves_ = sum(len(f.get("value", {})) for f in after["files"].values())
        if found:
            print(f"{len(found)} differences from values-before.json")
            return 1
        print(
            f"decision P21: {sum(p21.values())} outputs in {len(p21)} files moved from "
            "not_applicable to missing_input"
        )
        print(f"identical: {len(after['files'])} golden files, {leaves_} decimal leaves of value")
    return 0


if __name__ == "__main__":
    sys.exit(main())
