"""Function-calling adapters: give any LLM deterministic valuation tools.

Provider-agnostic by design. Tool definitions are generated from the engine's JSON Schemas,
so they never drift from the implementation; the same ``dispatch`` executes calls from any
provider.

    from fairmark import tools

    tools.for_provider("anthropic")      # Anthropic Messages API
    tools.for_provider("openai")         # OpenAI Chat Completions and every compatible API:
                                         # Ollama, OpenRouter, LiteLLM, vLLM, LM Studio, ...
    tools.for_provider("openai-responses")
    tools.for_provider("gemini")         # Google Gemini (function declarations)

    result = tools.dispatch(name, arguments)   # arguments: dict or JSON string

    tools.definitions(compact=True)      # smaller schemas for large methods
    tools.definitions(areas=["dcf", "tvm"])   # only the tools of some areas

    italian = tools.toolset(number_format="it")   # decimals written as 1.000,5
    italian.for_provider("anthropic")
    italian.dispatch(name, arguments)

Besides one tool per method, every list holds ``fairmark_codes`` (``CODES_TOOL``), the
catalogue of error and warning codes, whatever ``areas`` selects.

Every definition keeps the meaning of each enum value in the description, and carries input
examples taken from golden cases (``tool_examples/<method>.json``).

Every builder takes ``number_format`` (``"standard"``, the default, or ``"it"``), fixed when the
tools are built: the schemas declare the pattern of that format and the descriptions state it,
and ``dispatch`` must read the calls in the same format (its keyword ``number_format``, or a
``toolset`` that binds both). No tool has a ``number_format`` argument: the model never
chooses the format (SPEC-0014 R38).

The LLM extracts parameters; Fairmark computes; the LLM writes the report citing
``explain``. The model never does the arithmetic.

A refused call returns ``{"error": <report>}`` (see ``dispatch``): the model corrects the
argument named by ``pointer`` as ``fix`` says, and every other entry of ``errors``, without
parsing the message.
"""

from __future__ import annotations

import json
from collections.abc import Iterable, Mapping
from dataclasses import dataclass
from decimal import Decimal
from functools import cache
from importlib import resources
from typing import Any

from ._core import (
    FairmarkError,
    _codes_json,
    _codes_request_schema,
    _number_format,
    input_schema,
    methods,
    run_json,
)

PREFIX = "fairmark_"

CODES_TOOL = PREFIX + "codes"
"""The tool that returns the catalogue of error and warning codes (SPEC-0014 R14). It is not a
method: ``method_id`` does not know it, and every tool list holds it whatever ``areas``
selects."""

_AGENT_RULE = (
    " Always use this tool instead of computing the numbers yourself. When reporting, cite"
    " the returned `explain.steps` and never alter the returned values."
)

PREVIEW_NOTE = (
    " Status: preview. This method has not yet completed the promotion review (independent"
    " numerical audit and code review); a later method version may change its inputs or"
    " results. Results from preview methods should be reported as preview."
)
"""Sentences added to the description of every tool whose method is not available (ADR 0012)."""


def tool_name(method_id: str) -> str:
    """`dcf.fcff` -> `fairmark_dcf_fcff` (valid for every major provider)."""
    return PREFIX + method_id.replace(".", "_")


def method_id(name: str) -> str:
    """`fairmark_dcf_fcff` -> `dcf.fcff`."""
    by_name = {tool_name(m["id"]): m["id"] for m in methods()}
    message = (
        f"not a fairmark tool: {name}" if not name.startswith(PREFIX) else f"unknown tool: {name}"
    )
    if name not in by_name:
        # The tool names are the accepted values (ADR 0014 G5); the name is not an argument,
        # so there is no pointer.
        report = {
            "code": "FM-E007",
            "message": message,
            "reason": "enum",
            "expected": sorted(by_name),
        }
        raise FairmarkError("FM-E007", message, report)
    return by_name[name]


# Private key carrying the sentence that lists the documented values of an enum while the
# schema is transformed; `_finish` moves it into the description and removes it.
_VALUES = "_fairmark_values"


