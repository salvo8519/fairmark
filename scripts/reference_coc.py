"""Independent reference for SPEC-0003 (cost of capital), 50-digit decimal.

uv run python scripts/reference_coc.py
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


if __name__ == "__main__":
    with localcontext(CONTEXT):
        unlevered = [unlever_hamada(*p) for p in PEERS]
        mean = sum(unlevered) / len(unlevered)
        med = D(median(unlevered))
        print("unlevered:", [str(u.quantize(D("1e-28"))) for u in unlevered])
        print("mean:", mean.quantize(D("1e-28")), "median:", med.quantize(D("1e-28")))
        relevered = relever_hamada(med, D("0.5"), D("0.24"))
        print("median relevered at D/E 0.5, t 0.24:", relevered.quantize(D("1e-28")))
