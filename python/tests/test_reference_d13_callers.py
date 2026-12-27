"""The callers of decision D13 against independent references (SPEC-0015 T8g, R15, D11).

Decision D13 moves every power, root, exponential and logarithm of the core to the one
implementation of `wide.rs`. These tests check, on seeded samples through the public methods,
the guarantee of the class of each migrated function (decision D11):

- class 1, a whole power: the correctly rounded value, a tie to the even last digit
  (`round_once` of `scripts/reference_wide.py`, on the exact rational value);
- class 3, a root, an exponential or a logarithm: within one unit of the last representable
  digit of the value at 80 significant digits (Python `decimal`).

The functions and where they are reached:

- `rates::pow` (whole powers of a period base), `rates::growth_factor` (continuous growth) and
  `rates::equivalent_rate` (roots and logarithms): `rates.convert`;
- the root of `tvm.mirr`, and its present values and compounded values of the flows;
- `loans::ln_1p_over_x`, the two logarithms of `loans.number_of_instalments`;
- the root and the whole powers of the conversions of `series.project`.

A value is compared with the exact value of the formula the explain shows, with the numbers
the result reports substituted: the user can redo each step from the result alone. No
reference shares code with the engine. Random draws use integers only, so no binary
floating-point number enters a calculation.
"""

from __future__ import annotations

import importlib.util
import random
import re
from decimal import Context, localcontext
from decimal import Decimal as D
from fractions import Fraction
from pathlib import Path
from types import ModuleType
from typing import Any

import fairmark as fm

ROOT = Path(__file__).resolve().parents[2]


def _load(name: str) -> ModuleType:
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / f"{name}.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ref_wide = _load("reference_wide")

# The reference values: 80 significant digits, far beyond the 28 to 29 of the engine.
REFERENCE = Context(prec=80)
SEED = 13
SAMPLE = 150
PERIODIC = {"semi_annual": 2, "four_monthly": 3, "quarterly": 4, "bimonthly": 6, "monthly": 12}


def run(method: str, payload: dict[str, Any]) -> dict[str, Any]:
    result: dict[str, Any] = fm.run(method, payload).raw
    return result


def correctly_rounded(exact: Fraction) -> D:
    """The decimal of the engine nearest to `exact`, a tie to the even last digit."""
    text = ref_wide.round_once(exact.numerator, exact.denominator)
    assert text != ref_wide.BEYOND, f"{exact} is beyond the decimal range"
    return D(0) if text == ref_wide.BELOW else D(text)


def assert_within_one_unit(what: str, got: str, exact: D) -> None:
    """Class 3: at most one unit of the last representable digit from the exact value."""
    unit = ref_wide.unit_in_the_last_place(Fraction(exact))
    off = abs(Fraction(D(got)) - Fraction(exact)) / unit
    assert off <= 1, f"{what}: {got} is {off} units from {exact}"


def root_less_one(growth: D, n: int, times: int) -> D:
    """`times * (growth^(1/n) - 1)` at 80 digits."""
    with localcontext(REFERENCE):
        return times * ((growth.ln() / n).exp() - 1)


def decimal(rng: random.Random, low: int, high: int, places: int) -> D:
    """A decimal of `places` places, uniform from `low` to `high`, drawn on integers."""
    return D(rng.randint(low * 10**places, high * 10**places)).scaleb(-places)


# ------------------------------------------------------------------ rates.convert


def test_rates_convert_roots_and_logarithms_are_within_one_unit() -> None:
    """`rates::equivalent_rate`: `m * (g^(1/m) - 1)` and `ln g` of the reported growth."""
    rng = random.Random(SEED)
    for _ in range(SAMPLE):
        rate = decimal(rng, -9, 10, rng.choice([2, 6, 12, 20, 27])) / 10
        source = rng.choice(["annual", "continuous"])
        target = rng.choice([*PERIODIC, "continuous"])
        if source == target:
            continue
        out = run("rates.convert", {"rate": str(rate), "from": source, "to": target})["value"]
        growth = D(out["annual_growth_factor"])
        what = f"{rate} from {source} to {target}"
        if target == "continuous":
            with localcontext(REFERENCE):
                assert_within_one_unit(what, out["rate"], growth.ln())
        else:
            m = PERIODIC[target]
            assert_within_one_unit(what, out["rate"], root_less_one(growth, m, m))


def test_rates_convert_continuous_growth_is_within_one_unit() -> None:
    """`rates::growth_factor`, continuous: `e^r`."""
    rng = random.Random(SEED + 1)
    for _ in range(SAMPLE):
        rate = decimal(rng, -40, 40, rng.choice([1, 4, 9, 18, 27])) / 10
        out = run("rates.convert", {"rate": str(rate), "from": "continuous", "to": "annual"})
        with localcontext(REFERENCE):
            exact = rate.exp()
        assert_within_one_unit(f"e^{rate}", out["value"]["annual_growth_factor"], exact)


def test_rates_convert_whole_powers_are_correctly_rounded() -> None:
    """`rates::pow`, class 1: `(1 + k)^m` for a rate `m * k`, whose base `1 + k` is exact."""
    rng = random.Random(SEED + 2)
    for _ in range(SAMPLE):
        source = rng.choice(list(PERIODIC))
        m = PERIODIC[source]
        k = decimal(rng, -9, 9, rng.choice([3, 6, 9, 12])) / 10
        out = run("rates.convert", {"rate": str(m * k), "from": source, "to": "annual"})
        exact = (1 + Fraction(k)) ** m
        got = D(out["value"]["annual_growth_factor"])
        assert got == correctly_rounded(exact), f"(1 + {k})^{m}: {got}"


# ------------------------------------------------------------------ tvm.mirr

