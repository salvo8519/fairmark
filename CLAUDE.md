# CLAUDE.md

@AGENTS.md
@specs/constitution.md

## Claude Code specifics

### House style — non-negotiable
Never use icons, emoji, pictograms or decorative symbols: not in documents, README, comments,
commit messages, PR or issue text, nor in your replies about this project. Use words.
`scripts/check_style.py` enforces it in CI.

### Subagents (`.claude/agents/`, generated from `.agents/agents/`)
Delegate instead of doing everything in the main context:

| Subagent | Use it for |
| --- | --- |
| `architect` | Structural decisions and ADRs, before cross-cutting changes |
| `spec-writer` | Turning a request into `spec.md`, then `plan.md` + `tasks.md` |
| `test-engineer` | Golden cases and property tests from acceptance criteria, before code |
| `core-engineer` | Implementing Rust core tasks from `tasks.md` |
| `docs-writer` | Methodology pages, guides, regenerated reference |
| `code-reviewer` | Reviewing the current diff against AGENTS.md and the constitution |
| `numerical-auditor` | Independently recomputing results, checking conventions and determinism |
| `security-reviewer` | Dependencies, workflows, data handling |
| `ci-investigator` | Root cause of a red CI run |
| `release-manager` | Release readiness and verification |
| `sprint-planner` | Proposing the next sprint (`sprints/SNN.yaml`) with parallel lanes |
| `translator` | Updating the Italian edition from the English source, with the glossary |

Standard loop: `spec-writer` → (maintainer approves) → `test-engineer` → `core-engineer` →
mark ready → review by tier, with the advisory mutation run in parallel (its survivors fixed in
the same round when it finishes in time, otherwise from the nightly run) → `docs-writer` → PR.
The pull request stays a draft until the implementation is complete (ADR 0021, amendment of
2026-12-21). Reviews and audits follow "Effort proportional to risk" in
AGENTS.md: small pull requests need no review subagent, substantial ones one `code-reviewer`
pass, numerical changes add `numerical-auditor`; the scheduled audit of `main` runs weekly and
at the end of each milestone. At most three agents in parallel.

### Skills (`.claude/skills/`, generated from `.agents/skills/`)
`/spec-new`, `/implement-spec`, `/add-method`, `/golden-case`, `/adr-new`, `/pre-pr`,
`/fix-ci`, `/release`, `/plan-sprint`, `/run-sprint`, `/commit`, `/explain-changes`,
`/translate`, `/onboarding`, `/session-start`, `/session-end`, `/pr-triage`,
`/roadmap-update`.

### Languages
Write everything that goes into the repository in English. Talk to each person in the
language they prefer: read `CLAUDE.local.md` if it exists. Prepare commits with `/commit`
(English message plus a translation for review). After English documentation changes, run
`/translate` so the Italian edition stays current.

### Sprints and orchestration
Subagents cannot start other subagents: the main session is the orchestrator. `/run-sprint`
delegates each issue of `sprints/SNN.yaml` to the agents above, lane by lane. Every issue
ends as a PR;
nothing is merged without the maintainer.

### Documentation
A Stop hook runs `scripts/docs_sync.py impact`: if code changed without its documentation,
you are sent back to fix it (delegate to `docs-writer`).

To change an agent or a skill, edit `.agents/` and run `uv run just generate`; never edit
`.claude/agents` or `.claude/skills` directly.

### Hooks (`.claude/settings.json`)
- Edited `.rs` / `.py` files are formatted automatically after each edit.
- When the session or a subagent stops, `.claude/hooks/quality-gate.sh` runs rustfmt, clippy on
  the touched crates, ruff and mypy on the changed files; findings are sent back to fix before
  the turn ends (never twice the same, at most three times per session and per subagent). It
  never installs or updates anything (`uv run --no-sync`, `cargo clippy --locked`), but clippy
  compiles the touched crates, so their build scripts and procedural macros run.
- Edits to golden cases that already exist on `origin/main` are blocked in every git worktree
  (`.claude/hooks/protect_golden.py`): ask the maintainer, and on an explicit yes for the named
  files follow "How an approved golden change is made" in AGENTS.md. Cases added on the branch
  stay editable.
- Every request is read with the roadmap in mind (`UserPromptSubmit` reminder): propose the
  roadmap change with `/roadmap-update` when a request adds, changes or drops planned work.

### MCP
`.mcp.json` registers this repository's own `fairmark` MCP server (dogfooding): use its tools
to sanity-check numbers while developing instead of computing them yourself.

### Session protocol
Begin with `/session-start`, end with `/session-end`, review the merge queue with `/pr-triage`.
The journal in `.agents/journal/` is how the next session knows where this one stopped.

### Working style
- Plan before multi-file changes; keep diffs small and focused on one task.
- Prefer reading `specs/` and `docs/en/concepts/` over guessing intent.
- When a methodology choice is ambiguous, ask the maintainer instead of picking one.
