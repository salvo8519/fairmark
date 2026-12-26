"""Bridge to the Rust engine. Decimals cross the boundary as strings: exact end to end."""

from __future__ import annotations

import copy
import functools
import json
import math
import re
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from datetime import date, datetime
from decimal import Decimal
from typing import Any

from . import _engine


class FairmarkError(ValueError):
    """Raised when the engine rejects an input. `code` is stable, e.g. ``FM-E004``.

    The error report of the engine (ADR 0014 G5) is available as attributes, so that a caller
    corrects the input without reading the message:

    - ``pointer``: JSON pointer of the field to correct, or ``None`` (malformed JSON);
    - ``pointers``: every field of a relation (both sides of an ``FM-E026``, both fields of a
      conflict), empty when the error concerns one field;
    - ``reason``: the sub-kind, for example ``missing``, ``unknown_field``, ``enum``, ``sign``
      or ``reconcile``, or ``None``;
    - ``expected``: the accepted values, or a short description of the accepted form;
    - ``fix``: one sentence that resolves the error, or ``None``;
    - ``missing_any_of``: for ``FM-E027``, the alternative sets of input pointers;
    - ``errors``: every error the validation found, the first equal to this one, each a
      ``FairmarkError``;
    - ``report``: the report as the engine returned it (a dict).
    """

    def __init__(self, code: str, message: str, report: Mapping[str, Any] | None = None) -> None:
        super().__init__(f"{code}: {message}")
        self.code = code
        self.message = message
        # A report of the engine is complete; one an adapter builds (`_adapter_error`) or a
        # caller passes gets the empty value of every field it omits, in the engine's order.
        data: dict[str, Any] = {
            "code": code,
            "message": message,
            **_entry_defaults(),
            **(report if report is not None else {}),
        }
        if not data.get("errors"):
            data["errors"] = [{k: v for k, v in data.items() if k != "errors"}]
        self.report: dict[str, Any] = data
        self.pointer: str | None = data.get("pointer")
        self.pointers: list[str] = list(data.get("pointers") or [])
        self.reason: str | None = data.get("reason")
        self.expected: list[str] = list(data.get("expected") or [])
        self.fix: str | None = data.get("fix")
        self.missing_any_of: list[list[str]] = [list(s) for s in data.get("missing_any_of") or []]
        self.errors: list[FairmarkError] = [self]
        self.errors += [
            FairmarkError(str(e["code"]), str(e["message"]), e) for e in data["errors"][1:]
        ]


@functools.cache
def _entry_shape() -> tuple[tuple[str, bool], ...]:
    """The fields the engine always writes in an error entry besides ``code`` and ``message``,
    in the engine's order, each with whether it is nullable. Read from the engine's schema of
    the entry (``FairmarkErrorEntry``, the same in every method's result schema), so that the
    shape of the report is defined once, by the core (ADR 0014 G5, issue #405)."""
    # The engine is called directly, never through `_schema` and `_raise`: those build a
    # `FairmarkError`, which needs this shape, and a failure here would recurse.
    catalogue = json.loads(_engine.methods())
    if not catalogue:
        raise AssertionError("error report schema unavailable: the engine lists no method")
    try:
        schema = json.loads(_engine.result_schema(catalogue[0]["id"]))
    except _engine.EngineError as err:
        raise AssertionError(f"error report schema unavailable: {err}") from None
    entry = schema["$defs"]["FairmarkErrorEntry"]
    shape = []
    for name in entry["properties"]:
        if name in ("code", "message") or name not in entry["required"]:
            continue
        node = entry["properties"][name]
        kinds = _types(node) + [t for branch in node.get("anyOf", []) for t in _types(branch)]
        if "null" not in kinds and "array" not in kinds:
            # A required field with no empty value: an adapter cannot write it by default.
            raise AssertionError(f"error report field {name!r} has no empty value")
        shape.append((name, "null" in kinds))
    return tuple(shape)


def _entry_defaults() -> dict[str, Any]:
    """The empty value of every field of `_entry_shape`: ``None``, or a new empty list."""
    return {name: None if nullable else [] for name, nullable in _entry_shape()}


