"""One behaviour across adapters (issue #286, constitution IV: adapters translate, never compute).

The same input text, given to the Rust core and to every adapter, gives the same document: the
result envelope, or the error report as every adapter returns it, ``{"error": <report>}``.

The reference is the Rust core, ``fairmark_core::run_with``, reached through the bridge
``fairmark._engine.run`` (``crates/fairmark-py``: it calls the core and writes its JSON with
``serde_json``, nothing else). An error of the core is the JSON report it raises, wrapped as
``{"error": <report>}`` with the report's text unchanged.

"Byte-equivalent" means equal after :func:`wire`: the JSON document as a sequence of tokens,
with the order of the keys, every string by its value, every number literal as written
(``"1.50"`` and ``1.50`` and ``1.5`` all differ) and every literal. Two things are ignored:
whitespace between tokens, because the CLI prints indented JSON and the bridge compact JSON,
and the escape form of a character in a string (``\\u00e9`` or ``é``), because Python and Rust
escape differently and a JSON reader gives the same string. What each adapter
is compared on, and what is removed before the comparison:

- Python SDK: ``run_json(method, text)``, ``run(method, text).to_json()`` and
  ``run_json(method, mapping)`` with the input as a mapping; an error is the
  ``FairmarkError.report``. Nothing is removed.
- Area helpers (``fairmark.tvm.npv`` and the others): ``Result.to_json()`` of the helper called
  with the fields of the input as keyword arguments, for every case where the helper sends the
  input unchanged (checked by capturing the payload it builds): 457 cases, every area module. A
  helper that reshapes its arguments (dated flows given as pairs, a terminal value technique of
  `fairmark.dcf`) is not compared here; its own tests cover it.
- Function calling: ``tools.dispatch(name, text)`` and ``tools.dispatch(name, mapping)``.
  Nothing is removed: the result is the envelope or ``{"error": <report>}``. The mapping forms
  (here and in the SDK) are compared for every input a JSON reader keeps unchanged, as for MCP.
- MCP server: the tool call is parsed by the MCP SDK's own request model from the JSON-RPC
  ``params`` text, handled in process by the registered ``tools/call`` handler of the server
  (no transport) and written by the SDK's model as it goes on the wire. The transport wrapper
  is removed: ``structuredContent`` and the text of ``content[0]`` are each compared, and
  ``isError`` must be true exactly when the core refused the input. Only the inputs the MCP SDK
  reads unchanged are sent (:func:`mcp_safe`): a JSON object, with no fractional or exponent
  number, no ``-0``, no repeated key and no ``NaN``. The SDK reads the JSON before Fairmark sees
  it: a fractional number becomes a binary float, which the engine reports as warning FM-W017
  by design (SPEC-0014 R33, its own test below); ``-0`` becomes ``0``, a repeated key keeps its
  last value, ``NaN`` is accepted and ``1e400`` becomes infinity (sent as ``10**400``). These
  are limits of the transport's JSON reader, not of the adapter (``docs/en/guides/mcp.md``).
  Every golden input is sent.
- CLI: ``fairmark run <method>`` with the text on stdin, as a process; stdout when the exit
  status is 0, stderr otherwise, and the status must be 0 exactly when the core accepted the
  input.

Inputs: every golden case (``tests/golden``, value and error cases), and an error corpus,
since the repository has no fuzz corpus of inputs: a seeded generator of malformed inputs for
every method (an unknown field, a value of the wrong type, a missing field, a value out of
range), derived from the method's first value case, plus fixed malformed texts (not JSON, not
an object, a duplicate key, a number beyond the decimal range).

Split, for the 10-minute gate: every golden case and every corpus input goes through every
in-process adapter; a process per input is slow (about 25 ms), so the CLI runs a seeded
sample: one value case and one error case of every method, the fixed texts of one method, one
corpus input of every method and 32 further golden cases. Measured on a developer machine, the
module takes about 40 s (35 s for the in-process adapters, 5 s for the CLI), against 530 s for
the whole Python suite there; the suite takes about 250 s in CI, so the module adds about 20 s.
"""

from __future__ import annotations

