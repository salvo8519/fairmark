"""Rate conventions: compounding conversion and real versus nominal rates."""

from __future__ import annotations

from decimal import Decimal
from typing import Literal

from ._core import Result, run
from .dates import Compounding

Number = Decimal | int | str | float


def convert(
    rate: Number, from_: Compounding, to: Compounding, *, number_format: str | None = None
) -> Result:
    """Equivalent annual rate under another compounding convention.

    Examples:
        >>> convert("0.12", "monthly", "annual").rate   # (1 + 0.12/12)^12 - 1
        Decimal('0.1268250301319697...')
    """
    return run(
        "rates.convert", {"rate": rate, "from": from_, "to": to}, number_format=number_format
    )


def real_nominal(
    rate: Number,
    inflation: Number,
    direction: Literal["to_real", "to_nominal"],
    *,
    number_format: str | None = None,
) -> Result:
    """Real rate from a nominal one, or the reverse, with the exact Fisher relation."""
    return run(
        "rates.real_nominal",
        {"rate": rate, "inflation": inflation, "direction": direction},
        number_format=number_format,
    )
