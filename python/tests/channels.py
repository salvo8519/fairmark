"""The channels of Fairmark as the cross-channel tests drive them: the `fairmark` binary of this
checkout and the MCP server started as a process, over stdio or Streamable HTTP, with its
command-line options."""

from __future__ import annotations

import json
import os
import socket
import subprocess
import sys
import time
from collections.abc import AsyncIterator
from contextlib import asynccontextmanager
from functools import cache
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]


def canonical(value: Any) -> str:
    """`value` as canonical JSON: two answers are the same when these texts are equal."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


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


def cli_raw(*args: str, stdin: str | None = None) -> subprocess.CompletedProcess[str]:
    """`fairmark <args>` as a process, stdin given and stdout and stderr captured as text; stopped
    after 60 s, so that a hung process fails the test instead of the job."""
    # The CLI writes UTF-8 on every platform; the locale encoding of Windows (cp1252 before
    # Python 3.15) would misread a character such as the minus sign.
    return subprocess.run(
        [str(cli_binary()), *args],
        input=stdin,
        capture_output=True,
        encoding="utf-8",
        check=False,
        timeout=60,
    )


def cli(*args: str, stdin: str | None = None) -> tuple[str, Any]:
    """`fairmark <args>`: ("ok", the JSON of stdout) or ("error", the `error` of stderr)."""
    done = cli_raw(*args, stdin=stdin)
    if done.returncode == 0:
        return "ok", json.loads(done.stdout)
    return "error", json.loads(done.stderr)["error"]


MCP_COMMAND = [sys.executable, "-m", "fairmark.mcp_server"]
"""The MCP server of the installed package, as `fairmark-mcp` starts it."""


@asynccontextmanager
async def mcp_stdio(*options: str) -> AsyncIterator[Any]:
    """An MCP client of the server started as `fairmark-mcp <options>` over stdio."""
    from mcp import Client, StdioServerParameters

    params = StdioServerParameters(command=MCP_COMMAND[0], args=[*MCP_COMMAND[1:], *options])
    async with Client(params) as client:
        yield client


@asynccontextmanager
async def mcp_in_process(server: Any) -> AsyncIterator[Any]:
    """An MCP client of `server` (a server of `fairmark.mcp_server._build_server`) in process,
    over the real Streamable HTTP transport through ASGI. The SDK's in-memory transport carries
    no message text, which the server reads its arguments from: a tool call through it is
    refused with FM-E012 (ADR 0022)."""
    import httpx2
    from mcp import Client
    from mcp.client.streamable_http import streamable_http_client

    from fairmark import mcp_server

    app = mcp_server._http_app(server)
    # The Host of a local server: the SDK refuses any other (DNS-rebinding protection).
    url = "http://127.0.0.1:8765"
    async with app.router.lifespan_context(app):
        transport = httpx2.ASGITransport(app=app)
        async with (
            httpx2.AsyncClient(transport=transport, base_url=url) as http,
            Client(streamable_http_client(f"{url}/mcp", http_client=http)) as client,
        ):
            yield client


def _free_port() -> int:
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port: int = probe.getsockname()[1]
        return port


@asynccontextmanager
async def mcp_http(*options: str) -> AsyncIterator[Any]:
    """An MCP client of the server started as `fairmark-mcp --http <options>` on a free local
    port; the process is stopped on exit."""
    from mcp import Client

    port = _free_port()
    server = subprocess.Popen(
        [*MCP_COMMAND, "--http", "--port", str(port), *options],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )
    # A local address is never sent through a proxy of the environment.
    previous = os.environ.get("NO_PROXY")
    os.environ["NO_PROXY"] = ",".join(filter(None, [previous, "127.0.0.1", "localhost"]))
    try:
        deadline = time.monotonic() + 60
        while True:
            if server.poll() is not None:
                raise RuntimeError(server.stderr.read().decode() if server.stderr else "")
            try:
                socket.create_connection(("127.0.0.1", port), timeout=1).close()
                break
            except OSError:
                if time.monotonic() > deadline:
                    raise
                time.sleep(0.1)
        async with Client(f"http://127.0.0.1:{port}/mcp") as client:
            yield client
    finally:
        server.terminate()
        server.wait(timeout=30)
        if server.stderr:
            server.stderr.close()
        if previous is None:
            os.environ.pop("NO_PROXY", None)
        else:
            os.environ["NO_PROXY"] = previous


def mcp_answer(result: Any) -> tuple[str, Any]:
    """A tool result of the MCP client as ("ok", envelope) or ("error", report)."""
    out = result.structured_content
    assert result.is_error == ("error" in out)
    assert json.loads(result.content[0].text) == out
    return ("error", out["error"]) if "error" in out else ("ok", out)
