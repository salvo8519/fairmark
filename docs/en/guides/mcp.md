# MCP server

--8<-- "docs/_includes/development-version.md"

`fairmark-mcp` exposes every method as an MCP tool. By default it runs locally over stdio, so
there is no server to host and no data leaves your machine. With `--http` it serves the
Streamable HTTP transport, for n8n and other clients that connect over HTTP.

## Configure your client

```json
{
  "mcpServers": {
    "fairmark": { "command": "uvx", "args": ["--from", "fairmark[mcp]", "fairmark-mcp"] }
  }
}
```

Or install it in an environment with the `mcp` extra, `pip install "fairmark[mcp]"`, and use
`"command": "fairmark-mcp"`. A plain `pip install fairmark` also installs the command, but
without the extra it stops at once with the install command above.

For Claude Desktop, an extension installed from one file, without this configuration, is
described in [Claude Desktop extension](claude-desktop.md), with its current status.

For Claude Code, a plugin installs the server together with the Fairmark skill: see
[Skill for Claude and plugin for Claude Code](claude-skill-and-plugin.md).

## HTTP mode (n8n and remote clients)

```bash
fairmark-mcp --http                                # http://127.0.0.1:8765/mcp
fairmark-mcp --http --host 0.0.0.0 --port 8765 --log-format json
```

In n8n: add an **MCP Client Tool** to the AI Agent node, choose the HTTP Streamable transport
and set the URL to `http://<host>:8765/mcp`. The agent then sees every Fairmark method as a tool.

The server binds to `127.0.0.1` by default. Expose it on a network only behind your own
authentication (reverse proxy, VPN): the HTTP mode has no built-in access control.

## Fewer or smaller tools

By default the server lists every tool with its full schema. Two options reduce what the
model sees, for clients with a limited context or a narrow task:

```bash
fairmark-mcp --areas dcf,tvm          # only the tools of these areas
fairmark-mcp --compact                # compact schemas
fairmark-mcp --http --areas statements,ratios --compact
```

In a client configuration, add them to `args`, for example `["--from", "fairmark[mcp]",
"fairmark-mcp", "--areas", "dcf,tvm"]`. The areas are the part of the method id before the dot
(`analysis`, `coc`, `dates`, `dcf`, `loans`, `rates`, `ratios`, `series`, `statements`, `tv`,
`tvm`); an empty selection or an unknown area stops the server with the list of known ones. The
compact profile is the one of [function calling](function-calling.md#compact-profile): exactly
the same inputs are accepted as without it, and every enum value keeps its meaning. A tool
outside the selected areas is not listed, but a call to it is still executed.

## Numbers in the Italian format

`--number-format it`, in stdio and HTTP mode, makes every tool read decimal strings in the
Italian format (`"1.000,5"` is 1000.5): the schemas the model sees declare the Italian pattern
and state the format, and every call is read in it. The format is fixed when the server
starts, never chosen by the model; an unknown format stops the server with the engine's
`FM-E001` report. See [number formats](../reference/number-formats.md).

```bash
fairmark-mcp --number-format it
fairmark-mcp --http --number-format it --areas dcf
```

## Logs

Logs go to stderr; `--log-format json` writes one JSON object per line with the tool, the
outcome (`ok` or an error code), the duration and the input hash. Logs never contain
financial values.

## What the client gets

- One tool per method (`fairmark_dcf_fcff`, `fairmark_tvm_npv`, ...), with the full input
  schema, marked read-only and idempotent.
- The meaning of every enum value in the field description, and input examples taken from
  golden cases in the schema `examples` keyword (minimal first, then maximal where useful;
  see [function calling](function-calling.md#examples)).
- The status and the version of each method in the tool's `_meta`, for example
  `{"fairmark/status": "available", "fairmark/method_version": "2"}`; the status is
  `"available"` or `"preview"`, and the version is the one every result reports in
  `meta.method_version` (see [method versions](../project/releases.md#method-versions)).
  The description of a preview tool has "(preview)" after the title and a sentence starting
  "Status: preview", so a model sees it before calling. The
  [method status](../project/releases.md#method-status) page defines both statuses.
- Results that may gain new fields within a method version: clients ignore fields they do
  not know; a new field is an additive change.
- Results that may gain new enumeration values within a method version: a value added to an
  output enumeration is not a breaking change, so a client accepts a value it does not know
  (for example by showing it as text) instead of rejecting the result.
- The tool `fairmark_codes` and the resources `fairmark://codes`, `fairmark://codes/errors`,
  `fairmark://codes/warnings` and `fairmark://codes/{code}`: the
  [code catalogue](../reference/errors.md#the-code-catalogue), whole, by kind or one entry.
  An unknown code is refused with `FM-E028`.
- Server instructions telling the model to use the tools for every number, to cite
  `explain.steps`, to tell the user when a result comes from a preview method, and to present
  every result as a calculation under the user's responsibility, never as advice (see the
  [disclaimer](../disclaimer.md)).
- Results as structured content (the full JSON envelope) and as text.
- Errors flagged with `isError`, with the whole error report as structured content: the
  stable code, the argument to correct (`pointer`), the sub-kind (`reason`), the accepted
  values (`expected`), the fix and every input error found (`errors`), so the model can
  correct its call in one round (see [the error report](../reference/errors.md#the-error-report)).
- Decimals declared as strings in every tool schema (see
  [function calling](function-calling.md#schemas-the-model-sees)). A client that sends a JSON
  number with more than 17 significant digits loses digits in the MCP library, which reads it
  as a binary float before Fairmark sees it. The server passes the pointer of every argument
  that arrived as a float to the engine, which reports it as warning `FM-W017` in
  `diagnostics.warnings`, at that pointer, echoed in the conventions as
  ``warning FM-W017: `/rate` arrived as a binary floating-point number (…)``; the server never
  changes the result. The SDK, function calling and LangChain report floats in the same way.
- Arguments read by the JSON reader of the MCP library, not by the engine: the server receives
  them already parsed, so a few inputs reach Fairmark changed. A key written twice runs with
  its last value, without an error. `NaN`, `Infinity` and `1e400` are refused with `FM-E001`
  at the pointer of the argument; the CLI refuses `NaN` and `Infinity` as text that is not JSON,
  with no pointer, and its report for `1e400` in a whole-number field quotes the number as
  written. `-0` is read as `0`. A fractional number is a binary float and gives `FM-W017`, as
  above. Every other input gives the same result or error report as the CLI and the SDK.
