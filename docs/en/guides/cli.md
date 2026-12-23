# Command line

--8<-- "docs/_includes/development-version.md"

The `fairmark` binary reads JSON and writes JSON. Errors go to stderr as JSON with a
non-zero exit code.

## Install the command line

The command line is the Rust crate `fairmark-cli`, installed with Cargo (it needs a Rust
toolchain, see [rustup](https://rustup.rs/)):

```bash
cargo install fairmark-cli --version 0.1.0-alpha.2 --locked   # installs the `fairmark` binary
```

The Python package installs the library and the MCP server command, `fairmark-mcp`; it does
not install the `fairmark` command. Releases attach no prebuilt binaries of the command line,
so Cargo is the way to install it. To install the development version described on this site,
use `cargo install --git https://github.com/salvo8519/fairmark fairmark-cli --locked`.

## Commands

Exit codes:

| Code | Meaning |
| --- | --- |
| `0` | Success: the result was written to stdout, or the reader closed the pipe early |
| `1` | Error: the JSON report on stderr gives the code, the message, the pointer of the field to correct, the sub-kind, the fix and every input error found (see [the error report](../reference/errors.md#the-error-report)); `verify` also exits with `1` when the result does not match |
| `2` | Invalid command line (unknown subcommand or option); the message comes from the argument parser |

When the program reading the output stops early, as in `fairmark methods | head -1`,
`fairmark` stops writing and exits with `0` and nothing on stderr. The reader chose to stop,
so this is not an error, and `set -o pipefail` scripts are not failed by it. This differs from
C tools such as `cat`, which are ended by the `SIGPIPE` signal and report `141` in the shell.

```bash
fairmark methods                                   # list methods, with version and status
fairmark schema dcf.fcff                           # JSON Schema of the inputs
fairmark schema dcf.fcff --output                  # JSON Schema of the result value
fairmark schema dcf.fcff --envelope                # JSON Schema of the whole result,
                                                   # with the error report ($defs)
fairmark run dcf.fcff --input company.json         # full result: value, explain, meta
fairmark run dcf.fcff --input company.json --value-only
cat company.json | fairmark run dcf.fcff           # stdin works too
fairmark run dcf.fcff --input company.json --number-format it   # "1.000,5" is 1000.5
fairmark verify result.json --input company.json   # reproduce and compare
fairmark codes                                     # catalogue of error and warning codes
fairmark codes --warnings                          # warning codes only (--errors: errors only)
fairmark codes FM-E004                             # one entry
```

`fairmark codes` prints the [code catalogue](../reference/errors.md#the-code-catalogue): for
each code its meaning, the `reason` values it can carry, the fix, the methods that can emit it
and the engine version that introduced it. An unknown code exits with `1` and error `FM-E028`,
whose `expected` lists every known code; a code of the other kind, such as
`fairmark codes --errors FM-W001`, exits with `1` and `FM-E001` `conflict`.

`--number-format it` reads the decimal strings of the input in the Italian format (see
[number formats](../reference/number-formats.md)); without it they are read in the standard
format. `fairmark verify` takes no option: it reads the input again in the format the saved
result records in `meta.number_format`, so a result computed with `--number-format it` is
verified with `it`. A result of envelope version 1 records no format and is read in the
standard format. The decimals of the saved value are compared in their
[canonical text](../concepts/audit-trail.md#one-text-for-a-decimal): a result saved with
trailing zeros, as 0.1.0-alpha.1 wrote them, verifies when its numbers are the same; a label
or an id is compared as it is saved.

### Verifying a saved result

`fairmark verify` prints one JSON report, on stdout when the result verifies (exit `0`) and on
stderr when it does not (exit `1`). The report compares and explains; it computes no financial
value itself (SPEC-0008 R31):

| Field | Content |
| --- | --- |
| `verified` | `true` when `same_input_hash` and `same_value` are both true |
| `same_input_hash`, `same_value` | Whether `meta.input_hash` and `value` equal those of a new run (decimals in canonical text) |
| `engine_version` | The engine version that ran the new run |
| `stored`, `current` | `{engine_version, method_version, envelope_version}` of the saved result and of the new run; `null` where the saved result records none |
| `method_version_differs`, `envelope_version_differs` | Whether the saved result was produced with another method version or envelope version |
| `value_differences` | `{leaves_compared, leaves_equal, different, only_stored, only_current}`: the leaves of `value` present on both sides, how many of them are equal, and the JSON pointers of the leaves that differ, that only the saved result has or that only the new run has; each list holds at most 50 pointers (`lists_truncated` says when more exist) |
| `explanation` | Why the result verifies or not, in plain words, with the versions and the first pointers that differ |
| `how_to_verify` | What to do next, or `null` when the result verifies with the same method and envelope versions |
| `release` | The `meta.engine_version` of the saved result when it is a release version (`MAJOR.MINOR.PATCH`, with an optional `-alpha`, `-beta` or `-rc` and its number), otherwise `null` |
| `install` | `{cargo, pip}`, the commands that install that release, when `how_to_verify` proposes them; otherwise `null` |

`how_to_verify` follows these rules, in this order:

- The result verifies and its method and envelope versions are the current ones: `null`, even
  when only the engine version differs.
- The saved result has no `meta.engine_version`: the report says that this field would be
  needed to name the release, and proposes to keep the full `meta` that `fairmark run` writes
  with every result saved.
- Its `meta.engine_version` is not a release version: no release is named and no command is
  proposed (`release` and `install` are `null`); the text is never copied into a command.
- The method or envelope version differs, or the engine version differs from the current one:
  the report names the release that produced the result and how to install it, in
  `how_to_verify` and in `install`: `cargo install fairmark-cli --version <version> --locked`
  for this command line, or `pip install fairmark==<version>` for the Python SDK (the version in
  Python's spelling, as `scripts/version.py` writes it: `0.1.0a2` for `0.1.0-alpha.2`, `1.0.0rc0`
  for `1.0.0-rc`), then run the method on the same input with that release. A result saved by a
  development build (an unreleased commit) records the last release before it, which may not run
  the stored method version (for example `0.1.0-alpha.2` with a method version published after
  it): reproduce such a result from the source commit that produced it. The engine cannot tell
  which method versions a release runs: that list is in the schema history, which `fairmark
  verify` does not read.
- Otherwise the versions are all the same, and a mismatch means that the input given is not the
  one of the saved result, or that the saved result was edited after it was produced:
  `how_to_verify` asks to check the file given with `--input`. A saved result without
  `meta.input_hash` is said not to record it.

For example, a result of `analysis.sensitivity` version 3 with a failed cell, verified with an
engine that runs version 4, reports `method_version_differs` `true`, the stored and current
versions, the leaves of the recorded error that differ (`/cells/0/4/error/message` in
`different`, `/cells/0/4/error/pointer` in `only_current`), and the commands that install the
release that produced it.

Example input:

```json
{
  "stages": [
    {"periods": 5, "projection": "given",
     "flows": ["1200000", "1350000", "1500000", "1600000", "1700000"]}
  ],
  "cash_flow_terms": "nominal",
  "discount_rate_terms": "nominal",
  "wacc": "0.095",
  "timing": "mid_period",
  "terminal_discount_time": "horizon",
  "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}},
  "net_financial_position": {"gross_debt": "3100000", "cash": "0"}
}
```

## Schemas of results

`fairmark schema <method> --output` prints the JSON Schema of the result `value` as the engine
writes it: every decimal is a string matching `^-?\d+(\.\d+)?$`, a field that may be absent is
not `required`, and a field that may be `null` says so. `--envelope` prints the schema of the
whole result, with `explain` and `meta`. The output schema of each method version is kept in
`schemas/<method>/v<N>.output.json`; a breaking change to it is a new method version (see
[method versions](../project/releases.md#method-versions)). A value added to an output
enumeration is not breaking: a client accepts enumeration values it does not know.

The input schema (`fairmark schema <method>`) marks every decimal field that holds a currency
amount with `x-fairmark-unit: "amount"`, admits `null` for every field that is not required and
states each documented default in the `default` keyword. Error and warning codes in the
envelope schema have the pattern `^FM-E[0-9]{3}$` or `^FM-W[0-9]{3}$` and the annotation
`x-fairmark-codes`, which names the [code catalogue](../reference/errors.md#the-code-catalogue).

A field that holds the input or the output of another method, such as `solved_input` and
`inner_value` of `analysis.goal_seek`, carries `x-fairmark-input-of` or
`x-fairmark-output-of`: an RFC 6901 pointer to that method's id, relative to the object that
holds the field (`/inner_method/id` for goal seek, whose `inner_method` is in the same object).
Its schema is that method's input or output schema.
