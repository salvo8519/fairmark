"""Independent reference of the shared present value function of the core
(`crates/fairmark-core/src/present_value/arithmetic.rs`).

Written on 2026-12-13 for SPEC-0015, task T8e (ADR 0019 part 2, decisions D7, D11 and D16).
It shares no code with the engine. Every expected value of class 1 and class 2 comes from
`fractions.Fraction` and the integers of Python: the exact rational value, or the exact
integer comparison for a square root, rounded once by the rule written in
`scripts/reference_wide.py` from its definition (nearest decimal of at most 28 places and
96 bits of mantissa, a tie to the even last digit). Every expected value of class 3 comes
from the `decimal` module at 100 digits, as the two decimals next to the value and the
nearest one. Standard library only.

The script writes the vectors that the Rust test `crates/fairmark-core/tests/present_value.rs`
reads, in `crates/fairmark-core/tests/fixtures/present_value/blocks.txt`:

  whole       amount / (1 + r)^n at whole periods, n from -40 to 10,000, with its discount factor
  compounded  amount * (1 + r)^n
  curve       amount / the product of the period bases, with its discount factor
  mid         the same at mid period: the last base enters by its square root
  dated       amount / (1 + r/m)^(m t) at a fractional time t, a decimal of at most 28
              places as a day count gives it, m of 1, 2, 3, 4, 6 and 12, and amount / e^(r t)
              (m of 0), with its discount factor
  dated_whole the same when m t is a whole number: class 1, the exact value
  annuity     the annuity factor and ((1 + g)/(1 + r))^n, growing or level, ordinary or due
  accumulation the value at n of the payments
  boundary    present values on a rounding boundary (an exact tie) and next to one, on
              either side, as near as a quotient of two decimals of 96 bits can be

    python scripts/reference_present_value_blocks.py          # write the fixture file
    python scripts/reference_present_value_blocks.py --check  # exit 1 if it differs
"""

from __future__ import annotations

import sys
from decimal import Decimal as D
from decimal import localcontext
from fractions import Fraction
from pathlib import Path

from reference_wide import (
    MAX_MANTISSA,
    SplitMix64,
    decimal_text,
    exact,
    neighbours,
    random_amount,
    random_rate,
    representable,
    round_once,
    round_root,
    series_context,
    small_rate,
)

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / "crates/fairmark-core/tests/fixtures/present_value/blocks.txt"
SCALES = [2, 4, 6, 10, 18, 28]
# The distance between rate and growth below which the engine summed an annuity directly
# before SPEC-0015 (`NEAR_EQUAL` of `tvm.rs`): the cases of task T5 sit around it.
OLD_THRESHOLD = Fraction(1, 10**9)


def rounded(value: Fraction) -> str:
    return round_once(value.numerator, value.denominator)


def text_of(value: Fraction) -> str:
    """The decimal text of an exact value that a decimal of the engine holds."""
    text = rounded(value)
    if exact(text) != value:
        raise ValueError(f"{value} is not a decimal of the engine")
    return text


# ------------------------------------------------------------------ class 1: whole periods


def whole_line(amount: str, rate: str, n: int) -> str:
    """`amount / (1 + rate)^n` and the discount factor `1 / (1 + rate)^n`; a negative `n` is
    a time before the valuation date."""
    representable(amount), representable(rate)
    base = 1 + exact(rate)
    growth = Fraction(base.numerator ** abs(n), base.denominator ** abs(n))
    factor = growth if n >= 0 else 1 / growth
    return f"whole {amount} {rate} {n} {rounded(1 / factor)} {rounded(exact(amount) / factor)}"


def compounded_line(amount: str, rate: str, n: int) -> str:
    representable(amount), representable(rate)
    base = 1 + exact(rate)
    growth = Fraction(base.numerator**n, base.denominator**n)
    return f"compounded {amount} {rate} {n} {rounded(exact(amount) * growth)}"


def curve_line(amount: str, rates: list[str]) -> str:
    numerator, denominator = 1, 1
    for rate in rates:
        base = 1 + exact(representable(rate))
        numerator, denominator = numerator * base.numerator, denominator * base.denominator
    a = exact(representable(amount))
    return (
        f"curve {amount} {round_once(denominator, numerator)} "
        f"{round_once(a.numerator * denominator, a.denominator * numerator)} {' '.join(rates)}"
    )


