"""One grammar per number format, the same verdict on every channel (SPEC-0014 R7, R8, R35;
AC6 and the Italian pattern of AC31).

The engine publishes the pattern of each number format (`number_formats()`); the core reads a
decimal string with the reader that implements it. For every string of the corpus, the
published pattern (checked with a JSON Schema validator), the pattern of the tool schemas, the
core, the CLI, the MCP server and the function-calling tools must agree: accepted everywhere or
refused everywhere. No adapter applies a grammar of its own.

Python's `re`, which the validator uses, differs from ECMA 262 on two points that the
corpus leaves out: `$` also matches before a final newline, and `\\d` also matches digits of
other scripts. The engine follows ECMA 262 (ASCII digits, no final newline), as the readers'
own tests in `number_format.rs` check.
"""

from __future__ import annotations

import json
from typing import Any

import anyio
import jsonschema
import pytest

import fairmark as fm
from fairmark import _engine, tools

pytest.importorskip("mcp")
from channels import cli, mcp_in_process

from fairmark import mcp_server

# The AC6 corpus under the standard format: (string, accepted).
STANDARD_CORPUS: list[tuple[str, bool]] = [
    ("1", True),
    ("-0.5", True),
    ("1e-1", True),
    ("1E+3", True),
    ("0", True),
    ("-0", True),
    ("007", True),
    ("10.25", True),
    ("1.5e10", True),
    ("1e+5", True),
    ("+0.1", False),
    (".1", False),
    ("1.", False),
    (" 0.1", False),
    ("0.1 ", False),
    ("1_000", False),
    ("1,000", False),
    ("1.000,5", False),
    ("1e", False),
    ("1e+", False),
    ("1e1.5", False),
    ("--1", False),
    ("-", False),
    ("", False),
    ("0x10", False),
    ("NaN", False),
    ("Infinity", False),
    ("1 000", False),
    ("5%", False),
    ("€1", False),
]

# The Italian corpus (R35, decision 17): (string, accepted).
ITALIAN_CORPUS: list[tuple[str, bool]] = [
    ("1.000,5", True),
    ("12.500", True),
    ("12500", True),
    ("0,10", True),
    ("-1.234.567,89", True),
    ("1000", True),
    ("-0,5", True),
    ("1,000.5", False),
    ("0.095", False),
    ("1e-3", False),
    ("1.00", False),
    ("01.000", False),
    ("1.0000", False),
    ("1.000.", False),
    (",5", False),
    ("1,", False),
    ("1.000,5.0", False),
    ("+1", False),
    (" 1", False),
    ("", False),
]

CORPUS = {"standard": STANDARD_CORPUS, "it": ITALIAN_CORPUS}
FORMATS = sorted(CORPUS)

# The string is the second cash flow of `tvm.npv`: with a zero rate any decimal is valid there,
# so the only reason to refuse the input is the grammar of the string.
METHOD = "tvm.npv"
TOOL = tools.tool_name(METHOD)


def arguments(text: str) -> dict[str, Any]:
    return {"rate": "0", "cash_flows": ["0", text]}


def engine_formats() -> dict[str, dict[str, str]]:
    return {f["id"]: f for f in json.loads(_engine.number_formats())}


def refused_by_grammar(report: dict[str, Any]) -> bool:
    """True when the report refuses the string, at its pointer, as a type error."""
    return any(
        e["pointer"] == "/cash_flows/1" and e["code"] == "FM-E001" and e["reason"] == "type"
        for e in report["errors"]
    )


def verdict(status: str, answer: Any) -> bool:
    """Accepted (True) or refused for its grammar (False); any other refusal is a defect."""
    if status == "ok":
        return True
    assert refused_by_grammar(answer), answer
    return False


# ---------------------------------------------------------------------------------------------
# The channels
# ---------------------------------------------------------------------------------------------


def via_pattern(number_format: str, text: str) -> bool:
    pattern = engine_formats()[number_format]["pattern"]
    return jsonschema.Draft202012Validator({"type": "string", "pattern": pattern}).is_valid(text)


def via_tool_schema(number_format: str, text: str) -> bool:
    (definition,) = [d for d in tools.definitions(number_format=number_format) if d["name"] == TOOL]
    return jsonschema.Draft202012Validator(definition["parameters"]).is_valid(arguments(text))


