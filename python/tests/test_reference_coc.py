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
WEIGHT_DECLARATIONS = {
    "weight_basis": "market_value",
    "capital_structure_reference": "target",
    "debt_definition": "gross",
}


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
            {
                "cost_of_equity": ke,
                "pre_tax_cost_of_debt": kd,
                "tax_rate": t,
                "debt_to_equity": de,
                **WEIGHT_DECLARATIONS,
            },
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
            {
                "cost_of_equity": ke,
                "pre_tax_cost_of_debt": kd,
                "tax_rate": t,
                "debt_weight": w,
                **WEIGHT_DECLARATIONS,
            },
        ).value
        exact = ref_coc.wacc_exact(ke, kd, t, w=w)
        assert out["debt_weight"] == D(w), x
        assert out["equity_weight"] == 1 - D(w), x
        assert out["debt_to_equity"] == _once(exact["debt_to_equity"]), x
        assert out["wacc"] == _once(exact["wacc"]), x


# ---------------------------------------------- SPEC-0003 R17 (AC17), amendment of 2026-12-29

AC17_PEERS = [
    {"name": "Peer A", "levered_beta": "1.2", "debt": "40", "equity": "100"},
    {"name": "Peer B", "levered_beta": "0.9", "debt": "5", "equity": "50"},
    {"name": "Peer C", "levered_beta": "1.8", "debt": "150", "equity": "250"},
]
AC17_COMMON = {
    "sector_tax_rate": "0.25",
    "target_debt_to_equity": "0.5",
    "target_tax_rate": "0.25",
}


def _reference(peers: list[dict[str, str]], **choices: str) -> dict[str, Fraction]:
    rows = [{k: v for k, v in p.items() if k != "name"} for p in peers]
    return ref_coc.aggregate_then_unlever(rows, **AC17_COMMON, **choices)


def test_reference_reproduces_case_a_of_ac17() -> None:
    """AC17 case A, derived by hand in the spec: aggregate D/E 195 / 400, Hamada, mean."""
    out = _reference(AC17_PEERS, formula="hamada", statistic="mean", measure="aggregate")
    assert out["sum_of_debt"] == 195
    assert out["sum_of_equity"] == 400
    assert out["sum_of_levered_betas"] == Fraction("3.9")
    assert out["mean_levered_beta"] == Fraction("1.3")
    assert out["median_levered_beta"] == Fraction("1.2")
    assert out["sector_debt_to_equity"] == Fraction("0.4875")
    assert out["sector_leverage_factor"] == Fraction("0.365625")
    assert out["selected_unlevered_beta"] == Fraction("0.9519450800915331807780320366")
    assert out["target_leverage_factor"] == Fraction("0.375")
    assert out["relevered_beta"] == Fraction("1.3089244851258581235697940503")


def test_reference_reproduces_case_b_of_ac17() -> None:
    """AC17 case B: median D/E 0.4, Hamada, median; the relevering starts from the beta its
    step shows, so the result differs from the closed form 33 / 26 in the last digit."""
    out = _reference(AC17_PEERS, formula="hamada", statistic="median", measure="median")
    assert out["sector_debt_to_equity"] == Fraction("0.4")
    assert out["sector_leverage_factor"] == Fraction("0.3")
    assert out["selected_unlevered_beta"] == Fraction("0.9230769230769230769230769231")
    assert out["relevered_beta"] == Fraction("1.2692307692307692307692307693")
    assert ref_coc.once(Fraction(33, 26)) == Fraction("1.2692307692307692307692307692")


def test_reference_reproduces_case_d_of_ac17() -> None:
    """AC17 case D: Harris-Pringle with debt beta 0.1, aggregate D/E, mean; the relevered beta is
    a tie at the 29th place, rounded half to even."""
    out = _reference(
        AC17_PEERS,
        formula="harris_pringle",
        statistic="mean",
        measure="aggregate",
        debt_beta="0.1",
    )
    assert out["sector_debt_to_equity"] == Fraction("0.4875")
    assert out["sector_leverage_factor"] == Fraction("0.4875")
    assert out["selected_unlevered_beta"] == Fraction("0.9067226890756302521008403361")
    assert out["relevered_beta"] == Fraction("1.3100840336134453781512605042")


def test_reference_refuses_the_mean_measure() -> None:
    """AC17 case C: `mean` is not a sector D/E measure of version 4."""
    try:
        _reference(AC17_PEERS, formula="hamada", statistic="mean", measure="mean")
    except ValueError:
        return
    raise AssertionError("the mean measure must be refused")


DECLARATIONS = {
    "debt_to_equity_basis": "market_value",
    "capital_structure_reference": "current",
    "debt_definition": "gross",
}


def _random_peer(rng: random.Random, i: int, amounts: bool) -> dict[str, str]:
    peer = {"name": f"Peer {i}", "levered_beta": _decimal(rng, 30, 250, 2)}
    if amounts:
        peer["debt"] = _decimal(rng, 0, 50000, 2)
        peer["equity"] = _decimal(rng, 1, 90000, 2)
    else:
        peer["debt_to_equity"] = _decimal(rng, 0, 300, 2)
    return peer


def test_aggregate_then_unlever_matches_the_reference_on_random_inputs() -> None:
    """R17 on seeded random inputs: every value of the engine equals the reference, exactly."""
    rng = random.Random(577)
    for _ in range(SAMPLE):
        measure = rng.choice(["aggregate", "median"])
        count = rng.randint(1, 8)
        peers = [
            _random_peer(rng, i, measure == "aggregate" or rng.random() < 0.5) for i in range(count)
        ]
        choices = {
            "formula": rng.choice(["hamada", "harris_pringle"]),
            "statistic": rng.choice(["mean", "median"]),
            "sector_tax_rate": _decimal(rng, 0, 40, 2),
            "target_debt_to_equity": _decimal(rng, 0, 200, 2),
            "target_tax_rate": _decimal(rng, 0, 40, 2),
            "debt_beta": _decimal(rng, 0, 30, 2),
        }
        request = {
            **DECLARATIONS,
            "procedure": "aggregate_then_unlever",
            "sector_debt_to_equity_measure": measure,
            "peers": peers,
            **choices,
        }
        out = fm.run("coc.beta_peers", request).value
        rows = [{k: v for k, v in p.items() if k != "name"} for p in peers]
        exact = ref_coc.aggregate_then_unlever(rows, measure=measure, **choices)
        for field in (
            "mean_levered_beta",
            "median_levered_beta",
            "sector_debt_to_equity",
            "selected_unlevered_beta",
            "relevered_beta",
        ):
            assert Fraction(out[field]) == exact[field], (field, request)
        assert out["unlevered_betas"] is None, request
