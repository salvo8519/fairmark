"""Independent reference of the wide arithmetic of the core (`crates/fairmark-core/src/wide.rs`).

Written on 2026-12-13 for SPEC-0015, tasks T8a to T8d (ADR 0019 part 2). It shares no code
with the engine. Every expected value comes from the arbitrary-precision integers of Python,
from `fractions.Fraction` (exact rationals) or from the `decimal` module at 50 digits or more.

The script writes the vectors that the Rust test `crates/fairmark-core/tests/wide.rs` reads,
one file per task under `crates/fairmark-core/tests/fixtures/wide/`:

  integers.txt   T8a: add, subtract, multiply, divide with remainder, compare and shifts on
                 operands of up to 100,000 bits
  rational.txt   T8b: `1 + r/m`, a product of period bases, an integer power of up to 10,000
                 and the division of an amount by a factor, each rounded once to a decimal
  sqrt.txt       T8c: integer square roots, and the square root of a rational, alone and with
                 a factor (the half period of mid-period timing on curves of 1 to 300 periods),
                 rounded once
  series.txt     T8d: the logarithm, the exponential and a fractional power, with the present
                 values of dated flows and of continuous compounding, each with the two
                 decimals next to the exact value and the nearest one

The one rounding (`round_once`) is written here from its definition, not from the engine: the
decimal of at most 28 places and at most 96 bits of mantissa that is nearest to the exact
value, with as many places as fit, a tie going to the even last digit.

Operands are drawn from a seeded generator (splitmix64, written here and in the Rust test), so
a file names an operand by its size and its seed and holds the expected results only. A result
of more than 512 bits is held as its bit length and the FNV-1a hash (64 bits) of its
hexadecimal text; a shorter one in full.

    python scripts/reference_wide.py          # write the fixture files
    python scripts/reference_wide.py --check  # exit 1 if a committed file differs
"""

from __future__ import annotations

import math
import sys
from decimal import MAX_EMAX, MIN_EMIN, ROUND_FLOOR, Context, localcontext
from decimal import Decimal as D
from fractions import Fraction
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


# ------------------------------------------------------------------ T8b: rational operations

MAX_MANTISSA = (1 << 96) - 1
MAX_SCALE = 28
BELOW = "below"  # not zero, and nearer to zero than to any other decimal
BEYOND = "beyond"  # no decimal holds it: the rounded mantissa exceeds 96 bits at every scale
COMPOUNDINGS = [1, 2, 3, 4, 6, 12]


def decimal_text(mantissa: int, scale: int) -> str:
    """`mantissa / 10^scale` as plain decimal text without trailing zeros."""
    sign = "-" if mantissa < 0 else ""
    digits = str(abs(mantissa)).rjust(scale + 1, "0")
    whole, part = (digits[:-scale], digits[-scale:].rstrip("0")) if scale else (digits, "")
    return sign + whole + ("." + part if part else "")


def exact(text: str) -> Fraction:
    """The exact value of a decimal text."""
    return Fraction(text)


def round_ratio(numerator: int, denominator: int) -> tuple[int, int] | str:
    """The one rounding of `numerator / denominator` (denominator positive): mantissa and
    scale of the nearest decimal with the most places that fit, a tie to the even mantissa;
    `BELOW` or `BEYOND` when no such decimal other than zero exists."""
    if numerator == 0:
        return (0, 0)
    sign = -1 if numerator < 0 else 1
    numerator = abs(numerator)
    for scale in range(MAX_SCALE, -1, -1):
        quotient, remainder = divmod(numerator * 10**scale, denominator)
        if 2 * remainder > denominator or (2 * remainder == denominator and quotient % 2 == 1):
            quotient += 1
        if quotient <= MAX_MANTISSA:
            return (sign * quotient, scale) if quotient else BELOW
    return BEYOND


def round_once(numerator: int, denominator: int = 1) -> str:
    """`round_ratio` as the text the fixture files hold."""
    rounded = round_ratio(numerator, denominator)
    return rounded if isinstance(rounded, str) else decimal_text(*rounded)


def unit_in_the_last_place(value: Fraction) -> Fraction:
    """One unit of the last representable digit of a value in the decimal range: 10^-s for
    the largest scale s of at most 28 at which the value fits 96 bits."""
    for scale in range(MAX_SCALE, -1, -1):
        if abs(value) * 10**scale <= MAX_MANTISSA:
            return Fraction(1, 10**scale)
    raise ValueError("beyond the decimal range")


