"""MCP server exposing every Fairmark method as a tool, and the code catalogue as the tool
``fairmark_codes`` and the resources ``fairmark://codes``, ``fairmark://codes/errors``,
``fairmark://codes/warnings`` and ``fairmark://codes/{code}``.

Two transports:

    fairmark-mcp                      # stdio: started by a local client (Claude, Cursor, ...)
    fairmark-mcp --http               # Streamable HTTP on 127.0.0.1:8765/mcp, for n8n's
                                      # MCP Client Tool and other remote-capable clients

Options for clients that want fewer or smaller tools (default: every tool, full schemas):

    fairmark-mcp --areas dcf,tvm      # only the tools of these areas
    fairmark-mcp --compact            # compact schemas (see fairmark.tools.definitions)

The number format of decimal strings is fixed when the server starts, in both transports, so
that the tool schemas a model sees and the grammar its calls are read in are the same:

    fairmark-mcp --number-format it   # Italian: 1.000,5 (default: standard, 1000.5)

Install with ``pip install "fairmark[mcp]"``. Logs go to stderr; ``--log-format json`` emits
one JSON object per line. Logs never contain financial values (see docs: logging policy).
"""

from __future__ import annotations

import argparse
import contextlib
import contextvars
import dataclasses
import functools
import io
import json
import logging
import sys
import time
from collections.abc import AsyncIterable, AsyncIterator, Iterable
from typing import Any, NamedTuple

from . import ENGINE_VERSION, tools
from ._core import FairmarkError, _adapter_error, _number_format, codes, methods
from ._logging import configure, log_event

INSTRUCTIONS = (
    "Fairmark is a deterministic valuation engine. Use its tools for every number in a "
    "valuation (NPV, IRR, DCF). Never compute these values yourself. Rates are decimal "
    "fractions (0.09 = 9%). Pass amounts as strings or numbers. When you report results, "
    "cite explain.steps and keep the returned values unchanged. Present every result as a "
    "calculation from the method, conventions and inputs you used, never as advice or a "
    "recommendation: decisions belong to the user, who verifies the results before relying "
    "on them (https://salvo8519.github.io/fairmark/disclaimer/). A Fairmark tool whose "
    "description says 'Status: preview' has not completed independent verification: tell "
    "the user when a result comes from it. A refused call returns error.pointer (the "
    "argument to correct), error.reason, error.expected and error.fix: correct every entry of "
    "error.errors before calling again. The meaning and the fix of every error and warning "
    "code are in the tool fairmark_codes and the resource fairmark://codes."
)

logger = logging.getLogger("fairmark.mcp")


async def list_tools(
    *,
    areas: Iterable[str] | None = None,
    compact: bool = False,
    number_format: str = tools.STANDARD,
) -> list[Any]:
    """One MCP tool per method, with its status and version in `_meta`: `fairmark/status`
    (ADR 0012) and `fairmark/method_version` (ADR 0014 G8). A client compares the version with
    `meta.method_version` of each result to notice that the method changed. The tool
    `fairmark_codes` (the code catalogue, not a method) is always listed and has no `_meta`.

    ``areas``, ``compact`` and ``number_format`` are passed to ``fairmark.tools.definitions``.
    """
    from mcp import types

    catalogue = {tools.tool_name(m["id"]): m for m in methods()}
    return [
        types.Tool(
            name=d["name"],
            description=d["description"],
            input_schema=d["parameters"],
            annotations=types.ToolAnnotations(
                read_only_hint=True, idempotent_hint=True, open_world_hint=False
            ),
            _meta=(
                {
                    "fairmark/status": catalogue[d["name"]]["status"],
                    "fairmark/method_version": catalogue[d["name"]]["version"],
                }
                if d["name"] in catalogue
                else None
            ),
        )
        for d in tools.definitions(compact=compact, areas=areas, number_format=number_format)
    ]


