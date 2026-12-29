"""The structured error report in every adapter (ADR 0014 G5, issue #258)."""

from __future__ import annotations

import ast
import json
from decimal import Decimal
from pathlib import Path
from typing import Any

import pytest

import fairmark as fm
from fairmark import _core, mcp_server, tools

BAD_LOAN = {
    "principal": "0",
    "number_of_instalments": 0,
    "timing": "ordinary",
    "periodic_rate": "0.01",
    "regime": "analytical",
}


def test_python_error_exposes_the_report() -> None:
    with pytest.raises(fm.FairmarkError) as caught:
        fm.run("loans.instalment", BAD_LOAN)
    err = caught.value
    assert err.code == "FM-E001"
    # Canonical order of the entries (issue #370): by pointer, then code, then message.
    assert err.pointer == "/number_of_instalments"
    assert err.reason == "range"
    assert err.expected == ["a whole number from 1 to 10000"]
    assert [e.pointer for e in err.errors] == ["/number_of_instalments", "/principal"]
    assert err.errors[0] is err
    assert err.errors[1].errors == [err.errors[1]]
    assert err.report["errors"][1]["reason"] == "range"
    assert err.errors[1].expected == ["an amount greater than 0"]


def test_missing_any_of_and_pointers() -> None:
    with pytest.raises(fm.FairmarkError) as caught:
        fm.run("ratios.liquidity", {"balances": "closing", "closing": {"current_liabilities": "0"}})
    assert caught.value.code == "FM-E027"
    assert caught.value.missing_any_of == [["/closing/cash"], ["/closing/current_assets"]]
    with pytest.raises(fm.FairmarkError) as caught:
        fm.run("tvm.npv", {"rate": "0.1", "period_rates": ["0.1"], "cash_flows": [1]})
    assert caught.value.code == "FM-E001"
    assert caught.value.reason == "unknown_field"
    assert caught.value.pointer == "/period_rates"
    assert caught.value.expected == ["rate", "cash_flows"]


def test_message_and_code_are_unchanged_for_old_clients() -> None:
    with pytest.raises(fm.FairmarkError) as caught:
        fm.run("tvm.npv", {"rate": "0.1"})
    assert str(caught.value) == (
        "FM-E001: invalid input at `/cash_flows`: missing required field `cash_flows`; add it"
    )
    assert caught.value.fix == "add the required field `cash_flows`"


def test_dispatch_returns_the_whole_report() -> None:
    out = tools.dispatch(tools.tool_name("loans.instalment"), BAD_LOAN)
    error = out["error"]
    for key in ("code", "message", "pointer", "pointers", "reason", "expected", "fix", "errors"):
        assert key in error, key
    assert len(error["errors"]) == 2


def test_dispatch_reports_python_side_errors_in_the_same_shape() -> None:
    out = tools.dispatch(tools.tool_name("tvm.npv"), "{not json")
    assert out["error"]["reason"] == "syntax"
    assert out["error"]["pointer"] is None
    assert out["error"]["errors"][0]["code"] == "FM-E001"
    unknown = tools.dispatch("other_tool", {})["error"]
    assert unknown["code"] == "FM-E007" and unknown["errors"][0]["code"] == "FM-E007"
    assert unknown["reason"] == "enum"
    assert tools.tool_name("tvm.npv") in unknown["expected"]


def test_mcp_returns_the_report_as_structured_content() -> None:
    result = mcp_server.call_tool(tools.tool_name("loans.instalment"), BAD_LOAN)
    assert result.is_error
    error = result.structured_content["error"]
    assert error["pointer"] == "/number_of_instalments"
    assert json.loads(result.content[0].text)["error"]["errors"][1]["pointer"] == "/principal"


def test_result_schema_validates_the_error_document() -> None:
    jsonschema = pytest.importorskip("jsonschema")
    schema = fm.result_schema("loans.instalment")
    out = tools.dispatch(tools.tool_name("loans.instalment"), BAD_LOAN)
    validator = jsonschema.Draft202012Validator(
        {**schema, "$ref": schema["x-fairmark-error"]}
        | {"properties": {}, "required": [], "type": "object"}
    )
    errors = [e.message for e in validator.iter_errors(out)]
    assert not errors, errors


@pytest.mark.parametrize("text", ["1E-7", "1e-07", "1E+3", "-0E-8", "0.10", "2", "5e2"])
def test_decimal_strings_with_a_signed_exponent_are_read(text: str) -> None:
    # ADR 0014 G7: an exponent may carry a sign, as main read it before the grammar check.
    result = fm.run("tvm.npv", {"rate": text, "cash_flows": ["-100", "60", "60"]})
    assert result.value["npv"]


