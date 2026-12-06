"""The run option `number_format` on every channel (SPEC-0014 R34 to R38, AC29 and AC30).

The core alone reads the option; every channel passes it as text. The same input, written in
the declared format, gives the same envelope through `fairmark.run`, `fairmark.run_json`, a
method helper, the CLI `--number-format`, the MCP server started with `--number-format` (stdio
and Streamable HTTP), the function-calling tools built for the format, their `toolset` and
LangChain; a refused input gives the same error report. An unknown format is the core's
`FM-E001` `enum` report, with `pointer` null, on every channel.
"""

from __future__ import annotations

import json
from collections.abc import Callable
from decimal import Decimal
from typing import Any

import anyio
import pytest

import fairmark as fm
from fairmark import tools

pytest.importorskip("mcp")
from channels import canonical, cli, mcp_answer, mcp_http, mcp_stdio

from fairmark import mcp_server

Answer = tuple[str, Any]

METHOD = "tvm.npv"
TOOL = tools.tool_name(METHOD)

# The same input written in each format, and an input each format refuses for its grammar.
INPUTS: dict[str, dict[str, Any]] = {
    "standard": {"rate": "0.1", "cash_flows": ["-1000", "600", "700.5"]},
    "it": {"rate": "0,1", "cash_flows": ["-1.000", "600", "700,5"]},
}
REFUSED: dict[str, dict[str, Any]] = {
    "standard": {"rate": "0.1", "cash_flows": ["-1.000,5", "600"]},
    "it": {"rate": "0,1", "cash_flows": ["-1,000.5", "600"]},
}
FORMATS = sorted(INPUTS)


def python_call(call: Callable[[], Any]) -> Answer:
    try:
        out = call()
    except fm.FairmarkError as err:
        return "error", err.report
    return "ok", out.raw if isinstance(out, fm.Result) else out


def dispatched(out: dict[str, Any]) -> Answer:
    return ("error", out["error"]) if "error" in out else ("ok", out)


# ---------------------------------------------------------------------------------------------
# The channels: each runs `inputs` through tvm.npv in `number_format`
# ---------------------------------------------------------------------------------------------


def via_run(number_format: str, inputs: dict[str, Any]) -> Answer:
    return python_call(lambda: fm.run(METHOD, inputs, number_format=number_format))


def via_run_json(number_format: str, inputs: dict[str, Any]) -> Answer:
    return python_call(lambda: fm.run_json(METHOD, inputs, number_format=number_format))


def via_run_json_text(number_format: str, inputs: dict[str, Any]) -> Answer:
    return python_call(lambda: fm.run_json(METHOD, json.dumps(inputs), number_format=number_format))


def via_helper(number_format: str, inputs: dict[str, Any]) -> Answer:
    return python_call(
        lambda: fm.tvm.npv(inputs["rate"], inputs["cash_flows"], number_format=number_format)
    )


def via_cli(number_format: str, inputs: dict[str, Any]) -> Answer:
    return cli("run", METHOD, "--number-format", number_format, stdin=json.dumps(inputs))


def via_dispatch(number_format: str, inputs: dict[str, Any]) -> Answer:
    return dispatched(tools.dispatch(TOOL, inputs, number_format=number_format))


def via_dispatch_text(number_format: str, inputs: dict[str, Any]) -> Answer:
    return dispatched(tools.dispatch(TOOL, json.dumps(inputs), number_format=number_format))


def via_toolset(number_format: str, inputs: dict[str, Any]) -> Answer:
    return dispatched(tools.toolset(number_format=number_format).dispatch(TOOL, inputs))


def via_langchain(number_format: str, inputs: dict[str, Any]) -> Answer:
    pytest.importorskip("langchain_core")
    (tool,) = [t for t in tools.langchain(number_format=number_format) if t.name == TOOL]
    return dispatched(json.loads(tool.invoke(inputs)))


def via_mcp_in_process(number_format: str, inputs: dict[str, Any]) -> Answer:
    from mcp import Client

    async def call() -> Any:
        async with Client(mcp_server._build_server(number_format=number_format)) as client:
            return await client.call_tool(TOOL, inputs)

    return mcp_answer(anyio.run(call))


