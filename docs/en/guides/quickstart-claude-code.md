# Quickstart: Claude Code

From an empty folder to a first valuation with Claude Code and the Fairmark MCP server.

## Before you start

- Claude Code, signed in: `npm install -g @anthropic-ai/claude-code`.
- [uv](https://docs.astral.sh/uv/), which provides `uvx` and runs the Fairmark server without
  a separate installation.

## 1. Register the server

```bash
mkdir fairmark-quickstart && cd fairmark-quickstart
claude mcp add fairmark -- uvx --from "fairmark[mcp]" fairmark-mcp
claude mcp list
```

The last command starts the server and ends its line for `fairmark` with `Connected`. The
first start downloads Fairmark, so it takes longer. The registration applies to you, in this
folder; add `--scope user` to use it in every folder.

## 2. Ask for a valuation

Start `claude` and write:

```text
Use Fairmark: what is the net present value at 10% of an investment of 100 today
that returns 60 after one year and 60 after two years?
```

## 3. What you see

1. Claude calls the tool `fairmark_tvm_npv`. Claude Code may ask you to allow the call.
2. The tool receives these inputs. Check them: they are what Claude read in your request.

    ```json
    {"rate": "0.10", "cash_flows": ["-100", "60", "60"]}
    ```

3. The engine returns the value, every step and the conventions. In short:

    | Step | Formula | Value |
    | --- | --- | --- |
    | Present value, t = 0 | `-100 / (1 + 0.1)^0` | -100 |
    | Present value, t = 1 | `60 / (1 + 0.1)^1` | 54.545454545454545454545454545 |
    | Present value, t = 2 | `60 / (1 + 0.1)^2` | 49.586776859504132231404958678 |
    | Net present value | Sum of the present values | 4.132231404958677685950413223 |

4. Claude writes the answer. The wording changes from one conversation to another; the figures
   must be those of the engine. The first flow is at t = 0 and is not discounted.

The server instructs the model to cite the steps and to keep the values unchanged. To check a
figure, ask Claude to show the `explain` steps of the tool result.

## Next steps

- The [plugin for Claude Code](claude-skill-and-plugin.md#plugin-for-claude-code) installs the
  server together with the Fairmark skill.
- [MCP server](mcp.md): fewer tools (`--areas`), Italian number format and logs.

Results are calculations, not advice: see the [disclaimer](../disclaimer.md).
