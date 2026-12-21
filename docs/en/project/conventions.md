---
title: Naming and traceability conventions
description: How issues, branches, commits, pull requests, release notes and releases are named, and how they reference each other.
---

# Naming and traceability conventions

Every change in Fairmark can be traced in both directions: from a release back to the issue
that asked for it, and from an issue forward to the code, the tests and the release that
delivered it. The conventions below follow widely adopted public standards, so that any
contributor or tool recognises them without reading this page:
[Conventional Commits 1.0](https://www.conventionalcommits.org/en/v1.0.0/),
[GitHub closing keywords](https://docs.github.com/en/issues/tracking-your-work-with-issues/using-issues/linking-a-pull-request-to-an-issue),
[Semantic Versioning 2.0](https://semver.org/) and the
[Developer Certificate of Origin](https://developercertificate.org/).

They are enforced by `scripts/conventions.py`, locally (commit-msg hook) and in CI
(workflow *PR hygiene*). The script is the single source of the allowed types and scopes.

## The chain

| Level | Identifier | Example | References |
| --- | --- | --- | --- |
| Milestone | `M<n> · <name>` | `M1 · Complete DCF` | release gate |
| Epic | parent issue `#<n>` | `#9 DCF method family` | milestone |
| Task | sub-issue `#<n>` | `#42 Mid-year discounting convention` | parent epic, spec |
| Specification | `SPEC-<NNNN>`, requirement `R<k>` | `SPEC-0001 R3` | issue |
| Branch | `<type>/<issue>-<slug>`, or `sprint/SNN/<issue>-<slug>` in a sprint lane | `feat/42-mid-year-discounting` | issue |
| Commit | `<type>(<scope>): <subject>` | `feat(dcf): add mid-year discounting [SPEC-0001 R3]` | spec, issue (trailer) |
| Pull request | same format as a commit | `feat(dcf): add mid-year discounting` | `Closes #42` |
| Merge commit | pull request title and number | `feat(dcf): add mid-year discounting (#57)` | pull request |
| Release note | `changes/<issue>.<type>.md` | `changes/42.feature.md` | issue |
| Release note translation | `changes/<lang>/<issue>.<type>.md`, same name as the English fragment | `changes/it/42.feature.md` | English fragment |
| Release | tag `v<semver>` | `v0.2.0` | CHANGELOG and release notes |

The GitHub number (`#42`) is the code of an issue. It is unique, permanent, and GitHub links it
automatically in commits, pull requests and comments; a second, parallel coding scheme would
drift from it. Pull request numbers share the same sequence.

## Names in code

Code identifiers are always English: method ids, input and output fields, enumeration values,
types and messages. They use the term of international financial practice (CFA Institute,
EBA, IVS, IFRS), never a spreadsheet function name and never an invented term. Methods that
belong to Italian practice keep an English identifier (`asset.adjusted_equity`); an
internationally recognised acronym may be kept (`mixed.uec`). Their Italian names appear only
in the Italian documentation and in `i18n/glossary.yaml`.

The English title of each method comes from the engine registry. Its Italian title lives in
`i18n/method_titles/it.yaml`, keyed by method id and written with the glossary. Every new
method adds its entry there in the same pull request: `scripts/gen_reference.py`, run by the
documentation build, fails when a registered method has no Italian title or the file lists an
id that is not registered. The Italian methods reference, generated with the site, names each
method by this title.

## Issues

- **Title**: the outcome, as a short sentence in sentence case, without a type prefix and
  without a full stop. `Mid-year discounting convention for dcf.fcff`, not `[FEAT] mid year`.
- **Type**: chosen with the issue form, which applies the label (`bug`, `method-request`,
  `task`, `numerical`).
- **Area**: one `area:*` label, plus `method:*` for methodology work. Areas decide which
  issues can run in parallel.
- **Hierarchy**: every task is a sub-issue of an epic; every epic belongs to a milestone.
  The roadmap file `roadmap/roadmap.yaml` is the source of this structure: each task names
  its issue and, where one exists, its spec. Create issues with
  `python scripts/roadmap.py new --milestone M2 --epic "<epic>" --title "<title>"`, which sets
  the milestone and labels on GitHub and adds the task to the file. CI refuses a pull request
  that closes an issue missing from the roadmap or not marked `done` in it, and a spec that no
  task references. The tables of the roadmap page are generated from the file each time the
  site is built and are never committed, so pull requests that change the plan do not
  conflict on them. `roadmap.py sync` copies issue states
  from GitHub; the workflow `Roadmap sync` fails on any difference, except one that the roadmap
  file of an open pull request from this repository already resolves once merged, counting the
  issues that the pull request closes as closed (reported as a warning).
- **Plans in public pages**: method and concept pages, guides and the README describe what
  exists. What comes next is stated only in the roadmap page, generated from the plan, and
  linked from them. `scripts/docs_sync.py claims` fails on plans written in prose (planned,
  coming next, milestone references) and on method ids that are not registered; the README
  methods table is generated from the registry. The same check holds pages to ADR 0018: a
  `Sources` section is one line of text that links the full list in the spec and shows no
  source "to verify", and no page claims compliance with the law or certification.
- **Status**: open or closed, the milestone of the release, and the labels `in-progress`
  (claimed, a branch exists) and `blocked` (with a comment that says on what). The project uses
  no project board.

## Branches

`<type>/<issue>-<slug>`, lower case, words separated by hyphens, at most five words in the
slug: `fix/61-irr-sign-change`, `docs/48-n8n-guide`. The type is the Conventional Commit type
of the main change. One branch per issue; branches are short-lived and deleted after merge.
An issue worked in a sprint lane uses `sprint/SNN/<issue>-<slug>` instead
(`sprint/S01/327-journal-index`): on those branches CI also checks that the pull request
changes only the files of the lane ([sprints](https://github.com/salvo8519/fairmark/blob/main/sprints/README.md)).
Exempt: `dependabot/*`, `release/v*`.

## Commits

```text
<type>(<scope>)[!]: <subject> [SPEC-NNNN Rk]

<body: what and why, wrapped at 72 characters>

Refs: #42
Numerical-change: dcf.fcff v1 -> v2
Docs-impact: none
Signed-off-by: Name Surname <email>
```

- **Type**: `feat` (new capability), `fix` (wrong behaviour), `perf`, `refactor` (no behaviour
  change), `docs`, `test`, `build` (packaging, dependencies), `ci`, `chore`, `revert`.
- **Scope**: required (except for `revert`), one of: engine `core`, one scope per theme module
  (`dates`, `rates`, `tvm`, `loans`, `coc`, `dcf`, `tv`, `ratios`, `statements`, `analysis`,
  `series`), `registry`, `explain`, `errors`, `schemas`; adapters `cli`, `py`, `tools`, `mcp`,
  `n8n`, `logging`; documentation and project `docs`, `i18n`, `brand`, `specs`, `adr`, `agents`,
  `project`; build and delivery `ci`, `deps`, `release`, `scripts`. New scopes are added in
  `scripts/conventions.py` with this page in the same pull request.
- **Subject**: imperative, lower case first word, no full stop, header at most 72 characters.
- **Breaking change**: `!` after the scope and a `BREAKING CHANGE:` paragraph in the body.
- **Trailers**: `Signed-off-by` always (`git commit -s`); `Refs: #<n>` to link the issue;
  `Numerical-change` and `Docs-impact` when they apply (see `AGENTS.md`).

## Pull requests

- **Title**: a Conventional Commit header that summarises the whole change. Pull requests are
  squash-merged, so the title becomes the commit on `main` and the line in `CHANGELOG.md`.
- **Body**: the template sections, and the linked issue with a closing keyword:
  `Closes #42` when the pull request completes the issue, `Refs #42` when it does not.
  Trivial changes without an issue (a typo) carry the label `no-issue`.
- **Branch and issue agree**: the issue number in the branch is the one linked in the body.
- **Size**: one issue, one concern. A change to `fairmark-core` and an unrelated workflow
  change are two pull requests.
- **Labels**: area labels are applied automatically from the changed paths; the author adds
  `numerical-change`, `breaking-change`, `no-release-note` or `translation-pending` when they
  apply.
- **Failures of external analyses**: CodeQL and the other external analyses are re-run
  first; merge waits until the failure is understood. When the failure is demonstrably on
  the side of GitHub or the analysis vendor — a download outage, a 5xx, a "configuration
  not found" comparison made while the analysis was still running — and every required
  check is green, the triage review comment records what failed, the re-run and why the
  failure is external, and the merge proceeds. An analysis that is not a required check
  never blocks a merge on its own; CodeQL is not a required check today.

## Code quality

Problems are fixed where they appear, without the maintainer watching for them.

- **Agents**: the Claude Code hook `.claude/hooks/quality-gate.sh` runs when the session and
  when a subagent stop. It checks the files changed against `HEAD` (staged, unstaged and
  untracked) with the fast checks: `rustfmt --check` (edition of the workspace) and
  `cargo clippy -p <crate> --all-targets -- -D warnings` for each touched crate
  (`fairmark-core`, `fairmark-cli`, `fairmark-py`); `ruff check` and `ruff format --check` for
  changed Python; `mypy` for changed files inside the scope of `[tool.mypy]` in
  `pyproject.toml` (the package `python/fairmark`). Findings block the end of the turn, so the
  agent fixes them first. The same findings never block twice in a row, and a session is
  blocked at most three times. The checks share a budget of 60 seconds
  (`FAIRMARK_QUALITY_BUDGET`); a check that does not finish in time, or a missing tool, is
  reported without blocking. The full gate is still `uv run just check`.
- **Commits**: pre-commit checks the format of the staged files and the commit message. CI runs
  the same tools on the whole repository.

## Failures

A failure on `main` is a defect, and defects are never deferred (`AGENTS.md`).

- A failure of a workflow that runs on `main` or on a schedule (*CI*, *Docs*, *Security*,
  *Roadmap sync*) opens one issue labelled `bug` per workflow, titled
  `<workflow> passes again on main`, with the jobs that failed and the link to the log
  (workflow *Failure issues*, `scripts/failure_issue.py`). A second failure updates the same
  issue; the next successful run closes it. Runs of pull requests, of other branches and of
  other events are ignored.
- *Weekly maintenance*, *Mutation testing*, *Mutation testing nightly* and *Test health and
  pull request queue* report through the same script in their own issue (*Weekly maintenance
  report*, *Weekly mutation testing report* and *Nightly mutation testing report*, labelled
  `maintenance`; *Test health report*, labelled `test-health`), and their next green scheduled
  run closes it. *Mutation testing* and *Mutation testing nightly* also keep the issue
  *Mutation survivors on main* (label `maintenance`): one section per weekly slice and one for
  the nightly run whose latest run left missed mutants, closed when every run is clean again
  (ADR 0021).
- The script edits and closes only issues that the automation opened (author
  `github-actions`); an issue opened by a person is never touched. A test checks that every
  workflow that runs on `main` or on a schedule reports its failures in exactly one way.
- A fix references such an issue with `Refs #<issue>`, not `Closes`: the green run closes it.
- The session briefing (`scripts/project_state.py`) lists open `bug` and `maintenance` issues
  before anything else.

## Authorship

Authorship is recorded by git and GitHub (commit author, `Signed-off-by`, `Co-authored-by`,
pull request author), and the GitHub release lists contributors. Names or initials are not
added to titles: they duplicate that record, they would appear in the CHANGELOG, and they are
not used by the projects this one is measured against.

## Versions and releases

One version for the whole project, in `Cargo.toml` (`scripts/version.py`). Tags are
`v<MAJOR>.<MINOR>.<PATCH>[-alpha.N|-beta.N|-rc.N]`. Before 1.0.0 a minor version may break
the API; every break is a `breaking-change` and is listed first in the release notes.