def random_decimal(rng: SplitMix64, low: int, high: int, scale: int) -> str:
    """A decimal text of `scale` places, its value uniform from `low` to `high`."""
    span = (high - low) * 10**scale + 1
    draw = (rng.next() << 64 | rng.next()) % span
    return decimal_text(low * 10**scale + draw, scale)


def random_rate(rng: SplitMix64, scales: list[int]) -> str:
    """A rate from -0.9 to 1 (SPEC-0015 T8b), with one of the given numbers of places."""
    scale = scales[rng.below(len(scales))]
    span = 19 * 10 ** (scale - 1) + 1
    draw = (rng.next() << 64 | rng.next()) % span
    return decimal_text(-9 * 10 ** (scale - 1) + draw, scale)


def small_rate(rng: SplitMix64, digits: int, places: int) -> str:
    """A rate from 0 up, of `digits` significant digits at most and `places` decimal places:
    small enough for a power of 10,000 periods to stay in the decimal range."""
    return decimal_text((rng.next() << 64 | rng.next()) % 10**digits, places)


def random_amount(rng: SplitMix64) -> str:
    """An amount from 10^-6 to 10^12 in absolute value, of either sign."""
    exponent = rng.below(19) - 6
    scale = 6 + rng.below(13) if exponent < 6 else rng.below(7)
    mantissa = 10 ** (exponent + scale) + (rng.next() << 64 | rng.next()) % (
        9 * 10 ** (exponent + scale)
    )
    return decimal_text(mantissa if rng.below(4) else -mantissa, scale)


def one_plus(rate: str, m: int = 1) -> Fraction:
    return 1 + exact(rate) / m


def power(base: Fraction, n: int) -> tuple[int, int]:
    """`base^n` as a numerator and a denominator, without reducing the fraction of a long
    power (a reduction costs more than the power)."""
    return base.numerator**n, base.denominator**n


def base_line(rate: str, m: int) -> str:
    b = one_plus(rate, m)
    return f"base {rate} {m} {round_once(b.numerator, b.denominator)}"


def power_line(rate: str, m: int, n: int) -> str:
    numerator, denominator = power(one_plus(rate, m), n)
    return f"power {rate} {m} {n} {round_once(numerator, denominator)}"


def present_value_line(amount: str, rate: str, m: int, n: int) -> str:
    numerator, denominator = power(one_plus(rate, m), n)
    a = exact(amount)
    return (
        f"pv {amount} {rate} {m} {n} "
        f"{round_once(a.numerator * denominator, a.denominator * numerator)}"
    )


def product_line(rates: list[str]) -> str:
    numerator, denominator = 1, 1
    for rate in rates:
        b = one_plus(rate)
        numerator, denominator = numerator * b.numerator, denominator * b.denominator
    return f"product {round_once(numerator, denominator)} {' '.join(rates)}"


def division_line(a: str, b: str) -> str:
    q = exact(a) / exact(b)
    return f"div {a} {b} {round_once(q.numerator, q.denominator)}"


# Divisions chosen by hand: ties at the last digit (the quotient ends in exactly one half of a
# unit), on both sides of an even and of an odd digit, at the three sizes of divisor that
# `rust_decimal` divides by different code (32, 64 and 96 bits), and at the two ends of the
# range.
GIVEN_DIVISIONS = [
    ("0.0000000000000000000000000001", "2"),  # 0.5 units: to the even 0, below the precision
    ("0.0000000000000000000000000003", "2"),  # 1.5 units: to 2
    ("0.0000000000000000000000000005", "2"),  # 2.5 units: to 2
    ("0.0000000000000000000000000007", "2"),  # 3.5 units: to 4
    ("-0.0000000000000000000000000003", "2"),
    ("-0.0000000000000000000000000005", "2"),
    ("0.0000000000000000000000000001", "3"),  # below one half: below the precision
    ("0.0000000000000000000000000002", "3"),  # above one half: to 1
    ("79228162514264337593543950335", "2"),  # 29 digits and one half: to the even digit above
    ("79228162514264337593543950333", "2"),  # the same, to the even digit below
    ("7.9228162514264337593543950335", "2"),
    ("0.000000000000000001", "20000000000"),  # a 64-bit divisor: 0.5 units
    ("0.000000000000000003", "20000000000"),  # 1.5 units
    ("0.000000000000000005", "20000000000"),  # 2.5 units
    ("0.000000000000000007", "20000000000"),  # 3.5 units
    ("1", "0.00000000000000000002"),
    ("3", "20000000000000000000000000000"),  # a 96-bit divisor, 1.5 units
    ("5", "20000000000000000000000000000"),  # 2.5 units
    ("1", "20000000000000000000000000000"),  # 0.5 units
    ("79228162514264337593543950335", "0.9999999999999999999999999999"),  # beyond the range
    ("79228162514264337593543950335", "1.0000000000000000000000000001"),
    ("79228162514264337593543950335", "0.1"),
    ("1", "3"),
    ("2", "3"),
    ("1", "7"),
    ("100", "1.05"),
    ("0", "5"),
]