STEP = re.compile(r"^(PV|FV) at t = \d+ of the flow at t = (\d+)")


def test_tvm_mirr_values_and_root_meet_their_class() -> None:
    """Every present value and compounded value of a flow is correctly rounded (class 1); the
    MIRR is within one unit of `(FV / -PV)^(1/n) - 1` of the reported sums (class 3)."""
    rng = random.Random(SEED + 3)
    for _ in range(SAMPLE // 3):
        n = rng.randint(1, 30)
        flows = [-decimal(rng, 1, 10**6, 2)]
        flows += [decimal(rng, -(10**5), 10**6, rng.choice([0, 2])) for _ in range(n)]
        if all(f <= 0 for f in flows[1:]):
            flows[-1] = abs(flows[-1]) + 1
        finance = decimal(rng, 0, 30, rng.choice([2, 5, 9])) / 100
        reinvest = decimal(rng, 0, 30, rng.choice([2, 5, 9])) / 100
        result = run(
            "tvm.mirr",
            {
                "cash_flows": [str(f) for f in flows],
                "finance_rate": str(finance),
                "reinvest_rate": str(reinvest),
            },
        )
        for step in result["explain"]["steps"]:
            match = STEP.match(step["label"])
            if not match:
                continue
            t = int(match.group(2))
            flow = Fraction(flows[t])
            if match.group(1) == "PV":
                exact = flow / (1 + Fraction(finance)) ** t
            else:
                exact = flow * (1 + Fraction(reinvest)) ** (n - t)
            assert D(step["value"]) == correctly_rounded(exact), (step, flows, finance, reinvest)
        value = result["value"]
        with localcontext(REFERENCE):
            growth = D(value["fv_positive_flows"]) / -D(value["pv_negative_flows"])
        assert_within_one_unit(f"MIRR of {flows}", value["mirr"], root_less_one(growth, n, 1))


# ------------------------------------------------------------------ loans.number_of_instalments

LOGARITHMS = re.compile(
    r"= (\S+) \u00d7 (\S+) / (\S+), with ln\(1 \+ x\) / x for x = (\S+) and x = (\S+)$"
)


def ln_1p_over_x(x: D) -> D:
    with localcontext(REFERENCE):
        return (1 + x).ln() / x


def test_loans_number_of_instalments_logarithms_are_within_one_unit() -> None:
    """`loans::ln_1p_over_x`: both `ln(1 + x) / x` of the explain, small rates included."""
    rng = random.Random(SEED + 4)
    checked = 0
    for _ in range(SAMPLE):
        places = rng.choice([3, 5, 9, 12, 15])
        rate = decimal(rng, -(10**3), 10**3, 0).scaleb(-places)
        if rate == 0:
            continue
        principal = decimal(rng, 1000, 10**6, 2)
        periods = rng.randint(2, 600)
        # An instalment above the interest of the first period, near a level instalment.
        instalment = (principal / periods + abs(rate) * principal * 2).quantize(D("0.01")) + 1
        payload = {
            "principal": str(principal),
            "periodic_rate": str(rate),
            "instalment": str(instalment),
            "timing": rng.choice(["ordinary", "due"]),
        }
        result = run("loans.number_of_instalments", payload)
        (step,) = [s for s in result["explain"]["steps"] if s["label"] == "Exact number of periods"]
        match = LOGARITHMS.search(step["formula"])
        assert match, step
        # The step writes each x as a signed decimal (review of pull request #570: never a
        # minus sign before a negative number).
        _q, f_ratio, f_i, x_text, i = match.groups()
        assert D(i) == rate, step
        assert_within_one_unit(f"ln(1 + x) / x, x = {i}", f_i, ln_1p_over_x(D(i)))
        x = D(x_text)
        assert_within_one_unit(f"ln(1 + x) / x, x = {x}", f_ratio, ln_1p_over_x(x))
        checked += 1
    assert checked > SAMPLE // 2


# ------------------------------------------------------------------ series.project


def project(growth: D, timeline: dict[str, Any]) -> dict[str, Any]:
    payload = {
        "base_value": "1000",
        "base_period": "period_0",
        "growth": {"constant": {"growth": str(growth)}},
        "growth_basis": "annual_compound",
        "timeline": {"periods": {"number_of_periods": 2, **timeline}},
    }
    row: dict[str, Any] = run("series.project", payload)["value"]["periods"][0]
    return row


def test_series_project_conversions_meet_their_class() -> None:
    """The rate per period of an annual rate: the root `(1 + g)^(1/m) - 1` within one unit
    (class 3), the power `(1 + g)^k - 1` correctly rounded (class 1); the effective annual
    growth `(1 + g_p)^m - 1` of the reported rate correctly rounded (class 1)."""
    rng = random.Random(SEED + 5)
    for _ in range(SAMPLE):
        growth = decimal(rng, -5, 8, rng.choice([2, 4, 8, 12])) / 10
        if rng.randint(0, 3) == 0:
            years = rng.choice([2, 3])
            row = project(growth, {"period_months": 12 * years})
            exact = (1 + Fraction(growth)) ** years - 1
            got = D(row["growth_per_period"])
            assert got == correctly_rounded(exact), f"(1 + {growth})^{years} - 1: {got}"
            continue
        frequency = rng.choice(list(PERIODIC))
        m = PERIODIC[frequency]
        row = project(growth, {"frequency": frequency})
        what = f"(1 + {growth})^(1/{m}) - 1"
        assert_within_one_unit(what, row["growth_per_period"], root_less_one(1 + growth, m, 1))
        per_period = Fraction(D(row["growth_per_period"]))
        effective = D(row["effective_annual_growth"])
        exact = (1 + per_period) ** m - 1
        assert effective == correctly_rounded(exact), f"(1 + {per_period})^{m} - 1: {effective}"
