"""Loans: instalment, number of instalments and amortisation schedules.

Give the rate in exactly one form: ``rate`` with ``compounding`` and ``payment_frequency``
(an annual borrowing rate, converted to the rate per payment period), or ``periodic_rate``
(the rate per payment period). Rates are decimal fractions, amounts are in currency units.

Every helper takes a required ``regime``, with no default: ``"contractual"`` (every amount
rounded to the currency unit given by ``decimal_places`` and ``rounding_mode``, as the
borrower pays it) or ``"analytical"`` (every amount at one common scale derived from the
principal, with exact identities; no rounding is given).
"""

from __future__ import annotations

from typing import Any, Literal

from ._core import Result, run
from ._types import Number
from .dates import Compounding

PaymentFrequency = Literal[
    "annual", "semi_annual", "four_monthly", "quarterly", "bimonthly", "monthly"
]
Timing = Literal["ordinary", "due"]
RoundingMode = Literal["half_up", "half_even"]
RoundingAppliesTo = Literal["constant_amount", "every_amount"]
Regime = Literal["contractual", "analytical"]


def _rate_form(
    rate: Number | None,
    compounding: Compounding | None,
    payment_frequency: PaymentFrequency | None,
    periodic_rate: Number | None,
) -> dict[str, Any]:
    fields = {
        "rate": rate,
        "compounding": compounding,
        "payment_frequency": payment_frequency,
        "periodic_rate": periodic_rate,
    }
    return {k: v for k, v in fields.items() if v is not None}


def _rounding(
    decimal_places: int | None,
    mode: RoundingMode | None,
    applies_to: RoundingAppliesTo | None = None,
) -> dict[str, Any]:
    if decimal_places is None and mode is None and applies_to is None:
        return {}
    rounding: dict[str, Any] = {}
    if decimal_places is not None:
        rounding["decimal_places"] = decimal_places
    if mode is not None:
        rounding["mode"] = mode
    if applies_to is not None:
        rounding["applies_to"] = applies_to
    return {"rounding": rounding}


def instalment(
    principal: Number,
    number_of_instalments: int,
    *,
    timing: Timing,
    regime: Regime,
    rate: Number | None = None,
    compounding: Compounding | None = None,
    payment_frequency: PaymentFrequency | None = None,
    periodic_rate: Number | None = None,
    balloon_amount: Number | None = None,
    decimal_places: int | None = None,
    rounding_mode: RoundingMode | None = None,
    number_format: str | None = None,
) -> Result:
    """Constant instalment of a loan, with an optional balloon amount, in a regime.

    ``regime="contractual"`` needs ``decimal_places`` and ``rounding_mode``, the currency unit
    of the instalment; ``regime="analytical"`` takes neither and rounds the instalment once to
    the scale derived from the principal (``result.value["scale"]``).

    Examples:
        >>> instalment(10000, 10, rate="0.08", compounding="monthly",
        ...            payment_frequency="monthly", timing="ordinary",
        ...            regime="analytical").instalment
        Decimal('1037.0320893591521756520948')
        >>> instalment(10000, 10, rate="0.08", compounding="monthly",
        ...            payment_frequency="monthly", timing="ordinary", regime="contractual",
        ...            decimal_places=2, rounding_mode="half_up").instalment
        Decimal('1037.03')
    """
    payload: dict[str, Any] = {
        "principal": principal,
        "number_of_instalments": number_of_instalments,
        "timing": timing,
        "regime": regime,
        **_rate_form(rate, compounding, payment_frequency, periodic_rate),
        **_rounding(decimal_places, rounding_mode),
    }
    if balloon_amount is not None:
        payload["balloon_amount"] = balloon_amount
    return run("loans.instalment", payload, number_format=number_format)


