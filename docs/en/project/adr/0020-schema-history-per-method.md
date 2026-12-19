# ADR 0020 — Schema history per method, assembled where it is read

Status: accepted · 2026-12-19 (#335, acceptance criterion 1; approved by the maintainer on
2026-12-19; supersedes decisions 1 to 5 and 8 of ADR 0017 and keeps its decisions 6 and 7)

## Context

ADR 0017 (accepted 2026-11-17) decided per-method schema manifests for #335. It is not
implemented yet. On 2026-12-19 the maintainer restated the criteria, in this order:

1. maintainability by one person working with agents;
2. scalability with up to three parallel lanes that add or change methods;
3. stability of what is published: every snapshot file and hash unchanged, earlier versions
   immutable, the release and the documentation reading the same history.

He also asked for the smallest design that removes the shared files every method change
rewrites, with no new dependency. This ADR checks ADR 0017 against those criteria and against
the code as it is today. Four facts differ from what ADR 0017 assumed:

- **The readers of `schemas/index.json` are more than ADR 0017 listed.** Today they are
  `scripts/schema_snapshots.py` (write, check, `--stamp-release`, `--diff-against`),
  `scripts/envelope_inventory.py`, `scripts/contract_window.py` (`window`, and `versions`,
  which reads the base with `git show <base>:schemas/index.json`), `scripts/golden_schema.py`
  (already written to call `schema_history()` once it exists), `scripts/release.py` (through
  `schema_snapshots.py --check`), `scripts/version.py` (through `--stamp-release`), the
  CI step "Schema history is immutable and changes are additive" (`ci.yml`), the Python tests
  `test_schema_versions.py`, `test_envelope_inventory.py`, `test_golden_conformance.py`,
  `scripts/test_contract_window.py` and `scripts/test_sprint.py` (as a sample path), and two
  Rust tests in `crates/fairmark-core/src/registry.rs`
  (`spec_0015_moves_twenty_methods_one_version_each`,
  `spec_0015_envelope_stays_at_version_two_with_additive_changes`). A Rust test cannot call a
  Python function. No adapter reads the file at runtime. No release asset contains it: it is
  published only as a file in the tree of each tag.
- **The readers of `docs/<lang>/reference/methods.md` are fewer.** It is written by
  `scripts/gen_reference.py`, checked by `gen_reference.py --check` (`just check-generated`,
  `docs.yml`), excluded from the public pages of `scripts/docs_sync.py`, listed as generated in
  `i18n/it.yaml`, listed in `GENERATED_GROUPS` of `scripts/sprint.py`, linked from
  `docs/<lang>/methods/index.md`, and copied into `llms-full.txt` by the documentation build.
  Nothing else reads it.
- **The documentation build already publishes pages that are never committed.**
  `scripts/docs.py prepare` writes `.generated/` (git-ignored), and committed pages include it
  with one line: `docs/en/project/changelog.md`, `release-notes.md` and `roadmap.md`. The
  methods reference can use this mechanism, so no new build step is needed.
- **A third standalone snapshot exists.** The catalogue of codes (`schemas/codes/`, SPEC-0014)
  came after ADR 0017, beside the envelope.

Constraints: constitution IV (the registry and its schemas are the single source of truth),
VI and IX (one name for one thing, nothing changes silently); ADR 0009 and ADR 0014 G8 (the
history is a contract); the ruleset "Protect main" and #372 (no workflow writes to `main`);
the dependency policy.

## Decision

1. **One manifest per method, named `history.json`.** `schemas/<method>/history.json` holds
   exactly the entry that `schemas/index.json` holds for the method today:

   ```json
   {
     "format": 1,
     "current": "<N>",
     "versions": {
       "<N>": {
         "file": "<method>/v<N>.json",
         "sha256": "<hex>",
         "output_file": "<method>/v<N>.output.json",
         "output_sha256": "<hex>",
         "introduced_in": "<release> | unreleased"
       }
     }
   }
   ```

   Paths stay relative to `schemas/`, so each record is byte-for-byte the record of today.
   `output_file` and `output_sha256` are still absent from versions published before output
   snapshots existed. The method id is the name of the folder and is not repeated. The
   standalone snapshots have the same file without the output fields:
   `schemas/envelope/history.json` and `schemas/codes/history.json`. A method id always has a
   dot (ADR 0009), so it can never be confused with `envelope` or `codes`. The manifests are
   the source of truth of the history and are always committed. A pull request that adds or
   changes a method touches only that method's folder.

   The name is `history.json`, not `index.json` as ADR 0017 had it. Two files called
   `index.json` with different shapes, one per method and one global, would give one name two
   meanings (constitution IX). "Schema history" is already the term of ADR 0017 and of
   `golden_schema.py`.

