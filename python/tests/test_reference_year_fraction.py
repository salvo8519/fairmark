"""SPEC-0015 decision D31: every year fraction of a day count is one exact rational rounded once.

Under Actual/Actual (ISDA) across years the year fraction is `a / d1 + w + b / d2`: the days
of the first year over its length, the whole years between, the days of the last year over
its length. The engine forms it as one exact rational and rounds it once, half to even, to the
nearest decimal of at most 28 places and 96 bits of mantissa (ADR 0019, the one rounding).
The reference here shares no code with the engine: the calendar is `datetime.date`, the value
`fractions.Fraction`, the rounding `round_once` of `scripts/reference_wide.py`, written from its
definition. The comparison is exact, digit for digit.

Covered: `dates.year_fraction` under every day count, the year fractions of `dates.schedule`
and the exact total of its explain, and the `year_fraction` of each flow of `tvm.xnpv`.
"""

from __future__ import annotations

import importlib.util
import random
from datetime import date, timedelta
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

SEED = 20261217
FIRST, LAST = date(1900, 1, 1), date(2199, 12, 31)
DAY_COUNTS = ["act_365_fixed", "act_360", "act_act_isda", "thirty_360", "thirty_e_360"]


def year_length(year: int) -> int:
    return (date(year + 1, 1, 1) - date(year, 1, 1)).days


def thirty_360(start: date, end: date, eurobond: bool) -> int:
    """The adjusted day count of 30/360 (ISDA 2006 section 4.16(f)) or 30E/360 (4.16(g))."""
    d1, d2 = min(start.day, 30), end.day
    if d2 == 31 and (eurobond or d1 == 30):
        d2 = 30
    return 360 * (end.year - start.year) + 30 * (end.month - start.month) + d2 - d1


def exact_year_fraction(start: date, end: date, day_count: str) -> Fraction:
    """The year fraction as the exact rational the day count defines."""
    days = (end - start).days
    if day_count == "act_365_fixed":
        return Fraction(days, 365)
    if day_count == "act_360":
        return Fraction(days, 360)
    if day_count in ("thirty_360", "thirty_e_360"):
        return Fraction(thirty_360(start, end, day_count == "thirty_e_360"), 360)
    if start.year == end.year:
        return Fraction(days, year_length(start.year))
    first = (date(start.year + 1, 1, 1) - start).days
    last = (end - date(end.year, 1, 1)).days
    whole = end.year - start.year - 1
    return Fraction(first, year_length(start.year)) + whole + Fraction(last, year_length(end.year))


def rounded_once(value: Fraction) -> D:
    return D(ref_wide.round_once(value.numerator, value.denominator))


def random_date(rng: random.Random, low: date = FIRST, high: date = LAST) -> date:
    return low + timedelta(days=rng.randrange((high - low).days + 1))


def engine(method: str, payload: dict[str, Any]) -> dict[str, Any]:
    raw: dict[str, Any] = fm.run(method, payload).raw
    return raw


@pytest.mark.parametrize(
    ("start", "end", "expected"),
    [
        # The two pairs of the numerical audit T20 (finding B1): the sum of the three rounded
        # terms was one unit of the last place above these values.
        ("1954-02-19", "1958-07-26", "4.4301369863013698630136986301"),
        ("1925-12-30", "1935-03-17", "9.210958904109589041095890411"),
    ],
)
def test_d31_the_audit_pairs_are_rounded_once(start: str, end: str, expected: str) -> None:
    exact = exact_year_fraction(date.fromisoformat(start), date.fromisoformat(end), "act_act_isda")
    assert str(rounded_once(exact)) == expected
    out = engine("dates.year_fraction", {"start": start, "end": end, "day_count": "act_act_isda"})
    assert out["value"]["year_fraction"] == expected


def test_d31_year_fraction_is_the_exact_ratio_rounded_once() -> None:
    """3,000 seeded pairs over the whole supported range, every day count."""
    rng = random.Random(SEED)
    across = 0
    for _ in range(3000):
        a, b = sorted((random_date(rng), random_date(rng)))
        day_count = "act_act_isda" if rng.random() < 0.6 else rng.choice(DAY_COUNTS)
        across += day_count == "act_act_isda" and a.year != b.year
        out = engine(
            "dates.year_fraction",
            {"start": a.isoformat(), "end": b.isoformat(), "day_count": day_count},
        )
        want = rounded_once(exact_year_fraction(a, b, day_count))
        assert D(out["value"]["year_fraction"]) == want, (a, b, day_count)
        # One representation: the canonical text of the rounded value.
        assert out["value"]["year_fraction"] == str(want), (a, b, day_count)
    assert across > 1500, across


def test_d31_schedule_fractions_and_total_are_rounded_once() -> None:
    """200 seeded Actual/Actual (ISDA) schedules: each period and the exact total of the
    explain, `Σ a / 365 + Σ b / 366 + w`, rounded once."""
    rng = random.Random(SEED + 1)
    for _ in range(200):
        months = rng.choice([1, 3, 5, 6, 12, 18, 24, 41])
        periods = rng.randrange(1, 40)
        start = random_date(rng, high=date(2050, 12, 31))
        out = engine(
            "dates.schedule",
            {
                "start_date": start.isoformat(),
                "period_months": months,
                "number_of_periods": periods,
                "day_count": "act_act_isda",
            },
        )
        value = out["value"]
        total = Fraction(0)
        for k, got in enumerate(value["year_fractions"]):
            a = date.fromisoformat(value["start_dates"][k])
            b = date.fromisoformat(value["end_dates"][k])
            exact = exact_year_fraction(a, b, "act_act_isda")
            total += exact
            assert D(got) == rounded_once(exact), (start, months, k)
        step = out["explain"]["steps"][-1]
        assert step["label"].startswith("Total year fraction of the schedule"), step
        assert D(step["value"]) == rounded_once(total), (start, months, periods)


def test_d31_dated_flows_report_the_year_fraction_rounded_once() -> None:
    """300 seeded flows of `tvm.xnpv` under Actual/Actual (ISDA)."""
    rng = random.Random(SEED + 2)
    for _ in range(300):
        valuation = random_date(rng, high=date(2100, 12, 31))
        dates = sorted(random_date(rng, low=valuation) for _ in range(3))
        out = engine(
            "tvm.xnpv",
            {
                "rate": "0.05",
                "day_count": "act_act_isda",
                "valuation_date": valuation.isoformat(),
                "cash_flows": [{"date": d.isoformat(), "amount": "100"} for d in dates],
            },
        )
        for flow, when in zip(out["value"]["flows"], dates, strict=True):
            want = rounded_once(exact_year_fraction(valuation, when, "act_act_isda"))
            assert D(flow["year_fraction"]) == want, (valuation, when)
