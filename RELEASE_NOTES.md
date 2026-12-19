# Release notes

What changes for users in each version of Fairmark, in plain language. The technical history
of every change is in the [changelog](https://salvo8519.github.io/fairmark/project/changelog/).
On the documentation site, the first section lists the changes not yet released.

<!-- release notes start -->

## Fairmark 0.1.0-alpha.2 — 2026-12-18

The second alpha release. Present values, discount factors, annuities and future values are
now exact to their formula, which moves the last decimal places of some results and gives the
methods concerned a new version. Financial statements are read as a filing prints them, numbers
can be written in the Italian format, every error and warning code is explained by a catalogue
in the engine, and Fairmark can be added to Claude as a skill and to Claude Code as a plugin,
or packaged as an extension for Claude Desktop.

An alpha release is installed only when asked for by version:

```bash
pip install "fairmark==0.1.0a2"                                  # Python
pip install "fairmark[mcp]==0.1.0a2"                             # with the MCP server
cargo install fairmark-cli --version 0.1.0-alpha.2 --locked      # command line
```

### Action required

- When a secondary figure is too large for a decimal to hold, about 7.9 × 10^28, the other results are now returned and that figure is left empty (`null`) instead of the whole calculation failing: the future value of a long annuity, a discount factor of a present value, of a dated flow or of a DCF period, and the growth over one year of a rate converted to the same compounding. The result lists each empty figure, says why, and names the inputs to change; a tool that reads these figures must accept an empty value. See the [migration page](https://salvo8519.github.io/fairmark/reference/migration/). ([#189](https://github.com/salvo8519/fairmark/issues/189))
- Financial statements now take the years in the order a filing prints them, current year first included, as long as each year carries its balance sheet date; the result lists them oldest first and says where each came from. An adjustment is now written once per year with that year's date, a total can be written as one number, the unit of the amounts (units, thousands or millions) can be stated, and a reclassified balance sheet can include its current and non-current amounts. These changes, the reading of empty fields and of numbers, and the list of codes give most methods a new version in one step: no result changes, and one [migration page](https://salvo8519.github.io/fairmark/reference/migration/) lists what to update. ([#263](https://github.com/salvo8519/fairmark/issues/263))

### Changes to results

- Every present value, discount factor, annuity and future value is now computed exactly from its formula and rounded once, so it no longer loses digits at long horizons, at negative rates, with a rate close to the growth of an annuity, or with dates that fall between whole periods. The numbers change only in their last decimal places, towards the exact value; a value that was exact stays the same. The methods that discount or compound move to a new version: `tvm.npv` 4, `tvm.present_value` 3, `tvm.xnpv` 3, `tvm.irr` 5, `tvm.xirr` 4, `tvm.mirr` 3, `tvm.annuity` 3, `tvm.future_value` 3, `tv.limited_horizon` 3, `tv.compare` 4, `dcf.fcff` 5, `dcf.fcfe` 3, `ratios.debt_service` 5, `loans.instalment` 3, `loans.amortisation_schedule` 3, `loans.number_of_instalments` 3, `rates.convert` 3 and `series.project` 3; each methodology page states what precision it promises. A year fraction under Actual/Actual (ISDA) that spans several years is now also rounded once, as one exact value, instead of adding two rounded pieces: it can move by one unit in its last digit, so `dates.year_fraction` and `dates.schedule` move to version 2. A rate converted to a compounding whose periods each hold a whole number of the original periods (monthly to quarterly or to annual, bimonthly to four-monthly), and the periodic rate of a loan in that case, are now also computed exactly and rounded once: they can move by one unit in their last digit. ([#217](https://github.com/salvo8519/fairmark/issues/217))

### New

- The release notes are now also published in Italian: on the Italian documentation site, with the changes not yet released on top, and with every release, as current as the English ones. Each change described in them is written in both languages. ([#163](https://github.com/salvo8519/fairmark/issues/163))
- Fairmark can be packaged as an extension for Claude Desktop, installed from a single file without editing a configuration file: Claude then computes valuations with the Fairmark engine on your own computer, and Fairmark sends no financial data anywhere. The extension works with this release; for now the file is built from the repository, is not attached to releases, and has not yet been tested in a real Claude Desktop installation. See the Claude Desktop extension guide. ([#229](https://github.com/salvo8519/fairmark/issues/229))
- Fairmark can now be added to Claude as a skill and to Claude Code as a plugin. The skill teaches Claude how to use Fairmark: choose the method, extract the inputs, let the engine compute and report the result with its audit trail, never computing figures itself. With the skill on Claude, the figures you give are processed in Claude's code execution environment, not on your computer. The Claude Code plugin adds the skill together with the local Fairmark server, so calculations run on your own computer, and everyone with the same plugin version installs the same software. Both work with this release; for now the skill file is built from the repository and has not yet been tested in Claude. See the guide to the skill for Claude and the plugin for Claude Code. ([#230](https://github.com/salvo8519/fairmark/issues/230))
- Numbers copied from Italian documents can now be read as they are written: declare the Italian number format (`--number-format it` on the command line, `number_format="it"` in Python, or when the agent tools and the MCP server are set up) and `1.000,5` is read as one thousand and a half, `12.500` as twelve thousand five hundred. The result is the same as with the numbers written in the standard format, and the result states the format used. Without the declaration nothing changes: a number with a decimal comma is refused with the correct writing, and an amount like `12.500` carries a warning. ([#266](https://github.com/salvo8519/fairmark/issues/266))
- Every error and warning code now has one entry in a catalogue that the engine itself provides:
  what the code means, how to fix it, which methods can raise it and since which version. Analysts
  read it with `fairmark codes`, Python users with `fairmark.codes()`, and AI agents with the tool
  `fairmark_codes` or the MCP resources `fairmark://codes`, so an agent can explain and correct
  any code it receives without leaving Fairmark. ([#352](https://github.com/salvo8519/fairmark/issues/352))

### Improved

- When a result or a rate is too large or too small for a decimal to hold, the error message now names the input to change, the other inputs that set the size, the limit, and how to fix it, in the methods of present values, annuities, DCF, debt service, loans, rate conversion and series. A loan whose rate is so close to −100% that the instalment cannot be held is refused with that message, never with an instalment of 0. ([#189](https://github.com/salvo8519/fairmark/issues/189))
- A field left empty (`null`) now counts as not given: an optional assumption takes its documented default, stated in the result, and a required one is reported as missing, so tools that write `null` for blanks no longer fail. An amount written like `12.500` is still read as twelve and a half, but the result now warns that in the Italian format it would mean twelve thousand five hundred, and a number written with a decimal comma such as `1.000,5` is refused with a clear correction. From Python, every value passed as a binary float is now flagged, so an analyst knows which inputs could not be checked to the last digit. ([#266](https://github.com/salvo8519/fairmark/issues/266))
- Every number in a result is now written in one way: without trailing zeros, without a decimal point when it is whole, and with zero written `0`. The same amount used to appear as `906.25` or `906.250000` depending on the last operation that produced it; the figures themselves do not change, to the last digit. Two results can now be compared as text, and an amount rounded to the cent reads `100.5`: showing two decimals is left to the tool that presents the report. Results saved earlier still pass `fairmark verify`, which compares numbers written in this one way; anyone who compares saved results as plain text saves them again once. When a message repeats a value exactly as it was sent (the warning for a number with too many digits, the correction of a number that was refused), that value now stands between double quotes, so it cannot be mistaken for a figure the engine computed. ([#475](https://github.com/salvo8519/fairmark/issues/475))

### Fixed

- A rate just inside its allowed range is no longer refused: a monthly rate a hair above −1,200% was rejected as if it were below the bound, and the internal rate of return of dated flows with monthly or quarterly compounding can now be a rate below −100% when that is the answer. A result that fits is now returned even when an intermediate calculation does not, for example the future value of a very small payment over thousands of periods, and a far-away flow discounted with continuous compounding is worth 0 instead of stopping the calculation. A loan rate or a projected growth so close to zero that its value per period is below the decimal precision is still computed as 0, and the audit trail now says so. With a rate per period given directly, `loans.instalment` and the `french` schedule of `loans.amortisation_schedule` now state in the audit trail that the annuity factor is computed exactly and rounded once, as they already did with an annual rate. ([#217](https://github.com/salvo8519/fairmark/issues/217))
- The explanation of an unrounded loan result no longer claims it is exact to 28 significant digits; it now says the value is computed with 28 to 29 significant digits and not rounded, as the other methods do. ([#243](https://github.com/salvo8519/fairmark/issues/243))
- The documentation now states the status of Fairmark as it is: 44 methods, with the count of available and preview methods read from the engine, and a short note on every page that describes features of the development version not yet released. The Python reference now documents every group of methods, the command line guide explains that the `fairmark` command is installed with Cargo, and the Fairmark skill for agents uses only what its pinned release provides. ([#288](https://github.com/salvo8519/fairmark/issues/288))
- Fairmark now reads its JSON inputs with updated versions of the libraries that parse them, which fix three published security advisories about malformed or deeply nested input. No result changes. ([#451](https://github.com/salvo8519/fairmark/issues/451))
- The Fairmark pages on PyPI and crates.io now show the banner and the two diagrams as images, and every link on them opens the right page of the documentation or of the repository. Until now the banner was broken, the diagrams appeared as source text and several links led nowhere. The corrected pages appear from this release. ([#476](https://github.com/salvo8519/fairmark/issues/476))


## Fairmark 0.1.0-alpha.1 — 2026-11-24

The first public release of Fairmark: a deterministic valuation engine for financial analysts
and AI agents. Every result is computed in exact decimal arithmetic, is the same on every
platform for the same input and version, and comes with the formula, the conventions and every
intermediate step, so it can be checked line by line. The engine performs no input or output
of its own and Fairmark sends no data over the network.

This is an alpha release. Inputs and results may still change before version 0.1.0; every
change is recorded in these notes and every method keeps a version of its own.

### Methods

44 methods. 32 are available: each has an approved specification, test cases whose expected
values come from sources independent of the implementation, an independent numerical audit and
a code review. 12 are in preview: implemented, tested against the same kind of test cases and
documented, but not yet independently verified. Every result states the status of the method
that produced it.

- **Time value of money** (available): net present value, present and future value, IRR, XIRR,
  XNPV, MIRR, annuities and perpetuities; day counts (Actual/365, Actual/360, Actual/Actual ISDA,
  30/360, 30E/360), rate conversion between compounding frequencies and between real and nominal
  terms. When a cash flow profile has more than one internal rate of return, the result reports
  the ambiguity and the intervals where the rates lie instead of returning one of them.
- **Cost of capital** (available): cost of equity with the CAPM and explicit country, size and
  specific premia (a specific premium requires a written justification), unlevered and relevered
  betas (Hamada or Harris-Pringle), the beta of a group of comparable companies, the cost of debt
  and the WACC.
- **Terminal value** (available): stable growth (Gordon), value driver with return on new
  capital, H-model, exit multiples with the growth they imply, finite horizon, normalised income
  and liquidation value, and a comparison of several techniques on the same rate and basis.
- **Discounted cash flow** (preview): DCF on free cash flows to the firm and to equity, with a
  plan in up to three stages (given flows, constant growth, growth declining to its long-term
  rate), one rate or one rate per year, end-of-period or mid-year timing, any of the terminal
  value techniques above, and the bridge from the value of operations to equity value with every
  item listed: net financial position, debt-like items and minority interests, each with its
  measurement basis. A plan at constant prices can be discounted at a nominal rate, or the
  reverse, by giving expected inflation; without it, mixed terms are refused.
- **Free cash flows from a business plan** (preview): from EBIT, taxes, depreciation and
  amortisation, capital expenditure and working capital to the free cash flow to the firm, and
  with interest and net borrowing to the free cash flow to equity. The treatment of a negative
  EBIT is an explicit choice; with the "zero" choice, the tax saving on interest is limited to
  the taxable income available.
- **Financial statements** (preview): reorganisation of the balance sheet and of the income
  statement by nature, from the statutory aggregates of an Italian filing (ordinary or abridged
  layout) or from totals already reclassified, into invested capital, net financial position,
  EBITDA, operating profit and the subtotals of IFRS 18, with every total checked and every
  amount taken as zero stated.
- **Ratios** (preview): profitability, capital structure, liquidity, working capital and debt
  service (interest cover, net financial position to EBITDA, DSCR and LLCR), and covenant tests
  on the definitions of a loan agreement. Each ratio is computed as soon as its own figures are
  given; a ratio that cannot be computed or is not meaningful is reported with the reason.
- **Loans** (available): constant instalment, number of instalments and full amortisation
  schedule (constant instalment, constant principal, bullet, interest-only periods, balloon),
  with rounding to the cent as banks apply it.
- **Periods and series** (preview): period schedules on calendar dates and projections of a base
  value with constant, linear or per-period growth.
- **Analysis** (available): goal seek, one-way and two-way sensitivity tables, scenarios and
  tornado ranking on any method, with every evaluation in the audit trail.

### Results an agent can act on

- One result envelope for every method: the value, the explanation (formula, conventions,
  steps), the diagnostics (outputs not computed and what they need, warnings with stable codes
  FM-W001 to FM-W017, checks) and the metadata (engine and method versions, method status, a
  hash of the input, the defaults applied).
- A refused input returns every error in one answer, in a fixed order, each with the field to
  correct as a JSON pointer, the accepted values and how to fix it; a misspelt field name comes
  with the name it probably meant.
- Numbers are exact decimals, preferably written as strings. A number with more than 28 decimal
  places is rounded and the result says so; a value that arrived as a binary floating-point
  number is flagged.
- Every method publishes the schema of its input and of its result for each method version.

### Channels

- **Python** 3.12 or newer: the `fairmark` package, with helpers for every area.
- **Command line**: the `fairmark` program (`methods`, `schema`, `run`, `verify`), JSON in and
  JSON out.
- **AI agents**: an MCP server (`fairmark-mcp`, over stdio or HTTP, for example for n8n) and
  function-calling tools for Anthropic, OpenAI, Google Gemini, OpenRouter and LiteLLM, for
  open-weight models on Ollama, vLLM or LM Studio, and for LangChain.
- **Documentation** in English and Italian, with a methodology page for every method.

### Install

Packages are published for Linux (x86_64 and ARM64, glibc and musl), macOS (Intel and Apple
silicon) and Windows (x86_64). Pin the version: pip and uv install an alpha without it only while
no stable version exists, and cargo always needs it.

```bash
pip install "fairmark==0.1.0a1"                                  # Python
pip install "fairmark[mcp]==0.1.0a1"                             # with the MCP server
cargo install fairmark-cli --version 0.1.0-alpha.1 --locked      # command line
```

Fairmark is a calculation tool, not an advisor: decisions taken with its results belong to the
user, who verifies them before relying on them.

