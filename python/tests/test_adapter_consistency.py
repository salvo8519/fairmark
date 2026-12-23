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
  (here and in the SDK) are compared for every input a JSON reader keeps unchanged
  (:func:`reads_unchanged`): a mapping is what a client builds after reading the text.
- MCP server (ADR 0022): driven through its real transports in process, one session each:
  stdio through ``serve_stdio`` with injected in-memory streams (an
  ``initialize`` exchange, then one ``tools/call`` line per input), and Streamable HTTP through
  the ASGI app with ``httpx2.ASGITransport`` (``httpx2`` is the HTTP client of the MCP SDK), on
  the session entry (initialize handshake) and on the entry of the newer protocol revision (one
  POST per call). The arguments text of each call
  is the input text, unchanged. The transport wrapper is removed: ``structuredContent`` and the
  text of ``content[0]`` are each compared, and ``isError`` must be true exactly when the core
  refused the input. stdio takes every golden case and every corpus input. Each HTTP entry
  takes them all when ``FAIRMARK_FULL_ADAPTER_MATRIX=1``, which CI sets on pushes to ``main``,
  runs by hand, Prepare release and release pull requests, and which ``release.py ready``
  requires; otherwise (the default, and the pull request gate; maintainer decision of
  2026-12-23) every golden case, so every error code expected by a golden case crosses each
  entry, and for every method one malformed input and one fixed text of the corpus, chosen with
  a fixed seed per entry (:func:`mcp_selection`, :func:`selection_seed`) printed at the end of
  the pytest output and in every failure. The error codes no golden case expects
  (``NO_ERROR_GOLDEN_CASE``: FM-E005, FM-E006, FM-E007, FM-E012, FM-E016, FM-E028, FM-E029)
  do not cross the MCP transports here. An input that cannot be the value of ``arguments``
  (not JSON, or JSON that is not an object or ``null``) is refused by the SDK at the protocol
  level, before Fairmark: the test asserts that JSON-RPC error (on stdio the SDK drops a line
  that is not JSON without an answer) and that no tool ran.
- CLI: ``fairmark run <method>`` with the text on stdin, as a process; stdout when the exit
  status is 0, stderr otherwise, and the status must be 0 exactly when the core accepted the
  input.

Inputs: every golden case (``tests/golden``, value and error cases), and an error corpus,
since the repository has no fuzz corpus of inputs: a seeded generator of malformed inputs for
every method (an unknown field, a value of the wrong type, a missing field, a value out of
range), derived from the method's first value case, plus fixed malformed texts (not JSON, not
an object, a duplicate key, a number beyond the decimal range).

Split, for the 10-minute gate: every golden case and every corpus input goes through every
in-process adapter and through stdio; each HTTP entry takes every input with the full matrix
and the subset above otherwise; a process per input is slow (about 25 ms), so the CLI runs a
seeded sample: one value case and one error case of every method, the fixed texts of one
method, one corpus input of every method and 32 further golden cases. One end-to-end test runs
`fairmark-mcp` as a process on stdio. Measured on the same developer machine on 2026-12-23,
the CLI binary already built: the module takes about 37 s with the pull request subset and 51 s
with the full matrix, against 23 s on `main` before ADR 0022.
"""

from __future__ import annotations

import contextlib
import contextvars
import copy
import functools
import importlib
import inspect
import json
import os
import random
import subprocess
import threading
from collections.abc import AsyncIterator, Callable, Iterator
from decimal import Decimal
from pathlib import Path
from typing import Any

import anyio
import pytest
from channels import MCP_COMMAND, cli_raw
from golden_yaml import load_case
from mcp.types.version import LATEST_HANDSHAKE_VERSION, LATEST_MODERN_VERSION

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


# ---- the MCP server through its transports (ADR 0022)

TRANSPORTS = ("stdio", "http-session", "http-modern")
INITIALIZE = {
    "jsonrpc": "2.0",
    "id": "initialize",
    "method": "initialize",
    "params": {
        "protocolVersion": LATEST_HANDSHAKE_VERSION,
        "capabilities": {},
        "clientInfo": {"name": "fairmark-tests", "version": "1"},
    },
}
INITIALIZED = '{"jsonrpc": "2.0", "method": "notifications/initialized"}'
MODERN_META = {
    "io.modelcontextprotocol/protocolVersion": LATEST_MODERN_VERSION,
    "io.modelcontextprotocol/clientCapabilities": {},
}
# The Host of a local server: the SDK refuses any other (DNS-rebinding protection).
BASE_URL = "http://127.0.0.1:8765"


def call_message(request_id: Any, name: str, arguments: str | None, *, modern: bool = False) -> str:
    """The text of a `tools/call` request whose arguments text is `arguments`, unchanged
    (`None`: no member `arguments`)."""
    params = ('"_meta": ' + json.dumps(MODERN_META) + ", ") if modern else ""
    params += '"name": ' + json.dumps(name)
    if arguments is not None:
        params += ', "arguments": ' + arguments
    head = '{"jsonrpc": "2.0", "id": ' + json.dumps(request_id) + ', "method": "tools/call", '
    return head + '"params": {' + params + "}}"


def _read(text: str) -> Any:
    """A JSON-RPC message as written on the wire, with its number literals."""
    return json.loads(text, parse_float=_Number, parse_int=_Number)


class StdioClient:
    """The client side of `serve_stdio` in process: it feeds the server's stdin line by line and
    is the server's stdout, collecting each response by id in the order they are written."""

    def __init__(self) -> None:
        self._send, self._receive = anyio.create_memory_object_stream[str](1024)
        self.written: list[tuple[Any, Any]] = []
        self._arrived: dict[Any, anyio.Event] = {}

    async def lines(self) -> AsyncIterator[str]:
        async with self._receive:
            async for line in self._receive:
                yield line

    async def write(self, text: str) -> None:
        # The id as JSON reads it (`_read` keeps number literals as text).
        request_id = json.loads(text).get("id")
        self.written.append((request_id, _read(text)))
        self.arrived(request_id).set()

    async def flush(self) -> None:
        pass

    def arrived(self, request_id: Any) -> anyio.Event:
        return self._arrived.setdefault(request_id, anyio.Event())

    async def send(self, line: str) -> None:
        await self._send.send(line)

    async def request(self, text: str, request_id: Any) -> Any:
        """Send one request line and wait for the response with its id."""
        self._arrived.pop(request_id, None)
        await self.send(text + "\n")
        with anyio.fail_after(30):
            await self.arrived(request_id).wait()
        return next(m for i, m in reversed(self.written) if _same_id(i, request_id))

    async def call(self, request_id: Any, name: str, arguments: str | None) -> Any:
        """One tool call: the response, or `None` when the SDK answered nothing (a line that is
        not JSON), established by a `ping` sent after it."""
        if _json_message(call_message(request_id, name, arguments)):
            return await self.request(call_message(request_id, name, arguments), request_id)
        await self.send(call_message(request_id, name, arguments) + "\n")
        barrier = f"barrier-{request_id}"
        await self.request(json.dumps({"jsonrpc": "2.0", "id": barrier, "method": "ping"}), barrier)
        return next((m for i, m in self.written if _same_id(i, request_id)), None)

    def close(self) -> None:
        self._send.close()