def _adapter_error(code: str, message: str, **details: Any) -> FairmarkError:
    """An error the Python layer raises itself (an unknown tool, a Python input that has no JSON
    form, a result that does not fit its schema), in the shape of every report of the engine.

    ``details`` sets fields of the report by name, for example ``reason="enum"`` and
    ``expected=[...]``; every other field has its empty value. A name that is not a field of
    the report, or ``code`` and ``message`` given twice, is a ``TypeError``.
    """
    unknown = sorted(set(details) - set(_entry_defaults()))
    if unknown:
        raise TypeError(f"not fields of an error report: {', '.join(unknown)}")
    return FairmarkError(code, message, {"code": code, "message": message, **details})


def _encode(obj: Any, decimal_separator: str = ".") -> Any:
    if isinstance(obj, Decimal):
        # Fixed-point notation, exact: Decimal("1E-7") -> "0.0000001". The engine also reads
        # an exponent with a sign (ADR 0014 G7), but plain digits are what an analyst reads.
        # The separator is that of the declared number format, given by the engine.
        return format(obj, "f").replace(".", decimal_separator)
    if isinstance(obj, datetime):
        raise TypeError("pass a datetime.date (calendar date), not a datetime: dates carry no time")
    if isinstance(obj, date):
        return obj.isoformat()
    if isinstance(obj, float):
        # repr() is the shortest exact round-trip: 0.1 -> "0.1".
        return repr(obj)
    raise TypeError(f"Object of type {type(obj).__name__} is not JSON serializable")


@functools.cache
def _number_formats() -> list[dict[str, str]]:
    """The number formats of the engine, ``[{id, pattern, description}]``: the values of the run
    option ``number_format``, the pattern of a decimal string in each and its description. The
    engine holds the one definition of each grammar; adapters read it here (SPEC-0014 R7)."""
    formats: list[dict[str, str]] = json.loads(_engine.number_formats())
    return formats


def _number_format(number_format: str) -> dict[str, str]:
    """The entry of ``number_format`` in :func:`_number_formats`. An unknown value raises the
    engine's own refusal (``FM-E001`` ``enum``, ``pointer`` null, the accepted values in
    ``expected``): the engine alone reads the option, so the report is obtained from it."""
    for entry in _number_formats():
        if entry["id"] == number_format:
            return entry
    try:
        # The engine reads the option before the method and the input: this run is refused
        # for the option alone.
        _engine.run("", "{}", None, number_format)
    except _engine.EngineError as err:
        _raise(err)
    raise AssertionError(f"the engine accepts the number format {number_format!r} it does not list")


_STANDARD = "standard"
"""The default number format, the grammar every result is written in (ADR 0014 G7)."""

# A decimal in a schema: a string with one of these patterns. The first is how the engine
# writes every decimal of a result (ADR 0014 G7: decimals are returned as strings); the second
# is the standard grammar as the engine publishes it in `number_formats()`, which every input
# schema declares (SPEC-0014 R7), also for the input of another method held in a result
# (`analysis.goal_seek` `solved_input`). A test checks them against the engine. The pattern of
# another format is never one of them: a result is always written in the standard grammar.
_DECIMAL_PATTERNS = frozenset(
    {
        r"^-?\d+(\.\d+)?$",
        *(f["pattern"] for f in _number_formats() if f["id"] == _STANDARD),
    }
)

# Keywords naming, by a JSON pointer into the same value, the method whose input or output a
# field holds (`analysis.goal_seek`): the field is decoded with that method's schema.
_INPUT_OF = "x-fairmark-input-of"
_OUTPUT_OF = "x-fairmark-output-of"

_JSON_TYPES: dict[str, tuple[type, ...]] = {
    "null": (type(None),),
    "boolean": (bool,),
    "string": (str,),
    "integer": (int,),
    "number": (int, float, Decimal),
    "object": (dict,),
    "array": (list,),
}