# ------------------------------------------------------------------ class 2: mid period


def mid_line(amount: str, rates: list[str]) -> str:
    """The last period enters by the square root of its base: the factor is
    P * sqrt(b), and 1 / (P sqrt(b)) = sqrt(1 / (P^2 b))."""
    numerator, denominator = 1, 1
    for rate in rates[:-1]:
        base = 1 + exact(representable(rate))
        numerator, denominator = numerator * base.numerator, denominator * base.denominator
    last = 1 + exact(representable(rates[-1]))
    root_n, root_d = denominator**2 * last.denominator, numerator**2 * last.numerator
    a = exact(representable(amount))
    sign = -1 if a < 0 else 1
    factor = round_root(1, root_n, root_d)
    value = round_root(sign, a.numerator**2 * root_n, a.denominator**2 * root_d)
    return f"mid {amount} {factor} {value} {' '.join(rates)}"


# ------------------------------------------------------------------ class 3: dated flows


def year_fraction(days: int, year: int) -> str:
    """`days / year` as the decimal a day count gives the engine: rounded to 28 places."""
    return rounded(Fraction(days, year))


def dated_line(amount: str, rate: str, m: int, time: str) -> str:
    """A flow at the time `time`, in years, a decimal: `m` compounding periods a year, 0 for
    continuous. When `m time` is a whole number the value is exact (class 1) and the line
    says so."""
    representable(amount), representable(rate), representable(time)
    arguments = [amount, rate, str(m), time]
    periods = m * exact(time)
    if m and periods.denominator == 1:
        base = 1 + exact(rate) / m
        growth = Fraction(base.numerator**periods.numerator, base.denominator**periods.numerator)
        return " ".join(
            ["dated_whole", *arguments, rounded(1 / growth), rounded(exact(amount) / growth)]
        )
    with localcontext(series_context()):
        t = D(time)
        series = (D(rate) * t).exp() if m == 0 else ((1 + D(rate) / m).ln() * m * t).exp()
        return " ".join(
            ["dated", *arguments, *neighbours(1 / series), *neighbours(D(amount) / series)]
        )


# ------------------------------------------------------------------ annuities (decision D16)


def annuity_value(rate: Fraction, growth: Fraction, n: int, due: int) -> Fraction:
    """The annuity factor from its definition, the sum of the discounted payments, in exact
    arithmetic for short annuities, and from the closed form otherwise; the two are compared
    where both are computed."""
    one_r, one_g = 1 + rate, 1 + growth
    closed = Fraction(n) / one_r if rate == growth else (1 - (one_g / one_r) ** n) / (rate - growth)
    if n <= 60:
        summed = sum((one_g ** (k - 1) / one_r**k for k in range(1, n + 1)), Fraction(0))
        if summed != closed:
            raise ValueError("the closed form of the annuity factor differs from its sum")
    return closed * one_r if due else closed


def accumulation_value(
    payment: Fraction, rate: Fraction, growth: Fraction, n: int, due: int
) -> Fraction:
    one_r, one_g = 1 + rate, 1 + growth
    if rate == growth:
        closed = payment * n * one_r ** (n - 1)
    else:
        closed = payment * (one_r**n - one_g**n) / (rate - growth)
    if n <= 60:
        summed = sum(
            (payment * one_g ** (k - 1) * one_r ** (n - k) for k in range(1, n + 1)),
            Fraction(0),
        )
        if summed != closed:
            raise ValueError("the closed form of the accumulation differs from its sum")
    return closed * one_r if due else closed


def annuity_line(rate: str, growth: str, n: int, due: int) -> str:
    r, g = exact(representable(rate)), exact(representable(growth))
    ratio = ((1 + g) / (1 + r)) ** n
    return (
        f"annuity {rate} {growth} {n} {due} {rounded(annuity_value(r, g, n, due))} {rounded(ratio)}"
    )


def accumulation_line(payment: str, rate: str, growth: str, n: int, due: int) -> str:
    r, g = exact(representable(rate)), exact(representable(growth))
    value = accumulation_value(exact(representable(payment)), r, g, n, due)
    return f"accumulation {payment} {rate} {growth} {n} {due} {rounded(value)}"


