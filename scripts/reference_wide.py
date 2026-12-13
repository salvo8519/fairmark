"""Independent reference of the wide arithmetic of the core (`crates/fairmark-core/src/wide.rs`).

Written on 2026-12-13 for SPEC-0015, tasks T8a to T8d (ADR 0019 part 2). It shares no code
with the engine. Every expected value comes from the arbitrary-precision integers of Python,
from `fractions.Fraction` (exact rationals) or from the `decimal` module at 50 digits or more.

The script writes the vectors that the Rust test `crates/fairmark-core/tests/wide.rs` reads,
one file per task under `crates/fairmark-core/tests/fixtures/wide/`:

  integers.txt   T8a: add, subtract, multiply, divide with remainder, compare and shifts on
                 operands of up to 100,000 bits

Operands are drawn from a seeded generator (splitmix64, written here and in the Rust test), so
a file names an operand by its size and its seed and holds the expected results only. A result
of more than 512 bits is held as its bit length and the FNV-1a hash (64 bits) of its
hexadecimal text; a shorter one in full.

    python scripts/reference_wide.py          # write the fixture files
    python scripts/reference_wide.py --check  # exit 1 if a committed file differs
"""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "crates/fairmark-core/tests/fixtures/wide"
MASK64 = (1 << 64) - 1
FULL_TEXT_BITS = 512

# Limbs that sit on the carries and on the quotient estimates of a long division.
PATTERN_LIMBS = [
    0,
    1,
    2,
    (1 << 32) - 1,
    1 << 32,
    (1 << 63) - 1,
    1 << 63,
    (1 << 63) + 1,
    MASK64 - 1,
    MASK64,
]


class SplitMix64:
    """The splitmix64 generator: one 64-bit state, one 64-bit output a step."""

    def __init__(self, seed: int) -> None:
        self.state = seed & MASK64

    def next(self) -> int:
        self.state = (self.state + 0x9E3779B97F4A7C15) & MASK64
        z = self.state
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & MASK64
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & MASK64
        return z ^ (z >> 31)

    def below(self, bound: int) -> int:
        """A value in [0, bound), by remainder: the bias is irrelevant to a test sample."""
        return self.next() % bound


def random_integer(bits: int, seed: int) -> int:
    """An integer of exactly `bits` bits (0 for no bits), limbs drawn low to high."""
    if bits == 0:
        return 0
    rng = SplitMix64(seed)
    limbs = (bits + 63) // 64
    value = 0
    for i in range(limbs):
        value |= rng.next() << (64 * i)
    value &= (1 << bits) - 1
    return value | (1 << (bits - 1))


def pattern_integer(limbs: int, seed: int) -> int:
    """An integer of `limbs` limbs, each one of `PATTERN_LIMBS`, drawn low to high."""
    rng = SplitMix64(seed)
    value = 0
    for i in range(limbs):
        value |= PATTERN_LIMBS[rng.below(len(PATTERN_LIMBS))] << (64 * i)
    return value


def operand(spec: str) -> int:
    """`r:<bits>:<seed>` random, `p:<limbs>:<seed>` pattern, `h:<hex>` given."""
    kind, _, rest = spec.partition(":")
    if kind == "h":
        return int(rest, 16)
    size, _, seed = rest.partition(":")
    if kind == "r":
        return random_integer(int(size), int(seed))
    if kind == "p":
        return pattern_integer(int(size), int(seed))
    raise ValueError(spec)


def fnv1a64(text: str) -> int:
    h = 0xCBF29CE484222325
    for byte in text.encode("ascii"):
        h = ((h ^ byte) * 0x100000001B3) & MASK64
    return h


def shown(value: int) -> str:
    """The hexadecimal text of a result, or its bit length and hash beyond 512 bits."""
    text = f"{value:x}"
    if value.bit_length() <= FULL_TEXT_BITS:
        return text
    return f"d:{value.bit_length()}:{fnv1a64(text):016x}"


# ------------------------------------------------------------------ T8a: integers

