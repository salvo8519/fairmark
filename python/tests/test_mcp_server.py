"""MCP server options (issue #264): tool subsets by area and the compact profile."""

from __future__ import annotations

import json
import sys
from typing import Any

import anyio
import pytest

import fairmark as fm
from fairmark import mcp_server

METHODS = sorted(m["id"] for m in fm.methods())


@pytest.mark.parametrize("argv", [[], ["--http"]])
@pytest.mark.parametrize("missing", ["mcp", "anyio", "uvicorn"])
def test_mcp_without_the_extra_says_how_to_install_it(
    monkeypatch: pytest.MonkeyPatch, argv: list[str], missing: str
) -> None:
    # `pip install fairmark` installs the `fairmark-mcp` command without the `mcp` extra.
    # Both transports stop with the install command, never with a traceback.
    monkeypatch.setitem(sys.modules, missing, None)
    with pytest.raises(SystemExit) as stop:
        mcp_server.main(argv)
    assert stop.value.code == 'The MCP server needs the extra: pip install "fairmark[mcp]"'


def test_mcp_lists_all_tools_by_default() -> None:
    listed = anyio.run(mcp_server.list_tools)
    assert len(listed) == len(METHODS) + 1  # and the code catalogue, SPEC-0014 R14
    assert all("examples" in t.input_schema for t in listed)


def test_mcp_meta_reports_status_and_method_version() -> None:
    # ADR 0012 and ADR 0014 G8: the version beside the status, as in the catalogue.
    listed = {t.name: t.meta for t in anyio.run(mcp_server.list_tools)}
    for m in fm.methods():
        meta = listed[fm.tools.tool_name(m["id"])]
        assert meta == {"fairmark/status": m["status"], "fairmark/method_version": m["version"]}


def test_mcp_areas_and_compact() -> None:
    async def listed() -> list[Any]:
        return await mcp_server.list_tools(areas=["statements"], compact=True)

    tools_ = anyio.run(listed)
    # The code catalogue is listed whatever `areas` selects (decision P14).
    assert [t.name for t in tools_] == ["fairmark_statements_reorganise", "fairmark_codes"]
    assert '"default": null' not in json.dumps(tools_[0].input_schema)


def test_mcp_command_line_options() -> None:
    args = mcp_server.parse_args(["--areas", "dcf, tvm", "--compact"])
    assert args.areas == ["dcf", "tvm"] and args.compact is True
    args = mcp_server.parse_args([])
    assert args.areas is None and args.compact is False
    with pytest.raises(SystemExit):
        mcp_server.parse_args(["--areas", "nope"])
    for empty in ("", ",", " , "):
        with pytest.raises(SystemExit):
            mcp_server.parse_args(["--areas", empty])
