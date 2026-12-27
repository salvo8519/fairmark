---
title: Mutation testing
description: How Fairmark checks that the tests of the core detect wrong results — cargo-mutants locally, advisory on ready pull requests, every night on main and on a weekly slice, within a measured time budget — and how missed mutants are triaged.
---

# Mutation testing

Code coverage says which lines the tests execute; it does not say whether the tests would
notice a wrong result. Mutation testing does: a tool changes the code in small ways (a `+`
becomes `-`, a `<=` becomes `<`, a function returns `Ok(Default::default())`) and runs the
tests on each change, called a *mutant*. A mutant that makes a test fail is **caught**. A
mutant that leaves every test green is **missed**: the tests cannot tell that version of the
code from the real one. For a valuation engine a missed mutant in a calculation path is a
number that could be wrong without any test noticing.

Fairmark uses [cargo-mutants](https://mutants.rs/) on `crates/fairmark-core`, the crate that
holds all financial logic. Adapters translate and never compute, so they are not mutated.

## Outcomes

| Outcome | Meaning | Action |
| --- | --- | --- |
| Caught | A test failed on the mutant | None |
| Missed | Every test passed on the mutant | Triage (below) |
| Equivalent | Missed, and recorded as equivalent after review | None, until the code changes |
| Unviable | The mutant does not compile | None: the compiler rejects it |
| Timeout | The tests did not finish in time (for example a solver that no longer converges) | Detected; check that the timeout is not too short |
| Failure | cargo-mutants could not test the mutant | Inspect the log in the artifact |
| Untested | The run stopped before the mutant: time budget reached, runner lost | The run fails with "mutation coverage incomplete" (below) |

## Where it runs

| Where | Command or workflow | Scope | Blocking |
| --- | --- | --- | --- |
| Locally, one module | `uv run just mutants tvm` (also `dcf/engine`, or a folder such as `tv`) | That module | No |
| Locally, one weekly slice | `uv run just mutants-slice 4` (no index: the slice of this week) | One slice of the rotation (below) | No |
| Locally, the whole core | `uv run just mutants` | All of `fairmark-core` (4,755 mutants in December 2026; more than a day on 2 cores) | No |
| Locally, before a pull request | `uv run just mutants-diff` | Lines of `crates/fairmark-core/src` changed since the merge base with `origin/main` | Exit 1 on a missed mutant not recorded as equivalent |
| Every ready pull request | CI job *Mutation testing · changed lines of the core* | Changed lines of `crates/fairmark-core/src` (`--in-diff`), in at most 6 shards (above 162 mutants a part, and the count left to the nightly run is printed); finishes in seconds when the core is not touched. Not run on drafts: marking the pull request ready starts it, and so does every later push | No: advisory (amendment of 2026-12-21). The check fails on a missed mutant or incomplete coverage, but merging does not wait for it |
| Every night, and on demand | Workflow *Mutation testing nightly* (`.github/workflows/mutants-nightly.yml`) | Lines of `crates/fairmark-core/src` changed on `main` since the end of the contiguous chain of clean nightly runs that starts at the last release tag (`covered_to`), with up to 16 shards; above that, up to the last commit that fits, the rest declared | Yes, after merge: a missed mutant fails the run and is listed in *Mutation survivors on main*, to fix at once; `release.py ready` requires clean nightly runs over every core change since the tag |
| Weekly (Sunday) and on demand | Workflow *Mutation testing* (`.github/workflows/mutants.yml`) | One slice of the core per week; the whole core once per cycle of 40 weeks | Missed mutants do not fail the run; they are listed in the issue *Mutation survivors on main* and block the next release until a later run of the slice is clean (`release.py ready`, below). A scheduled run that fails (incomplete coverage, failing plan or baseline, tool failure) opens or updates its own issue labelled `maintenance` (*Weekly mutation testing report*), which the next green scheduled run closes. The gate on the missed mutants that predate mutation testing (`tests/mutants/triage.md`) is issue #283, for 1.0 |

### Advisory on pull requests, enforced every night and at release

Amendment of 2026-12-21 (ADR 0021): every pull request gets its automatic gate in under 10
minutes, and the heavy checks run after merge and before a release, never weaker at release.

On a pull request, mutation testing runs once the pull request is ready, not on every push. CI
listens to `ready_for_review` besides the usual pull request events; the job *Mutation
testing · changed lines of the core* runs only when the pull request is not a draft. Its
concurrency group is the one of `ci.yml` (`ci-<ref>`, cancelled in progress for pull
requests): a newer push, or marking the pull request ready, cancels the older run, its shards
included. Its check is advisory: merging does not wait for it, and it uses at most 6 shards
(below: a larger change is tested in part, and the rest is left to the nightly run, never
silently). When it finishes within the
round, its missed mutants are fixed in that round (Triage rules, below); when it does not, the
nightly run catches them.

The ruleset still requires *Mutation testing · gate*, under the same name, so the ruleset and
`.github/required-checks.txt` did not change. The gate no longer waits for the mutation job and succeeds on a draft too (amendment of
2026-12-27), so a green gate does not stand for a mutation run:

| Pull request | Mutation job | Gate |
| --- | --- | --- |
| Draft | Skipped | Succeeds within seconds; its summary says "Draft: mutation run starts when marked ready" |
| Ready | Runs, advisory | Succeeds within seconds, and names the advisory check and the nightly run |

Its script is inline bash in `ci.yml`, with no checkout, so no file of the pull request runs
in it.

### Every night on main

The workflow *Mutation testing nightly* runs every night at 03:47 UTC. It tests the lines of
`crates/fairmark-core/src` changed on `main` since the end of the covered chain: the last commit
up to which clean nightly results cover the core contiguously from the last release tag. One
function computes that chain, `covered_to` of `scripts/mutation_results.py`, and every user
calls it: the nightly run (`python scripts/mutants.py nightly-base`), the final run of Prepare
release and `release.py ready`. A result extends the chain when its base is in the covered range
(by git ancestry); it is read from the newest artifact `mutants-result` of its run (a re-run
attempt replaces it, `overwrite: true`).

The run uses the plan and headroom of a pull request with its own budget (`[nightly]` of
`budget.toml`, at most 16 shards, 432 mutants). When the lines changed since the base exceed it,
`nightly-head` moves the run to the furthest commit whose lines fit (a binary search over the
commits of `main`, counting with `cargo mutants --list`): the run tests that range, its result
ends at that commit, and the later commits are declared in the summary ("Coverage partial") and
left to the next run, which starts there. Only a single commit that alone exceeds the budget
stops the chain; the plan then says so.

A missed mutant not recorded as equivalent, or a shard that did not test every mutant, fails the
run, and its result is not clean: the chain does not move, and the next run tests the same range
again, with the new lines. Missed mutants open or update the issue *Mutation survivors on
main*, in the section `nightly` that each scheduled run replaces and a clean one removes. They
are fixed at once, in the next change, with no new issue (maintainer rule of 2026-12-20). Other
failures of the run (base, plan, tool, runner) open the issue *Nightly mutation testing report*.

By hand, the workflow takes `base` and `head` (a commit of `main`, verified; the base must be
before it). A catch-up proceeds in contiguous intervals within the budget: from the end of the
chain C to I1, then I1 to I2. Such a run has a section of its own in the survivors issue, never
clears the section `nightly`, and extends the chain only when it is contiguous with it. Prepare
release runs the nightly plan once more when a core line changed after the end of the chain
(releases.md).

Local runs write to `target/mutants/`, `target/mutants-slice/` and `target/mutants-diff/`. Every
CI path uses one reusable workflow, `.github/workflows/mutants-run.yml`: a plan job, the shards,
and a summary job that checks completeness and writes a table per module (caught, missed,
equivalent, unviable, timeout) and the mean time per mutant to the job summary. Each shard
uploads its `mutants.out` directory as an artifact (diffs and logs of every mutant).

## Test profile for mutants

Every mutant runs the whole test suite of the core, so the cost of one test run is paid once
per mutant. Several tests sweep the golden inputs: every golden file, or several files per
method with each field perturbed in turn (key order, two keys of a choice, declared reads,
actionable pointers, validation against computation). In normal CI they run in full. Under
mutation testing, `.cargo/mutants.toml` passes `--config env.FAIRMARK_TEST_PROFILE="mutants"`
to cargo, which sets the variable for the test processes, and those sweeps check a fixed sample
per method instead (`crates/fairmark-core/src/test_profile.rs`): two files of each method, spread
over its sorted list, or one file per method with fewer perturbed fields. The sample is
deterministic. The golden value checks, the property tests and every other test run unchanged.
Normal CI never sets the variable; any value other than `full` or `mutants` is refused.

Measured for issue #368 on the same commit, Linux with 2 cores, `--profile mutants`, and the
same 12 mutants of `error.rs` (all caught in both runs):

| Measure | Full profile | Mutants profile |
| --- | --- | --- |
| One test run of the core (`cargo test --lib --tests`) | 67 s | 27 s |
| Baseline test run of cargo-mutants | 62 s | 25 s |
| Mean time per mutant: build and test | 57 s: 10 s and 46 s | 23 s: 10 s and 13 s |
| The 12 mutants | 14 minutes | 6 minutes |

On GitHub-hosted `ubuntu-latest` (4 cores) the weekly run of 2026-11-22 took 47 to 48 s per
mutant in the full profile (14 to 15 s build, 32 to 33 s test). The summary of every run prints
the mean it measured ("Mean time per mutant").

The two slowest tests, `every_error_declares_the_fields_it_reads` and
`every_pointer_an_error_names_is_declared_and_actionable`, take 24 s each in the full profile
and 3.5 s and 5.9 s in the mutants profile (one core each); the unit tests of the core take
45 s and 10 s.

## Time budget and shards

`tests/mutants/budget.toml` holds the estimated time per mutant and the budget of each kind of
run. A run is split into shards so that each fits its budget:

- time per mutant = `seconds_per_mutant` × (100 + `headroom_percent`) / 100: the mean time
  raised by a margin for slow runners (below);
- mutants per shard = (`run_minutes` − `baseline_minutes`) × 60 / time per mutant, rounded
  down (computed in integers by `Budget.per_shard` of `scripts/mutants.py`, the one place);
- shards = mutants / mutants per shard, rounded up, at most `max_shards`. A pull request whose
  mutants need more shards of `run_minutes` takes shards of `long_run_minutes` instead; a run
  that still needs more than `max_shards` fails at the plan, before any runner time is spent: a
  pull request that changes too much is split. There is no budget decision per pull request.
  A weekly slice that grew is caught earlier, in the CI of the pull request that makes it grow
  (below), and split in `budget.toml`;
- cargo-mutants is stopped after the run minutes of the shard; the job limit adds
  `setup_minutes`, so a shard reports what it did not test normally; otherwise (runner lost,
  job time limit) the summary classifies it from the job.

| Run | Run minutes per shard | Mutants per shard | Maximum shards | Capacity | Job limit |
| --- | --- | --- | --- | --- | --- |
| Pull request (advisory), up to 72 mutants | 30 | 12 | 6 | 72 mutants | 40 minutes |
| Pull request (advisory), 73 to 162 mutants | 60 | 27 | 6 | 162 mutants | 70 minutes |
| Pull request (advisory), above 162 mutants | 60 | at most 27 | 6 | partial: the first 6 shards | 70 minutes |
| Nightly run of `main`, up to 192 mutants | 30 | 12 | 16 | 192 mutants | 40 minutes |
| Nightly run of `main`, 193 to 432 mutants | 60 | 27 | 16 | 432 mutants | 70 minutes |
| Weekly slice | 60 | 27 | 6 | 162 mutants | 70 minutes |

GitHub-hosted runners of a Free account run 20 Linux jobs at once, shared by every repository
of the account. The advisory run of a pull request must not take the runners that the gates of
pull requests need (amendment of 2026-12-21): it has at most 6 shards, so two pull requests at
once still leave 8 jobs for their gates. Above 162 mutants it splits the list into round-robin
shards of at most 27 mutants and runs the first 6: the plan prints "Partial run" with the
counts, the summary of the run adds "Coverage partial" with the number of mutants not tested
and a warning annotation, and the nightly run on `main` tests them. For example, pull request
#496 (232 mutants) would need 9 such shards: the advisory run tests 156 mutants in 6 and leaves
76 to the nightly run; #497 (179 mutants) would need 7, and the advisory run tests 154 and
leaves 25.

The nightly run keeps the full scaling up to 16 shards (4 jobs left for the others; more would
queue without adding throughput) and fails above 432 mutants; the plan prints the number of
shards and their length.

### Headroom for slow runners

A shard is filled to the mean time per mutant raised by `headroom_percent`, not to the mean.
GitHub-hosted runners differ in speed, and a shard filled to the mean overruns on a slow one.
On pull requests #496 and #497 (20 December 2026, 61 s and 62 s a mutant on average), shards
of 23 and 24 mutants were planned at 25 a shard; the shards that completed took 42 s to 67 s a
mutant, while 6 of the 18 shards ran on slow runners, at 75 s to 83 s a mutant with baselines
of 141 s to 164 s, reached the 30-minute budget and left 18 mutants untested. The per-shard
times were read from the job logs of the two runs (baseline, mutants tested, elapsed time).
Issue #504 then set `headroom_percent` to 35 and `baseline_minutes` to 3.

The nightly run 51314900802 (commit 4928376, 23 December 2026) tested 253 of its 256 mutants in
15 shards: the tests added by #516, #519 and #525 raised the mean time per mutant from about
54 s to 69 s (build 25 s, test 44 s). Shard 10 ran on a slow runner: a baseline of 186 s, then
14 of its 17 mutants in 1612 s, about 115 s a mutant, and it reached the 30-minute budget with 3
mutants untested. Issue #544 updated the budget to these times (maintainer decision of
2026-12-23: the budget follows the measured times, no test is weakened):