# Operands chosen by hand: zero, one, the limb boundaries, and divisions whose quotient
# estimate is one or two too large (Knuth, The Art of Computer Programming, volume 2, 4.3.1,
# algorithm D, steps D3 and D6), which random operands almost never reach.
GIVEN_INTEGERS = [
    ("h:0", "h:0"),
    ("h:0", "h:1"),
    ("h:1", "h:0"),
    ("h:1", "h:1"),
    ("h:ffffffffffffffff", "h:1"),
    ("h:ffffffffffffffff", "h:ffffffffffffffff"),
    ("h:10000000000000000", "h:ffffffffffffffff"),
    ("h:ffffffffffffffffffffffffffffffff", "h:ffffffffffffffffffffffffffffffff"),
    ("h:100000000000000000000000000000000", "h:ffffffffffffffffffffffffffffffff"),
    ("h:ffffffffffffffffffffffffffffffffffffffffffffffff", "h:10000000000000000"),
    ("h:ffffffffffffffffffffffffffffffffffffffffffffffff", "h:ffffffffffffffff"),
    # The largest mantissa of a `Decimal`, 2^96 - 1, and its neighbours.
    ("h:ffffffffffffffffffffffff", "h:a"),
    ("h:1000000000000000000000000", "h:ffffffffffffffffffffffff"),
    # Step D6, add back: the estimate is one too large after step D3.
    (
        "h:7fffffffffffffff800000000000000000000000000000000000000000000000",
        "h:800000000000000000000000000000000000000000000001",
    ),
    (
        "h:800000000000000000000000000000000000000000000000fffffffffffffffe",
        "h:80000000000000000000000000000000ffffffffffffffff",
    ),
    # Step D3: the estimate is corrected once; then the top limbs are equal, so the estimate
    # starts at the largest limb.
    ("h:30000000000000000000000000000000000000000000000000", "h:20000000000000000000000000000001"),
    (
        "h:8000000000000000000000000000000000000000000000000000000000000000",
        "h:80000000000000000000000000000001",
    ),
    ("h:fffffffffffffffeffffffffffffffffffffffffffffffff", "h:ffffffffffffffffffffffffffffffff"),
]


def integer_specs() -> list[tuple[str, str]]:
    rng = SplitMix64(8001)
    specs = list(GIVEN_INTEGERS)
    seed = 1
    for _ in range(60):  # small operands
        specs.append((f"r:{rng.below(131)}:{seed}", f"r:{rng.below(131)}:{seed + 1}"))
        seed += 2
    edges = [63, 64, 65, 127, 128, 129, 191, 192, 193, 255, 256, 257]
    for _ in range(60):  # the limb boundaries
        a = edges[rng.below(len(edges))]
        b = edges[rng.below(len(edges))]
        specs.append((f"r:{a}:{seed}", f"r:{b}:{seed + 1}"))
        seed += 2
    for _ in range(60):  # medium operands, the divisor no longer than the dividend
        a = 1 + rng.below(4000)
        b = 1 + rng.below(a)
        specs.append((f"r:{a}:{seed}", f"r:{b}:{seed + 1}"))
        seed += 2
    for _ in range(120):  # pattern limbs: carries, borrows and quotient corrections
        a = 2 + rng.below(7)
        b = 1 + rng.below(a)
        specs.append((f"p:{a}:{seed}", f"p:{b}:{seed + 1}"))
        seed += 2
    for a, b in [  # long operands, up to 100,000 bits
        (100_000, 100_000),
        (100_000, 50_000),
        (100_000, 99_937),
        (100_000, 64),
        (99_999, 65),
        (65_536, 32_768),
        (20_000, 12_345),
        (50_000, 100_000),
    ]:
        specs.append((f"r:{a}:{seed}", f"r:{b}:{seed + 1}"))
        seed += 2
    return specs


def integer_line(spec_a: str, spec_b: str, shift: int) -> str:
    a, b = operand(spec_a), operand(spec_b)
    order = "lt" if a < b else ("gt" if a > b else "eq")
    quotient, remainder = (shown(a // b), shown(a % b)) if b else ("-", "-")
    return " ".join(
        [
            spec_a,
            spec_b,
            shown(a + b),
            shown(abs(a - b)),
            shown(a * b),
            quotient,
            remainder,
            order,
            str(shift),
            shown(a << shift),
            shown(a >> shift),
        ]
    )


def integers_text() -> str:
    rng = SplitMix64(8002)
    shifts = [0, 1, 63, 64, 65, 127, 128, 129]
    lines = [
        "# Generated by scripts/reference_wide.py: do not edit by hand.",
        "# a b a+b |a-b| a*b a/b a%b order shift a<<shift a>>shift",
    ]
    for spec_a, spec_b in integer_specs():
        pick = rng.below(len(shifts) + 4)
        shift = shifts[pick] if pick < len(shifts) else rng.below(700)
        lines.append(integer_line(spec_a, spec_b, shift))
    return "\n".join(lines) + "\n"


FILES = {
    "integers.txt": integers_text,
}


def main(argv: list[str]) -> int:
    check = "--check" in argv
    stale = []
    for name, render in FILES.items():
        path = FIXTURES / name
        text = render()
        if check:
            if not path.exists() or path.read_text(encoding="utf-8") != text:
                stale.append(name)
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
            print(f"wrote {path.relative_to(ROOT)}")
    for name in stale:
        print(f"stale fixture: {name}; run python scripts/reference_wide.py")
    return 1 if stale else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
