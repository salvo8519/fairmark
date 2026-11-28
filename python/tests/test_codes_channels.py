"""The code catalogue on every channel (SPEC-0014 R12 to R16, AC9 and AC10).

The engine builds the catalogue response `{engine_version, entries}` and the error of an unknown
code (`FM-E028`) or kind (`FM-E001` `enum`); every channel transports them. Each request below is
sent to the CLI (`fairmark codes`), the Python SDK (`fairmark.codes`), the function-calling tool
(`fairmark_codes` through `dispatch`), the MCP tool and the four MCP resources, and every answer
must be the same JSON after canonical serialisation. A channel that cannot express a request (a
resource with both a kind and a code, a CLI flag for an unknown kind) is left out of it, never
approximated.
"""

from __future__ import annotations

import json
import subprocess
from collections.abc import Callable
from functools import cache
from pathlib import Path
from typing import Any

import anyio
import pytest

import fairmark as fm
from fairmark import tools

pytest.importorskip("mcp")
from mcp import Client
from mcp.shared.exceptions import MCPError

from fairmark import mcp_server

ROOT = Path(__file__).resolve().parents[2]

# What a channel answers: ("ok", the catalogue response) or ("error", the error report).
Answer = tuple[str, Any]
# A request: (kind, code); None leaves the filter out.
Request = tuple[str | None, str | None]

REQUESTS: list[Request] = [
    (None, None),
    ("error", None),
    ("warning", None),
    (None, "FM-E004"),
    (None, "FM-W001"),
    ("error", "FM-E004"),
    ("warning", "FM-E004"),
    (None, "FM-E999"),
]


def canonical(value: Any) -> str:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


# ---------------------------------------------------------------------------------------------
# The channels
# ---------------------------------------------------------------------------------------------


@cache
def cli_binary() -> Path:
    """The `fairmark` binary of this checkout, built once (the Python job of CI has Rust)."""
    subprocess.run(
        ["cargo", "build", "--locked", "--quiet", "-p", "fairmark-cli"], cwd=ROOT, check=True
    )
    metadata = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    )
    return Path(json.loads(metadata.stdout)["target_directory"]) / "debug" / "fairmark"


def via_cli(kind: str | None, code: str | None) -> Answer | None:
    flags = {None: [], "error": ["--errors"], "warning": ["--warnings"]}
    if kind not in flags:
        return None  # the CLI has a flag per kind: an unknown kind cannot be written
    args = [str(cli_binary()), "codes", *flags[kind], *([code] if code else [])]
    # The CLI writes UTF-8 on every platform; the locale encoding of Windows (cp1252 before
    # Python 3.15) would misread a character such as the minus sign.
    done = subprocess.run(args, capture_output=True, encoding="utf-8", check=False)
    if done.returncode == 0:
        return "ok", json.loads(done.stdout)
    return "error", json.loads(done.stderr)["error"]


def via_python(kind: str | None, code: str | None) -> Answer | None:
    try:
        return "ok", fm.codes(kind=kind, code=code)
    except fm.FairmarkError as err:
        return "error", err.report


def _arguments(kind: str | None, code: str | None) -> dict[str, str]:
    return {k: v for k, v in (("kind", kind), ("code", code)) if v is not None}


def _dispatched(out: dict[str, Any]) -> Answer:
    return ("error", out["error"]) if "error" in out else ("ok", out)


def via_tool(kind: str | None, code: str | None) -> Answer | None:
    return _dispatched(tools.dispatch("fairmark_codes", _arguments(kind, code)))


def via_tool_text(kind: str | None, code: str | None) -> Answer | None:
    # The arguments as a provider sends them: a JSON string.
    return _dispatched(tools.dispatch("fairmark_codes", json.dumps(_arguments(kind, code))))


def via_mcp_tool(kind: str | None, code: str | None) -> Answer | None:
    async def call() -> Any:
        async with Client(mcp_server._build_server()) as client:
            return await client.call_tool("fairmark_codes", _arguments(kind, code))

    result = anyio.run(call)
    out = result.structured_content
    assert result.is_error == ("error" in out)
    assert json.loads(result.content[0].text) == out
    return _dispatched(out)


RESOURCE_BY_KIND = {None: "fairmark://codes", "error": "fairmark://codes/errors"}
RESOURCE_BY_KIND["warning"] = "fairmark://codes/warnings"


def resource_uri(kind: str | None, code: str | None) -> str | None:
    if code is not None:
        return f"fairmark://codes/{code}" if kind is None else None
    return RESOURCE_BY_KIND.get(kind)


async def read_resource(uri: str) -> Any:
    """The result of reading `uri` through an MCP client, or the `MCPError` it raised: the
    client raises it inside its task group, so it is caught before the client closes."""
    async with Client(mcp_server._build_server()) as client:
        try:
            return await client.read_resource(uri)
        except MCPError as err:
            return err