def call_tool(name: str, arguments: Any, number_format: str = tools.STANDARD) -> Any:
    """One tool call: the result envelope, or ``{"error": <report>}`` with the whole error
    report (ADR 0014 G5: pointer, pointers, reason, expected, fix, missing_any_of, errors), as
    text and as structured content; ``isError`` is set for an error. The decimal strings of
    the call are read in ``number_format``, the format of the listed tools.

    ``arguments`` is the JSON text of the arguments, as the server takes it from the request
    (ADR 0022), or a mapping, for callers in Python. Both go to ``tools.dispatch`` unchanged:
    the engine reads a text as the CLI does; a Python float in a mapping is reported by the
    engine as warning FM-W017 (SPEC-0014 R33)."""
    started = time.perf_counter()
    return _tool_result(name, tools.dispatch(name, arguments, number_format=number_format), started)


def _tool_result(name: str, out: dict[str, Any], started: float) -> Any:
    """The MCP result of one call whose document is ``out``, logged without its values."""
    from mcp import types

    log_event(
        logger,
        "tool_call",
        tool=name,
        outcome=out["error"]["code"] if "error" in out else "ok",
        duration_ms=round((time.perf_counter() - started) * 1000, 3),
        input_hash=out.get("meta", {}).get("input_hash"),
    )
    return types.CallToolResult(
        content=[types.TextContent(text=json.dumps(out, ensure_ascii=False))],
        structured_content=out,
        is_error="error" in out,
    )


# ---- The text of the arguments (ADR 0022)
#
# The MCP SDK parses each JSON-RPC message with its own JSON reader and gives the handler
# `params.arguments` as Python values: a repeated key keeps its last value, a fractional number
# becomes a binary float, `NaN` is read. The engine must read the arguments as the client wrote
# them, as on the CLI, so the server takes their text from the message text and gives that text
# to `tools.dispatch`. The adapter only locates a span of text and compares identifiers; it
# never reads a value of the input (constitution IV).
#
# The hook relies on these behaviours of the SDK (`mcp` 2.3), each pinned by a test of
# `python/tests/test_adapter_consistency.py`:
#
# 1. stdio: `stdio_server(stdin=...)` reads the given stdin in one task and sends one item of
#    its read stream (a message, or the parse exception) for each line, from that task, right
#    after reading it; the read stream records the sender's `contextvars` context of each item
#    as `last_context`. A line kept in a context variable of the reader task therefore travels
#    with exactly the message made from it, whatever the order in which calls finish
#    (`test_sdk_stdio_sends_each_line_with_the_context_of_its_reader`).
# 2. Every transport: `ServerMessageMetadata.request_context` of a message becomes
#    `ctx.request` of its handler (`test_sdk_gives_the_request_context_to_the_handler`).
# 3. Streamable HTTP, both entries: `request_context` is the Starlette `Request` of the POST,
#    whose body the SDK read with `await request.body()`; Starlette keeps it, so the handler
#    reads the same bytes again (`test_sdk_http_keeps_the_body_on_the_request`).
#
# A break of any of them after an SDK update is a refusal (`FM-E012`), never a result computed
# on other arguments: the text is used only when the id, the method and the tool name it holds
# equal those the SDK delivered.

_WHITESPACE = " \t\n\r"
_SCALAR_END = ",:]} \t\n\r"


class _Malformed(Exception):
    """The message text is not the JSON-RPC request the SDK parsed: the pairing is broken."""


class _CallText(NamedTuple):
    """What the text of a ``tools/call`` message holds: its ``id``, ``method`` and
    ``params.name`` (``None`` when absent), the text of ``params.arguments`` (``{}`` when
    absent) and the first envelope member written twice, if any."""

    id: Any
    method: Any
    name: Any
    arguments: str
    duplicate: str | None


def _skip_whitespace(text: str, i: int) -> int:
    while i < len(text) and text[i] in _WHITESPACE:
        i += 1
    return i


def _string_end(text: str, i: int) -> int:
    """The index after the string that starts at ``text[i]`` (a quote)."""
    i += 1
    while i < len(text):
        if text[i] == "\\":
            i += 2
        elif text[i] == '"':
            return i + 1
        else:
            i += 1
    raise _Malformed("unterminated string")


