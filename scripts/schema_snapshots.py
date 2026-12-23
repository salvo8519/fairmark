"""Versioned JSON Schema snapshots of every method input and output: Fairmark's migrations.

Layout (ADR 0009, ADR 0014 G8, ADR 0020):

    schemas/<method>/history.json      the method's history: current version, files, hashes,
                                       release of every version
    schemas/<method>/v<N>.json         the input schema of version N of <method>
    schemas/<method>/v<N>.output.json  the output schema (the result `value`) of version N
    schemas/envelope/history.json      the history of the result envelope
    schemas/envelope/v<N>.json         the result envelope of envelope version N (SPEC-0012):
                                       `{method, value, explain, diagnostics, meta}`, `value`
                                       described by the output snapshot of each method
    schemas/codes/history.json         the history of the catalogue of codes
    schemas/codes/v<N>.json            the catalogue of error and warning codes, version N
                                       (SPEC-0014 R18): the enum of every code of each kind

The schema history is the assembled view of every `history.json` (ADR 0020 decision 2):
`schema_history()` returns it in the format `schemas/index.json` had (`format: 1`, the
standalone snapshots at the top level, the methods under `methods`), and it is the only reader
of the manifests. `schemas/index.json` is no longer committed; it is read only from a tag
published before ADR 0020. The history is published as `schema-history.json` with the
documentation and with each release (`--export-history`).

Rules, the same for inputs and outputs:
- the schemas of the current version are regenerated from the engine; files of earlier
  versions are never rewritten or deleted;
- a version present on the base branch may change only additively; a breaking change
  requires a new method version, hence new files;
- the current version of a method never goes back to an earlier number;
- a method is never withdrawn silently: removing one is a breaking change;
- a new version is recorded as `introduced_in: "unreleased"`; `scripts/version.py bump`
  stamps it with the release that publishes it.

    python scripts/schema_snapshots.py                       # write current snapshots and history
    python scripts/schema_snapshots.py --check               # fail if anything is stale
    python scripts/schema_snapshots.py --stamp-release X.Y.Z # used by scripts/version.py bump
    python scripts/schema_snapshots.py --export-history FILE # the assembled history, published;
        add --released-only X.Y.Z for the release: fail unless every version was introduced
        by a release up to X.Y.Z
    python scripts/schema_snapshots.py --diff-against <dir>  # compare with the base branch's
        schemas/ directory: exit 3 on a breaking change, 4 if the history was rewritten
        (an earlier version changed or disappeared, a history record was altered, a current
        version went backwards), 0 otherwise

Breaking for an input: a field removed, a new required field, a changed constraint keyword
(type, const, default, format, reference, bounds, lengths, additionalProperties; see
CONSTRAINT_KEYS), a value removed from an enumeration, all of these also inside `$defs`,
`items`, `anyOf` and `oneOf`; a method removed (methods are deprecated, never removed).
Additive for an input: a new optional field, a value added to an enumeration (`enum`, or
`oneOf` of `const` as schemars generates documented enums), a new member of a `oneOf` whose
members are objects tagged by the same `const` property (an input choice such as the adjustment
`kind`: compared as an enumeration of its tags; a member removed or retagged is breaking, a
member kept is compared field by field; SPEC-0005 R34), a new method or version,
documentation.

Breaking for an output: a field removed or renamed, a field retyped (any change of a
constraint keyword, which includes becoming nullable: `null` added to `type` or an `anyOf`
with `null`), a field that was always present and may now be absent (no longer `required`), a
value removed from an enumeration; also inside `$defs`, `items`, `anyOf` and `oneOf`.
The envelope snapshot follows the rules of an output, against the envelope version; it is
recorded in the history under `envelope`.

The catalogue snapshot (`codes`, recorded in the history under `codes`) has its own version,
`codes::CODES_SCHEMA_VERSION` of the core (SPEC-0014 decision 3). While a version is
unreleased it follows the rules of an output (a code may be added, never removed); once
released it never changes: a new code needs the next version, and `--check`, the write and
`--diff-against` refuse a released catalogue snapshot that changed.

Additive for an output: a new field (required or not), a value added to an enumeration
(maintainer decision of 2026-11-09, ADR 0014 G8: clients accept enumeration values they do
not know), documentation. The output snapshot of a version is recorded in the history as
`output_file` and `output_sha256`; versions published before output snapshots existed have
none.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
from collections.abc import Callable, Mapping
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from _common import ROOT, is_release, release_key

SCHEMAS = ROOT / "schemas"
# The manifest of one method or standalone snapshot: schemas/<id>/history.json (ADR 0020).
HISTORY = "history.json"
# The single history file of the layout before ADR 0020, still read from earlier tags.
LEGACY_INDEX = "index.json"
FORMAT = 1
MANIFEST_KEYS = {"format", "current", "versions"}
UNRELEASED = "unreleased"

# Keywords whose change alters what a consumer may send. Documentation keywords (title,
# description, examples) are deliberately absent. Any change to one of these is treated as
# breaking, including some that only widen (a lower `minimum`, `additionalProperties` relaxed):
# conservative on purpose, the cost is a version bump, never a silent incompatibility.
CONSTRAINT_KEYS = (
    "type",
    "enum",
    "const",
    "default",
    "format",
    "$ref",
    "pattern",
    "additionalProperties",
    "minimum",
    "maximum",
    "exclusiveMinimum",
    "exclusiveMaximum",
    "multipleOf",
    "minItems",
    "maxItems",
    "minLength",
    "maxLength",
    # Fields holding another method's input or output (`analysis.goal_seek`): changing the
    # method they name changes how a client decodes them.
    "x-fairmark-input-of",
    "x-fairmark-output-of",
)
SUBSCHEMA_LISTS = ("anyOf", "oneOf", "allOf")


def snapshot(method: str, version: str, schema: dict[str, Any]) -> dict[str, Any]:
    """The schema as stored: a stable identifier and the method version, then the schema."""
    return {
        "$id": f"urn:fairmark:schema:{method}:v{version}",
        "x-fairmark-method": method,
        "x-fairmark-method-version": version,
        **schema,
    }


def output_snapshot(method: str, version: str, schema: dict[str, Any]) -> dict[str, Any]:
    """The output schema as stored, identified like the input schema with an `:output` suffix."""
    return {
        "$id": f"urn:fairmark:schema:{method}:v{version}:output",
        "x-fairmark-method": method,
        "x-fairmark-method-version": version,
        **schema,
    }


ENVELOPE = "envelope"
# The method whose result schema gives the envelope: any method does, `value` is replaced.
ENVELOPE_SOURCE = "tvm.npv"


def refs(node: Any) -> set[str]:
    """Names of the `$defs` a (sub)schema refers to."""
    found: set[str] = set()
    if isinstance(node, dict):
        ref = node.get("$ref")
        if isinstance(ref, str) and ref.startswith("#/$defs/"):
            found.add(ref.removeprefix("#/$defs/"))
        for value in node.values():
            found |= refs(value)
    elif isinstance(node, list):
        for value in node:
            found |= refs(value)
    return found


def envelope_snapshot(result: dict[str, Any]) -> tuple[str, dict[str, Any]]:
    """(envelope version, snapshot): a method's result schema with `value` replaced by an
    object described by the method's output snapshot, and the definitions only `value` used
    dropped; the error document of `x-fairmark-error` is kept."""
    version = str(result["x-fairmark-envelope-version"])
    schema = json.loads(json.dumps(result))
    schema["properties"]["value"] = {
        "type": "object",
        "description": "The method's output, described by schemas/<method>/v<N>.output.json "
        "for the method and version named by `method` and `meta.method_version`.",
    }
    defs = schema.get("$defs", {})
    keep: set[str] = set()
    todo = refs({k: v for k, v in schema.items() if k != "$defs"})
    # The error document a client validates against, named at the root (ADR 0014 G5).
    error = schema.get("x-fairmark-error")
    if isinstance(error, str) and error.startswith("#/$defs/"):
        todo.add(error.removeprefix("#/$defs/"))
    while todo:
        name = todo.pop()
        if name in keep or name not in defs:
            continue
        keep.add(name)
        todo |= refs(defs[name])
    schema["$defs"] = {k: v for k, v in defs.items() if k in keep}
    schema.pop("title", None)
    return version, {"$id": f"urn:fairmark:schema:{ENVELOPE}:v{version}", **schema}


def current_envelope() -> tuple[str, str]:
    """(envelope version, snapshot text) for the engine as built."""
    import fairmark as fm

    version, schema = envelope_snapshot(fm.result_schema(ENVELOPE_SOURCE))
    return version, dump(schema)


CODES = "codes"


def current_codes() -> tuple[str, str]:
    """(catalogue version, snapshot text) for the engine as built."""
    from fairmark import _engine

    schema = json.loads(_engine.codes_schema())
    version = str(schema["x-fairmark-codes-version"])
    return version, dump({"$id": f"urn:fairmark:schema:{CODES}:v{version}", **schema})


@dataclass(frozen=True)
class Standalone:
    """A snapshot with a version of its own, outside the methods: the envelope, the catalogue.

    `frozen_when_released`: a released version never changes, not even additively (the
    catalogue); otherwise the current version may change additively (the envelope, G8).
    """

    name: str
    build: Callable[[], tuple[str, str]]
    frozen_when_released: bool

    def file(self, version: str) -> str:
        return f"{self.name}/v{version}.json"


# `build` looks the function up at call time, so that tests can replace it.
STANDALONE = (
    Standalone(ENVELOPE, lambda: current_envelope(), frozen_when_released=False),
    Standalone(CODES, lambda: current_codes(), frozen_when_released=True),
)


def current_standalone() -> dict[str, tuple[str, str]]:
    """name -> (version, snapshot text) of every standalone snapshot, for the engine as built."""
    return {item.name: item.build() for item in STANDALONE}


def released(record: Mapping[str, Any] | None) -> bool:
    """Whether a version record names the release that introduced it: a release version
    (`is_release` of `_common.py`), never `unreleased`, an empty or a malformed value."""
    stamped = None if record is None else record.get("introduced_in")
    return isinstance(stamped, str) and is_release(stamped)


def output_file(method: str, version: str) -> str:
    return f"{method}/v{version}.output.json"


def dump(data: dict[str, Any]) -> str:
    return json.dumps(data, indent=2, ensure_ascii=False, sort_keys=True) + "\n"


def sha256(text: str) -> str:
    return hashlib.sha256(text.encode()).hexdigest()


def current() -> dict[str, tuple[str, str, str]]:
    """method id -> (version, input file text, output file text) for the engine as built."""
    import fairmark as fm  # imported here: --stamp-release must work without the built engine

    out = {}
    for m in fm.methods():
        version = str(m["version"])
        out[m["id"]] = (
            version,
            dump(snapshot(m["id"], version, fm.input_schema(m["id"]))),
            dump(output_snapshot(m["id"], version, fm.output_schema(m["id"]))),
        )
    return out


def empty_history() -> dict[str, Any]:
    return {"format": FORMAT, "methods": {}}


def has_history(schemas: Path) -> bool:
    """Whether `schemas` holds a schema history: manifests, or the single file of a tag
    published before ADR 0020."""
    return any(schemas.glob(f"*/{HISTORY}")) or (schemas / LEGACY_INDEX).exists()


def schema_history(schemas: Path | None = None) -> dict[str, Any]:
    """The schema history of the `schemas/` directory given (this checkout's by default).

    Assembled from every `<id>/history.json` (ADR 0020 decision 2) in the format of the
    single history file it replaces: `format: 1`, the standalone snapshots (`envelope`,
    `codes`) at the top level, the methods under `methods`. The folder names the method; a
    method id always has a dot (ADR 0009), so it is never taken for a standalone snapshot.

    A directory without any manifest is a tag published before ADR 0020: its
    `index.json` is read instead, the only reader of that layout. With neither, the history is
    empty. Every Python reader of the history calls this function.
    """
    schemas = SCHEMAS if schemas is None else schemas
    manifests = sorted(schemas.glob(f"*/{HISTORY}"))
    if not manifests:
        legacy = schemas / LEGACY_INDEX
        if legacy.exists():
            data: dict[str, Any] = json.loads(legacy.read_text(encoding="utf-8"))
            return data
        return empty_history()
    standalone = {item.name for item in STANDALONE}
    history = empty_history()
    for path in manifests:
        manifest = json.loads(path.read_text(encoding="utf-8"))
        if manifest.get("format") != FORMAT or set(manifest) != MANIFEST_KEYS:
            raise SystemExit(
                f"{path}: not a schema history manifest (format {FORMAT}, keys "
                f"{', '.join(sorted(MANIFEST_KEYS))})"
            )
        name = path.parent.name
        if name not in standalone and "." not in name:
            raise SystemExit(
                f"{path}: schemas/{name}/ is neither a method (a method id has a dot, ADR 0009) "
                f"nor one of {', '.join(sorted(standalone))}"
            )
        entry = {key: value for key, value in manifest.items() if key != "format"}
        if name in standalone:
            history[name] = entry
        else:
            history["methods"][name] = entry
    return history


def manifests(history: Mapping[str, Any]) -> dict[str, dict[str, Any]]:
    """id -> manifest (`schemas/<id>/history.json`): the history split per method and per
    standalone snapshot, each entry as the history holds it, with its format."""
    entries = {item.name: history[item.name] for item in STANDALONE if item.name in history}
    entries.update(history.get("methods", {}))
    return {name: {"format": FORMAT, **entry} for name, entry in entries.items()}


def write_history(history: Mapping[str, Any], schemas: Path | None = None) -> None:
    """Write the manifests of `history` whose text changes, and nothing else.

    The single history file of the layout before ADR 0020 is deleted once the manifests hold
    the history: this is the migration, and the merge of a branch that still has the file.
    """
    schemas = SCHEMAS if schemas is None else schemas
    for name, manifest in manifests(history).items():
        path = schemas / name / HISTORY
        write_if_changed(path, dump_index(manifest))
    (schemas / LEGACY_INDEX).unlink(missing_ok=True)


def build_history(
    schemas: dict[str, tuple[str, str, str]],
    history: Mapping[str, Any],
    standalone: Mapping[str, tuple[str, str]] | None = None,
) -> dict[str, Any]:
    """The history `history` updated with the current snapshots of the engine (a copy)."""
    index: dict[str, Any] = json.loads(json.dumps(history))
    for item in STANDALONE:
        if standalone is None or item.name not in standalone:
            continue
        version, text = standalone[item.name]
        entry = index.setdefault(item.name, {"versions": {}})
        entry["current"] = version
        record = entry["versions"].get(version, {"introduced_in": UNRELEASED})
        record["file"] = item.file(version)
        record["sha256"] = sha256(text)
        entry["versions"][version] = record
    methods: dict[str, Any] = index.setdefault("methods", {})
    for method, (version, text, output_text) in schemas.items():
        entry = methods.setdefault(method, {"versions": {}})
        entry["current"] = version
        record = entry["versions"].get(version, {"introduced_in": UNRELEASED})
        record["file"] = f"{method}/v{version}.json"
        record["sha256"] = sha256(text)
        record["output_file"] = output_file(method, version)
        record["output_sha256"] = sha256(output_text)
        entry["versions"][version] = record
    index["format"] = FORMAT
    index["methods"] = dict(sorted(methods.items()))
    return index


def dump_index(index: Mapping[str, Any]) -> str:
    """Text of the history or of a manifest: keys sorted, version keys in numeric order (v10
    after v9, not after v1).

    `sort_keys` would put "10" before "9", so the ordering is built explicitly.
    """

    def ordered(value: Any, numeric: bool = False) -> Any:
        if not isinstance(value, dict):
            return value
        key = (lambda kv: int(kv[0])) if numeric else (lambda kv: kv[0])
        return {k: ordered(v, numeric=(k == "versions")) for k, v in sorted(value.items(), key=key)}

    return json.dumps(ordered(dict(index)), indent=2, ensure_ascii=False) + "\n"


# ---- classification of changes


def const_members(members: Any) -> dict[str, dict[str, Any]] | None:
    """`oneOf`/`anyOf` whose members are all `const` (a documented enum): value -> member."""
    if not isinstance(members, list) or not members:
        return None
    if not all(isinstance(m, dict) and "const" in m for m in members):
        return None
    return {json.dumps(m["const"]): m for m in members}


def tagged_members(members: Any) -> tuple[str, dict[str, dict[str, Any]]] | None:
    """`oneOf`/`anyOf` of objects tagged by one `const` property: (tag property, tag -> member).

    Each member has `properties.<tag>.const`, the same `<tag>` for every member, and the tags
    are distinct (an input choice such as the adjustment `kind`, SPEC-0005 R34). The first
    property carrying a `const` in every member is the tag; None when there is no such
    property or two members share a tag.
    """
    if not isinstance(members, list) or not members:
        return None
    if not all(isinstance(m, dict) and isinstance(m.get("properties"), dict) for m in members):
        return None
    first = members[0]["properties"]
    for name in sorted(first):
        if not all(
            isinstance(m["properties"].get(name), dict) and "const" in m["properties"][name]
            for m in members
        ):
            continue
        tags = {json.dumps(m["properties"][name]["const"]): m for m in members}
        return (name, tags) if len(tags) == len(members) else None
    return None


def classify(where: str, old: Any, new: Any, output: bool = False) -> list[str]:
    """Breaking differences between two (sub)schemas, recursively.

    For an input (`output=False`) a field that becomes required is breaking: a client that
    omitted it is refused. For an output (`output=True`) a field that stops being required is
    breaking instead: a client that read it may find it absent.
    """
    if not isinstance(old, dict) or not isinstance(new, dict):
        return [] if old == new else [f"{where}: changed"]
    breaking: list[str] = []
    o_props, n_props = old.get("properties", {}), new.get("properties", {})
    for field in sorted(o_props.keys() - n_props.keys()):
        breaking.append(f"{where}.{field}: field removed")
    o_req, n_req = set(old.get("required", [])), set(new.get("required", []))
    if output:
        for field in sorted((o_req - n_req) & n_props.keys()):
            breaking.append(f"{where}.{field}: may now be absent")
    else:
        for field in sorted(n_req - o_req):
            breaking.append(f"{where}.{field}: now required")
    for field in sorted(o_props.keys() & n_props.keys()):
        breaking += classify(f"{where}.{field}", o_props[field], n_props[field], output)
    for key in CONSTRAINT_KEYS:
        if old.get(key) != new.get(key):
            if key == "enum" and set(old.get("enum") or []) <= set(new.get("enum") or []):
                continue  # a widened enumeration accepts everything it accepted before
            breaking.append(f"{where}: '{key}' changed")
    if "items" in old or "items" in new:
        breaking += classify(f"{where}[]", old.get("items"), new.get("items"), output)
    for key in SUBSCHEMA_LISTS:
        a, b = old.get(key), new.get(key)
        if a is None and b is None:
            continue
        old_values, new_values = const_members(a), const_members(b)
        if old_values is not None and new_values is not None:
            for value in old_values.keys() - new_values.keys():
                breaking.append(f"{where}: value {value!r} removed")
            for value in old_values.keys() & new_values.keys():
                if old_values[value].get("type") != new_values[value].get("type"):
                    breaking.append(f"{where}: type of value {value!r} changed")
            continue
        old_tagged, new_tagged = tagged_members(a), tagged_members(b)
        if old_tagged is not None and new_tagged is not None and old_tagged[0] == new_tagged[0]:
            # An enumeration of tags: a member added is additive (releases.md), a member removed
            # or retagged is breaking, a member kept is compared field by field.
            old_tags, new_tags = old_tagged[1], new_tagged[1]
            for tag in sorted(old_tags.keys() - new_tags.keys()):
                breaking.append(f"{where}: member {json.loads(tag)!r} of '{key}' removed")
            for tag in sorted(old_tags.keys() & new_tags.keys()):
                label = f"{where}.{key}[{json.loads(tag)!r}]"
                breaking += classify(label, old_tags[tag], new_tags[tag], output)
            continue
        if not isinstance(a, list) or not isinstance(b, list) or len(a) != len(b):
            breaking.append(f"{where}: '{key}' changed")
            continue
        for i, (x, y) in enumerate(zip(a, b, strict=True)):
            breaking += classify(f"{where}.{key}[{i}]", x, y, output)
    o_defs, n_defs = old.get("$defs", {}), new.get("$defs", {})
    for name in sorted(o_defs):
        if name not in n_defs:
            breaking.append(f"{where}.$defs.{name}: definition removed")
        else:
            breaking += classify(f"{where}.$defs.{name}", o_defs[name], n_defs[name], output)
    return breaking


def report(title: str, lines: list[str]) -> None:
    print(title + ":\n  " + "\n  ".join(lines))


def diff_against(base: Path) -> int:
    """Compare the branch with the base branch's `schemas/` directory, on the assembled
    history of each side (ADR 0020 decision 4)."""
    schemas = current()
    if not has_history(base):
        return diff_against_flat(base, schemas)

    base_history = schema_history(base)
    head_history = schema_history(SCHEMAS)
    base_methods = base_history.get("methods", {})
    head_methods = head_history.get("methods", {})
    rewritten, breaking, removed = [], [], []
    for method, base_entry in base_methods.items():
        if method not in schemas:
            removed.append(method)
        head_entry = head_methods.get(method)
        if head_entry is None:
            rewritten.append(f"{method}: missing from the history (schemas/{method}/{HISTORY})")
            continue
        if int(head_entry["current"]) < int(base_entry["current"]):
            rewritten.append(
                f"{method}: current version went back from v{base_entry['current']} "
                f"to v{head_entry['current']}"
            )
        for version, record in base_entry.get("versions", {}).items():
            label = record["file"]
            head_record = head_entry.get("versions", {}).get(version)
            if head_record is None:
                rewritten.append(f"{label}: removed from the history")
                continue
            if head_record["file"] != record["file"]:
                rewritten.append(f"{label}: file name changed in the history")
            released, stamped = record["introduced_in"], head_record["introduced_in"]
            if stamped != released and (released != UNRELEASED or not is_release(stamped)):
                rewritten.append(f"{label}: introduced_in changed from {released} to {stamped}")
            is_current = method in schemas and schemas[method][0] == version
            files = [("file", "sha256", False)]
            if "output_file" in record:  # versions published before #265 have no output snapshot
                if head_record.get("output_file") != record["output_file"]:
                    # Reported; the input snapshot of the version is still checked below.
                    rewritten.append(f"{record['output_file']}: file name changed in the history")
                else:
                    files.append(("output_file", "output_sha256", True))
            for file_key, hash_key, is_output in files:
                name = record[file_key]
                old_file, new_file = base / name, SCHEMAS / name
                if not new_file.exists():
                    rewritten.append(f"{name}: removed")
                    continue
                if old_file.read_text(encoding="utf-8") == new_file.read_text(encoding="utf-8"):
                    if head_record.get(hash_key) != record[hash_key]:
                        rewritten.append(f"{name}: hash changed in the history")
                    continue
                if not is_current:
                    rewritten.append(f"{name}: an earlier version changed")
                    continue
                problems = classify(
                    f"{method} output" if is_output else method,
                    json.loads(old_file.read_text(encoding="utf-8")),
                    json.loads(new_file.read_text(encoding="utf-8")),
                    output=is_output,
                )
                breaking += [f"v{version} {p}" for p in problems]
    for item in STANDALONE:
        item_rewritten, item_breaking = diff_standalone(base, item, base_history, head_history)
        rewritten += item_rewritten
        breaking += item_breaking
    if rewritten:
        report("Schema history rewritten (published versions are immutable)", rewritten)
        return 4
    if removed:
        report(
            "Methods removed (an integration may depend on them: keep the method and mark it "
            "deprecated in its description instead)",
            removed,
        )
        return 3
    if breaking:
        report(
            "BREAKING changes to existing schema versions (bump the method version so that new "
            "schemas/<method>/v<N>.json and v<N>.output.json are created)",
            breaking,
        )
        return 3
    print("Schema changes are additive, new versions, or none.")
    return 0


def diff_standalone(
    base: Path,
    item: Standalone,
    base_history: Mapping[str, Any],
    head_history: Mapping[str, Any],
) -> tuple[list[str], list[str]]:
    """(history rewritten, breaking changes) of a standalone snapshot against the base."""
    name = item.name
    base_entry = base_history.get(name)
    if base_entry is None:
        return [], []
    head_entry = head_history.get(name)
    if head_entry is None:
        return [f"{name}: missing from the history (schemas/{name}/{HISTORY})"], []
    rewritten, breaking = [], []
    if int(head_entry["current"]) < int(base_entry["current"]):
        rewritten.append(f"{name}: current version went back")
    current_version = item.build()[0]
    for version, record in base_entry.get("versions", {}).items():
        file = record["file"]
        head_record = head_entry.get("versions", {}).get(version)
        if head_record is None or head_record["file"] != file:
            rewritten.append(f"{file}: removed from the history or renamed")
            continue
        was, stamped = record["introduced_in"], head_record["introduced_in"]
        if stamped != was and (was != UNRELEASED or not is_release(stamped)):
            rewritten.append(f"{file}: introduced_in changed from {was} to {stamped}")
        old_file, new_file = base / file, SCHEMAS / file
        if not new_file.exists():
            rewritten.append(f"{file}: removed")
            continue
        old_text, new_text = (f.read_text(encoding="utf-8") for f in (old_file, new_file))
        if old_text == new_text:
            if head_record.get("sha256") != record["sha256"]:
                rewritten.append(f"{file}: hash changed in the history")
            continue
        if version != current_version:
            rewritten.append(f"{file}: an earlier version changed")
            continue
        if item.frozen_when_released and released(record):
            rewritten.append(f"{file}: a released version changed (give it a new version)")
            continue
        problems = classify(name, json.loads(old_text), json.loads(new_text), output=True)
        breaking += [f"{name} v{version} {p}" for p in problems]
    return rewritten, breaking


def diff_against_flat(base: Path, schemas: dict[str, tuple[str, str, str]]) -> int:
    """Base branch still on the flat layout (schemas/<method>.json), before ADR 0009."""
    breaking = []
    for flat in sorted(base.glob("*.json")):
        method = flat.stem
        if method not in schemas:
            breaking.append(f"{method}: method removed")
            continue
        breaking += classify(
            method, json.loads(flat.read_text(encoding="utf-8")), json.loads(schemas[method][1])
        )
    if breaking:
        report("BREAKING schema changes", breaking)
        return 3
    print("Schema changes are additive or none (base used the flat layout).")
    return 0


# ---- check, write, stamp


def check() -> int:
    schemas = current()
    problems = []
    for method, (version, text, output_text) in schemas.items():
        path = SCHEMAS / method / f"v{version}.json"
        if not path.exists() or path.read_text(encoding="utf-8") != text:
            problems.append(f"{method} v{version}: snapshot missing or stale")
        path = SCHEMAS / output_file(method, version)
        if not path.exists() or path.read_text(encoding="utf-8") != output_text:
            problems.append(f"{method} v{version}: output snapshot missing or stale")
    standalone = current_standalone()
    history = schema_history(SCHEMAS)
    for item in STANDALONE:
        version, text = standalone[item.name]
        path = SCHEMAS / item.file(version)
        if not path.exists() or path.read_text(encoding="utf-8") != text:
            record = history.get(item.name, {}).get("versions", {}).get(version)
            if item.frozen_when_released and released(record):
                problems.append(
                    f"{item.name} v{version}: released and no longer current; give it a new version"
                )
            else:
                problems.append(f"{item.name} v{version}: snapshot missing or stale")
    for name, manifest in manifests(build_history(schemas, history, standalone)).items():
        path = SCHEMAS / name / HISTORY
        if not path.exists() or path.read_text(encoding="utf-8") != dump_index(manifest):
            problems.append(f"schemas/{name}/{HISTORY} is missing or stale")
    recorded = set()
    for manifest in manifests(history).values():
        for record in manifest.get("versions", {}).values():
            if record.get("introduced_in") != UNRELEASED and not released(record):
                problems.append(
                    f"{record['file']}: introduced_in {record.get('introduced_in')!r} is neither "
                    f"{UNRELEASED!r} nor a release version (X.Y.Z[-alpha|beta|rc.N])"
                )
            for file_key, hash_key in (("file", "sha256"), ("output_file", "output_sha256")):
                if file_key not in record:
                    continue
                recorded.add(record[file_key])
                path = SCHEMAS / record[file_key]
                if not path.exists():
                    problems.append(f"{record[file_key]}: recorded in the history but missing")
                elif sha256(path.read_text(encoding="utf-8")) != record.get(hash_key):
                    problems.append(f"{record[file_key]}: content does not match its recorded hash")
    for path in sorted(SCHEMAS.glob("*/v*.json")):
        rel = path.relative_to(SCHEMAS).as_posix()
        if rel not in recorded:
            problems.append(f"{rel}: not recorded in schemas/{path.parent.name}/{HISTORY}")
    for path in sorted(SCHEMAS.glob("*.json")):
        if path.name == LEGACY_INDEX:
            problems.append(
                f"{LEGACY_INDEX}: stray history file (the history is kept in "
                f"schemas/<id>/{HISTORY}, ADR 0020)"
            )
        else:
            problems.append(f"{path.name}: stray flat snapshot (use schemas/<method>/v<N>.json)")
    if problems:
        report("Schema snapshots are out of date", problems)
        print("Run: uv run just generate")
        return 1
    print(f"Schema snapshots up to date ({len(schemas)} methods, versioned).")
    return 0


def write_if_changed(path: Path, text: str) -> None:
    """Write `text` with LF line endings unless the file already holds it.

    The comparison reads the file with universal newlines, so a checkout with CRLF line endings
    (Git for Windows with `core.autocrlf`) is not rewritten when nothing changed: generating
    the schemas touches only the files of the methods whose contract changed.
    """
    if path.exists() and path.read_text(encoding="utf-8") == text:
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")


def write() -> int:
    schemas = current()
    history = schema_history(SCHEMAS)
    old_methods = history.get("methods", {})
    refused = []
    for method, (version, text, output_text) in schemas.items():
        entry = old_methods.get(method)
        record = (entry or {}).get("versions", {}).get(version)
        if entry and int(version) < int(entry["current"]):
            refused.append(f"{method}: current version would go back to v{version}")
        elif (
            entry
            and record
            and entry["current"] != version
            and (
                record["sha256"] != sha256(text)
                or record.get("output_sha256", sha256(output_text)) != sha256(output_text)
            )
        ):
            refused.append(f"{method} v{version}: an earlier version would be overwritten")
    standalone = current_standalone()
    for item in STANDALONE:
        version, text = standalone[item.name]
        entry = history.get(item.name)
        if not entry:
            continue
        record = entry.get("versions", {}).get(version)
        if int(version) < int(entry["current"]):
            refused.append(f"{item.name}: current version would go back to v{version}")
        elif record and record["sha256"] != sha256(text):
            if entry["current"] != version:
                refused.append(f"{item.name} v{version}: an earlier version would be overwritten")
            elif item.frozen_when_released and released(record):
                refused.append(
                    f"{item.name} v{version}: a released version would be overwritten (give "
                    "it a new version)"
                )
    if refused:
        report(
            "Refusing to rewrite schema history (bump the method version instead; to undo a "
            "bump not yet on main, restore schemas/ from main first)",
            refused,
        )
        return 4
    for method, (version, text, output_text) in schemas.items():
        write_if_changed(SCHEMAS / method / f"v{version}.json", text)
        write_if_changed(SCHEMAS / output_file(method, version), output_text)
    for item in STANDALONE:
        version, text = standalone[item.name]
        write_if_changed(SCHEMAS / item.file(version), text)
    write_history(build_history(schemas, history, standalone), SCHEMAS)
    return 0


def stamp(history: Mapping[str, Any], version: str) -> int:
    """Record `version` as the release of every version of `history` still unreleased, in
    place; the number of versions stamped."""
    stamped = 0
    for manifest in manifests(history).values():
        for record in manifest.get("versions", {}).values():
            if record.get("introduced_in") == UNRELEASED:
                record["introduced_in"] = version
                stamped += 1
    return stamped


def unreleased(history: Mapping[str, Any]) -> list[str]:
    """The files of every version of `history` not yet stamped with a release."""
    return sorted(
        record["file"]
        for manifest in manifests(history).values()
        for record in manifest.get("versions", {}).values()
        if not released(record)
    )


def stamp_release(version: str) -> int:
    """Record the release that publishes every version still marked as unreleased; only the
    manifests that held such a version are rewritten."""
    history = schema_history(SCHEMAS)
    stamped = stamp(history, version)
    write_history(history, SCHEMAS)
    return stamped


def misdated(history: Mapping[str, Any], version: str, allow_unreleased: bool = True) -> list[str]:
    """`<file> (introduced_in <value>)` of every version of `history` whose `introduced_in` is
    not a release up to `version`; `unreleased` is accepted when `allow_unreleased` (before
    `version.py bump` stamps it). The one check of release dates, for `release.py ready` and
    for the export of a release."""
    limit = release_key(version)
    out = []
    for manifest in manifests(history).values():
        for record in manifest.get("versions", {}).values():
            stamped = record.get("introduced_in")
            if allow_unreleased and stamped == UNRELEASED:
                continue
            if released(record) and release_key(stamped) <= limit:
                continue
            out.append(f"{record['file']} (introduced_in {stamped})")
    return sorted(out)


def export_history(path: Path, release: str | None = None) -> int:
    """Write the assembled history to `path`: the file published as `schema-history.json`
    with the documentation (it follows `main`) and with each release (ADR 0020 decision 3).

    An empty history is never written: a directory without any history, or a history without
    any method, stops with its reason. With `release` (the version of the tag, release.yml),
    every version must have been introduced by a release up to it: one still `unreleased`, with
    a malformed date or dated after the tag stops the export.
    """
    if not has_history(SCHEMAS):
        raise SystemExit(f"{SCHEMAS}: no schema history to export (no schemas/<id>/{HISTORY})")
    history = schema_history(SCHEMAS)
    if not history.get("methods"):
        raise SystemExit(f"{SCHEMAS}: the schema history holds no method; nothing to export")
    if release is not None:
        if not is_release(release):
            raise SystemExit(f"{release!r} is not a release version (X.Y.Z[-alpha|beta|rc.N])")
        if found := misdated(history, release, allow_unreleased=False):
            raise SystemExit(
                f"Schema versions not introduced by release {release} or an earlier one "
                "(scripts/version.py bump stamps them): " + ", ".join(found)
            )
    path.write_text(dump_index(history), encoding="utf-8", newline="\n")
    return 0


def main() -> None:
    parser = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--diff-against", type=Path)
    parser.add_argument("--stamp-release", metavar="VERSION")
    parser.add_argument("--export-history", type=Path, metavar="FILE")
    parser.add_argument(
        "--released-only",
        metavar="VERSION",
        help="with --export-history: fail unless every version was introduced by a release up "
        "to VERSION (the release)",
    )
    args = parser.parse_args()
    if args.diff_against:
        sys.exit(diff_against(args.diff_against))
    if args.check:
        sys.exit(check())
    if args.stamp_release:
        print(f"{stamp_release(args.stamp_release)} schema versions stamped {args.stamp_release}")
        return
    if args.export_history:
        sys.exit(export_history(args.export_history, release=args.released_only))
    sys.exit(write())


if __name__ == "__main__":
    main()