def _same_id(written: Any, sent: Any) -> bool:
    return type(written) is type(sent) and written == sent


def _json_message(text: str) -> bool:
    """Whether a JSON reader that accepts NaN and Infinity, as the SDK's do, reads `text`."""
    try:
        json.loads(text)
    except ValueError:
        return False
    return True


@contextlib.asynccontextmanager
async def stdio_session() -> AsyncIterator[StdioClient]:
    """`serve_stdio` with injected streams, initialized."""
    client = StdioClient()
    async with anyio.create_task_group() as group:
        group.start_soon(
            functools.partial(mcp_server.serve_stdio, stdin=client.lines(), stdout=client)
        )
        await client.request(json.dumps(INITIALIZE), "initialize")
        await client.send(INITIALIZED + "\n")
        try:
            yield client
        finally:
            client.close()


def _response(answer: Any) -> Any:
    """The JSON-RPC response of an HTTP answer: its JSON body, or the last message of its
    server-sent events."""
    if answer.headers.get("content-type", "").startswith("application/json"):
        return _read(answer.text)
    events = [line[5:] for line in answer.text.splitlines() if line.startswith("data:")]
    messages = [_read(event) for event in events if event.strip()]
    return messages[-1] if messages else None


class HttpClient:
    """A client of the ASGI app of Streamable HTTP, on the session entry (an initialize
    handshake, then the session headers) or on the entry of the newer protocol revision (each
    call alone, its envelope in `_meta` and in the headers)."""

    def __init__(self, client: Any, modern: bool) -> None:
        self.client, self.modern = client, modern
        self.headers = {"accept": "application/json, text/event-stream"}
        self.headers["content-type"] = "application/json"

    async def initialize(self) -> None:
        answer = await self.client.post(
            "/mcp", headers=self.headers, content=json.dumps(INITIALIZE)
        )
        self.headers["mcp-session-id"] = answer.headers["mcp-session-id"]
        self.headers["mcp-protocol-version"] = LATEST_HANDSHAKE_VERSION
        await self.post(INITIALIZED)

    async def post(self, text: str | bytes, **headers: str) -> Any:
        return await self.client.post("/mcp", headers=self.headers | headers, content=text)

    async def call(self, request_id: Any, name: str, arguments: str | None) -> Any:
        text = call_message(request_id, name, arguments, modern=self.modern)
        if not self.modern:
            return _response(await self.post(text))
        headers = {"mcp-protocol-version": LATEST_MODERN_VERSION, "mcp-method": "tools/call"}
        return _response(await self.post(text, **headers, **{"mcp-name": name}))


@contextlib.asynccontextmanager
async def http_session(entry: str, server: Any = None) -> AsyncIterator[HttpClient]:
    """The ASGI app of `server` (default: the Fairmark server), its lifespan running."""
    import httpx2

    app = mcp_server._http_app(server if server is not None else mcp_server._build_server())
    async with app.router.lifespan_context(app):
        transport = httpx2.ASGITransport(app=app)
        async with httpx2.AsyncClient(transport=transport, base_url=BASE_URL) as client:
            session = HttpClient(client, modern=entry == "http-modern")
            if entry == "http-session":
                await session.initialize()
            yield session


def session(transport: str) -> Any:
    return stdio_session() if transport == "stdio" else http_session(transport)


class _Counting:
    """`tools.dispatch`, counting its calls: a tool ran when it was called."""

    def __init__(self) -> None:
        self.calls = 0
        self.original = tools.dispatch

    def __call__(self, *args: Any, **kwargs: Any) -> Any:
        self.calls += 1
        return self.original(*args, **kwargs)

    def __enter__(self) -> _Counting:
        tools.dispatch = self
        return self

    def __exit__(self, *exc: object) -> None:
        tools.dispatch = self.original


