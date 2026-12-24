# ADR 0022 — MCP tool arguments read by the engine from the request text

Status: accepted · 2026-12-23 (from the review of PR #529; approved by the maintainer on 2026-12-23)

## Context

The CLI and function calling with text arguments (`tools.dispatch(name, text)`) give the engine
the exact text of the input. The engine refuses a repeated key (`FM-E001` `duplicate`), refuses
`NaN` and `Infinity` as text that is not JSON, reads every number exactly (ADR 0014 G7) and
reports a number with more digits than a decimal holds as `FM-W001`.

The MCP server never sees that text. The MCP SDK (`mcp` 2.3.0, extra `mcp>=2.3,<3`) parses the
JSON-RPC message with its own reader and calls the `tools/call` handler with
`params.arguments` already converted to Python values. `call_tool` then passes that mapping to
`tools.dispatch`. Verified in the SDK source and pinned by
`test_the_mcp_transport_limits_are_as_documented`:

- a key written twice runs with its last value, without an error (constitution III: never a
  guess);
- `NaN`, `Infinity` and `1e400` become floats; the adapter sends them as `"nan"` or `10**400`,
  so the engine refuses them with a report that differs from the CLI's;
- `-0` becomes `0`;
- every fractional number becomes a binary float: digits beyond about 17 are lost before
  Fairmark sees them, and the engine can only report `FM-W017` (SPEC-0014 R33). `FM-W001` for a
  number longer than a decimal is never raised, because the digits are already gone;
- `"arguments": null` reaches the handler as `None` and runs as `{}` (`params.arguments or {}`).

The reader is not even one reader. The session entry of streamable HTTP and the stdio transport
use pydantic-core (`pydantic_core.from_json`, `validate_json`); the entry for the newer protocol
revision (`_streamable_http_modern.py`) uses Python `json.loads`. What reaches Fairmark depends
on the protocol revision the client negotiates. `test_adapter_consistency.py` compares MCP only
on the inputs both readers keep unchanged (`mcp_safe`), and only through the request model, not
through a transport.

Goal: an analyst who uses Fairmark through an MCP client (Claude Desktop, an agent, n8n) gets
the same result or the same error report as with the CLI, for the same arguments text.

Constraints: constitution III, IV (adapters translate, never compute) and IX (nothing changes
silently); ADR 0014 G5 and G7; SPEC-0014 R33; one maintainer; the 10-minute pull request gate
(ADR 0021).

What the SDK provides, verified in 2.3.0:

- `stdio_server(stdin=..., stdout=...)` accepts its own streams. Its reader turns each line into
  exactly one item of the read stream (a message or the parse exception), through a stream with
  no buffer.
- Every message carries `SessionMessage.metadata`. When it is a `ServerMessageMetadata`, its
  `request_context` becomes `ctx.request` of the handler (`ServerRunner._make_context`).
- Both HTTP entries set `request_context` to the Starlette `Request` of the POST, whose body
  they read with `await request.body()`. Starlette keeps that body on the request, so the
  handler can read the same bytes again. One POST holds one JSON-RPC message (a batch is
  refused).
- Requests are handled concurrently (`start_soon` per request). JSON-RPC ids are chosen by the
  client and can repeat.
- Message size (clarified on 2026-12-23, verified in `mcp` 2.3.0): stdio does not limit it;
  the Streamable HTTP app refuses a request body above 4 MiB with HTTP 413
  (`RequestBodyLimitMiddleware`, the default of `max_request_body_size`), before the message is
  read.

## Options

### (a) Keep the request text and give the engine the text of `params.arguments`

The transport keeps the raw text of each message; the handler takes the text of
`params.arguments` from it and calls `tools.dispatch(name, text)`, the path the CLI and function
calling already use.

Two ways to connect the text to its call:

- **(a1) A map by request id**, filled by a recording stdin and by an ASGI middleware. Ids are
  client-chosen and can collide (a reused id on stdio, the same id in two HTTP sessions);
  entries of cancelled or unanswered requests leak unless cleaned; concurrent handlers need a
  lock. Rejected.
- **(a2) The text travels with its message.** HTTP needs no middleware: the handler reads the
  body from `ctx.request`. On stdio, a recording stdin passed to `stdio_server` keeps the last
  line read, and a thin wrapper of the read stream attaches it to the message the SDK produced
  from it, as `ServerMessageMetadata(request_context=<the line>)`, forwarding `last_context` so
  that the SDK's context propagation is unchanged. No shared state, no id, nothing to clean:
  the text lives as long as its request.

Correctness: the engine reads every argument as the CLI does. Thinness: the adapter locates a
span of text and never reads a value. Maintenance: about 100 lines in `mcp_server.py`, which
depend on the three SDK behaviours listed above. Security: one more copy of each message in
flight, no unbounded structure; the scanner is linear and not recursive.

### (b) Keep the SDK parsing and only document it (status quo)

No code. A repeated key keeps running silently with its last value (III), digits beyond 17 stay
lost, and the documented limits are those of one of the two readers. The guarantees of MCP stay
weaker than those of the CLI for the users that the project targets first (agents).

### (c) One string field for the whole input in every tool

Each tool schema becomes `{"input": "<JSON text>"}`. The engine would see the exact text, but
every tool loses its schema, its patterns, its enum descriptions and its examples (ADR 0006,
SPEC-0014 R38); models must escape JSON inside a string, which they do less reliably than
filling an object; clients can no longer validate a call before sending it. A breaking change
of every MCP tool. Rejected.

### (d) Replace the SDK transport with a minimal JSON-RPC server of our own

Full control of the text, at the cost of implementing and following the MCP protocol alone:
initialization and protocol revisions (the SDK already serves two eras), sessions, streamable
HTTP with SSE, cancellation, Origin and DNS-rebinding protection
(`TransportSecurityMiddleware`). For one maintainer this is a permanent cost and a security
surface on HTTP. Rejected.

## Decision

Option (a2).

1. **The text of the arguments.** A function of `mcp_server.py` takes the message text (the
   stdio line, or the HTTP body decoded as UTF-8) and returns the text of `params.arguments`,
   with the `id`, `method` and `params.name` of the message. It is a lexical scanner: it tracks
   strings, escapes and nesting to find the span of each member, and converts no value (no
   number is read in Python, so no limit of the Python reader applies). A member `params`,
   `arguments` or `name` written twice in the envelope is refused with `FM-E001` `duplicate`,
   pointer `null` (the envelope is not the input). Absent `arguments` is the text `{}` (the
   MCP meaning of "no arguments"); `"arguments": null` is given to the engine as `null`, which
   it refuses as the CLI does.
2. **The call.** `on_call_tool` takes the text from `ctx.request` and calls
   `call_tool(name, text, number_format)`, which calls `tools.dispatch(name, text)` unchanged.
   `call_tool` still accepts a mapping, as today, for callers in Python.
3. **Fail closed.** The text is used only when the `id`, `method` and `name` it holds equal
   those the SDK delivered (`ctx.request_id`, `ctx.method`, `params.name`). When the text is
   missing or does not match, the call is refused with `FM-E012` (internal error, please
   report), whose message says that the transport did not keep the text of the call. It never
   falls back to the parsed arguments. A broken pairing after an SDK update therefore shows as a
   refusal, never as a result computed on other arguments.
4. **stdio.** `serve_stdio` passes its own stdin, a UTF-8 text wrapper of `sys.stdin.buffer`
   with `errors="replace"`, as the SDK builds it. The SDK then claims only stdout: stray output
   still cannot reach the wire, but fd 0 is no longer diverted to the null device. Fairmark's
   handlers never read stdin and the core performs no I/O (constitution V), so nothing reads
   it; the guide states it.
5. **SDK version.** The extra pins the minor version: `mcp>=2.3,<2.4` (since 2026-12-24
   `mcp>=2.4,<2.5`, see the clarification below). The three SDK behaviours
   the hook relies on are named in a comment of the hook and each is pinned by a test. A new
   minor version reaches users only after a Dependabot pull request has passed CI with it, so
   an agent that runs the server through `uvx` and an analyst who imports `fairmark[mcp]` in an
   agentic script both get a combination that was tested. With a range up to `<3`, an analyst's
   environment could resolve a newer, untested 2.x: decision 3 would then refuse every call, a
   safe failure but an outage the analyst did not choose. The cost is one Dependabot pull
   request per minor version, decided by CI (maintainer decision of 2026-12-23).
   Clarified on 2026-12-23: the pin holds the minor version only. A patch version `2.3.x`
   reaches users as soon as it is published, since `>=2.3,<2.4` admits it; the weekly
   maintenance run (`maintenance.yml`, lock files upgraded, every input on every MCP transport)
   tries it within a week, and a break of the hook shows there as a refusal (decision 3). A new
   minor version waits for the Dependabot pull request and its CI.
   Clarified on 2026-12-24: adopting a new minor version moves both bounds of the extra to it
   (`mcp>=2.4,<2.5` with the SDK 2.4), so the range admits only the minor version that CI tried;
   a range that Dependabot widens to two minor versions is narrowed in the same pull request
   (maintainer decision of 2026-12-24). Dependabot's documentation
   lists `uv` among the ecosystems of `versioning-strategy`, whose default (`auto`) increases the
   requirement for an application and widens it for a library; it does not show the result for
   a range with an upper bound such as `<2.4`, so the change that pull request proposes to
   `pyproject.toml` is reviewed when it comes.
6. **FM-W017.** MCP arguments no longer arrive as binary floats, so the MCP server no longer
   emits `FM-W017`. Function calling with a mapping, LangChain and the Python SDK given a
   `float` still emit it. This is stated as: "The code and its meaning stay the same; the set of
   channels that can emit it narrows: the MCP server reads its arguments from the request text."
   It is not a method change: no method version, schema, envelope or golden case changes.
   SPEC-0014 R33 and AC25 name the MCP server among the channels that emit `FM-W017`; they are
   amended in the implementation pull request with a reference to this ADR, under the approval
   of this ADR. The catalogue entry of `FM-W017` (`codes.rs`), `warnings.md`, `mcp.md`, the
   docstrings of `tools.py` and the comment of `call_tool` drop the MCP server from the list.

## Consequences

+ Through MCP, the same arguments text gives the same result or the same error report as the
  CLI and `dispatch(name, text)`, on both transports and for both protocol revisions.
+ A repeated key is refused instead of run with its last value; numbers are exact, and a number
  longer than a decimal gets `FM-W001` as on the CLI.
+ `FM-W017` disappears from MCP results, where it was the only sign of lost digits.
+ No map by id: no collisions, no leak on cancellation, no lock.
+ The consistency test covers every input through real transports, not only the inputs a reader
  keeps unchanged.
− Results through MCP change for inputs the old path altered: a number with more than about 17
  significant digits now gives the exact value; a repeated key, `"arguments": null`, `NaN`,
  `Infinity` and `1e400` now give the CLI's report. For `NaN` and `Infinity` that report has no
  pointer (the text is not JSON), where the adapter's report named the argument: a model
  corrects such a call with less help. Improving the engine's report of malformed JSON is a
  separate change for every channel.
− About 100 lines of transport code depend on SDK behaviour that is not a documented interface
  (the line-to-item pairing of the stdio reader, the cached HTTP body). Decision 3 turns a break
  into a visible refusal; the tests find it on the update pull request.
− On stdio, fd 0 is no longer diverted to the null device while the server runs.
− One extra copy of each message in flight. Message size stays as the SDK sets it: unlimited on
  stdio, at most 4 MiB on Streamable HTTP (HTTP 413 above; clarified on 2026-12-23).

## Tests

- `test_adapter_consistency.py`: `mcp()` drives the real transports in process. stdio through
  `serve_stdio` with injected in-memory streams (an `initialize` exchange, then one
  `tools/call` line per input); HTTP through the ASGI app with `httpx2.ASGITransport`, on the
  session entry and on the entry of the newer protocol revision. `mcp_safe` is removed: every
  golden case and every corpus input is sent. An input whose text cannot be the value of
  `arguments` (not JSON, or not an object) is refused by the SDK at the protocol level; the test
  asserts that JSON-RPC error and that no tool ran. For every other input, `structuredContent`
  and `content[0].text` equal the core's document and `isError` is true exactly when the core
  refused the input. If the module exceeds its share of the 10-minute gate, the HTTP entries run
  every golden case and a seeded corpus sample; stdio runs every input. The time is measured in
  the pull request.
- Clarified on 2026-12-23 (orchestrator, under the maintainer's rule of 2026-12-21: pull request
  gates under 10 minutes, the complete checks after merge and before a release): on an ordinary
  pull request stdio takes every input, and each HTTP entry every golden case plus, for every
  method, one malformed input and one fixed text of the corpus, chosen with a fixed seed of its
  own, printed in the test output so that a failure is reproduced locally (maintainer decision
  of 2026-12-23, which keeps every golden case on each entry, as the fallback of this section).
  Every error code expected by a golden case therefore crosses each HTTP entry; FM-E005,
  FM-E006, FM-E007, FM-E012, FM-E016, FM-E028 and FM-E029 are expected by no golden case and are
  covered by their own tests.
  `FAIRMARK_FULL_ADAPTER_MATRIX=1`, set by `.github/actions/python-tests` in every other run
  (pushes to `main`, runs by hand, Prepare release, release pull requests), sends every input
  through both HTTP entries; unset, the subset is the default. `scripts/release.py ready`
  checks that the Python test jobs it counts on the release commit set it.
- Clarified on 2026-12-23: the HTTP tests use `httpx2.ASGITransport`. `httpx2` is the HTTP
  client the `mcp` extra depends on (`mcp` 2.3.0); `httpx` reaches the environment only through
  `langchain-core`, so a test written with it would depend on another extra.
- `test_the_mcp_transport_limits_are_as_documented` becomes a test that MCP equals the CLI for
  a repeated key, `NaN`, `Infinity`, `1e400`, `-0`, `0.1` (no `FM-W017`) and a number of 30
  significant digits (`FM-W001`, as the CLI).
- `test_mcp_reports_a_fractional_number_as_a_binary_float` becomes the opposite assertion; the
  R33 tests of LangChain and of `dispatch(mapping)` are unchanged.
- Pinned on their own: two calls in flight on stdio, the second finishing first, each with its
  own text; a reused id; a blank line before a call; a duplicate `params` or `arguments` member
  in the envelope; absent and `null` arguments; a text that does not match the delivered call
  (`FM-E012`, nothing run); a property test that the scanner returns exactly the arguments text
  inserted in generated envelopes (escapes, nested strings containing braces, whitespace).
- One end-to-end test runs `fairmark-mcp` as a process on stdio with three inputs (a repeated
  key, `0.1`, 30 digits), so the real stdin path is covered; the MCP Inspector job (#331) is
  unchanged.

## Rollout

One pull request, tier substantial (adapter and error reports; no method, schema or golden
change): one `code-reviewer` pass; no `security-reviewer`, since no dependency, workflow or
permission changes. Release note fragment, with its Italian translation: "Through MCP, Fairmark
now reads tool arguments exactly as the client sent them: the same results and errors as the
CLI. A key written twice is refused, numbers are no longer rounded to binary floats, and the
warning FM-W017 no longer appears for MCP calls." Documentation: `mcp.md` (the two paragraphs
on floats and on transport limits are replaced by the guarantee and its remaining limits:
unlimited message size, stdin not diverted), `warnings.md`, `function-calling.md` where it
names the MCP library, the Italian edition with `/translate`, and the entry of this ADR in
`zensical.toml`.

## Constitution check

- I: no Python value conversion is added; the engine reads every number.
- III: a repeated key is refused on MCP as on every other text channel.
- IV: the adapter locates text and compares identifiers; it never reads or computes a value.
- V: no I/O in the core; the transport reads only what the SDK already reads.
- IX: one behaviour across channels; a failure of the hook is a reported refusal, never a silent
  fallback; the remaining limits are written in the guide.

No principle changes. One requirement changes: SPEC-0014 R33 and AC25 (decision 6).

## Follow-up work

| Task | Tier | Depends on |
| --- | --- | --- |
| MCP server reads tool arguments from the request text, as the CLI | Substantial | this ADR accepted |

Proposed roadmap entry: milestone "M3 · Agent layer and v0.1 release", epic "MCP and function
calling" (#52), label `area:mcp`, title "MCP server reads tool arguments from the request text,
as the CLI". Opened by the orchestrator with `scripts/roadmap.py new` after approval.

## Decisions for the maintainer

Decided by the maintainer on 2026-12-23: 1, 2 and 4 as recommended; 3 as written below.

1. Option (a2), with the fail-closed rule of decision 3.
2. The narrowing of `FM-W017` and the amendment of SPEC-0014 R33 and AC25 (decision 6), as an
   adapter fix in the substantial tier, not a numerical change: no method or golden case
   changes, although MCP results change for numbers longer than about 17 significant digits.
3. SDK version: decided on 2026-12-23: pin the minor version (`mcp>=2.3,<2.4`), as decision 5
   states, for stability for both users of the server (agents, analysts' scripts).
4. Message size: either documented as a limit in this change (recommended), or a maximum size
   added as a separate task. Clarified on 2026-12-23: the SDK does not limit it on stdio and
   refuses an HTTP body above 4 MiB with HTTP 413; `mcp.md` documents both and a test pins
   them.
