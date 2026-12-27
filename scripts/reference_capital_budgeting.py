"""Independent reference for SPEC-0016 (capital budgeting indicators).

Written from the formulas of the spec (R1 to R15) in Python's `decimal` module at 50 digits, in
a local context (importing this module never changes the caller's precision). It shares no
code with the Rust engine and computes differently where it can:

- payback (R1 to R5): cumulative sums of the flows, or of their present values, each present
  value `CF_t / (1 + r)^t` taken at 50 digits; the period of recovery found by a scan; the
  linear interpolation `(k - 1) + (-C_(k-1)) / CF_k` written out;
- profitability index (R6): `PV_(1..n) / (-CF_0)` and the NPV `PV_(1..n) + CF_0`;
- equivalent annual annuity (R12): `NPV / AF`, with `AF = [1 - (1 + r)^-n] / r` (`n` at
  `r = 0`) summed here as `Σ (1 + r)^-k`, not by the closed form, and the replacement chain
  of AC14 built flow by flow;
- XMIRR (R8, R9): the flows of each date netted, the negative ones discounted at the finance
  rate over `τ(D_0, D_j)`, the positive ones compounded at the reinvestment rate over
  `τ(D_j, D_N)`, both through `scripts/reference_time.py` (`yf`, `growth`), and the root
  `Φ(q, T)` written as `exp(ln q / (m T))`;
- acquisition IRR (R15): the DCF of `scripts/reference_dcf.py`, the flows of R15 written
  from its outputs, and the rate found by bisection at 50 digits on a bracket found by a scan.

Usage:

    uv run python scripts/reference_capital_budgeting.py

prints the expected value of every golden case whose `source` starts with REFERENCE, in the
folders of the four new methods and in `tests/golden/dcf.fcff/` and `tests/golden/dcf.fcfe/`.
"""

from __future__ import annotations

import importlib.util
import sys
from collections.abc import Callable, Mapping
from datetime import date
from decimal import Context, localcontext
from decimal import Decimal as D
from fractions import Fraction
from functools import wraps
from itertools import accumulate, pairwise
from pathlib import Path
from types import ModuleType
from typing import Any

CONTEXT = Context(prec=50)
ROOT = Path(__file__).resolve().parents[1]
# Golden cases whose expected values come from this script start their `source` with this.
REFERENCE = "Independent 50-digit reference, scripts/reference_capital_budgeting.py"
METHODS = (
    "tvm.payback",
    "tvm.profitability_index",
    "tvm.xmirr",
    "tvm.equivalent_annual_annuity",
    "dcf.fcff",
    "dcf.fcfe",
)


def at_50_digits[T: Callable[..., Any]](func: T) -> T:
    """Run `func` in a local 50-digit decimal context (issue #410)."""

    @wraps(func)
    def wrapper(*args: Any, **kwargs: Any) -> Any:
        with localcontext(CONTEXT):
            return func(*args, **kwargs)

    return wrapper  # type: ignore[return-value]