import copy
import functools
import importlib
import inspect
import json
import random
from collections.abc import Callable, Iterator
from decimal import Decimal
from pathlib import Path
from typing import Any

import anyio
import pytest
from channels import cli_raw
from golden_yaml import load_case

import fairmark as fm
from fairmark import _engine, mcp_server, tools

ROOT = Path(__file__).resolve().parents[2]
GOLDEN = sorted((ROOT / "tests" / "golden").glob("*/*.yaml"))
SEED = 286
AREAS = (
    "analysis",
    "coc",
    "dates",
    "dcf",
    "loans",
    "rates",
    "ratios",
    "series",
    "statements",
    "tv",
    "tvm",
)


# ---- the comparison form


class _Number(str):
    """A JSON number, kept as its literal text."""


def _tokens(node: Any) -> Any:
    if isinstance(node, _Number):
        return ["number", str(node)]
    if isinstance(node, str):
        return ["string", node]
    if isinstance(node, dict):
        return ["object", [[key, _tokens(value)] for key, value in node.items()]]
    if isinstance(node, list):
        return ["array", [_tokens(value) for value in node]]
    return ["literal", node]


def wire(text: str) -> str:
    """The JSON document of `text` as its tokens: keys in order, strings by their value (the
    escape form of a character, `\\u00e9` or `é`, is not compared), number literals as written
    and literals. Two documents are byte-equivalent when these are equal."""
    return json.dumps(
        _tokens(json.loads(text, parse_float=_Number, parse_int=_Number)), ensure_ascii=False
    )


def to_text(value: Any) -> str:
    """A JSON value as text; a `Decimal` or a `_Number` as the number literal it holds."""
    if isinstance(value, Decimal | _Number):
        return str(value)
    if isinstance(value, dict):
        return "{" + ",".join(f"{json.dumps(k)}:{to_text(v)}" for k, v in value.items()) + "}"
    if isinstance(value, list):
        return "[" + ",".join(to_text(v) for v in value) + "]"
    return json.dumps(value, ensure_ascii=False)


def exact(text: str) -> Any:
    """`text` read the way a careful client reads it: every fractional number as `Decimal`."""
    return json.loads(text, parse_float=Decimal)


# ---- the reference and the adapters


def core(method: str, text: str) -> tuple[bool, str]:
    """The Rust core: (accepted, the envelope or `{"error": <report>}` as text)."""
    try:
        return True, _engine.run(method, text, [], None)
    except _engine.EngineError as err:
        return False, '{"error":' + str(err) + "}"


def _sdk(call: Callable[[], str]) -> str:
    try:
        return call()
    except fm.FairmarkError as err:
        return json.dumps({"error": err.report}, ensure_ascii=False)


def sdk_text(method: str, text: str) -> dict[str, str]:
    """The SDK and function calling, given the input as JSON text."""
    name = tools.tool_name(method)
    return {
        "run_json(text)": _sdk(lambda: json.dumps(fm.run_json(method, text), ensure_ascii=False)),
        "run(text).to_json()": _sdk(lambda: fm.run(method, text).to_json()),
        "dispatch(text)": json.dumps(tools.dispatch(name, text), ensure_ascii=False),
    }


def sdk_mapping(method: str, text: str) -> dict[str, str]:
    """The SDK and function calling, given the input as a mapping read exactly from the text."""
    name = tools.tool_name(method)
    return {
        "run_json(mapping)": _sdk(
            lambda: json.dumps(fm.run_json(method, exact(text)), ensure_ascii=False)
        ),
        "dispatch(mapping)": json.dumps(tools.dispatch(name, exact(text)), ensure_ascii=False),
    }


@functools.cache
def _mcp_handler() -> Any:
    return mcp_server._build_server().get_request_handler("tools/call")