def via_mcp_resource(kind: str | None, code: str | None) -> Answer | None:
    uri = resource_uri(kind, code)
    if uri is None:
        return None  # no resource carries both filters, or an unknown kind

    result = anyio.run(read_resource, uri)
    if isinstance(result, MCPError):
        # A refusal is a JSON-RPC error whose `data` is the whole error report.
        return "error", result.data
    (content,) = result.contents
    assert content.uri == uri
    assert content.mime_type == "application/json"
    return "ok", json.loads(content.text)


CHANNELS: dict[str, Callable[[str | None, str | None], Answer | None]] = {
    "cli": via_cli,
    "python": via_python,
    "tool": via_tool,
    "tool_text": via_tool_text,
    "mcp_tool": via_mcp_tool,
    "mcp_resource": via_mcp_resource,
}


def answers(kind: str | None, code: str | None) -> dict[str, Answer]:
    out = {}
    for name, channel in CHANNELS.items():
        answer = channel(kind, code)
        if answer is not None:
            out[name] = answer
    return out


def full() -> dict[str, Any]:
    response: dict[str, Any] = fm.codes()
    return response


# ---------------------------------------------------------------------------------------------
# AC9: the same JSON on every channel
# ---------------------------------------------------------------------------------------------


@pytest.mark.parametrize(("kind", "code"), REQUESTS)
def test_every_channel_returns_the_same_json(kind: str | None, code: str | None) -> None:
    got = answers(kind, code)
    reference = canonical(got["python"])
    for name, answer in got.items():
        assert canonical(answer) == reference, name


def test_every_channel_answers_the_filters_of_ac9() -> None:
    # Without a filter, by kind and by code, the resource included: nothing is left out.
    for kind, code in [(None, None), ("error", None), ("warning", None), (None, "FM-E004")]:
        assert set(answers(kind, code)) == set(CHANNELS), (kind, code)


def test_the_response_is_the_engine_catalogue() -> None:
    response = full()
    assert set(response) == {"engine_version", "entries"}
    assert response["engine_version"] == fm.ENGINE_VERSION
    codes = [e["code"] for e in response["entries"]]
    errors = [c for c in codes if c.startswith("FM-E")]
    warnings = [c for c in codes if c.startswith("FM-W")]
    assert codes == sorted(errors) + sorted(warnings)
    assert len(set(codes)) == len(codes)
    assert "FM-E028" in codes


@pytest.mark.parametrize("kind", ["error", "warning"])
def test_a_kind_selects_its_entries(kind: str) -> None:
    status, response = via_python(kind, None)  # type: ignore[misc]
    assert status == "ok"
    expected = [e for e in full()["entries"] if e["kind"] == kind]
    assert response["entries"] == expected and expected


def test_a_code_selects_one_entry() -> None:
    status, response = via_python(None, "FM-E004")  # type: ignore[misc]
    assert status == "ok"
    (entry,) = response["entries"]
    assert entry["code"] == "FM-E004" and entry["kind"] == "error"


def test_a_code_of_the_other_kind_is_refused_on_every_channel() -> None:
    # Constitution IX: a contradictory request is refused, never answered with no entry.
    got = answers("warning", "FM-E004")
    assert {"python", "tool", "tool_text", "mcp_tool"} <= set(got)
    assert len({canonical(answer) for answer in got.values()}) == 1
    status, report = got["python"]
    assert status == "error"
    assert report["code"] == "FM-E001"
    assert report["reason"] == "conflict"
    assert report["pointer"] is None
    assert "an error code" in report["message"]


@pytest.mark.parametrize(
    ("arguments", "pointer", "reason"),
    [
        ([], "", "type"),
        ({"kinds": "error"}, "/kinds", "unknown_field"),
        ({"code": 4}, "/code", "type"),
        ('{"kind": "error"', None, "syntax"),
    ],
)
def test_the_engine_reads_the_tool_arguments(arguments: Any, pointer: Any, reason: str) -> None:
    out = tools.dispatch("fairmark_codes", arguments)
    report = out["error"]
    assert report["code"] == "FM-E001"
    assert report["reason"] == reason
    if pointer is not None:
        assert report["pointer"] == pointer


def test_null_arguments_are_absent() -> None:
    assert tools.dispatch("fairmark_codes", {"kind": None, "code": None}) == full()


# ---------------------------------------------------------------------------------------------
# AC10: an unknown code is FM-E028 on every channel; an unknown kind is FM-E001 `enum`
# ---------------------------------------------------------------------------------------------


