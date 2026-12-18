"""Terminal value methods (SPEC-0006) against the independent reference scripts/reference_tv.py.

The golden cases pin single points; these grids check that the engine and the 50-digit
reference agree across a range of inputs, and the properties of AC2 to AC5.
"""

from __future__ import annotations

import importlib.util
import random
from decimal import Context, localcontext
from decimal import Decimal as D
from itertools import product
from pathlib import Path
from typing import Any

import pytest

import fairmark as fm

ROOT = Path(__file__).resolve().parents[2]
_spec = importlib.util.spec_from_file_location("ref_tv", ROOT / "scripts/reference_tv.py")
assert _spec and _spec.loader
ref = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ref)

TOL = D("1e-20")
RATES = ["0.06", "0.085", "0.1", "0.13"]
GROWTHS = ["-0.01", "0", "0.015", "0.03"]


@pytest.mark.parametrize(("rate", "growth"), list(product(RATES, GROWTHS)))
def test_gordon_and_value_driver_match_the_reference(rate: str, growth: str) -> None:
    r, g = D(rate), D(growth)
    tv = fm.tv.gordon(rate, growth, last_flow="123.45").terminal_value
    assert abs(tv - ref.gordon(r, g, last_flow=D("123.45"))) <= TOL
    for ronic in ["0.05", "0.1", "0.2"]:
        tv = fm.tv.value_driver("80", growth, ronic, rate).terminal_value
        assert abs(tv - ref.value_driver(D(80), g, D(ronic), r)) <= TOL


@pytest.mark.parametrize("growth", GROWTHS)
def test_ac2_ronic_equal_to_rate_makes_growth_irrelevant(growth: str) -> None:
    assert fm.tv.value_driver("100", growth, "0.1", "0.1").terminal_value == D(1000)


@pytest.mark.parametrize(("rate", "growth"), list(product(RATES, GROWTHS)))
def test_ac3_h_model_with_equal_growths_is_gordon(rate: str, growth: str) -> None:
    h = fm.tv.h_model("100", growth, growth, "4", rate).terminal_value
    gordon = fm.tv.gordon(rate, growth, last_flow="100").terminal_value
    assert abs(h - gordon) <= TOL
    h = fm.tv.h_model("100", "0.09", growth, "3.5", rate).terminal_value
    assert abs(h - ref.h_model(D(100), D("0.09"), D(growth), D("3.5"), D(rate))) <= TOL


@pytest.mark.parametrize("rate", RATES)
def test_ac4_implied_growth_fed_back_into_gordon(rate: str) -> None:
    exit_tv = fm.tv.exit_multiple("7", "ebitda", "150", rate=rate, next_flow="64")
    assert abs(exit_tv.implied_growth - ref.implied_growth(D(rate), D(64), D(1050))) <= TOL
    gordon = fm.tv.gordon(rate, exit_tv.implied_growth, next_flow="64")
    assert abs(gordon.terminal_value - exit_tv.terminal_value) <= D("1e-18")


@pytest.mark.parametrize(("rate", "periods"), list(product(RATES, [1, 7, 40])))
def test_limited_horizon_matches_the_term_by_term_sum(rate: str, periods: int) -> None:
    result = fm.tv.limited_horizon("100", rate, periods, growth="0.02", residual_value="250")
    total, flows, residual = ref.limited_horizon(D(100), D(rate), periods, D("0.02"), D(250))
    assert abs(result.terminal_value - total) <= TOL
    assert abs(result.flows_value - flows) <= TOL
    assert abs(result.residual_value_discounted - residual) <= TOL


@pytest.mark.parametrize("rate", RATES)
def test_ac5_long_horizon_converges_to_the_perpetuity(rate: str) -> None:
    finite = fm.tv.limited_horizon("100", rate, 10000).terminal_value
    perpetual = fm.tv.normalised_income("100", rate, "enterprise").terminal_value
    assert abs(finite - perpetual) <= TOL


def test_compare_equals_each_technique_run_alone() -> None:
    result = fm.tv.compare(
        "0.1",
        "enterprise",
        [
            {"tv.gordon": {"growth": "0.02", "last_flow": "100"}},
            {
                "tv.normalised_income": {
                    "income": "95",
                    "capitalisation_rate": "0.11",
                    "basis": "enterprise",
                }
            },
        ],
        growth_cap="0.03",
    )
    values = [D(r["terminal_value"]) for r in result.value["results"]]
    assert values[0] == fm.tv.gordon("0.1", "0.02", last_flow="100").terminal_value
    assert values[1] == fm.tv.normalised_income("95", "0.11", "enterprise").terminal_value


def test_liquidation_accepts_label_pairs() -> None:
    pairs = fm.tv.liquidation(
        [("Lot", 500), ("Lot", 300)], [("Suppliers", 100)], [], 0, "enterprise"
    )
    mapping = fm.tv.liquidation({"Lot": 800}, {"Suppliers": 100}, {}, 0, "enterprise")
    assert pairs.terminal_value == mapping.terminal_value == D(700)


# ------------------------------------------------- SPEC-0015 R8, R12 (AC10, AC14)