@functools.cache
def _schema(kind: str, method: str) -> dict[str, Any]:
    """The engine's schema of a method, parsed once: `input`, `output` or `result`."""
    text = {
        "input": _engine.input_schema,
        "output": _engine.output_schema,
        "result": _engine.result_schema,
    }[kind]
    try:
        schema: dict[str, Any] = json.loads(text(method))
    except _engine.EngineError as err:
        _raise(err)
        raise  # unreachable
    return schema


def _of_type(node: Any, name: str) -> bool:
    if isinstance(node, bool):
        return name == "boolean"
    return isinstance(node, _JSON_TYPES.get(name, ()))


def _types(schema: dict[str, Any]) -> list[str]:
    t = schema.get("type")
    return [] if t is None else t if isinstance(t, list) else [t]


def _pointer(value: Any, pointer: str) -> Any:
    """The node of `value` at an RFC 6901 pointer, or None when it does not resolve."""
    for token in pointer.split("/")[1:]:
        token = token.replace("~1", "/").replace("~0", "~")
        if isinstance(value, dict):
            value = value.get(token)
        elif isinstance(value, list) and token.isdigit() and int(token) < len(value):
            value = value[int(token)]
        else:
            return None
    return value


class _Shape:
    """What an object schema allows: the schema of each named key, the schema of any other key
    (`extra`, None when the object is closed) and whether other keys are allowed at all."""

    def __init__(self) -> None:
        self.props: dict[str, Any] = {}
        self.extra: Any = None


class _Mismatch(Exception):
    """A result that does not fit its own schema: a defect, reported as `FM-E012`."""