| Value | Issue #504 | Now (issue #544) | Why |
| --- | --- | --- | --- |
| `seconds_per_mutant` | 65 | 70 | Mean measured in run 51314900802: 69 s |
| `headroom_percent` | 35 | 75 | 70 s × 1.75 = 122.5 s, about 6 % above the slowest runner measured (115 s a mutant). 70 % (119 s) would fill a 30-minute shard with 13 mutants: 186 s + 13 × 115 s = 1681 s, less than 2 minutes before the stop |
| `baseline_minutes` | 3 | 4 | The slowest baseline measured is 186 s |
| Mutants per 30-minute shard | 18 | 12 | On the slowest runner measured: 186 s + 12 × 115 s = 1566 s of 1800 s |
| Mutants per 60-minute shard | 38 | 27 | On the slowest runner measured: 186 s + 27 × 115 s = 3291 s of 3600 s |
| Weekly `max_shards` | 4 | 6 | 4 shards of 27 would hold 108 mutants, less than the largest slices and parts (up to 147): 6 shards hold 162 with no slice redesigned |

The margin covers the spread of runners measured, not every outlier: a shard that still
reaches its budget fails with "Mutation coverage incomplete" and is re-run. When the summary of
runs shows the spread moving, update `seconds_per_mutant` or `headroom_percent` in a pull
request, with the measurements in `budget.toml`.