def mcp_calls(transport: str, calls: list[tuple[str, str | None]]) -> list[tuple[Any, int]]:
    """Each call `(method, arguments text)` sent in turn through one session of `transport`:
    (the JSON-RPC response or `None`, the number of tools it ran)."""

    async def run(counting: _Counting) -> list[tuple[Any, int]]:
        out = []
        async with session(transport) as client:
            for index, (method, text) in enumerate(calls):
                before = counting.calls
                response = await client.call(index, tools.tool_name(method), text)
                out.append((response, counting.calls - before))
        return out

    with _Counting() as counting:
        return anyio.run(run, counting)


@functools.cache
def mcp_answers(transport: str) -> dict[int, tuple[Any, int]]:
    """The inputs of `mcp_selection(transport)` through `transport`, in one session, by index."""
    chosen = mcp_selection(transport)
    answers = mcp_calls(transport, [(INPUTS[i][1], INPUTS[i][2]) for i in chosen])
    return dict(zip(chosen, answers, strict=True))


def arguments_value(text: str) -> bool:
    """Whether `text` can be the value of `arguments` for the SDK: JSON (NaN and Infinity
    included, as the SDK's readers accept them) that is an object or `null`."""
    try:
        value = json.loads(text)
    except ValueError:
        return False
    return value is None or isinstance(value, dict)


def tool_answers(response: Any) -> tuple[bool, dict[str, str]]:
    """A tool result as written on the wire: (isError, the structured content and the text
    content)."""
    result = response["result"]
    assert [c["type"] for c in result["content"]] == ["text"]
    return bool(result.get("isError", False)), {
        "mcp structuredContent": to_text(result["structuredContent"]),
        "mcp content[0].text": result["content"][0]["text"],
    }


def mcp(transport: str, method: str, text: str | None) -> tuple[bool, dict[str, str]]:
    """One tool call through `transport`: (isError, the structured content and the text
    content)."""
    [(response, ran)] = mcp_calls(transport, [(method, text)])
    assert ran == 1, response
    return tool_answers(response)


def cli(method: str, text: str) -> tuple[bool, str]:
    """`fairmark run <method>` with `text` on stdin: (exit status 0, stdout or stderr)."""
    done = cli_raw("run", method, stdin=text)
    return done.returncode == 0, done.stdout if done.returncode == 0 else done.stderr


def differences(reference: str, answers: dict[str, str]) -> list[str]:
    want = wire(reference)
    return [name for name, text in answers.items() if wire(text) != want]


def reads_unchanged(text: str) -> bool:
    """Whether a JSON reader that builds a Python mapping keeps `text` unchanged: a JSON object,
    with no fractional or exponent number (read as a binary float), no `-0`, no duplicate key
    and no `NaN`. The mapping forms of the SDK and of function calling are compared on these."""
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
    if reads_unchanged(text):
        answers |= sdk_mapping(method, text)
    assert differences(reference, answers) == [], reference


FULL_ADAPTER_MATRIX = "FAIRMARK_FULL_ADAPTER_MATRIX"
"""`1`: both HTTP entries take every input. Unset or `0`: the pull request subset. CI sets it
in `.github/actions/python-tests` (pushes to `main`, runs by hand, Prepare release and release
pull requests); `scripts/release.py ready` checks that the runs it counts set it."""


def full_adapter_matrix() -> bool:
    """Whether `FAIRMARK_FULL_ADAPTER_MATRIX` asks for every input on every transport. Any value
    other than `0` and `1` stops the run: a misspelt value never selects a subset silently."""
    value = os.environ.get(FULL_ADAPTER_MATRIX, "0")
    if value not in ("0", "1"):
        raise RuntimeError(f"{FULL_ADAPTER_MATRIX} must be 0 or 1, not {value!r}")
    return value == "1"


@functools.cache
def golden_error_codes() -> dict[str, str]:
    """The error code each error golden case expects, by case id."""
    out = {}
    for path in GOLDEN:
        case = load_case(path)
        if "expect_error" in case:
            out[f"{path.parent.name}/{path.stem}"] = str(case["expect_error"])
    return out


def selection_seed(transport: str) -> str:
    """The fixed seed of the pull request subset of `transport`, printed at the end of the
    pytest output (`conftest.py`) and in every failure, so a failure is reproduced locally."""
    return f"{SEED}:{transport}"


@functools.cache
def mcp_selection(transport: str) -> list[int]:
    """The indices of `INPUTS` sent through `transport`. stdio takes every input. Each HTTP
    entry takes every input with the full matrix; otherwise every golden case and, for every
    method, one malformed input and one fixed text of the corpus, chosen with the fixed seed of
    :func:`selection_seed`, one per entry, so the two entries cover different corpus inputs
    (maintainer decision of 2026-12-23)."""
    if transport == "stdio" or full_adapter_matrix():
        return list(range(len(INPUTS)))
    rng = random.Random(selection_seed(transport))
    count = len(golden())
    groups: dict[tuple[str, bool], list[int]] = {}
    for index, (case_id, method, _) in enumerate(INPUTS[count:], start=count):
        groups.setdefault((method, "/text-" in case_id), []).append(index)
    sample = [rng.choice(group) for _, group in sorted(groups.items())]
    return list(range(count)) + sorted(sample)