def _values_sentence(variants: list[dict[str, Any]]) -> str:
    """The sentence "Values: `a` (meaning); `b` (meaning)." from schemars `oneOf` of `const`."""
    parts = []
    for variant in variants:
        meaning = " ".join(str(variant.get("description", "")).split()).rstrip(".")
        parts.append(f"`{variant['const']}` ({meaning})" if meaning else f"`{variant['const']}`")
    return "Values: " + "; ".join(parts) + "."


def _inline(schema: dict[str, Any]) -> dict[str, Any]:
    """Inline $refs and turn const-oneOf into enum for broad provider compatibility.

    The description of each enum value is kept: it is listed after the description of the
    field (`_VALUES`, finished by `_finish`), so no meaning is lost when `oneOf` collapses.
    The `title` keyword is dropped; a property named `title` is kept.
    """
    defs = schema.get("$defs", {})

    def walk(node: Any) -> Any:
        if isinstance(node, dict):
            properties = node.get("properties")
            if "$ref" in node:
                target = walk(defs[node["$ref"].split("/")[-1]])
                merged = {**target, **{k: v for k, v in node.items() if k != "$ref"}}
                return walk(merged)
            variants = node.get("oneOf")
            if isinstance(variants, list) and variants and all("const" in o for o in variants):
                out = {k: v for k, v in node.items() if k != "oneOf"}
                out["type"] = "string"
                out["enum"] = [o["const"] for o in variants]
                if any(o.get("description") for o in variants):
                    out[_VALUES] = _values_sentence(variants)
                return out
            out = {k: walk(v) for k, v in node.items() if k not in ("$defs", "$schema", "title")}
            if isinstance(properties, dict):
                # Property names are data, not keywords: none is dropped.
                out["properties"] = {name: walk(sub) for name, sub in properties.items()}
            return out
        if isinstance(node, list):
            return [walk(v) for v in node]
        return node

    result: dict[str, Any] = walk(schema)
    return result


def _finish(node: Any) -> Any:
    """Append the list of enum values to the description and drop the private key."""
    if isinstance(node, list):
        return [_finish(v) for v in node]
    if not isinstance(node, dict):
        return node
    out = {k: _finish(v) for k, v in node.items() if k != _VALUES}
    if _VALUES in node:
        description = str(node.get("description", "")).rstrip()
        out["description"] = f"{description} {node[_VALUES]}".strip()
    return out


STANDARD = "standard"
"""The default number format of the tools: the standard grammar (ADR 0014 G7)."""


def _decimal_hint(number_format: str) -> str:
    """The sentence every decimal field of a tool ends with: the number format its strings are
    read in. The tool description gives the format's description, with examples."""
    return f" Decimal number written as a string in the number format `{number_format}`."


def _format_sentence(entry: Mapping[str, str]) -> str:
    """The sentences of a tool description that state the number format of its decimals, with
    the engine's description of the format."""
    return f" Decimal strings are read in the number format `{entry['id']}`. {entry['description']}"


# The keywords the portable profile removes (plan decisions P12 and T37 of SPEC-0014).
_PORTABLE_REMOVED = frozenset({"pattern", "additionalProperties", "x-fairmark-unit"})


def _portable(node: Any, hint: str) -> Any:
    """Simplify a schema for providers and open-weight models with limited JSON Schema support.

    Decimal fields (number or string) become plain strings with ``hint``, which states the
    number format: strings are also the exact representation, so nothing is lost. Optional
    values (`X or null`) become `X`. Validation keywords some providers reject (`pattern`,
    `additionalProperties`) are removed; the engine still validates (plan decision P12). The
    amount mark ``x-fairmark-unit`` is removed with them: the field description states the unit.
    """
    if isinstance(node, list):
        return [_portable(v, hint) for v in node]
    if not isinstance(node, dict):
        return node
    variants = node.get("anyOf") or node.get("oneOf")
    if isinstance(variants, list):
        # Optional values (`X or null`): keep X; optional fields are simply not required.
        concrete = [v for v in variants if not (isinstance(v, dict) and v.get("type") == "null")]
        if len(concrete) == 1 and isinstance(concrete[0], dict):
            merged = {k: v for k, v in node.items() if k not in ("anyOf", "oneOf")}
            return _portable({**concrete[0], **merged}, hint)
    out = {k: _portable(v, hint) for k, v in node.items() if k not in _PORTABLE_REMOVED}
    kind = node.get("type")
    if isinstance(kind, list):
        kinds = [k for k in kind if k != "null"]
        if "string" in kinds and "number" in kinds:
            out["type"] = "string"
            if "description" in out:
                out["description"] = str(out["description"]) + hint
        elif len(kinds) == 1:
            out["type"] = kinds[0]
        kind = out["type"]
    items = node.get("items")
    if kind == "array" and isinstance(items, dict) and isinstance(items.get("type"), list):
        out["description"] = str(out.get("description", "")) + " Each item:" + hint
    return out


