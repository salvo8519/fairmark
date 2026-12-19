---
name: fairmark
description: Deterministic valuation (NPV, IRR, DCF and more) with an audit trail. Use whenever a task needs a valuation figure, discounting, IRR, enterprise or equity value: Fairmark computes, not the model.
---

# Fairmark valuation skill

You are working with a deterministic valuation engine. **Never compute valuation numbers
yourself** — not even "quickly" or "approximately". Extract the inputs, call Fairmark, then
report its results.

## Interfaces

Use the first interface that is available to you; all three run the same engine.

- **Fairmark MCP tools** (the Claude Code plugin, the Claude Desktop extension or any MCP
  client): one tool per method, named `fairmark_<area>_<method>` (for example
  `fairmark_tvm_npv`; your client may add a prefix to the name). Each tool carries the input
  schema of its method, and the description of a preview method says "(preview)".
- **Python** (`pip install "fairmark==0.1.0a2"`, the release this skill installs):
  `import fairmark as fm`, then `fm.methods()`, `fm.input_schema(method)` and
  `fm.run(method, inputs)` (its `to_json()` gives the whole result).
- **Command line** (the `fairmark` binary, installed with `cargo install fairmark-cli`; the
  Python package does not provide it): `fairmark methods`, `fairmark schema <method>` and
  `fairmark run <method> --input inputs.json`.

If none is available and you can run Python, install the package with
`pip install "fairmark==0.1.0a2"`. Install without asking only in a sandboxed code execution
environment; on the user's own computer, ask before installing anything. If you cannot install
it, tell the user how to install Fairmark (see
https://salvo8519.github.io/fairmark/getting-started/installation/) instead of computing the
numbers yourself.

## Workflow

1. **Find the right method**: the list of Fairmark tools, `fm.methods()` or
   `fairmark methods`. Each method has a `status`: `available`, or `preview` (not yet
   independently verified). You may use a preview method, but tell the user that the result
   comes from a preview method.
2. **Read its input schema**: the schema of the tool, `fm.input_schema(method)` or
   `fairmark schema <method>`. Every field is documented.
3. **Extract inputs** from the documents or the user's request. Rates are decimal fractions
   (9% → `"0.09"`). Write amounts as strings to keep them exact. If an input is missing or
   ambiguous, ask the user — never invent it.
4. **Run**: call the tool with the inputs, or run `fm.run(method, inputs)`, or write the
   inputs to a JSON file and run `fairmark run <method> --input inputs.json > result.json`.
5. **Report**:
   - quote values exactly as returned (round only for display, and say so);
   - cite the relevant `explain.steps` and every item in `explain.conventions`;
   - read `diagnostics`, not the text of the conventions: tell the user every entry of
     `diagnostics.warnings` (its code `FM-Wnnn` and message), every output in
     `diagnostics.not_computed` with its `reason_code` (for `missing_input`, ask for one set of
     `missing_any_of`; for `choice_required`, ask the user to choose among `permitted`), and the
     `diagnostics.checks` that are `not_checked`; each list is always present, `[]` when empty;
   - state the inputs you used and where each one came from;
   - include `meta.input_hash` and engine version for reproducibility.

## Dates and projected values

- **Build periods with `dates.schedule`, never by hand**: give the start date, the number of
  periods and the period length, as `frequency` (`monthly`, `bimonthly`, `quarterly`,
  `four_monthly`, `semi_annual`, `annual`) or, for a tenor without a name (18 months, 24
  months), as `period_months`. Read every end date as **exclusive**: a period runs from its
  start date up to, but not including, its end date, which is the first day of the next
  period. Never count an end date twice and never add or subtract a day yourself.
- **Build a row of values with `series.project`**, never by multiplying yourself: give the
  base value, `base_period` (`period_0` when the base is the year before the first period,
  `period_1` when it is the first period itself; ask the user if unclear) and, when the periods
  are not one year long, `growth_basis` (`annual_compound` or `annual_simple` for an annual
  growth rate, `per_period` for a rate per period). With a `schedule` timeline and a `timing`,
  pass `dated_values` unchanged as the `cash_flows` of `tvm.xnpv` or `tvm.xirr`.

## Calculations, not advice

Fairmark is a calculation tool: it computes, the user decides. Present every result as the
calculation of the method, conventions and inputs you used, never as investment, financial,
accounting, tax or legal advice, and never as a recommendation to buy, sell, lend or invest.
Say that the user should verify the inputs and the `explain` before relying on the result.
Every decision taken with the results belongs to the user (see
https://salvo8519.github.io/fairmark/disclaimer/).

## Errors

Errors come back as `{"error": {"code": "FM-E00x", "message": ..., "pointer": ..., "reason":
..., "expected": [...], "fix": ..., "errors": [...]}}` (see
https://salvo8519.github.io/fairmark/reference/errors/).
In Python the same report is raised as `fairmark.FairmarkError`, in its `report` attribute.
`pointer` is the JSON pointer of the field to correct, from the root of the input you sent
(inside an analysis, under `/base_input`); `expected` gives the accepted values or form; `fix`
says how to correct it. `errors` lists every input error found: correct every entry before you
retry, not only the first. For `FM-E027`, give every input of one of the sets in
`missing_any_of`. Do not work around an error by computing manually. To learn what a code means, error or
warning, read https://salvo8519.github.io/fairmark/reference/errors/ or
https://salvo8519.github.io/fairmark/reference/warnings/. Releases from 0.1.0a2 on also carry
the code catalogue: when your client lists the tool `fairmark_codes`, call it with the code;
otherwise use `fairmark://codes/<code>` over MCP, `fm.codes(code=...)` in Python (check
`hasattr(fm, "codes")` first) or `fairmark codes <code>` on the command line, where they
exist.

## Checks before you answer

- Is the terminal value weight (`terminal_value_weight`) high (> 0.75)? Point it out.
- Do the conventions (end vs mid period) match what the user expects? Say which was used.
- Is net debt signed correctly (negative = net cash)?
