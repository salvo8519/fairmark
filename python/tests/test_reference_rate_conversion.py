"""SPEC-0015 decision D32: a conversion between frequencies with a whole ratio is rounded once.

When the source compounding has `m` periods a year and the target `m'`, with `k = m / m'` a
whole number (monthly to quarterly, bimonthly to four-monthly, any frequency to annual, ...),
the equivalent nominal rate `m' × ((1 + r / m)^k - 1)` and the rate per period
`(1 + r / m)^k - 1` are rational expressions of the input. The engine returns each as one
exact rational rounded once, half to even, to the nearest decimal of at most 28 places and 96
bits of mantissa (ADR 0019, the one rounding).

The reference here shares no code with the engine: the value is `fractions.Fraction`, the
rounding `round_once` of `scripts/reference_wide.py`, written from its definition. The
comparison is exact, digit for digit.

Covered: `rates.convert` (`/rate`) and the periodic rate of `loans.instalment` in rate form (a)
(`/periodic_rate`), over every pair of frequencies with a whole ratio above 1.
"""

from __future__ import annotations

import importlib.util
import random
from decimal import Decimal as D
from fractions import Fraction
from pathlib import Path
from types import ModuleType
from typing import Any

import pytest

import fairmark as fm

ROOT = Path(__file__).resolve().parents[2]


def _load(name: str) -> ModuleType:
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / f"{name}.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ref_wide = _load("reference_wide")

SEED = 5
PER_YEAR = {
    "annual": 1,
    "semi_annual": 2,
    "four_monthly": 3,
    "quarterly": 4,
    "bimonthly": 6,
    "monthly": 12,
}
# Every (source, target) with a whole ratio m / m' above 1: twelve pairs.
WHOLE_RATIO_PAIRS = [
    (source, target)
    for source, m in PER_YEAR.items()
    for target, m_target in PER_YEAR.items()
    if m > m_target and m % m_target == 0
]


def exact_rate(rate: str, m: int, m_target: int, times: int) -> Fraction:
    """`times × ((1 + rate / m)^(m / m_target) - 1)`, exact."""
    return times * ((1 + Fraction(rate) / m) ** (m // m_target) - 1)


def rounded_once(value: Fraction) -> str:
    text: str = ref_wide.round_once(value.numerator, value.denominator)
    return text


def random_rate(rng: random.Random, floor: Fraction) -> str:
    """A rate of 2 to 28 places from `floor` to 3. The floor keeps the growth over one year and
    the result of the method inside the decimal range: the refusals near the bound of the
    domain are tested elsewhere (SPEC-0015 R2, R4)."""
    places = rng.choice([2, 4, 6, 9, 15, 28])
    low = int(floor * 10**places) + 1
    high = 3 * 10**places
    if rng.random() < 0.7:
        # Most draws among the rates of practice, from -50% to 50%.
        low, high = -(10**places) // 2, 10**places // 2
    return str(D(rng.randint(low, high)).scaleb(-places))


def engine(method: str, payload: dict[str, Any]) -> dict[str, Any]:
    raw: dict[str, Any] = fm.run(method, payload).raw
    return raw


@pytest.mark.parametrize(
    ("rate", "source", "target", "expected"),
    [
        # The three examples of the numerical audit T20 (second pass): the engine returned one
        # unit of the last place below each, a root of the rounded growth over one year.
        ("0.177156", "monthly", "semi_annual", "0.1838245200934048015573542019"),
        ("-0.292385", "monthly", "semi_annual", "-0.2751429274203682754665953938"),
        ("0.116957", "monthly", "quarterly", "0.1181006150053979617893518519"),
    ],
)
def test_d32_the_audit_conversions_are_rounded_once(
    rate: str, source: str, target: str, expected: str
) -> None:
    m, m_target = PER_YEAR[source], PER_YEAR[target]
    assert rounded_once(exact_rate(rate, m, m_target, m_target)) == expected
    out = engine("rates.convert", {"rate": rate, "from": source, "to": target})
    assert out["value"]["rate"] == expected


def test_d32_the_audit_periodic_rate_is_rounded_once() -> None:
    expected = "0.0198821882946944444444444444"
    assert rounded_once(exact_rate("0.059353", 6, 3, 1)) == expected
    out = engine(
        "loans.instalment",
        {
            "principal": "100000",
            "rate": "0.059353",
            "compounding": "bimonthly",
            "payment_frequency": "four_monthly",
            "number_of_instalments": 24,
            "timing": "ordinary",
            "regime": "analytical",
        },
    )
    assert out["value"]["periodic_rate"] == expected


def test_d32_whole_ratio_conversions_are_the_exact_rational_rounded_once() -> None:
    """600 seeded conversions over the twelve pairs with a whole ratio."""
    assert len(WHOLE_RATIO_PAIRS) == 12
    rng = random.Random(SEED)
    for _ in range(600):
        source, target = rng.choice(WHOLE_RATIO_PAIRS)
        m, m_target = PER_YEAR[source], PER_YEAR[target]
        # Down to 90% of the bound -m: a growth over one year of at least 10^-12.
        rate = random_rate(rng, Fraction(-9 * m, 10))
        out = engine("rates.convert", {"rate": rate, "from": source, "to": target})
        want = rounded_once(exact_rate(rate, m, m_target, m_target))
        assert out["value"]["rate"] == want, (rate, source, target)


def test_d32_whole_ratio_periodic_rates_are_the_exact_rational_rounded_once() -> None:
    """300 seeded loans in rate form (a) over the twelve pairs with a whole ratio."""
    rng = random.Random(SEED + 1)
    for _ in range(300):
        source, target = rng.choice(WHOLE_RATIO_PAIRS)
        m, m_target = PER_YEAR[source], PER_YEAR[target]
        # Down to -50%: an annuity factor of twelve instalments well inside the range.
        rate = random_rate(rng, Fraction(-1, 2))
        out = engine(
            "loans.instalment",
            {
                "principal": "100000",
                "rate": rate,
                "compounding": source,
                "payment_frequency": target,
                "number_of_instalments": 12,
                "timing": rng.choice(["ordinary", "due"]),
                "regime": "analytical",
            },
        )
        want = rounded_once(exact_rate(rate, m, m_target, 1))
        assert out["value"]["periodic_rate"] == want, (rate, source, target)