def via_core(number_format: str, text: str) -> bool:
    try:
        fm.run_json(METHOD, arguments(text), number_format=number_format)
    except fm.FairmarkError as err:
        return verdict("error", err.report)
    return True


def via_cli(number_format: str, text: str) -> bool:
    return verdict(
        *cli("run", METHOD, "--number-format", number_format, stdin=json.dumps(arguments(text)))
    )


def via_tool(number_format: str, text: str) -> bool:
    out = tools.dispatch(TOOL, arguments(text), number_format=number_format)
    return verdict(*(("error", out["error"]) if "error" in out else ("ok", out)))


def via_tool_text(number_format: str, text: str) -> bool:
    out = tools.dispatch(TOOL, json.dumps(arguments(text)), number_format=number_format)
    return verdict(*(("error", out["error"]) if "error" in out else ("ok", out)))


def via_mcp(number_format: str, texts: list[str]) -> list[bool]:
    """The verdicts of the MCP server configured with the format, one session for the corpus."""

    async def calls() -> list[bool]:
        server = mcp_server._build_server(number_format=number_format)
        async with mcp_in_process(server) as client:
            out = []
            for text in texts:
                result = await client.call_tool(TOOL, arguments(text))
                content = result.structured_content
                answer = ("error", content["error"]) if result.is_error else ("ok", content)
                out.append(verdict(*answer))
            return out

    return anyio.run(calls)


CHANNELS = {
    "core": via_core,
    "cli": via_cli,
    "tool": via_tool,
    "tool_text": via_tool_text,
    "tool_schema": via_tool_schema,
}


# ---------------------------------------------------------------------------------------------
# AC6 and AC31: one verdict per string
# ---------------------------------------------------------------------------------------------


@pytest.mark.parametrize("number_format", FORMATS)
def test_the_published_pattern_gives_the_expected_verdict(number_format: str) -> None:
    for text, accepted in CORPUS[number_format]:
        assert via_pattern(number_format, text) == accepted, (number_format, text)


@pytest.mark.parametrize("number_format", FORMATS)
@pytest.mark.parametrize("channel", sorted(CHANNELS))
def test_every_channel_gives_the_verdict_of_the_pattern(number_format: str, channel: str) -> None:
    for text, accepted in CORPUS[number_format]:
        assert CHANNELS[channel](number_format, text) == accepted, (number_format, channel, text)


@pytest.mark.parametrize("number_format", FORMATS)
def test_the_mcp_server_gives_the_verdict_of_the_pattern(number_format: str) -> None:
    texts = [text for text, _ in CORPUS[number_format]]
    expected = [accepted for _, accepted in CORPUS[number_format]]
    assert via_mcp(number_format, texts) == expected


def test_the_patterns_are_the_engines() -> None:
    # R7: one definition. The standard pattern is the G7 grammar; the Italian one is R35's.
    formats = engine_formats()
    assert list(formats) == ["standard", "it"]
    assert formats["standard"]["pattern"] == r"^-?\d+(\.\d+)?([eE][+-]?\d+)?$"
    assert formats["it"]["pattern"] == r"^-?([1-9]\d{0,2}(\.\d{3})+|\d+)(,\d+)?$"
    assert all(f["description"] for f in formats.values())


def test_the_italian_pattern_of_ac31() -> None:
    for text in ("1.000,5", "12500", "0,10"):
        assert via_pattern("it", text), text
        assert via_tool_schema("it", text), text
    assert not via_pattern("it", "1,000.5")
    assert not via_tool_schema("it", "1,000.5")


def test_italian_strings_read_the_values_of_their_standard_form() -> None:
    # R35 and R37: the same value and the same input hash as the standard writing.
    pairs = [("1.000,5", "1000.5"), ("12.500", "12500"), ("0,10", "0.10"), ("-1.234,5", "-1234.5")]
    for italian, standard in pairs:
        it = fm.run_json(METHOD, arguments(italian), number_format="it")
        std = fm.run_json(METHOD, arguments(standard), number_format="standard")
        assert it["value"] == std["value"], italian
        assert it["meta"]["input_hash"] == std["meta"]["input_hash"], italian
