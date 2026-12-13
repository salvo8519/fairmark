"""Present values against the independent 50-digit references (SPEC-0015 R6 to R8, AC7, AC8).

The golden cases pin single points. These tests check a requirement over a range of inputs:

- R6, AC7: 1000 a period at 10% over 50 and 300 periods, every present value and the total;
- R6, AC8: a seeded sample of rates in [-0.9, 1], horizons from 1 to 10,000 and amounts from
  10^-6 to 10^12, and the signed errors at a fixed negative rate, which must not grow with t;
- decision D8: the bound of fractional times, mid-period timing and continuous compounding,
  measured on a seeded sample (run with `-s` to read the measurements);
- R8, decision D7: the reported discount factors, within one unit of the last representable
  digit of the value.

Every expected value comes from `scripts/reference_npv_irr.py`, `scripts/reference_time.py`
or `scripts/reference_dcf.py` (Python `decimal`, 50 digits, no code shared with the engine).
Random draws use integers only, so no binary floating-point number enters a calculation.
"""

from __future__ import annotations

import importlib.util
import random
from datetime import date, timedelta
from decimal import Context, localcontext
from decimal import Decimal as D
from pathlib import Path
from types import ModuleType
from typing import Any

import pytest
import yaml

import fairmark as fm

ROOT = Path(__file__).resolve().parents[2]


def _load(name: str) -> ModuleType:
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / f"{name}.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ref_npv = _load("reference_npv_irr")
ref_time = _load("reference_time")
ref_dcf = _load("reference_dcf")

# Comparisons of a 28-digit engine value with a 50-digit reference value.
WIDE = Context(prec=60)
SEED = 15
# R6: every present value within max(10^-24 |PV|, 10^-28) of the exact value.
R6_RELATIVE = D("1e-24")
FLOOR = D("1e-28")
# The largest decimal of the engine, 2^96 - 1, about 7.9 x 10^28.
LARGEST = D(2) ** 96 - 1
PER_YEAR = {
    "annual": 1,
    "semi_annual": 2,
    "four_monthly": 3,
    "quarterly": 4,
    "bimonthly": 6,
    "monthly": 12,
}


def r6_bound(exact: D) -> D:
    with localcontext(WIDE):
        return max(R6_RELATIVE * abs(exact), FLOOR)


def unit_of_last_digit(value: D) -> D:
    """One unit of the last digit a decimal of the engine can hold for `value` (decision D7):
    the 28th decimal place below 1, the 28th significant digit from 1 up."""
    value = abs(value)
    return FLOOR if value < 1 else D(1).scaleb(value.adjusted() + 1 - 28)


def value_of(method: str, payload: dict[str, Any]) -> dict[str, Any]:
    result: dict[str, Any] = fm.run(method, payload).raw["value"]
    return result


def amount(rng: random.Random) -> D:
    """Six significant digits between 10^-6 and 10^12."""
    return D(rng.randint(100_000, 999_999)).scaleb(rng.randint(-11, 6))


# ------------------------------------------------------------------ R6, AC7: long horizons


@pytest.mark.parametrize("periods", [50, 300])
def test_ac7_present_values_at_10_percent_meet_r6_at_every_period(periods: int) -> None:
    """Issue #175: `tvm.present_value`, 1000 a period at 10%. Each present value 1000 / 1.1^k
    and the total meet R6. Before SPEC-0015 the present value of a late period was the
    product of 1000 and a discount factor held with 28 decimal places."""
    flows = [D(1000)] * periods
    expected, total = ref_time.present_value(flows, [D("0.10")] * periods, "end_of_period")
    got = value_of(
        "tvm.present_value",
        {"cash_flows": ["1000"] * periods, "rate": "0.10", "timing": "end_of_period"},
    )
    outside = []
    with localcontext(WIDE):
        for k, exact in enumerate(expected):
            error = abs(D(got["present_values"][k]) - exact)
            if error > r6_bound(exact):
                outside.append(f"period {k + 1}: error {error:.3E}, bound {r6_bound(exact):.3E}")
        assert abs(D(got["present_value"]) - total) <= r6_bound(total)
    assert not outside, f"{len(outside)} present values outside R6, first: {outside[:3]}"


