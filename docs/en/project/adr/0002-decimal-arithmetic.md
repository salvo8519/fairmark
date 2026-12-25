# ADR 0002 — Decimal arithmetic everywhere

Status: accepted · 2026-11-07 (amended on 2026-12-13 by ADR 0019, see the note at the end)

## Context
Valuations are reviewed by humans against spreadsheets and must be reproducible across
platforms. Binary floating point introduces representation error (0.1 + 0.2 ≠ 0.3) and
platform-dependent results for transcendental functions.

## Decision
Use `rust_decimal` (96-bit mantissa) for every calculation, parse JSON numbers exactly
(`arbitrary_precision`) and serialize decimals as strings.

## Consequences
+ Bit-for-bit reproducibility; values match hand calculations.
− Slower than `f64` (irrelevant at valuation scale) and limited to ~28 significant digits.
− Fractional powers rely on decimal `powd`; verified by golden tests against a 50-digit reference.

## Amendment of 2026-12-13 (ADR 0019)
Approved by the maintainer on 2026-12-13. All calculations use exact decimal or integer
arithmetic (`rust_decimal`, and exact integers inside a building block (ADR 0019: the present
value function, the powers of rates and the exact fraction, amendment of 2026-12-25)); every value that enters or leaves a building block is
a `Decimal`. A decimal that is returned has one canonical text
(ADR 0019, part 1). The decision above stands for everything else: no binary floating point,
exact parsing, decimals returned as strings.
