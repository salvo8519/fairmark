# Claude Desktop extension

The Fairmark extension for Claude Desktop is designed to put every Fairmark method at
Claude's disposal without an IDE or a configuration file: you install one file, and Claude
computes valuations with the Fairmark engine on your computer. The extension is an
[MCP Bundle](https://github.com/modelcontextprotocol/mcpb) (`.mcpb`), the format that Claude
Desktop installs with one click. It starts the same local server described in
[MCP server](mcp.md).

## Status

No published Fairmark release includes the extension yet. The first one will be the release
after 0.1.0-alpha.1. Until then, a bundle built from the repository stops at start: it installs
release 0.1.0-alpha.1 from PyPI, whose server does not accept the `--number-format` option
that the extension passes to it. The extension has not yet been verified in a real Claude
Desktop installation.

## Your data stays on your computer

- Every calculation runs on your computer. Fairmark sends no data anywhere: it has no
  telemetry, and the engine performs no input or output of its own.
- At the first start, uv (run by Claude Desktop) downloads a Python interpreter and installs
  the Fairmark release named by the extension, `fairmark[mcp]`, from the Python Package Index
  (PyPI). It resolves the dependencies of that release (the `mcp` library and its own
  dependencies) at that moment, without a lock file, so their exact versions depend on the
  day of installation. Only software is downloaded; no financial data is sent.
- What you write in the conversation, including the figures you give Claude and the results
  it reports, is part of your conversation with Claude and is handled under the terms of your
  Claude account, as in any conversation. Fairmark does not change that.

## Requirements

- Claude Desktop on macOS or Windows (the platforms declared by the extension), in a version
  that supports manifest version 0.4 of the MCP Bundle format and its `uv` server type. The
  MCPB documentation does not state the first Claude Desktop version that does, so the
  extension declares no minimum version.
- An internet connection at the first start, to download Python and the Fairmark release that
  the extension names.

## Get the extension file

The extension file is built from the Fairmark repository. A file attached to each Fairmark
release is not available yet. The build needs [git](https://git-scm.com/) and
[uv](https://docs.astral.sh/uv/); it does not build the Rust engine.

```bash
git checkout v<version>                       # the tag of a Fairmark release
uv run --no-project --with jsonschema python packaging/claude-desktop/build.py
# dist/claude-desktop/fairmark-<version>.mcpb
```

The extension installs the Fairmark release of the same version from PyPI, so the build runs
only on the tag of that release, and the release must include `packaging/claude-desktop/`. On
any other commit the build stops with an error: the server installed from PyPI may not match
that commit, for example it may lack an option that the extension passes to it. For
development only, `--allow-untagged` builds the file anyway and prints a warning.

The file is the same on macOS and Windows. Its members are stored without compression, with a
fixed date and permissions, so the same commit always gives the same file, byte for byte.

## Install

1. Open the `.mcpb` file with Claude Desktop in one of these ways:
   - double-click it;
   - drag it into the Claude Desktop window;
   - in Claude Desktop, open **Settings > Extensions > Advanced settings > Install
     Extension...** and select it.
2. Review the details of the extension and choose the number format (see below).
3. Complete the installation. The first start takes longer, while Python and Fairmark are
   downloaded.

The extension file is not signed. Each person installs the extension on their own computer.

## Use

Ask Claude for a valuation as you would ask an analyst, for example: "Compute the NPV of
-100, 60 and 60 at a 10% discount rate." Claude extracts the inputs, calls the Fairmark tool,
and reports the result with the steps of `explain`. What Claude receives is described in
[What the client gets](mcp.md#what-the-client-gets): one tool per method, the status of each
method (a result from a `preview` method is flagged as such), and the error report that lets
Claude correct a refused call.

Results are calculations from the method, conventions and inputs used, not advice: verify
them before relying on them (see the [disclaimer](../disclaimer.md)).

## Settings

| Setting | Values | Default |
| --- | --- | --- |
| Number format | `standard` (`1000.5`) or `it` (Italian, `1.000,5`) | `standard` |

The number format is the one of `fairmark-mcp --number-format` (see
[Numbers in the Italian format](mcp.md#numbers-in-the-italian-format)). Any other value stops
the extension at start: the server writes the error report `FM-E001` to its error output,
which Claude Desktop keeps in the log of the extension. To fix it, choose `standard` or `it`
in the settings of the extension.

## Limits

- The extension uses the `uv` server type of the MCP Bundle format (manifest version 0.4).
  The README of the official MCPB tools (npm package `@anthropic-ai/mcpb` 2.1.2) marks this
  runtime as experimental.
- The number format setting reaches the server through the arguments of the manifest's
  `mcp_config`. For the `uv` server type the MCPB specification makes `mcp_config` optional
  (the host manages execution), so it is not verified that Claude Desktop passes the setting
  until the extension is tested in a real installation.
- The dependencies of `fairmark[mcp]` are resolved at installation without a lock file (see
  above).
- The extension lists every tool with its full schema; the `--areas` and `--compact` options
  of the server are not offered as settings.
- The extension file is built from the repository; it is not yet attached to releases and it
  is not signed.

## For maintainers

The bundle is defined in `packaging/claude-desktop/`: the manifest template, the entry point
`server.py`, the icon and `build.py`. The build script shares the version, release tag and
archive helpers of `packaging/release_common.py` with the
[skill and plugin](claude-skill-and-plugin.md), and the type checking settings of
`packaging/mypy.ini`. The build adds the version of the project (`Cargo.toml`), pins `fairmark[mcp]` to the same release and validates
the manifest against the official schema of manifest version 0.4 (vendored in
`packaging/claude-desktop/vendor/`). `python/tests/distribution/test_claude_desktop_bundle.py`
checks that the manifest is valid, that the bundle follows the project version, that the
archive is reproducible, that the build refuses a commit that is not the release tag, that the
server it declares starts and lists every tool, and that the build script passes ruff and
mypy in strict mode.

Sources: [Build a desktop extension with MCPB](https://claude.com/docs/connectors/building/mcpb)
(Claude documentation), the [MCPB repository](https://github.com/modelcontextprotocol/mcpb)
(manifest specification, CLI and examples) and the README of the npm package
`@anthropic-ai/mcpb` 2.1.2.