def _value_end(text: str, i: int) -> int:
    """The index after the JSON value that starts at ``text[i]``. Lexical: strings and escapes
    are skipped, brackets are counted, a scalar runs to its delimiter; no value is converted.
    Iterative, so deep nesting needs no recursion; linear in the length of the value."""
    if i >= len(text):
        raise _Malformed("value expected")
    if text[i] == '"':
        return _string_end(text, i)
    if text[i] in "{[":
        depth = 0
        while i < len(text):
            char = text[i]
            if char == '"':
                i = _string_end(text, i)
                continue
            if char in "{[":
                depth += 1
            elif char in "}]":
                depth -= 1
                if depth == 0:
                    return i + 1
            i += 1
        raise _Malformed("unterminated container")
    start = i
    while i < len(text) and text[i] not in _SCALAR_END:
        i += 1
    if i == start:
        raise _Malformed("value expected")
    return i


def _members(text: str, i: int) -> tuple[list[tuple[str, int, int]], int]:
    """The members of the object at ``text[i]``: (name, start, end) of each value, in order,
    and the index after the object. A member name is decoded (it is not an input value)."""
    i = _skip_whitespace(text, i)
    if i >= len(text) or text[i] != "{":
        raise _Malformed("object expected")
    i = _skip_whitespace(text, i + 1)
    out: list[tuple[str, int, int]] = []
    if i < len(text) and text[i] == "}":
        return out, i + 1
    while True:
        if i >= len(text) or text[i] != '"':
            raise _Malformed("member name expected")
        name_end = _string_end(text, i)
        name = json.loads(text[i:name_end])
        i = _skip_whitespace(text, name_end)
        if i >= len(text) or text[i] != ":":
            raise _Malformed("colon expected")
        start = _skip_whitespace(text, i + 1)
        end = _value_end(text, start)
        out.append((name, start, end))
        i = _skip_whitespace(text, end)
        if i < len(text) and text[i] == ",":
            i = _skip_whitespace(text, i + 1)
        elif i < len(text) and text[i] == "}":
            return out, i + 1
        else:
            raise _Malformed("comma or closing brace expected")


def _spans(
    members: list[tuple[str, int, int]], once: tuple[str, ...]
) -> tuple[dict[str, tuple[int, int]], str | None]:
    """The span of each member by name, the last one for a repeated name (as the SDK reads
    it), and the first name of ``once`` written more than once."""
    spans: dict[str, tuple[int, int]] = {}
    duplicate = None
    for name, start, end in members:
        if name in spans and name in once and duplicate is None:
            duplicate = name
        spans[name] = (start, end)
    return spans, duplicate


def _call_text(message: str) -> _CallText:
    """The ``id``, ``method``, ``params.name`` and the text of ``params.arguments`` of the
    JSON-RPC request ``message``, by a lexical scan of its text (ADR 0022, decision 1). The
    arguments text is returned exactly as written; absent ``arguments`` is ``{}``, the MCP
    meaning of no arguments, and ``null`` stays ``null``, for the engine to refuse. A text
    that is not one JSON object with an object ``params`` raises ``ValueError``."""
    try:
        top, end = _members(message, 0)
        if _skip_whitespace(message, end) != len(message):
            raise _Malformed("text after the message")
        envelope, duplicate = _spans(top, ("params",))
        params: dict[str, tuple[int, int]] = {}
        if "params" in envelope:
            start, end = envelope["params"]
            inner, inner_end = _members(message, start)
            if inner_end != end:
                raise _Malformed("params is not an object")
            params, repeated = _spans(inner, ("name", "arguments"))
            duplicate = duplicate or repeated

        def decoded(spans: dict[str, tuple[int, int]], name: str) -> Any:
            # An identifier of the envelope, never a value of the input.
            return json.loads(message[slice(*spans[name])]) if name in spans else None

        arguments = message[slice(*params["arguments"])] if "arguments" in params else "{}"
        return _CallText(
            decoded(envelope, "id"),
            decoded(envelope, "method"),
            decoded(params, "name"),
            arguments,
            duplicate,
        )
    except (_Malformed, ValueError) as err:
        raise ValueError(f"not a JSON-RPC request: {err}") from None


def _not_kept(why: str) -> FairmarkError:
    return _adapter_error(
        "FM-E012",
        "internal error: the MCP transport did not keep the text of this call "
        f"({why}); the call was not run. Please report it.",
        fix="report it to the Fairmark maintainers; nothing about the input needs to change",
    )


