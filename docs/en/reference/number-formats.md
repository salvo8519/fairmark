# Number formats

Fairmark reads every decimal of an input as a string in one number format, so that a value is
never interpreted by guesswork. The format is a run option, `number_format`, declared by the
caller; it is not a field of any method schema. Two formats exist today: `standard`, the
default, and `it`, the Italian format. Results are always written in the standard format.

| Format | Decimal separator | Thousands separator | Examples | Pattern of a decimal string |
| --- | --- | --- | --- | --- |
| `standard` | point | none | `"1000.5"`, `"-0.095"`, `"1e-3"` | `^-?\d+(\.\d+)?([eE][+-]?\d+)?$` |
| `it` | comma | point, in groups of three | `"1.000,5"`, `"-0,095"`, `"12.500"`, `"1000"` | `^-?([1-9]\d{0,2}(\.\d{3})+|\d+)(,\d+)?$` |

## Why declare a format

An agent that copies figures from an Italian document, a balance sheet or a business plan, finds
`12.500` for twelve thousand five hundred and `0,10` for one tenth. Read in the standard format,
`"12.500"` would be twelve and a half. Instead of guessing, Fairmark asks the caller to declare
the format once per run:

- under `standard`, `"12.500"` is read as written (12.5); on an amount field the result carries
  warning `FM-W018` with the Italian reading (12500), and a string with a decimal comma or
  several points (`"1.000,5"`) is refused with `FM-E001` `type`, whose fix gives the value
  rewritten in the standard format (`write 1000.5 for 1.000,5`);
- under `it`, `"12.500"` is 12500 and `"1.000,5"` is 1000.5, read without warning. A string
  outside the Italian grammar (`"1,000.5"`, `"0.095"`, `"1e-3"`) is refused with `FM-E001`
  `type` at its pointer; `expected` states the Italian form and the fix rewrites the value
  (`write 0,095 for 0.095`).

The rule of the engine is "refuse, warn or accept" (ADR 0014 G7.1): a string that is certainly
wrong in the declared format is refused with a fix, a valid but ambiguous one is accepted with a
warning, and a string that is certainly right is accepted silently.

## What the format changes

- **Only decimal strings.** JSON numbers are read the same under both formats; dates, integers
  such as a number of periods, and enumerations are not decimals.
- **Every decimal string of the input**, including the `base_input` of an analysis.
- **Not the result.** The values read are the same: `"1.000,5"` under `it` and `"1000.5"` under
  `standard` give the same result and the same `meta.input_hash`. Results are written in the
  standard format; to feed a result back as an input, use `standard`.
- **The audit trail.** Under `it` the result lists the convention "numbers read in the Italian
  format (number_format it)" in `explain.conventions`. Rounding on reading (`FM-W001`) applies to
  the value read, as under `standard`.
- **An unknown format** (for example `fr`) is refused with `FM-E001` `enum`, with no pointer and
  `expected` `["standard", "it"]`. The format is not part of any method schema, so a further
  format is a new value of the option and changes no method schema.

## Declaring the format on each channel

| Channel | How the format is declared |
| --- | --- |
| Command line | `fairmark run <method> --number-format it` |
| Python | `fairmark.run(method, inputs, number_format="it")`, `fairmark.run_json(...)` and every method helper |
| Function calling | when the tools are built, for example `fairmark.tools.anthropic(number_format="it")`, and the same keyword for every provider builder and for LangChain |
| MCP server | at start, `--number-format it`, in its stdio and HTTP modes |

For function calling and MCP the format is fixed when the tools are configured, never chosen by
the model per call: the schema the model sees declares the pattern of that format in every
decimal field and states the format in the descriptions, and every call is read in that format.
The portable tool profile, which carries no patterns, states the format in the tool and field
descriptions only.

Known gap: `fairmark verify` does not take the format, and a result records it only in
`explain.conventions`, so a result computed with `it` cannot be verified; verify results
computed in the standard format.