With `seconds_per_mutant` = 70, `headroom_percent` = 75, `baseline_minutes` = 4 and
`setup_minutes` = 10. The estimate of 65 s before issue #544
was measured on the pull request of SPEC-0015 in December 2026: about 61 s per mutant with every
outcome, the per-mutant test timeouts included (57 to 64 mutants tested in a shard of 60
minutes; 47.7 s over 706 mutants of an earlier run whose shards stopped before the slowest
mutants), and a baseline of 105 s on average (81 s to 144 s); the earlier estimate was 35 s (33 s
measured in November 2026), when one test run of the core took 25 s instead of 54 s to 98 s. The summary of
every run prints the mean time per mutant it measured: when it moves away from
`seconds_per_mutant`, update the estimate (and the slices if needed) in a pull request.

The weekly budget went from 45 to 60 minutes a shard with the estimate of 65 s: weekly runs are
scheduled on `main` only, and 60 minutes plus the setup stays far within the job limit of
GitHub-hosted runners.

## Weekly rotation

The weekly workflow tests one slice of the core. The slices are listed in
`tests/mutants/budget.toml`: groups of whole source files of the core, each sized to fit the
weekly budget (at most 6 shards of 27 mutants, 162 mutants). A group that exceeds it is
split into parts: with `parts = m`, part k tests the mutants k, k + m, k + 2m, ... of the list
of its slice, round-robin. The slice of a week is number w mod n, where w counts the ISO weeks
(Monday to Sunday, UTC) since Monday 5 January 1970 and n is the number of slices after the
parts are expanded. Stale equivalent entries are reported for the files of the slice when it
covers whole files, which is why parts are kept for the files that need them.

