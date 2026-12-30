# Function calling

--8<-- "docs/_includes/development-version.md"

Fairmark generates tool definitions for any LLM that supports function calling. They are
built from the engine's JSON Schemas, so they always match the implementation.

| Provider | Definitions | Format |
| --- | --- | --- |
| Anthropic Messages API | `fm.tools.anthropic()` | `name`, `description`, `input_schema` |
| OpenAI and OpenAI-compatible Chat Completions | `fm.tools.openai(portable=False)` | `{"type": "function", "function": {...}}` |
| OpenAI Responses API | `fm.tools.openai_responses()` | `{"type": "function", "name": ..., "parameters": ...}` |
| Google Gemini | `fm.tools.gemini()` | `name`, `description`, `parametersJsonSchema` |
| By provider name | `fm.tools.for_provider("ollama")` | the right format for that provider |
| Anything else | `fm.tools.definitions(portable=False)` | `name`, `description`, `parameters` (JSON Schema) |

Every function above also takes two keyword options, both off by default:
`compact=True` (smaller schemas, see [Compact profile](#compact-profile)) and
`areas=[...]` (only some tools, see [Tool subsets by area](#tool-subsets-by-area)).

Supported providers and complete examples: [LLM providers](providers.md).

## Executing calls

```python
result = fm.tools.dispatch(name, arguments)   # arguments: dict or JSON string
```

`dispatch` never raises on bad input. It returns `{"error": <report>}`, which you send back
to the model as the tool result so it can fix its parameters. The report
([error codes](../reference/errors.md#the-error-report)) names the argument to correct by its
JSON pointer (`pointer`), the sub-kind (`reason`, for example `missing`, `unknown_field`,
`enum` or `sign`), the accepted values (`expected`) and the fix (`fix`), and lists every
input error found in `errors`, so the model corrects them all in one round.

Arguments given as JSON text go to the engine unchanged: the engine alone reads the JSON, so
text that is not well formed, a key written twice or arguments that are not one object come
back with the engine's own report, the same as from the CLI. A Python mapping, or an object
with `keys()` and `[]` such as `sqlite3.Row`, is read as an object; any other value (a list of
pairs, `None`) is not turned into one: the engine refuses it in the same way, and a value with
no JSON form (`d.items()`, a `set`) is refused with `FM-E001` `type` at its pointer. The MCP
server takes the text of the arguments from each request and gives it to `dispatch`, so it
behaves as the CLI (see [MCP server](mcp.md#what-the-client-gets)). The test suite checks on
every change that the core, the SDK and `dispatch` give the same result or error report for
every golden case and a seeded set of malformed inputs, the MCP server for every one of them
through stdio and both entries of Streamable HTTP, and the CLI for a seeded sample.

```python
fm.tools.dispatch("fairmark_tvm_npv", '[["rate", "0.1"]]')["error"]["message"]
# 'invalid input: an array is given where an object is expected; give the fields by name'
```

For example, with two errors:

```python
out = fm.tools.dispatch("fairmark_loans_instalment",
                        {"principal": "0", "number_of_instalments": 0,
                         "timing": "ordinary", "periodic_rate": "0.01"})
[e["pointer"] for e in out["error"]["errors"]]   # ['/principal', '/number_of_instalments']
```

Every definition list ends with the tool `fairmark_codes`, whatever `areas` selects. It is
not a method: it returns the [code catalogue](../reference/errors.md#the-code-catalogue), the
same as `fm.codes()`, so a model can look up the meaning and the fix of any `code` it receives,
in an error report or in `diagnostics.warnings`. Both arguments are optional: `kind`
(`error` or `warning`) and `code` (for example `FM-E004`). The engine reads them, so a wrong
argument comes back as an error report like that of a method (see
[the code catalogue](../reference/errors.md#the-code-catalogue)). `fm.tools.method_id` does not
map it, because it names no method.

In Python, `fm.FairmarkError` carries the same fields as attributes: `err.pointer`,
`err.pointers`, `err.reason`, `err.expected`, `err.fix`, `err.missing_any_of` and
`err.errors`.

## Reading results

Clients ignore fields they do not know; a new field is an additive change. A result can gain a field within a method version, in `value` or in the
envelope; read the fields you need and pass over the rest (see
[method versions](../project/releases.md#method-versions)).

## Preview methods

Every method has a status, `available` or `preview`, reported by `fm.methods()`
(see [method status](../project/releases.md#method-status)). The definition of a preview
method has "(preview)" after its title and the sentence `fm.tools.PREVIEW_NOTE` ("Status:
preview. ...") in its description, so the model knows before it calls the tool and can tell
the user. The definitions carry no extra key, so every provider accepts them.

```python
[m["id"] for m in fm.methods() if m["status"] == "preview"]
```

## Tool names

Method `dcf.fcff` becomes tool `fairmark_dcf_fcff`. Use `fm.tools.method_id(name)` to map back.

## Schemas the model sees

Schemas are inlined (no `$ref`) for compatibility across providers. Decimal fields are
declared as strings with the number grammar of ADR 0014 G7 (`pattern`
`^-?\d+(\.\d+)?([eE][+-]?\d+)?$`), and the examples write them as strings; descriptions state
units explicitly ("decimal fraction, 0.09 = 9%"),
which is what makes models extract rates correctly. The portable variant (`portable=True`,
used for Gemini and local open-weight runtimes) declares decimals as strings, turns optional
values (`X or null`) into plain `X` (an optional field is simply not required), and removes
`pattern` and `additionalProperties`. Dates are ISO 8601 strings (`"2026-06-30"`) in both
variants. The default variant keeps the annotation `x-fairmark-unit: "amount"` of the input
schema on every amount field, so a client can tell amounts from rates; the portable variant
removes it with `pattern`, and the field description states the unit.

Every `type` keyword names one type, in both variants and in the MCP server. A value that may
be null is written `{"anyOf": [{"type": "string", ...}, {"type": "null"}]}`, not
`{"type": ["string", "null"]}`: both are valid JSON Schema and accept the same inputs, but
clients that map tool schemas onto a single-type dialect may reject a list of types or drop
its constraints. The registry schemas in `schemas/` keep the spelling the engine generates;
only the tool definitions built from them are rewritten. CI checks the MCP server with the MCP
Inspector, which reports no portability problem.

Send decimals as strings. The engine also accepts JSON numbers, but most client libraries read
a JSON number in tool arguments as a binary float, which keeps about 17 significant digits:
the digits beyond are lost before Fairmark sees the value, and no warning can recover them.
`fm.tools.dispatch` reads arguments given as JSON text exactly; the MCP server gives it the
text of the arguments as the client sent them (see [the MCP server](mcp.md)). Given a dict
already parsed by the client library (LangChain, for example), it passes to the engine the pointer of every
value that arrived as a Python float, and the engine reports each as warning `FM-W017` in
`diagnostics.warnings`; the envelope is the engine's, unchanged. The SDK reports a float in the
same way, through the same function, so a value gives the same warnings on every Python channel
(see [warning codes](../reference/warnings.md#floats-on-every-python-channel-fm-w017)). A
string with more digits than a decimal holds is rounded and reported (see the
[errors reference](../reference/errors.md), number grammar).

## Enum values and their meaning

Many fields take one of a fixed set of values, each with a meaning: the statutory codes of
`statements.reorganise` (`A1`, `B6`, `B7`, ...), `period_0` and `period_1` in
`series.project`, the amortisation types of `loans.amortisation_schedule`. The engine
documents each value separately; the tool definition turns the list into a plain `enum` and
adds the meaning of every value to the description of the field, so nothing is lost:

```text
`french` (constant instalment), `fixed_amortisation_schedule` (constant principal
portion) or `bullet` (principal repaid at t = n: with the last instalment in arrears, in
the maturity row in advance). Values: `french` (Constant instalment (French amortisation,
"ammortamento alla francese")); `fixed_amortisation_schedule` (Constant principal portion
("ammortamento all'italiana")); `bullet` (Interest only; the full principal is repaid at
t = n: with the last instalment in arrears, in the maturity row in advance).
```

## Examples

Every definition carries input examples, taken from the golden cases of the method:

- the minimal example: a small, typical input;
- where useful, a maximal example: an input that shows most of the optional fields.

In the default definitions they are in the JSON Schema `examples` keyword of the parameters
(`[minimal, maximal]`). In the portable variant, where some providers reject keywords they do
not know, they are written in the description instead ("Minimal input example: {...}"), with
every decimal written as a string, as the portable schema requires.
`fm.tools.examples("dcf.fcff")` returns them as data.

Which golden case provides each example is set in one small file per method,
`tests/tool_examples/<method>.yaml`; `python scripts/tool_examples.py` copies the inputs into
`python/fairmark/tool_examples/<method>.json` (generated, never edited by hand, part of
`just generate`). The test suite checks that every example validates against the method's
schema and runs through the engine without error.

## Compact profile

`compact=True` produces smaller definitions for clients with a limited context. It removes
only annotations, never a validation keyword, so it accepts exactly the same inputs as the
definition without `compact`, and it keeps the meaning of every enum value:

- a description of 40 characters or more, or a list of enum values, already given earlier in
  the same tool is given once: later occurrences of the same field carry no description;
- `"default": null` is removed (absent and null mean the same);
- non-standard `format` values (`uint32`) are removed; `minimum` still applies;
- in the portable variant, the decimal hint repeated on every amount is stated once in the
  tool description, where that is shorter;
- only the minimal example is kept.

The decimal `pattern` stays on every amount, so an amount with thousands separators
(`"1,200"`) or a percent sign (`"5%"`) is refused before the call, as the engine would refuse
it.

The saving is largest for the largest methods: about a sixth for `statements.reorganise` and
a tenth for `dcf.fcff`, a third and a fifth in the portable variant; small methods change
little. Most of a large schema is documentation that is not repeated, and the compact profile
keeps it.

## Tool subsets by area

A client that needs only some methods can ask for the tools of some areas. The area is the
part of the method id before the dot:

```python
fm.tools.areas()                                   # ["analysis", "coc", "dates", "dcf", ...]
fm.tools.definitions(areas=["dcf", "tvm"])         # only dcf.* and tvm.* tools
fm.tools.for_provider("ollama", compact=True, areas=["ratios"])
```

An empty selection or an unknown area raises `ValueError` with the list of known areas.
`dispatch` still executes every tool: a subset reduces what the model sees, not what Fairmark
can run.

## Numbers in the Italian format

Every builder takes `number_format` (`"standard"`, the default, or `"it"`). With `"it"` each
decimal field of the schemas declares the Italian pattern, and the tool and field descriptions
state the format; the portable profile, which carries no pattern, states it in the descriptions
only. The calls must then be read in the same format: pass the same `number_format` to
`dispatch`, or build everything from one `toolset`, which binds the builders and `dispatch` to
the format so that they cannot differ:

```python
italian = fm.tools.toolset(number_format="it")
tools = italian.anthropic()                           # schemas with the Italian pattern
result = italian.dispatch(name, arguments)            # "1.000,5" is read as 1000.5
```

The model never chooses the format: no tool has a `number_format` argument. Under `"it"` the
tools carry no input examples, which are written in the standard format; the tool description
gives examples in the Italian format and states that the numbers in the field descriptions are
written in the standard format. An unknown format raises the engine's `FM-E001` report. See
[number formats](../reference/number-formats.md).
