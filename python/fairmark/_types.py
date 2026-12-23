"""Type aliases shared by the helpers of the SDK: written once, imported by every module."""

from __future__ import annotations

from decimal import Decimal
from typing import Literal

Number = Decimal | int | str | float
"""A number as the helpers accept it: a ``Decimal``, an ``int``, a decimal string, or a
``float``, which the engine reports as warning FM-W017 (a binary float may carry artifacts)."""

Metric = Literal["ebitda", "ebit", "revenue", "earnings", "book_value"]
"""The metric of an exit multiple."""

Basis = Literal["enterprise", "equity"]
"""The basis of a value: the enterprise, or the equity."""