class _Decoder:
    """Decodes a value by its JSON Schema: a decimal becomes `Decimal`, everything else keeps
    its JSON type. Nothing is guessed from the text of a value: a label, an id or a pointer
    that looks like a number stays text, because its schema says it is text. A value that does
    not fit its schema is a defect of the engine, raised as `FM-E012`.
    """

    def __init__(self, schema: dict[str, Any]) -> None:
        self.schema = schema

    def resolve(self, schema: Any) -> Any:
        seen = 0
        while isinstance(schema, dict) and "$ref" in schema:
            ref = schema["$ref"]
            if not ref.startswith("#/") or seen > 64:
                raise _Mismatch(f"unsupported schema reference {ref!r}")
            target: Any = self.schema
            for token in ref[2:].split("/"):
                target = target[token.replace("~1", "/").replace("~0", "~")]
            schema, seen = target, seen + 1
        return schema

    def is_decimal(self, schema: dict[str, Any]) -> bool:
        return "string" in _types(schema) and schema.get("pattern") in _DECIMAL_PATTERNS

    def shape(self, schema: Any, node: dict[str, Any], inherited: frozenset[str]) -> _Shape | None:
        """The shape of the object `node` under `schema`, or None when it does not fit: a
        required key is missing, or a key is neither named by the schema nor allowed by its
        `additionalProperties`. Branches of `anyOf`/`oneOf` (an untagged or flattened enum)
        are tried in order; their named keys and their `additionalProperties` are merged.
        """
        schema = self.resolve(schema)
        shape = _Shape()
        if not isinstance(schema, dict):
            shape.extra = True
            return shape if schema is not False else None
        if _types(schema) and "object" not in _types(schema):
            return None
        shape.props.update(schema.get("properties", {}))
        if any(key not in node for key in schema.get("required", [])):
            return None
        extra = schema.get("additionalProperties")
        if isinstance(extra, dict) or extra is True:
            shape.extra = extra
        members = list(schema.get("allOf", []))
        for keyword in ("anyOf", "oneOf"):
            if keyword in schema:
                chosen = self.branch(schema[keyword], node, inherited | shape.props.keys())
                if chosen is None:
                    return None
                members.append(chosen)
        for member in members:
            sub = self.shape(member, node, inherited | shape.props.keys())
            if sub is None:
                return None
            shape.props.update(sub.props)
            if shape.extra is None:
                shape.extra = sub.extra
        # An output schema lists every key the engine can write (serialisation contract), and
        # an input schema refuses unknown keys (`additionalProperties: false`): a key neither
        # names means the object belongs to another branch. Only a schema or `true` in
        # `additionalProperties` keeps the object open.
        closed = extra is False or (extra is None and "properties" in schema)
        if (
            closed
            and shape.extra is None
            and any(key not in shape.props and key not in inherited for key in node)
        ):
            return None
        return shape

    def branch(self, members: list[Any], node: Any, inherited: frozenset[str] = frozenset()) -> Any:
        """The first member of an `anyOf`/`oneOf` that `node` fits, or None."""
        for member in members:
            if isinstance(node, dict):
                if self.shape(member, node, inherited) is not None:
                    return member
            elif self.fits(member, node):
                return member
        return None

    def fits(self, schema: Any, node: Any) -> bool:
        schema = self.resolve(schema)
        if not isinstance(schema, dict):
            return schema is not False
        if isinstance(node, dict):
            return self.shape(schema, node, frozenset()) is not None
        if "const" in schema and node != schema["const"]:
            return False
        if "enum" in schema and node not in schema["enum"]:
            return False
        types = _types(schema)
        if types and not any(_of_type(node, t) for t in types):
            return False
        if isinstance(node, str) and "pattern" in schema and not re.search(schema["pattern"], node):
            return False
        for keyword in ("anyOf", "oneOf"):
            if keyword in schema and not any(self.fits(m, node) for m in schema[keyword]):
                return False
        return True

    def decode(self, schema: Any, node: Any, holder: Any = None, at: str = "") -> Any:
        """`node` decoded by `schema`; `holder` is the object that holds it (for the
        `x-fairmark-*-of` pointers), `at` its pointer within the decoded value."""
        if node is None:
            return None
        schema = self.resolve(schema)
        if not isinstance(schema, dict):
            return node
        for keyword, kind in ((_INPUT_OF, "input"), (_OUTPUT_OF, "output")):
            if keyword in schema:
                # The pointer is relative to the object that holds the field.
                method = _pointer(holder, schema[keyword])
                if not isinstance(method, str):
                    raise _Mismatch(f"{at}: {keyword} {schema[keyword]!r} names no method id")
                return _decode(kind, method, node)
        if isinstance(node, dict):
            return self.decode_object(schema, node, at)
        for keyword in ("anyOf", "oneOf"):
            if keyword in schema:
                chosen = self.branch(schema[keyword], node)
                if chosen is None:
                    raise _Mismatch(f"{at or '/'}: the value fits no alternative of its schema")
                return self.decode(chosen, node, holder, at)
        if isinstance(node, list):
            prefix = schema.get("prefixItems", [])
            items = schema.get("items", True)
            return [
                self.decode(prefix[i] if i < len(prefix) else items, v, node, f"{at}/{i}")
                for i, v in enumerate(node)
            ]
        if isinstance(node, bool) or not self.is_decimal(schema):
            return node
        if isinstance(node, Decimal):  # a JSON number read exactly (`parse_float=Decimal`)
            return node
        if isinstance(node, str) and re.search(schema["pattern"], node):
            return Decimal(node)
        if isinstance(node, int):
            return Decimal(node)
        raise _Mismatch(f"{at or '/'}: {node!r} is not a decimal")

    def decode_object(self, schema: dict[str, Any], node: dict[str, Any], at: str) -> Any:
        shape = self.shape(schema, node, frozenset())
        if shape is None:
            raise _Mismatch(f"{at or '/'}: the object does not fit its schema")
        out = {}
        for key, value in node.items():
            where = f"{at}/{key.replace('~', '~0').replace('/', '~1')}"
            sub = shape.props.get(key, shape.extra)
            out[key] = value if sub is None else self.decode(sub, value, node, where)
        return out


def _decode(kind: str, method: str, node: Any) -> Any:
    """`node` decoded by the `input` or `output` schema of `method`."""
    schema = _schema(kind, method)
    return _Decoder(schema).decode(schema, node)


def _decode_by(schema: dict[str, Any], node: Any, what: str) -> Any:
    """`node` decoded by `schema`. A node that does not fit the schema is a defect of the engine,
    reported as `FM-E012` like a panic in the engine, with the pointer of the node."""
    try:
        return _Decoder(schema).decode(schema, node)
    except _Mismatch as err:
        raise _adapter_error(
            "FM-E012",
            f"internal error: {what} does not match its schema at {err}; please report it",
        ) from None


