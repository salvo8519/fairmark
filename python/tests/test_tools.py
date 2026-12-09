"""Function-calling tools built for a number format (SPEC-0014 R38; AC31 to AC33; plan decisions
P12 and P13).

The builders take `number_format`, fixed at configuration: the full profile declares the
pattern of that format in every decimal field, the portable profile declares no pattern
(P12); both state the format in the tool description and in each decimal field's description.
`dispatch` reads a call in the format its tools declared (keyword `number_format`, or the
`toolset` that binds builders and dispatch to one format, P13). No tool has a `number_format`
argument: the model never chooses the format.
"""

from __future__ import annotations

import json
from collections.abc import Callable, Iterator
from decimal import Decimal
from typing import Any

import anyio
import jsonschema
import pytest

import fairmark as fm
from fairmark import _engine, tools

FORMATS = ["standard", "it"]
PATTERNS = {f["id"]: f["pattern"] for f in json.loads(_engine.number_formats())}
DESCRIPTIONS = {f["id"]: f["description"] for f in json.loads(_engine.number_formats())}
METHOD_TOOLS = {tools.tool_name(m["id"]) for m in fm.methods()}


def nodes(node: Any) -> Iterator[dict[str, Any]]:
    if isinstance(node, dict):
        yield node
        for value in node.values():
            yield from nodes(value)
    elif isinstance(node, list):
        for value in node:
            yield from nodes(value)