def mcp(method: str, text: str) -> tuple[bool, dict[str, str]]:
    """The MCP server in process: (isError, the structured content and the text content)."""
    entry = _mcp_handler()
    params = entry.params_type.model_validate_json(
        '{"name":' + json.dumps(tools.tool_name(method)) + ',"arguments":' + text + "}"
    )

    async def call() -> Any:
        return await entry.handler(None, params)

    # The result as the SDK writes it on the stdio transport: dumped by its runner
    # (`exclude_none`), put in a JSON-RPC response and written with `exclude_unset`; read back
    # with its number literals.
    from mcp import types

    result = anyio.run(call).model_dump(by_alias=True, mode="json", exclude_none=True)
    response = types.JSONRPCResponse(jsonrpc="2.0", id=1, result=result)
    written = response.model_dump_json(by_alias=True, exclude_unset=True)
    sent = json.loads(written, parse_float=_Number, parse_int=_Number)["result"]
    assert [c["type"] for c in sent["content"]] == ["text"]
    return bool(sent.get("isError", False)), {
        "mcp structuredContent": to_text(sent["structuredContent"]),
        "mcp content[0].text": sent["content"][0]["text"],
    }


def cli(method: str, text: str) -> tuple[bool, str]:
    """`fairmark run <method>` with `text` on stdin: (exit status 0, stdout or stderr)."""
    done = cli_raw("run", method, stdin=text)
    return done.returncode == 0, done.stdout if done.returncode == 0 else done.stderr


def differences(reference: str, answers: dict[str, str]) -> list[str]:
    want = wire(reference)
    return [name for name, text in answers.items() if wire(text) != want]


def mcp_safe(text: str) -> bool:
    """Whether the MCP SDK reads `text` without changing it: a JSON object, with no fractional
    or exponent number (read as a binary float), no `-0`, no duplicate key and no `NaN`."""
    try:
        node = json.loads(text, parse_float=_Number, parse_int=_Number, parse_constant=_refuse)
        pairs = json.loads(text, object_pairs_hook=_no_duplicates)
    except ValueError:
        return False
    del pairs
    # `-0` is read as the integer 0, `0.5` and `1e2` as floats.
    lossy = any(n == "-0" or "." in n or "e" in n.lower() for n in _numbers(node))
    return isinstance(node, dict) and not lossy


def _refuse(name: str) -> Any:
    raise ValueError(name)