def near_growths(rate: str) -> list[str]:
    """Growths at 0.9, 0.99, 1.01 and 1.1 times the old threshold from `rate`, on both
    sides, and at the smallest distance a decimal can state."""
    r = exact(rate)
    gaps = [OLD_THRESHOLD * Fraction(k, 100) for k in (90, 99, 101, 110)]
    gaps += [Fraction(1, 10**28), Fraction(1, 10**20)]
    return [text_of(r + sign * gap) for gap in gaps for sign in (1, -1)]


# ------------------------------------------------------------------ rounding boundaries

# Present values that are exact ties: the quotient ends in exactly one half of a unit of the
# last representable digit. (amount, rate, periods).
TIES = [
    ("0.0000000000000000000000000001", "1", 1),
    ("0.0000000000000000000000000003", "1", 1),
    ("0.0000000000000000000000000005", "1", 1),
    ("-0.0000000000000000000000000003", "1", 1),
    ("-0.0000000000000000000000000005", "1", 1),
    ("0.0000000000000000000000000002", "1", 2),
    ("0.0000000000000000000000000006", "1", 2),
    ("0.0000000000000000000000000004", "1", 3),
    ("0.0000000000000000000000000002", "3", 1),
    ("79228162514264337593543950335", "1", 1),
    ("79228162514264337593543950333", "1", 1),
    ("-79228162514264337593543950335", "1", 1),
    ("0.00000001", "0.6", 7),
    ("0.00000003", "0.6", 7),
    ("-0.00000007", "0.6", 7),
    ("0.0000000000000000000000000003", "-0.5", -1),
    ("0.0000000000000000000000000006", "-0.75", -1),
]

# Ties of a square root at mid period: the base 4 has the root 2. (amount, rate).
MID_TIES = [
    ("0.0000000000000000000000000001", "3"),
    ("0.0000000000000000000000000003", "3"),
    ("0.0000000000000000000000000005", "3"),
    ("-0.0000000000000000000000000003", "3"),
    ("79228162514264337593543950335", "3"),
]


def tie_line(amount: str, rate: str, n: int) -> str:
    base = 1 + exact(representable(rate))
    value = exact(representable(amount)) / base ** abs(n)
    if n < 0:
        value = exact(amount) * base ** abs(n)
    # A tie: the rounding changes with a change of the value far below any digit.
    nudge = Fraction(1, 10**60)
    if rounded(value * (1 + nudge)) == rounded(value * (1 - nudge)):
        raise ValueError(f"{amount} / (1 + {rate})^{n} is not a tie")
    return f"boundary on {amount} {rate} {n} {rounded(value)}"


def mid_tie_line(amount: str, rate: str) -> str:
    a, base = exact(representable(amount)), 1 + exact(representable(rate))
    sign = -1 if a < 0 else 1
    value = round_root(sign, a.numerator**2 * base.denominator, a.denominator**2 * base.numerator)
    return f"boundary_mid on {amount} {rate} {value}"


