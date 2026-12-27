# ADR 0021 — Mutation testing once per ready pull request, with no manual budget decisions

Status: accepted · 2026-12-20 (approved by the maintainer on 2026-12-20; issue #504).
Amended 2026-12-20 by the security review of the implementation pull request (#505): the gate
is fail-closed (D2). Amended 2026-12-20 in #505: the plan keeps a headroom for slow runners
(D3); the capacities below are the ones after that amendment. Amended 2026-12-21 (maintainer
decision approved in chat; see "Amendment of 2026-12-21" at the end): a pull request gate
within 10 minutes; mutation testing of a pull request becomes advisory and is enforced by a
nightly run on `main` and by the release gate. D1 and the blocking part of D2 are superseded by
that amendment; the earlier text is kept as history. Amended 2026-12-22 (maintainer decision,
issue #518; see "Amendment of 2026-12-22" at the end): the macOS tests run only for a release,
no longer after every merge on `main`. Amended 2026-12-27 (maintainer decision; see
"Amendment of 2026-12-27" at the end): the gate no longer fails on a draft pull request.

## Context

Mutation testing (`docs/en/project/mutation-testing.md`, issue #368) measures whether the tests
of `fairmark-core` notice a wrong result. It finds real gaps: on #484 it reported 32 surviving
mutants. Golden cases, property tests and the `numerical-auditor` protect the numbers; mutation
testing measures the strength of the tests that protect them. The maintainer keeps it as a
guarantee and wants delivery toward 0.1.0 to go faster.

Today:

- The CI job *Mutation testing · changed lines of the core* (`ci.yml`, job `mutants-diff`,
  reusable workflow `mutants-run.yml`, kind `pr`) runs on every push to every pull request,
  drafts included (`pull_request` with the default types `opened`, `synchronize`, `reopened`).
  It tests the mutants of the changed lines of `crates/fairmark-core/src` (`--in-diff`).
- `tests/mutants/budget.toml` `[pr]` allows 8 shards of 30 minutes (25 mutants each at 65 s,
  200 mutants). Above that the plan fails with "Split the pull request, or ask the maintainer to
  raise the budget". #496 listed 232 mutants and needed a raise for that pull request only; the
  pull request of SPEC-0015 needed 24 shards of 60 minutes.
- The job is not a required check yet (`mutation-testing.md`, "Where it runs").
- The weekly rotation tests one slice of the whole core on `main` (26 slices, at most 4 shards
  of 60 minutes); it reports missed mutants and fails only on incomplete coverage.
- `release.py ready` does not look at mutation results. The release gate on missed mutants of
  the whole core is #283, planned for 1.0.

The CI run costs no agent tokens and no money (public repository, GitHub-hosted runners). The
cost is wall time on repeated pushes (about one hour each on a core pull request), manual budget
decisions when the count exceeds `max_shards`, and the agent loop of triage (analysing
survivors, writing tests, recording equivalents, re-running).

Constraints: constitution I, II, VI and IX; `AGENTS.md` "Review standards" (every finding is
fixed in the same pull request; a defect is never deferred; one review round); the triage rules
of `mutation-testing.md` (no blanket exclusions; one equivalent entry per mutant, approved by a
maintainer).

## Decision

### D1. Mutation testing stays blocking on every pull request that changes the core

Every pull request that changes `crates/fairmark-core/src` must pass the mutation run of its
changed lines before merge, as today in substance. No list of "shared building blocks" filters
it: defects that matter live in method logic as much as in shared code.

### D2. One run per ready pull request, not one per push

- `ci.yml`: `pull_request` gains `types: [opened, synchronize, reopened, ready_for_review]`.
- Job `mutants-diff`: `if: github.event_name == 'pull_request' &&
  github.event.pull_request.draft == false`. A push to a draft runs every other CI job and not
  this one. Marking the pull request ready starts it; each later push to the ready pull request
  starts it again.
- The existing concurrency of `ci.yml` (`ci-${{ github.ref }}`, `cancel-in-progress` for pull
  requests) cancels the older run of the same pull request, mutation shards included. No new
  concurrency group is needed.
- **The required check is a gate job, never the reusable workflow.** When a caller job of a
  reusable workflow is skipped, its inner jobs (`... / Summary`) are never created, so a
  ruleset that requires them waits forever. A new job in `ci.yml` runs on every pull request
  run that is not cancelled and is the one required check. It is fail-closed: a green gate means
  only "mutation testing succeeded on this commit", which includes "this ready pull request
  changes no core file" (the run succeeds with nothing to mutate). A draft fails; a cancelled
  run publishes nothing (`!cancelled()`, not `always()`). The script is inline bash with no
  checkout, so no file of the pull request runs in the gate:

  ```yaml
  mutants-gate:
    name: Mutation testing · gate
    if: "!cancelled() && github.event_name == 'pull_request'"
    needs: mutants-diff
    runs-on: ubuntu-latest
    timeout-minutes: 5
    steps:
      - env:
          DRAFT: ${{ github.event.pull_request.draft }}
          RESULT: ${{ needs.mutants-diff.result }}
        run: |
          if [ "$DRAFT" != false ]; then
            echo "Draft: mark ready to run mutation testing." >&2
            exit 1
          fi
          if [ "$RESULT" != success ]; then
            echo "Mutation testing: ${RESULT:-no result}." >&2
            exit 1
          fi
          echo "Mutation testing: success."
  ```

  The first version of this decision reported success on drafts, reasoning that a draft cannot
  be merged. The security review rejected it: a green required check on a commit must never
  stand for a mutation run that did not happen, whatever the draft state is later. A draft
  therefore shows a failed gate until it is marked ready; that is the expected signal, not a
  defect. A pull request that does not touch the core passes in seconds once ready.
- The maintainer adds *Mutation testing · gate* to the required checks of the ruleset "Protect
  main". This also closes the "not yet a required check" state of `mutation-testing.md`.

### D3. The plan scales the shards; no budget decision per pull request

`[pr]` of `budget.toml` becomes:

```toml
[pr]
run_minutes = 30        # first choice: 18 mutants a shard
long_run_minutes = 60   # used when 30-minute shards would exceed max_shards: 38 a shard
max_shards = 16
```

`mutants.py plan --kind pr` takes `run_minutes`; when the shards would exceed `max_shards` it
takes `long_run_minutes`; it fails only when 16 shards of 60 minutes (608 mutants) do not
suffice, with "split the pull request".

Headroom (amendment): a shard is filled to `seconds_per_mutant` raised by `headroom_percent`
(35) of `[estimate]`, with `baseline_minutes` 3. As first written, shards were filled to the
mean (25 and 53 mutants, 848 at most); on #496 and #497, 6 of 18 shards ran on slow runners
(75 s to 83 s a mutant, baselines up to 164 s) and left 18 mutants untested. The weekly slices
were regrouped to 152 mutants at most (32 weeks). The message that asks the maintainer to raise the
budget, and the temporary-budget procedure of `mutation-testing.md`, are removed.

Why 16: GitHub-hosted runners of a Free account run 20 Linux jobs at once, shared by every
repository of the account. 16 shards leave 4 for the other CI jobs of the same push. More
shards would queue, adding wall time without adding throughput. The number is checked against
the account settings when this ADR is implemented. Measured effect: #496 (232 mutants) runs in
13 shards of 30 minutes and #497 (179 mutants) in 10, about 40 minutes of wall time each,
with no decision. The pull request of
SPEC-0015, which needed 24 shards of 60 minutes, would still have to be split: correct for a
pull request of that size.

### D4. No new exclusion rule: the text mutants reach results

The direction asked to exclude mutants that cannot change a computed value (Display and message
text, explain labels, schema generation). Read from the code, almost none of them is outside a
result:

| Candidate | Where | Reaches a result? |
| --- | --- | --- |
| `Display for CanonicalText` | `num.rs:77` | Yes: the canonical text of every decimal (ADR 0019 C6) |
| `Display for Date`, `Display for WarningCode` | `dates.rs:106`, `diagnostics.rs:256` | Yes: dates and codes in results and diagnostics |
| `label`, `name`, `describe` (about 35 functions: `coc.rs`, `dates.rs`, `dcf/*.rs`, `frequency.rs`, `loans.rs`, `rates.rs`, `ratios/*.rs`, `solver.rs`, `tv/*.rs`, `tvm.rs`, `types.rs`) | listed | Yes: `explain.conventions`, explain steps and messages |
| `expected`, `fix`, `reason` of the error builders | `error.rs`, `number_format.rs`, `statements/input.rs` | Yes: the error report |
| `JsonSchema` impls, `schema_name` and `json_schema` (16 functions in 8 files) | `analysis/mod.rs`, `codes.rs`, `dates.rs`, `diagnostics.rs`, `number_format.rs`, `statements/input.rs` | Yes: the published contract |
| `Debug for CompoundingFactor` | `present_value/arithmetic.rs:369` | No: test and panic output only |
| `test_profile.rs`, `present_value/tests.rs` | | Already not mutated (`#[cfg(test)]`) |

Explain text and messages are outputs under constitution II and IX: a label that reads the wrong
convention is an audit defect. Excluding them would hide real gaps. Therefore:

- `exclude_re` and `exclude_globs` stay empty; the rule "no blanket exclusions" stands.
- The schema functions are killed, not excluded: one Rust test compares the input and output
  schema the engine builds for the current version of every method, the envelope and the codes
  with the committed snapshot. Today only `scripts/schema_snapshots.py --check` does it, outside
  `cargo test`, which the mutants do not run.
- `Debug for CompoundingFactor` is recorded as one equivalent entry.
- Expected reduction: about 1 % of the mutants of the core (16 schema functions and one Debug
  impl, two or three mutants each, of 4,255), and these are killed rather than excluded. The share in #496 was not measured: this ADR was drafted
  without its diff. The wall time is reduced by D2 and D3, not by exclusions.

### D5. Triage is part of the review round

A rule in `AGENTS.md`, "Review standards":

- A pull request that changes the core is marked ready when its implementation is complete and
  `uv run just check` passes. The mutation run and the `code-reviewer` pass (substantial and
  numerical tiers) then run at the same time.
- Every missed mutant of that run is a finding of the same round, beside the review findings:
  a test gap fixed in the pull request with a test whose expected value has an independent
  source, or one equivalent entry with a one-line reason, approved by the maintainer in the pull
  request. All fixes go in one push; the run of that push is the check of the round.
- A small-tier pull request that changes the core (a fix that changes no number) follows the
  same rule without a review subagent: the orchestrator triages.
- Agents keep a pull request in draft while they iterate, so intermediate pushes cost no
  mutation run. `uv run just mutants-diff` stays available locally for a small diff.

### D6. Weekly rotation unchanged; a cheap release check on existing results

The weekly rotation on `main` stays as it is. `release.py ready <version>` gains two online
checks that read existing results and start no run:

1. **Every pull request merged since the last tag that changed `crates/fairmark-core/src` has a
   successful *Mutation testing · changed lines of the core / Summary* check on its head
   commit** (GitHub REST API: pull requests, files, check runs). This catches a merge that
   bypassed the ruleset.
2. **Every slice of the rotation whose latest run since the last tag reported a survivor has a
   later clean run.** The summary job of `mutants-run.yml` writes `result.json` (slice index,
   commit, counts, unexplained missed mutants, coverage complete or not) with
   `mutants.py summary --json`, uploaded as the artifact `mutants-result` (retention 90 days, the
   maximum for a public repository). For each slice index the check takes its latest completed
   run on `main`: incomplete coverage or an unexplained missed mutant fails the release. After a
   fix, the slice is re-run by hand (workflow `Mutation testing`, input `slice`); that run then
   decides. An expired artifact fails with the instruction to re-run that slice.

Survivors found by the weekly run since the last tag are therefore fixed before the release,
never deferred past it. The baseline that predates mutation testing (`tests/mutants/triage.md`)
stays on the schedule of #283 (1.0): pulling it forward would put the whole core triage on the
critical path of 0.1.0. With `--offline` both checks are reported as skipped, like the other
online checks; the Prepare release workflow runs online. The core is not touched (constitution
V): the checks live in `scripts/release.py`.

The report job of `mutants.yml` also opens or updates one issue labelled `maintenance`,
*Mutation survivors on main*, listing the unexplained missed mutants per slice, and closes it
when every slice is clean. It is the tracking list for agents; the release check reads the
artifacts, not the issue.

### Alternatives rejected

- **Gate at the release** (the mutation run only on shared building blocks in pull requests,
  and one run over every line changed since the last tag before the release). Survivors would be
  found far from the change, when its context is lost, all at once, and the release, with the
  real-use test before 0.1.0, would become the bottleneck. Finding them in the pull request is
  cheaper. A filter on shared blocks would weaken the guarantee in method logic, where defects
  matter as much.
- **Information only on pull requests.** Survivors would accumulate on `main` and come back as
  the same late batch.
- **Exclude text mutants by pattern** (D4): they reach results.
- **Test only the lines changed since the last green run.** It saves one partial run per round,
  but a diff of diffs moves lines and can leave mutants untested; the full diff of the pull
  request is the simple, complete unit.
- **Raise `max_shards` without limit.** Shards above the concurrency of the account queue and
  add wall time with no gain.

## Consequences

+ No mutation run on drafts: intermediate pushes cost nothing. A typical core pull request pays
  two runs: when marked ready, and after the round of fixes.
+ No budget decision by the maintainer per pull request; only a pull request above 608 mutants
  is split.
+ Mutation testing becomes a required check, with no deadlock on pull requests that do not
  touch the core; a green gate always stands for a run that happened.
+ Survivors are fixed in the round where the change is understood, together with the review
  findings: one round, not two loops.
+ The release reads results already produced; no long run before a release.
+ The schema generation of the core is checked by `cargo test` for the first time.
− A survivor is seen only after the pull request is marked ready: at least one more push and
  run (30 to 70 minutes of wall time).
− A marked-ready pull request with a change outside the core still waits for the gate, which
  passes in seconds.
− A draft shows a failed gate until it is marked ready.
− Up to 16 runners per core pull request: two such pull requests at once queue each other and
  the other repositories of the account.
− Each equivalent entry still needs a maintainer login; text mutants of labels stay in triage.
− The release depends on artifacts kept 90 days; an old slice result needs a re-run.

## Constitution check

- I (deterministic): no change to the engine or its arithmetic.
- II and IX (auditable, unambiguous): explain text, messages and the canonical decimal text stay
  under mutation testing (D4); the release check reports what it read and why it fails.
- IV (one engine, thin adapters): no adapter change; checks live in scripts and workflows.
- V (private by design): the core performs no I/O; only `release.py`, a development script,
  calls the GitHub API, as it already does.
- VI (independent sources): a test that kills a mutant keeps the rule of an independent
  expected value; golden cases are unchanged.

No principle changes. One project rule changes: the pull request budget procedure of
`mutation-testing.md` (D3).

## Changes, for the implementation pull request

- `.github/workflows/ci.yml`: `pull_request` types (D2); `if:` of `mutants-diff`; new job
  `mutants-gate`; comments of the job.
- `.github/workflows/mutants-run.yml`: summary writes `result.json` and uploads `mutants-result`
  (90 days); comment on the plan scaling.
- `.github/workflows/mutants.yml`: the report job opens, updates and closes *Mutation survivors
  on main* from `result.json` (the existing `issues: write` job; `scripts/failure_issue.py` or a
  sibling subcommand); header comment no longer names #283 as the only release gate.
- `tests/mutants/budget.toml`: `[pr]` with `long_run_minutes = 60`, `max_shards = 16`;
  comments.
- `scripts/mutants.py`: `Budget` and `budget_problems` accept `long_run_minutes` (pr only, must
  exceed `run_minutes`); `plan --kind pr` scales to it; the "raise the budget" message becomes
  "split the pull request"; `summary --json FILE`; tests in the scripts test suite for the
  scaling boundary (179, 232, 288, 289, 608, 609 mutants after the headroom amendment).
- `scripts/release.py`: the two online checks of D6, with tests on recorded API responses; the
  module docstring.
- `crates/fairmark-core`: one test comparing every current schema the engine builds with its
  snapshot (D4); `tests/mutants/equivalent.toml`: one entry for `Debug for CompoundingFactor`,
  approved by the maintainer.
- `docs/en/project/mutation-testing.md`: "Where it runs" (ready pull requests, required gate),
  "Time budget and shards" (scaling, 16, the temporary-budget paragraph removed), "Triage rules"
  (the review round), "Reading the results" (`--json`, the survivors issue), a sentence on
  why text mutants are not excluded.
- `docs/en/project/releases.md`, "Readiness, checked": the two checks of D6.
- `AGENTS.md`, "Review standards": the rule of D5; the "Effort proportional to risk" table: core
  pull requests also need the mutation gate.
- `CLAUDE.md`, "Subagents": the standard loop reads "... `core-engineer` → mark ready →
  review by tier and mutation run in parallel, triaged in one round → `docs-writer` → PR".
- `.agents/skills/` `session-end`, `pre-pr`, `run-sprint`, `pr-triage`: open as draft, mark ready
  when implementation is complete; `uv run just generate`.
- `docs/en/project/adr/0021-...md` and its entry in `zensical.toml`; the Italian edition with
  `/translate`.
- Ruleset "Protect main": the maintainer requires *Mutation testing · gate*.

## Risks and mitigations

| Risk | Mitigation |
| --- | --- |
| A test gap is found after the pull request is marked ready, not while iterating | One fix round with the review findings; `just mutants-diff` locally for small diffs |
| A green gate that stands for no mutation run (a draft, a skipped or cancelled job) | Fail-closed gate: a draft fails, any result other than success fails, a cancelled run publishes nothing; verified live on the implementation pull request (#505) |
| Concurrency shared with other repositories | 16 of 20; queuing adds time only; the plan reports the shard count |
| Equivalents accumulate | One entry per mutant, maintainer login, stale entries reported weekly (unchanged) |
| Release blocked by weekly survivors found late in a cycle | They are tracked in the survivors issue as they appear; re-running one slice costs at most 4 shards and no tokens |
| 0.1.0 | No new long run. Two unknowns are measured by the first `release.py ready 0.1.0` after implementation: the unexplained weekly survivors since `v0.1.0-alpha.2`, and the core pull requests merged while the job was not required |

## Follow-up work

Tasks for `roadmap/roadmap.yaml` (milestone of 0.1.0, under #368 unless the maintainer splits
them):

| Task | Tier | Depends on |
| --- | --- | --- |
| CI trigger, `mutants-diff` condition and `mutants-gate`; verification on a draft pull request | Small (workflow change: one `security-reviewer` pass) | this ADR accepted |
| Plan scaling in `budget.toml` and `mutants.py`, with tests | Small | this ADR accepted |
| Rust test of schemas against snapshots; the equivalent entry | Substantial | none |
| `summary --json`, artifact, survivors issue in `mutants.yml` | Small (workflow change: one `security-reviewer` pass) | none |
| The two checks of `release.py ready` | Small | the task above |
| `AGENTS.md`, `CLAUDE.md`, skills, `mutation-testing.md`, `releases.md`, Italian edition | Small | the tasks above |
| Ruleset: require *Mutation testing · gate* | Maintainer | the first task merged |

## Decisions for the maintainer

1. D1 to D3 and D5: one run per ready pull request, required through the gate job, plan scaled
   to 16 shards.
2. D4: no exclusion rule; the requested exclusion of text mutants is declined because that text
   is part of results.
3. D6: weekly survivors found since the last tag block the release; the pre-existing baseline
   stays with #283 (1.0).

## Amendment of 2026-12-21: a fast pull request gate, mutation testing enforced after merge

Decision of the maintainer, approved in chat on 2026-12-21. Intent: every pull request gets its
automatic gate in under 10 minutes; the heavy checks run after merge and before releases;
nothing becomes weaker at release.

### Context, measured

Six successful pull request runs of CI between 2026-12-19 and 2026-12-21 (runs 50763754725,
50616262048, 50614660860, 50613109174, 50604375684, 50543858355): the Python tests on
`windows-latest` took 10.1 to 12.8 minutes of run time, against 4.2 to 6.5 minutes on
`ubuntu-latest`, 3.4 to 5.8 minutes for the Rust tests and coverage, and about 4.5 minutes for
CodeQL (rust). Windows was the critical path of every run. Several runs ended 18 to 21 minutes
after they started because jobs waited for runners held by the mutation shards of other pull
requests. The blocking mutation gate of D1 and D2 held a ready pull request that changes the
core for 30 to 70 minutes more.

### A1. The pull request gate runs within minutes

- The Python tests of a pull request run on Linux only (3.12 and 3.15). Windows and macOS run
  on pushes to `main`, on release pull requests (`release/*`) and so before the tag. Measured
  critical path without Windows: 4.2 to 6.5 minutes of run time.
- The Windows jobs keep the names the ruleset requires (*Python 3.12 · windows-latest*,
  *Python 3.15 · windows-latest*) as two jobs with static names and the condition
  `github.event_name != 'pull_request' || startsWith(github.head_ref, 'release/')`. GitHub
  reports a job skipped by its condition as successful, so they pass on ordinary pull requests
  and block release pull requests; the ruleset and `.github/required-checks.txt` do not change.
  A templated (matrix) name is not expanded when its job is skipped, so a required check could
  wait forever: `scripts/required_checks.py` accepts a job skipped on ordinary pull requests
  only with a static name and a condition on `github.head_ref`.
- Lint, types, the Rust tests and golden cases, contracts, documentation and CodeQL stay on
  every pull request.

### A2. Mutation testing of a pull request is advisory

- The run of the changed lines still starts when the pull request is ready (D2), and its check
  *Mutation testing · changed lines of the core* still fails on a missed mutant, but merging
  does not wait for it.
- *Mutation testing · gate* keeps its name, so the ruleset needs no change, and no longer waits
  for the mutation job: it fails on a draft ("mark ready") and passes on a ready pull request
  (superseded for drafts by the amendment of 2026-12-27).
- The advisory run must not take the runners that the gates need: at most 6 shards (`[pr]` of
  `budget.toml`), 30-minute shards up to 108 mutants and 60-minute shards up to 228. Two pull
  requests at once still leave 8 of the 20 Linux jobs of the account for their gates. Above 228
  mutants (`partial = true`) the list is split into round-robin shards of at most 38 mutants
  and the first 6 run; the plan prints the counts, the summary marks the coverage partial with
  the number of mutants not tested (and a warning annotation), and the nightly run tests them.
  Never silent: a partial run is not a complete one in its result file.
  This supersedes the fail-closed meaning of the amendment of 2026-12-20: a green gate now means
  "the pull request is ready", and the meaning is written in its log.
- Survivors reported by the pull request run are fixed in the same round when the run finishes
  in time (D5); when it does not, the nightly run catches them.

### A3. A nightly mutation run on main

- Every night (03:47 UTC), the workflow *Mutation testing nightly* tests the lines of
  `crates/fairmark-core/src` changed on `main` since the head of the last successful nightly
  run, or since the last release tag when there is none (`scripts/mutants.py nightly-base`),
  with the plan and headroom of a pull request but its own budget (`[nightly]`, up to 16 shards,
  608 mutants; above that it fails: run it by hand with an intermediate base).
- A missed mutant not recorded as equivalent, or an incomplete run, fails it: a successful
  nightly run is clean, the next starts at its head, and clean runs cover `main` without a gap.
- Missed mutants open or update the issue *Mutation survivors on main* (one section, replaced by
  each nightly run) and are fixed at once by the next change, with no new issue (maintainer rule
  of 2026-12-20). Other failures open *Nightly mutation testing report*.
- The weekly slice rotation is unchanged.

### A3b. One definition of the clean base (security review of #513)

The review found two definitions of "the clean base": the nightly run took the head of the last
successful run, `release.py` followed contiguous intervals. They could disagree (a manual run
over another range became the base of the next scheduled run). Now:

- one function, `covered_to` of `scripts/mutation_results.py`, follows the clean nightly results
  from the last release tag by git ancestry; the nightly run, the final run of Prepare release
  and `release.py ready` all call it. The base of a nightly run is the end of that chain, never
  the head of the last successful run;
- a manual run (`workflow_dispatch` with `base` or `head`) has a result label of its own and its
  own section in *Mutation survivors on main*; it extends the chain only when contiguous with
  it, and never clears the section of the scheduled runs;
- `head` lets a catch-up proceed in contiguous intervals within the budget; a scheduled range
  above the budget is cut to the furthest commit that fits (`nightly-head`), its result ends
  there, and the later commits are declared and left to the next run;
- the result artifact is uploaded with `overwrite: true` and readers take the newest one.

### A4. The release gate stays blocking

`release.py ready` requires, online:

- (a) every nightly run since the last tag succeeded, or a later clean run covers it;
- (b) clean nightly runs cover every line of the core changed since the last tag (`covered_to`,
  A3b). Prepare
  release runs the nightly plan once more when a core line changed after the last clean
  nightly run, and passes the result with `--nightly-result`;
- (c) the weekly-slice checks of D6, unchanged;
- (d) the full OS matrix of CI (Linux, Windows, macOS) green on the release commit.

The check of D6 that every pull request merged since the tag had a successful mutation check is
removed: with an advisory pull request check it would block releases for runs that were never
required; (a) and (b) cover the same lines after merge.

### Consequences of the amendment

+ A pull request is gated in minutes; a ready pull request that changes the core no longer
  waits 30 to 70 minutes for mutation testing.
+ No ruleset change is needed.
+ Release strength is unchanged or stronger: every core line since the tag is mutation-tested
  clean, the full OS matrix is green on the release commit.
− A defect that only Windows or macOS shows is found after merge, by the CI of `main`, which
  opens the failure issue.
− A missed mutant can reach `main` and stays there until the next change fixes it (at most one
  night to be reported).
− A draft still shows a failed gate, by design (superseded by the amendment of 2026-12-27).
− Up to 16 shards run every night when the core changed. The advisory runs of pull requests
  hold at most 6 runners each; a larger change is tested in part on the pull request and in full
  only by the nightly run.

### Constitution check of the amendment

No principle changes. VI is unchanged: tests that kill mutants keep independent expected values.
IX: the meaning of the gate and the advisory status are written in the job, the documentation
and this record.

## Amendment of 2026-12-22: macOS tests run only for a release

Maintainer decision of 2026-12-22, issue #518. It changes A1 and A4 for macOS only; Linux and
Windows are unchanged.

### Context

After the amendment of 2026-12-21 the jobs *Python 3.12 · macos-latest* and
*Python 3.15 · macos-latest* ran on every push to `main`. GitHub repeatedly cancelled them after
15 minutes ("The job was not acquired by Runner of type hosted even after multiple attempts"):
the hosted macOS arm64 runners had no free capacity. CI on `main` turned red, the failure issue
reopened and the maintainer received notifications, although no test failed. The signal was
the runner capacity of GitHub, not the state of the code.

### B1. When macOS runs

- The macOS jobs of `ci.yml` run on release pull requests (`release/*`) and when CI is run by
  hand (Run workflow, `workflow_dispatch`, any branch: the full matrix), never on a push to
  `main`. Their runner label is `macos-15`, the fixed image that `release.yml` uses, not the
  moving `macos-latest`.
- Prepare release runs the same job on the release commit before the readiness check: same
  name, matrix and steps (a test checks that they are equal). The Python test steps are defined
  once, in the composite action `.github/actions/python-tests`, which every Python job of
  `ci.yml` and the macOS job of `prepare-release.yml` use after their checkout. A reusable
  workflow was not used: the check names of its jobs carry the name of the calling job as a
  prefix, and a calling job skipped by its condition creates no inner check, so the required
  Windows checks of A1 could wait forever.
- The macOS jobs are not required checks (their names are templated, A1), so an ordinary pull
  request never waits for a macOS runner.

### B2. The release gate

Check (d) of A4 becomes: every Python test job of the matrix of `ci.yml` (Linux, Windows,
macOS) succeeded in at least one run on the release commit, among the CI run of its push, a CI
run started by hand, and the run of Prepare release. A job cancelled or failed in one run and
successful in another counts as green; with no success, the conclusion of its newest run is
reported. Runs of pull requests do not count: they test a merge commit. The job names are still
read from `ci.yml`, so they cannot drift.

### Consequences of this amendment

+ `main` turns red only for a failing check, not for a missing runner; the failure issue and
  its notifications mean a defect again.
+ The release gate keeps macOS: no version is released without the macOS tests green on its
  commit, and the release pull request runs them once more before the tag.
− A defect that only macOS shows is found when a release is prepared, not after the merge that
  introduced it. It is mitigated by the macOS run of Prepare release, by the release pull
  request, and by the smoke tests of `release.yml`, which install the wheels on `macos-15`
  (Apple silicon) and `macos-15-intel` and run every golden case. The maintainer can run CI by
  hand on any branch to test macOS earlier.
− Prepare release takes longer: its readiness check waits for the macOS jobs. When GitHub
  cancels one for lack of a runner, the check fails and names it, and re-running the failed
  jobs of that run repeats it.

### Constitution check of this amendment

No principle changes. I (deterministic on every platform) stays verified on macOS before each
release. IX: when and where macOS runs is written in the workflows, the documentation and this
record.

## Amendment of 2026-12-27: the gate succeeds on a draft

Maintainer decision of 2026-12-27. It supersedes the behaviour of the gate on drafts (D2, A2);
everything else is unchanged.

### Context

Every push to a draft pull request failed *Mutation testing · gate*, by design, and GitHub sent
a failure e-mail for a state that needs no action. The reason for failing closed (D2: a green
required check must not stand for a mutation run that did not happen) ended with the amendment
of 2026-12-21: the gate no longer stands for a mutation run on any pull request.

### Decision

- *Mutation testing · gate* succeeds on every pull request. On a draft, its log and job summary
  say "Draft: mutation run starts when marked ready". On a ready pull request they name the
  advisory check and the nightly run, as before. A value of the draft state other than `false`
  is reported as a draft, never as ready.
- The job *Mutation testing · changed lines of the core* is unchanged: skipped on a draft,
  started by `ready_for_review` and by every later push, advisory.
- The name of the gate, the ruleset and `.github/required-checks.txt` do not change.

### Consequences

+ A push to a draft sends no failure e-mail when the other checks pass.
− The required check no longer marks a draft as not ready. A draft cannot be merged, and
  marking it ready starts CI again, the gate and the mutation run included.
− The gate is a required check that cannot fail on a pull request. It is kept so that the
  ruleset needs no change; removing it is a separate decision of the maintainer.
