"""Present values against the independent 50-digit references (SPEC-0015 R6 to R8, AC7, AC8).

The golden cases pin single points. These tests check a requirement over a range of inputs:

- R6, AC7: 1000 a period at 10% over 50 and 300 periods, every present value correctly
  rounded and the total within R6;
- R6, AC8: a seeded sample of rates in [-0.9, 1], horizons from 1 to 10,000 and amounts from
  10^-6 to 10^12, every present value correctly rounded, and the signed errors at a fixed
  negative rate, which must not grow with t;
- decision D8 as amended by ADR 0019: fractional times and continuous compounding within one
  unit of the last representable digit, mid-period timing within half a unit, measured on a
  seeded sample (run with `-s` to read the measurements);
- R8, decisions D7 and D11: the reported discount factors, the correctly rounded value for
  whole periods and the correctly rounded square root at mid period; within one unit for
  fractional times and continuous compounding.

"Correctly rounded" is the nearest decimal of the engine (at most 28 places, a mantissa of 96
bits), a tie to the even last digit (decision D12): `round_once` and `round_root` of
`scripts/reference_wide.py`, on the exact rational value or the exact integer comparison of a
square root. The other expected values come from `scripts/reference_npv_irr.py`,
`scripts/reference_time.py` or `scripts/reference_dcf.py` (Python `decimal`, 50 digits). No
reference shares code with the engine. Random draws use integers only, so no binary
floating-point number enters a calculation.
"""

from __future__ import annotations

import importlib.util
import random
from datetime import date, timedelta
from decimal import Context, localcontext
from decimal import Decimal as D
from fractions import Fraction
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
ref_wide = _load("reference_wide")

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


def correctly_rounded(exact: Fraction) -> D:
    """The decimal of the engine nearest to `exact`, a tie to the even last digit (decision
    D12); 0 for a value nearer to zero than to any other decimal (R7)."""
    text = ref_wide.round_once(exact.numerator, exact.denominator)
    assert text != ref_wide.BEYOND, f"{exact} is beyond the decimal range"
    return D(0) if text == ref_wide.BELOW else D(text)


def correctly_rounded_root(radicand: Fraction) -> D:
    """The decimal of the engine nearest to the square root of `radicand`, decided on
    integers (`round_root` of `scripts/reference_wide.py`)."""
    text = ref_wide.round_root(1, radicand.numerator, radicand.denominator)
    assert text != ref_wide.BEYOND, f"the root of {radicand} is beyond the decimal range"
    return D(0) if text == ref_wide.BELOW else D(text)


def units_off(got: Any, exact: Fraction | D) -> Fraction:
    """The distance of an engine value from the exact value, in units of the last
    representable digit of the exact value: 10^-s for the largest scale s of at most 28 at
    which it fits 96 bits."""
    exact = Fraction(exact)
    unit: Fraction = ref_wide.unit_in_the_last_place(exact)
    return abs(Fraction(D(str(got))) - exact) / unit


def units_text(units: Fraction) -> str:
    """A number of units for a message, with two decimals, without binary floating point."""
    with localcontext(WIDE):
        return f"{D(units.numerator) / D(units.denominator):.2f}"