async def _message_text(request: Any) -> str | None:
    """The text of the message a handler serves: the stdio line the server attached, or the
    body of the HTTP POST (SDK behaviour 3), decoded as UTF-8; ``None`` when there is none."""
    if isinstance(request, str):
        return request
    body = getattr(request, "body", None)
    if body is None:
        return None
    try:
        data = await body()
        return data.decode("utf-8") if isinstance(data, bytes) else None
    except (UnicodeDecodeError, RuntimeError):
        # Fail closed. Both HTTP entries of the SDK answer a body that is not UTF-8 with the
        # JSON-RPC error -32700 before any handler runs, so a handler never sees one today.
        return None


def _same(written: Any, delivered: Any) -> bool:
    """The same identifier, of the same JSON type (the id 1 is not the id "1")."""
    return type(written) is type(delivered) and written == delivered


# The attribute of a server built by `_build_server` that names the Fairmark transport serving
# it: set by `serve_stdio` and `_http_app`, absent when the server was given to any other
# transport (the in-memory transport of the MCP SDK, or `server.run` with streams of its own).
_SERVED_BY = "_fairmark_transport"


def _served(server: Any, transport: str) -> Any:
    """``server``, marked as served by the Fairmark ``transport`` (``stdio`` or ``http``)."""
    setattr(server, _SERVED_BY, transport)
    return server


@functools.cache
def _catalogue_fix(code: str) -> str:
    """The fix of ``code`` in the engine's catalogue, written once there."""
    fix: str = codes(code=code)["entries"][0]["fix"]
    return fix


def _unsupported_transport() -> FairmarkError:
    """``FM-E029``: the transport delivered no text of the request because it is not one of
    Fairmark's (ADR 0022, maintainer decision of 2026-12-23). Its fix names the supported
    routes: stdio, Streamable HTTP, the Python SDK."""
    return _adapter_error(
        "FM-E029",
        "unsupported MCP transport: the transport did not deliver the text of the request "
        "(for example the in-memory transport of the MCP SDK); nothing was computed",
        fix=_catalogue_fix("FM-E029"),
    )


async def _arguments_text(ctx: Any, name: str, served_by: str | None = None) -> str:
    """The text of the arguments of the call that ``ctx`` serves (ADR 0022, decisions 1 and 3).

    Fail closed: the text is used only when the id, method and tool name of the message text
    equal those the SDK delivered; otherwise ``FM-E012`` is raised and nothing is run. A
    member ``params``, ``name`` or ``arguments`` written twice in the envelope is refused with
    ``FM-E001`` ``duplicate``, pointer ``null`` (the envelope is not the input)."""
    message = await _message_text(getattr(ctx, "request", None))
    if message is None:
        # The condition the server observes: whether one of its own transports serves it. A
        # Fairmark transport always delivers the text, so its absence there is a defect (an SDK
        # change, FM-E012); any other transport is not supported (FM-E029).
        if served_by is None:
            raise _unsupported_transport()
        raise _not_kept("no text reached the handler")
    try:
        call = _call_text(message)
    except ValueError:
        raise _not_kept("the text is not a JSON-RPC request") from None
    if not (_same(call.id, ctx.request_id) and _same(call.method, ctx.method)):
        raise _not_kept("its id or method differs from the request delivered")
    if call.duplicate is not None:
        raise _adapter_error(
            "FM-E001",
            f"invalid request: member `{call.duplicate}` of the MCP request appears more than "
            "once; keep one",
            reason="duplicate",
            fix=f"send `{call.duplicate}` once",
        )
    if not _same(call.name, name):
        raise _not_kept("its tool name differs from the request delivered")
    return call.arguments


# ---- stdio: the line of each message travels with it (SDK behaviour 1)

_LINE: contextvars.ContextVar[str | None] = contextvars.ContextVar(
    "fairmark_mcp_line", default=None
)


class _RecordingStdin:
    """The stdin given to the SDK's stdio transport: each line read is kept in a context
    variable of the task that reads it, so that the SDK's snapshot of that context, taken when
    it sends the message made from the line, carries the line."""

    def __init__(self, lines: AsyncIterable[str]) -> None:
        self._lines = lines.__aiter__()

    def __aiter__(self) -> _RecordingStdin:
        return self

    async def __anext__(self) -> str:
        line = await self._lines.__anext__()
        _LINE.set(line)
        return line