def _decode_value(method: str, node: Any) -> Any:
    """The `value` of a result of `method`, decoded by its output schema."""
    return _decode_by(_schema("output", method), node, f"the result of {method}")


@dataclass(frozen=True)
class Step:
    label: str
    formula: str
    value: Decimal


@dataclass(frozen=True)
class Result:
    """A valuation result: exact values, the audit trail, the diagnostics and reproducibility
    metadata (the envelope of ADR 0014 G4).

    Value fields are reachable as attributes: ``result.enterprise_value``. The diagnostics are
    ``result.diagnostics`` and the lists ``result.not_computed``, ``result.warnings``,
    ``result.checks`` and ``result.defaults_applied``, which take precedence over a value field
    with the same name.
    """

    method: str
    value: dict[str, Any]
    steps: list[Step]
    formula: str
    conventions: list[str]
    meta: dict[str, Any]
    raw: dict[str, Any] = field(repr=False)
    diagnostics: dict[str, Any]
    """What the result does not contain (``not_computed``), what the reader could miss
    (``warnings``, each with a stable code ``FM-Wnnn``) and what was verified (``checks``), as
    the engine writes them: pointers and reasons are ``str``."""

    @property
    def not_computed(self) -> list[dict[str, Any]]:
        """The outputs not computed: ``pointer`` (from the envelope root, ``/value/...``),
        ``reason_code`` (``missing_input``, ``choice_required``, ``not_defined``,
        ``not_applicable``, ``out_of_range``, ``not_representable``), ``reason``,
        ``missing_any_of`` and ``permitted``;
        an ``out_of_range`` entry, and only such an entry, also has
        ``inputs_to_change_pointers``, the inputs given whose change can bring the value into
        the decimal range."""
        return list(self.diagnostics["not_computed"])

    @property
    def warnings(self) -> list[dict[str, Any]]:
        """The warnings: ``code`` (``FM-Wnnn``, see the warning catalogue), ``pointer`` and
        ``message``; each is echoed in ``conventions``."""
        return list(self.diagnostics["warnings"])

    @property
    def checks(self) -> list[dict[str, Any]]:
        """The relations verified: ``id``, ``status`` (``reconciled`` or ``not_checked``),
        ``pointer`` (the result block) and ``pointers`` (the inputs read)."""
        return list(self.diagnostics["checks"])

    @property
    def defaults_applied(self) -> list[dict[str, Any]]:
        """The documented defaults filled in: ``pointer``, ``value`` and ``reason``."""
        return list(self.meta["defaults_applied"])

    @property
    def method_version(self) -> str:
        """Version of the method that produced the result, for example ``"3"``. It changes on
        any numerical change and on any breaking change of the method's input or output
        (ADR 0014 G8); the schemas of each version are kept in ``schemas/<method>/``."""
        return str(self.meta["method_version"])

    def __getattr__(self, name: str) -> Any:
        value = object.__getattribute__(self, "value")
        if name in value:
            return value[name]
        raise AttributeError(name)

    def to_json(self) -> str:
        """The exact JSON envelope returned by the engine (decimals as strings)."""
        return json.dumps(self.raw, ensure_ascii=False)


def _raise(err: Exception) -> None:
    try:
        report = json.loads(str(err))
        code, message = str(report["code"]), str(report["message"])
    except (ValueError, KeyError, TypeError):
        raise _adapter_error("FM-E001", str(err)) from None
    raise FairmarkError(code, message, report) from None


def _token(key: object) -> str:
    """A key as a JSON pointer token (RFC 6901): `~` and `/` escaped."""
    return str(key).replace("~", "~0").replace("/", "~1")


def float_pointers(value: Any, at: str = "") -> list[str]:
    """The JSON pointer of every Python ``float`` in an input, at any depth, array elements
    included: a value held as a binary floating-point number (SPEC-0014 R33). ``int``,
    ``Decimal`` and ``str`` are never collected (``bool`` is not a float)."""
    if isinstance(value, float):
        return [at]
    if isinstance(value, Mapping):
        return [found for k, v in value.items() for found in float_pointers(v, f"{at}/{_token(k)}")]
    if isinstance(value, list | tuple):
        return [found for i, v in enumerate(value) for found in float_pointers(v, f"{at}/{i}")]
    return []