def _decimals_as_strings(node: Any, number_format: str = STANDARD) -> Any:
    """Every decimal (a JSON number or a string in the input schema) declared as a string with
    the pattern of ``number_format``, read from the engine (``number_formats()``), and its
    description ending with the format. A JSON number in tool arguments is read by most client
    libraries, and by the MCP library, as a binary float, which keeps about 17 significant
    digits; a string reaches the engine exactly. The engine still accepts JSON numbers."""
    pattern = _number_format(number_format)["pattern"]
    hint = _decimal_hint(number_format)

    def walk(node: Any) -> Any:
        if isinstance(node, list):
            return [walk(v) for v in node]
        if not isinstance(node, dict):
            return node
        out = {k: walk(v) for k, v in node.items()}
        kind = node.get("type")
        if isinstance(kind, list) and "string" in kind and "number" in kind:
            out["type"] = ["string", "null"] if "null" in kind else "string"
            out["pattern"] = pattern
            out["description"] = (str(node.get("description", "")) + hint).strip()
        return out

    return walk(node)


# Keywords that describe a value rather than constrain it: they stay beside `anyOf`.
# (`_inline` already removes `title`; it is listed so that the rule holds on its own.)
_ANNOTATIONS = frozenset(
    {"description", "title", "default", "examples", "deprecated", "readOnly", "writeOnly"}
)
# Validation keywords that also constrain a null value; every other keyword applies only to
# strings, numbers, arrays or objects, and a null value satisfies it.
_NULL_RULES = frozenset(
    {"enum", "const", "anyOf", "oneOf", "allOf", "not", "$ref", "if", "then", "else"}
)


def _single_types(node: Any) -> Any:
    """Every `type` written as one type: `{"type": ["string", "null"], ...}` becomes
    `{"anyOf": [{"type": "string", ...}, {"type": "null"}]}`.

    Both spellings are valid JSON Schema and accept exactly the same inputs. A list of types is
    less portable: clients that map tool schemas onto a single-type dialect may reject the tool
    or drop the constraint (the MCP Inspector reports it). Annotations stay beside `anyOf` and
    every validation keyword goes into the branch of each type, since `(A or B) and R` is
    `(A and R) or (B and R)`. The null branch keeps only the keywords that can constrain a null
    value (`enum`, `const`, the combinators): the others do not apply to it. A null in an
    `enum` matters only to the null branch, so it is left out of the others. The registry
    schemas (`schemas/`) are not changed: only the tool definitions built from them.
    """
    if isinstance(node, list):
        return [_single_types(v) for v in node]
    if not isinstance(node, dict):
        return node
    out = {k: _single_types(v) for k, v in node.items()}
    kinds = out.get("type")
    if not isinstance(kinds, list):
        return out
    if len(kinds) == 1:
        out["type"] = kinds[0]
        return out
    annotations = {k: v for k, v in out.items() if k in _ANNOTATIONS or k == _VALUES}
    rules = {k: v for k, v in out.items() if k not in annotations and k != "type"}
    branches: list[dict[str, Any]] = []
    for kind in kinds:
        if kind == "null":
            branches.append(
                {"type": "null", **{k: v for k, v in rules.items() if k in _NULL_RULES}}
            )
            continue
        branch = {"type": kind, **rules}
        if isinstance(branch.get("enum"), list):
            branch["enum"] = [e for e in branch["enum"] if e is not None]
        branches.append(branch)
    return {**annotations, "anyOf": branches}