# ------------------------------------------------------------------ R6, AC8: seeded property


def draw_case(rng: random.Random) -> tuple[D, int, D]:
    """A rate in [-0.9, 1] with four decimal places, a horizon from 1 to 10,000 (as many
    short horizons as long ones) and an amount from 10^-6 to 10^12."""
    rate = D(rng.randint(-9000, 10_000)).scaleb(-4)
    digits = rng.randint(1, 4)
    horizon = rng.randint(10 ** (digits - 1), 10**digits)
    return rate, horizon, amount(rng)


def present_value_at(rate: D, value: D, horizon: int) -> D:
    """The present value of `value` at `horizon` periods, through `tvm.npv`: every other
    flow is 0."""
    flows = ["0"] * horizon + [str(value)]
    got = value_of("tvm.npv", {"rate": str(rate), "cash_flows": flows})
    return D(got["present_values"][horizon])


def test_ac8_present_values_meet_r6_on_a_seeded_sample() -> None:
    """AC8: every present value of the shared function meets R6 against the 50-digit
    reference, for rates in [-0.9, 1], horizons from 1 to 10,000 and amounts from 10^-6 to
    10^12. A draw whose exact value exceeds the decimal range is refused with `FM-E008`."""
    rng = random.Random(SEED)
    outside, checked, beyond = [], 0, 0
    for _ in range(300):
        rate, horizon, value = draw_case(rng)
        exact = ref_npv.present_value_at(rate, value, horizon)
        if abs(exact) > LARGEST:
            with pytest.raises(fm.FairmarkError) as refused:
                present_value_at(rate, value, horizon)
            assert refused.value.code == "FM-E008"
            beyond += 1
            continue
        checked += 1
        try:
            got = present_value_at(rate, value, horizon)
        except fm.FairmarkError as refused_value:
            outside.append(
                f"rate {rate}, t = {horizon}, amount {value}: {refused_value.code} for a "
                f"present value of {exact:.6E}, inside the decimal range"
            )
            continue
        with localcontext(WIDE):
            error = abs(got - exact)
            if error > r6_bound(exact):
                outside.append(
                    f"rate {rate}, t = {horizon}, amount {value}: {got} against {exact:.40E}, "
                    f"error {error:.3E}, bound {r6_bound(exact):.3E}"
                )
    # The sample holds positive and negative rates, short and long horizons.
    assert checked >= 200, (checked, beyond)
    assert not outside, f"{len(outside)} of {checked} outside R6, first: {outside[:3]}"


# The fixed negative rate of the trend test and its horizons.
TREND_RATE = D("-0.02")
TREND_HORIZON = 1200
TREND_WINDOW = 100
# An error that does not grow with t stays, on average over a window of horizons, where it
# was at the first horizons. One division rounds a 28-digit result by at most 5 x 10^-28 in
# relative terms; twice that is allowed between the two windows. The error of issue #175
# grows by 3.6 x 10^-29 a period and moves the average by 4 x 10^-26 over 1,100 periods.
TREND_LIMIT = D("1e-27")


def test_ac8_signed_errors_at_a_negative_rate_do_not_grow_with_t() -> None:
    """AC8, R6: at -2% the signed relative error of 100 / 0.98^t has no trend in t. The
    average over the horizons 1,101 to 1,200 is compared with the average over 1 to 100."""
    flows = ["100"] * (TREND_HORIZON + 1)
    got = value_of("tvm.npv", {"rate": str(TREND_RATE), "cash_flows": flows})["present_values"]
    expected = ref_npv.present_values(TREND_RATE, [D(100)] * (TREND_HORIZON + 1))
    with localcontext(WIDE):
        signed = [(D(g) - e) / e for g, e in zip(got, expected, strict=True)][1:]
        first = sum(signed[:TREND_WINDOW]) / TREND_WINDOW
        last = sum(signed[-TREND_WINDOW:]) / TREND_WINDOW
        drift = last - first
        worst = max(abs(e) for e in signed)
    print(
        f"\nSigned relative error at {TREND_RATE}: mean of t = 1..{TREND_WINDOW} {first:.3E}, "
        f"mean of the last {TREND_WINDOW} horizons up to {TREND_HORIZON} {last:.3E}, "
        f"largest {worst:.3E}"
    )
    assert worst <= R6_RELATIVE, f"largest relative error {worst:.3E}"
    assert abs(drift) <= TREND_LIMIT, (
        f"the signed relative error moves by {drift:.3E} between the first and the last "
        f"{TREND_WINDOW} horizons: it grows with t in one direction"
    )