def via_mcp_stdio(number_format: str, inputs: dict[str, Any]) -> Answer:
    async def call() -> Any:
        async with mcp_stdio("--number-format", number_format) as client:
            return await client.call_tool(TOOL, inputs)

    return mcp_answer(anyio.run(call))


def via_mcp_http(number_format: str, inputs: dict[str, Any]) -> Answer:
    async def call() -> Any:
        async with mcp_http("--number-format", number_format) as client:
            return await client.call_tool(TOOL, inputs)

    return mcp_answer(anyio.run(call))


CHANNELS: dict[str, Callable[[str, dict[str, Any]], Answer]] = {
    "run": via_run,
    "run_json": via_run_json,
    "run_json_text": via_run_json_text,
    "helper": via_helper,
    "cli": via_cli,
    "dispatch": via_dispatch,
    "dispatch_text": via_dispatch_text,
    "toolset": via_toolset,
    "langchain": via_langchain,
    "mcp_in_process": via_mcp_in_process,
    "mcp_stdio": via_mcp_stdio,
    "mcp_http": via_mcp_http,
}


# ---------------------------------------------------------------------------------------------
# AC30: the same envelope and the same error report on every channel, in each format
# ---------------------------------------------------------------------------------------------


@pytest.fixture(scope="module")
def reference() -> dict[tuple[str, str], Answer]:
    """The answer of `fairmark.run_json` for every format and input kind."""
    out = {}
    for number_format in FORMATS:
        out[number_format, "ok"] = via_run_json(number_format, INPUTS[number_format])
        out[number_format, "error"] = via_run_json(number_format, REFUSED[number_format])
    return out


@pytest.mark.parametrize("channel", sorted(CHANNELS))
@pytest.mark.parametrize("number_format", FORMATS)
def test_every_channel_returns_the_same_envelope(
    reference: dict[tuple[str, str], Answer], number_format: str, channel: str
) -> None:
    answer = CHANNELS[channel](number_format, INPUTS[number_format])
    assert answer[0] == "ok", answer
    assert canonical(answer) == canonical(reference[number_format, "ok"])
    # R36: every channel records the format the input was read in.
    assert answer[1]["meta"]["number_format"] == number_format


@pytest.mark.parametrize("channel", sorted(CHANNELS))
@pytest.mark.parametrize("number_format", FORMATS)
def test_every_channel_returns_the_same_error_report(
    reference: dict[tuple[str, str], Answer], number_format: str, channel: str
) -> None:
    answer = CHANNELS[channel](number_format, REFUSED[number_format])
    assert answer[0] == "error", answer
    assert canonical(answer) == canonical(reference[number_format, "error"])
    assert answer[1]["pointer"] == "/cash_flows/0"
    assert answer[1]["reason"] == "type"


def test_the_two_formats_give_the_same_values(reference: dict[tuple[str, str], Answer]) -> None:
    # R37 and AC27: the values read, so the value and the input hash, are the same; the
    # Italian run reports its convention.
    standard, italian = reference["standard", "ok"][1], reference["it", "ok"][1]
    assert italian["value"] == standard["value"]
    assert italian["meta"]["input_hash"] == standard["meta"]["input_hash"]
    assert (
        "numbers read in the Italian format (number_format it)"
        in (italian["explain"]["conventions"])
    )
    assert not any("number_format" in c for c in standard["explain"]["conventions"])
    # AC27 and AC28: only the conventions and `meta.number_format` differ.
    assert (italian["meta"]["number_format"], standard["meta"]["number_format"]) == (
        "it",
        "standard",
    )
    same = [
        {
            **r,
            "explain": {**r["explain"], "conventions": None},
            "meta": {**r["meta"], "number_format": None},
        }
        for r in (italian, standard)
    ]
    assert same[0] == same[1]