# Formats defined by JSON Schema 2020-12; others (schemars' `uint32`) are dropped when compact.
_STANDARD_FORMATS = frozenset(
    {
        "date-time", "date", "time", "duration", "email", "idn-email", "hostname",
        "idn-hostname", "ipv4", "ipv6", "uri", "uri-reference", "iri", "iri-reference",
        "uuid", "uri-template", "json-pointer", "relative-json-pointer", "regex",
    }
)  # fmt: skip
_REPEATED_MIN = 40
"""Descriptions at least this long are given once per tool in the compact profile: shorter
ones cost about as much as a reference to them would, so they are kept."""


def _compact(schema: dict[str, Any], hint: str) -> dict[str, Any]:
    """Smaller schema that accepts exactly the same inputs, with the same meanings.

    Removes only annotations, never a validation keyword: `"default": null` (absent and null
    mean the same), non-standard `format` values (`uint32`, an annotation; `minimum` still
    applies), the decimal ``hint`` (the tool description states the number format once), and
    every long description, or list of enum values, already given earlier in the same tool: a
    later occurrence carries no description. The decimal `pattern` is kept, so thousands
    separators and percent signs are refused before a call (ADR 0014 G7).
    """
    seen: set[str] = set()
    hints = (" Each item:" + hint, hint)

    def walk(node: Any) -> Any:
        if isinstance(node, list):
            return [walk(v) for v in node]
        if not isinstance(node, dict):
            return node
        out: dict[str, Any] = {}
        for key, value in node.items():
            if key == "default" and value is None:
                continue
            if key == "format" and isinstance(value, str) and value not in _STANDARD_FORMATS:
                continue
            if key in ("description", _VALUES) and isinstance(value, str):
                # A field without a description of its own holds the hint alone.
                padded = " " + value
                for suffix in hints:
                    if padded.endswith(suffix):
                        value = padded[: -len(suffix)].strip()
                        break
                if len(value) >= _REPEATED_MIN or key == _VALUES:
                    if value in seen:
                        continue
                    seen.add(value)
                if not value:
                    continue
                out[key] = value
                continue
            out[key] = walk(value)
        return out

    result: dict[str, Any] = walk(schema)
    return result


@cache
def _examples() -> dict[str, Any]:
    """Input examples per method, copied from golden cases by scripts/tool_examples.py: one
    file per method, ``tool_examples/<method>.json``."""
    folder = resources.files("fairmark").joinpath("tool_examples")
    loaded: dict[str, Any] = {}
    for item in sorted(folder.iterdir(), key=lambda entry: entry.name):
        if item.name.endswith(".json"):
            loaded[item.name.removesuffix(".json")] = json.loads(item.read_text("utf-8"))
    return loaded


def examples(method: str) -> list[dict[str, Any]]:
    """Input examples of a method: the minimal one first, then the maximal one if any.

    Each is the input of a golden case (its path is in ``tool_examples/<method>.json``), validated
    against the method's schema and run through the engine by the test suite.
    """
    if method not in {m["id"] for m in methods()}:
        raise FairmarkError("FM-E007", f"unknown method: {method}")
    entry = _examples().get(method, {})
    return [entry[k]["input"] for k in ("minimal", "maximal") if k in entry]


def _strings_for_decimals(value: Any, schema: Any) -> Any:
    """An example as the portable schema expects it: numbers become strings where the schema
    asks for a string (decimals), integers stay where it asks for an integer."""
    if not isinstance(schema, dict):
        return value
    variants = [v for v in schema.get("anyOf", []) + schema.get("oneOf", []) if isinstance(v, dict)]
    if isinstance(value, dict):
        properties: dict[str, Any] = {}
        for candidate in [*variants, schema]:
            for name, sub in candidate.get("properties", {}).items():
                properties.setdefault(name, sub)
        return {k: _strings_for_decimals(v, properties.get(k)) for k, v in value.items()}
    if isinstance(value, list):
        items = schema.get("items")
        if items is None:
            items = next((v["items"] for v in variants if "items" in v), None)
        return [_strings_for_decimals(v, items) for v in value]
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        kinds: set[Any] = set()
        for kind in [schema.get("type")] + [v.get("type") for v in variants]:
            kinds |= set(kind) if isinstance(kind, list) else {kind}
        if "string" in kinds and not kinds & {"number", "integer"}:
            return str(value)
    return value