def rational_text() -> str:
    rng = SplitMix64(8010)
    short, long_ = [2, 3, 4, 6], [10, 18, 28]
    lines = [
        "# Generated by scripts/reference_wide.py: do not edit by hand.",
        "# base <rate> <m> <1 + rate/m>",
        "# power <rate> <m> <n> <(1 + rate/m)^n>",
        "# pv <amount> <rate> <m> <n> <amount / (1 + rate/m)^n>",
        "# product <product of the 1 + rate> <rate> ...",
        "# div <a> <b> <a / b>",
        "# Each result is rounded once: decimal text, `below` (the precision) or `beyond` (the",
        "# range).",
    ]
    for a, b in GIVEN_DIVISIONS:
        lines.append(division_line(a, b))
    for _ in range(150):  # divisions prone to ties: a short divisor of factors 2 and 5
        a = random_decimal(rng, -2, 2, 28)
        b = str(2 ** rng.below(6) * 5 ** rng.below(3))
        lines.append(division_line(a, b))
    for _ in range(240):  # 1 + r/m for every number of compounding periods
        rate = random_rate(rng, short + long_)
        lines.append(base_line(rate, COMPOUNDINGS[rng.below(len(COMPOUNDINGS))]))
    for _ in range(140):  # powers at short and medium horizons
        rate = random_rate(rng, short + long_)
        n = 1 + rng.below(60) if rng.below(2) else 1 + rng.below(1200)
        lines.append(power_line(rate, COMPOUNDINGS[rng.below(len(COMPOUNDINGS))], n))
    for n in [10_000, 10_000, 9_999, 8_192, 5_000]:  # the longest horizon
        lines.append(power_line(random_decimal(rng, 0, 1, 4), 1, n))  # grows: may leave the range
        lines.append(
            power_line(decimal_text(-rng.below(9001), 4), 1, n)
        )  # shrinks below the precision
        lines.append(power_line(small_rate(rng, 6, 9), 12, n))
        lines.append(power_line("-" + small_rate(rng, 6, 9), 1, n))
    lines.append(power_line(small_rate(rng, 25, 28), 1, 10_000))  # a rate of 28 places
    lines.append(power_line("0", 1, 10_000))
    lines.append(power_line("1", 1, 96))  # 2^96: one more than the largest mantissa
    lines.append(power_line("1", 1, 95))
    lines.append(power_line("-0.5", 1, 93))  # 2^-93, about 1.0097 units of the 28th place
    lines.append(power_line("-0.5", 1, 94))  # 2^-94, about 0.505 units: to 1 unit
    lines.append(power_line("-0.5", 1, 95))  # 2^-95, about 0.252 units: below the precision
    for _ in range(200):  # present values: an amount divided by its factor
        rate = random_rate(rng, short + long_)
        n = rng.below(61) if rng.below(2) else rng.below(1201)
        lines.append(
            present_value_line(
                random_amount(rng), rate, COMPOUNDINGS[rng.below(len(COMPOUNDINGS))], n
            )
        )
    for n in [10_000, 10_000, 10_000, 9_973, 7_500, 6_600]:  # the longest horizon
        lines.append(present_value_line(random_amount(rng), random_decimal(rng, 0, 1, 4), 1, n))
        tiny = small_rate(rng, 6, 9)
        lines.append(present_value_line(random_amount(rng), tiny, 12, n))
        lines.append(present_value_line(random_amount(rng), "-" + tiny, 1, n))
    lines.append(  # a rate of 28 places
        present_value_line(random_amount(rng), small_rate(rng, 25, 28), 1, 10_000)
    )
    for _ in range(30):  # products of the bases of a curve
        length = 1 + rng.below(60) if rng.below(3) else 1 + rng.below(300)
        scales = long_ if length <= 40 and rng.below(2) else short
        lines.append(product_line([random_rate(rng, scales) for _ in range(length)]))
    return "\n".join(lines) + "\n"