def selection_summary() -> str:
    """One line for the end of the pytest output: the matrix and, for a subset, its seeds and
    sizes."""
    if full_adapter_matrix():
        return f"{FULL_ADAPTER_MATRIX}=1: every input through every MCP transport"
    parts = [
        f"{t} {len(mcp_selection(t))} inputs (every golden case, corpus sample with seed "
        f"{selection_seed(t)!r})"
        for t in TRANSPORTS[1:]
    ]
    return (
        f"MCP pull request subset ({FULL_ADAPTER_MATRIX} unset or 0): stdio every input; "
        + "; ".join(parts)
    )


MCP_CASES = [(t, i) for t in TRANSPORTS for i in mcp_selection(t)]


@pytest.mark.parametrize(
    ("transport", "index"), MCP_CASES, ids=[f"{INPUTS[i][0]}-{t}" for t, i in MCP_CASES]
)
def test_mcp_matches_the_core(transport: str, index: int) -> None:
    """Every golden case and every corpus input through stdio; through each HTTP entry, every
    input with the full matrix, or the subset of `mcp_selection` on a pull request (ADR 0022)."""
    _, method, text = INPUTS[index]
    response, ran = mcp_answers(transport)[index]
    # Reproduce a failure of the subset with the same seed: selection_seed(transport).
    seed = (
        "full matrix"
        if transport == "stdio" or full_adapter_matrix()
        else selection_seed(transport)
    )
    if not arguments_value(text):
        # Refused by the SDK before Fairmark: a JSON-RPC error (on stdio, no answer to a line
        # that is not JSON), and no tool ran.
        assert ran == 0, seed
        assert (
            response is None
            if transport == "stdio" and not _json_message(text)
            else (response is not None and "error" in response and "result" not in response)
        ), (seed, response)
        return
    accepted, reference = core(method, text)
    assert ran == 1, seed
    is_error, answers = tool_answers(response)
    assert is_error == (not accepted), seed
    assert differences(reference, answers) == [], (seed, reference)


# The error codes no golden case expects, and why: they do not cross the MCP transports in this
# module. FM-E005, FM-E006 and FM-E016 are method conditions covered by the core's own tests;
# FM-E007 and FM-E028 name an unknown method, tool or catalogue code, not an input of a method;
# FM-E012 is a defect, which no valid input raises; FM-E029 refuses an MCP transport, not an
# input, and has tests of its own in this module.
NO_ERROR_GOLDEN_CASE = {
    "FM-E005",
    "FM-E006",
    "FM-E007",
    "FM-E012",
    "FM-E016",
    "FM-E028",
    "FM-E029",
}


def test_every_error_code_expected_by_a_golden_case_crosses_each_http_entry() -> None:
    """Each HTTP entry takes, on a pull request too, an error golden case of every error code
    that a golden case expects; the other codes of the catalogue are those of
    NO_ERROR_GOLDEN_CASE."""
    codes = golden_error_codes()
    catalogue = {entry["code"] for entry in fm.codes(kind="error")["entries"]}
    assert catalogue - set(codes.values()) == NO_ERROR_GOLDEN_CASE
    for transport in TRANSPORTS[1:]:
        chosen = {INPUTS[i][0] for i in mcp_selection(transport)}
        assert {codes[c] for c in chosen if c in codes} == set(codes.values()), transport


def test_mcp_reads_a_fractional_number_exactly() -> None:
    """MCP arguments are read from the request text (ADR 0022): `0.1` is the decimal 0.1, with
    no FM-W017 (SPEC-0014 R33 as amended); the envelope is the core's for the same text."""
    text = '{"rate": 0.1, "cash_flows": [-100, 60, 60.5]}'
    reference = _engine.run("tvm.npv", text, [], None)
    assert "FM-W017" not in reference
    for transport in TRANSPORTS:
        is_error, answers = mcp(transport, "tvm.npv", text)
        assert not is_error
        assert differences(reference, answers) == [], transport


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


# Inputs that the SDK's JSON reader used to change before Fairmark saw them (ADR 0022, Context).
READER_INPUTS = {
    "repeated key": ("tvm.npv", '{"rate": "0.9", "rate": "0.1", "cash_flows": [-100, 110]}'),
    "NaN": ("tvm.npv", '{"rate": NaN, "cash_flows": [1]}'),
    "Infinity": ("tvm.npv", '{"rate": Infinity, "cash_flows": [1]}'),
    "-Infinity": ("tvm.npv", '{"rate": -Infinity, "cash_flows": [1]}'),
    "1e400": ("tvm.npv", '{"rate": 1e400, "cash_flows": [1]}'),
    "-0": (
        "loans.instalment",
        '{"principal": "1000", "periodic_rate": "0.01", "timing": "ordinary", '
        '"number_of_instalments": -0}',
    ),
    "0.1": ("tvm.npv", '{"rate": 0.1, "cash_flows": [-100, 110]}'),
    "30 digits": (
        "tvm.npv",
        '{"rate": 0.123456789012345678901234567890, "cash_flows": [-100, 110]}',
    ),
}


@pytest.mark.parametrize("transport", TRANSPORTS)
def test_mcp_equals_the_cli_where_the_sdk_reader_differs(transport: str) -> None:
    """A repeated key, NaN, Infinity, 1e400, -0, 0.1 and a number of 30 significant digits: the
    MCP server gives the CLI's document for each, as the CLI's exit status says (ADR 0022)."""
    answers = mcp_calls(transport, list(READER_INPUTS.values()))
    for (label, (method, text)), (response, ran) in zip(
        READER_INPUTS.items(), answers, strict=True
    ):
        succeeded, reference = cli(method, text)
        assert ran == 1, label
        is_error, documents = tool_answers(response)
        assert is_error == (not succeeded), label
        assert differences(reference, documents) == [], label
    warnings = json.loads(cli(*READER_INPUTS["30 digits"])[1])["diagnostics"]["warnings"]
    assert [w["code"] for w in warnings] == ["FM-W001"]  # more digits than a decimal holds
    assert "FM-W017" not in cli(*READER_INPUTS["0.1"])[1]


