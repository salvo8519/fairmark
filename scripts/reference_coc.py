"""Independent reference for SPEC-0003 (cost of capital), 50-digit decimal and exact fractions.

uv run python scripts/reference_coc.py

`aggregate_then_unlever` (SPEC-0003 R17, amendment of 2026-12-29) is written from the
requirement only, with Python `fractions`: each value of R17 is computed exactly from the values
the earlier steps show and rounded once to the nearest decimal of at most 28 places and 96 bits
of mantissa, a tie to the even last digit (the rule of R10).
"""

from collections.abc import Callable
from decimal import Context, localcontext
from decimal import Decimal as D
from fractions import Fraction
from functools import wraps
from statistics import median
from typing import Any

CONTEXT = Context(prec=50)


def at_50_digits[T: Callable[..., Any]](func: T) -> T:
    """Run `func` in a local 50-digit decimal context: the oracle never changes the global
    context of the process that imports it (issue #410)."""

    @wraps(func)
    def wrapper(*args: Any, **kwargs: Any) -> Any:
        with localcontext(CONTEXT):
            return func(*args, **kwargs)

    return wrapper  # type: ignore[return-value]


PEERS = [  # (levered beta, D/E, tax rate)
    (D("1.15"), D("0.40"), D("0.24")),
    (D("0.95"), D("0.20"), D("0.25")),
    (D("1.30"), D("0.75"), D("0.21")),
    (D("1.05"), D("0.35"), D("0.24")),
    (D("0.88"), D("0.10"), D("0.28")),
]


@at_50_digits
def unlever_hamada(bl: D, de: D, t: D, bd: D = D(0)) -> D:
    return (bl + bd * (1 - t) * de) / (1 + (1 - t) * de)


@at_50_digits
def relever_hamada(bu: D, de: D, t: D, bd: D = D(0)) -> D:
    return bu + (bu - bd) * (1 - t) * de


def wacc_exact(
    ke: str, kd: str, t: str, *, de: str | None = None, w: str | None = None
) -> dict[str, Fraction]:
    """The exact WACC of SPEC-0003 R9 and the D/E of R8, as fractions of the decimal texts
    given: (ke + D/E * kd * (1 - t)) / (1 + D/E) with D/E, (1 - w) * ke + w * kd * (1 - t)
    with w = D/(D + E). Exactly one of `de` and `w`."""
    k_e, k_d, tax = Fraction(ke), Fraction(kd), Fraction(t)
    after_tax = k_d * (1 - tax)
    if de is not None:
        ratio = Fraction(de)
        wacc = (k_e + ratio * after_tax) / (1 + ratio)
    else:
        assert w is not None
        weight = Fraction(w)
        ratio = weight / (1 - weight)
        wacc = (1 - weight) * k_e + weight * after_tax
    return {"wacc": wacc, "debt_to_equity": ratio, "after_tax_cost_of_debt": after_tax}


MAX_MANTISSA = 2**96 - 1
MAX_SCALE = 28


def once(value: Fraction) -> Fraction:
    """`value` rounded once: the nearest decimal of at most 28 places whose mantissa fits 96
    bits, a tie to the even last digit."""
    for scale in range(MAX_SCALE, -1, -1):
        unit = Fraction(1, 10**scale)
        if abs(value) <= MAX_MANTISSA * unit:
            break
    else:
        raise ValueError("beyond the decimal range")
    scaled = value / unit
    floor = scaled.numerator // scaled.denominator
    rest = scaled - floor
    if rest > Fraction(1, 2) or (rest == Fraction(1, 2) and floor % 2 == 1):
        floor += 1
    return floor * unit


def _median(values: list[Fraction]) -> Fraction:
    """The median of R10: the central value of the sorted values, or the mean of the two
    central values rounded once."""
    ordered = sorted(values)
    n = len(ordered)
    if n % 2 == 1:
        return ordered[n // 2]
    return once((ordered[n // 2 - 1] + ordered[n // 2]) / 2)


def _leverage(formula: str, de: Fraction, t: Fraction) -> Fraction:
    """The leverage factor, rounded once: (1 - t) D/E for Hamada, D/E for Harris-Pringle."""
    return once((1 - t) * de) if formula == "hamada" else de


def aggregate_then_unlever(
    peers: list[dict[str, str]],
    *,
    formula: str,
    statistic: str,
    measure: str,
    sector_tax_rate: str,
    target_debt_to_equity: str,
    target_tax_rate: str,
    debt_beta: str = "0",
) -> dict[str, Fraction]:
    """SPEC-0003 R17, procedure `aggregate_then_unlever`, from the requirement only.

    Each peer gives `levered_beta` and either `debt_to_equity` or `debt` and `equity`.
    `measure` is `aggregate` (sum of debt over sum of equity; every peer gives amounts) or
    `median` (of the D/E of the peers). Returns every value R17 shows, rounded once."""
    bd = Fraction(debt_beta)
    ratios = []
    for p in peers:
        if "debt_to_equity" in p:
            ratios.append(Fraction(p["debt_to_equity"]))
        else:
            ratios.append(once(Fraction(p["debt"]) / Fraction(p["equity"])))
    out: dict[str, Fraction] = {}
    if measure == "aggregate":
        out["sum_of_debt"] = once(sum(Fraction(p["debt"]) for p in peers))
        out["sum_of_equity"] = once(sum(Fraction(p["equity"]) for p in peers))
        sector = once(out["sum_of_debt"] / out["sum_of_equity"])
    elif measure == "median":
        sector = _median(ratios)
    else:
        raise ValueError(f"no sector D/E measure {measure!r} in version 4")
    betas = [Fraction(p["levered_beta"]) for p in peers]
    out["sum_of_levered_betas"] = once(sum(betas))
    out["mean_levered_beta"] = once(out["sum_of_levered_betas"] / len(betas))
    out["median_levered_beta"] = _median(betas)
    selected = out["mean_levered_beta" if statistic == "mean" else "median_levered_beta"]
    k_s = _leverage(formula, sector, Fraction(sector_tax_rate))
    unlevered = once((selected + bd * k_s) / (1 + k_s))
    k_t = _leverage(formula, Fraction(target_debt_to_equity), Fraction(target_tax_rate))
    relevered = once(unlevered + (unlevered - bd) * k_t)
    out.update(
        sector_debt_to_equity=sector,
        sector_leverage_factor=k_s,
        selected_unlevered_beta=unlevered,
        target_leverage_factor=k_t,
        relevered_beta=relevered,
    )
    return out


if __name__ == "__main__":
    with localcontext(CONTEXT):
        unlevered = [unlever_hamada(*p) for p in PEERS]
        mean = sum(unlevered) / len(unlevered)
        med = D(median(unlevered))
        print("unlevered:", [str(u.quantize(D("1e-28"))) for u in unlevered])
        print("mean:", mean.quantize(D("1e-28")), "median:", med.quantize(D("1e-28")))
        relevered = relever_hamada(med, D("0.5"), D("0.24"))
        print("median relevered at D/E 0.5, t 0.24:", relevered.quantize(D("1e-28")))