def exact_present_value(rate: D, value: D, horizon: int) -> Fraction:
    """`value / (1 + rate)^horizon` as an exact rational number."""
    return Fraction(value) / (1 + Fraction(rate)) ** horizon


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
    is the correctly rounded value (R6, AC7) and the total meets R6. Before SPEC-0015 the
    present value of a late period was the product of 1000 and a discount factor held with
    28 decimal places."""
    flows = [D(1000)] * periods
    expected, total = ref_time.present_value(flows, [D("0.10")] * periods, "end_of_period")
    got = value_of(
        "tvm.present_value",
        {"cash_flows": ["1000"] * periods, "rate": "0.10", "timing": "end_of_period"},
    )
    outside, not_rounded = [], []
    with localcontext(WIDE):
        for k, exact in enumerate(expected):
            error = abs(D(got["present_values"][k]) - exact)
            if error > r6_bound(exact):
                outside.append(f"period {k + 1}: error {error:.3E}, bound {r6_bound(exact):.3E}")
        total_error = abs(D(got["present_value"]) - total)
    for k in range(periods):
        rational = exact_present_value(D("0.10"), D(1000), k + 1)
        if D(got["present_values"][k]) != correctly_rounded(rational):
            not_rounded.append(
                f"period {k + 1}: {got['present_values'][k]}, "
                f"{units_text(units_off(got['present_values'][k], rational))} units"
            )
    # The half unit implies R6; it is asserted first, as the criterion of AC7.
    assert not not_rounded, (
        f"{len(not_rounded)} of {periods} present values are not the correctly rounded value, "
        f"first: {not_rounded[:3]}"
    )
    assert not outside, f"{len(outside)} present values outside R6, first: {outside[:3]}"
    with localcontext(WIDE):
        assert total_error <= r6_bound(total), f"total: error {total_error:.3E}"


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
    """AC8: every present value of the shared function at whole periods is the correctly
    rounded value, at most half a unit of its last representable digit from the exact value,
    and meets R6 against the 50-digit reference, for rates in [-0.9, 1], horizons from 1 to
    10,000 and amounts from 10^-6 to 10^12. A draw whose exact value exceeds the decimal
    range is refused with `FM-E008`."""
    rng = random.Random(SEED)
    outside, not_rounded, checked, beyond = [], [], 0, 0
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
        rational = exact_present_value(rate, value, horizon)
        if got != correctly_rounded(rational):
            not_rounded.append(
                f"rate {rate}, t = {horizon}, amount {value}: {got} against "
                f"{correctly_rounded(rational)}, {units_text(units_off(got, rational))} units"
            )
    # The sample holds positive and negative rates, short and long horizons.
    assert checked >= 200, (checked, beyond)
    # The half unit implies R6; it is asserted first, as the criterion of AC8.
    assert not not_rounded, (
        f"{len(not_rounded)} of {checked} are not the correctly rounded value, first: "
        f"{not_rounded[:3]}"
    )
    assert not outside, f"{len(outside)} of {checked} outside R6, first: {outside[:3]}"


# The fixed negative rate of the trend test and its horizons.
TREND_RATE = D("-0.02")
TREND_HORIZON = 1200
TREND_WINDOW = 100
# An error that does not grow with t stays, on average over a window of horizons, where it
# was at the first horizons. The error of issue #175 grows by 3.6 x 10^-29 a period and moves
# the average by 4 x 10^-26 over 1,100 periods. The limit is twice the half unit of a value
# with 28 significant digits (5 x 10^-28 in relative terms): with every value correctly
# rounded, each mean lies within that half unit, and two means differ by at most 10^-27.
TREND_LIMIT = D("1e-27")


def test_ac8_signed_errors_at_a_negative_rate_do_not_grow_with_t() -> None:
    """AC8, R6: at -2% the signed relative error of 100 / 0.98^t has no trend in t. The
    average over the horizons 1,101 to 1,200 is compared with the average over 1 to 100.

    This is a consequence of the criterion of AC8, not the criterion: each value is also
    asserted correctly rounded. `TREND_LIMIT`, 10^-27, is twice the half unit of a value
    with 28 significant digits, 5 x 10^-28 in relative terms: each value 100 / 0.98^t is at
    least 100 and holds 28 significant digits or more, so each mean of correctly rounded
    values lies within 5 x 10^-28 of zero, and two means differ by at most 10^-27."""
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
    not_rounded = [
        f"t = {t}: {g}"
        for t, g in enumerate(got)
        if D(g) != correctly_rounded(exact_present_value(TREND_RATE, D(100), t))
    ]
    assert worst <= R6_RELATIVE, f"largest relative error {worst:.3E}"
    assert not not_rounded, (
        f"{len(not_rounded)} of {len(got)} present values are not the correctly rounded value, "
        f"first: {not_rounded[:3]}"
    )
    assert abs(drift) <= TREND_LIMIT, (
        f"the signed relative error moves by {drift:.3E} between the first and the last "
        f"{TREND_WINDOW} horizons: it grows with t in one direction"
    )


# ------------------------------- decision D8: the guarantee of each class, measured
#
# For fractional times and continuous compounding the compounding factor is a series of
# class 3 (ADR 0019 P1, decision D11): every value is within one unit of its last
# representable digit, one of the two decimals next to the exact value. Mid-period timing
# holds a square root, class 2: every value is correctly rounded, within half a unit. Each
# test below measures, on a seeded sample, the largest distance from the 50-digit value in
# units of the last representable digit, prints it, and compares it with the guarantee of
# its class (decision D8 as amended: the measurement checks the guarantee, it is not the
# promise). The measurements are recorded in specs/0015-tvm-rates-precision/golden-impact.md.
D8_CEILING = {
    "fractional times": Fraction(1),
    "mid-period timing": Fraction(1, 2),
    "continuous compounding": Fraction(1),
    "series of wide on a factor between 0.1 and 10": Fraction(1),
}


class Measure:
    """The largest distance from the exact value in units of the last representable digit,
    and the worst case."""

    def __init__(self, family: str) -> None:
        self.family, self.worst, self.where, self.count = family, Fraction(0), "", 0

    def add(self, got: Any, exact: D, where: str) -> None:
        units = units_off(got, exact)
        self.count += 1
        if units > self.worst:
            self.worst, self.where = units, where

    def check(self) -> None:
        print(
            f"\nSPEC-0015 D8, {self.family}: {self.count} values, largest distance "
            f"{units_text(self.worst)} units of the last representable digit, worst case "
            f"{self.where or 'none'}"
        )
        assert self.worst <= D8_CEILING[self.family], (
            f"{self.family}: {units_text(self.worst)} units at {self.where}, guarantee "
            f"{units_text(D8_CEILING[self.family])}"
        )


def test_d8_measure_counts_units_of_the_last_representable_digit() -> None:
    """The unit of the measure: 10^-28 up to about 7.9, then one place fewer for each power
    of ten, as a decimal of 96 bits holds it; the ceiling of mid-period timing refuses one
    unit."""
    for exact, got in [
        ("0.5", "0.5000000000000000000000000001"),
        ("7", "7.0000000000000000000000000001"),
        ("8", "8.000000000000000000000000001"),
        ("123.5", "123.50000000000000000000000001"),
    ]:
        assert units_off(D(got), D(exact)) == 1, (exact, got)
    measure = Measure("mid-period timing")
    measure.add(D("0.5000000000000000000000000001"), D("0.5"), "one unit")
    with pytest.raises(AssertionError):
        measure.check()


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
    number of days over 365 up to 40 years, rates from -0.5 to 1. Class 3: within one unit
    of the last representable digit."""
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
    it the value is below the precision or beyond the range: AC9 and R13). Class 3: within
    one unit of the last representable digit."""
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
    curves of 1 to 60 periods with rates from -0.3 to 0.5. Class 2: the correctly rounded
    value, within half a unit of the last representable digit."""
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


