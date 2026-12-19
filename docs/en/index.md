---
hide:
  - navigation
  - toc
---

--8<-- "docs/_includes/development-version.md"

<div class="fm-hero" markdown>

![Fairmark](assets/brand/mark.svg){ width="96" }

# Fairmark

<p class="fm-tagline">Fair value, hallmarked.</p>

The deterministic valuation engine for analysts and AI agents.
Your agent reasons and writes the report. Fairmark does the math — exactly, with an audit trail.

[Get started](getting-started/quickstart.md){ .md-button .md-button--primary }
[Use it with an agent](getting-started/first-valuation-with-an-agent.md){ .md-button }

</div>

```bash
pip install fairmark
```

```python
import fairmark as fm

r = fm.dcf.fcff(
    [fm.dcf.given([100, 110, 120])],                    # FCFF of years 1 to 3
    cash_flow_terms="nominal", discount_rate_terms="nominal",
    wacc="0.10", timing="end_of_period",
    terminal=fm.dcf.gordon("0.02", first_flow="last_flow_grown"),
    net_financial_position={"gross_debt": 200, "cash": 0},
)
r.equity_value        # Decimal('1221.4876033057851239669421487') — exact, reproducible
r.steps               # every step with the numbers substituted, for your valuation report
```

`dcf.fcff` is a preview method: it works and is tested, and some of its evidence is still to be
recorded ([method status](project/releases.md#method-status)).

<div class="grid cards fm-features" markdown>

-   __Deterministic__

    ---

    Exact decimal arithmetic and fixed solvers. Same input, same output, to the last digit,
    on every platform.

    [The determinism contract](concepts/determinism.md)

-   __Auditable__

    ---

    Every result explains itself: formula, conventions and each intermediate step,
    plus a fingerprint to reproduce it later.

    [The audit trail](concepts/audit-trail.md)

-   __Agent-native__

    ---

    One engine for Python, function calling, MCP, the CLI and Agent Skills for Claude Code
    and Codex. The model never does the arithmetic.

    [Agent guides](guides/function-calling.md)

-   __Built for private companies__

    ---

    Inputs come from financial statements and business plans, not tickers, including the
    statutory layout of Italian financial statements. The traditional European valuation
    methods are the next milestone of the roadmap.

    [Methods](methods/index.md)

</div>

## How it fits in your workflow

```mermaid
flowchart LR
    D[Financial statements<br/>business plan] --> L[LLM extracts<br/>the inputs]
    L --> F[Fairmark computes<br/>exact + explain]
    F --> R[LLM writes the report<br/>citing every step]
```

!!! note "Status: alpha"
    Fairmark offers <!-- generated:summary:start (scripts/gen_reference.py) -->47 methods, 32 available and 15 in preview<!-- generated:summary:end -->: dates and rates, time value of money, loans, cost of
    capital, terminal value, DCF, financial statements, ratios and analysis. See the
    [methods](methods/index.md), and the [roadmap](project/roadmap.md) for the way to 0.1.0.

!!! warning "A calculation tool, not advice"
    Fairmark computes; the user decides. Every decision taken with its results, and every use
    of them, belongs to the user, who verifies them before relying on them. Fairmark gives no
    investment, financial, accounting, tax or legal advice. Read the
    [disclaimer](disclaimer.md).