class _AttachedLines:
    """The read stream of the stdio transport, each message with its line attached as
    ``ServerMessageMetadata(request_context=<line>)``. ``last_context`` is forwarded, so that
    the SDK's context propagation is unchanged."""

    def __init__(self, inner: Any) -> None:
        self._inner = inner
        self.last_context: contextvars.Context | None = None

    async def receive(self) -> Any:
        from mcp.shared.message import ServerMessageMetadata, SessionMessage

        item = await self._inner.receive()
        self.last_context = getattr(self._inner, "last_context", None)
        line = self.last_context.get(_LINE) if self.last_context is not None else None
        if isinstance(item, SessionMessage) and item.metadata is None and line is not None:
            item = dataclasses.replace(item, metadata=ServerMessageMetadata(request_context=line))
        return item

    def __aiter__(self) -> _AttachedLines:
        return self

    async def __anext__(self) -> Any:
        import anyio

        try:
            return await self.receive()
        except anyio.EndOfStream:
            raise StopAsyncIteration from None

    def close(self) -> None:
        self._inner.close()

    async def aclose(self) -> None:
        await self._inner.aclose()

    async def __aenter__(self) -> _AttachedLines:
        return self

    async def __aexit__(self, *exc: object) -> None:
        await self.aclose()


class _UnownedText(io.TextIOWrapper):
    """A text layer of ``sys.stdin.buffer`` whose close never closes the buffer, as the SDK
    builds its own."""

    def close(self) -> None:
        with contextlib.suppress(ValueError):
            self.detach()


async def _lines_of_stdin() -> AsyncIterator[str]:
    """The lines of the process's stdin, read as the SDK reads them: UTF-8, ``errors="replace"``.

    A byte that is not UTF-8 becomes U+FFFD before Fairmark sees the text, as in the SDK's own
    reader; the engine then reads the replaced text. Fairmark cannot tell such a U+FFFD from one
    the client sent, so it does not try (docs/en/guides/mcp.md, limits of the MCP library)."""
    import anyio

    async for line in anyio.wrap_file(
        _UnownedText(sys.stdin.buffer, encoding="utf-8", errors="replace")
    ):
        yield line


CODES_URI = "fairmark://codes"
"""The resource of the whole code catalogue (SPEC-0014 R14, decision P5)."""

# The resources of one kind: the last segment of the URI and the kind it selects.
_KIND_RESOURCES = {"errors": "error", "warnings": "warning"}
_CODE_TEMPLATE = CODES_URI + "/{code}"
_JSON = "application/json"


def list_resources() -> list[Any]:
    """The resources of the code catalogue: the whole catalogue, its errors and its warnings.
    One entry is read through the template of ``list_resource_templates``."""
    from mcp import types

    return [
        types.Resource(
            uri=CODES_URI,
            name="codes",
            title="Fairmark code catalogue",
            description="Every error code (FM-Ennn) and warning code (FM-Wnnn): meaning, "
            "reasons, fix, methods and the engine version that introduced it.",
            mime_type=_JSON,
        ),
        *(
            types.Resource(
                uri=f"{CODES_URI}/{segment}",
                name=f"codes-{segment}",
                title=f"Fairmark {kind} codes",
                description=f"The {kind} codes of the Fairmark code catalogue.",
                mime_type=_JSON,
            )
            for segment, kind in _KIND_RESOURCES.items()
        ),
    ]


def list_resource_templates() -> list[Any]:
    """The template of one entry of the code catalogue, ``fairmark://codes/{code}``."""
    from mcp import types

    return [
        types.ResourceTemplate(
            uri_template=_CODE_TEMPLATE,
            name="code",
            title="One Fairmark code",
            description="One entry of the code catalogue, for example fairmark://codes/FM-E004; "
            "an unknown code is refused with error FM-E028.",
            mime_type=_JSON,
        )
    ]


