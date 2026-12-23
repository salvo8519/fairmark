"""A Python float is reported on every Python channel (SPEC-0014 R33, AC22 to AC25).

A float given to `fairmark.run`, `fairmark.run_json` or a method helper is read from its
shortest decimal text, as before, and its JSON pointer reaches the engine in the run option
`binary_floats`: the engine adds warning FM-W017 there, as it does for function calling given a
mapping and LangChain (the MCP server reads the arguments text, ADR 0022). An `int`, a
`Decimal` and a `str` raise nothing.
"""

from __future__ import annotations

import copy
import json
from decimal import Decimal
from typing import Any

import pytest

import fairmark as fm
from fairmark import tools

METHOD = "dcf.fcff"

# Damodaran Illustration 15.3 (Amgen), the input of the golden case
# `tests/golden/dcf.fcff/damodaran-amgen-reference-precision.yaml`, every decimal as text.
BASE: dict[str, Any] = {
    "stages": [
        {"periods": 5, "projection": "given", "flows": ["719", "813", "919", "1040", "1176"]},
        {"periods": 5, "projection": "given", "flows": ["1498", "1851", "2226", "2611", "2991"]},
    ],
    "cash_flow_terms": "nominal",
    "discount_rate_terms": "nominal",
    "wacc_per_period": [
        "0.1076",
        "0.1076",
        "0.1076",
        "0.1076",
        "0.1076",
        "0.1038",
        "0.1000",
        "0.0962",
        "0.0924",
        "0.0886",
    ],
    "terminal_wacc": "0.0886",
    "timing": "end_of_period",
    "terminal": {
        "tv.gordon": {
            "growth": "0.05",
            "first_flow": "normalised_next_flow",
            "normalised_next_flow": "3140",
        }
    },
    "net_financial_position": {"gross_debt": "323", "cash": "2029"},
}

# Each position: its JSON pointer, the path to it in the input, and the value as a float.
NESTED = ("/terminal/tv.gordon/growth", ("terminal", "tv.gordon", "growth"), 0.05)  # AC22
ELEMENT = ("/wacc_per_period/2", ("wacc_per_period", 2), 0.1076)  # AC23
POSITIONS = [NESTED, ELEMENT]
IDS = ["nested", "array-element"]


def with_value(path: tuple[Any, ...], value: Any) -> dict[str, Any]:
    """The base input with `value` at `path`."""
    inputs = copy.deepcopy(BASE)
    node: Any = inputs
    for step in path[:-1]:
        node = node[step]
    node[path[-1]] = value
    return inputs


def by_run(inputs: dict[str, Any]) -> dict[str, Any]:
    return fm.run(METHOD, inputs).raw


def by_run_json(inputs: dict[str, Any]) -> dict[str, Any]:
    return fm.run_json(METHOD, inputs)


def by_helper(inputs: dict[str, Any]) -> dict[str, Any]:
    return fm.dcf.fcff(**inputs).raw


SDK = [by_run, by_run_json, by_helper]
SDK_IDS = ["run", "run_json", "helper"]


def float_pointers(envelope: dict[str, Any]) -> list[str]:
    return [w["pointer"] for w in envelope["diagnostics"]["warnings"] if w["code"] == "FM-W017"]


def without_float_warning(envelope: dict[str, Any]) -> dict[str, Any]:
    """The envelope with its FM-W017 warnings and their echo in the conventions removed."""
    out = copy.deepcopy(envelope)
    out["diagnostics"]["warnings"] = [
        w for w in out["diagnostics"]["warnings"] if w["code"] != "FM-W017"
    ]
    out["explain"]["conventions"] = [
        c for c in out["explain"]["conventions"] if not c.startswith("warning FM-W017")
    ]
    return out


@pytest.mark.parametrize("channel", SDK, ids=SDK_IDS)
@pytest.mark.parametrize(("pointer", "path", "number"), POSITIONS, ids=IDS)
def test_a_float_raises_one_warning_at_its_pointer(
    channel: Any, pointer: str, path: tuple[Any, ...], number: float
) -> None:
    """AC22, AC23: one FM-W017 at the pointer of the float, echoed in the conventions."""
    out = channel(with_value(path, number))
    assert float_pointers(out) == [pointer]
    echoed = [c for c in out["explain"]["conventions"] if c.startswith("warning FM-W017")]
    assert len(echoed) == 1 and f"`{pointer}`" in echoed[0]


@pytest.mark.parametrize("channel", SDK, ids=SDK_IDS)
def test_every_float_of_the_input_is_reported(channel: Any) -> None:
    """A nested float and an array element in one input: one FM-W017 each, by pointer."""
    inputs = with_value(NESTED[1], NESTED[2])
    inputs["wacc_per_period"][2] = ELEMENT[2]
    assert float_pointers(channel(inputs)) == [NESTED[0], ELEMENT[0]]


@pytest.mark.parametrize("channel", SDK, ids=SDK_IDS)
@pytest.mark.parametrize(("pointer", "path", "number"), POSITIONS, ids=IDS)
def test_the_float_is_read_from_its_shortest_decimal_text(
    channel: Any, pointer: str, path: tuple[Any, ...], number: float
) -> None:
    """AC24: the same value and input hash as the shortest decimal text; only FM-W017 added."""
    text = channel(with_value(path, repr(number)))
    floated = channel(with_value(path, number))
    assert floated["value"] == text["value"]
    assert floated["meta"]["input_hash"] == text["meta"]["input_hash"]
    assert without_float_warning(floated) == text


