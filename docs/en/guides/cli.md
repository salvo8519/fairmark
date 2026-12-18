# Command line

--8<-- "docs/_includes/development-version.md"

The `fairmark` binary reads JSON and writes JSON. Errors go to stderr as JSON with a
non-zero exit code.

## Install the command line

The command line is the Rust crate `fairmark-cli`, installed with Cargo (it needs a Rust
toolchain, see [rustup](https://rustup.rs/)):

```bash
cargo install fairmark-cli --version 0.1.0-alpha.1 --locked   # installs the `fairmark` binary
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

From the next release, `fairmark codes` prints the [code catalogue](../reference/errors.md#the-code-catalogue): for
each code its meaning, the `reason` values it can carry, the fix, the methods that can emit it
and the engine version that introduced it. An unknown code exits with `1` and error `FM-E028`,
whose `expected` lists every known code; a code of the other kind, such as
`fairmark codes --errors FM-W001`, exits with `1` and `FM-E001` `conflict`.

From the next release, `--number-format it` reads the decimal strings of the input in the Italian format (see
[number formats](../reference/number-formats.md)); without it they are read in the standard
format. `fairmark verify` takes no option: it reads the input again in the format the saved
result records in `meta.number_format`, so a result computed with `--number-format it` is
verified with `it`. A result of envelope version 1 records no format and is read in the
standard format. The decimals of the saved value are compared in their
[canonical text](../concepts/audit-trail.md#one-text-for-a-decimal): a result saved with
trailing zeros, as 0.1.0-alpha.1 wrote them, verifies when its numbers are the same; a label
or an id is compared as it is saved.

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