def test_an_unknown_code_is_fm_e028_on_every_channel() -> None:
    known = [e["code"] for e in full()["entries"]]
    got = answers(None, "FM-E999")
    assert set(got) == set(CHANNELS)
    for name, (status, report) in got.items():
        assert status == "error", name
        assert report["code"] == "FM-E028", name
        assert report["reason"] == "enum", name
        assert report["expected"] == known, name
        assert report["pointer"] is None, name


def test_an_unknown_kind_is_fm_e001_enum() -> None:
    got = answers("errors", None)
    assert set(got) == {"python", "tool", "tool_text", "mcp_tool"}
    reports = {canonical(answer) for answer in got.values()}
    assert len(reports) == 1
    status, report = got["python"]
    assert status == "error"
    assert report["code"] == "FM-E001"
    assert report["reason"] == "enum"
    assert report["expected"] == ["error", "warning"]
    assert report["pointer"] is None


def test_the_cli_refuses_both_kinds() -> None:
    done = subprocess.run(
        [str(cli_binary()), "codes", "--errors", "--warnings"], capture_output=True, check=False
    )
    assert done.returncode != 0
    assert done.stdout == b""
    assert b"cannot be used with" in done.stderr


# ---------------------------------------------------------------------------------------------
# R14: the tool is listed for every provider, whatever `areas` selects (decision P14), and the
# four resources are listed (decision P5)
# ---------------------------------------------------------------------------------------------


def _names(defs: list[dict[str, Any]]) -> list[str]:
    return [
        str(d.get("name") or d.get("function", {}).get("name") or d.get("function_name"))
        for d in defs
    ]


@pytest.mark.parametrize("provider", sorted(tools.PROVIDERS))
@pytest.mark.parametrize("areas", [None, ["tvm"], "statements"])
def test_the_tool_is_listed_for_every_provider(provider: str, areas: Any) -> None:
    for compact in (False, True):
        names = _names(tools.for_provider(provider, compact=compact, areas=areas))
        assert names.count("fairmark_codes") == 1, (provider, areas, compact)


@pytest.mark.parametrize("portable", [False, True])
def test_the_tool_takes_the_two_filters(portable: bool) -> None:
    (tool,) = [d for d in tools.definitions(portable) if d["name"] == "fairmark_codes"]
    parameters = tool["parameters"]
    assert parameters["type"] == "object"
    assert set(parameters["properties"]) == {"kind", "code"}
    # The schema of an optional choice, as for a method tool: an enum, nullable unless portable.
    kind = parameters["properties"]["kind"]
    choices = [kind, *kind.get("anyOf", [])]
    assert [c["enum"] for c in choices if "enum" in c] == [["error", "warning"]]
    assert parameters.get("additionalProperties", False) is False
    assert parameters.get("required", []) == []


def test_the_mcp_server_lists_the_tool_whatever_areas_select() -> None:
    async def listed(areas: list[str] | None) -> list[str]:
        return [t.name for t in await mcp_server.list_tools(areas=areas)]

    assert anyio.run(listed, ["tvm"]).count("fairmark_codes") == 1
    assert anyio.run(listed, None).count("fairmark_codes") == 1


def test_the_mcp_server_lists_the_four_resources() -> None:
    async def listed() -> tuple[Any, Any]:
        async with Client(mcp_server._build_server(areas=["tvm"])) as client:
            return await client.list_resources(), await client.list_resource_templates()

    resources, templates = anyio.run(listed)
    assert sorted(r.uri for r in resources.resources) == [
        "fairmark://codes",
        "fairmark://codes/errors",
        "fairmark://codes/warnings",
    ]
    assert [t.uri_template for t in templates.resource_templates] == ["fairmark://codes/{code}"]
    for item in [*resources.resources, *templates.resource_templates]:
        assert item.mime_type == "application/json"
        assert item.description


@pytest.mark.parametrize(
    "arguments",
    [{"kinds": "error"}, {"kind": 1}, {"code": ["FM-E004"]}, "[]"],
)
def test_the_tool_refuses_arguments_it_does_not_define(arguments: Any) -> None:
    out = tools.dispatch("fairmark_codes", arguments)
    assert out["error"]["code"] == "FM-E001"
    assert out["error"]["reason"] in {"unknown_field", "type"}


def test_an_unknown_resource_is_refused() -> None:
    refusal = anyio.run(read_resource, "fairmark://nothing")
    assert isinstance(refusal, MCPError)
    assert refusal.data["code"] == "FM-E001"
    assert refusal.data["reason"] == "enum"
    assert "fairmark://codes/{code}" in refusal.data["expected"]


def test_an_unknown_method_tool_is_still_fm_e007() -> None:
    assert tools.dispatch("fairmark_nope", {})["error"]["code"] == "FM-E007"