def test_d8_accuracy_of_the_series_of_wide() -> None:
    """R8 for a series (decisions D7 and D11): the reported discount factor of `tvm.xnpv`,
    computed by the logarithm and the exponential of `wide.rs` at a fixed width and a fixed
    number of terms, is within one unit of its last representable digit. Sampled where the
    factor lies between 0.1 and 10, so that the distance measured is that of the series and
    not of the precision of a factor far below 1."""
    rng = random.Random(SEED + 4)
    measure = Measure("series of wide on a factor between 0.1 and 10")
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
    """R8, rule 4 of plan section B: these factors are the 50-digit value rounded to 28
    decimal places, the correctly rounded value. They are today; a factor computed as 1
    divided by the rounded product of the period factors is one unit off (measured by task
    T1 on its spike)."""
    path = ROOT / "tests/golden/dcf.fcff" / f"{case}.yaml"
    payload = yaml.safe_load(path.read_text(encoding="utf-8"))["input"]
    exact = ref_dcf.dcf_fcff(payload)[pointer]
    got: Any = value_of("dcf.fcff", payload)
    for token in pointer.strip("/").split("/"):
        got = got[int(token)] if isinstance(got, list) else got[token]
    with localcontext(WIDE):
        assert abs(D(got) - exact) <= FLOOR / 2, f"{got} against {exact}"


