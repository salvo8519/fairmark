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

Bound to `127.0.0.1`, the server answers only requests addressed to that name: a client in a
container gets HTTP 421 `Invalid Host header`. The [n8n quickstart](quickstart-n8n.md) covers
this case.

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
  [function calling](function-calling.md#schemas-the-model-sees)). The engine also accepts JSON
  numbers, and reads them exactly.
- Arguments read by the engine as the client sent them (ADR 0022): the server takes the text of
  `params.arguments` from the request and gives it to the engine unchanged, on stdio and on both
  entries of Streamable HTTP. The same arguments text gives the same result or the same error
  report as the CLI. A key written twice is refused with `FM-E001` `duplicate`; `NaN` and
  `Infinity` are refused as text that is not JSON, with no pointer, as on the CLI; every number
  is read exactly, and one with more digits than a decimal holds is rounded and reported as
  `FM-W001`. `FM-W017` never appears in an MCP result. A member `params`, `name` or `arguments`
  written twice in the request itself is refused with `FM-E001` `duplicate`, pointer `null` (the
  request is not the input). Absent `arguments` means no arguments (`{}`); `"arguments": null`
  is given to the engine, which refuses it as the CLI refuses `null`. The server never uses the
  arguments as the MCP library parsed them: on the server that `fairmark-mcp` starts (stdio or
  Streamable HTTP), when the text of a call cannot be paired with the call, the call is refused
  with `FM-E012` and nothing runs; please report it. A transport that does not deliver the
  request text, such as the in-memory transport of the MCP SDK, is not supported: the call is
  refused with `FM-E029`, nothing is computed, and the fix names the supported routes (stdio,
  Streamable HTTP, or `fairmark.run` in Python, with the same results).
- Limits that belong to the MCP library, not to Fairmark. An `arguments` value that is not an
  object (an array, a number, malformed JSON) is refused by the library before Fairmark sees it:
  a JSON-RPC error (`-32602` invalid params, or a parse error); on stdio the library drops a
  line that is not JSON without an answer. A message on stdio has no size limit; on Streamable
  HTTP the library answers a request body above 4 MiB with HTTP 413. Bytes that are not UTF-8:
  on stdio each is replaced by U+FFFD before Fairmark sees the text, which the engine then reads
  (a field name or a string with that character); on Streamable HTTP the library answers the
  request with the JSON-RPC error `-32700` (parse error) and no tool runs. Fairmark cannot tell a
  U+FFFD that replaced a byte from one the client sent. On stdio the server gives
  the library its own reader of standard input, so standard input is not redirected to the null
  device while the server runs: stray output still cannot reach the protocol stream, and nothing
  in Fairmark reads standard input.