def _non_finite_as_text(value: Any) -> Any:
    """``value`` with each NaN or infinite float replaced, so that the engine refuses it at its
    pointer instead of a JSON text it cannot parse. An infinity becomes the integer
    ``10**400`` (``-10**400`` when negative), a JSON number beyond the decimal range: the engine
    returns its own range report. NaN has no number to stand for it and becomes the text
    ``"nan"``, refused like any value outside the number grammar. Every other value is
    unchanged."""
    if isinstance(value, float) and not math.isfinite(value):
        if math.isnan(value):
            return repr(value)
        return _BEYOND_RANGE if value > 0 else -_BEYOND_RANGE
    if isinstance(value, Mapping):
        return {k: _non_finite_as_text(v) for k, v in value.items()}
    if isinstance(value, list | tuple):
        return [_non_finite_as_text(v) for v in value]
    return value


_BEYOND_RANGE = 10**400
"""The number an infinite float is sent as: beyond the decimal range at any scale."""

_JSON_LEAVES = (str, int, float, Decimal, date, type(None))


def _not_json_at(value: Any, at: str = "") -> str | None:
    """The JSON pointer of the first value of an input that has no JSON form, or None."""
    if isinstance(value, Mapping):
        for k, v in value.items():
            found = _not_json_at(v, f"{at}/{_token(k)}")
            if found is not None:
                return found
        return None
    if isinstance(value, list | tuple):
        for i, v in enumerate(value):
            found = _not_json_at(v, f"{at}/{i}")
            if found is not None:
                return found
        return None
    if isinstance(value, datetime) or not isinstance(value, _JSON_LEAVES):
        return at
    return None


def _as_object(inputs: Any) -> Any:
    """``inputs`` as the engine receives it. A mapping, or an object that follows the mapping
    protocol (``keys()`` and ``[]``, for example ``sqlite3.Row`` or ``pandas.Series``), gives an
    object with its names as keys. Any other value (a list of pairs, ``None``, a number) is sent
    as it is and refused by the engine with its own report: it is never turned into an object
    (issue #286)."""
    if (
        not isinstance(inputs, Mapping)
        and hasattr(inputs, "keys")
        and hasattr(inputs, "__getitem__")
    ):
        return dict(inputs)
    return inputs


def _not_json(inputs: Any, err: TypeError) -> FairmarkError:
    """The report of an input with a value that has no JSON form: at the root (``d.items()``,
    ``zip(...)``, any object), the input is not an object of named fields; deeper, the value at
    its pointer has no JSON form (a ``set``, a ``datetime``)."""
    pointer = _not_json_at(inputs)
    if not pointer:
        return _adapter_error(
            "FM-E001",
            f"invalid input: {type(inputs).__name__} is given where an object is expected",
            pointer="",
            reason="type",
            expected=["an object with its fields by name"],
            fix="give the fields by name in an object",
        )
    return _adapter_error(
        "FM-E001",
        f"invalid input at `{pointer}`: {err}",
        pointer=pointer,
        reason="type",
        expected=["text, a number, true, false, null, a list or an object"],
        fix="give the value as text, a number, a list or an object",
    )


