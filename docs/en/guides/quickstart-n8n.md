# Quickstart: n8n

From an empty workflow to a first valuation in n8n, with its MCP Client nodes and the
Fairmark MCP server. No custom node is needed.

## Before you start

- A running n8n instance. This page was checked with n8n 2.50.20: the MCP Client node was run
  against the Fairmark server; the AI Agent path of section 3 was not run.
- [uv](https://docs.astral.sh/uv/) on the machine that runs the Fairmark server.

## 1. Start the server

n8n connects over HTTP, so start the server yourself and leave it running. With n8n on the
same machine, outside a container:

```bash
uvx --from "fairmark[mcp]" fairmark-mcp --http --areas tvm
```

It serves `http://127.0.0.1:8765/mcp`. `--areas tvm` lists only the time value of money tools;
remove it to list every method.

!!! warning "n8n in a container or on another machine"
    Bound to `127.0.0.1`, the server answers only requests addressed to that name; others get
    HTTP 421 `Invalid Host header`. Add `--host 0.0.0.0` and use the address of the server
    machine in n8n (from Docker Desktop, `http://host.docker.internal:8765/mcp`). The server
    then accepts anyone who can reach the port: it has no authentication and no TLS. Do this
    only on a trusted network, behind a firewall or your own authenticating reverse proxy.

## 2. Value with the MCP Client node

This node calls one tool directly: no language model and no API key.

1. Create a workflow with a **Manual Trigger** and connect an **MCP Client** node to it.
2. Set **Server Transport** to `HTTP Streamable`, **MCP Endpoint URL** to
   `http://127.0.0.1:8765/mcp` and **Authentication** to `None`.
3. In **Tool**, choose `fairmark_tvm_npv` from the list.
4. Set **Input Mode** to `JSON` and write in **JSON**:

    ```json
    {"rate": "0.10", "cash_flows": ["-100", "60", "60"]}
    ```

5. Execute the workflow.

The output of the node has `structuredContent`, the whole Fairmark result:

| Field | Content |
| --- | --- |
| `structuredContent.value.npv` | `"4.132231404958677685950413223"` |
| `structuredContent.explain.steps` | The present value of each flow and their sum |
| `structuredContent.diagnostics` | Values not computed, warnings and checks |
| `structuredContent.meta.input_hash` | Fingerprint of the input |

Values are strings, so that they stay exact: keep them as strings in the next nodes. With
invalid inputs the node fails and shows the Fairmark error report.

## 3. Let an AI Agent choose the tool

1. Add an **AI Agent** node with its chat model and credentials.
2. Connect an **MCP Client Tool** node to the **Tool** input of the agent.
3. Set **Endpoint** to `http://127.0.0.1:8765/mcp`, **Server Transport** to `HTTP Streamable`,
   **Authentication** to `None` and **Tools to Include** to `All`.
4. Ask: "What is the net present value at 10% of an investment of 100 today that returns 60
   after one year and 60 after two years?"

## What the server supports

| Need | Status |
| --- | --- |
| Streamable HTTP, at `/mcp` | Available |
| Server Sent Events, deprecated in n8n | Not offered: choose `HTTP Streamable` |
| Authentication and TLS | Not offered: use your own reverse proxy or a private network |

Results are calculations, not advice: see the [disclaimer](../disclaimer.md).
