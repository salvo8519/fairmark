# Quickstart: Codex

From an empty folder to a first valuation with the Codex CLI and the Fairmark MCP server.

## Before you start

- The Codex CLI, signed in: `npm install -g @openai/codex`.
- [uv](https://docs.astral.sh/uv/), which provides `uvx` and runs the Fairmark server without
  a separate installation.

## 1. Register the server

```bash
codex mcp add fairmark -- uvx --from "fairmark[mcp]" fairmark-mcp
codex mcp list
```

The last command lists `fairmark` as `enabled`. The first command writes this table in `~/.codex/config.toml`; you can also write it by hand:

```toml
[mcp_servers.fairmark]
command = "uvx"
args = ["--from", "fairmark[mcp]", "fairmark-mcp"]
```

The first start downloads Fairmark. If Codex reports that the server did not start in time,
add `startup_timeout_sec = 120` to the table.

## 2. Ask for a valuation

Start `codex`. The command `/mcp` lists the MCP tools, among them those of Fairmark. Then
write:

```text
Use Fairmark: what is the net present value at 10% of an investment of 100 today
that returns 60 after one year and 60 after two years?
```

## 3. What you see

1. Codex calls the Fairmark tool `fairmark_tvm_npv`. It may ask you to allow the call.
2. The tool receives these inputs. Check them: they are what the model read in your request.

    ```json
    {"rate": "0.10", "cash_flows": ["-100", "60", "60"]}
    ```

3. The engine returns a net present value of `4.132231404958677685950413223`, with the
   present value of each flow (-100, 54.545454545454545454545454545 and
   49.586776859504132231404958678) and the convention that the first flow, at t = 0, is not
   discounted.
4. Codex writes the answer. The wording changes from one conversation to another; the figures
   must be those of the engine.

## Next steps

- [Claude Code, Codex and other coding agents](coding-agents.md): the Fairmark skill, which
  also has a folder to copy for agents without MCP.
- [MCP server](mcp.md): fewer tools (`--areas`), Italian number format and logs.

Results are calculations, not advice: see the [disclaimer](../disclaimer.md).