def _no_duplicates(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    if len({key for key, _ in pairs}) != len(pairs):
        raise ValueError("duplicate key")
    return dict(pairs)


def _numbers(node: Any) -> Iterator[str]:
    if isinstance(node, _Number):
        yield str(node)
    elif isinstance(node, dict):
        for value in node.values():
            yield from _numbers(value)
    elif isinstance(node, list):
        for value in node:
            yield from _numbers(value)


# ---- the inputs


@functools.cache
def golden() -> list[tuple[str, str, str, bool]]:
    """Every golden case: (id, method, input text, is an error case)."""
    out = []
    for path in GOLDEN:
        case = load_case(path)
        out.append(
            (
                f"{path.parent.name}/{path.stem}",
                case["method"],
                to_text(case["input"]),
                "expect_error" in case,
            )
        )
    return out


def _paths(node: Any, at: tuple[Any, ...] = ()) -> Iterator[tuple[tuple[Any, ...], Any]]:
    """Every location of `node` below the root, with its value."""
    if isinstance(node, dict):
        for key, value in node.items():
            yield (*at, key), value
            yield from _paths(value, (*at, key))
    elif isinstance(node, list):
        for index, value in enumerate(node):
            yield (*at, index), value
            yield from _paths(value, (*at, index))


def _set(root: Any, at: tuple[Any, ...], value: Any) -> None:
    _paths_value(root, at[:-1])[at[-1]] = value


def _wrong_type(value: Any) -> Any:
    if isinstance(value, str):
        return [value]
    if isinstance(value, bool):
        return "true"
    if isinstance(value, int | Decimal):
        return {"value": str(value)}
    if isinstance(value, list):
        return "a list"
    if isinstance(value, dict):
        return []
    return 1


def _out_of_range(value: Any, rng: random.Random) -> Any:
    if isinstance(value, bool):
        return 2
    if isinstance(value, int):
        return rng.choice([-1, 0, 10**12, 10**40])
    return rng.choice(["-1", "0", "1e40", "-79228162514264337593543950336", "1e-40"])


def malformed(method: str, base: dict[str, Any], rng: random.Random) -> list[tuple[str, str]]:
    """Seeded malformed inputs of `method`, derived from a valid input `base`: two of each
    kind (unknown field, wrong type, missing field, out of range), as (kind, text)."""
    required = set(fm.input_schema(method).get("required", []))
    locations = list(_paths(base))
    objects = [at for at, value in locations if isinstance(value, dict)]
    scalars = [at for at, value in locations if not isinstance(value, dict | list)]
    out = []
    for _ in range(2):
        unknown = copy.deepcopy(base)
        target = unknown
        if objects and rng.random() < 0.5:
            for token in rng.choice(objects):
                target = target[token]
        target[f"unexpected_{rng.randrange(1000)}"] = "1"
        out.append(("unknown_field", unknown))

        wrong = copy.deepcopy(base)
        at, value = rng.choice(locations)
        _set(wrong, at, _wrong_type(value))
        out.append(("wrong_type", wrong))

        missing = copy.deepcopy(base)
        keys = sorted(required & missing.keys()) or sorted(missing)
        if keys:
            del missing[rng.choice(keys)]
        out.append(("missing_field", missing))

        ranged = copy.deepcopy(base)
        if scalars:
            at = rng.choice(scalars)
            _set(ranged, at, _out_of_range(_paths_value(ranged, at), rng))
        out.append(("out_of_range", ranged))
    return [(kind, to_text(value)) for kind, value in out]


def _paths_value(root: Any, at: tuple[Any, ...]) -> Any:
    for token in at:
        root = root[token]
    return root


# Texts that are not a valid input of any method; FIELD and VALUE are the first field of a valid
# input and its value.
TEXTS = [
    "{",
    "",
    "[]",
    "null",
    "1",
    '"text"',
    "NaN",
    '[["FIELD", VALUE]]',
    '{"FIELD": VALUE, "FIELD": VALUE}',
    '{"FIELD": NaN}',
    '{"FIELD": 1e400}',
    '{"FIELD": -0}',
    '{"FIELD": 12.0}',
    '{"FIELD": 99999999999999999999999999999999}',
]


@functools.cache
def corpus() -> list[tuple[str, str, str]]:
    """The error corpus: (id, method, input text), with one seed per method, so that adding a
    method or a golden case of another method leaves the inputs of a method unchanged."""
    bases: dict[str, dict[str, Any]] = {}
    for _, method, text, is_error in golden():
        if not is_error and method not in bases:
            bases[method] = exact(text)
    assert set(bases) == {m["id"] for m in fm.methods()}, "a method has no value case"
    out = []
    for method in sorted(bases):
        rng = random.Random(f"{SEED}:{method}")
        for index, (kind, text) in enumerate(malformed(method, bases[method], rng)):
            out.append((f"{method}/{kind}-{index // 4}", method, text))
        field, value = next(iter(bases[method].items()))
        for index, template in enumerate(TEXTS):
            text = template.replace("FIELD", field).replace("VALUE", to_text(value))
            out.append((f"{method}/text-{index}", method, text))
    return out


def every_input() -> list[tuple[str, str, str]]:
    return [(i, m, t) for i, m, t, _ in golden()] + corpus()


INPUTS = every_input()


# ---- the tests


@pytest.mark.parametrize(
    ("method", "text"), [(m, t) for _, m, t in INPUTS], ids=[i for i, _, _ in INPUTS]
)
def test_sdk_and_function_calling_match_the_core(method: str, text: str) -> None:
    """Every golden case and every corpus input: SDK and function calling, text and mapping."""
    _, reference = core(method, text)
    answers = sdk_text(method, text)
    # The mapping a client builds: the same text read exactly, when it is an object a JSON
    # reader keeps unchanged.
    if mcp_safe(text):
        answers |= sdk_mapping(method, text)
    assert differences(reference, answers) == [], reference


MCP_INPUTS = [item for item in INPUTS if mcp_safe(item[2])]


@pytest.mark.parametrize(
    ("method", "text"), [(m, t) for _, m, t in MCP_INPUTS], ids=[i for i, _, _ in MCP_INPUTS]
)
def test_mcp_matches_the_core(method: str, text: str) -> None:
    """Every golden case and every corpus input the MCP SDK reads unchanged."""
    accepted, reference = core(method, text)
    is_error, answers = mcp(method, text)
    assert is_error == (not accepted)
    assert differences(reference, answers) == [], reference


def test_the_mcp_comparison_covers_the_golden_cases() -> None:
    """Every golden input is an object of strings and integers: none is skipped for MCP."""
    assert all(mcp_safe(text) for _, _, text, _ in golden())


def test_mcp_reports_a_fractional_number_as_a_binary_float() -> None:
    """The one designed difference: the MCP SDK reads `0.1` as a float, which the engine reports
    as FM-W017 at its pointer (SPEC-0014 R33); the envelope is the core's for that option."""
    text = '{"rate": 0.1, "cash_flows": [-100, 60, 60.5]}'
    is_error, answers = mcp("tvm.npv", text)
    assert not is_error
    reference = _engine.run("tvm.npv", text, ["/rate", "/cash_flows/2"], None)
    assert differences(reference, answers) == []


# ---- the area helpers


def _helpers() -> dict[str, list[Callable[..., Any]]]:
    """The helpers of every area, by the method id named in their source."""
    out: dict[str, list[Callable[..., Any]]] = {}
    ids = {m["id"] for m in fm.methods()}
    for area in AREAS:
        module = importlib.import_module(f"fairmark.{area}")
        for name, function in inspect.getmembers(module, inspect.isfunction):
            if name.startswith("_") or function.__module__ != module.__name__:
                continue
            source = inspect.getsource(function)
            for method in ids:
                if f'"{method}"' in source:
                    out.setdefault(method, []).append(function)
    return out


class _Captured(Exception):
    def __init__(self, method: str, payload: Any) -> None:
        self.method, self.payload = method, payload


def _payload(function: Callable[..., Any], inputs: dict[str, Any]) -> tuple[str, Any] | None:
    """The method and the payload `function` builds from `inputs`, or None when it does not
    take them as keyword arguments."""
    signature = inspect.signature(function)
    try:
        signature.bind(**inputs)
    except TypeError:
        return None
    module: Any = importlib.import_module(function.__module__)

    def capture(method: str, payload: Any, **_: Any) -> Any:
        raise _Captured(method, payload)

    original = module.run
    module.run = capture
    try:
        function(**copy.deepcopy(inputs))
    except _Captured as caught:
        return caught.method, caught.payload
    except (TypeError, ValueError, KeyError, AttributeError, fm.FairmarkError):
        return None
    finally:
        module.run = original
    return None


@functools.cache
def helper_cases() -> list[tuple[str, Callable[..., Any], str, str]]:
    """(id, helper, method, input text) for every golden value case a helper sends unchanged."""
    helpers = _helpers()
    out = []
    for case_id, method, text, is_error in golden():
        if is_error:
            continue
        inputs = exact(text)
        for function in helpers.get(method, []):
            built = _payload(function, inputs)
            # The same fields and values; their order is not part of the input.
            same = built is not None and json.loads(to_text(built[1])) == json.loads(text)
            if built is not None and built[0] == method and same:
                out.append((f"{case_id}:{function.__name__}", function, method, text))
    return out


def test_every_area_has_helpers_compared() -> None:
    """Every area module has helpers compared on golden cases, 457 cases or more."""
    covered = {f.__module__ for _, f, _, _ in helper_cases()}
    assert covered == {f"fairmark.{area}" for area in AREAS}
    # The count when written: a helper that stops sending its input unchanged fails here.
    assert len(helper_cases()) >= 457, len(helper_cases())


@pytest.mark.parametrize("index", range(len(helper_cases())), ids=[c[0] for c in helper_cases()])
def test_area_helpers_match_the_core(index: int) -> None:
    _, function, method, text = helper_cases()[index]
    _, reference = core(method, text)
    answer = function(**exact(text)).to_json()
    assert differences(reference, {function.__name__: answer}) == []


# ---- the CLI, on a seeded sample


@functools.cache
def cli_sample() -> list[tuple[str, str, str]]:
    """One value case and one error case of every method, the fixed texts of one method, one
    corpus input of every method and 32 further golden cases, all chosen with the seed."""
    rng = random.Random(SEED)
    chosen: dict[str, tuple[str, str, str]] = {}
    first: dict[tuple[str, bool], tuple[str, str, str]] = {}
    for case_id, method, text, is_error in golden():
        first.setdefault((method, is_error), (case_id, method, text))
    for item in first.values():
        chosen[item[0]] = item
    methods = sorted({m for _, m, _, _ in golden()})
    texts_of = rng.choice(methods)
    for method in methods:
        own = [item for item in corpus() if item[1] == method]
        for item in own if method == texts_of else [rng.choice(own)]:
            chosen[item[0]] = item
    rest = [(i, m, t) for i, m, t, _ in golden() if i not in chosen]
    for item in rng.sample(rest, 32):
        chosen[item[0]] = item
    return sorted(chosen.values())


@pytest.mark.parametrize(
    ("method", "text"), [(m, t) for _, m, t in cli_sample()], ids=[i for i, _, _ in cli_sample()]
)
def test_cli_matches_the_core(method: str, text: str) -> None:
    accepted, reference = core(method, text)
    succeeded, answer = cli(method, text)
    assert succeeded == accepted
    assert differences(reference, {"fairmark run": answer}) == [], reference


# ---- defects this comparison found (issue #286), each pinned on its own


def test_dispatch_gives_text_arguments_to_the_engine_unchanged() -> None:
    """Function calling read text arguments in Python and sent the engine another text: a list
    of pairs became an object and was run, a repeated key was dropped, `NaN` was read, a JSON
    number became a string, and `null` raised `TypeError`. The engine now reads the text."""
    name = tools.tool_name("tvm.npv")
    pairs = '[["rate", "0.1"], ["cash_flows", [-100, 110]]]'
    assert "error" in tools.dispatch(name, pairs)
    for text in (pairs, "null", "1", "{", '{"rate": "0.1", "rate": "0.2", "cash_flows": [1]}'):
        assert tools.dispatch(name, text) == json.loads(core("tvm.npv", text)[1]), text
    loan = '{"principal": "1000", "periodic_rate": "0.01", "timing": "ordinary", '
    loan += '"number_of_instalments": 12.0}'
    out = tools.dispatch(tools.tool_name("loans.instalment"), loan)
    assert out == json.loads(core("loans.instalment", loan)[1])


PAIRS = [("rate", "0.1"), ("cash_flows", [-100, 110])]
NPV = dict(PAIRS)


@pytest.mark.parametrize("inputs", [None, list(PAIRS), tuple(PAIRS), 1], ids=repr)
def test_an_input_that_is_not_a_mapping_is_refused_by_the_engine(inputs: Any) -> None:
    """The SDK turned a list of pairs into an object (`dict(inputs)`) and ran it, and raised
    `TypeError` for `None`: an input that is not a mapping is now sent as it is, and the
    engine refuses it with its own report, in every adapter that takes Python objects."""
    reference = json.loads(core("tvm.npv", json.dumps(inputs))[1])
    assert "error" in reference
    with pytest.raises(fm.FairmarkError) as caught:
        fm.run_json("tvm.npv", inputs)
    assert {"error": caught.value.report} == reference
    assert tools.dispatch(tools.tool_name("tvm.npv"), inputs) == reference


@pytest.mark.parametrize(
    "make", [lambda: NPV.items(), lambda: zip(NPV, NPV.values(), strict=True), object]
)
def test_an_input_with_no_json_form_is_refused_with_fm_e001(make: Callable[[], Any]) -> None:
    """Pairs in an iterable (`d.items()`, `zip(...)`) or any other object: refused with FM-E001
    at the root, never `TypeError`, and `dispatch` returns the report."""
    with pytest.raises(fm.FairmarkError) as caught:
        fm.run_json("tvm.npv", make())
    report = caught.value.report
    assert (report["code"], report["pointer"], report["reason"]) == ("FM-E001", "", "type")
    assert report["expected"] == ["an object with its fields by name"]
    assert report["fix"] == "give the fields by name in an object"
    assert tools.dispatch(tools.tool_name("tvm.npv"), make()) == {"error": report}


def test_a_nested_value_with_no_json_form_is_refused_at_its_pointer() -> None:
    with pytest.raises(fm.FairmarkError) as caught:
        fm.run_json("tvm.npv", {"rate": "0.1", "cash_flows": [-100, {110}]})
    assert (caught.value.pointer, caught.value.reason) == ("/cash_flows/1", "type")


class _Row:
    """An object of the mapping protocol, as `sqlite3.Row` or `pandas.Series`: `keys()` and
    `[]`, not a `Mapping`."""

    def keys(self) -> list[str]:
        return list(NPV)

    def __getitem__(self, key: str) -> Any:
        return NPV[key]


def test_an_object_of_the_mapping_protocol_runs_as_its_mapping() -> None:
    """On main such an object ran through `dict()`; it still does: names are its keys."""
    import sqlite3

    reference = fm.run_json("tvm.npv", NPV)
    row: Any = _Row()
    assert fm.run_json("tvm.npv", row) == reference
    assert tools.dispatch(tools.tool_name("tvm.npv"), row) == reference
    with sqlite3.connect(":memory:") as db:
        db.row_factory = sqlite3.Row
        record = db.execute("select '0.1' as rate").fetchone()
    assert dict(record) == {"rate": "0.1"}
    with pytest.raises(fm.FairmarkError) as caught:
        fm.run_json("tvm.npv", record)
    assert caught.value.pointer == "/cash_flows"  # read as {"rate": "0.1"}: cash_flows missing


@pytest.mark.parametrize("sign", [1, -1])
def test_an_infinite_float_gets_the_engine_range_report(sign: int) -> None:
    """An infinity is sent as the integer 10**400 (S1 of the review of #529): the report is the
    engine's own for a number beyond the decimal range, at the pointer of the value."""
    with pytest.raises(fm.FairmarkError) as caught:
        fm.run_json("tvm.npv", {"rate": sign * float("inf"), "cash_flows": [-100, 110]})
    text = json.dumps({"rate": sign * 10**400, "cash_flows": [-100, 110]})
    assert {"error": caught.value.report} == json.loads(core("tvm.npv", text)[1])
    assert caught.value.pointer == "/rate"


def test_the_mcp_transport_limits_are_as_documented() -> None:
    """The limits of the MCP SDK's JSON reader, as `docs/en/guides/mcp.md` states them: a
    repeated key runs with its last value; NaN, Infinity and 1e400 are refused with FM-E001 at
    the pointer; -0 is read as 0; a fractional number gives FM-W017."""
    is_error, answers = mcp("tvm.npv", '{"rate": "0.9", "rate": "0.1", "cash_flows": [-100, 110]}')
    assert not is_error
    assert json.loads(answers["mcp content[0].text"]) == fm.run_json("tvm.npv", NPV)
    for number in ("NaN", "Infinity", "-Infinity", "1e400"):
        is_error, answers = mcp("tvm.npv", '{"rate": ' + number + ', "cash_flows": [1]}')
        error = json.loads(answers["mcp content[0].text"])["error"]
        assert is_error and (error["code"], error["pointer"]) == ("FM-E001", "/rate"), number
    loan = '{"principal": "1000", "periodic_rate": "0.01", "timing": "ordinary", '
    _, answers = mcp("loans.instalment", loan + '"number_of_instalments": -0}')
    zero = json.loads(core("loans.instalment", loan + '"number_of_instalments": 0}')[1])
    assert json.loads(answers["mcp content[0].text"]) == zero
    _, answers = mcp("tvm.npv", '{"rate": 0.1, "cash_flows": [-100, 110]}')
    warnings = json.loads(answers["mcp content[0].text"])["diagnostics"]["warnings"]
    assert [(w["code"], w["pointer"]) for w in warnings] == [("FM-W017", "/rate")]
