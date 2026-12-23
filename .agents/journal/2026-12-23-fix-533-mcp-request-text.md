# 2026-12-23 — fix/533-mcp-request-text

- Issue: #533 MCP server reads tool arguments from the request text, as the CLI
- Pull request: draft, opened with the first push of this branch
- Spec: ADR 0022; SPEC-0014 R33 and AC25 amended (decision 21)

## Done
- MCP server takes the text of `params.arguments` from the message (stdio line through a
  context variable of the SDK reader task; HTTP body from `ctx.request`) and calls
  `tools.dispatch(name, text)`; fail closed with FM-E012.
- `get_tool_input_schema` given to the SDK: the newer protocol revision no longer runs
  `tools/list` per call (about 160 ms each before).
- Tests through the real transports for every input; dedicated tests; docs EN and IT; release
  note; roadmap #533 done and moved into the epic "MCP and function calling".

## State at the end of the session
- Local gate run in pieces: lint, cargo test, pytest, check-generated, docs.

## Decisions taken
- Pairing on stdio by a context variable instead of "the last line read": the SDK relays the
  read stream through a buffer, so a last-line slot races (orchestrator, within ADR 0022 a2).
- Tests that used the SDK in-memory transport go through HTTP in process; that transport is
  refused with FM-E012 by design.

## Open questions for the maintainer
- ADR 0022 states that no transport limits message size; the SDK HTTP app refuses bodies above
  4 MiB with HTTP 413. Documented in `mcp.md`; the ADR could take a one-line correction.

## Next steps
1. Mark the pull request ready once CI is green; one `code-reviewer` pass (tier substantial).