Measured with cargo-mutants 27.1.0 on 23 December 2026 (4,755 mutants), with the listing the plan
of the weekly run uses (`cargo mutants --list` with the files of the slice and, for a part,
`--shard k/m`); the rows of the ratios and of the loans, covenants and debt service were measured
again on 25 December 2026, after the exact ratios of SPEC-0007 (issue #552):

| Slice | Mutants | Parts | Mutants per part, at most | Shards |
| --- | --- | --- | --- | --- |
| reading | 613 | 5 | 123 | 5 |
| tvm | 219 | 2 | 110 | 5 |
| capital budgeting indicators | 124 | 1 | 124 | 5 |
| dates, frequency, rates and solver | 402 | 3 | 134 | 5 |
| wide arithmetic and present value | 633 | 5 | 127 | 5 |
| errors and diagnostics | 293 | 2 | 147 | 6 |
| error codes and number formats | 276 | 2 | 138 | 6 |
| numbers, explain, series and shared types | 120 | 1 | 120 | 5 |
| loans, covenants and debt service | 325 | 3 | 109 | 5 |
| ratios | 194 | 2 | 97 | 4 |
| dcf engine | 220 | 2 | 110 | 5 |
| cost of capital, free cash flows and DCF methods | 206 | 2 | 103 | 4 |
| income statement | 128 | 1 | 128 | 5 |
| balance sheet, reclassified form and schemas | 136 | 1 | 136 | 6 |
| statement input and ESMA view | 147 | 1 | 147 | 6 |
| statement validation and partial statements | 113 | 1 | 113 | 5 |
| statements, checks and methods | 180 | 2 | 90 | 4 |
| registry, goal seek and analysis pointers | 122 | 1 | 122 | 5 |
| terminal value | 244 | 2 | 122 | 5 |
| analyses | 126 | 1 | 126 | 5 |

**Cycle length: 40 weeks.** Every mutant of the core is tested once per cycle; at 162 mutants a week
the shortest possible cycle is 30 weeks. The rotation had 26 weeks before the headroom of issue #504
(at most 212 mutants a slice); raising the parts of the 16 slices that no longer fitted would have
given 39 weeks of half-filled parts, so a large file is grouped with related files and split into
parts. Every slice or part also stays at most at `fill_percent` (95) of the 162 mutants of a week,
153 mutants, so that a few lines added to one of its files do not fail `check-slices` in an
unrelated pull request: above 153 `check-slices` warns and the slice is rebalanced in the next
change of the rotation; it fails only above 162. Issue #544 kept the slices of issue #504 (at most
152 mutants a slice or part then) and raised the weekly shards from 4 to 6, so the slower time per
mutant needs no new regrouping. The capital budgeting indicators of SPEC-0016 and the ESMA view of
SPEC-0005 regrouped the DCF and statements slices on this rule (33 to 37 weeks); the changes between
years of SPEC-0005 split the statements, checks and methods slice into two parts, and the rounding
of every amount of SPEC-0009 Amendment A gave the loans slice a third part (39 weeks); the exact
ratios of SPEC-0007 (issue #552) gave the ratios slice a second part (40 weeks). `python
scripts/mutants.py slice` prints the slice of this week, `--date` or `--index` any other; a manual
run of the workflow takes the index as input.

### Checked in every pull request

`python scripts/mutants.py check-slices` fails when:

- a source file of the core is in no slice, or in more than one, so a new source file is added
  to a slice in the pull request that creates it;
- a slice, or a part, needs more weekly shards than `max_shards`. The message names the slice
  and the numbers, for example `slice 'error codes': 207 mutants need 8 shards of 27 (60
  minutes each at 70 s a mutant plus 75 %), more than the 6 of the weekly budget (162
  mutants)`: raise
  the parts of the slice or move a file to another slice in the same pull request.

It warns, without failing, when a slice or part holds more than `fill_percent` of the weekly
budget (`[weekly] fill_percent = 95`, 153 mutants): the slice still fits, but has little room to
grow, and is rebalanced in the next change of the rotation.

It counts the mutants live with `cargo mutants --list` (no build, about one second), the
listing the weekly plan uses: part k of m holds the positions p of the list of the slice with
p mod m = k − 1, so a slice that passes the check does not fail at the plan. Nothing is
committed, so parallel pull requests on the core never conflict on a file of counts.

| Where | cargo-mutants | Result |
| --- | --- | --- |
| CI, job *Quality · lint, types, typos, generated files*, every pull request | Installed, 27.1.0, as in the mutation workflows | Both checks; `--require-cargo-mutants` fails the job if the tool is missing |
| `just lint`, with cargo-mutants installed | The local version (the line reports it) | Both checks |
| `just lint`, without cargo-mutants | Not installed | One line says the capacity was not checked; the coverage of the slices is checked; exit 0 |

`--table` prints the mutants and shards of every slice, the table above; `--list FILE` reads a
listing instead of running cargo-mutants.

The weekly runner time is at most 6 shards of 70 minutes, 7 hours, against 16 shards of
90 minutes before the rotation (24 hours, and the run of 2026-11-22 still did not finish).

## Incomplete coverage fails explicitly

A run never ends with mutants silently untested. The plan job keeps the list of each shard.
A shard whose cargo-mutants stops at the time budget (or exits without an outcome for every
mutant) fails with **Mutation coverage incomplete** and lists, by name, the mutants it did not
test. That is the normal case; otherwise, when the shard left no result (runner lost, job
time limit), the summary classifies it from the job. The summary job compares the list of every
shard with its outcomes and classifies each shard:

| Result | Cause | What to do |
| --- | --- | --- |
| complete | Every mutant of the shard was tested | None |
| timeout: the time budget was reached | cargo-mutants was stopped at `run_minutes` (exit 124), or ended by SIGKILL (exit 137) once the budget was reached. For exit 137 the reason states the elapsed time that the shard step measured, and adds "it did not stop within 2 minutes of the budget" only when that time shows that `--kill-after` sent the signal | The estimate or the slice no longer fits: update `budget.toml` |
| killed | cargo-mutants ended by SIGKILL (exit 137) before the time budget, or without a measured time: the reason says which | Read the log of the shard |
| timeout: the job time limit was reached | The job reached `timeout-minutes` (`run_minutes` + `setup_minutes`): GitHub ends it as cancelled and writes "The job has exceeded the maximum execution time" in its annotations, not in its log; usually a setup longer than `setup_minutes` | Raise `setup_minutes` |
| infrastructure: the runner was lost | The log of the job holds "The runner has received a shutdown signal" or "lost communication with the server" | Re-run the failed jobs; no change to the code or the budget |
| tool failure | cargo-mutants exited with another status (usage error, failing baseline) | Read the log of the shard |
| cancelled | The run was cancelled (a newer push to the pull request) | None |

The summary reads the jobs of the run, and the logs and the annotations of the failed shards,
through the GitHub REST API with the `actions: read` permission.

## Configuration

- **Tool**: cargo-mutants **27.1.0**, pinned. CI installs it with `taiki-e/install-action`,
  which checks the SHA-256 of the release binary, and falls back to
  `cargo install --locked cargo-mutants@27.1.0` (crates.io, with the published lock file).
  Locally: `cargo install --locked cargo-mutants@27.1.0`. It is a development tool: it is not a
  dependency of any crate and never ships. Updates follow the
  [dependency policy](dependencies.md); a new version can generate different mutants, so the
  update pull request records the count of mutants per slice
  (`python scripts/mutants.py check-slices --table`) and adjusts the slices if `check-slices`
  asks for it.
- **`.cargo/mutants.toml`**: tests are `cargo test --package fairmark-core --lib --tests`
  (unit tests, property tests and every integration test, golden cases included; the single
  doctest, a usage example, is skipped because the golden cases cover the same path with
  independent expected values), in the mutants test profile (above). The test timeout is three
  times the baseline test time and never less than 60 seconds. Builds use the `mutants` profile
  (the test profile without debug information, defined in the workspace `Cargo.toml`).
- **No file of the core is excluded.** Every caller passes `--package fairmark-core`; the
  configuration has no `examine_globs`, because cargo-mutants adds them to the module filter of
  `just mutants <module>` instead of narrowing it.
- **Sharding**: round-robin (`--sharding round-robin`, `--no-shuffle`), with the number of
  shards from the plan (above). All shards of a run use the same arguments, as cargo-mutants
  requires.

## Triage rules

On a pull request, triage is part of the review round (`AGENTS.md`, Review standards). The pull
request is marked ready when its implementation is complete and `uv run just check` passes; the
mutation run and the review by tier then run at the same time. When the mutation run finishes
within the round, every missed mutant is a finding of that round, beside the review findings,
and all fixes go in one push. When it does not, the pull request is not held for it: the
nightly run on `main` reports the missed mutants in *Mutation survivors on main*, and they are
fixed at once, in the next change. A small pull request that changes the core follows the same
rule without a review subagent: the orchestrator triages.

Every missed mutant ends in exactly one of two ways:

1. **Killed by a new test.** Write the test that fails on the mutant and passes on the real
   code: a unit test, a property test, or a golden case with an expected value from an
   independent source (see [golden cases](../concepts/determinism.md#golden-cases) and
   `AGENTS.md`). A test whose expected value was copied from the engine's output does not
   count. Confirm with `uv run just mutants <module>` that the mutant is now caught.
2. **Recorded as equivalent.** If no observable result can change (for example a guard whose
   two branches return the same value at the boundary), add one entry to
   `tests/mutants/equivalent.toml`:

   ```toml
   [[equivalent]]
   file = "crates/fairmark-core/src/rates.rs"
   function = "inverse_pow"
   mutation = "replace match guard !g.is_zero() with true in inverse_pow"
   line = 137
   reason = "One line: why no input can produce a different output or error."
   reviewer = "github-login-of-the-maintainer"
   ```

   Every key is required. The mutation text and the line are copied exactly as cargo-mutants
   prints them, so an entry excludes one mutation and nothing else: matching is by exact text
   and line, never by pattern. `python scripts/mutants.py check-exclusions` (part of
   `just lint`) rejects an entry with a missing key, outside the core, whose mutation does not
   name its function (it ends with `in <function>`, or starts with `replace <function> ->` or
   `replace <function> with` when the whole body is replaced), or that repeats an earlier
   entry. When the code moves, the line is updated in the same pull request. The entry is
   approved by a maintainer in the pull request that adds it: `reviewer` is the GitHub login of
   that maintainer, one of the owners named in `.github/CODEOWNERS` (the one list of
   maintainers); a placeholder such as `pending` fails `check-exclusions`, so an entry cannot
   pass before its approval.

Not accepted: exclusions of whole files, functions or modules; `#[mutants::skip]` attributes
on financial code; raising the timeout to hide a timeout; deleting or weakening a test.
Text mutants are not excluded either: display and message text, explain labels and schema
generation reach results (the canonical text of a decimal, `explain.conventions`, error reports,
the published schemas), so a label that reads the wrong convention is an audit defect
(ADR 0021 D4). The schemas the engine builds are compared with the committed snapshots by
`cargo test` (`crates/fairmark-core/tests/schema_snapshots.rs`), which kills the mutants of the
schema generation.
A missed mutant is never "for later": on a pull request it is resolved in that pull request,
and the issue *Mutation survivors on main* is the triage list of the weekly runs, fixed before the
next release. The
missed mutants of the first baseline, with a provisional category each, are tracked in
`tests/mutants/triage.md` until they are resolved. Equivalent
mutants are still built and tested, so the weekly slice of their file (or a full local run) lists
the entries whose mutant is no longer missed (now caught, unviable or gone); remove them in the
next pull request on that module.

## Reading the results

`python scripts/mutants.py summary <dir> [<dir> ...]` prints the table per module for one or
more `mutants.out` directories (shards are merged) and the list of missed mutants with file,
line and function. `--gate` exits 1 when a missed mutant is not recorded as equivalent;
`--stale-in <files>` reports stale equivalent entries of those files. `--json <file>` also
writes the result of the run: slice index, label and files, commit, counts per outcome, the missed
mutants not recorded as equivalent, and whether coverage was complete; for a nightly run also
its kind and its base commit. The summary of a weekly or nightly run uploads it as the artifact
`mutants-result` (90 days, the longest retention of a public
repository). `coverage` (one shard) and `completeness` (a whole run) report the mutants a run did
not test.

After a weekly or nightly run on `main`, the issue *Mutation survivors on main* (label
`maintenance`, `python3 scripts/failure_issue.py survivors`) holds one section per weekly slice,
and one for the nightly run, whose latest run left missed mutants not recorded as equivalent or
did not test every mutant. A clean run removes its section, and the issue is closed when no
section is left. It is the tracking list for agents; `release.py ready` reads the results
themselves (releases.md, Readiness):

- every nightly run since the last tag succeeded, or a later clean run covers it (a base not
  newer and a head not older than its own);
- the clean nightly runs, and the final run of Prepare release (`--nightly-result`), cover every
  line of the core changed since the last tag: taken in order, a run extends the covered range
  when its base is in it, and a core change after the covered range fails the release;
- for every slice, the latest run on `main` since the last tag is complete and has no missed
  mutant that is not recorded as equivalent. The line reports how many runs and slices it read;
  no run since the tag fails. After a fix, re-run the slice by hand (workflow *Mutation
  testing*, input `slice`; the run is named `Mutation testing · slice N`): that run then decides.
  Results are attributed by their slice label. A run whose result artifact expired, was never
  written (runs before ADR 0021, a failed plan) or cannot be read is attributed with the rotation
  of `budget.toml` at the commit it tested (the index in its name, otherwise the slice of its
  week), so a change of the rotation after the tag does not move it; it fails the release until a
  newer run of that slice has a result. A slice that is no longer in the rotation is reported,
  never dropped: when its latest run is not clean, it fails until every slice that now covers its
  files (`files` in the result) has a newer clean run.

Every failure of these checks (an empty or malformed API answer, a corrupt archive, a missing
or malformed `result.json`, one larger than 1 MiB, a missing key, a bad date) is reported as a
failing check with its reason, and the other checks still print.

For each mutant, `mutants.out/diff/` holds the change and `mutants.out/log/` the build and
test output.

## Security

The workflows run with `contents: read`, use no secrets, do not persist credentials and pin
every action to a commit. The summary job also has `actions: read`, to read the jobs and logs
of its own run; the base job of the nightly run has `actions: read` to find the last successful
nightly run. The only write permission is `issues: write`, on the report jobs of the weekly and
nightly workflows on `main`: they open, update or close their failure issue after a scheduled
run and the *Mutation survivors on main* issue after every run on `main`, with the standard
library only and the result file of their own run. The gate job has no checkout: it reads one
value of the event in an inline script. A run that tests a head other than its own commit (a
nightly range by hand, the final run of Prepare release) checks out its own commit first, has
that code verify the head as an ancestor of `origin/main` (`scripts/mutants.py verify-head`,
failing closed), and only then checks the verified SHA out; no job of the mutation workflows
writes a cache, so such a run can poison none (CodeQL, cache poisoning). Keep "Require approval for fork pull request
workflows" enabled in the repository settings: the mutation job runs the tests of the pull
request. The pull-request job runs the tests of the pull request, as the
*Rust* job already does, with no more privileges than it.