def _resource_filters(uri: str) -> tuple[str | None, str | None]:
    """The filters ``(kind, code)`` a catalogue URI names. An URI outside the catalogue is
    refused with ``FM-E001`` ``enum``, the resource forms in ``expected``."""
    if uri == CODES_URI:
        return None, None
    segment = uri.removeprefix(CODES_URI + "/") if uri.startswith(CODES_URI + "/") else ""
    if segment in _KIND_RESOURCES:
        return _KIND_RESOURCES[segment], None
    if segment and "/" not in segment:
        return None, segment
    expected = [CODES_URI, *(f"{CODES_URI}/{s}" for s in _KIND_RESOURCES), _CODE_TEMPLATE]
    message = f"unknown resource: {uri}"
    raise _adapter_error("FM-E001", message, reason="enum", expected=expected)


def read_resource(uri: str) -> Any:
    """One read of a catalogue resource: the engine's catalogue response as JSON text. A
    refusal (an unknown code is ``FM-E028``) is the JSON-RPC error ``-32602`` (invalid params)
    whose ``data`` is the whole error report, as the tool returns it in ``error``."""
    from mcp import types
    from mcp.shared.exceptions import MCPError
    from mcp.types import INVALID_PARAMS

    try:
        kind, code = _resource_filters(uri)
        response = codes(kind=kind, code=code)
    except FairmarkError as err:
        log_event(logger, "resource_read", uri=uri, outcome=err.code)
        raise MCPError(INVALID_PARAMS, err.message, err.report) from None
    log_event(logger, "resource_read", uri=uri, outcome="ok")
    return types.ReadResourceResult(
        contents=[
            types.TextResourceContents(
                uri=uri, mime_type=_JSON, text=json.dumps(response, ensure_ascii=False)
            )
        ]
    )


MISSING_EXTRA = 'The MCP server needs the extra: pip install "fairmark[mcp]"'


def _require_extra() -> None:
    """Stop with the install command when a module of the `mcp` extra is missing.

    `pip install fairmark` installs the `fairmark-mcp` command without the extra; one check
    before either transport starts replaces a traceback with the command that fixes it.
    """
    try:
        import anyio  # noqa: F401
        import mcp  # noqa: F401
        import uvicorn  # noqa: F401
    except ImportError as err:
        raise SystemExit(MISSING_EXTRA) from err


def _build_server(
    areas: Iterable[str] | None = None,
    compact: bool = False,
    number_format: str = tools.STANDARD,
) -> Any:
    """The MCP server. ``number_format`` is fixed here for the tool schemas and the calls; an
    unknown format raises the engine's report before the server exists."""
    from mcp import types
    from mcp.server.lowlevel import Server

    _number_format(number_format)
    # The input schema of each listed tool, built once. On the newer protocol revision the SDK
    # checks the `Mcp-Param-*` headers of every `tools/call` against the schema of its tool;
    # without this lookup it runs the whole `tools/list` handler for each call.
    schemas = {
        d["name"]: d["parameters"]
        for d in tools.definitions(compact=compact, areas=areas, number_format=number_format)
    }

    async def on_list_tools(ctx: Any, params: Any) -> Any:
        listed = await list_tools(areas=areas, compact=compact, number_format=number_format)
        return types.ListToolsResult(tools=listed)

    async def on_call_tool(ctx: Any, params: Any) -> Any:
        # The engine reads the arguments as the client wrote them (ADR 0022); the parsed
        # `params.arguments` is never used, so a broken pairing is a refusal, not a result.
        started = time.perf_counter()
        try:
            text = await _arguments_text(ctx, params.name, getattr(server, _SERVED_BY, None))
        except FairmarkError as err:
            return _tool_result(params.name, {"error": err.report}, started)
        return call_tool(params.name, text, number_format)

    async def on_list_resources(ctx: Any, params: Any) -> Any:
        return types.ListResourcesResult(resources=list_resources())

    async def on_list_resource_templates(ctx: Any, params: Any) -> Any:
        return types.ListResourceTemplatesResult(resource_templates=list_resource_templates())

    async def on_read_resource(ctx: Any, params: Any) -> Any:
        return read_resource(params.uri)

    server = Server(
        "fairmark",
        version=ENGINE_VERSION,
        instructions=INSTRUCTIONS,
        get_tool_input_schema=schemas.get,
        on_list_tools=on_list_tools,
        on_call_tool=on_call_tool,
        on_list_resources=on_list_resources,
        on_list_resource_templates=on_list_resource_templates,
        on_read_resource=on_read_resource,
    )
    return server