# ---- the MCP hook (ADR 0022): each SDK behaviour it relies on, and each case, pinned


NPV_TEXT = '{"rate": "0.1", "cash_flows": [-100, 110]}'
NPV_TOOL = tools.tool_name("tvm.npv")


def test_sdk_stdio_sends_each_line_with_the_context_of_its_reader() -> None:
    """SDK behaviour 1 of the hook in `mcp_server.py`: one item per line read (a message, or the
    parse exception of a blank line), each received with the `contextvars` context of the
    reader task as it was when the line had been read, even when the consumer is slow."""
    from mcp.server.stdio import stdio_server
    from mcp.shared.message import SessionMessage

    marker: contextvars.ContextVar[str | None] = contextvars.ContextVar("line", default=None)
    lines = [
        json.dumps({"jsonrpc": "2.0", "id": 1, "method": "ping"}) + "\n",
        "\n",
        json.dumps({"jsonrpc": "2.0", "id": 2, "method": "ping"}) + "\n",
        json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n",
    ]

    class Stdin:
        def __init__(self) -> None:
            self.lines = iter(lines)

        def __aiter__(self) -> Stdin:
            return self

        async def __anext__(self) -> str:
            await anyio.sleep(0)
            line = next(self.lines, None)
            if line is None:
                raise StopAsyncIteration
            marker.set(line)
            return line

    async def run() -> list[tuple[Any, str | None]]:
        out: list[tuple[Any, str | None]] = []
        async with stdio_server(stdin=Stdin(), stdout=StdioClient()) as (read, write):  # type: ignore[arg-type]
            with anyio.fail_after(10):
                async for item in read:
                    await anyio.sleep(0.01)  # the reader is free to read ahead
                    out.append((item, read.last_context.get(marker)))
            await write.aclose()
        return out

    received = anyio.run(run)
    assert [line for _, line in received] == lines
    assert [type(item) is SessionMessage for item, _ in received] == [True, False, True, True]
    assert all(item.metadata is None for item, _ in received if isinstance(item, SessionMessage))


def _probe_server(seen: list[Any]) -> Any:
    """A minimal SDK server whose tool returns, as text, the body of the HTTP request or the
    request context it was given, and records `ctx.request`."""
    from mcp import types
    from mcp.server.lowlevel import Server

    async def on_call_tool(ctx: Any, params: Any) -> Any:
        seen.append(ctx.request)
        body = getattr(ctx.request, "body", None)
        text = (await body()).decode() if body is not None else str(ctx.request)
        return types.CallToolResult(content=[types.TextContent(text=text)])

    return Server("probe", on_call_tool=on_call_tool)


def test_sdk_gives_the_request_context_to_the_handler() -> None:
    """SDK behaviour 2 of the hook: `ServerMessageMetadata.request_context` of a message is
    `ctx.request` of its handler."""
    from mcp import types
    from mcp.shared._context_streams import create_context_streams
    from mcp.shared.message import ServerMessageMetadata, SessionMessage

    seen: list[Any] = []
    server = _probe_server(seen)

    def message(text: str, context: Any = None) -> SessionMessage:
        parsed = types.jsonrpc_message_adapter.validate_json(text, by_name=False)
        return SessionMessage(parsed, metadata=ServerMessageMetadata(request_context=context))

    async def run() -> None:
        to_server, read = create_context_streams[SessionMessage | Exception](8)
        write, from_server = create_context_streams[SessionMessage](8)
        async with anyio.create_task_group() as group:
            group.start_soon(server.run, read, write, server.create_initialization_options())
            await to_server.send(message(json.dumps(INITIALIZE)))
            await from_server.receive()
            await to_server.send(message(INITIALIZED))
            await to_server.send(message(call_message(1, "probe", "{}"), "the request context"))
            with anyio.fail_after(10):
                await from_server.receive()
            group.cancel_scope.cancel()

    anyio.run(run)
    assert seen == ["the request context"]


@pytest.mark.parametrize("entry", ["http-session", "http-modern"])
def test_sdk_http_keeps_the_body_on_the_request(entry: str) -> None:
    """SDK behaviour 3 of the hook: on both HTTP entries `ctx.request` is the Starlette request
    of the POST, and its body, already read by the SDK, is read again unchanged."""
    seen: list[Any] = []
    arguments = '{"a": 0.1000000000000000000001, "a": NaN}'

    async def run() -> Any:
        async with http_session(entry, _probe_server(seen)) as client:
            return await client.call(5, "probe", arguments)

    response = anyio.run(run)
    sent = call_message(5, "probe", arguments, modern=entry == "http-modern")
    assert response["result"]["content"][0]["text"] == sent
    assert type(seen[0]).__name__ == "Request"


def _stdio(script: Callable[[StdioClient], Any]) -> Any:
    """`script` run against a stdio session, with `tools.dispatch` counted."""

    async def run(counting: _Counting) -> Any:
        async with stdio_session() as client:
            return await script(client), counting.calls

    with _Counting() as counting:
        return anyio.run(run, counting)


