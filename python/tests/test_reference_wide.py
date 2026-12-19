"""The reference of the wide arithmetic, `scripts/reference_wide.py` (SPEC-0015 T8a to T8d).

The wide arithmetic of the core is `pub(crate)`: no adapter reaches it, so it is compared with
the reference in Rust (`crates/fairmark-core/tests/wide.rs`), on vectors that the reference
writes under `crates/fairmark-core/tests/fixtures/wide/`. These tests hold the other half:
the committed vectors are the ones the reference writes, and the reference agrees with itself
and with the laws of the operations.
"""

from __future__ import annotations

import importlib.util
from decimal import Decimal as D
from decimal import localcontext
from fractions import Fraction
from pathlib import Path
from typing import Any

import pytest

ROOT = Path(__file__).resolve().parents[2]


def _load(name: str) -> Any:
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / f"{name}.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ref = _load("reference_wide")
npv_ref = _load("reference_npv_irr")
time_ref = _load("reference_time")


@pytest.mark.parametrize("name", sorted(ref.FILES))
def test_the_committed_vectors_are_those_of_the_reference(name: str) -> None:
    committed = (ref.FIXTURES / name).read_text(encoding="utf-8")
    assert committed == ref.FILES[name](), f"{name} is stale: run python scripts/reference_wide.py"


def test_the_generator_and_the_hash_are_the_published_ones() -> None:
    # First outputs of splitmix64 from the state 0 (Steele, Lea and Flood, 2014), and the
    # FNV-1a hash of "a": the Rust test asserts the same constants.
    rng = ref.SplitMix64(0)
    assert rng.next() == 0xE220A8397B1DCDAF
    assert rng.next() == 0x6E789E6AA1B965F4
    assert ref.fnv1a64("a") == 0xAF63DC4C8601EC8C


def test_operands_have_the_size_their_name_states() -> None:
    assert ref.random_integer(0, 7) == 0
    for bits in (1, 2, 63, 64, 65, 127, 128, 129, 1000, 100_000):
        assert ref.random_integer(bits, bits).bit_length() == bits
    assert ref.operand("h:ff") == 255
    assert ref.operand("r:64:3") == ref.random_integer(64, 3)
    assert ref.operand("p:5:9") == ref.pattern_integer(5, 9)
    assert ref.pattern_integer(5, 9) < 1 << 320
    assert ref.shown(1 << 511) == f"{1 << 511:x}"
    assert ref.shown(1 << 512).startswith("d:513:")