def exact_discount_factor(rates: list[D], k: int, timing: str) -> D:
    """The correctly rounded discount factor of period `k` (from 0) of a curve: 1 divided by
    the product of the period bases up to the period (end), before it (beginning), or before
    it times the square root of the base of the period (mid period, the correctly rounded
    square root of the exact radicand)."""
    before = Fraction(1)
    for rate in rates[:k]:
        before *= 1 + Fraction(rate)
    base = 1 + Fraction(rates[k])
    if timing == "end_of_period":
        return correctly_rounded(1 / (before * base))
    if timing == "beginning_of_period":
        return correctly_rounded(1 / before)
    return correctly_rounded_root(1 / (before * before * base))


@pytest.mark.parametrize("timing", ["end_of_period", "beginning_of_period", "mid_period"])
@pytest.mark.parametrize("side", ["below 1", "above 1"])
def test_r8_reported_discount_factors_are_correctly_rounded(timing: str, side: str) -> None:
    """R8 as decisions D7 and D11 read it: every discount factor that `tvm.present_value`
    outputs at whole periods is the correctly rounded value of 1 divided by the product of
    the period bases, and at mid period the correctly rounded square root of the exact
    radicand: at most half a unit of the last representable digit, a tie to the even digit.
    Factors below 1 (positive rates) and above 1 (negative rates), curves of 1 to 60
    periods."""
    rng = random.Random(SEED + (5 if side == "below 1" else 6))
    outside, checked, worst = [], 0, Fraction(0)
    for _ in range(150):
        n = rng.randint(1, 60)
        low, high = (1, 5000) if side == "below 1" else (-5000, -1)
        rates = [D(rng.randint(low, high)).scaleb(-4) for _ in range(n)]
        got = value_of(
            "tvm.present_value",
            {"cash_flows": ["1"] * n, "period_rates": [str(r) for r in rates], "timing": timing},
        )["discount_factors"]
        for k in range(n):
            expected = exact_discount_factor(rates, k, timing)
            checked += 1
            if D(got[k]) != expected:
                units = units_off(got[k], expected)
                worst = max(worst, units)
                outside.append(f"period {k + 1} of {n}: {got[k]}, want {expected}")
    print(
        f"\nSPEC-0015 R8, {timing}, factors {side}: {checked} factors, {len(outside)} not "
        f"correctly rounded, largest distance from the rounded value {units_text(worst)} units"
    )
    assert not outside, (
        f"{len(outside)} of {checked} reported factors are not the correctly rounded value, "
        f"first: {outside[:3]}"
    )


def test_r8_reported_discount_factors_of_a_long_flat_curve() -> None:
    """R8 on the curve of AC7: 300 periods at 10%, every reported factor the correctly
    rounded value of 1 / 1.1^k."""
    got = value_of(
        "tvm.present_value",
        {"cash_flows": ["1000"] * 300, "rate": "0.10", "timing": "end_of_period"},
    )["discount_factors"]
    outside = [
        f"period {k + 1}: {g}"
        for k, g in enumerate(got)
        if D(g) != correctly_rounded(exact_present_value(D("0.10"), D(1), k + 1))
    ]
    assert not outside, f"{len(outside)} of 300 factors, first: {outside[:3]}"