def number_of_instalments(
    principal: Number,
    instalment: Number,
    *,
    timing: Timing,
    regime: Regime,
    rate: Number | None = None,
    compounding: Compounding | None = None,
    payment_frequency: PaymentFrequency | None = None,
    periodic_rate: Number | None = None,
    decimal_places: int | None = None,
    rounding_mode: RoundingMode | None = None,
    number_format: str | None = None,
) -> Result:
    """Number of instalments that repays a loan, the exact number of periods and the final
    instalment.

    The count is the mathematical one, the first instalment whose amount owed does not exceed
    the instalment, in both regimes. ``regime="contractual"`` with ``decimal_places`` and
    ``rounding_mode`` declares how the instalment was rounded: when the last instalment is
    only the residual of that rounding, warning ``FM-W025`` gives the count of the contract.

    Examples:
        >>> r = number_of_instalments(3000, 800, periodic_rate="0.02", timing="ordinary",
        ...                           regime="analytical")
        >>> r.number_of_instalments, r.final_instalment
        (4, Decimal('750.01008'))
        >>> r = number_of_instalments(1000, "402.11", periodic_rate="0.1", timing="ordinary",
        ...                           regime="contractual", decimal_places=2,
        ...                           rounding_mode="half_up")
        >>> r.number_of_instalments, r.final_instalment, [w["code"] for w in r.warnings]
        (4, Decimal('0.01749'), ['FM-W025'])
    """
    payload: dict[str, Any] = {
        "principal": principal,
        "instalment": instalment,
        "timing": timing,
        "regime": regime,
        **_rate_form(rate, compounding, payment_frequency, periodic_rate),
        **_rounding(decimal_places, rounding_mode),
    }
    return run("loans.number_of_instalments", payload, number_format=number_format)


def amortisation_schedule(
    principal: Number,
    number_of_instalments: int,
    *,
    amortisation_type: Literal["french", "fixed_amortisation_schedule", "bullet"],
    timing: Timing,
    regime: Regime,
    rate: Number | None = None,
    compounding: Compounding | None = None,
    payment_frequency: PaymentFrequency | None = None,
    periodic_rate: Number | None = None,
    principal_grace_periods: int | None = None,
    balloon_amount: Number | None = None,
    decimal_places: int | None = None,
    rounding_mode: RoundingMode | None = None,
    rounding_applies_to: RoundingAppliesTo | None = None,
    number_format: str | None = None,
) -> Result:
    """Amortisation schedule: one row per period with instalment, interest portion, principal
    portion and outstanding balance, the totals and the final adjustment.

    ``amortisation_type`` is ``french`` (constant instalment), ``fixed_amortisation_schedule``
    (constant principal portion) or ``bullet`` (principal repaid at the end of the last
    period). ``timing`` is ``"ordinary"`` (instalment k at time k) or ``"due"`` (instalment k
    at time k - 1; the interest of a grace or bullet period paid at its start, and a balloon
    amount or the principal of bullet repaid at time n in a maturity row).

    ``regime="contractual"`` needs ``decimal_places``, ``rounding_mode`` and
    ``rounding_applies_to``: ``"constant_amount"`` rounds the amount the type keeps constant
    and leaves the interest unrounded, ``"every_amount"`` also rounds the interest of each
    period and closes at exactly zero. ``regime="analytical"`` takes no rounding: every amount
    at the scale derived from the principal, every identity exact.

    Examples:
        >>> s = amortisation_schedule(120000, 8, periodic_rate="0.015", timing="ordinary",
        ...                           amortisation_type="fixed_amortisation_schedule",
        ...                           regime="analytical")
        >>> s.rows[0]["instalment"], s.totals["interest"]
        (Decimal('16800'), Decimal('8100'))
        >>> s = amortisation_schedule(1000, 3, periodic_rate="0.1", timing="due",
        ...                           amortisation_type="bullet", regime="contractual",
        ...                           decimal_places=2, rounding_mode="half_up",
        ...                           rounding_applies_to="every_amount")
        >>> [(r["time"], r["instalment"]) for r in s.rows]
        [(0, Decimal('90.91')), (1, Decimal('90.91')), (2, Decimal('90.91')), (3, Decimal('1000'))]
    """
    payload: dict[str, Any] = {
        "principal": principal,
        "number_of_instalments": number_of_instalments,
        "timing": timing,
        "regime": regime,
        "amortisation_type": amortisation_type,
        **_rate_form(rate, compounding, payment_frequency, periodic_rate),
        **_rounding(decimal_places, rounding_mode, rounding_applies_to),
    }
    if principal_grace_periods is not None:
        payload["principal_grace_periods"] = principal_grace_periods
    if balloon_amount is not None:
        payload["balloon_amount"] = balloon_amount
    return run("loans.amortisation_schedule", payload, number_format=number_format)