def test_t8a_sample_reaches_100000_bits_and_every_branch_of_the_division() -> None:
    specs = ref.integer_specs()
    assert len(specs) >= 300
    operands = [(ref.operand(a), ref.operand(b)) for a, b in specs]
    assert max(a.bit_length() for a, _ in operands) == 100_000
    assert any(b == 0 for _, b in operands)
    assert any(a < b for a, b in operands)
    assert any(a == b for a, b in operands)
    # Divisors of one limb and of several, quotients of one limb and of several.
    assert any(0 < b < 1 << 64 for _, b in operands)
    assert any(b >= 1 << 64 and a // b >= 1 << 64 for a, b in operands if b)
    for a, b in operands:
        if b:
            quotient, remainder = divmod(a, b)
            assert quotient * b + remainder == a
            assert 0 <= remainder < b


# ------------------------------------------------------------------ T8b: rational operations


def _rational_lines() -> list[list[str]]:
    text = (ref.FIXTURES / "rational.txt").read_text(encoding="utf-8")
    return [line.split(" ") for line in text.splitlines() if not line.startswith("#")]


def test_t8b_the_one_rounding_goes_to_the_nearest_decimal_and_to_even_on_a_tie() -> None:
    unit = 10**28
    assert ref.round_once(1, 2 * unit) == ref.BELOW  # 0.5 units of the 28th place
    assert ref.round_once(3, 2 * unit) == "0.0000000000000000000000000002"
    assert ref.round_once(5, 2 * unit) == "0.0000000000000000000000000002"
    assert ref.round_once(-7, 2 * unit) == "-0.0000000000000000000000000004"
    assert ref.round_once(5001, 10000 * unit) == "0.0000000000000000000000000001"
    assert ref.round_once(1, 3) == "0.3333333333333333333333333333"
    assert ref.round_once(2, 3) == "0.6666666666666666666666666667"
    assert ref.round_once(0, 7) == "0"
    assert ref.round_once(1050, 1000) == "1.05"
    # 29 digits fit only up to 2^96 - 1: a tie above the largest mantissa leaves the range.
    top = ref.MAX_MANTISSA
    assert ref.round_once(top) == "79228162514264337593543950335"
    assert ref.round_once(2 * top + 1, 2) == ref.BEYOND
    assert ref.round_once(2 * top - 1, 2) == "79228162514264337593543950334"
    assert ref.round_once(top + 1) == ref.BEYOND
    # Past 2^96 - 1 at 28 places the value keeps 27: 7.9228162514264337593543950336 rounds
    # at the 27th place.
    assert ref.round_once(top + 1, unit) == "7.922816251426433759354395034"
    assert ref.unit_in_the_last_place(Fraction(top, unit)) == Fraction(1, unit)
    assert ref.unit_in_the_last_place(Fraction(top + 1, unit)) == Fraction(1, 10**27)
    assert ref.unit_in_the_last_place(Fraction(top)) == 1


def test_t8b_sample_covers_the_rates_the_horizons_and_the_three_outcomes() -> None:
    lines = _rational_lines()
    kinds = {kind: [f for f in lines if f[0] == kind] for kind in ("base", "power", "pv")}
    rates = [Fraction(f[2] if f[0] == "pv" else f[1]) for fs in kinds.values() for f in fs]
    assert min(rates) < Fraction(-8, 10) and max(rates) > Fraction(9, 10)
    assert all(Fraction(-9, 10) <= r <= 1 for r in rates)
    assert {f[2] for f in kinds["base"]} == {str(m) for m in ref.COMPOUNDINGS}
    assert max(int(f[3]) for f in kinds["power"]) == 10_000
    assert max(int(f[4]) for f in kinds["pv"]) == 10_000
    for kind in ("power", "pv"):
        outcomes = {f[-1] if f[-1] in (ref.BELOW, ref.BEYOND) else "value" for f in kinds[kind]}
        assert outcomes == {ref.BELOW, ref.BEYOND, "value"}
        long = [f for f in kinds[kind] if int(f[-2]) >= 5_000 and f[-1][0] in "-0123456789"]
        assert len(long) >= 8, kind
    amounts = [abs(Fraction(f[1])) for f in kinds["pv"]]
    assert min(amounts) < Fraction(1, 10**5) and max(amounts) > 10**11
    assert sum(1 for f in lines if f[0] == "product") >= 30
    assert max(len(f) - 2 for f in lines if f[0] == "product") >= 200


def test_t8b_expected_values_are_within_half_a_unit_of_the_50_digit_reference() -> None:
    """The vectors come from exact fractions. The 50-digit references, written before this
    task with the `decimal` module, must agree with them: at most half a unit of the last
    representable digit, plus the 50-digit rounding of the reference itself."""
    checked = {"base": 0, "power": 0, "pv": 0}
    for f in _rational_lines():
        if f[0] not in checked or f[-1] in (ref.BELOW, ref.BEYOND):
            continue
        with localcontext() as ctx:
            ctx.prec = 50
            if f[0] == "base":
                at_50_digits = 1 + D(f[1]) / int(f[2])
            elif f[0] == "power":
                at_50_digits = (1 + D(f[1]) / int(f[2])) ** int(f[3])
            elif f[3] == "1":
                at_50_digits = npv_ref.present_value_at(D(f[2]), D(f[1]), int(f[4]))
            else:
                at_50_digits = D(f[1]) / (1 + D(f[2]) / int(f[3])) ** int(f[4])
        reference = Fraction(at_50_digits)
        expected = Fraction(f[-1])
        # A power of 50-digit steps carries the rounding of each step: 10^-45 of the value
        # is far above it and far below half a unit of a 29-digit result.
        allowed = ref.unit_in_the_last_place(expected) / 2 + abs(reference) / 10**45
        assert abs(expected - reference) <= allowed, f
        checked[f[0]] += 1
    assert checked["base"] >= 200 and checked["power"] >= 100 and checked["pv"] >= 150


# ------------------------------------------------------------------ T8c: square root


def _sqrt_lines(kind: str) -> list[list[str]]:
    text = (ref.FIXTURES / "sqrt.txt").read_text(encoding="utf-8")
    return [f for f in (line.split(" ") for line in text.splitlines()) if f[0] == kind]


def test_t8c_a_root_is_rounded_once_and_a_tie_goes_to_even() -> None:
    unit = 10**28
    assert ref.round_root(1, 9, 4) == "1.5"
    assert ref.round_root(-1, 9, 4) == "-1.5"
    assert ref.round_root(1, 2, 1) == "1.4142135623730950488016887242"
    assert ref.round_root(1, 0, 5) == "0"
    # Ties: the root ends in exactly one half of a unit of the 28th place.
    assert ref.round_root(1, 1, 4 * unit**2) == ref.BELOW
    assert ref.round_root(1, 9, 4 * unit**2) == "0.0000000000000000000000000002"
    assert ref.round_root(1, 25, 4 * unit**2) == "0.0000000000000000000000000002"
    assert ref.round_root(1, 49, 4 * unit**2) == "0.0000000000000000000000000004"
    assert ref.round_root(1, (2 * ref.MAX_MANTISSA + 1) ** 2, 4) == ref.BEYOND
    assert ref.round_root(1, (2 * ref.MAX_MANTISSA - 1) ** 2, 4) == (
        "79228162514264337593543950334"
    )


def test_t8c_sample_covers_curves_of_1_to_300_periods_and_the_three_outcomes() -> None:
    curves = _sqrt_lines("mid")
    lengths = {len(f) - 4 for f in curves}
    assert set(range(1, 31)) <= lengths and max(lengths) == 300
    for column in (2, 3):
        outcomes = {f[column] if f[column] in (ref.BELOW, ref.BEYOND) else "value" for f in curves}
        assert outcomes == {ref.BELOW, ref.BEYOND, "value"}
    assert len(_sqrt_lines("scaled")) >= 350
    assert len(_sqrt_lines("isqrt")) >= 600


def test_t8c_expected_roots_are_within_half_a_unit_of_the_50_digit_value() -> None:
    """The vectors decide the rounding of a root on integers. The `decimal` module, at 60
    digits so that a curve of 300 periods keeps 50, must agree within half a unit of the
    last representable digit."""
    checked = 0

    def agrees(expected_text: str, at_60_digits: D) -> None:
        expected, reference = Fraction(expected_text), Fraction(at_60_digits)
        allowed = ref.unit_in_the_last_place(expected) / 2 + abs(reference) / 10**50
        assert abs(expected - reference) <= allowed, (expected_text, at_60_digits)

    with localcontext() as ctx:
        ctx.prec = 60
        for f in _sqrt_lines("scaled"):
            if f[3] not in (ref.BELOW, ref.BEYOND):
                agrees(f[3], D(f[2]) * D(f[1]).sqrt())
                checked += 1
        for f in _sqrt_lines("mid"):
            factor = D(1)
            for rate in f[4:-1]:
                factor *= 1 + D(rate)
            factor *= (1 + D(f[-1])).sqrt()
            if f[2] not in (ref.BELOW, ref.BEYOND):
                agrees(f[2], 1 / factor)
                checked += 1
            if f[3] not in (ref.BELOW, ref.BEYOND):
                agrees(f[3], D(f[1]) / factor)
                checked += 1
    assert checked >= 600


# ------------------------------------------------------------------ T8d: series


def _series_lines(kind: str) -> list[list[str]]:
    text = (ref.FIXTURES / "series.txt").read_text(encoding="utf-8")
    return [f for f in (line.split(" ") for line in text.splitlines()) if f[0] == kind]


def test_t8d_the_constant_of_the_reduction_is_ln_2() -> None:
    mantissa = ref.ln2_mantissa()
    assert mantissa.bit_length() == 256
    # ln 2 = 0.B17217F7D1CF79AB... in hexadecimal (Knuth, volume 2, appendix A, table 2).
    assert f"{mantissa:x}".startswith("b17217f7d1cf79abc9e3b398")
    assert _series_lines("ln2") == [["ln2", f"{mantissa:x}"]]


def test_t8d_neighbours_are_the_two_decimals_next_to_a_value() -> None:
    assert ref.neighbours(D("0")) == ("0", "0", "0")
    assert ref.neighbours(D("2")) == ("2", "2", "2")
    assert ref.neighbours(D("-1.5")) == ("-1.5", "-1.5", "-1.5")
    assert ref.neighbours(D("0.33333333333333333333333333334")) == (
        "0.3333333333333333333333333333",
        "0.3333333333333333333333333334",
        "0.3333333333333333333333333333",
    )
    assert ref.neighbours(D("-0.33333333333333333333333333337")) == (
        "-0.3333333333333333333333333333",
        "-0.3333333333333333333333333334",
        "-0.3333333333333333333333333334",
    )
    unit = "0.0000000000000000000000000001"
    assert ref.neighbours(D("4e-29")) == (ref.BELOW, unit, ref.BELOW)
    assert ref.neighbours(D("6e-29")) == (ref.BELOW, unit, unit)
    assert ref.neighbours(D("1e-500")) == (ref.BELOW, unit, ref.BELOW)
    assert ref.neighbours(D("1e60")) == (ref.BEYOND, ref.BEYOND, ref.BEYOND)
    top = "79228162514264337593543950335"
    assert ref.neighbours(D(top + ".25")) == (top, ref.BEYOND, top)
    assert ref.neighbours(D("79228162514264337593543950336")) == (ref.BEYOND,) * 3
    # At 29 digits the last place moves: next to 7.92281625142643375935439503351 are a decimal
    # of 28 places below and one of 27 places above.
    assert ref.neighbours(D("7.92281625142643375935439503351")) == (
        "7.9228162514264337593543950335",
        "7.922816251426433759354395034",
        "7.9228162514264337593543950335",
    )


def test_t8d_sample_covers_the_families_measured_by_t4() -> None:
    dated = _series_lines("dated")
    fractional = [f for f in dated if f[3] != "0"]
    continuous = [f for f in dated if f[3] == "0"]
    assert len(fractional) >= 500 and len(continuous) >= 250
    assert {f[3] for f in fractional} == {str(m) for m in ref.COMPOUNDINGS}
    days = [int(f[4]) for f in fractional]
    assert min(days) < 100 and max(days) > 14_000  # 1 day to 40 years
    rates = [Fraction(f[2]) for f in fractional]
    assert min(rates) < Fraction(-4, 10) and max(rates) > Fraction(9, 10)
    exponents = [Fraction(f[2]) * int(f[4]) / int(f[5]) for f in continuous]
    assert min(exponents) < -50 and max(exponents) > 50 and max(map(abs, exponents)) <= 60
    assert len(_series_lines("ln")) >= 300
    assert len(_series_lines("exp")) >= 290
    assert len(_series_lines("pow")) >= 200
    assert len(_series_lines("tight")) >= 200


def test_t8d_the_50_digit_reference_lies_between_the_two_neighbours() -> None:
    """`scripts/reference_time.py`, the 50-digit reference of the dated present values,
    against the vectors of the series: its value lies between the two decimals a result
    within one unit may take."""
    names = {m: name for name, m in time_ref.M.items()}
    checked = 0
    for f in _series_lines("dated"):
        amount, rate, m, days, year = D(f[1]), D(f[2]), int(f[3]), int(f[4]), int(f[5])
        with localcontext() as ctx:
            ctx.prec = 50
            growth = time_ref.growth(rate, "continuous" if m == 0 else names[m], D(days) / year)
            values = [(1 / growth, f[6], f[7]), (amount / growth, f[9], f[10])]
        for value, towards, away in values:
            reference = abs(Fraction(value))
            slack = reference / 10**44
            if towards not in (ref.BELOW, ref.BEYOND):
                assert abs(Fraction(towards)) <= reference + slack, f
            if away not in (ref.BELOW, ref.BEYOND):
                assert reference - slack <= abs(Fraction(away)), f
            if towards == ref.BEYOND:
                assert reference > ref.MAX_MANTISSA, f
            checked += 1
    assert checked >= 1500