def test_without_the_option_the_format_is_standard() -> None:
    inputs = INPUTS["standard"]
    assert fm.run_json(METHOD, inputs) == fm.run_json(METHOD, inputs, number_format="standard")
    assert tools.dispatch(TOOL, inputs) == tools.dispatch(TOOL, inputs, number_format="standard")
    assert cli("run", METHOD, stdin=json.dumps(inputs)) == via_cli("standard", inputs)


# ---------------------------------------------------------------------------------------------
# Python values under the Italian format: a Decimal or a float is a value, never a text read
# in the format
# ---------------------------------------------------------------------------------------------


def test_python_numbers_keep_their_value_under_it() -> None:
    # Decimal("1.500") is one and a half: sent as text, the Italian grammar would read 1500.
    exact = {"rate": Decimal("0"), "cash_flows": [Decimal("1.500"), Decimal("-0.25")]}
    out = fm.run_json(METHOD, exact, number_format="it")
    assert Decimal(out["value"]["npv"]) == Decimal("1.25")
    assert fm.run(METHOD, exact, number_format="it").npv == Decimal("1.25")
    assert fm.tvm.npv(0, [Decimal("1.500"), 2], number_format="it").npv == Decimal("3.5")
    # A float keeps its value and its warning FM-W017.
    out = fm.run_json(METHOD, {"rate": "0", "cash_flows": [1.125]}, number_format="it")
    assert Decimal(out["value"]["npv"]) == Decimal("1.125")
    assert [w["code"] for w in out["diagnostics"]["warnings"]] == ["FM-W017"]
    # Function calling: a JSON number of the arguments is a number in every format.
    out = tools.dispatch(TOOL, '{"rate": 0, "cash_flows": [1.500]}', number_format="it")
    assert Decimal(out["value"]["npv"]) == Decimal("1.5")


def test_python_numbers_under_standard_are_sent_as_before() -> None:
    exact = {"rate": Decimal("0"), "cash_flows": [Decimal("1.500")]}
    assert fm.run_json(METHOD, exact) == fm.run_json(METHOD, {"rate": "0", "cash_flows": ["1.500"]})


def test_python_number_subclasses_are_written_as_numbers() -> None:
    """A subclass of `float` (a numpy or pandas value) is a JSON number in every format."""

    class Measured(float):
        def __repr__(self) -> str:
            return f"Measured({float(self)!r})"

    plain = fm.run_json(METHOD, {"rate": "0.1", "cash_flows": [-100, 50.5]})
    for number_format, rate in (("standard", "0.1"), ("it", "0,1")):
        inputs = {"rate": rate, "cash_flows": [-100, Measured(50.5)]}
        out = fm.run_json(METHOD, inputs, number_format=number_format)
        assert out["value"] == plain["value"], number_format
        assert out["meta"]["input_hash"] == plain["meta"]["input_hash"], number_format
        assert [w["pointer"] for w in out["diagnostics"]["warnings"]] == ["/cash_flows/1"]


# An analysis: `base_input` is read in the declared format too, so the same values written in
# either format, or held as `Decimal`, give one value and one input hash (R37, AC30).
GOAL_SEEK = "analysis.goal_seek"
GOAL_SEEK_INPUTS: dict[str, dict[str, Any]] = {
    number_format: {
        "method": "tvm.future_value",
        "base_input": {"payment": "2000", "rate": rate, "periods": 35, "timing": "due"},
        "variable_pointer": "/rate",
        "output_pointer": "/future_value",
        "target": "80000",
        "bracket": [low, high],
    }
    for number_format, rate, low, high in (
        ("standard", "0.05", "0.001", "0.05"),
        ("it", "0,05", "0,001", "0,05"),
    )
}
GOAL_SEEK_DECIMALS: dict[str, Any] = {
    "method": "tvm.future_value",
    "base_input": {
        "payment": Decimal("2000"),
        "rate": Decimal("0.05"),
        "periods": 35,
        "timing": "due",
    },
    "variable_pointer": "/rate",
    "output_pointer": "/future_value",
    "target": Decimal("80000"),
    "bracket": [Decimal("0.001"), Decimal("0.05")],
}


