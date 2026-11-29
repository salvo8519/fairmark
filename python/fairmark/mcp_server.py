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
import json
import logging
import time
from collections.abc import Iterable
from typing import Any

from . import ENGINE_VERSION, tools
from ._core import FairmarkError, _number_format, codes, methods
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
    the call are read in ``number_format``, the format of the listed tools."""
    from mcp import types

    started = time.perf_counter()
    # A JSON number read as a binary float by the MCP library is reported by the engine as
    # warning FM-W017: `tools.dispatch` runs it through `run_json`, which passes its pointer;
    # the envelope is not changed here.
    out = tools.dispatch(name, arguments, number_format=number_format)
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
    report = {"code": "FM-E001", "message": message, "reason": "enum", "expected": expected}
    raise FairmarkError("FM-E001", message, report)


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

    async def on_list_tools(ctx: Any, params: Any) -> Any:
        listed = await list_tools(areas=areas, compact=compact, number_format=number_format)
        return types.ListToolsResult(tools=listed)

    async def on_call_tool(ctx: Any, params: Any) -> Any:
        return call_tool(params.name, params.arguments or {}, number_format)

    async def on_list_resources(ctx: Any, params: Any) -> Any:
        return types.ListResourcesResult(resources=list_resources())

    async def on_list_resource_templates(ctx: Any, params: Any) -> Any:
        return types.ListResourceTemplatesResult(resource_templates=list_resource_templates())

    async def on_read_resource(ctx: Any, params: Any) -> Any:
        return read_resource(params.uri)

    return Server(
        "fairmark",
        version=ENGINE_VERSION,
        instructions=INSTRUCTIONS,
        on_list_tools=on_list_tools,
        on_call_tool=on_call_tool,
        on_list_resources=on_list_resources,
        on_list_resource_templates=on_list_resource_templates,
        on_read_resource=on_read_resource,
    )


async def serve_stdio(
    areas: Iterable[str] | None = None,
    compact: bool = False,
    number_format: str = tools.STANDARD,
) -> None:
    from mcp.server.stdio import stdio_server

    server = _build_server(areas, compact, number_format)
    async with stdio_server() as (read_stream, write_stream):
        await server.run(read_stream, write_stream, server.create_initialization_options())


def serve_http(
    host: str,
    port: int,
    areas: Iterable[str] | None = None,
    compact: bool = False,
    number_format: str = tools.STANDARD,
) -> None:
    import uvicorn

    server = _build_server(areas, compact, number_format)
    app = server.streamable_http_app(streamable_http_path="/mcp", host=host)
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
