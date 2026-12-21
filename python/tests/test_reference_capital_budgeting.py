"""SPEC-0016 (capital budgeting indicators) against the independent reference
scripts/reference_capital_budgeting.py and against numpy-financial.

The golden cases pin single points; these tests check that the golden values are those of the
reference (each value within one unit of its last written digit) and cross-check AC7, AC13 and
AC15 with numpy-financial, which computes in binary floating point: a relative tolerance of
1e-9 proves that the conventions agree, not that the digits do.
"""

from __future__ import annotations

import importlib.util
from decimal import Decimal as D
from decimal import localcontext
from pathlib import Path
from typing import Any

import pytest
import yaml

import fairmark as fm

ROOT = Path(__file__).resolve().parents[2]
_spec = importlib.util.spec_from_file_location(
    "ref_capital_budgeting", ROOT / "scripts/reference_capital_budgeting.py"
)
assert _spec and _spec.loader
ref = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ref)

REL = 1e-9


def is_decimal(value: Any) -> bool:
    try:
        D(str(value))
    except ArithmeticError:
        return False
    return True


@pytest.mark.parametrize(
    ("method", "path"), ref.reference_cases(), ids=lambda x: getattr(x, "stem", x)
)
def test_golden_values_are_the_reference_values(method: str, path: Path) -> None:
    """Each expected value of a reference-sourced golden case is the reference value, within
    one unit of the last digit written in the file."""
    case = yaml.safe_load(path.read_text(encoding="utf-8"))
    values = ref.expected(method, case["input"])
    checked = 0
    for key, expected in case["expect"].items():
        if not is_decimal(expected):
            continue  # names and nulls are compared exactly by the golden runner
        want = D(str(expected))
        with localcontext() as ctx:
            ctx.prec = 60
            unit = D(1).scaleb(want.as_tuple().exponent)  # type: ignore[arg-type]
            assert abs(values[key] - want) <= unit, (key, values[key], want)
        checked += 1
    assert checked > 0


def test_reference_cases_cover_every_new_method() -> None:
    methods = {method for method, _ in ref.reference_cases()}
    assert methods == set(ref.METHODS), methods


def test_replacement_chain_gives_the_same_equivalent_annual_annuity() -> None:
    """AC14 in the reference: the EAA of a project equals that of its chain over 15 periods."""
    with localcontext() as ctx:
        ctx.prec = 50
        rate = D("0.10")
        for flows in (
            [D(-1000), D(500), D(500), D(500)],
            [D(-1500), D(450), D(450), D(450), D(450), D(450)],
        ):
            direct = ref.npv(rate, flows) / ref.annuity_factor(rate, len(flows) - 1)
            chain = ref.chain_equivalent_annual_annuity(rate, flows, 15)
            assert abs(direct - chain) < D("1e-40")


def test_the_reference_payback_reads_the_definition() -> None:
    """R1 and R5 on hand-checked series: linear, whole period, zero at a period, negative
    again."""
    flows = [D(-1000), D(300), D(400), D(500), D(200)]
    assert ref.recovery(flows, "linear") == (D("2.6"), None)
    assert ref.recovery(flows, "whole_period") == (D(3), None)
    assert ref.recovery([D(-1000), D(300), D(300), D(400)], "linear") == (D(3), None)
    assert ref.recovery([D(-1000), D(600), D(600), D(-500), D(100)], "whole_period") == (D(2), 3)
    assert ref.recovery([D(-1000), D(300), D(300)], "linear") == (None, None)


# ---------------------------------------------------------------- numpy-financial cross-checks


def close(ours: str | D, theirs: float) -> bool:
    return abs(float(D(str(ours))) - theirs) <= REL * max(1.0, abs(theirs))


def test_profitability_index_agrees_with_numpy_financial() -> None:
    """AC7: PI = numpy_financial.npv(0.1, [0, 300, 400, 500, 200]) / 1000."""
    npf = pytest.importorskip("numpy_financial")
    value = fm.run_json(
        "tvm.profitability_index",
        {"rate": "0.10", "cash_flows": ["-1000", "300", "400", "500", "200"]},
    )["value"]
    assert close(value["profitability_index"], npf.npv(0.1, [0, 300, 400, 500, 200]) / 1000)


def test_equivalent_annual_annuity_agrees_with_numpy_financial() -> None:
    """AC13: EAA = -numpy_financial.pmt(0.1, 4, npv)."""
    npf = pytest.importorskip("numpy_financial")
    value = fm.run_json(
        "tvm.equivalent_annual_annuity",
        {"rate": "0.10", "cash_flows": ["-1000", "300", "400", "500", "200"]},
    )["value"]
    theirs = -npf.pmt(0.1, 4, float(D(value["npv"])))
    assert close(value["equivalent_annual_annuity"], theirs)


def test_acquisition_irr_agrees_with_numpy_financial() -> None:
    """AC15: the IRR of the acquisition equals numpy_financial.irr on the flows of R15."""
    npf = pytest.importorskip("numpy_financial")
    case = yaml.safe_load(
        (ROOT / "tests/golden/dcf.fcff/entry-price-enterprise.yaml").read_text(encoding="utf-8")
    )
    out = fm.run_json("dcf.fcff", case["input"])["value"]
    price = D(case["input"]["entry_price"])
    discounted = D(out["pv_explicit_period"]) + D(out["terminal"]["present_value"])
    t0 = -price + (D(out["acquisition"]["value_compared"]) - discounted)
    flows = [float(t0)] + [float(D(p["flow"])) for p in out["periods"]]
    flows[-1] += float(D(out["terminal"]["terminal_value"]))
    assert close(out["acquisition"]["irr"], float(npf.irr(flows)))