def test_two_calls_in_flight_on_stdio_keep_their_own_text(monkeypatch: pytest.MonkeyPatch) -> None:
    """Two calls in flight, the second finishing first: each is run on its own text."""
    original = mcp_server._arguments_text
    first_done = anyio.Event()
    holding: dict[str, StdioClient] = {}

    async def held(ctx: Any, name: str, served_by: str | None = None) -> str:
        if ctx.request_id == 1:  # the first call waits until the second has been answered
            await holding["client"].arrived(2).wait()
        text = await original(ctx, name, served_by)
        if ctx.request_id == 1:
            first_done.set()
        return text

    monkeypatch.setattr(mcp_server, "_arguments_text", held)
    texts = {
        1: '{"rate": "0.1", "cash_flows": [-100, 110]}',
        2: '{"rate": "0.2", "cash_flows": [1]}',
    }

    async def script(client: StdioClient) -> list[Any]:
        holding["client"] = client
        for request_id, text in texts.items():
            await client.send(call_message(request_id, NPV_TOOL, text) + "\n")
        with anyio.fail_after(30):
            await first_done.wait()
            await client.arrived(1).wait()
        return [message for _, message in client.written[1:]]

    written, ran = _stdio(script)
    assert ran == 2
    assert [m["id"] for m in written] == ["2", "1"]  # the second finished first
    for message in written:
        _, answers = tool_answers(message)
        reference = core("tvm.npv", texts[int(message["id"])])[1]
        assert differences(reference, answers) == [], message["id"]


@pytest.mark.parametrize("transport", TRANSPORTS)
def test_a_reused_id_gets_the_result_of_its_own_text(transport: str) -> None:
    """The client chooses ids, and may reuse one: each call is run on its own text."""
    texts = [NPV_TEXT, '{"rate": "0.2", "cash_flows": [-100, 130]}']

    async def run() -> list[Any]:
        async with session(transport) as client:
            return [await client.call(7, NPV_TOOL, text) for text in texts]

    for text, response in zip(texts, anyio.run(run), strict=True):
        assert differences(core("tvm.npv", text)[1], tool_answers(response)[1]) == []


def test_a_blank_line_before_a_call_on_stdio() -> None:
    """A blank line is one parse exception for the SDK, answered with nothing; the call after
    it is run on its own text."""

    async def script(client: StdioClient) -> Any:
        await client.send("\n")
        return await client.request(call_message(3, NPV_TOOL, NPV_TEXT), 3)

    response, ran = _stdio(script)
    assert ran == 1
    assert differences(core("tvm.npv", NPV_TEXT)[1], tool_answers(response)[1]) == []


@pytest.mark.parametrize(
    ("member", "message"),
    [
        (
            "params",
            '{"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "NAME"}, '
            '"params": {"name": "NAME", "arguments": ARGS}}',
        ),
        (
            "name",
            '{"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "NAME", '
            '"name": "NAME", "arguments": ARGS}}',
        ),
        (
            "arguments",
            '{"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "NAME", '
            '"arguments": {"rate": "0.9"}, "arguments": ARGS}}',
        ),
    ],
)
def test_a_member_of_the_envelope_written_twice_is_refused(member: str, message: str) -> None:
    """A member `params`, `name` or `arguments` written twice: FM-E001 `duplicate`, pointer null
    (the envelope is not the input), and nothing is run."""
    text = message.replace("NAME", NPV_TOOL).replace("ARGS", NPV_TEXT)

    async def script(client: StdioClient) -> Any:
        return await client.request(text, 4)

    response, ran = _stdio(script)
    assert ran == 0
    is_error, answers = tool_answers(response)
    error = json.loads(answers["mcp content[0].text"])["error"]
    assert is_error
    assert (error["code"], error["reason"], error["pointer"]) == ("FM-E001", "duplicate", None)
    assert f"`{member}`" in error["message"]


@pytest.mark.parametrize("transport", TRANSPORTS)
def test_absent_and_null_arguments(transport: str) -> None:
    """Absent `arguments` is the text `{}` (MCP: no arguments); `null` is given to the engine,
    which refuses it as the CLI does."""
    for given, engine_text in ((None, "{}"), ("null", "null")):
        is_error, answers = mcp(transport, "tvm.npv", given)
        accepted, reference = core("tvm.npv", engine_text)
        assert is_error and not accepted
        assert differences(reference, answers) == [], given


@pytest.mark.parametrize(
    ("request_text", "request_id", "why"),
    [
        (None, 1, "no text reached the handler"),
        ("{", 1, "the text is not a JSON-RPC request"),
        ("NAME_CALL_2", 1, "its id or method differs"),
        ("NAME_CALL_1_AS_TEXT_ID", 1, "its id or method differs"),
        ("LIST_1", 1, "its id or method differs"),
        ("OTHER_TOOL_1", 1, "its tool name differs"),
    ],
)
def test_a_text_that_does_not_match_the_call_is_refused(
    request_text: str | None, request_id: Any, why: str
) -> None:
    """Fail closed (ADR 0022, decision 3): on a server that one of Fairmark's transports serves,
    when the text is missing (an SDK change) or holds another id, method or tool name than the
    call delivered, the call is refused with FM-E012 and nothing runs; the parsed arguments are
    never used."""
    from types import SimpleNamespace

    texts = {
        "NAME_CALL_2": call_message(2, NPV_TOOL, NPV_TEXT),
        "NAME_CALL_1_AS_TEXT_ID": call_message("1", NPV_TOOL, NPV_TEXT),
        "LIST_1": call_message(1, NPV_TOOL, NPV_TEXT).replace("tools/call", "tools/list"),
        "OTHER_TOOL_1": call_message(1, tools.tool_name("tvm.irr"), NPV_TEXT),
    }
    served = mcp_server._served(mcp_server._build_server(), "stdio")
    entry = served.get_request_handler("tools/call")
    params = entry.params_type.model_validate({"name": NPV_TOOL, "arguments": json.loads(NPV_TEXT)})
    ctx = SimpleNamespace(
        request=texts.get(request_text or "", request_text),
        request_id=request_id,
        method="tools/call",
    )

    async def call() -> Any:
        return await entry.handler(ctx, params)

    with _Counting() as counting:
        result = anyio.run(call)
    assert counting.calls == 0
    assert result.is_error
    error = result.structured_content["error"]
    assert error["code"] == "FM-E012"
    assert why in error["message"] and "was not run" in error["message"]