async def serve_stdio(
    areas: Iterable[str] | None = None,
    compact: bool = False,
    number_format: str = tools.STANDARD,
    *,
    stdin: AsyncIterable[str] | None = None,
    stdout: Any = None,
) -> None:
    """Serve MCP on stdio. ``stdin`` (an async iterable of lines) and ``stdout`` (an object
    with async ``write`` and ``flush``) replace the process's streams, for tests.

    The server gives the SDK its own stdin (ADR 0022, decision 4), so the SDK claims only
    stdout: stray output still cannot reach the wire, but fd 0 is not diverted to the null
    device. Nothing reads it: the handlers never read stdin and the core performs no I/O."""
    from mcp.server.stdio import stdio_server

    server = _served(_build_server(areas, compact, number_format), "stdio")
    lines = _RecordingStdin(stdin if stdin is not None else _lines_of_stdin())
    async with stdio_server(stdin=lines, stdout=stdout) as (read_stream, write_stream):  # type: ignore[arg-type]
        await server.run(
            _AttachedLines(read_stream), write_stream, server.create_initialization_options()
        )


def _http_app(server: Any, host: str = "127.0.0.1") -> Any:
    """The ASGI app of the Streamable HTTP transport of ``server``, at ``/mcp``."""
    return _served(server, "http").streamable_http_app(streamable_http_path="/mcp", host=host)


def serve_http(
    host: str,
    port: int,
    areas: Iterable[str] | None = None,
    compact: bool = False,
    number_format: str = tools.STANDARD,
) -> None:
    import uvicorn

    app = _http_app(_build_server(areas, compact, number_format), host)
    log_event(logger, "server_start", transport="http", url=f"http://{host}:{port}/mcp")
    uvicorn.run(app, host=host, port=port, log_level="warning")


def _areas(value: str) -> list[str]:
    """`--areas dcf,tvm` -> ["dcf", "tvm"], each a known area."""
    wanted = [a.strip() for a in value.split(",") if a.strip()]
    try:  # an empty selection ("" or ",") is refused like an unknown area
        tools.definitions(areas=wanted)
    except ValueError as err:
        raise argparse.ArgumentTypeError(str(err)) from None
    return wanted


def _known_format(value: str) -> str:
    """`--number-format it` -> "it". The engine reads the value: an unknown one stops the server
    at start with the engine's report, as JSON."""
    try:
        _number_format(value)
    except FairmarkError as err:
        raise argparse.ArgumentTypeError(json.dumps({"error": err.report})) from None
    return value


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    """Command-line options of `fairmark-mcp`."""
    parser = argparse.ArgumentParser(prog="fairmark-mcp", description=__doc__.split("\n")[0])
    parser.add_argument("--http", action="store_true", help="serve Streamable HTTP")
    parser.add_argument("--host", default="127.0.0.1", help="HTTP bind address")
    parser.add_argument("--port", type=int, default=8765, help="HTTP port")
    parser.add_argument("--log-format", choices=["text", "json"], default="text")
    parser.add_argument("--log-level", default="INFO")
    parser.add_argument(
        "--areas",
        type=_areas,
        default=None,
        help="comma-separated areas whose tools are listed, for example dcf,tvm (default: all)",
    )
    parser.add_argument(
        "--compact",
        action="store_true",
        help="list compact tool schemas (repeated descriptions given once, minimal example only)",
    )
    parser.add_argument(
        "--number-format",
        type=_known_format,
        default=tools.STANDARD,
        help="number format of the decimal strings of every call: standard (default, 1000.5) "
        "or it (Italian, 1.000,5); the tool schemas declare it",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> None:
    args = parse_args(argv)
    _require_extra()
    configure(args.log_format, args.log_level)

    if args.http:
        serve_http(args.host, args.port, args.areas, args.compact, args.number_format)
    else:
        import anyio

        anyio.run(serve_stdio, args.areas, args.compact, args.number_format)


if __name__ == "__main__":
    main()