@pytest.mark.parametrize("channel", SDK, ids=SDK_IDS)
@pytest.mark.parametrize(("pointer", "path", "number"), POSITIONS, ids=IDS)
@pytest.mark.parametrize("kind", [Decimal, str], ids=["Decimal", "str"])
def test_a_decimal_or_a_string_raises_nothing(
    channel: Any, pointer: str, path: tuple[Any, ...], number: float, kind: Any
) -> None:
    """AC24: a `Decimal` and a `str` in the same position raise no warning."""
    out = channel(with_value(path, kind(repr(number))))
    assert float_pointers(out) == []
    assert (
        out["meta"]["input_hash"] == channel(with_value(path, repr(number)))["meta"]["input_hash"]
    )


@pytest.mark.parametrize("channel", SDK, ids=SDK_IDS)
@pytest.mark.parametrize(
    "path",
    [("terminal", "tv.gordon", "normalised_next_flow"), ("stages", 0, "flows", 2)],
    ids=["nested", "array-element"],
)
def test_an_int_raises_nothing(channel: Any, path: tuple[Any, ...]) -> None:
    """AC24: an `int` in a decimal field, nested or an array element, raises no warning and
    gives the value and input hash of the same number as text."""
    node: Any = BASE
    for step in path:
        node = node[step]
    out = channel(with_value(path, int(node)))
    plain = channel(BASE)
    assert float_pointers(out) == []
    assert out["value"] == plain["value"]
    assert out["meta"]["input_hash"] == plain["meta"]["input_hash"]


def test_json_text_carries_no_float() -> None:
    """A JSON number in input text is read exactly (ADR 0014 G7): no float, no FM-W017."""
    text = json.dumps(with_value(NESTED[1], 0.05))
    assert float_pointers(fm.run_json(METHOD, text)) == []


def test_given_pointers_are_merged_with_the_floats_found() -> None:
    """`binary_floats` given to `run_json` is merged with the floats of the mapping, each once."""
    inputs = with_value(NESTED[1], NESTED[2])
    for given in ([NESTED[0], ELEMENT[0]], [ELEMENT[0], NESTED[0]]):
        out = fm.run_json(METHOD, inputs, binary_floats=given)
        assert float_pointers(out) == [NESTED[0], ELEMENT[0]]


def test_a_float_in_a_tuple_is_reported() -> None:
    """A tuple is sent as a JSON array: its float elements are reported like a list's."""
    out = fm.run_json("tvm.npv", {"rate": "0.1", "cash_flows": ("-100", 60.5, "60.5")})
    assert float_pointers(out) == ["/cash_flows/1"]


# ------------------------------------------------------------ the same on every channel (AC25)


def by_dispatch(inputs: dict[str, Any]) -> dict[str, Any]:
    return tools.dispatch(tools.tool_name(METHOD), inputs)


def by_langchain(inputs: dict[str, Any]) -> dict[str, Any]:
    pytest.importorskip("langchain_core")
    tool = {t.name: t for t in tools.langchain()}[tools.tool_name(METHOD)]
    out: dict[str, Any] = json.loads(tool.invoke(inputs))
    return out


# The MCP server is not among them: it reads its arguments from the request text, so a JSON
# number reaches the engine exactly and no float arrives (ADR 0022; SPEC-0014 AC25 as amended;
# `test_mcp_reads_a_fractional_number_exactly` in test_adapter_consistency.py).
CHANNELS = [by_dispatch, by_langchain]
CHANNEL_IDS = ["function-calling", "langchain"]


@pytest.mark.parametrize("channel", CHANNELS, ids=CHANNEL_IDS)
def test_every_channel_reports_the_same_floats(channel: Any) -> None:
    """AC25: the same floats give the same warnings and conventions on every channel."""
    inputs = with_value(NESTED[1], NESTED[2])
    inputs["wacc_per_period"][2] = ELEMENT[2]
    sdk = fm.run_json(METHOD, copy.deepcopy(inputs))
    out = channel(copy.deepcopy(inputs))
    assert float_pointers(sdk) == sorted([ELEMENT[0], NESTED[0]])
    assert out["diagnostics"]["warnings"] == sdk["diagnostics"]["warnings"]
    assert out["explain"]["conventions"] == sdk["explain"]["conventions"]
    assert out["value"] == sdk["value"]


@pytest.mark.parametrize("number", [float("nan"), float("inf"), float("-inf")])
def test_a_non_finite_float_is_refused_at_its_pointer(number: float) -> None:
    """A NaN or an infinity is not a number Fairmark reads: it is refused with FM-E001 at its
    pointer, as a value outside the number grammar, never as a text that is not JSON."""
    with pytest.raises(fm.FairmarkError) as caught:
        fm.run_json("tvm.npv", {"rate": "0.1", "cash_flows": ["-100", number]})
    assert caught.value.code == "FM-E001"
    assert caught.value.pointer == "/cash_flows/1"