2. **One function assembles the history; every Python reader calls it.**
   `schema_history(schemas: Path = SCHEMAS) -> dict` in `scripts/schema_snapshots.py` reads
   every `*/history.json` below `schemas` and returns today's format: `format: 1`, the
   standalone entries at the top level, the methods under `methods`. Its text is produced by
   the existing `dump_index`, with sorted keys and versions in numeric order. Its argument is a
   directory, so the same function reads a checkout, a worktree of the base branch or a tag.
   Every Python script and test reads the history through it. A test fails when code under
   `scripts/` or `python/` other than `schema_snapshots.py` opens a `history.json` or a
   `schemas/index.json`.

   The two Rust tests are the only exception. They read the manifest of the method or the
   envelope they check, `schemas/<id>/history.json`, through their existing `snapshot` helper.
   That file is the source, not a copy, and the tests are not runtime code.

   For a directory with no `history.json` (a tag published before the migration),
   `schema_history` reads its `index.json` instead. This is the only reader of the old layout.
   It stays, as `diff_against_flat` stayed for the layout before ADR 0009, because tags
   `v0.1.0-alpha.1` and `v0.1.0-alpha.2` will always use it.

3. **`schemas/index.json` is no longer committed. It is assembled where it is published.**
   - In the repository: the migration deletes it. `--check` reports a `schemas/index.json`
     found in the tree as a stray file, the same way it reports a flat snapshot today.
   - Documentation: `scripts/docs.py prepare` writes the assembled history to the site as
     `schema-history.json`, beside `llms.txt`.
   - Release: the release build adds `schema-history.json` to the release files. The existing
     `SHA256SUMS` covers it, and `gh release create` publishes it as an asset of the tag.
   - One name: "schema history" means the assembled view, `schema-history.json` is its only
     published file name, and its format stays `format: 1`.

   The documentation and the release assemble the same history from the same commit, with the
   same function. `scripts/release.py ready` checks that the history it is about to publish has
   no `unreleased` version left after stamping.

4. **Immutability and hashes are checked on the assembled history, with the rules unchanged.**
   `--diff-against <base>/schemas` calls `schema_history` on both sides and runs the comparison
   it runs today, record by record: an earlier version's files and records are identical;
   `introduced_in` changes only from `unreleased` to a release; the current version never goes
   back; a method present in the base and missing from the branch, by its manifest or its
   folder, is a removal. `--check` verifies each recorded hash against its file, that every
   `v<N>.json` and `v<N>.output.json` is recorded, and that every manifest equals what `write`
   would produce. `write` and `--stamp-release` rewrite only the manifests whose content
   changes. Stamping touches every manifest that holds an unreleased version, which is
   expected in the release pull request, when no lane runs. `contract_window.py versions` reads
   the base through a worktree, as CI already does, instead of `git show`.

5. **The methods reference is built with the documentation, through the existing include
   mechanism.** `docs/<lang>/reference/methods.md` becomes a committed one-line page,
   `--8<-- ".generated/reference/methods.<lang>.md"`, which never changes again. The status
   block of `docs/<lang>/methods/index.md` and the count of methods on the site home become
   includes of `.generated/` files of the same kind. `scripts/docs.py prepare` runs
   `scripts/gen_reference.py`, which writes only to `.generated/`. The published URLs, anchors
   and content are unchanged, and `llms-full.txt` keeps the reference because `expand_includes`
   resolves the include. `gen_reference.py --check` is removed from `just check-generated` and
   from `docs.yml`, because the strict build of `just docs` (part of `just check`) runs the
   generator itself. The hand-written index row of each method on
   `docs/<lang>/methods/index.md` stays.