WIDE = Context(prec=60)
# R12: every output within max(10^-22 |v|, 10^-28) of the exact value.
R12_RELATIVE = D("1e-22")
FLOOR = D("1e-28")
# The direct-sum rule of plan section C: direct sum when n |r - g| < 10^-6 (1 + r).
DIRECT_SUM = D("1e-6")


def limited_horizon_raw(payload: dict[str, Any]) -> dict[str, Any]:
    raw: dict[str, Any] = fm.run("tv.limited_horizon", payload).raw
    return raw


def test_ac10_the_discount_factor_is_one_number_in_both_places() -> None:
    """R8, AC10 (issue #302 item 4): at 1% over 6,600 periods 1.01^-6600 is 3.0 x 10^-29, so
    its correctly rounded value at 28 decimal places is 0. The power inside the annuity factor
    and the step "Discount factor from N + n to N" show that same number, and the annuity
    factor built on it is the 50-digit value rounded at its last digit."""
    raw = limited_horizon_raw({"flow": "100", "rate": "0.01", "periods": 6600})
    steps = {s["label"]: D(s["value"]) for s in raw["explain"]["steps"]}
    # R7: a value below the precision is 0, its limit, and its label says so.
    label = "Discount factor from N + n to N (below the decimal precision"
    found = [name for name in steps if name.startswith(label)]
    assert found, f"no step {label!r}...: {sorted(steps)}"
    shown = steps[found[0]]
    assert shown == 0
    assert D(raw["value"]["discount_factor"]) == 0
    # The power of the annuity factor is reported in a step of its own when it is below the
    # decimal precision: "... to the power n ..." or "Discount factor of period n ...".
    powers = [v for label, v in steps.items() if "to the power n" in label or "period n" in label]
    assert powers, f"no step shows the power inside the annuity factor: {sorted(steps)}"
    assert all(power == shown for power in powers), powers
    _, flows, _ = ref.limited_horizon(D(100), D("0.01"), 6600)
    with localcontext(WIDE):
        # 26 decimal places hold a factor of about 100: half a unit of the 26th.
        assert abs(D(raw["value"]["annuity_factor"]) - flows / 100) <= D("5e-27")


def test_ac14_limited_horizon_meets_r12_around_the_direct_sum_rule() -> None:
    """R12 over a seeded sample of `tv.limited_horizon`: negative rates, and rates whose
    distance from the growth lies on both sides of the direct-sum rule
    n |r - g| = 10^-6 (1 + r) and of the earlier rule |r - g| = 10^-9. The bound found is
    printed (run with `-s`)."""
    rng = random.Random(20261215)
    cases = []
    for _ in range(100):
        rate = D(rng.randint(-5000, -1)).scaleb(-4)
        growth = rng.choice([D(0), D(rng.randint(-3000, 3000)).scaleb(-4)])
        cases.append((rate, growth, rng.randint(1, 60)))
    multipliers = ["0.001", "0.1", "0.5", "0.9", "0.99", "1.01", "1.1", "2", "10", "1000"]
    for _ in range(20):
        rate = D(rng.randint(100, 3000)).scaleb(-4)
        periods = rng.randint(1, 200)
        with localcontext(WIDE):
            threshold = (DIRECT_SUM * (1 + rate) / periods).quantize(D("1e-24"))
        gaps = [(threshold * D(m)).quantize(D("1e-24")) for m in multipliers]
        gaps += [D("0.9e-9"), D("1.1e-9"), D("2e-9")]
        cases += [(rate, rate + gap * rng.choice([1, -1]), periods) for gap in gaps]
    outside, checked, worst, where = [], 0, D(0), ""
    for rate, growth, periods in cases:
        flow = D(rng.randint(100_000, 999_999)).scaleb(rng.randint(-6, 2))
        residual = rng.choice([D(0), D(rng.randint(100_000, 999_999)).scaleb(-2)])
        total, flows, _ = ref.limited_horizon(flow, rate, periods, growth, residual)
        if abs(total) > D("7e28"):
            continue
        value = limited_horizon_raw(
            {
                "flow": str(flow),
                "rate": str(rate),
                "growth": str(growth),
                "periods": periods,
                "residual_value": str(residual),
            }
        )["value"]
        with localcontext(WIDE):
            # The reference factor is divided at 60 digits: at the default 28 digits the
            # division itself would round, and the test would measure its own error.
            expected = {
                "terminal_value": total,
                "flows_value": flows,
                "annuity_factor": flows / flow,
            }
            for output, exact in expected.items():
                error = abs(D(value[output]) - exact)
                checked += 1
                case = f"{output}, rate {rate}, growth {growth}, {periods} periods"
                if error > max(R12_RELATIVE * abs(exact), FLOOR):
                    outside.append(f"{case}: error {error:.3E}, relative {error / exact:.3E}")
                if error > FLOOR and error / abs(exact) > worst:
                    worst, where = error / abs(exact), case
    print(
        f"\nSPEC-0015 R12, tv.limited_horizon: {checked} values, bound found "
        f"max({worst:.2E} |v|, 1E-28), worst case {where or 'none above 1E-28'}"
    )
    assert checked >= 900, checked
    assert not outside, f"{len(outside)} of {checked} outside R12, first: {outside[:3]}"