# ------------------------------------------- decision D8: bounds measured, not assumed
#
# For fractional times, mid-period timing and continuous compounding the compounding factor
# comes from a series (`powd`, `sqrt`, `exp`). Each test below measures, on a seeded sample,
# the smallest K such that every present value is within max(K |PV|, 10^-28) of the 50-digit
# value, prints it, and compares it with a ceiling. The ceiling is the constant of R6 until
# the bound found on the engine of SPEC-0015 replaces it (decision D8); the measurements are
# recorded in specs/0015-tvm-rates-precision/golden-impact.md.
D8_CEILING = {
    "fractional times": R6_RELATIVE,
    "mid-period timing": R6_RELATIVE,
    "continuous compounding": R6_RELATIVE,
    "series functions on a factor between 0.1 and 10": R6_RELATIVE,
}


class Measure:
    """The smallest K with every error within max(K |exact|, 10^-28), and the worst case."""

    def __init__(self, family: str) -> None:
        self.family, self.worst, self.where, self.count = family, D(0), "", 0

    def add(self, got: Any, exact: D, where: str) -> None:
        with localcontext(WIDE):
            error = abs(D(str(got)) - exact)
            self.count += 1
            if error > FLOOR and error / abs(exact) > self.worst:
                self.worst, self.where = error / abs(exact), where

    def check(self) -> None:
        print(
            f"\nSPEC-0015 D8, {self.family}: {self.count} values, measured bound "
            f"max({self.worst:.2E} |v|, 1E-28), worst case {self.where or 'none above 1E-28'}"
        )
        assert self.worst <= D8_CEILING[self.family], (
            f"{self.family}: measured {self.worst:.3E} at {self.where}"
        )


START = date(2000, 1, 1)


def compounding_factor(rate: D, compounding: str, days: int) -> D:
    """The 50-digit compounding factor over `days` from 2000-01-01, Actual/365 (Fixed)."""
    t = ref_time.yf(START, START + timedelta(days=days), "act_365_fixed")
    factor: D = ref_time.growth(rate, compounding, t)
    return factor


def exact_dated(rate: D, compounding: str, days: int, value: D) -> D:
    with localcontext(WIDE):
        return value / compounding_factor(rate, compounding, days)


def dated_value(rate: D, compounding: str, days: int, value: D) -> dict[str, Any]:
    """The flow `value`, `days` after 2000-01-01, in `tvm.xnpv` (Actual/365 Fixed)."""
    flows = [
        {"date": START.isoformat(), "amount": "0"},
        {"date": (START + timedelta(days=days)).isoformat(), "amount": str(value)},
    ]
    got = value_of("tvm.xnpv", {"rate": str(rate), "compounding": compounding, "cash_flows": flows})
    flow: dict[str, Any] = got["flows"][1]
    return flow


def test_d8_bound_of_fractional_times() -> None:
    """`tvm.xnpv` with 1 to 12 compounding periods a year: amount / (1 + r/m)^(m t), t a
    number of days over 365 up to 40 years, rates from -0.5 to 1."""
    rng = random.Random(SEED + 1)
    measure = Measure("fractional times")
    for _ in range(300):
        compounding = rng.choice(sorted(PER_YEAR))
        rate = D(rng.randint(-5000, 10_000)).scaleb(-4)
        days, value = rng.randint(1, 40 * 365), amount(rng)
        exact = exact_dated(rate, compounding, days, value)
        if abs(exact) > LARGEST:
            continue
        got = dated_value(rate, compounding, days, value)
        measure.add(got["present_value"], exact, f"{compounding}, rate {rate}, {days} days")
    assert measure.count >= 250
    measure.check()