6. **ADR 0017 decisions 6 and 7 stand.** The README lists themes and has no method table and
   no count of methods. Tool examples live in `tests/golden/<method>/tool_examples.yaml` and
   ship as `python/fairmark/tool_examples/<method>.json`. Without them, two method pull
   requests would still rewrite the README and `tool_examples.json`.

7. **The `registry` generator group disappears. The one-generating-lane rule stays for
   `agents`.** After 1 to 6 no generated file is shared between methods.
   `GENERATED_GROUPS` of `scripts/sprint.py` keeps only `agents` (the `.claude/` mirror and the
   other mirrors of `.agents/`): at most one lane per sprint regenerates it, and those pull
   requests still merge one at a time, rebased and regenerated. A lane that adds or changes
   methods declares `schemas/<method>/` for its own methods. `schemas/envelope/` and
   `schemas/codes/` are declared by at most one lane, which the overlap check of
   `scripts/sprint.py validate` already enforces. Hand-edited lists still take one line per
   method: the registry list in `registry.rs`, `specs/method-evidence.yaml`, the navigation in
   `zensical.toml`, the index rows and `i18n/method_titles/it.yaml`. A conflict there is a
   one-line merge after a rebase, and no regeneration is needed.

8. **The migration changes no snapshot and no hash, and a test proves it.** One pull request
   writes every `history.json` from the current `schemas/index.json` and deletes that file. Its
   test reads `schemas/index.json` from the last commit that holds it (found with `git log`),
   and asserts two things:
   - `dump_index(schema_history())` equals that file byte for byte at the migration, and later
     differs from it only as the rules of decision 4 allow;
   - no `v<N>.json`, `v<N>.output.json`, `envelope/v<N>.json` or `codes/v<N>.json` differs from
     that commit.

   The test runs in the CI job that already fetches the full history. In the migration pull
   request, the CI step `--diff-against` reads the base through the legacy reader of
   decision 2, so the migration is checked by the same rules as any other change.

### What agents and the add-method checklist do differently

- Step 4 of "Adding a method" (`AGENTS.md`, skill `add-method`): `uv run just generate` writes
  `schemas/<id>/v<N>.json`, `v<N>.output.json` and `schemas/<id>/history.json`, and nothing
  else that another method shares. The methods reference is checked with `uv run just docs`
  (`uv run just docs-serve` to read it), not in the diff.
- No agent opens `schemas/index.json` or a `history.json` from code: they call
  `schema_history()`. Agents reading by hand read `schemas/<id>/history.json`.
- After a rebase, an agent regenerates only when its own method's sources changed. Conflicts in
  hand-edited lists are resolved by keeping both lines.
- The `sprint-planner` no longer limits a sprint to one lane that adds methods. A lane names
  its `schemas/<method>/` folders, and `generates` is used for `agents` only.
- The `code-reviewer` checks the method's `history.json` and snapshots in the diff, instead of
  a regenerated `methods.md`.

### Alternatives rejected

- **Keep ADR 0017 as written.** It is close to this ADR, which keeps its structure. Three
  details are changed. The manifest name `index.json` gives one name two meanings. Its reader
  list misses `contract_window.py`, the Rust tests and the codes catalogue. It leaves open how
  the build reads the generated reference, while `.generated/` already solves that.
- **Keep `schemas/index.json` committed and regenerated by every pull request** (today). This
  is the conflict #335 removes. It needs the merge order of #319, which serialises the lanes
  that most benefit from running in parallel.
- **Commit it only in the release pull request, as the released history.** It would be
  touched once per release, but it would not stay true between releases. The current version
  of a released method may change additively (ADR 0014 G8), which rewrites its `sha256`. The
  committed file would then hold a hash that no longer matches the file beside it, or every
  such pull request would rewrite it again. Either way one file would carry two meanings.
- **Commit it from a workflow on `main` after each merge.** This needs a write to `main` from a
  workflow, which the ruleset and #372 keep closed. A bot pull request after every merge doubles
  the CI runs, and the file still changes in every method pull request that wants CI to pass.
- **A git merge driver (`merge=union`, or a driver that regenerates).** `union` corrupts JSON
  and tables. A custom driver needs local git configuration in every clone, and GitHub does not
  run it when it merges a pull request.
- **No manifest: derive the history from the files and the tags.** The recorded hashes are what
  detects a rewritten file. A hash computed from the file it checks detects nothing, and
  `introduced_in` would depend on reading git tags in every reader.