def bodies(defs: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """(name, description, parameters) of every definition, whatever the provider layout."""
    out = []
    for d in defs:
        body = d.get("function", d)
        parameters = (
            body.get("parameters") or body.get("input_schema") or body.get("parametersJsonSchema")
        )
        out.append(
            {"name": body["name"], "description": body["description"], "parameters": parameters}
        )
    return out


BUILDERS: dict[str, Callable[..., list[dict[str, Any]]]] = {
    "definitions": tools.definitions,
    "definitions_portable": lambda **kw: tools.definitions(True, **kw),
    "anthropic": tools.anthropic,
    "openai": tools.openai,
    "openai_portable": lambda **kw: tools.openai(True, **kw),
    "openai_responses": tools.openai_responses,
    "gemini": tools.gemini,
    **{f"provider_{p}": (lambda p=p, **kw: tools.for_provider(p, **kw)) for p in tools.PROVIDERS},
}


def has_decimals(method: str) -> bool:
    """True when the input of `method` has a decimal: a string or a JSON number."""
    return any(
        isinstance(n.get("type"), list) and {"string", "number"} <= set(n["type"])
        for n in nodes(tools._inline(fm.input_schema(method)))
    )


DECIMAL_TOOLS = {tools.tool_name(m["id"]) for m in fm.methods() if has_decimals(m["id"])}


def format_sentence(number_format: str) -> str:
    """What every decimal field states: the number format, by its value."""
    return f"number format `{number_format}`"


# ---------------------------------------------------------------------------------------------
# AC31: the pattern of the format in the full profile, none in the portable one (P12); the
# format stated in the descriptions of both
# ---------------------------------------------------------------------------------------------


@pytest.mark.parametrize("number_format", FORMATS)
def test_the_full_profile_declares_the_pattern_of_the_format(number_format: str) -> None:
    other = PATTERNS["it" if number_format == "standard" else "standard"]
    for d in tools.definitions(number_format=number_format):
        patterns = [n["pattern"] for n in nodes(d["parameters"]) if "pattern" in n]
        assert other not in patterns, d["name"]
        if d["name"] in DECIMAL_TOOLS:
            assert PATTERNS[number_format] in patterns, d["name"]


def test_the_italian_pattern_accepts_and_refuses_as_ac31_says() -> None:
    (npv,) = [d for d in tools.definitions(number_format="it") if d["name"] == "fairmark_tvm_npv"]
    validator = jsonschema.Draft202012Validator(npv["parameters"])
    for text in ("1.000,5", "12500", "0,10"):
        assert validator.is_valid({"rate": "0", "cash_flows": [text]}), text
    assert not validator.is_valid({"rate": "0", "cash_flows": ["1,000.5"]})


@pytest.mark.parametrize("number_format", FORMATS)
def test_the_portable_profile_has_no_pattern(number_format: str) -> None:
    for builder in ("definitions_portable", "openai_portable", "gemini", "provider_ollama"):
        for d in bodies(BUILDERS[builder](number_format=number_format)):
            assert not [n for n in nodes(d["parameters"]) if "pattern" in n], (builder, d["name"])


UNIT = "x-fairmark-unit"


@pytest.mark.parametrize("number_format", FORMATS)
def test_the_full_profile_keeps_the_amount_marks(number_format: str) -> None:
    """SPEC-0014 R29 and T37: the full profile keeps `x-fairmark-unit` where the published
    input schema has it, on the amount fields only."""
    marked = 0
    for d in tools.definitions(number_format=number_format):
        if d["name"] not in METHOD_TOOLS:
            continue
        marks = [n for n in nodes(d["parameters"]) if UNIT in n]
        assert all(n[UNIT] == "amount" for n in marks), d["name"]
        marked += len(marks)
    assert marked > 100, marked
    (npv,) = [
        d for d in tools.definitions(number_format=number_format) if d["name"] == "fairmark_tvm_npv"
    ]
    assert npv["parameters"]["properties"]["cash_flows"][UNIT] == "amount"
    assert UNIT not in npv["parameters"]["properties"]["rate"]


@pytest.mark.parametrize("number_format", FORMATS)
def test_the_portable_profile_removes_the_amount_marks(number_format: str) -> None:
    """Decision P12 extended by T37: the portable profile removes the mark with `pattern`; the
    field description already states the unit."""
    for builder in ("definitions_portable", "openai_portable", "gemini", "provider_ollama"):
        for d in bodies(BUILDERS[builder](number_format=number_format)):
            assert not [n for n in nodes(d["parameters"]) if UNIT in n], (builder, d["name"])


@pytest.mark.parametrize("portable", [False, True])
@pytest.mark.parametrize("number_format", FORMATS)
def test_every_description_states_the_format(number_format: str, portable: bool) -> None:
    full = {d["name"]: d for d in tools.definitions(number_format=number_format)}
    for d in tools.definitions(portable, number_format=number_format):
        if d["name"] not in METHOD_TOOLS:
            continue
        # The tool description gives the engine's description of the format.
        assert DESCRIPTIONS[number_format] in d["description"], d["name"]
        # Each decimal field, a field holding the pattern in the full profile, says it.
        decimals = sum(
            n.get("pattern") == PATTERNS[number_format]
            for n in nodes(full[d["name"]]["parameters"])
        )
        stated = json.dumps(d["parameters"], ensure_ascii=False).count(
            format_sentence(number_format)
        )
        assert stated == decimals, (d["name"], stated, decimals)


@pytest.mark.parametrize("number_format", FORMATS)
def test_compact_states_the_format_once_in_the_description(number_format: str) -> None:
    for portable in (False, True):
        for d in tools.definitions(portable, compact=True, number_format=number_format):
            if d["name"] in METHOD_TOOLS:
                assert DESCRIPTIONS[number_format] in d["description"], d["name"]


# ---------------------------------------------------------------------------------------------
# AC33: no tool has a `number_format` argument
# ---------------------------------------------------------------------------------------------


@pytest.mark.parametrize("number_format", FORMATS)
@pytest.mark.parametrize("builder", sorted(BUILDERS))
def test_no_tool_has_a_number_format_argument(builder: str, number_format: str) -> None:
    for compact in (False, True):
        for d in bodies(BUILDERS[builder](number_format=number_format, compact=compact)):
            for node in nodes(d["parameters"]):
                assert "number_format" not in node.get("properties", {}), (builder, d["name"])


def test_a_number_format_argument_from_the_model_is_refused() -> None:
    out = tools.dispatch(
        "fairmark_tvm_npv",
        {"rate": "0", "cash_flows": ["1"], "number_format": "standard"},
        number_format="it",
    )
    assert out["error"]["reason"] == "unknown_field"
    assert out["error"]["pointer"] == "/number_format"


# ---------------------------------------------------------------------------------------------
# AC32 and AC33: a call is read in the format of its tools (P13)
# ---------------------------------------------------------------------------------------------


def test_an_italian_call_gives_the_value_and_hash_of_the_standard_one() -> None:
    italian = tools.toolset(number_format="it").dispatch(
        "fairmark_tvm_npv", {"rate": "0", "cash_flows": ["1.000,5"]}
    )
    standard = tools.toolset(number_format="standard").dispatch(
        "fairmark_tvm_npv", {"rate": "0", "cash_flows": ["1000.5"]}
    )
    assert italian["value"] == standard["value"]
    assert Decimal(italian["value"]["npv"]) == Decimal("1000.5")
    assert italian["meta"]["input_hash"] == standard["meta"]["input_hash"]
    # AC32: the result records the format of its tools (R36), and the convention says it.
    assert italian["meta"]["number_format"] == "it"
    assert standard["meta"]["number_format"] == "standard"
    assert (
        "numbers read in the Italian format (number_format it)"
        in (italian["explain"]["conventions"])
    )


def test_italian_tools_read_italian_whatever_the_model_writes() -> None:
    italian = tools.toolset(number_format="it")
    out = italian.dispatch("fairmark_tvm_npv", {"rate": "0", "cash_flows": ["12.500"]})
    assert Decimal(out["value"]["npv"]) == Decimal("12500")
    refused = italian.dispatch("fairmark_tvm_npv", {"rate": "0", "cash_flows": ["1,000.5"]})
    assert refused["error"]["code"] == "FM-E001"
    assert refused["error"]["reason"] == "type"
    assert refused["error"]["pointer"] == "/cash_flows/0"


def test_dispatch_takes_the_format_as_a_keyword() -> None:
    args = {"rate": "0", "cash_flows": ["12.500"]}
    assert Decimal(tools.dispatch("fairmark_tvm_npv", args)["value"]["npv"]) == Decimal("12.5")
    out = tools.dispatch("fairmark_tvm_npv", args, number_format="it")
    assert Decimal(out["value"]["npv"]) == Decimal("12500")
    # The code catalogue reads no decimal: the format changes nothing.
    assert tools.dispatch("fairmark_codes", {}, number_format="it") == fm.codes()


@pytest.mark.parametrize("number_format", FORMATS)
def test_the_toolset_builds_the_tools_of_its_format(number_format: str) -> None:
    toolset = tools.toolset(number_format=number_format)
    assert toolset.number_format == number_format
    assert toolset.definitions() == tools.definitions(number_format=number_format)
    assert toolset.definitions(True, compact=True, areas=["tvm"]) == tools.definitions(
        True, compact=True, areas=["tvm"], number_format=number_format
    )
    assert toolset.anthropic() == tools.anthropic(number_format=number_format)
    assert toolset.openai(True) == tools.openai(True, number_format=number_format)
    assert toolset.openai_responses() == tools.openai_responses(number_format=number_format)
    assert toolset.gemini() == tools.gemini(number_format=number_format)
    assert toolset.for_provider("ollama") == tools.for_provider(
        "ollama", number_format=number_format
    )


def test_the_default_format_is_standard() -> None:
    assert tools.definitions() == tools.definitions(number_format="standard")
    assert tools.toolset().number_format == "standard"


def test_langchain_tools_are_bound_to_their_format() -> None:
    pytest.importorskip("langchain_core")
    (tool,) = [t for t in tools.langchain(number_format="it") if t.name == "fairmark_tvm_npv"]
    out = json.loads(tool.invoke({"rate": "0", "cash_flows": ["12.500"]}))
    assert Decimal(out["value"]["npv"]) == Decimal("12500")
    # Its argument schema is the Italian tool schema.
    assert json.dumps(PATTERNS["it"]) in json.dumps(tool.args_schema)
    toolset_tools = tools.toolset(number_format="it").langchain(areas=["tvm"])
    assert {t.name for t in toolset_tools} >= {"fairmark_tvm_npv"}


def test_the_mcp_server_lists_the_tools_of_its_format() -> None:
    pytest.importorskip("mcp")
    from fairmark import mcp_server

    async def listed() -> list[Any]:
        return await mcp_server.list_tools(areas=["tvm"], number_format="it")

    by_name = {t.name: t for t in anyio.run(listed)}
    expected = {d["name"]: d for d in tools.definitions(areas=["tvm"], number_format="it")}
    assert set(by_name) == set(expected)
    for name, tool in by_name.items():
        assert tool.input_schema == expected[name]["parameters"]
        assert tool.description == expected[name]["description"]