@pytest.mark.parametrize("text", ["+0.1", ".1", "1.", "1_000", "1e", "1E-"])
def test_decimal_strings_outside_the_grammar_are_refused(text: str) -> None:
    with pytest.raises(fm.FairmarkError) as caught:
        fm.run("tvm.npv", {"rate": text, "cash_flows": ["-100", "60", "60"]})
    assert caught.value.pointer == "/rate"
    assert caught.value.reason == "type"


@pytest.mark.parametrize(
    "value", [Decimal("1E-7"), Decimal("1E+3"), Decimal("-0E-8"), Decimal("1.2345E+2")]
)
def test_decimals_with_an_exponent_reach_the_engine_exactly(value: Decimal) -> None:
    result = fm.run("tvm.npv", {"rate": value, "cash_flows": ["-100", "60", "60"]})
    assert Decimal(result.value["npv"]) == Decimal(
        fm.run("tvm.npv", {"rate": format(value, "f"), "cash_flows": ["-100", "60", "60"]}).value[
            "npv"
        ]
    )


def _shape(node: Any) -> Any:
    """The shape of a report: its keys, with the JSON type of each value; lists of entries by
    the shape of their entries."""
    if isinstance(node, dict):
        return {k: _shape(v) for k, v in node.items()}
    if isinstance(node, list):
        return [_shape(v) for v in node if isinstance(v, dict)]
    return type(node).__name__


def test_adapter_errors_have_the_shape_of_the_engine_report() -> None:
    """Issue #405: an error the Python layer raises itself has the keys, the order and the value
    types of the engine's own report of an error of the same kind (malformed JSON)."""
    with pytest.raises(fm.FairmarkError) as caught:
        _core._run_text("tvm.npv", "{")
    engine = caught.value.report
    assert engine["reason"] == "syntax"
    adapter = _core._adapter_error(
        "FM-E001", "m", reason="syntax", fix="send one JSON object"
    ).report
    assert list(adapter) == list(engine)
    assert list(adapter["errors"][0]) == list(engine["errors"][0])
    assert _shape(adapter) == _shape(engine)
    dispatched = tools.dispatch(tools.tool_name("tvm.npv"), "{not json")["error"]
    assert _shape(dispatched) == _shape(engine)
    unknown = tools.dispatch("other_tool", {})["error"]
    assert list(unknown) == list(engine)


def test_adapter_error_refuses_a_field_outside_the_report() -> None:
    with pytest.raises(TypeError, match="not_a_field"):
        _core._adapter_error("FM-E001", "m", not_a_field=1)
    with pytest.raises(TypeError, match="code"):
        _core._adapter_error("FM-E001", "m", code="FM-E002")


def test_entry_shape_fails_loudly_without_the_schema(monkeypatch: pytest.MonkeyPatch) -> None:
    """Code review of #524, S1: a schema that cannot be read is an `AssertionError` naming the
    cause, never a recursion through `FairmarkError` nor an `IndexError`."""

    def refuse(method: str) -> str:
        raise _core._engine.EngineError('{"code": "FM-E007", "message": "unknown method"}')

    _core._entry_shape.cache_clear()
    try:
        monkeypatch.setattr(_core._engine, "result_schema", refuse)
        with pytest.raises(AssertionError, match=r"error report schema unavailable: .*FM-E007"):
            _core._adapter_error("FM-E001", "m")
        monkeypatch.undo()
        monkeypatch.setattr(_core._engine, "methods", lambda: "[]")
        with pytest.raises(AssertionError, match=r"error report schema unavailable: .*no method"):
            _core._adapter_error("FM-E001", "m")
    finally:
        monkeypatch.undo()
        _core._entry_shape.cache_clear()
    assert _core._adapter_error("FM-E001", "m").report["pointer"] is None


def test_adapter_error_codes_are_error_codes_of_the_catalogue() -> None:
    """Code review of #524, N2: every code the Python layer raises through `_adapter_error` is
    an error code of the engine's catalogue."""
    package = Path(_core.__file__).parent
    found = set()
    for path in package.glob("*.py"):
        for node in ast.walk(ast.parse(path.read_text(encoding="utf-8"))):
            if (
                isinstance(node, ast.Call)
                and isinstance(node.func, ast.Name)
                and node.func.id == "_adapter_error"
            ):
                code = node.args[0]
                assert isinstance(code, ast.Constant), f"{path.name}:{node.lineno}"
                found.add(code.value)
    catalogue = {e["code"] for e in fm.codes(kind="error")["entries"]}
    assert found >= {"FM-E001", "FM-E007", "FM-E012"}, found
    assert found <= catalogue, found - catalogue