- **One manifest per method version.** The current version of a method would no longer be
  recorded in one place, and the number of files would double, for no gain over one file per
  method.
- **One committed reference page per method.** This changes the published URLs and anchors,
  adds a navigation line per method and doubles the number of method pages. The include needs
  one committed line per language, once.

## Consequences

- Two branches that each add a different method merge with no conflict in `schemas/`, in the
  reference, in the README or in the tool examples. A test reproduces this with two synthetic
  methods in a temporary repository (#335).
- Up to three lanes can add or change methods in the same sprint. The merge order remains only
  for the `.claude/` mirror, which changes rarely.
- Every snapshot file and every hash stays as it is. Published tags keep their
  `schemas/index.json`. From the next release, the history is published as
  `schema-history.json` on the site and with the release, in the same format.
- A reader in a checkout has one entry point, `schema_history()`. For the Rust tests, the entry
  point is the manifest of the method they check.
- More small files: one manifest per method, about thirty today, each owned by one method.
  Assembling them costs milliseconds.
- The methods reference is no longer readable on GitHub, only on the site and in
  `llms-full.txt`. Pages of the repository that linked to the file link to the site instead.
- External consumers that read `schemas/index.json` from `main` must move to the published
  file. The migration says so in its release note, in `docs/en/project/releases.md` and in
  `docs/en/reference/migration.md`.
- Specs, plans and ADRs written before this ADR keep naming `schemas/index.json`. They are
  records of their time and are not rewritten. The name means the schema history.
- No constitution principle changes. No dependency is added.

## Amendment

- 2026-12-19 (orchestrator, under the maintainer's criteria): the choice of the tool examples
  of each method lives in `tests/tool_examples/<method>.yaml`, not in
  `tests/golden/<method>/tool_examples.yaml` as decision 6 and ADR 0017 decision 7 have it.
  Every `*.yaml` below `tests/golden/` is read as a golden case (the Rust runner, the Python
  tests, the reference oracles), so the file would be taken for one. `choices()` of
  `scripts/tool_examples.py` is its one reader; the package ships
  `python/fairmark/tool_examples/<method>.json` as decided.
- 2026-12-19 (orchestrator): the copy of `schema-history.json` on the site is built from `main`
  at every deployment and may hold versions still `unreleased`; the file attached to a GitHub
  Release is the published history of that release, exported with `--released-only <version
  of the tag>`, which fails when a version is not introduced by a release up to the tag
  (`unreleased`, a malformed date or a later release). Release versions follow one pattern,
  `SEMVER` of `scripts/_common.py`. Decision 3 reads with this distinction.
- 2026-12-19 (orchestrator): the Italian methods reference generated with the site names each
  method by its Italian title (`i18n/method_titles/it.yaml`), beside its id. Its content
  changes by design; the English reference, its URL and its anchors are unchanged, and decision
  5 holds for them.

## Follow-up work

Tasks for `roadmap/roadmap.yaml`, all under #335 unless the maintainer splits them:

| Task | Tier | Depends on |
| --- | --- | --- |
| `schema_history()`, manifests, write, check, stamp and diff on the assembled history; the legacy reader; the migration and its test (decisions 1, 2, 4, 8) | Substantial | this ADR accepted |
| Readers moved: `envelope_inventory.py`, `contract_window.py`, `golden_schema.py`, the Python tests, the two Rust tests; the test that forbids direct reads (decision 2) | Substantial | the task above |
| `schema-history.json` in the documentation build and in the release files (decision 3) | Substantial (workflow change: one `security-reviewer` pass) | the first task |
| Methods reference, status block and home count through `.generated/`; `gen_reference.py --check` removed (decision 5) | Small | none |
| README themes and per-method tool examples (ADR 0017 decisions 6 and 7) | Substantial | none |
| `GENERATED_GROUPS` without `registry`; `sprints/README.md`, `AGENTS.md`, skill `add-method`, `code-reviewer`, `sprint-planner`, `docs/en/concepts/architecture.md`, `releases.md`, `migration.md`, `agentic-development.md`; the two-branch merge test (decision 7) | Small | the tasks above |
| ADR 0017 marked "superseded in part by ADR 0020" | Small | this ADR accepted |