def test_an_analysis_gives_one_value_and_hash_in_every_format_and_channel() -> None:
    goal_seek_tool = tools.tool_name(GOAL_SEEK)
    answers: dict[str, Answer] = {}
    for number_format in FORMATS:
        text = GOAL_SEEK_INPUTS[number_format]
        answers[f"run_json {number_format}"] = python_call(
            lambda: fm.run_json(GOAL_SEEK, text, number_format=number_format)  # noqa: B023
        )
        answers[f"decimals {number_format}"] = python_call(
            lambda: fm.run_json(GOAL_SEEK, GOAL_SEEK_DECIMALS, number_format=number_format)  # noqa: B023
        )
        answers[f"cli {number_format}"] = cli(
            "run", GOAL_SEEK, "--number-format", number_format, stdin=json.dumps(text)
        )
        answers[f"dispatch {number_format}"] = dispatched(
            tools.dispatch(goal_seek_tool, text, number_format=number_format)
        )
    for name, (status, out) in answers.items():
        assert status == "ok", (name, out)
    hashes = {name: out["meta"]["input_hash"] for name, (_, out) in answers.items()}
    values = {name: canonical(out["value"]) for name, (_, out) in answers.items()}
    assert len(set(hashes.values())) == 1, hashes
    assert len(set(values.values())) == 1, values


# ---------------------------------------------------------------------------------------------
# AC29: an unknown format is FM-E001 `enum`, pointer null, on every channel
# ---------------------------------------------------------------------------------------------


def unknown_format_answers() -> dict[str, Answer]:
    inputs = INPUTS["standard"]
    out = {
        name: channel("fr", inputs)
        for name, channel in CHANNELS.items()
        if name not in {"toolset", "langchain", "mcp_in_process", "mcp_stdio", "mcp_http"}
    }
    # The tools and the MCP server fix the format at configuration: an unknown one is refused
    # when they are built, with the same report.
    for name, build in {
        "definitions": lambda: tools.definitions(number_format="fr"),
        "anthropic": lambda: tools.anthropic(number_format="fr"),
        "openai": lambda: tools.openai(number_format="fr"),
        "openai_responses": lambda: tools.openai_responses(number_format="fr"),
        "gemini": lambda: tools.gemini(number_format="fr"),
        "for_provider": lambda: tools.for_provider("ollama", number_format="fr"),
        "toolset": lambda: tools.toolset(number_format="fr"),
        "mcp_server": lambda: mcp_server._build_server(number_format="fr"),
    }.items():
        with pytest.raises(fm.FairmarkError) as err:
            build()
        out[name] = "error", err.value.report
    return out


def test_an_unknown_format_is_refused_on_every_channel() -> None:
    got = unknown_format_answers()
    assert len({canonical(answer) for answer in got.values()}) == 1, got
    status, report = got["run"]
    assert status == "error"
    assert report["code"] == "FM-E001"
    assert report["reason"] == "enum"
    assert report["pointer"] is None
    assert report["expected"] == ["standard", "it"]


def test_langchain_refuses_an_unknown_format() -> None:
    pytest.importorskip("langchain_core")
    with pytest.raises(fm.FairmarkError) as err:
        tools.langchain(number_format="fr")
    assert canonical(err.value.report) == canonical(via_run("fr", INPUTS["standard"])[1])


def test_the_mcp_server_stops_at_start_with_the_report(
    capsys: pytest.CaptureFixture[str],
) -> None:
    with pytest.raises(SystemExit) as stop:
        mcp_server.parse_args(["--number-format", "fr"])
    assert stop.value.code != 0
    # argparse prints "fairmark-mcp: error: argument --number-format: <message>"; the message
    # is the report as JSON.
    printed = capsys.readouterr().err
    printed = printed[printed.index('{"error"') :]
    report = via_run("fr", INPUTS["standard"])[1]
    assert canonical(json.loads(printed)) == canonical({"error": report})


def test_the_mcp_command_line_takes_the_format() -> None:
    assert mcp_server.parse_args([]).number_format == "standard"
    assert mcp_server.parse_args(["--number-format", "it"]).number_format == "it"