def _load(name: str) -> ModuleType:
    """The sibling oracle `name`, loaded by path: no package is needed to run this script."""
    spec = importlib.util.spec_from_file_location(f"cb_{name}", ROOT / "scripts" / f"{name}.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ref_time = _load("reference_time")
ref_dcf = _load("reference_dcf")


def _d(v: Any) -> D:
    return D(str(v))


def _flows(inp: Mapping[str, Any]) -> list[D]:
    return [_d(x) for x in inp["cash_flows"]]


# ---------------------------------------------------------------- payback (R1 to R5)
@at_50_digits
def cumulative(values: list[D]) -> list[D]:
    out, total = [], D(0)
    for v in values:
        total += v
        out.append(total)
    return out


@at_50_digits
def recovery(values: list[D], interpolation: str) -> tuple[D | None, int | None]:
    """The payback period of R1 on `values` (flows or present values) and the first later
    period whose cumulative value is below zero (R5); `(None, None)` when not recovered (R3).
    The signs and the interpolation are taken on exact fractions, so a cumulative value of
    exactly zero is zero (R1, R20); the period is written at 50 digits."""
    return recovery_exact([Fraction(v) for v in values], interpolation)


@at_50_digits
def recovery_exact(exact: list[Fraction], interpolation: str) -> tuple[D | None, int | None]:
    """[`recovery`] on exact values."""
    cum = list(accumulate(exact))
    first_negative = next(i for i, c in enumerate(cum) if c < 0)
    k = next((i for i in range(first_negative + 1, len(cum)) if cum[i] >= 0), None)
    if k is None:
        return None, None
    if interpolation == "whole_period":
        period = D(k)
    else:
        fraction = (k - 1) + (-cum[k - 1]) / exact[k]
        period = D(fraction.numerator) / D(fraction.denominator)
    again = next((j for j in range(k + 1, len(cum)) if cum[j] < 0), None)
    return period, again


def exact_present_values(rate: D, flows: list[D]) -> list[Fraction]:
    """CF_t / (1 + r)^t as exact fractions."""
    base = 1 + Fraction(rate)
    return [Fraction(cf) / base**t for t, cf in enumerate(flows)]


@at_50_digits
def present_values(rate: D, flows: list[D]) -> list[D]:
    return [cf / (1 + rate) ** t for t, cf in enumerate(flows)]


@at_50_digits
def payback(inp: Mapping[str, Any]) -> dict[str, D]:
    flows = _flows(inp)
    out: dict[str, D] = {}
    for i, c in enumerate(cumulative(flows)):
        out[f"/cumulative_cash_flows/{i}"] = c
    period, again = recovery(flows, inp["interpolation"])
    if period is not None:
        out["/payback_period"] = period
    if again is not None:
        out["/cumulative_negative_again_period"] = D(again)
    if "rate" in inp:
        pvs = present_values(_d(inp["rate"]), flows)
        exact = exact_present_values(_d(inp["rate"]), flows)
        # Each cumulative value is the exact sum of the exact present values (amendment A, R25),
        # written at 50 digits: an exact break-even is exactly 0.
        for i, (pv, c) in enumerate(zip(pvs, accumulate(exact), strict=True)):
            out[f"/present_values/{i}"] = pv
            out[f"/cumulative_present_values/{i}"] = D(c.numerator) / D(c.denominator)
        period, again = recovery_exact(exact, inp["interpolation"])
        if period is not None:
            out["/discounted_payback_period"] = period
        if again is not None:
            out["/discounted_cumulative_negative_again_period"] = D(again)
    return out


# ---------------------------------------------------------------- profitability index (R6)
@at_50_digits
def profitability_index(inp: Mapping[str, Any]) -> dict[str, D]:
    flows = _flows(inp)
    pvs = present_values(_d(inp["rate"]), flows)
    future = sum(pvs[1:], D(0))
    investment = -flows[0]
    out = {f"/present_values/{i}": pv for i, pv in enumerate(pvs)}
    out.update(
        {
            "/pv_future_flows": future,
            "/initial_investment": investment,
            "/profitability_index": future / investment,
            "/npv": future - investment,
        }
    )
    return out


# ---------------------------------------------------------------- equivalent annual annuity
@at_50_digits
def annuity_factor(rate: D, n: int) -> D:
    """Σ (1 + r)^-k for k = 1 to n: the ordinary annuity factor, summed term by term."""
    return sum((1 / (1 + rate) ** k for k in range(1, n + 1)), D(0))


@at_50_digits
def npv(rate: D, flows: list[D]) -> D:
    return sum(present_values(rate, flows), D(0))


@at_50_digits
def equivalent_annual_annuity(inp: Mapping[str, Any]) -> dict[str, D]:
    rate, flows = _d(inp["rate"]), _flows(inp)
    n = len(flows) - 1
    value = npv(rate, flows)
    factor = annuity_factor(rate, n)
    return {
        "/npv": value,
        "/annuity_factor": factor,
        "/life_periods": D(n),
        "/equivalent_annual_annuity": value / factor,
    }


@at_50_digits
def replacement_chain(flows: list[D], horizon: int) -> list[D]:
    """The project repeated until `horizon` periods: each new investment falls on the period
    of the last flow of the cycle before (AC14)."""
    life = len(flows) - 1
    assert horizon % life == 0
    chain = [D(0)] * (horizon + 1)
    for start in range(0, horizon, life):
        for t, cf in enumerate(flows):
            chain[start + t] += cf
    return chain


@at_50_digits
def chain_equivalent_annual_annuity(rate: D, flows: list[D], horizon: int) -> D:
    """NPV of the replacement chain over `horizon` periods divided by AF(horizon) (AC14)."""
    return npv(rate, replacement_chain(flows, horizon)) / annuity_factor(rate, horizon)


# ---------------------------------------------------------------- XMIRR (R8 to R11)
PER_YEAR = {
    "annual": 1,
    "semi_annual": 2,
    "four_monthly": 3,
    "quarterly": 4,
    "bimonthly": 6,
    "monthly": 12,
}


@at_50_digits
def rate_of_growth(q: D, years: D, compounding: str) -> D:
    """Φ(q, T) of R8: the rate of the compounding that grows 1 into `q` over `years`."""
    if compounding == "continuous":
        return q.ln() / years
    m = PER_YEAR[compounding]
    return m * ((q.ln() / (m * years)).exp() - 1)


@at_50_digits
def xmirr(inp: Mapping[str, Any]) -> dict[str, D]:
    basis = inp.get("day_count", "act_365_fixed")
    comp = inp.get("compounding", "annual")
    finance, reinvest = _d(inp["finance_rate"]), _d(inp["reinvest_rate"])
    given = [(date.fromisoformat(f["date"]), _d(f["amount"])) for f in inp["cash_flows"]]
    first = min(day for day, _ in given)
    last = max(day for day, _ in given)
    # Amendment A, R23: the flows of one instant (equal year fractions from the first date under
    # the day count) are netted; the instant takes its earliest date.
    netted: dict[D, tuple[date, D]] = {}
    for day, amount in sorted(given, key=lambda f: f[0]):
        at = ref_time.yf(first, day, basis)
        earliest, total = netted.get(at, (day, D(0)))
        netted[at] = (earliest, total + amount)
    pv_negative, fv_positive = D(0), D(0)
    out: dict[str, D] = {}
    for j, at in enumerate(sorted(netted)):
        day, amount = netted[at]
        out[f"/flows/{j}/amount"] = amount
        out[f"/flows/{j}/year_fraction"] = at
        to_horizon = ref_time.yf(day, last, basis)
        out[f"/flows/{j}/years_to_horizon"] = to_horizon
        if amount < 0:
            value = amount / ref_time.growth(finance, comp, at)
            pv_negative += value
            out[f"/flows/{j}/present_value_at_origin"] = value
        elif amount > 0:
            value = amount * ref_time.growth(reinvest, comp, to_horizon)
            fv_positive += value
            out[f"/flows/{j}/value_at_horizon"] = value
        else:
            out[f"/flows/{j}/present_value_at_origin"] = D(0)
            out[f"/flows/{j}/value_at_horizon"] = D(0)
    horizon = ref_time.yf(first, last, basis)
    out.update(
        {
            "/pv_negative_flows": pv_negative,
            "/fv_positive_flows": fv_positive,
            "/horizon_year_fraction": horizon,
            "/xmirr": rate_of_growth(fv_positive / -pv_negative, horizon, comp),
        }
    )
    return out


# ---------------------------------------------------------------- acquisition (R14 to R16)
@at_50_digits
def timed_value(rate: D, timed: list[tuple[D, D]]) -> D:
    """Σ amount / (1 + r)^t over (time, amount) pairs; a half period by the square root."""
    total = D(0)
    for t, amount in timed:
        whole = int(t)
        factor = (1 + rate) ** whole
        if t != whole:
            factor *= (1 + rate).sqrt()
        total += amount / factor
    return total


@at_50_digits
def acquisition_flows(
    inp: Mapping[str, Any], dcf: Mapping[str, D], compared: D
) -> list[tuple[D, D]]:
    """The flows of R15: at t = 0 the price paid plus the bridge lines (the value compared less
    the value of the discounted flows), each period at its discounting time, the terminal value
    as a fixed inflow at its discounting time."""
    price = _d(inp["entry_price"])
    discounted_value = dcf["/pv_explicit_period"] + dcf["/terminal/present_value"]
    flows = [(D(0), -price + (compared - discounted_value))]
    mid = inp.get("timing") == "mid_period"
    k = 0
    while f"/periods/{k}/flow" in dcf:
        flows.append((D(k + 1) - (D("0.5") if mid else 0), dcf[f"/periods/{k}/flow"]))
        k += 1
    if "/terminal/discount_time" in dcf:
        flows.append((dcf["/terminal/discount_time"], dcf["/terminal/terminal_value"]))
    return flows


@at_50_digits
def solve(timed: list[tuple[D, D]]) -> D:
    """The one rate of the flows, located on a scan from -0.99 to 10 and refined by bisection
    to 1e-45 (the golden cases of this script have one sign change)."""
    grid = [D("-0.99")] + [D(k) / 100 for k in range(-95, 1001)]
    points = [(r, timed_value(r, timed)) for r in grid]
    brackets = [(lo, hi) for (lo, f_lo), (hi, f_hi) in pairwise(points) if (f_lo < 0) != (f_hi < 0)]
    assert len(brackets) == 1, brackets
    lo, hi = brackets[0]
    f_lo = timed_value(lo, timed)
    while hi - lo > D("1e-45"):
        mid = (lo + hi) / 2
        f_mid = timed_value(mid, timed)
        if (f_mid < 0) == (f_lo < 0):
            lo, f_lo = mid, f_mid
        else:
            hi = mid
    return (lo + hi) / 2


@at_50_digits
def acquisition(method: str, inp: Mapping[str, Any]) -> dict[str, D]:
    """The `acquisition` block of R14 and R15 and every output of the DCF without the price."""
    plain = {k: v for k, v in inp.items() if k not in ("entry_price", "entry_price_basis")}
    if method == "dcf.fcff":
        dcf = ref_dcf.dcf_fcff(plain)
        basis = inp.get("entry_price_basis")
        compared = dcf["/enterprise_value"] if basis == "enterprise" else dcf["/equity_value"]
    else:
        dcf = ref_dcf.dcf_fcfe(plain)
        compared = dcf["/equity_value"]
    out = dict(dcf)
    price = _d(inp["entry_price"])
    out["/acquisition/entry_price"] = price
    out["/acquisition/value_compared"] = compared
    out["/acquisition/npv"] = compared - price
    timed = acquisition_flows(inp, dcf, compared)
    for i, (t, amount) in enumerate(timed):
        out[f"#flows/{i}/time"] = t
        out[f"#flows/{i}/amount"] = amount
    negative = any(a < 0 for _, a in timed)
    positive = any(a > 0 for _, a in timed)
    signs = [a for _, a in timed if a != 0]
    changes = sum(1 for x, y in pairwise(signs) if (x < 0) != (y < 0))
    if negative and positive and changes == 1:
        rate = solve(timed)
        out["/acquisition/irr"] = rate
    return out


# ---------------------------------------------------------------- dispatch
def expected(method: str, inp: Mapping[str, Any]) -> dict[str, D]:
    """The reference outputs of a golden input, keyed by JSON Pointer into `value`."""
    if method == "tvm.payback":
        return payback(inp)
    if method == "tvm.profitability_index":
        return profitability_index(inp)
    if method == "tvm.xmirr":
        return xmirr(inp)
    if method == "tvm.equivalent_annual_annuity":
        return equivalent_annual_annuity(inp)
    return acquisition(method, inp)


def reference_cases() -> list[tuple[str, Path]]:
    import yaml

    out = []
    for method in METHODS:
        for path in sorted((ROOT / "tests" / "golden" / method).glob("*.yaml")):
            case = yaml.safe_load(path.read_text(encoding="utf-8"))
            if "expect" in case and str(case.get("source", "")).startswith(REFERENCE):
                out.append((method, path))
    return out


def main() -> None:
    import yaml

    with localcontext(CONTEXT):
        for method, path in reference_cases():
            case = yaml.safe_load(path.read_text(encoding="utf-8"))
            print(f"{method}/{path.name}")
            for pointer, value in expected(method, case["input"]).items():
                print(f"  {pointer}: {value}")
        # AC14: the equivalent annual annuity of each project equals that of its replacement
        # chain over 15 periods.
        rate = D("0.10")
        for name, flows in (
            ("life 3", [D(-1000), D(500), D(500), D(500)]),
            ("life 5", [D(-1500), D(450), D(450), D(450), D(450), D(450)]),
        ):
            direct = npv(rate, flows) / annuity_factor(rate, len(flows) - 1)
            chain = chain_equivalent_annual_annuity(rate, flows, 15)
            print(f"AC14 {name}: EAA {direct}, chain over 15 periods {chain}")
        reproducers()


@at_50_digits
def mirr(flows: list[D], finance: D, reinvest: D) -> D:
    """ECMA-376 MIRR at 50 digits, from the unrounded sums: (FV+ / -PV-)^(1/n) - 1."""
    n = len(flows) - 1
    pv = sum((cf / (1 + finance) ** t for t, cf in enumerate(flows) if cf < 0), D(0))
    fv = sum((cf * (1 + reinvest) ** (n - t) for t, cf in enumerate(flows) if cf > 0), D(0))
    return rate_of_growth(fv / -pv, D(n), "annual")


def reproducers() -> None:
    """The expected values of the tests of amendment A of SPEC-0016 and of the amendment of
    2026-12-25 of SPEC-0015 (issue #556), in `crates/fairmark-core/tests/
    capital_budgeting_promotion.rs`."""

    def dated(*flows: tuple[str, str]) -> list[dict[str, str]]:
        return [{"date": day, "amount": amount} for day, amount in flows]

    print("SPEC-0015 AC22 mirr [0, 0, -100, 50, 60] finance 1e14 reinvest 0.1:")
    print(f"  /mirr: {mirr([D(0), D(0), D(-100), D(50), D(60)], D('1e14'), D('0.1'))}")
    cases = {
        "AC25 thirty_360, -100 2020-01-30, +50 2020-01-31, +100 2021-01-30": {
            "cash_flows": dated(
                ("2020-01-30", "-100"), ("2020-01-31", "50"), ("2021-01-30", "100")
            ),
            "finance_rate": "0.1",
            "reinvest_rate": "0.1",
            "day_count": "thirty_360",
        },
        "AC26 +1 1900-01-01, -1 2199-12-31, finance 0.2": {
            "cash_flows": dated(("1900-01-01", "1"), ("2199-12-31", "-1")),
            "finance_rate": "0.2",
            "reinvest_rate": "0.1",
        },
        "AC26 +1 1900-01-01, -1 2199-12-31, finance 0.3": {
            "cash_flows": dated(("1900-01-01", "1"), ("2199-12-31", "-1")),
            "finance_rate": "0.3",
            "reinvest_rate": "0.1",
        },
        "AC27 -100 2020-01-01, +1e-20 2020-01-02, 0 2030-01-01, reinvest -0.99": {
            "cash_flows": dated(
                ("2020-01-01", "-100"),
                ("2020-01-02", "0.00000000000000000001"),
                ("2030-01-01", "0"),
            ),
            "finance_rate": "0.1",
            "reinvest_rate": "-0.99",
        },
    }
    for name, inp in cases.items():
        result = xmirr(inp)
        print(f"{name}:")
        for pointer in ("/xmirr", "/pv_negative_flows", "/fv_positive_flows"):
            print(f"  {pointer}: {result[pointer]}")


if __name__ == "__main__":
    sys.exit(main())