def test_d8_bound_of_continuous_compounding() -> None:
    """`tvm.xnpv` with continuous compounding: amount / e^(r t), with |r t| up to 60 (beyond
    it the value is below the precision or beyond the range: AC9 and R13)."""
    rng = random.Random(SEED + 2)
    measure = Measure("continuous compounding")
    while measure.count < 250:
        rate = D(rng.randint(-5000, 10_000)).scaleb(-4)
        days, value = rng.randint(1, 40 * 365), amount(rng)
        exact = exact_dated(rate, "continuous", days, value)
        # |r t| up to 60: the factor e^(r t) lies between e^-60 and e^60.
        factor = compounding_factor(rate, "continuous", days)
        if not D("8.8e-27") <= factor <= D("1.1e26") or abs(exact) > LARGEST:
            continue
        got = dated_value(rate, "continuous", days, value)
        measure.add(got["present_value"], exact, f"rate {rate}, {days} days")
    measure.check()


def test_d8_bound_of_mid_period_timing() -> None:
    """`tvm.present_value` and `dcf.fcff` at mid period: flow / (Π (1 + r_i) x (1 + r_k)^0.5),
    curves of 1 to 60 periods with rates from -0.3 to 0.5."""
    rng = random.Random(SEED + 3)
    measure = Measure("mid-period timing")
    for _ in range(100):
        n = rng.randint(1, 60)
        rates = [D(rng.randint(-3000, 5000)).scaleb(-4) for _ in range(n)]
        flows = [D(rng.randint(100_000, 999_999)).scaleb(rng.randint(-8, 3)) for _ in range(n)]
        expected, _ = ref_time.present_value(flows, rates, "mid_period")
        texts = {"flows": [str(f) for f in flows], "rates": [str(r) for r in rates]}
        curve = value_of(
            "tvm.present_value",
            {"cash_flows": texts["flows"], "period_rates": texts["rates"], "timing": "mid_period"},
        )
        dcf = value_of(
            "dcf.fcff",
            {
                "stages": [{"flows": texts["flows"]}],
                "wacc_per_period": texts["rates"],
                "timing": "mid_period",
            },
        )
        for k, exact in enumerate(expected):
            measure.add(curve["present_values"][k], exact, f"tvm.present_value, {k + 1} of {n}")
            measure.add(dcf["periods"][k]["present_value"], exact, f"dcf.fcff, {k + 1} of {n}")
    measure.check()


def test_d8_accuracy_of_the_series_functions() -> None:
    """The floor of the three bounds above: the reported discount factor of `tvm.xnpv` where
    it lies between 0.1 and 10, so that 28 decimal places hold 27 significant digits or more
    and the error measured is that of the series function, not of a rounding."""
    rng = random.Random(SEED + 4)
    measure = Measure("series functions on a factor between 0.1 and 10")
    while measure.count < 400:
        compounding = rng.choice([*sorted(PER_YEAR), "continuous"])
        rate = D(rng.randint(-5000, 10_000)).scaleb(-4)
        days = rng.randint(1, 40 * 365)
        factor = compounding_factor(rate, compounding, days)
        if not D("0.1") <= factor <= 10:
            continue
        got = dated_value(rate, compounding, days, D(1))
        with localcontext(WIDE):
            exact = 1 / factor
        measure.add(got["discount_factor"], exact, f"{compounding}, rate {rate}, {days} days")
    measure.check()


# ------------------------------------------------------------ R8, decision D7: discount factors

