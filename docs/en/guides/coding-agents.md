# Claude Code, Codex and other coding agents

Coding agents work best with a CLI and a skill that tells them how to use it.

The `fairmark` command line is installed with Cargo, `cargo install fairmark-cli --locked`
with the version of the release (see [Command line](cli.md#install-the-command-line)); the
Python package does not include it. Without Cargo, the agent can use the Python package or the
[MCP server](mcp.md), which run the same engine.

## Install the skill

Copy `skills/fairmark/` from the repository into your agent's skills directory (for Claude
Code: `.claude/skills/fairmark/` in your project, or `~/.claude/skills/fairmark/`). For Claude
Code, the [Fairmark plugin](claude-skill-and-plugin.md#plugin-for-claude-code) installs the
skill together with the MCP server.

The skill instructs the agent to:

1. use the Fairmark MCP tools when they are available, otherwise the Python package or the
   command line;
2. discover methods (each with its status, `available` or `preview`), for example with
   `fairmark methods`, and inputs with `fairmark schema <method>`, and say so when a result
   comes from a preview method;
3. write the extracted inputs to a JSON file and run `fairmark run`, or call the tool or
   `fm.run`;
4. report values exactly as returned, citing `explain.steps` and the conventions;
5. never compute valuation figures itself.

## Without the skill

The CLI is self-describing, so an agent can usually figure it out from `fairmark --help`.
The skill makes the behaviour consistent and adds the reporting rules.
