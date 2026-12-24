"""SPEC-0003 R8, R9 (AC5, AC6) against the independent exact reference.

`scripts/reference_coc.py` computes the WACC of seeded random inputs with Python `fractions`;
`round_once` of `scripts/reference_wide.py` rounds it once, half to even, to the decimal the
engine returns. The output `debt_to_equity` repeats the ratio given, or is the ratio implied by
the debt weight rounded once. The golden cases pin selected values; this test covers the space
between them.
"""

from __future__ import annotations

import importlib.util
import random
from decimal import Decimal as D
from fractions import Fraction
from pathlib import Path
from types import ModuleType

import fairmark as fm

ROOT = Path(__file__).resolve().parents[2]
SEED = 553
SAMPLE = 150


def _load(name: str) -> ModuleType:
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / f"{name}.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ref_coc = _load("reference_coc")
ref_wide = _load("reference_wide")


def _decimal(rng: random.Random, low: int, high: int, places: int) -> str:
    """A decimal text of at most `places` places, uniform from `low` to `high` / 10^places."""
    return str(D(rng.randint(low, high)).scaleb(-places))


def _once(value: Fraction) -> D:
    return D(ref_wide.round_once(value.numerator, value.denominator))


def _inputs(rng: random.Random) -> dict[str, str]:
    places = rng.choice([2, 4, 6, 9])
    return {
        "cost_of_equity": _decimal(rng, 500, 2000, 4),
        "pre_tax_cost_of_debt": _decimal(rng, 100, 900, 4),
        "tax_rate": _decimal(rng, 0, 40, 2),
        "ratio": _decimal(rng, 0, 3 * 10**places, places),
        "weight": _decimal(rng, 0, 10**places - 1, places),
    }


def test_wacc_with_debt_to_equity_is_the_closed_form_rounded_once() -> None:
    """AC5, AC6: the ratio given comes back unchanged; the WACC and the after-tax cost of debt
    are the exact values rounded once."""
    rng = random.Random(SEED)
    for _ in range(SAMPLE):
        x = _inputs(rng)
        ke, kd, t, de = x["cost_of_equity"], x["pre_tax_cost_of_debt"], x["tax_rate"], x["ratio"]
        out = fm.run(
            "coc.wacc",
            {"cost_of_equity": ke, "pre_tax_cost_of_debt": kd, "tax_rate": t, "debt_to_equity": de},
        ).value
        exact = ref_coc.wacc_exact(ke, kd, t, de=de)
        assert out["debt_to_equity"] == D(de), x
        assert out["wacc"] == _once(exact["wacc"]), x
        assert out["after_tax_cost_of_debt"] == _once(exact["after_tax_cost_of_debt"]), x
        # R9: the reported weights are unchanged, 1 / (1 + D/E) and its complement, each the
        # exact weight rounded once.
        ratio = Fraction(de)
        assert out["equity_weight"] == _once(1 / (1 + ratio)), x
        assert out["debt_weight"] == _once(ratio / (1 + ratio)), x
        assert out["equity_weight"] + out["debt_weight"] == 1, x


def test_wacc_with_debt_weight_is_the_closed_form_rounded_once() -> None:
    """AC5, AC6: with D/(D + E) given, the implied D/E and the WACC are rounded once."""
    rng = random.Random(SEED + 1)
    for _ in range(SAMPLE):
        x = _inputs(rng)
        ke, kd, t, w = x["cost_of_equity"], x["pre_tax_cost_of_debt"], x["tax_rate"], x["weight"]
        out = fm.run(
            "coc.wacc",
            {"cost_of_equity": ke, "pre_tax_cost_of_debt": kd, "tax_rate": t, "debt_weight": w},
        ).value
        exact = ref_coc.wacc_exact(ke, kd, t, w=w)
        assert out["debt_weight"] == D(w), x
        assert out["equity_weight"] == 1 - D(w), x
        assert out["debt_to_equity"] == _once(exact["debt_to_equity"]), x
        assert out["wacc"] == _once(exact["wacc"]), x
