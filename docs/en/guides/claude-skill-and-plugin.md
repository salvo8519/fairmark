# Skill for Claude and plugin for Claude Code

--8<-- "docs/_includes/development-version.md"

The Fairmark skill tells Claude how to work with Fairmark: find the method, read its input
schema, extract the inputs from your documents, let the engine compute, and report the result
with its `explain` steps and `diagnostics`. It also tells Claude never to compute valuation
figures itself. The skill is the folder `skills/fairmark/` of the repository, in the
[Agent Skills](https://agentskills.io/specification) format, and Fairmark offers it in two
forms:

| Form | For | What it adds | How Fairmark runs |
| --- | --- | --- | --- |
| Skill for Claude | Claude, with skills enabled in your account | The skill | The Python package, in Claude's code execution environment |
| Plugin for Claude Code | Claude Code | The skill and the local [MCP server](mcp.md) | The MCP server, on your computer |

For Claude Desktop with the MCP server on your computer, see
[Claude Desktop extension](claude-desktop.md).

## Status

- The plugin and the build of the skill file are available from release 0.1.0-alpha.2. Its
  server knows the `--number-format` option that the plugin passes to it, and its Python
  package carries the code catalogue (`fm.codes`). In Claude, the skill installs the release
  of its version.
- A plugin or a skill file of an earlier version names release 0.1.0-alpha.1, whose server
  does not know `--number-format` and stops at start, and which has no code catalogue: install
  the plugin at the tag of a later release.
- Verified with Claude Code 2.1.340: `claude plugin validate --strict` passes on the
  repository, and the plugin installs with one skill and one MCP server both from a local copy
  of the repository and from GitHub, with `claude plugin marketplace add
  salvo8519/fairmark@<branch>`. Verified with uv 0.11.32, at release 0.1.0-alpha.1: the server
  command of the plugin installs the release it names with the dependency cutoff; the same
  check on 0.1.0-alpha.2 follows its publication. Not yet verified: the start of the server by
  Claude Code and the upload of the skill file to Claude.

## Your data

- With the plugin for Claude Code, every calculation runs on your computer. Fairmark sends no
  data anywhere: it has no telemetry, and the engine performs no input or output of its own.
  At the first start, uv downloads the Fairmark release named by the plugin, `fairmark[mcp]`,
  from the Python Package Index (PyPI). For its dependencies uv considers only the distributions uploaded before the dependency cutoff of the release, the commit date of its tag (`exclude-newer`), with Fairmark itself exempted, so
  everyone with the same plugin version installs the same third-party code. Only software is
  downloaded.
- With the skill for Claude, the calculation runs in Claude's code execution environment, not
  on your computer. Fairmark still sends nothing anywhere of its own, but the figures you give
  Claude are processed in that environment, under the terms of your Claude account.
- In both cases, what you write in the conversation, including the figures and the results,
  is part of your conversation with Claude and is handled under the terms of your Claude
  account. Fairmark does not change that.

## Skill for Claude

### Requirements

- A Claude plan with skills and code execution enabled (see
  [How to create custom skills](https://support.claude.com/en/articles/12512198-how-to-create-custom-skills)).
- Access to PyPI from the code execution environment, where Claude installs the Fairmark
  release of the skill with `pip install "fairmark==<version>"`. The skill tells Claude to
  install without asking only in such a sandboxed environment, and to ask first on your own
  computer.

### Get the skill file

The skill file is a zip archive whose root is the folder `fairmark/`, as Claude requires. It
is built from the Fairmark repository. The build needs [git](https://git-scm.com/) and [uv](https://docs.astral.sh/uv/).

```bash
git checkout v<version>                       # the tag of a Fairmark release
uv run --no-project python packaging/claude-skill/build.py
# dist/claude-skill/fairmark-skill-<version>.zip
```

The skill describes the engine of its release, so the build runs only on the tag of that
release; for development only, `--allow-untagged` builds the file anyway and prints a
warning. Before it writes the file, the build checks the front matter of `SKILL.md`: a `name`
of at most 64 lowercase letters, digits and hyphens, equal to the folder name, and a
`description` of at most 200 characters, the limit of Claude. The file is stored without
compression, with a fixed date and permissions, so the same commit always gives the same file.

### Install

1. In Claude, open **Customize > Skills** and upload the zip file.
2. Enable the skill.

The skill file is not signed. Each person uploads the skill to their own account; for Team
and Enterprise plans, the Claude help center describes how to make a skill available to the
whole organization.

### Use

Ask Claude for a valuation as you would ask an analyst, for example: "Compute the NPV of
-100, 60 and 60 at a 10% discount rate." The skill tells Claude to install the Fairmark
Python package in its code execution environment, run the method with it and report the
result with the steps of `explain`.

## Plugin for Claude Code

### Requirements

- [Claude Code](https://code.claude.com/docs/en/overview).
- [uv](https://docs.astral.sh/uv/) on your computer: the plugin starts the server with
  `uvx`.
- An internet connection at the first start, to download Python and the Fairmark release that
  the plugin names.

### Install

The Fairmark repository is a Claude Code plugin marketplace named `fairmark`, with one plugin,
also named `fairmark`. In Claude Code:

```text
/plugin marketplace add salvo8519/fairmark@v<version>
/plugin install fairmark@fairmark
```

Or from your shell:

```bash
claude plugin marketplace add salvo8519/fairmark@v<version>
claude plugin install fairmark@fairmark
```

Add the marketplace at the tag of a Fairmark release: the skill and the server then belong to
the same release. Without `@v<version>`, Claude Code reads the default branch, whose skill may
describe features that the release named by its server does not have yet.

The plugin version is the Fairmark release, for example `0.1.0-alpha.2`. Claude Code keeps the
installed copy until that version changes.

### Use

Claude uses the skill when a request asks for a valuation figure; you can also call it with
`/fairmark:fairmark`. The MCP server gives Claude one tool per method, and Claude Code shows
each tool name with a prefix of its own. What Claude receives from the server is described in
[What the client gets](mcp.md#what-the-client-gets).

Results are calculations from the method, conventions and inputs used, not advice: verify
them before relying on them (see the [disclaimer](../disclaimer.md)).

### Settings

| Setting | Values | Default |
| --- | --- | --- |
| Number format (`number_format`) | `standard` (`1000.5`) or `it` (Italian, `1.000,5`) | `standard` |

Change it with `/plugin configure fairmark@fairmark` in Claude Code. The number format is the
one of `fairmark-mcp --number-format` (see
[Numbers in the Italian format](mcp.md#numbers-in-the-italian-format)). Any other value stops
the server at start with the error report `FM-E001`. To fix it, choose `standard` or `it`.

## Without the plugin

To give Claude Code the skill without the server, copy `skills/fairmark/` into
`~/.claude/skills/fairmark/` or into the `.claude/skills/fairmark/` folder of your project (see
[Claude Code, Codex and other coding agents](coding-agents.md)). Claude then uses the Python
package or the `fairmark` command line, if installed.

## Limits

- The plugin needs uv on your computer, in a version that supports `--exclude-newer-package`
  with the value `false` (verified with uv 0.11.32; the
  [uv settings reference](https://docs.astral.sh/uv/reference/settings/) does not state the
  first version).
- The dependency cutoff limits each dependency of `fairmark[mcp]` to the versions published
  before the release, but uv still resolves them at the first start: there is no lock file,
  so a dependency version withdrawn from PyPI after the release changes what is installed.
- In Claude, `pip` installs the pinned Fairmark release with its dependencies at their latest
  versions: pip offers no cutoff in the skill's command.
- The number format is a free text setting, not a list to choose from: according to the
  [plugin manifest reference](https://code.claude.com/docs/en/plugins/manifest-reference#limit-a-field-to-fixed-options),
  a list needs Claude Code 2.1.271 or later, and older versions cannot load the plugin.
- The plugin lists every tool with its full schema; the `--areas` and `--compact` options of
  the server are not offered as settings.
- The skill file is built from the repository; it is not yet attached to releases and it is
  not signed.
- The plugin is not listed in Anthropic's plugin directory: it is installed from the Fairmark
  repository.

## For maintainers

- `skills/fairmark/SKILL.md` is the single source of the skill. Both forms use it unchanged.
- `.claude-plugin/marketplace.json` is the marketplace. Its plugin entry points at
  `./skills/fairmark`, a folder without `plugin.json`, so the entry is the plugin manifest: it
  declares the MCP server (`uvx --exclude-newer <cutoff> --exclude-newer-package
  fairmark=false --from fairmark[mcp]==<version> fairmark-mcp --number-format ...`) and the
  number format option.
- `packaging/release.json` records the dependency cutoff of the project version: the commit
  date of the release tag in UTC, or, when `--write` runs before the tag exists (in the release
  pull request), the moment of the write. Both precede the upload of the release to PyPI,
  which is why Fairmark itself is exempted. The Claude Desktop bundle uses the same cutoff.
- `packaging/pins.py` keeps every pinned value on the project version: the entry `version`,
  the server arguments, the cutoff and the release that `SKILL.md` installs. After
  `scripts/version.py bump`, run `python packaging/pins.py --write`; without `--write` the
  script only checks them, and the tests fail until they follow the new version.
- `packaging/claude-skill/build.py` builds the skill file. It shares the version, release tag
  and archive helpers of `packaging/release_common.py` with the Claude Desktop extension.
- `python/tests/distribution/test_claude_skill_and_plugin.py` checks the front matter of the
  skill, that it names only existing tools and Python functions and links only to absolute
  URLs, that the skill file is reproducible and refused outside a release tag or with another
  pinned release, that every pinned value and the cutoff follow the project version, that the
  server the plugin declares starts and lists every tool, that every option the server reads
  is declared, and, when the `claude` command is installed, that `claude plugin validate
  --strict` passes. `test_packaging_code.py` runs ruff and mypy in strict mode on every
  folder and script of `packaging/`.

Sources: [Agent Skills specification](https://agentskills.io/specification),
[How to create custom skills](https://support.claude.com/en/articles/12512198-how-to-create-custom-skills)
(Claude help center), and the Claude Code documentation:
[Plugin manifest reference](https://code.claude.com/docs/en/plugins/manifest-reference),
[Marketplace reference](https://code.claude.com/docs/en/plugins/marketplace-reference),
[Plugin loading reference](https://code.claude.com/docs/en/plugins/loading) and
[Extend Claude with skills](https://code.claude.com/docs/en/skills); for uv, the
[settings reference](https://docs.astral.sh/uv/reference/settings/) (`exclude-newer`,
`exclude-newer-package`).