# The three reported discount factors of `dcf.fcff` that the spike of task T1 moved one unit
# of the 28th decimal place away from the 50-digit value (golden-impact.md, "For the
# auditor"): golden file and pointer.
NAMED_FACTORS = [
    (
        "terminal-gordon-rates-per-period-mid-period-terminal-rate-shift",
        "/terminal/discount_factor",
    ),
    ("terms-real-flows-nominal-rate-inflation", "/periods/3/discount_factor"),
    ("terms-real-flows-nominal-rate-inflation", "/terminal/discount_factor"),
]


@pytest.mark.parametrize(("case", "pointer"), NAMED_FACTORS)
def test_r8_named_dcf_discount_factors_equal_the_reference_at_their_last_digit(
    case: str, pointer: str
) -> None:
    """R8, rule 5 of the plan: these factors are the 50-digit value rounded to 28 decimal
    places. They are today; a factor computed as 1 divided by the rounded product of the
    period factors is one unit off (measured by task T1 on its spike)."""
    path = ROOT / "tests/golden/dcf.fcff" / f"{case}.yaml"
    payload = yaml.safe_load(path.read_text(encoding="utf-8"))["input"]
    exact = ref_dcf.dcf_fcff(payload)[pointer]
    got: Any = value_of("dcf.fcff", payload)
    for token in pointer.strip("/").split("/"):
        got = got[int(token)] if isinstance(got, list) else got[token]
    with localcontext(WIDE):
        assert abs(D(got) - exact) <= FLOOR / 2, f"{got} against {exact}"


@pytest.mark.parametrize("timing", ["end_of_period", "beginning_of_period"])
@pytest.mark.parametrize("side", ["below 1", "above 1"])
def test_r8_reported_discount_factors_are_within_one_unit_of_the_last_digit(
    timing: str, side: str
) -> None:
    """R8 as decision D7 reads it: every discount factor that `tvm.present_value` outputs is
    within one unit of the last representable digit of its value, for factors below 1
    (positive rates) and above 1 (negative rates), on curves of 1 to 60 periods. Whole periods
    only: mid-period factors hold a square root and are measured under decision D8."""
    rng = random.Random(SEED + (5 if side == "below 1" else 6))
    outside, checked, worst = [], 0, D(0)
    for _ in range(150):
        n = rng.randint(1, 60)
        low, high = (1, 5000) if side == "below 1" else (-5000, -1)
        rates = [D(rng.randint(low, high)).scaleb(-4) for _ in range(n)]
        expected = ref_time.discount_factors(rates, timing)
        got = value_of(
            "tvm.present_value",
            {"cash_flows": ["1"] * n, "period_rates": [str(r) for r in rates], "timing": timing},
        )["discount_factors"]
        with localcontext(WIDE):
            for k, exact in enumerate(expected):
                units = abs(D(got[k]) - exact) / unit_of_last_digit(exact)
                checked += 1
                worst = max(worst, units)
                if units > 1:
                    outside.append(f"period {k + 1} of {n}: {got[k]}, {units:.2f} units")
    print(f"\nSPEC-0015 R8, {timing}, factors {side}: {checked} factors, worst {worst:.2f} units")
    assert not outside, (
        f"{len(outside)} of {checked} reported factors are more than one unit of the last "
        f"digit from the 50-digit value, worst {worst:.2f} units, first: {outside[:3]}"
    )


def test_r8_reported_discount_factors_of_a_long_flat_curve() -> None:
    """R8 on the curve of AC7: 300 periods at 10%, every reported factor 1 / 1.1^k within one
    unit of the 28th decimal place."""
    expected = ref_time.discount_factors([D("0.10")] * 300, "end_of_period")
    got = value_of(
        "tvm.present_value",
        {"cash_flows": ["1000"] * 300, "rate": "0.10", "timing": "end_of_period"},
    )["discount_factors"]
    with localcontext(WIDE):
        units = [abs(D(g) - e) / FLOOR for g, e in zip(got, expected, strict=True)]
    outside = [f"period {k + 1}: {u:.2f} units" for k, u in enumerate(units) if u > 1]
    assert not outside, f"{len(outside)} of 300 factors, worst {max(units):.2f}: {outside[:3]}"
