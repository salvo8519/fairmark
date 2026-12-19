---
name: add-method
description: End-to-end checklist for adding a valuation method to the Fairmark engine (core, registry, schemas, Python, docs, tests). Use when implementing a new method id.
---

<!-- Generated from .agents/skills/add-method/SKILL.md by scripts/sync_agents.py. Edit the source, not this file. -->

1. Confirm an `Approved` spec exists and identify its method id (`area.name`).
2. Golden cases first: `/golden-case` for each acceptance criterion with numbers.
3. Core (`crates/fairmark-core/src/<area>.rs`):
   - `<Name>Input` with `Serialize, Deserialize, JsonSchema`, `#[serde(deny_unknown_fields)]`,
     doc comment on every field with units; optional fields use `#[serde(default)]` and the
     default is documented.
   - `<Name>Output` with `Serialize, JsonSchema`.
   - `pub fn <name>(input: &<Name>Input) -> Result<(<Name>Output, Explain)>` using the checked
     helpers of `crate::num`; every visible number is an explain step; conventions listed.
   - A unit type `pub struct <Name>;` implementing `Method` (id `<theme>.<name>`, version
     "1", title, description, `compute`) in the same module (ADR 0009).
   - Unit tests for edge cases and errors.
4. Registry (`registry.rs`): add one line, `<theme>::<Name>`, to the `registry!` list, in its
   theme group. Contract cases: `tests/contracts/<id>.yaml` with at least one extreme input and
   one conventions case (`crates/fairmark-core/tests/contracts.rs` fails without them).
5. Tool examples: `tests/tool_examples/<id>.yaml` names the golden case of the minimal input
   example (`minimal: <case>`) and, when a larger input shows more fields, of the maximal one
   (`maximal: <case>`).
   `uv run just generate`: writes `schemas/<id>/v<N>.json`, `v<N>.output.json`,
   `schemas/<id>/history.json` (`introduced_in: unreleased` until the next release) and
   `python/fairmark/tool_examples/<id>.json`, and nothing else that another method shares
   (ADR 0020). The methods reference is built with the
   site: check it with `uv run just docs` (`uv run just docs-serve` to read it), not in the
   diff. Read the history from code only through `schema_history()` of
   `scripts/schema_snapshots.py`; by hand, read `schemas/<id>/history.json`. Never edit an
   earlier version file. Version rule: if the method already exists on `main` at version N,
   any numerical change or breaking input change makes it N+1 in this PR, once (several
   changes in one PR share the bump); CI refuses a breaking change to version N.
6. Python: thin helper in `python/fairmark/<area>.py`, exported in `__init__.py`.
7. Docs: `docs/en/methods/<id>.md` (via `docs-writer`), nav entry in `zensical.toml`,
   row in `docs/en/methods/index.md` (method and what it computes; the status block is
   generated); `python scripts/docs_sync.py coverage` must pass. Add the Italian title of the
   method to `i18n/method_titles/it.yaml` (short like the English title, terms from
   `i18n/glossary.yaml`); `scripts/gen_reference.py`, run by the documentation build, fails
   without it. After a rebase, a conflict in one of these hand-edited lists is resolved by
   keeping both lines; regenerate only when the sources of your own method changed.
8. `uv run just check`, then `code-reviewer` and `numerical-auditor` once on the branch (a new
   method is in the numerical-change tier).
9. Status: a new method is `preview` (ADR 0012). Add its id to the spec's entry in
   `specs/method-evidence.yaml`. Promotion to `available` is a separate, maintainer-approved
   change: one line in `AVAILABLE` (`registry.rs`) once the rule in
   `docs/en/project/releases.md` ("Method status") holds; `python scripts/method_status.py
   check` verifies it.
