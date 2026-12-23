# Releases and versions

Fairmark has one version, `[workspace.package] version` in `Cargo.toml`, shared by the Rust
crates and the Python package. Versions follow Semantic Versioning.

## Policy

| Version | When |
| --- | --- |
| `0.1.0-alpha.N`, `-beta.N`, `-rc.N` | Whenever there is something worth trying; open work is reported, not required |
| `0.1.0` | Milestones M0 to M3 complete: the first public release (gate of M3) |
| `0.2.0`, `0.3.0` | M4 and M5 complete |
| `1.0.0` | M6 complete: corporate valuation with a stable API and a published deprecation policy |
| `2.0.0` | M7 complete: the real estate module, on the same contract |
| Patch `X.Y.Z+1` | Fixes between minor releases |

Each milestone in `roadmap/roadmap.yaml` names the release that ships it, and the
[roadmap](roadmap.md) shows it. Before 1.0.0 a minor version may change an input or output
contract; every such change is a new method version with its own schema files, so earlier
contracts stay documented.

## Method versions

Each method has its own version, a positive integer independent of the release version
(ADR 0009). It is bumped, and never reused, on:

- a **numerical change**: the same input gives a different value;
- a **breaking input change**: a field removed or renamed, a new required field, a changed
  type or constraint, a value removed from an enumeration;
- a **breaking output change** (ADR 0014 G8): an output field removed, renamed or retyped, a
  field that becomes nullable, or a field that was always present and may now be absent.

A new optional input field, a new output field and a value added to an enumeration, of an
input or of an output, are additive: they keep the method version; removing a value from an
enumeration is breaking. Clients therefore accept output enumeration values they do not know
(maintainer decision of 2026-11-09, recorded in ADR 0014 G8). Clients ignore fields they do not know; a new field is an additive change. A client
reads the fields it needs and passes over the rest, in `value`, `explain`, `diagnostics` and
`meta` alike, so a release that adds a field does not break it. Every version keeps two schema snapshots,
`schemas/<method>/v<N>.json` (input) and `schemas/<method>/v<N>.output.json` (output, the
`value` of the result), recorded with their hashes in the history of the method,
`schemas/<method>/history.json` (ADR 0020). Snapshots of earlier versions are never rewritten;
`scripts/schema_snapshots.py` enforces both rules in CI, for inputs and outputs alike. Versions
released before output snapshots existed have only the input snapshot.

The schema history of every method, the envelope and the catalogue of codes, assembled in one
file, is published as `schema-history.json`: on the documentation site, at
`https://salvo8519.github.io/fairmark/schema-history.json`, and as a file of each GitHub
Release from the release after 0.1.0-alpha.2, covered by its `SHA256SUMS`. Its format is the
format of the `schemas/index.json` that `main` committed until ADR 0020 (`format: 1`). A
client that read `schemas/index.json` from `main` reads `schema-history.json` instead; the
tags `v0.1.0-alpha.1` and `v0.1.0-alpha.2` keep their `schemas/index.json`.

The two copies differ in what they describe. The file of a GitHub Release is the published
history of that release: every version in it carries the release that introduced it, and the
release fails if one is still `unreleased`. The copy on the site follows `main`, rebuilt at
every deployment: it also lists the versions merged since the last release, as `unreleased`.
A client that needs only what was released reads the file of the release it uses.