def test_the_sdk_in_memory_transport_is_refused_as_unsupported() -> None:
    """The SDK's in-memory transport (`mcp.Client(server)`) passes parsed messages and no text,
    and no Fairmark transport serves the server: the call is refused with FM-E029 (unsupported
    transport, nothing computed), never computed on the parsed arguments; the report has no
    pointer and its fix names the supported routes (maintainer decision of 2026-12-23). Tests
    reach the server in process over Streamable HTTP (`channels.mcp_in_process`)."""
    from mcp import Client

    async def call() -> Any:
        async with Client(mcp_server._build_server()) as client:
            return await client.call_tool(NPV_TOOL, json.loads(NPV_TEXT))

    with _Counting() as counting:
        result = anyio.run(call)
    assert counting.calls == 0
    assert result.is_error
    error = result.structured_content["error"]
    assert (error["code"], error["pointer"]) == ("FM-E029", None)
    assert "nothing was computed" in error["message"]
    assert error["fix"] == fm.codes(code="FM-E029")["entries"][0]["fix"]
    for route in ("`fairmark-mcp`", "`fairmark-mcp --http`", "`fairmark.run`"):
        assert route in error["fix"]


def test_a_missing_text_is_fm_e012_only_on_a_fairmark_transport() -> None:
    """The two refusals are told apart by what the server observes: no text on a server that
    `serve_stdio` or the HTTP app serves is a defect (FM-E012); on a server that neither
    serves, the transport is not supported (FM-E029)."""
    from types import SimpleNamespace

    ctx = SimpleNamespace(request=None, request_id=1, method="tools/call")
    built = mcp_server._build_server()

    async def code(server: Any) -> str:
        entry = server.get_request_handler("tools/call")
        params = entry.params_type.model_validate({"name": NPV_TOOL, "arguments": {}})
        result = await entry.handler(ctx, params)
        out: str = result.structured_content["error"]["code"]
        return out

    assert anyio.run(code, built) == "FM-E029"
    for transport in ("stdio", "http"):
        assert (
            anyio.run(code, mcp_server._served(mcp_server._build_server(), transport)) == "FM-E012"
        )


def _random_json(rng: random.Random, depth: int = 0, kind: int | None = None) -> str:
    """A JSON value as text, with the characters a lexical scan must not misread: quotes,
    escapes, braces and brackets inside strings, whitespace, literals a JSON reader of the SDK
    accepts (NaN, Infinity) and numbers of any length."""
    pieces = ['"{"', '"}"', '"["', '"]"', '"\\""', '"\\\\"', '"a\\\\\\"}"', '"\\u007b"', '","']
    if kind is None:
        kind = rng.randrange(8 if depth < 4 else 4)
    if kind == 0:
        return rng.choice(pieces)
    if kind == 1:
        return rng.choice(["0", "-0", "1e400", "0.1", "-12.5E-3", "1" * 40, "NaN", "Infinity"])
    if kind == 2:
        return rng.choice(["true", "false", "null"])
    if kind == 3:
        return json.dumps("".join(rng.choice('ab{}[],:"\\ é\n') for _ in range(rng.randrange(6))))

    def space() -> str:
        return rng.choice(["", " ", "\n", "\t ", "\r\n"])

    items = [space() + _random_json(rng, depth + 1) + space() for _ in range(rng.randrange(4))]
    if kind in (4, 5):
        return "[" + ",".join(items) + "]"
    keys = [rng.choice([*pieces, '"arguments"', '"name"', '"params"']) for _ in items]
    return (
        "{" + ",".join(f"{space()}{k}{space()}:{v}" for k, v in zip(keys, items, strict=True)) + "}"
    )


def test_the_scanner_returns_exactly_the_arguments_text() -> None:
    """Property, on seeded generated envelopes: `call_text` returns exactly the arguments text
    inserted (nested strings holding braces, escapes, whitespace, members before and after),
    and the id, method and name of the envelope."""
    rng = random.Random(f"{SEED}:scanner")
    for _ in range(2000):
        arguments = _random_json(rng, kind=6) if rng.random() < 0.9 else "null"
        request_id = rng.choice([0, 17, -3, 10**30, "x", 'a\\"}b', ""])
        name = rng.choice(["fairmark_tvm_npv", 'n"}{', "é"])
        before, after = _random_json(rng), _random_json(rng)
        params = [
            f'"name": {json.dumps(name)}',
            f'"arguments":{rng.choice(["", " ", chr(10)])}{arguments}',
        ]
        params.insert(rng.randrange(3), f'"_meta": {before}')
        rng.shuffle(params)
        members = [
            '"jsonrpc": "2.0"',
            f'"id": {json.dumps(request_id)}',
            '"method": "tools/call"',
            f'"params": {{{", ".join(params)}}}',
            f'"extra": {after}',
        ]
        rng.shuffle(members)
        text = rng.choice(["", " ", "\n"]) + "{" + ", ".join(members) + "}" + rng.choice(["", "\n"])
        found = mcp_server._call_text(text)
        assert found.arguments == arguments, text
        assert (found.id, found.method, found.name, found.duplicate) == (
            request_id,
            "tools/call",
            name,
            None,
        ), text