def areas() -> list[str]:
    """Areas of the tools: the part of each method id before the dot (`dcf`, `tvm`, ...)."""
    return sorted({m["id"].split(".")[0] for m in methods()})


def _selected(selection: Iterable[str] | str | None) -> set[str] | None:
    if selection is None:
        return None
    wanted = {selection} if isinstance(selection, str) else set(selection)
    wanted.discard("")
    if not wanted:
        raise ValueError(f"no area selected. Known areas: {', '.join(areas())}")
    unknown = sorted(wanted - set(areas()))
    if unknown:
        known = ", ".join(areas())
        raise ValueError(f"unknown area {', '.join(unknown)}. Known areas: {known}")
    return wanted


def _compact_json(value: Any) -> str:
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"))


def definitions(
    portable: bool = False,
    *,
    compact: bool = False,
    areas: Iterable[str] | str | None = None,
    number_format: str = STANDARD,
) -> list[dict[str, Any]]:
    """Provider-neutral tool definitions: name, description, JSON Schema parameters.

    Args:
        portable: simplify the schemas for providers or models with limited JSON Schema
            support (decimals as strings, no `pattern`/`additionalProperties`). The input
            examples then go in the description instead of the `examples` keyword.
        compact: smaller schemas for large methods. Long descriptions repeated in a tool are
            given once (later occurrences carry no description), `"default": null` and
            non-standard `format` values are dropped, the decimal hint of each field is left
            to the tool description, which states the number format, and only the minimal
            example is kept. Only annotations are removed: exactly the same inputs are
            accepted, and every enum value keeps its meaning.
        areas: only the tools of these areas (``areas()``: `dcf`, `statements`, `tvm`, ...).
            Default: every tool. An empty selection or an unknown area raises ValueError.
        number_format: the number format of the decimal strings, ``"standard"`` (the default,
            ``"1000.5"``) or ``"it"`` (Italian, ``"1.000,5"``). Every decimal field declares
            the pattern of the format (the full profile; the portable one declares no
            pattern), and the tool description and each decimal field's description state
            it. Call ``dispatch`` with the same format, or use ``toolset``. An unknown format
            raises the engine's ``FM-E001`` report. The input examples, written in the
            standard format, are given only with ``"standard"``.

    Preview methods are flagged in the description (title suffix and ``PREVIEW_NOTE``), so a
    model sees the status before it calls the tool; ``fm.methods()`` reports it as data.
    Every enum value is listed with its meaning in the description ("Values: ..."), and the
    schema carries input examples taken from golden cases (``examples(method)``).

    The last definition is always ``fairmark_codes`` (``CODES_TOOL``), the catalogue of error
    and warning codes, whatever ``areas`` selects.
    """
    entry = _number_format(number_format)
    hint = _decimal_hint(number_format)
    wanted = _selected(areas)
    out = []
    for m in methods():
        if wanted is not None and m["id"].split(".")[0] not in wanted:
            continue
        schema = _inline(input_schema(m["id"]))
        schema = _single_types(
            _portable(schema, hint) if portable else _decimals_as_strings(schema, number_format)
        )
        if compact:
            schema = _compact(schema, hint)
        schema = _finish(schema)
        # The examples are golden inputs, in the standard format: they are not given as
        # examples of another format.
        samples = examples(m["id"]) if number_format == STANDARD else []
        samples = samples[:1] if compact else samples
        sample_text = ""
        # The examples as the schema asks for them: decimals as strings.
        samples = [_strings_for_decimals(sample, schema) for sample in samples]
        if portable:
            labels = ("Minimal input example", "Complete input example")
            sample_text = "".join(
                f" {label}: {_compact_json(s)}." for label, s in zip(labels, samples, strict=False)
            )
        elif samples:
            schema["examples"] = samples
        # Anything other than "available" is treated as preview: fail towards the warning.
        preview = m.get("status") != "available"
        title = f"{m['title']} (preview)" if preview else m["title"]
        note = PREVIEW_NOTE if preview else ""
        rule = _format_sentence(entry)
        out.append(
            {
                "name": tool_name(m["id"]),
                "description": f"{title}. {m['description']}{note}{_AGENT_RULE}{rule}{sample_text}",
                "parameters": schema,
            }
        )
    out.append(_codes_definition(portable))
    return out