def _run_text(
    method: str,
    inputs: Mapping[str, Any] | str,
    binary_floats: Sequence[str] = (),
    number_format: str | None = None,
) -> str:
    """Run the engine on ``inputs``. The pointers of the floats of a mapping input are merged
    with ``binary_floats``, each once, and passed to the engine in that run option, which
    reports each as warning ``FM-W017`` (SPEC-0014 R33). The float itself is sent as its
    shortest decimal text (``_encode``), so no value and no ``meta.input_hash`` changes. JSON
    text holds no float: its numbers are read exactly (ADR 0014 G7).

    ``number_format`` is passed to the engine as text, unread (SPEC-0014 R34). A ``Decimal``
    of a mapping input is written as a string in that format, with the decimal separator the
    engine gives for it (``"0,05"`` under ``it``), and a float as a JSON number, which every
    format reads alike: the engine reads both to the same value as under ``standard``, so the
    result and ``meta.input_hash`` do not depend on the format (R37)."""
    if isinstance(inputs, str):
        payload, found = inputs, []
    else:
        inputs = _as_object(inputs)
        found = float_pointers(inputs)
        separator = _number_format(number_format or _STANDARD)["decimal_separator"]
        try:
            payload = json.dumps(
                _non_finite_as_text(inputs),
                default=functools.partial(_encode, decimal_separator=separator),
            )
        except TypeError as err:
            raise _not_json(inputs, err) from None
    pointers = list(dict.fromkeys([*binary_floats, *found]))
    try:
        return _engine.run(method, payload, pointers, number_format)
    except _engine.EngineError as err:
        _raise(err)
        raise  # unreachable


def run_json(
    method: str,
    inputs: Mapping[str, Any] | str,
    *,
    binary_floats: Sequence[str] = (),
    number_format: str | None = None,
) -> dict[str, Any]:
    """Run a method and return the raw JSON envelope as a dict (decimals as strings).

    ``inputs``: JSON text, given to the engine unchanged, or a mapping (an object with
    ``keys()`` and ``[]``, such as ``sqlite3.Row``, is read as one). Any other value, for example
    a list of pairs or ``None``, is sent as it is and the engine refuses it with ``FM-E001``; a
    value with no JSON form (``d.items()``, a ``set``) is refused with ``FM-E001`` at its
    pointer, ``reason`` ``type``.

    ``binary_floats``: JSON pointers of further input values that reached the caller as
    binary floating-point numbers (for example a client library read a JSON number as a
    float before it was converted). They are merged with the pointers of the floats found in
    a mapping ``inputs``; the engine reports each as warning ``FM-W017``, and the envelope
    is the engine's, unchanged.

    ``number_format``: how the decimal strings of ``inputs`` are written, ``"standard"`` (the
    default: ``"1000.5"``) or ``"it"`` (Italian: ``"1.000,5"``; ``"12.500"`` is twelve
    thousand five hundred). The engine reads the option and refuses an unknown value with
    ``FM-E001``. JSON numbers and ``int``, ``Decimal`` and ``float`` values are read the same
    way in every format; results are always written in the standard format.

    A Python ``float`` in ``inputs`` is sent as its shortest decimal representation, the
    literal the analyst typed (``0.095`` stays ``0.095``), and is reported as warning
    ``FM-W017`` at its JSON pointer, at any depth and in an array element too. A float that
    is the result of a Python computation (for example ``0.1 + 0.2``,
    ``0.30000000000000004``) carries binary artifacts that Fairmark cannot remove: pass
    ``Decimal`` or strings. An ``int``, a ``Decimal`` and a ``str`` raise no warning.
    """
    out: dict[str, Any] = json.loads(_run_text(method, inputs, binary_floats, number_format))
    return out