def test_the_scanner_refuses_a_text_that_is_not_a_request() -> None:
    for text in ("", "{", "[]", '{"id": 1,}', '{"params": [1]}', '{"id": 1} x', '{"a": "b'):
        with pytest.raises(ValueError):
            mcp_server._call_text(text)


def test_the_tool_schemas_the_sdk_checks_are_the_listed_ones() -> None:
    """The newer protocol revision checks the `Mcp-Param-*` headers of a call against its
    tool's input schema: the lookup the server gives the SDK returns the listed schema of every
    tool, for every option, and nothing for a tool that is not listed."""
    every: list[dict[str, Any]] = [{}, {"compact": True}, {"areas": ["tvm"], "number_format": "it"}]
    for options in every:
        server = mcp_server._build_server(**options)
        listed = anyio.run(functools.partial(mcp_server.list_tools, **options))
        for tool in listed:
            assert server.get_tool_input_schema(tool.name) == tool.input_schema
        assert server.get_tool_input_schema("fairmark_unknown") is None


def test_message_size_on_each_transport() -> None:
    """Message size: stdio takes a line of any size; the SDK's HTTP transport answers a body
    above 4 MiB with HTTP 413 before reading it (docs/en/guides/mcp.md)."""
    big = '{"rate": "0.1", "cash_flows": [-100, 110], "note": "' + "x" * (5 * 2**20) + '"}'

    async def over_stdio(client: StdioClient) -> Any:
        return await client.request(call_message(1, NPV_TOOL, big), 1)

    response, ran = _stdio(over_stdio)
    assert ran == 1
    error = json.loads(tool_answers(response)[1]["mcp content[0].text"])["error"]
    assert (error["code"], error["reason"]) == ("FM-E001", "unknown_field")

    async def over_http() -> Any:
        async with http_session("http-modern") as client:
            return await client.post(call_message(1, NPV_TOOL, big, modern=True))

    assert anyio.run(over_http).status_code == 413


# A field name with a byte that is not UTF-8 (0xFF), as the raw bytes of `arguments`.
NOT_UTF8 = b'{"rate": "0.1", "cash_flows": [-100, 110], "r\xffx": 1}'


def test_the_fairmark_mcp_process_reads_the_arguments_text() -> None:
    """End to end: `fairmark-mcp` as a process on stdio (the real stdin path), with a repeated
    key, `0.1` and a number of 30 significant digits: the CLI's document for each. A byte that
    is not UTF-8 reaches the engine as U+FFFD, replaced by the stdin reader (docs/en/guides/
    mcp.md): the field is refused as unknown, under its replaced name."""
    calls = [READER_INPUTS[label] for label in ("repeated key", "0.1", "30 digits")]
    process = subprocess.Popen(
        MCP_COMMAND, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL
    )
    watchdog = threading.Timer(60, process.kill)
    watchdog.start()
    try:
        assert process.stdin is not None and process.stdout is not None
        lines = [json.dumps(INITIALIZE), INITIALIZED]
        lines += [call_message(i, tools.tool_name(m), t) for i, (m, t) in enumerate(calls)]
        raw = call_message("bytes", NPV_TOOL, "ARGS").encode().replace(b"ARGS", NOT_UTF8)
        process.stdin.write("\n".join(lines).encode() + b"\n" + raw + b"\n")
        process.stdin.flush()
        responses: dict[Any, Any] = {}
        while len(responses) < 2 + len(calls):
            line = process.stdout.readline().decode("utf-8")
            assert line, "the server closed stdout"
            responses[json.loads(line)["id"]] = _read(line)
        process.stdin.close()
        assert process.wait(timeout=30) == 0
    finally:
        watchdog.cancel()
        process.kill()
    for index, (method, text) in enumerate(calls):
        succeeded, reference = cli(method, text)
        is_error, answers = tool_answers(responses[index])
        assert is_error == (not succeeded)
        assert differences(reference, answers) == [], text
    replaced = NOT_UTF8.decode("utf-8", errors="replace")
    assert "\ufffd" in replaced
    _, answers = tool_answers(responses["bytes"])
    assert differences(core("tvm.npv", replaced)[1], answers) == []


@pytest.mark.parametrize("entry", ["http-session", "http-modern"])
def test_a_body_that_is_not_utf8_is_refused_by_the_sdk_on_http(entry: str) -> None:
    """On Streamable HTTP the SDK answers a body that is not UTF-8 with the JSON-RPC parse error
    -32700, before any handler: no tool runs (docs/en/guides/mcp.md)."""

    async def run(counting: _Counting) -> Any:
        async with http_session(entry) as client:
            body = call_message(1, NPV_TOOL, "ARGS", modern=entry == "http-modern").encode()
            headers = {"mcp-protocol-version": LATEST_MODERN_VERSION, "mcp-method": "tools/call"}
            extra = {**headers, "mcp-name": NPV_TOOL} if entry == "http-modern" else {}
            return await client.post(body.replace(b"ARGS", NOT_UTF8), **extra)

    with _Counting() as counting:
        answer = anyio.run(run, counting)
    assert counting.calls == 0
    assert answer.status_code == 400
    assert json.loads(answer.text)["error"]["code"] == -32700