def near_line(rng: SplitMix64, side: int) -> str:
    """A present value of one period next to a rounding boundary, above it (`side` 1) or
    below it (`side` -1), at the smallest distance a quotient of two decimals allows.

    With the base B / 10^28 and the amount A / 10^28, the value at 28 places is
    A 10^28 / B. It lies c / (2 B) from the halfway point M + 1/2 exactly when
    2 A 10^28 - (2 M + 1) B = c. For B coprime to 10 and c = 1 or -1 that fixes A modulo B;
    the largest such A of 96 bits is taken, so the distance is about 2^-190 of the value."""
    while True:
        rate_mantissa = (rng.next() << 64 | rng.next()) % 10**28
        base = 10**28 + rate_mantissa
        if base % 2 == 1 and base % 5 != 0:
            break
    residue = (side * pow(2 * 10**28, -1, base)) % base
    amount = residue + ((MAX_MANTISSA - residue) // base) * base
    odd, remainder = divmod(2 * amount * 10**28 - side, base)
    if remainder or odd % 2 == 0:
        raise ValueError("the construction of a value next to a boundary failed")
    amount_text, rate_text = decimal_text(amount, 28), decimal_text(rate_mantissa, 28)
    value = exact(amount_text) / (1 + exact(rate_text))
    name = "above" if side > 0 else "below"
    return f"boundary {name} {amount_text} {rate_text} 1 {rounded(value)}"


# ------------------------------------------------------------------ the file


def blocks_text() -> str:
    rng = SplitMix64(0x0015_08E0)
    lines = [
        "# Written by scripts/reference_present_value_blocks.py; do not edit by hand.",
        "# whole <amount> <rate> <n> <discount factor> <present value>",
        "# compounded <amount> <rate> <n> <value>",
        "# curve <amount> <discount factor> <present value> <rates>",
        "# mid <amount> <discount factor> <present value> <rates>",
        "# dated <amount> <rate> <m> <time> <towards, away, nearest> twice",
        "# dated_whole <amount> <rate> <m> <time> <discount factor> <present value>",
        "# annuity <rate> <growth> <n> <due> <factor> <ratio power>",
        "# accumulation <payment> <rate> <growth> <n> <due> <value>",
        "# boundary <on|above|below> <amount> <rate> <n> <present value>",
        "# boundary_mid on <amount> <rate> <present value>",
    ]
    # Cases of the issues and of the acceptance criteria (SPEC-0015 AC7, AC8, AC10, AC13).
    for amount, rate, n in [
        ("1000", "0.15", 1),
        ("1000", "0.15", 5),
        ("1000", "0.15", 30),
        ("100", "-0.02", 5),
        ("100", "-0.02", 1200),
        ("1000000", "0.05", 1000),
        ("1", "0.01", 6600),
        ("1", "0.05", 1300),
        ("100", "0.25", 1),
        ("100", "0", 10000),
        ("0", "0.07", 12),
        ("1", "-0.9", 28),
        ("1", "-0.9", 29),
        ("1", "0.93", 100),
        ("1", "0.9458", 100),
        ("0.0000000000000000000000000001", "0.0000000000000000000000000001", 10000),
        ("79228162514264337593543950335", "-0.0000000000000000000000000001", 1),
        ("79228162514264337593543950335", "0.0000000000000000000000000001", 10000),
        ("1000", "0.05", -3),
        ("1000", "-0.5", -40),
        ("1", "0.9", -110),
    ]:
        lines.append(whole_line(amount, rate, n))
    for _ in range(260):
        lines.append(whole_line(random_amount(rng), random_rate(rng, SCALES), 1 + rng.below(400)))
    for _ in range(24):
        n = 1000 + rng.below(9001)
        lines.append(whole_line(random_amount(rng), random_rate(rng, SCALES), n))
        lines.append(whole_line(random_amount(rng), small_rate(rng, 4, 6), n))
        lines.append(whole_line(random_amount(rng), small_rate(rng, 24, 28), n))
    for rate in ["0.0001", "0.0037", "0.0000000000000000000000004321"]:
        lines.append(whole_line(random_amount(rng), rate, 10000))
    for amount, rate, n in [("1", "0.93", 100), ("1", "0.9458", 100), ("0.000001", "0.01", 6600)]:
        lines.append(compounded_line(amount, rate, n))
    for _ in range(60):
        lines.append(
            compounded_line(random_amount(rng), random_rate(rng, SCALES), 1 + rng.below(300))
        )
    for _ in range(70):
        rates = [random_rate(rng, SCALES) for _ in range(1 + rng.below(300))]
        lines.append(curve_line(random_amount(rng), rates))
    for length in (2000, 10000):
        rates = [small_rate(rng, 2, 4) for _ in range(length)]
        lines.append(curve_line(random_amount(rng), rates))
    for _ in range(70):
        rates = [random_rate(rng, SCALES) for _ in range(1 + rng.below(300))]
        lines.append(mid_line(random_amount(rng), rates))
    lines.append(mid_line("100", ["0.21"]))
    lines.append(mid_line("100", ["0.1", "0.44"]))
    lines.append(mid_line("1000", ["0.05"] * 300))
    for m in (1, 2, 3, 4, 6, 12, 0):
        for _ in range(36):
            year = 365 if rng.below(3) else 360
            time = year_fraction(1 + rng.below(110000), year)
            lines.append(dated_line(random_amount(rng), random_rate(rng, SCALES), m, time))
        for _ in range(6):
            # A whole number of compounding periods: class 1 for a periodic rate.
            time = text_of(Fraction(1 + rng.below(1200), 4))
            lines.append(dated_line(random_amount(rng), random_rate(rng, SCALES), 12, time))
            lines.append(
                dated_line(random_amount(rng), random_rate(rng, SCALES), m, str(1 + rng.below(300)))
            )
    for amount, rate, m, time in [
        ("1000", "10", 0, year_fraction(109573, 365)),
        ("1", "66", 0, "1"),
        ("1", "-66", 0, "1"),
        ("1", "65", 0, "1"),
        ("1000000", "-10", 0, "10"),
        ("1", "100", 0, "10000"),
        ("1", "-11.9999999999999999999999999", 12, year_fraction(100, 365)),
        ("100", "0.05", 1, year_fraction(1, 365)),
        ("100", "0", 4, year_fraction(77, 365)),
        ("100", "0.05", 1, "0.5"),
        ("100", "0.08", 4, "-1.3"),
    ]:
        lines.append(dated_line(amount, rate, m, time))
    # Annuities: the cases of #302 item 3, the gaps of task T5 around the old threshold,
    # r = g, level payments, long horizons, results beyond the range and below the precision.
    for rate, growth, n, due in [
        ("-0.4673", "0", 53, 0),
        ("-0.8529", "0", 20, 1),
        ("0.05", "0", 1300, 0),
        ("0.01", "0", 6600, 0),
        ("0.9458", "0", 100, 0),
        ("-0.9", "0", 40, 0),
        ("-0.9", "0.02", 40, 0),
        ("0.05", "0.05", 25, 0),
        ("0.05", "0.05", 25, 1),
        ("-0.3", "-0.3", 10000, 1),
        ("0.07", "0.02", 1, 0),
        ("0.07", "0.02", 10000, 0),
        ("0.0000000000000000000000000001", "0", 10000, 0),
        ("0.02", "0.07", 600, 0),
    ]:
        lines.append(annuity_line(rate, growth, n, due))
    for rate in ["0.08", "0.0123456789", "-0.25", "0.9"]:
        for growth in near_growths(rate):
            for n in (1, 2, 10, 53, 360, 10000):
                lines.append(annuity_line(rate, growth, n, n % 2))
                lines.append(
                    accumulation_line(random_amount(rng), rate, growth, min(n, 360), n % 2)
                )
    for _ in range(150):
        rate, growth = random_rate(rng, SCALES), random_rate(rng, SCALES)
        n = 1 + rng.below(400)
        lines.append(annuity_line(rate, growth, n, rng.below(2)))
        lines.append(accumulation_line(random_amount(rng), rate, growth, n, rng.below(2)))
    for _ in range(12):
        rate, growth = small_rate(rng, 4, 6), small_rate(rng, 4, 6)
        lines.append(annuity_line(rate, growth, 1000 + rng.below(9001), rng.below(2)))
    for payment, rate, growth, n, due in [
        ("0.000001", "0.01", "0", 6600, 0),
        ("1", "0.93", "0", 100, 0),
        ("1", "0.9458", "0", 100, 0),
        ("100", "0.05", "0", 1300, 0),
        ("250", "0.045", "0.02", 40, 1),
        ("250", "0.045", "0.045", 40, 0),
        ("0", "0.045", "0.02", 40, 0),
        ("-300", "0.0125", "0", 40, 0),
    ]:
        lines.append(accumulation_line(payment, rate, growth, n, due))
    for amount, rate, n in TIES:
        lines.append(tie_line(amount, rate, n))
    for amount, rate in MID_TIES:
        lines.append(mid_tie_line(amount, rate))
    for _ in range(12):
        lines.append(near_line(rng, 1))
        lines.append(near_line(rng, -1))
    return "\n".join(lines) + "\n"


def main(argv: list[str]) -> int:
    text = blocks_text()
    if "--check" in argv:
        if not FIXTURE.exists() or FIXTURE.read_text(encoding="utf-8") != text:
            print("stale fixture: run python scripts/reference_present_value_blocks.py")
            return 1
        return 0
    FIXTURE.parent.mkdir(parents=True, exist_ok=True)
    FIXTURE.write_text(text, encoding="utf-8")
    print(f"wrote {FIXTURE.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