The method version is reported everywhere a client can read it: `meta.method_version` of every
result (`Result.method_version` in Python), the `version` field of `fm.methods()` and
`fairmark methods`, and `fairmark/method_version` in the `_meta` of each MCP tool, beside
`fairmark/status`. The envelope around `value` (`explain`, `meta`) follows its own version, not
the method version (ADR 0014 G4). A client-side version pin, which would refuse to run a method
whose version differs from the one the client expects, is not decided yet (ADR 0014, "Not
decided here").

## Method status

Every method has one of two statuses. The engine registry holds it (ADR 0012) and reports it
to every adapter: `fm.methods()` and `fairmark methods` return a `status` field, the MCP server
puts it in each tool's `_meta` (`fairmark/status`), and the description of every MCP and
function-calling tool of a preview method says "Status: preview". The methods index, the
methods reference and the README tables are generated from the same field.

| Status | Meaning |
| --- | --- |
| `available` | The method meets the promotion rule below. |
| `preview` | The method is implemented, tested against golden cases and documented, but has not met the promotion rule. Results are deterministic and traced in `explain`, but they have not been independently verified: agents tell their users when a result comes from a preview method. |

Both statuses follow the same versioning rules ([method versions](#method-versions)): any
numerical change, or breaking input or output change, is a new method version with its own
schemas. A new method is preview until it is
promoted.

### Promotion rule

A method may be available only when all of the following hold:

1. its spec (`specs/NNNN-*/spec.md`) is approved: the Status row starts with `Approved` or
   `Implementing`;
2. the spec has no unchecked item (`- [ ]`, with any bullet: `-`, `*`, `+` or a number;
   fenced code blocks are ignored): every open question is resolved and every acceptance
   criterion with a checkbox is ticked;
3. the spec names the method id;
4. the method has golden cases, and every one names its independent source (`source`);
5. the independent numerical audit is recorded as a ticked task in the spec's `tasks.md`
   whose text names the role literally, `numerical-auditor`;
6. the code review is recorded as a ticked task in the spec's `tasks.md` whose text names the
   role literally, `code-reviewer`.

### Promotion, checked

- `specs/method-evidence.yaml` lists, for each spec (a quoted four-digit key such as
  `"0002"`), the methods it covers and the ids (`T<n>`) of the `tasks.md` tasks that record
  the audit and the review. Each id must be defined exactly once. The checker rejects an
  unknown key or a malformed value, so a typo cannot pass as missing evidence.
- Promotion is one line in the `AVAILABLE` list of `crates/fairmark-core/src/registry.rs`;
  the maintainer approves it in the pull request.
- `python scripts/method_status.py check` (CI and `just check`) fails when an available method
  does not meet every condition. `python scripts/method_status.py report` prints the evidence
  of every method and the preview methods that are eligible for promotion.
- Methods that were available before this rule was introduced and do not yet meet it are
  listed under `legacy:` in the evidence file and reported on every run. The list may only
  shrink: it must stay within the set frozen in the checker (`FROZEN_AT_149`), and the check
  fails when one of them meets the rule (remove it from the list) or becomes preview. The list
  has been empty since the maintainer decision of 2026-11-08, and `release.py ready` fails
  while it is not.
- Results carry the status too: `meta.method_status` in every result, and
  `meta.evaluated_method_status` in the result of an analysis method, which also states
  "Evaluated method <id> is preview" in `explain.conventions` when the method it evaluates is
  preview.
- The evidence file, the checker and the specs' `tasks.md` files are owned by the maintainer
  (`.github/CODEOWNERS`).
- A defect found in an available method is fixed in a new method version; the maintainer may
  also move the method back to preview by removing its line.

## Readiness, checked

`python scripts/release.py ready <version>` decides whether a version can be released:

- the version is valid and newer than the last tag;
- every milestone whose release is not later than the version is complete in the roadmap (a
  pre-release lists the open tasks instead);
- there are release notes to publish in `changes/`;
- the roadmap, the translations (documentation pages and release note fragments, never
  skipped for `translation-pending`), the schema snapshots and the version files are current;
- every available method meets the promotion rule and none is available on legacy grounds
  (see [Method status](#method-status));
- no code of the [code catalogue](../reference/errors.md#the-code-catalogue) is added in a
  later version than the one released: when a code is planned for a milestone release and ships
  earlier, its `added_in` is set to the version that ships it;
- `main` is green, no open pull request carries `numerical-change`, and the roadmap agrees with
  GitHub;
- the full OS matrix of CI is green on the release commit: every Python test job on Linux,
  Windows and macOS (the job names are read from `ci.yml`) succeeded in a run on that commit.
  Linux and Windows come from the CI run of its push; macOS comes from the run of Prepare
  release, which tests the commit on `macos-15` before this check, or from a CI run started by
  hand (Run workflow) on that commit. Runs of pull requests do not count: they test a merge
  commit. When GitHub cancels a macOS job of Prepare release for lack of a runner, the check
  fails and names it: re-run the failed jobs of that run, which repeats the check. Ordinary pull requests run the Python tests on Linux only (ADR 0021, amendment of
  2026-12-21); Windows runs after every merge on `main` and on the release pull request; macOS
  runs on the release pull request, in Prepare release and on demand, never after a merge
  (amendment of 2026-12-22: GitHub often had no macOS runner free and cancelled the job, which
  turned `main` red with no failing test). Prepare release opens the release pull request from
  `release/v<version>`, the branch prefix on which the Windows and macOS jobs run
  (`RELEASE_BRANCH_PREFIX` of `scripts/release.py`; a test checks that the workflow and the job
  conditions agree);
- the counted Python test jobs ran the full adapter matrix: every golden case and every corpus
  input of `python/tests/test_adapter_consistency.py` through each MCP transport. The Python test
  steps (`.github/actions/python-tests`) set `FAIRMARK_FULL_ADAPTER_MATRIX=1` in every run but an
  ordinary pull request, so pushes to `main`, runs by hand, Prepare release and release pull
  requests take it. An ordinary pull request, to keep the gate under 10 minutes, sends every
  input through stdio and, through each HTTP entry, every golden case (so every error code
  expected by a golden case crosses each entry) and, for every method, one malformed input and
  one fixed text of the corpus, chosen with a fixed seed printed in the test output (maintainer
  decision of 2026-12-23; ADR 0022, clarification of the same date). The error codes no golden
  case expects (FM-E005, FM-E006, FM-E007, FM-E012, FM-E016, FM-E028, FM-E029) do not cross the
  MCP transports in that module: their own tests cover them. The check reads the line of the
  action and fails when it changes or when a counted run is a pull request;
- mutation testing since the last tag is clean (ADR 0021 and its amendment of 2026-12-21).
  Mutation testing of a pull request is advisory; the release gate is blocking:
  - every nightly run of `main` since the last tag succeeded, or a later clean run covers it (a
    base not newer and a head not older than its own);
  - clean nightly runs cover every line of `crates/fairmark-core/src` changed since the last
    tag: a run extends the covered range when its base is in it (`covered_to` of
    `scripts/mutation_results.py`, the same function the nightly run uses for its base), and a
    core change after the covered range fails the release. A result is read from the newest
    artifact of its run. Prepare release starts a final run, with
    the plan of the nightly run, when a core line changed after the head of the last successful
    nightly run, and passes its result with `--nightly-result`. A clean run whose result expired
    is not counted: run the workflow *Mutation testing nightly* by hand with `base` set to the
    last tag;
  - for every slice of the weekly rotation, the latest run on `main` since the last tag tested
    every mutant and left no missed mutant that is not recorded as equivalent (the artifact
    `mutants-result` of each run, kept 90 days). The line reports how many runs and slices it
    read; no run since the tag fails. A slice that fails is fixed in a pull request and re-run
    by hand (workflow *Mutation testing*, input `slice`); that run then decides. A run whose
    result expired, was never written or cannot be read fails until a newer run of its slice has
    one; a slice no longer in the rotation is reported, never dropped. The survivors are
    tracked as they appear in the issue *Mutation survivors on main*
    ([Mutation testing](mutation-testing.md#reading-the-results)). Any failure to read these
    results is a failing check with its reason; the other checks still print.

  `--offline` skips these checks with the other online checks; the Prepare release workflow
  runs online.

## What users read between releases

`RELEASE_NOTES.md`, `RELEASE_NOTES.it.md` and `CHANGELOG.md` are written in the repository at
release time. The documentation site renders them at every build, with the changes not yet
released on top: the release notes from the fragments in `changes/` (towncrier, draft), the
changelog from the commits since the last tag (git-cliff). Every user-facing pull request adds
its fragment (CI checks it), so the site is current after each merge.

The release notes exist in every language declared in `i18n/<lang>.towncrier.toml` (ADR 0011;
Italian today). Each English fragment `changes/<issue>.<type>.md` has a translation with the
same name in `changes/<lang>/`, written in the same pull request (`changes/README.md`).
`scripts/i18n.py check` pairs them by name: a missing or orphan translation fails the Docs
workflow unless the pull request is labelled `translation-pending`, and always fails
`release.py ready`. A pending translation can therefore be merged but not released. The
Italian site renders `RELEASE_NOTES.it.md` with its own draft on top, titled and worded from
`release_notes` in `i18n/it.yaml`; the changelog stays in English. The Italian notes start with
the first release after 0.1.0-alpha.1; earlier versions are described in English only.

## Steps

1. The maintainer decides to release and starts the release preparation, in one of two ways:
   - on GitHub, the **Prepare release** workflow (Actions, Run workflow, on `main`), with the
     version and, optionally, the issue of the release task;
   - locally, an agent runs the `release` skill.

   Both start with `release.py ready` and stop if it fails; the workflow writes the report in
   the job summary.
2. Both open a `chore(release)` pull request from the branch `release/vX.Y.Z`: version bump,
   release notes for analysts in every language (`RELEASE_NOTES.md` from `changes/`,
   `RELEASE_NOTES.<lang>.md` from `changes/<lang>/`, one `towncrier build --config` per
   language) and the technical changelog (`CHANGELOG.md`). The maintainer reviews every text in
   it: the English notes are the text of the GitHub Release, which links each translation at
   the tag (`scripts/release_notes.py`).
   The release pull request also runs the Windows and macOS tests (ordinary pull requests run
   Linux only); the maintainer merges it only when they are green. The Windows jobs are required
   checks, skipped as successful on ordinary pull requests and blocking on the release pull
   request. The macOS jobs are not required checks (their names come from the matrix): check
   them in the pull request before merging. When GitHub has no macOS runner free and cancels
   them, re-run the failed jobs; a defect, not a missing runner, is fixed before the release.
3. The maintainer merges it and creates the tag `vX.Y.Z` on the merge commit, with the
   maintainer's own credentials. Agents and workflows never create, move or delete a release
   tag, and never merge the release pull request.
4. The tag starts the **Release** workflow (see [The Release workflow](#the-release-workflow)).
   It builds and tests every package, then waits for the maintainer's approval of the `pypi`
   environment, attests the provenance of the files and publishes to PyPI, waits for the
   approval of the `crates-io` environment, publishes to crates.io and creates the GitHub
   Release with the release notes. Before approving each environment, the maintainer checks
   on the run page that the commit of the run is the merge commit of the release pull request
   on `main`.
5. The maintainer checks the result: the workflow is green, PyPI lists one wheel per platform
   and the sdist, crates.io lists `fairmark-core` and `fairmark-cli`, and
   `pip install fairmark==<version>` works in a new environment. The pages of the new version
   on PyPI and crates.io show the banner and the diagrams
   ([the README of the package pages](#the-readme-of-the-package-pages)). The provenance of a
   downloaded file is checked with:

   ```bash
   gh attestation verify <file> --repo salvo8519/fairmark \
     --signer-workflow salvo8519/fairmark/.github/workflows/release.yml \
     --source-ref refs/tags/vX.Y.Z \
     --deny-self-hosted-runners
   ```

### The README of the package pages

PyPI and crates.io show `packaging/package-readme.md`, not `README.md`. The file is generated
from `README.md` by `scripts/package_readme.py` and never edited by hand: the banner and the
two diagrams become PNG images, and every relative link becomes an absolute URL, to the
documentation site or to GitHub at the release tag. `just check` fails when the file is stale,
and `scripts/version.py bump` rewrites it, because the URLs carry the version.

- The images and the GitHub links resolve only once the tag `vX.Y.Z` exists: in the release
  pull request, before the tag, a preview of the file shows broken images. The release
  workflow reaches PyPI and crates.io only after the tag, so the published pages are complete.
- A published page cannot be changed: PyPI and crates.io keep the README uploaded with each
  version. A correction to the page shows from the next release.
- After publishing, the maintainer opens the page of the new version on PyPI and the pages of
  both crates on crates.io and checks that the banner and the diagrams are shown and that the
  links open (step 5).
- When a diagram of `README.md` is added or edited, `package_readme.py` stops until its image
  is redrawn: `python scripts/package_readme.py render` (it needs the Mermaid command line,
  `mmdc`, and `rsvg-convert`) writes the images in `docs/_shared/assets/`.

### Setting up the Prepare release workflow

- In the repository settings (Actions, General, Workflow permissions), allow GitHub Actions
  to create pull requests.
- A pull request opened with the default workflow token does not start the pull request
  workflows; its body says so, and closing and reopening it starts them. To have the checks
  start on their own, set up the project's GitHub App (below). The workflow then creates a
  token limited to contents and pull requests write, after every build step, and the token is
  revoked at the end of the job.

The documentation site is republished at every merge on `main`; the **Docs** workflow can also
be run by hand on `main` to republish it without a commit.

### The project's GitHub App

One GitHub App acts for the automation that must start checks: the release pull request
(`prepare-release.yml`) and the update of pull requests behind `main` (`test-health.yml`).
Its private key never reaches a branch: it is a secret of an environment that only `main` can
use. A repository secret would not do: GitHub gives repository secrets to the workflows of pull
requests opened from branches of this repository, and those run as the branch wrote them.

The branch rule of the environment is only as strong as the protection of `main`: `main`
accepts changes only through a pull request (the ruleset "Protect main"), and the App is never
in the bypass list of that ruleset. Otherwise its token, which can write contents, could push
to `main` directly.

1. **Create the environment first.** Repository settings, Environments, `fairmark-app` (New
   environment, or open it if it already exists: GitHub creates an environment without any
   rule the first time a job names it, and `prepare-release.yml` always does):
   - Deployment branches and tags: Selected branches and tags, with the branch rule `main`
     only;
   - no required reviewers: the update job runs on a schedule;
   - "Allow administrators to bypass configured protection rules": off.

   Set the branch rule before storing any secret in the environment.
2. **Create the App.** Settings of the owner account, Developer settings, GitHub Apps, New:
   - webhook: off;
   - repository permissions: Contents read and write, Pull requests read and write, Checks
     read; nothing else, in particular not Workflows;
   - where it can be installed: only this account.

   Generate a private key (a `.pem` file is downloaded; `.gitignore` excludes `*.pem`, but
   keep it outside the working copy) and install the App on this repository only.
3. **Store the App.** The App id is not a secret: store it as the repository variable
   `FAIRMARK_APP_ID` (Secrets and variables, Actions, Variables). A job reads its `if:` before
   it enters its environment, so an environment variable would leave the update job skipped.
   Store the whole content of the `.pem` file as the secret `FAIRMARK_APP_PRIVATE_KEY` of the
   environment `fairmark-app` (Environments, `fairmark-app`, Environment secrets), never as a
   repository secret. Then delete the `.pem` file from the computer.
4. **Remove older copies.** Delete the repository secret `RELEASE_APP_PRIVATE_KEY` and the
   repository variable `RELEASE_APP_ID` if they exist.
5. **Rotation.** Generate a new private key in the App settings, replace the environment
   secret, then delete the old key in the App settings. Do it once a year. If the key may have
   been exposed, do it at once and review the App's recent activity in the audit log of the
   repository (Settings, Audit log, filter by the App).

Until the App is set up, the update job of `test-health.yml` is skipped and the release pull
request is opened with the workflow's own token, which is why that job keeps `contents: write`
and `pull-requests: write` on it.

Without the Workflows permission, GitHub refuses to update a pull request when `main` changed
a file in `.github/workflows/` since the branch was created. The refusal is logged, the other
pull requests are updated, and the job fails so the report issue says so: update that branch
by hand. Granting Workflows write would let the App change the workflows themselves, so it is
not granted.

### Secret scanning

Repository settings, Advanced Security: turn on secret scanning and push protection (free for
public repositories). Push protection rejects a push that contains a known kind of credential
before it reaches GitHub. `.gitignore` excludes `.env` files, which often hold credentials.

## The Release workflow

`.github/workflows/release.yml` runs on a tag `v*` (the release) and by hand with Run workflow
(the dry run). The tag is `v` followed by the version in `Cargo.toml`; the first job fails when
they differ (`scripts/version.py check`) or when the tagged commit is not on `main`. That last
check only guards against mistakes, such as a tag on the wrong commit: it is not a security
control. The controls are the protected tags and the maintainer's check of the run's commit
before approving each environment.

### What is built

The Python package is an `abi3` wheel: one wheel per platform serves Python 3.12 and every
later version (tag `cp312-abi3`). Each wheel is built on a runner of its own architecture.

| Platform | Wheel tag | Runner |
| --- | --- | --- |
| Linux x86_64, glibc | `manylinux_2_17_x86_64` (manylinux2014) | `ubuntu-latest` |
| Linux arm64, glibc | `manylinux_2_17_aarch64` (manylinux2014) | `ubuntu-24.04-arm` |
| Linux x86_64, musl (Alpine) | `musllinux_1_2_x86_64` | `ubuntu-latest` |
| Linux arm64, musl (Alpine) | `musllinux_1_2_aarch64` | `ubuntu-24.04-arm` |
| macOS Intel | `macosx_*_x86_64` | `macos-15-intel` |
| macOS Apple silicon | `macosx_*_arm64` | `macos-15` |
| Windows x86_64 | `win_amd64` | `windows-latest` |

The source distribution (sdist) serves every other platform; installing it needs a Rust
toolchain.

The Linux wheels are built in containers, and the musllinux wheels are tested in containers.
Each image is pinned by digest, not by tag, so that a tag moved upstream cannot change what
builds or tests a release. The pinned reference is the `FROM` line of one file per image in
`packaging/release-images/`; the workflow reads it with `.github/release/pinned-image.sh`, which
fails when the line is not pinned by digest. Dependabot updates the digests weekly
([dependency policy](dependencies.md#container-images-are-pinned-to-digests)).

| Image | Used for | Pinned |
| --- | --- | --- |
| `quay.io/pypa/manylinux2014_x86_64:latest` | Build, Linux x86_64 glibc | Manifest of `linux/amd64` |
| `quay.io/pypa/manylinux2014_aarch64:latest` | Build, Linux arm64 glibc | Manifest of `linux/arm64` |
| `ghcr.io/rust-cross/rust-musl-cross:x86_64-musl` | Build, Linux x86_64 musl | Multi-platform index |
| `ghcr.io/rust-cross/rust-musl-cross:aarch64-musl` | Build, Linux arm64 musl | Multi-platform index, includes `linux/arm64` |
| `python:3.12-alpine`, `python:3.15-alpine` | Smoke test of the musllinux wheels | Multi-platform index |

On crates.io the workflow publishes `fairmark-core` (the engine) and `fairmark-cli` (the
`fairmark` binary), in that order, with `cargo publish --workspace`. `fairmark-py` has
`publish = false`: it is the Python extension and reaches users only inside the wheels.

### What is checked before anything is published

- **Smoke test of every wheel.** Each wheel is uploaded as soon as it is built, before any
  test code runs. Then, on its own runner, it is installed in a new environment with Python
  3.12 and Python 3.15, the oldest and newest versions that CI tests, and
  `scripts/smoke_wheel.py` runs every golden case through it. The script also checks that the
  package is imported from the environment, not from the checkout, and that its version is the
  one in `Cargo.toml`. musllinux wheels are tested on Alpine Linux in a container that sees the
  files read-only. PyYAML, the only other package installed, comes from
  `.github/release/smoke-requirements.txt` with `--require-hashes`.
- **The sdist** is built from source in a new environment and passes the same smoke test. Its
  build backend, maturin, comes from `.github/release/build-requirements.txt` with
  `--require-hashes`.
- **maturin version**: the packages are built with the maturin locked in `uv.lock`; the first
  job fails when the workflow or the requirements file names another version.
- **Completeness**: exactly one wheel per platform above and one sdist, all of this version,
  and `twine check --strict` on their metadata. This job writes `SHA256SUMS` and uploads the
  files with it as one artifact, `release-dist`; every publishing job downloads that artifact
  and runs `sha256sum -c SHA256SUMS` first.
- **Crates**: `cargo publish --dry-run --workspace` packages both crates and builds them as
  crates.io would.

### What is published, in order

1. **Build provenance and PyPI**, in one job in the `pypi` environment: a signed SLSA
   provenance attestation of every wheel and of the sdist, stored in the repository (artifact
   attestations), then the upload with trusted publishing. PyPI accepts a short-lived token
   issued for this workflow and the `pypi` environment; no PyPI token is stored in the
   repository. The upload also carries a PEP 740 attestation of every file.
2. **crates.io**, with trusted publishing in the same way, in the `crates-io` environment.
   crates.io cannot withdraw a version: this step runs only after everything above. The
   crates are packaged and verified with `cargo publish --dry-run` without any token; the
   upload then runs with `--no-verify`, so no build runs while a token is available.
3. **The GitHub Release**, created with `gh release create --verify-tag`, with the release
   notes, every file and `SHA256SUMS`; a tag with a hyphen (`-alpha.N`, `-beta.N`, `-rc.N`)
   makes a pre-release.

Every job that can request an OIDC token runs in an environment that requires the
maintainer's approval. Permissions, job by job (the workflow default is `contents: read`):

| Job | Permissions |
| --- | --- |
| Publish to PyPI | `id-token: write` (Sigstore signature and PyPI token), `attestations: write`, `artifact-metadata: write` (attestation and its record of the attested files) |
| Publish to crates.io | `id-token: write` (crates.io token) |
| GitHub Release | `contents: write` |
| Every other job | `contents: read` |

Builds use no cache.

### Dry run

Actions, **Release**, Run workflow, on `main` or on a branch: the same builds, smoke tests,
completeness check and `cargo publish --dry-run`, and nothing else. The publishing jobs run
only when the event is a tag push, so a manual run skips them even when it is started from a
tag; it uses no environment and asks for no approval. Run it before the first release and after
any change to the build.

### If a publishing job fails

Re-run the failed jobs from the run page. PyPI refuses a file that it already has and
crates.io refuses a version that it already has: when a job failed after part of its upload,
check what was published before re-running. A version is never published twice; a defect in a
published version is fixed by the next version.

On the first release, if `fairmark-core` reached crates.io and `fairmark-cli` did not, a re-run
fails because the bootstrap token is no longer accepted once `fairmark-core` exists. The
maintainer then publishes `fairmark-cli` from the tag with `cargo publish -p fairmark-cli` and
the same scoped token, and continues with step 5 of the setup below.

### One-time setup for publishing

These steps are done once, by the maintainer, before the first release. The workflow needs no
other secret.

1. **GitHub environments.** In the repository settings, Environments, create `pypi` and
   `crates-io`. For each:
   - Required reviewers: the maintainer (each release then waits for an approval);
   - "Allow administrators to bypass configured protection rules": off;
   - Deployment branches and tags: Selected branches and tags, with the tag rule `v*`.
2. **Protected tags (required).** In the repository settings, Rules, Rulesets, add a tag
   ruleset, Active, targeting the tags `v*`, with the rules "Restrict creations", "Restrict
   updates" and "Restrict deletions". In the bypass list add only the Repository admin role;
   no GitHub App, team or other role. The environments trust a tag `v*`: this ruleset decides
   who can create one.
3. **PyPI.** With two-factor authentication on the PyPI account, open Your account,
   Publishing, and add a pending publisher of type GitHub:
   - PyPI project name: `fairmark`;
   - Owner: `salvo8519`; Repository name: `fairmark`;
   - Workflow name: `release.yml`; Environment name: `pypi`.

   A pending publisher does not reserve the name: if someone else registers `fairmark` first,
   it is invalidated. The first release creates the project and turns the pending publisher
   into a normal one.
4. **crates.io, first release.** The crates.io account needs a verified email address to
   publish (Account Settings). crates.io accepts trusted publishing only for a crate that
   already exists, so the first upload uses an API token:
   - on crates.io, Account Settings, API Tokens, create a token with the scopes `publish-new`
     and `publish-update`, limited to the crates `fairmark-core` and `fairmark-cli`, with the
     shortest expiry that covers the release (for example 7 days);
   - store it as the secret `CARGO_REGISTRY_TOKEN` of the `crates-io` environment
     (Environments, `crates-io`, Environment secrets), never as a repository secret.

   The job accepts the secret only while `fairmark-core` does not exist on crates.io: it asks
   the crates.io API first. Once the crate exists, a remaining secret makes the job fail with
   "delete CARGO_REGISTRY_TOKEN and use trusted publishing"; without the secret, the job uses
   trusted publishing.
5. **crates.io, after the first release.** For each crate, `fairmark-core` and
   `fairmark-cli`: Settings, Trusted Publishing, Add, GitHub, with owner `salvo8519`,
   repository `fairmark`, workflow filename `release.yml` and environment `crates-io`, and tick
   "Require trusted publishing for all new versions", so that crates.io refuses any upload made
   with a token. Then delete the `CARGO_REGISTRY_TOKEN` environment secret and revoke the token on
   crates.io.
6. **Dry run.** Run the Release workflow by hand on `main` and check that it is green.