# ------------------------------------------------------------------ T8c: square root


def round_root(sign: int, numerator: int, denominator: int) -> str:
    """The one rounding of `sign * sqrt(numerator / denominator)`: the same rule as
    `round_ratio`. The side of the halfway point is decided on integers: with
    q = floor(sqrt(X)) and X the radicand at the scale tried, sqrt(X) > q + 1/2 exactly when
    4 X > (2 q + 1)^2."""
    if numerator == 0:
        return "0"
    for scale in range(MAX_SCALE, -1, -1):
        scaled = numerator * 10 ** (2 * scale)
        q = math.isqrt(scaled // denominator)
        left, right = 4 * scaled, (2 * q + 1) ** 2 * denominator
        if left > right or (left == right and q % 2 == 1):
            q += 1
        if q <= MAX_MANTISSA:
            return decimal_text(sign * q, scale) if q else BELOW
    return BEYOND


def one_plus_text(rate: str) -> str:
    """The decimal text of `1 + rate`, exact."""
    whole, _, part = rate.lstrip("-").partition(".")
    mantissa = int(whole + part)
    signed = -mantissa if rate.startswith("-") else mantissa
    return decimal_text(10 ** len(part) + signed, len(part))


def scaled_root_line(x: str, factor: str) -> str:
    """`factor * sqrt(x)`, as the root of `factor^2 * x` with the sign of the factor."""
    f, radicand = exact(factor), exact(factor) ** 2 * exact(x)
    sign = -1 if f < 0 else 1
    return f"scaled {x} {factor} {round_root(sign, radicand.numerator, radicand.denominator)}"


def mid_period_line(amount: str, rates: list[str]) -> str:
    """Mid-period timing at the last period of a curve: the factor is the product of the
    bases of the earlier periods times the square root of the base of the last one. The line
    holds the discount factor `1 / factor` and the present value `amount / factor`."""
    numerator, denominator = 1, 1
    for rate in rates[:-1]:
        b = one_plus(rate)
        numerator, denominator = numerator * b.numerator, denominator * b.denominator
    last = one_plus(rates[-1])
    # 1 / (P sqrt(b)) = sqrt(1 / (P^2 b)), with P = numerator / denominator.
    root_n, root_d = denominator**2 * last.denominator, numerator**2 * last.numerator
    a = exact(amount)
    sign = -1 if a < 0 else 1
    factor = round_root(1, root_n, root_d)
    value = round_root(sign, a.numerator**2 * root_n, a.denominator**2 * root_d)
    return f"mid {amount} {factor} {value} {' '.join(rates)}"


# Roots chosen by hand: exact roots, and ties at the last digit, which a square root reaches
# only when the radicand is the square of a number that ends in one half of a unit.
GIVEN_ROOTS = [
    ("0", "1"),
    ("1", "1"),
    ("4", "1"),
    ("2.25", "1"),
    ("0.0001", "1"),
    ("2", "1"),
    ("0.25", "0.0000000000000000000000000001"),  # 0.5 units of the 28th place: below
    ("2.25", "0.0000000000000000000000000001"),  # 1.5 units: to 2
    ("6.25", "0.0000000000000000000000000001"),  # 2.5 units: to 2
    ("12.25", "0.0000000000000000000000000001"),  # 3.5 units: to 4
    ("6.25", "-0.0000000000000000000000000001"),
    ("0.24", "0.0000000000000000000000000001"),  # just below one half
    ("0.26", "0.0000000000000000000000000001"),  # just above one half
    ("0.25", "79228162514264337593543950335"),  # 29 digits and one half: to the even digit
    ("0.25", "79228162514264337593543950333"),
    ("0.25", "-79228162514264337593543950333"),
    ("1", "79228162514264337593543950335"),  # the largest decimal
    ("1.0000000000000000000000000001", "79228162514264337593543950335"),  # beyond the range
    ("4", "79228162514264337593543950335"),
    ("0.01", "0.0000000000000000000000000001"),  # 0.1 units: below the precision
    ("79228162514264337593543950335", "1"),
    ("0.0000000000000000000000000001", "1"),  # 10^-14 exactly
    ("0.0000000000000000000000000002", "1"),
]


def sqrt_text() -> str:
    rng = SplitMix64(8020)
    short, long_ = [2, 3, 4, 6], [10, 18, 28]
    lines = [
        "# Generated by scripts/reference_wide.py: do not edit by hand.",
        "# isqrt <operand> <floor of its square root>",
        "# scaled <x> <factor> <factor * sqrt(x)>",
        "# mid <amount> <1 / factor> <amount / factor> <rate> ..., the factor being the product",
        "#     of the 1 + rate before the last, times sqrt(1 + last rate)",
        "# Each result of `scaled` and `mid` is rounded once: decimal text, `below` or `beyond`.",
    ]
    seed = 1
    for value in [0, 1, 2, 3, 4, 8, 9, 15, 16, 17, (1 << 64) - 1, 1 << 64, (1 << 128) - 1]:
        lines.append(f"isqrt h:{value:x} {shown(math.isqrt(value))}")
    for _ in range(120):  # squares and their neighbours: the root changes between them
        root = random_integer(1 + rng.below(700), seed)
        seed += 1
        for value in (root * root - 1, root * root, root * root + 2 * root, (root + 1) ** 2):
            lines.append(f"isqrt h:{value:x} {shown(math.isqrt(value))}")
    for _ in range(120):
        spec = f"r:{1 + rng.below(4096)}:{seed}"
        seed += 1
        lines.append(f"isqrt {spec} {shown(math.isqrt(operand(spec)))}")
    for x, factor in GIVEN_ROOTS:
        lines.append(scaled_root_line(x, factor))
    for _ in range(200):  # the half period alone: sqrt(1 + r)
        lines.append(scaled_root_line(one_plus_text(random_rate(rng, short + long_)), "1"))
    for _ in range(150):  # a root with a factor of either sign
        x = random_decimal(rng, 0, 4, [2, 6, 18, 28][rng.below(4)])
        lines.append(scaled_root_line(x, random_amount(rng)))
    for length in [*range(1, 31), 60, 100, 150, 200, 250, 299, 300, 300]:
        for _ in range(3):  # mid-period factors of curves of 1 to 300 periods
            scales = long_ if length <= 40 and rng.below(2) else short
            rates = [random_rate(rng, scales) for _ in range(length)]
            lines.append(mid_period_line(random_amount(rng), rates))
    for _ in range(30):
        length = 31 + rng.below(270)
        rates = [random_rate(rng, short) for _ in range(length)]
        lines.append(mid_period_line(random_amount(rng), rates))
    for low, high in [(5, 10), (-9, -5)] * 3:  # one direction: below the precision, beyond
        length = 150 + rng.below(151)
        rates = [
            decimal_text(low * 10 + rng.below((high - low) * 10 + 1), 2) for _ in range(length)
        ]
        lines.append(mid_period_line(random_amount(rng), rates))
    return "\n".join(lines) + "\n"


# ------------------------------------------------------------------ T8d: series

# Digits of the `decimal` context the series are computed in. Its `ln` and `exp` are correctly
# rounded at the precision of the context, so a value composed of a few of them is right to
# more than 90 digits: 60 digits beyond the 29 a result holds.
SERIES_PREC = 100
# A value this close to a decimal, relative to itself, is that decimal: an exact result such
# as exp(0) or 4^0.5.
EXACT_WITHIN = D("1e-70")


def series_context() -> Context:
    """The context of the series: `SERIES_PREC` digits and the widest exponents, so that
    exp(5000000000) is a number and not an error."""
    return Context(prec=SERIES_PREC, Emax=MAX_EMAX, Emin=MIN_EMIN)


def ln2_mantissa() -> int:
    """floor(ln 2 * 2^256): the constant the engine holds, from the `decimal` module."""
    with localcontext() as ctx:
        ctx.prec = 160
        return int((D(2).ln() * D(2) ** 256).to_integral_value(ROUND_FLOOR))


def neighbours(value: D) -> tuple[str, str, str]:
    """The two decimals next to a value computed at `SERIES_PREC` digits, towards zero and
    away from it, and the nearest one: a result within one unit of the last representable
    digit is one of the first two. They are equal when the value is a decimal itself. `below`
    stands for zero next to a value that is not zero, `beyond` for no decimal."""
    if value == 0:
        return ("0", "0", "0")
    sign = -1 if value < 0 else 1
    # Far outside the range the answer needs no digits (and the fraction would not fit).
    if value.adjusted() > 40:
        return (BEYOND, BEYOND, BEYOND)
    if value.adjusted() < -40:
        return (BELOW, decimal_text(sign, MAX_SCALE), BELOW)
    # `copy_abs` is exact; `abs` would round to the precision of the context in force.
    x = Fraction(value.copy_abs())
    nearest = round_ratio(x.numerator, x.denominator)
    if not isinstance(nearest, str):
        snapped = Fraction(nearest[0], 10 ** nearest[1])
        if abs(snapped - x) <= x * Fraction(EXACT_WITHIN):
            text = decimal_text(sign * nearest[0], nearest[1])
            return (text, text, text)
    nearest_text = (
        nearest if isinstance(nearest, str) else decimal_text(sign * nearest[0], nearest[1])
    )
    if x >= MAX_MANTISSA + 1:
        return (BEYOND, BEYOND, BEYOND)
    if x > MAX_MANTISSA:
        return (decimal_text(sign * MAX_MANTISSA, 0), BEYOND, nearest_text)
    towards, away = BELOW, ""
    for scale in range(MAX_SCALE, -1, -1):
        floor = (x * 10**scale).__floor__()
        if towards == BELOW and floor <= MAX_MANTISSA:
            towards = decimal_text(sign * floor, scale) if floor else BELOW
        if not away and floor + 1 <= MAX_MANTISSA:
            away = decimal_text(sign * (floor + 1), scale)
        if away:
            break
    return (towards, away, nearest_text)


def representable(text: str) -> str:
    """The text of an argument, checked: a `Decimal` of the engine holds it digit for digit."""
    x = exact(text)
    if round_once(x.numerator, x.denominator) != text:
        raise ValueError(f"{text} is not a decimal of 96 bits and 28 places without zeros")
    return text


def series_line(kind: str, arguments: list[str], value: D) -> str:
    return " ".join([kind, *arguments, *neighbours(value)])


def ln_line(x: str) -> str:
    representable(x)
    with localcontext(series_context()):
        return series_line("ln", [x], D(x).ln())


def exp_line(x: str) -> str:
    representable(x)
    with localcontext(series_context()):
        return series_line("exp", [x], D(x).exp())


def pow_line(base: str, numerator: int, denominator: int) -> str:
    """`base^(numerator / denominator)` as `exp(e ln b)`."""
    representable(base)
    with localcontext(series_context()):
        value = (D(base).ln() * numerator / denominator).exp()
        return series_line("pow", [base, str(numerator), str(denominator)], value)


def tight_line(kind: str, arguments: list[str], value: D) -> str:
    """A value at 80 significant digits, to measure the error of a series before its rounding."""
    with localcontext(series_context()) as ctx:
        ctx.prec = 80
        return " ".join(["tight", kind, *arguments, format(+value, "f")])


def tight_lines(rng: SplitMix64) -> list[str]:
    lines = []
    with localcontext(series_context()):
        for x in GIVEN_LOGARITHMS[1:]:
            lines.append(tight_line("ln", [x], D(x).ln()))
        for x in [*GIVEN_EXPONENTIALS[:13], "60", "-60", "66.5421", "-64.4"]:
            lines.append(tight_line("exp", [x], D(x).exp()))
        for base, numerator, denominator in GIVEN_POWERS[:13]:
            value = (D(base).ln() * numerator / denominator).exp()
            lines.append(tight_line("pow", [base, str(numerator), str(denominator)], value))
        for _ in range(60):
            x = decimal_text(1 + (rng.next() << 64 | rng.next()) % 10**20, rng.below(21))
            lines.append(tight_line("ln", [x], D(x).ln()))
            y = random_decimal(rng, -60, 60, 20)
            lines.append(tight_line("exp", [y], D(y).exp()))
            base = decimal_text(1 + rng.below(10**6), rng.below(7))
            numerator, denominator = rng.below(4001) - 2000, 1 + rng.below(1000)
            value = (D(base).ln() * numerator / denominator).exp()
            lines.append(tight_line("pow", [base, str(numerator), str(denominator)], value))
    return lines


def dated_line(amount: str, rate: str, m: int, days: int, year: int) -> str:
    """The present value of a dated flow, `amount / (1 + rate/m)^(m t)` with `t = days / year`
    (`m` of 0 stands for continuous compounding, `amount / e^(rate t)`), and its discount
    factor."""
    representable(amount), representable(rate)
    with localcontext(series_context()):
        t = D(days) / year
        growth = (D(rate) * t).exp() if m == 0 else ((1 + D(rate) / m).ln() * m * t).exp()
        arguments = [amount, rate, str(m), str(days), str(year)]
        return " ".join(
            ["dated", *arguments, *neighbours(1 / growth), *neighbours(D(amount) / growth)]
        )


# Arguments chosen by hand, at the edges of the reduction of each series: the logarithm
# writes x = 2^k m with m from 2/3 to 4/3, the exponential x = k ln 2 + r with r within
# half of ln 2 of zero.
GIVEN_LOGARITHMS = [
    "1",
    "2",
    "4",
    "0.5",
    "0.25",
    "1024",
    "0.0009765625",
    "0.6666666666666666666666666666",
    "0.6666666666666666666666666667",
    "1.3333333333333333333333333333",
    "1.3333333333333333333333333334",
    "2.6666666666666666666666666666",
    "2.6666666666666666666666666667",
    "0.3333333333333333333333333333",
    "0.3333333333333333333333333334",
    "1.0000000000000000000000000001",
    "0.9999999999999999999999999999",
    "1.000000000000001",
    "0.999999999999999",
    "0.0000000000000000000000000001",
    "79228162514264337593543950335",
    "2.7182818284590452353602874714",
    "10",
    "0.1",
    "1.5",
    "0.75",
]
GIVEN_EXPONENTIALS = [
    "0",
    "1",
    "-1",
    "0.0000000000000000000000000001",
    "-0.0000000000000000000000000001",
    "0.3465735902799726547086160607",
    "0.3465735902799726547086160608",
    "-0.3465735902799726547086160607",
    "-0.3465735902799726547086160608",
    "1.0397207708399179641258481821",
    "1.0397207708399179641258481822",
    "0.6931471805599453094172321215",
    "-0.6931471805599453094172321215",
    "66.5421",  # just below ln(2^96), about 66.54213
    "66.5422",  # just above: beyond the range
    "67",
    "1000",
    "5000000000",  # above 2^32
    "-64.4",  # about 1.1 units of the 28th place
    "-64.8",  # about 0.72 units
    "-65.3",  # about 0.44 units
    "-66",
    "-1000",
    "-5000000000",
    "60",
    "-60",
]
GIVEN_POWERS = [
    ("4", 1, 2),
    ("8", 1, 3),
    ("0.0625", 1, 4),
    ("2", 1, 2),
    ("2", 1, 12),
    ("1.05", 1, 12),
    ("1.05", 5, 2),
    ("0.31", 1, 12),
    ("1.0000000000000000000000000001", 70000000000000000000000000000, 1),
    ("0.9999999999999999999999999999", 70000000000000000000000000000, 1),
    ("1.0000000000000000000000000001", 1, 3),
    ("79228162514264337593543950335", 1, 2),
    ("79228162514264337593543950335", 999, 1000),
    ("0.0000000000000000000000000001", 1, 2),
    ("0.0000000000000000000000000001", 1001, 1000),
    ("10", -57, 2),
    ("10", 57, 2),
    ("10", 59, 2),
    ("3", 0, 1),
]


def series_text() -> str:
    rng = SplitMix64(8030)
    lines = [
        "# Generated by scripts/reference_wide.py: do not edit by hand.",
        "# ln2 <floor(ln 2 * 2^256), hexadecimal>",
        "# ln <x> | exp <x> | pow <base> <numerator> <denominator of the exponent>",
        "# dated <amount> <rate> <m, 0 for continuous> <days> <days in the year>, then the",
        "#     discount factor and the present value",
        "# Each value is followed by the decimal next to it towards zero, the one away from",
        "# zero and the nearest: `below` (zero, the value is not), `beyond` (no decimal).",
        "# tight <ln | exp | pow> <arguments> <the value at 80 significant digits>",
        f"ln2 {ln2_mantissa():x}",
    ]
    lines += [ln_line(x) for x in GIVEN_LOGARITHMS]
    for _ in range(120):  # every size of argument
        digits = 1 + rng.below(28)
        mantissa = 1 + (rng.next() << 64 | rng.next()) % 10**digits
        lines.append(ln_line(decimal_text(mantissa, rng.below(29))))
    for _ in range(120):  # near 1, where the result is small: growth of one period
        lines.append(ln_line(one_plus_text(random_rate(rng, [2, 4, 6, 10, 18, 28]))))
    for _ in range(60):  # around the edges of the reduction, 2/3 and 4/3 times a power of 2
        edge = Fraction([2, 4][rng.below(2)], 3) * Fraction(2) ** (rng.below(41) - 20)
        offset = Fraction(rng.below(2001) - 1000, 10**6)
        x = edge * (1 + offset)
        lines.append(ln_line(round_once(x.numerator, x.denominator)))
    lines += [exp_line(x) for x in GIVEN_EXPONENTIALS]
    for _ in range(150):  # the whole range of results
        lines.append(exp_line(random_decimal(rng, -66, 66, [1, 4, 10, 18, 26][rng.below(5)])))
    for _ in range(60):  # small arguments
        lines.append(exp_line(random_decimal(rng, -1, 1, 10 + rng.below(19))))
    for _ in range(60):  # around the edges of the reduction, odd multiples of half of ln 2
        with localcontext() as ctx:
            ctx.prec = 40
            edge = D(2).ln() * (2 * (rng.below(181) - 90) + 1) / 2
            x = edge + D(rng.below(2001) - 1000).scaleb(-[6, 12, 20, 27][rng.below(4)])
            nearest = Fraction(x)
            lines.append(exp_line(round_once(nearest.numerator, nearest.denominator)))
    lines += [pow_line(*power) for power in GIVEN_POWERS]
    for _ in range(100):  # roots: the equivalent rate of a conversion, the root of MIRR
        base = one_plus_text(random_rate(rng, [2, 4, 6, 10, 18, 28]))
        lines.append(pow_line(base, 1, [2, 3, 4, 6, 12, 5, 7, 30][rng.below(8)]))
    for _ in range(100):  # any positive base, a short fractional exponent
        base = decimal_text(1 + rng.below(10**6), rng.below(7))
        lines.append(pow_line(base, rng.below(4001) - 2000, 1000))
    # The families of `golden-impact.md`, "Bounds measured by T4".
    for _ in range(300):  # fractional times: 1 to 12 periods a year, 1 day to 40 years
        rate = decimal_text(-5000 + rng.below(15001), 4)
        m = COMPOUNDINGS[rng.below(len(COMPOUNDINGS))]
        lines.append(dated_line(random_amount(rng), rate, m, 1 + rng.below(14610), 365))
    for _ in range(250):  # continuous compounding, the factor between e^-60 and e^60
        days = 1 + rng.below(14610)
        bound = min(15_000, 60 * 365 * 10**4 // days)
        rate = decimal_text(rng.below(2 * bound + 1) - bound, 4)
        lines.append(dated_line(random_amount(rng), rate, 0, days, 365))
    for _ in range(200):  # the factor between 0.1 and 10: the series alone
        rate = decimal_text(1 + rng.below(1000), 4)
        m = COMPOUNDINGS[rng.below(len(COMPOUNDINGS))]
        lines.append(dated_line("1", rate, m, 1 + rng.below(7000), [365, 360][rng.below(2)]))
    lines += tight_lines(rng)
    return "\n".join(lines) + "\n"


FILES = {
    "integers.txt": integers_text,
    "rational.txt": rational_text,
    "sqrt.txt": sqrt_text,
    "series.txt": series_text,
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