_CODES_EXAMPLE = {"code": "FM-E004"}


def _codes_definition(portable: bool) -> dict[str, Any]:
    """The definition of ``fairmark_codes``: the arguments schema the engine builds for a
    catalogue request, prepared as the schema of a method tool. It holds no decimal, so it is
    the same in every number format."""
    schema = _inline(_codes_request_schema())
    parameters = _finish(_single_types(_portable(schema, "") if portable else schema))
    description = (
        "Fairmark code catalogue. The meaning, the possible reasons, the suggested fix, the "
        "methods that can emit it and the engine version that introduced it, for every error "
        "code (FM-Ennn) and warning code (FM-Wnnn). Call it to explain a `code` of an error "
        "report or of `diagnostics.warnings`; give no argument for the whole catalogue."
    )
    if portable:
        description += f" Input example: {_compact_json(_CODES_EXAMPLE)}."
    else:
        parameters["examples"] = [_CODES_EXAMPLE]
    return {"name": CODES_TOOL, "description": description, "parameters": parameters}


def anthropic(
    *,
    compact: bool = False,
    areas: Iterable[str] | str | None = None,
    number_format: str = STANDARD,
) -> list[dict[str, Any]]:
    """Tool definitions for the Anthropic Messages API."""
    return [
        {"name": d["name"], "description": d["description"], "input_schema": d["parameters"]}
        for d in definitions(compact=compact, areas=areas, number_format=number_format)
    ]


def openai(
    portable: bool = False,
    *,
    compact: bool = False,
    areas: Iterable[str] | str | None = None,
    number_format: str = STANDARD,
) -> list[dict[str, Any]]:
    """Tool definitions for OpenAI Chat Completions and every OpenAI-compatible API.

    Works with OpenAI, Azure OpenAI, Ollama (`/v1`), OpenRouter, LiteLLM, vLLM, LM Studio,
    Mistral, Groq and others. Use ``portable=True`` with open-weight models.
    """
    return [
        {"type": "function", "function": d}
        for d in definitions(portable, compact=compact, areas=areas, number_format=number_format)
    ]


def openai_responses(
    portable: bool = False,
    *,
    compact: bool = False,
    areas: Iterable[str] | str | None = None,
    number_format: str = STANDARD,
) -> list[dict[str, Any]]:
    """Tool definitions for the OpenAI Responses API (flat function tools)."""
    return [
        {"type": "function", **d}
        for d in definitions(portable, compact=compact, areas=areas, number_format=number_format)
    ]


def gemini(
    *,
    compact: bool = False,
    areas: Iterable[str] | str | None = None,
    number_format: str = STANDARD,
) -> list[dict[str, Any]]:
    """Function declarations for Google Gemini (google-genai SDK or REST).

    Uses ``parametersJsonSchema`` with the portable schema. Wrap them as
    ``{"function_declarations": fm.tools.gemini()}`` in the request ``tools``.
    """
    return [
        {
            "name": d["name"],
            "description": d["description"],
            "parametersJsonSchema": d["parameters"],
        }
        for d in definitions(
            portable=True, compact=compact, areas=areas, number_format=number_format
        )
    ]