def run(
    method: str, inputs: Mapping[str, Any] | str, *, number_format: str | None = None
) -> Result:
    """Run any engine method by id, e.g. ``run("dcf.fcff", {...})``.

    ``inputs``: JSON text, given to the engine unchanged, or a mapping (an object with
    ``keys()`` and ``[]``, such as ``sqlite3.Row``, is read as one). Any other value, for example
    a list of pairs or ``None``, is sent as it is and the engine refuses it with ``FM-E001``; a
    value with no JSON form (``d.items()``, a ``set``) is refused with ``FM-E001`` at its
    pointer, ``reason`` ``type``.

    ``value`` is decoded by the method's output schema (:func:`output_schema`): every decimal
    is a ``Decimal``, every text (labels, ids, pointers, conventions) stays ``str``, integers
    stay ``int``.

    ``number_format``: how the decimal strings of ``inputs`` are written, ``"standard"`` (the
    default: ``"1000.5"``) or ``"it"`` (Italian: ``"1.000,5"``; ``"12.500"`` is twelve
    thousand five hundred), as for :func:`run_json`. Every method helper takes it too.

    A Python ``float`` in ``inputs`` is sent as its shortest decimal representation, the
    literal the analyst typed (``0.095`` stays ``0.095``), and is reported as warning
    ``FM-W017`` at its JSON pointer, at any depth and in an array element too. A float that
    is the result of a Python computation (for example ``0.1 + 0.2``,
    ``0.30000000000000004``) carries binary artifacts that Fairmark cannot remove: pass
    ``Decimal`` or strings. An ``int``, a ``Decimal`` and a ``str`` raise no warning.
    """
    text = _run_text(method, inputs, number_format=number_format)
    raw = json.loads(text)
    # A JSON number inside a value (an input echoed in a result) is read exactly, never as a
    # binary float.
    exact = json.loads(text, parse_float=Decimal)
    explain = raw["explain"]
    return Result(
        method=raw["method"],
        value=_decode_value(raw["method"], exact["value"]),
        steps=[Step(s["label"], s["formula"], Decimal(s["value"])) for s in explain["steps"]],
        formula=explain["formula"],
        conventions=list(explain["conventions"]),
        meta=dict(raw["meta"]),
        raw=raw,
        diagnostics=dict(raw["diagnostics"]),
    )


def methods() -> list[dict[str, str]]:
    """Catalogue of every method: id, title, description, version and status.

    ``status`` is ``"available"`` or ``"preview"`` (ADR 0012; definitions and promotion rule
    in the project's release policy). Tell users when a result comes from a preview method.
    """
    result: list[dict[str, str]] = json.loads(_engine.methods())
    return result


def input_schema(method: str) -> dict[str, Any]:
    """JSON Schema (2020-12) of a method's input."""
    return copy.deepcopy(_schema("input", method))


def output_schema(method: str) -> dict[str, Any]:
    """JSON Schema (2020-12) of a method's output: the ``value`` of its result.

    Decimals are strings matching ``^-?\\d+(\\.\\d+)?$``; a field that may be absent is not
    ``required``; a field that may be ``null`` says so. Snapshotted for each method version as
    ``schemas/<method>/v<N>.output.json``. :func:`run` decodes results with it.
    """
    return copy.deepcopy(_schema("output", method))


def result_schema(method: str) -> dict[str, Any]:
    """JSON Schema (2020-12) of a method's whole result envelope (method, value, explain,
    meta), with ``value`` described by :func:`output_schema`."""
    return copy.deepcopy(_schema("result", method))


def codes(kind: str | None = None, code: str | None = None) -> dict[str, Any]:
    """The catalogue of error and warning codes, as the engine builds it.

    Returns ``{"engine_version": ..., "entries": [...]}``, the entries ordered by code, errors
    first. Each entry has ``code``, ``kind`` (``"error"`` or ``"warning"``), ``meaning``,
    ``reasons`` (the ``reason`` values an error report can carry), ``pointer_root`` (for a
    warning, the root its pointer is written from), ``fix``, ``methods`` (the method ids that
    can emit the code, or ``"every"``) and ``added_in`` (the engine version that introduced it).

    ``kind`` keeps one kind; ``code`` keeps one entry, for example ``"FM-E004"``; both apply
    together, and a code of the other kind raises ``FM-E001`` with ``reason`` ``"conflict"``.
    An unknown code raises :class:`FairmarkError` ``FM-E028`` with every known code in
    ``expected``; an unknown kind raises ``FM-E001`` with ``reason`` ``"enum"``.
    """
    return _codes_json(json.dumps({"kind": kind, "code": code}))


def _codes_json(arguments_json: str) -> dict[str, Any]:
    """The catalogue response for the arguments of a request written as JSON, read by the
    engine (the tool ``fairmark_codes`` passes its arguments through it unchanged)."""
    try:
        response: dict[str, Any] = json.loads(_engine.codes(arguments_json))
    except _engine.EngineError as err:
        _raise(err)
        raise  # unreachable
    return response


def _codes_request_schema() -> dict[str, Any]:
    """JSON Schema of the arguments of a catalogue request, built by the engine."""
    schema: dict[str, Any] = json.loads(_engine.codes_request_schema())
    return schema