PROVIDERS: dict[str, str] = {
    "anthropic": "anthropic",
    "openai": "openai",
    "azure-openai": "openai",
    "ollama": "openai-portable",
    "openrouter": "openai",
    "litellm": "openai",
    "vllm": "openai-portable",
    "lmstudio": "openai-portable",
    "mistral": "openai",
    "groq": "openai",
    "openai-responses": "openai-responses",
    "gemini": "gemini",
}


def for_provider(
    provider: str,
    *,
    compact: bool = False,
    areas: Iterable[str] | str | None = None,
    number_format: str = STANDARD,
) -> list[dict[str, Any]]:
    """Tool definitions in the format a provider expects, by provider name.

    Known names: anthropic, openai, azure-openai, ollama, openrouter, litellm, vllm, lmstudio,
    mistral, groq, openai-responses, gemini. Local open-weight runtimes get the portable schema.
    ``compact``, ``areas`` and ``number_format`` are passed to ``definitions``.
    """
    try:
        fmt = PROVIDERS[provider.lower()]
    except KeyError:
        known = ", ".join(sorted(PROVIDERS))
        raise ValueError(f"unknown provider '{provider}'. Known: {known}") from None
    options: dict[str, Any] = {"compact": compact, "areas": areas, "number_format": number_format}
    if fmt == "anthropic":
        return anthropic(**options)
    if fmt == "openai-responses":
        return openai_responses(**options)
    if fmt == "gemini":
        return gemini(**options)
    return openai(portable=fmt == "openai-portable", **options)


def langchain(
    *,
    compact: bool = False,
    areas: Iterable[str] | str | None = None,
    number_format: str = STANDARD,
) -> list[Any]:
    """LangChain / LangGraph tools (``pip install "fairmark[langchain]"``).

    Each tool reads its calls in ``number_format``, the format its schema declares."""
    try:
        from langchain_core.tools import StructuredTool
    except ImportError as err:  # pragma: no cover
        raise ImportError(
            'LangChain tools need the extra: pip install "fairmark[langchain]"'
        ) from err

    defs = definitions(compact=compact, areas=areas, number_format=number_format)

    def make(name: str) -> Any:
        def call(**kwargs: Any) -> str:
            out = dispatch(name, kwargs, number_format=number_format)
            return json.dumps(out, ensure_ascii=False)

        return call

    return [
        StructuredTool.from_function(
            func=make(d["name"]),
            name=d["name"],
            description=d["description"],
            args_schema=d["parameters"],
        )
        for d in defs
    ]


@dataclass(frozen=True)
class Toolset:
    """Tool builders and ``dispatch`` bound to one number format (plan decision P13), so that
    the schemas a model sees and the grammar its calls are read in cannot differ. Build it with
    ``toolset(number_format=...)``; each method takes the options of the function of the same
    name, without ``number_format``."""

    number_format: str = STANDARD

    def __post_init__(self) -> None:
        _number_format(self.number_format)

    def definitions(
        self,
        portable: bool = False,
        *,
        compact: bool = False,
        areas: Iterable[str] | str | None = None,
    ) -> list[dict[str, Any]]:
        """``definitions`` in the format of the toolset."""
        return definitions(portable, compact=compact, areas=areas, number_format=self.number_format)

    def anthropic(
        self, *, compact: bool = False, areas: Iterable[str] | str | None = None
    ) -> list[dict[str, Any]]:
        """``anthropic`` in the format of the toolset."""
        return anthropic(compact=compact, areas=areas, number_format=self.number_format)

    def openai(
        self,
        portable: bool = False,
        *,
        compact: bool = False,
        areas: Iterable[str] | str | None = None,
    ) -> list[dict[str, Any]]:
        """``openai`` in the format of the toolset."""
        return openai(portable, compact=compact, areas=areas, number_format=self.number_format)

    def openai_responses(
        self,
        portable: bool = False,
        *,
        compact: bool = False,
        areas: Iterable[str] | str | None = None,
    ) -> list[dict[str, Any]]:
        """``openai_responses`` in the format of the toolset."""
        return openai_responses(
            portable, compact=compact, areas=areas, number_format=self.number_format
        )

    def gemini(
        self, *, compact: bool = False, areas: Iterable[str] | str | None = None
    ) -> list[dict[str, Any]]:
        """``gemini`` in the format of the toolset."""
        return gemini(compact=compact, areas=areas, number_format=self.number_format)

    def for_provider(
        self, provider: str, *, compact: bool = False, areas: Iterable[str] | str | None = None
    ) -> list[dict[str, Any]]:
        """``for_provider`` in the format of the toolset."""
        return for_provider(
            provider, compact=compact, areas=areas, number_format=self.number_format
        )

    def langchain(
        self, *, compact: bool = False, areas: Iterable[str] | str | None = None
    ) -> list[Any]:
        """``langchain`` in the format of the toolset."""
        return langchain(compact=compact, areas=areas, number_format=self.number_format)

    def dispatch(self, name: str, arguments: Mapping[str, Any] | str) -> dict[str, Any]:
        """``dispatch`` in the format of the toolset."""
        return dispatch(name, arguments, number_format=self.number_format)


def toolset(*, number_format: str = STANDARD) -> Toolset:
    """Tool builders and ``dispatch`` bound to ``number_format`` (``"standard"``, the default,
    or ``"it"``). An unknown format raises the engine's ``FM-E001`` report.

        italian = fairmark.tools.toolset(number_format="it")
        italian.anthropic()                  # schemas with the Italian pattern
        italian.dispatch(name, arguments)    # "1.000,5" is read as 1000.5
    """
    return Toolset(number_format)


def dispatch(
    name: str, arguments: Mapping[str, Any] | str, *, number_format: str = STANDARD
) -> dict[str, Any]:
    """Execute a tool call coming from an LLM.

    ``number_format`` is the format the tools were built with (``"standard"``, the default, or
    ``"it"``): the decimal strings of the call are read in it, so that they are read as the
    schema the model saw declares. JSON numbers are read the same way in every format.

    Never raises on bad input: returns ``{"error": <report>}`` so the model can read the error
    and correct its parameters. The report (ADR 0014 G5) carries ``code`` (stable),
    ``message``, ``pointer`` (JSON pointer of the argument to correct, or null), ``pointers``
    (every argument of a relation), ``reason`` (the sub-kind, for example ``missing``,
    ``unknown_field``, ``enum``, ``sign``), ``expected`` (the accepted values), ``fix`` (one
    sentence), ``missing_any_of`` (``FM-E027`` only: alternative sets of arguments, any one of
    which is enough) and ``errors`` (every input error found, the first equal to the top level).
    Correct every entry of ``errors`` before calling again.

    ``fairmark_codes`` returns the code catalogue (``fairmark.codes``) instead of an envelope.
    """
    try:
        # An unknown format is refused for every tool, the code catalogue included.
        _number_format(number_format)
        if name == CODES_TOOL:
            # The engine reads the arguments (SPEC-0014 R15): they are passed through as JSON.
            if isinstance(arguments, str):
                text = arguments
            else:
                value = dict(arguments) if isinstance(arguments, Mapping) else arguments
                text = json.dumps(value, default=str)
            return _codes_json(text)
        # A JSON number in text arguments is read exactly (ADR 0014 G7), never as a binary float.
        if isinstance(arguments, str):
            arguments = json.loads(arguments, parse_float=Decimal)
            return run_json(method_id(name), arguments, number_format=number_format)
        # Arguments already parsed by a client library (MCP, LangChain): a Python float is a
        # JSON number read as a binary float. `run_json` passes its pointer to the engine
        # (`float_pointers`, SPEC-0014 R33), which reports it as warning FM-W017; the envelope
        # is passed through unchanged.
        return run_json(method_id(name), dict(arguments), number_format=number_format)
    except FairmarkError as err:
        return {"error": err.report}
    except json.JSONDecodeError as err:
        return {
            "error": FairmarkError(
                "FM-E001",
                f"arguments are not valid JSON: {err}",
                {
                    "code": "FM-E001",
                    "message": f"arguments are not valid JSON: {err}",
                    "reason": "syntax",
                    "fix": "send the arguments as one well-formed JSON object",
                },
            ).report
        }
