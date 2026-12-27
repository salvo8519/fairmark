"""Time value of money: present values, NPV and XNPV, IRR and XIRR, MIRR and XMIRR, annuities,
perpetuities, future value and the capital budgeting indicators (payback, profitability index,
equivalent annual annuity).

In ``npv``, ``irr``, ``mirr``, ``payback``, ``profitability_index`` and
``equivalent_annual_annuity`` the first cash flow occurs at t = 0. In ``present_value``
the flows are those of periods 1..n. Dated methods take ``datetime.date`` objects or ISO
8601 strings.
"""

from __future__ import annotations

from collections.abc import Iterable, Sequence
from datetime import date
from typing import Any, Literal

from ._core import Result, run
from ._types import Number
from .dates import Compounding

DateLike = date | str
DayCount = Literal["act_365_fixed", "act_360", "act_act_isda", "thirty_360", "thirty_e_360"]
PeriodTiming = Literal["end_of_period", "mid_period", "beginning_of_period"]
AnnuityTiming = Literal["ordinary", "due"]
Interpolation = Literal["linear", "whole_period"]
DatedFlows = Iterable[tuple[DateLike, Number]]


def npv(rate: Number, cash_flows: Sequence[Number], *, number_format: str | None = None) -> Result:
    """Net present value. The first cash flow is at t = 0 and is not discounted."""
    return run(
        "tvm.npv", {"rate": rate, "cash_flows": list(cash_flows)}, number_format=number_format
    )


def irr(
    cash_flows: Sequence[Number], *, guess: Number | None = None, number_format: str | None = None
) -> Result:
    """Internal rate of return, solved deterministically.

    Raises ``FairmarkError`` with code ``FM-E011`` when more than one rate solves the equation.
    """
    payload: dict[str, Any] = {"cash_flows": list(cash_flows)}
    if guess is not None:
        payload["guess"] = guess
    return run("tvm.irr", payload, number_format=number_format)


def _dated(cash_flows: DatedFlows) -> list[dict[str, Any]]:
    return [{"date": d, "amount": a} for d, a in cash_flows]


def present_value(
    cash_flows: Sequence[Number],
    *,
    timing: PeriodTiming,
    rate: Number | None = None,
    period_rates: Sequence[Number] | None = None,
    number_format: str | None = None,
) -> Result:
    """Present value of the flows of periods 1..n, with one rate or one rate per period.

    Examples:
        >>> present_value([100, 100, 100], period_rates=["0.05", "0.06", "0.07"],
        ...               timing="end_of_period").present_value
        Decimal('269.054756446750804007019...')
    """
    payload: dict[str, Any] = {"cash_flows": list(cash_flows), "timing": timing}
    if rate is not None:
        payload["rate"] = rate
    if period_rates is not None:
        payload["period_rates"] = list(period_rates)
    return run("tvm.present_value", payload, number_format=number_format)


def xnpv(
    rate: Number,
    cash_flows: DatedFlows,
    *,
    valuation_date: DateLike | None = None,
    day_count: DayCount | None = None,
    compounding: Compounding | None = None,
    number_format: str | None = None,
) -> Result:
    """Net present value of dated flows ``[(date, amount), ...]`` at the valuation date.

    When omitted, the engine applies the ECMA-376 XNPV defaults (valuation at the earliest
    flow, Actual/365 (Fixed), annual compounding) and lists them in ``result.conventions``.
    """
    payload: dict[str, Any] = {"rate": rate, "cash_flows": _dated(cash_flows)}
    if day_count is not None:
        payload["day_count"] = day_count
    if compounding is not None:
        payload["compounding"] = compounding
    if valuation_date is not None:
        payload["valuation_date"] = valuation_date
    return run("tvm.xnpv", payload, number_format=number_format)


def xirr(
    cash_flows: DatedFlows,
    *,
    day_count: DayCount | None = None,
    compounding: Compounding | None = None,
    guess: Number | None = None,
    number_format: str | None = None,
) -> Result:
    """Annual rate at which the XNPV of dated flows is zero.

    Raises ``FairmarkError`` ``FM-E011`` when the rate is ambiguous; ``uniqueness_verified``
    tells whether other rates are excluded. Omitted options take the ECMA-376 defaults.
    """
    payload: dict[str, Any] = {"cash_flows": _dated(cash_flows)}
    if day_count is not None:
        payload["day_count"] = day_count
    if compounding is not None:
        payload["compounding"] = compounding
    if guess is not None:
        payload["guess"] = guess
    return run("tvm.xirr", payload, number_format=number_format)


def mirr(
    cash_flows: Sequence[Number],
    finance_rate: Number,
    reinvest_rate: Number,
    *,
    number_format: str | None = None,
) -> Result:
    """Modified internal rate of return (ECMA-376 MIRR). The first flow is at t = 0."""
    return run(
        "tvm.mirr",
        {
            "cash_flows": list(cash_flows),
            "finance_rate": finance_rate,
            "reinvest_rate": reinvest_rate,
        },
        number_format=number_format,
    )


def annuity(
    payment: Number,
    rate: Number,
    periods: int,
    *,
    timing: AnnuityTiming,
    growth: Number | None = None,
    number_format: str | None = None,
) -> Result:
    """Present and future value of a level (default) or growing annuity, ordinary or due.

    The future value is ``None`` when it exceeds the decimal range (about 7.9 × 10^28) while
    the present value and the factor fit: ``diagnostics.not_computed`` then lists it with the
    reason code ``out_of_range`` and the inputs to change.
    """
    payload: dict[str, Any] = {
        "payment": payment,
        "rate": rate,
        "periods": periods,
        "timing": timing,
    }
    if growth is not None:
        payload["growth"] = growth
    return run("tvm.annuity", payload, number_format=number_format)


def perpetuity(
    payment: Number,
    rate: Number,
    *,
    timing: AnnuityTiming,
    growth: Number | None = None,
    number_format: str | None = None,
) -> Result:
    """Present value of a level (default) or growing perpetuity (Gordon), ordinary or due."""
    payload: dict[str, Any] = {"payment": payment, "rate": rate, "timing": timing}
    if growth is not None:
        payload["growth"] = growth
    return run("tvm.perpetuity", payload, number_format=number_format)


def future_value(
    rate: Number,
    periods: int,
    *,
    timing: AnnuityTiming,
    present_value: Number | None = None,
    payment: Number | None = None,
    number_format: str | None = None,
) -> Result:
    """Value at t = n of a present amount and level payments at a rate per period.

    Amounts of the same sign accumulate; a negative amount is a withdrawal. Give at least one
    of ``present_value`` and ``payment``.

    Examples:
        >>> future_value("0.01", 12, payment=1000, timing="ordinary").future_value
        Decimal('12682.5030131969720661201')
    """
    payload: dict[str, Any] = {"rate": rate, "periods": periods, "timing": timing}
    if present_value is not None:
        payload["present_value"] = present_value
    if payment is not None:
        payload["payment"] = payment
    return run("tvm.future_value", payload, number_format=number_format)


def payback(
    cash_flows: Sequence[Number],
    *,
    interpolation: Interpolation,
    rate: Number | None = None,
    number_format: str | None = None,
) -> Result:
    """Payback period and, with ``rate``, discounted payback period. The first flow is at t = 0
    and the first non-zero flow is the investment, a negative amount.

    ``interpolation`` is required: ``"linear"`` spreads the flow of the period of recovery
    evenly, ``"whole_period"`` counts the recovery at the end of the period. A series not
    recovered within the horizon returns ``payback_period`` ``None`` and ``recovered`` False,
    with the reason in ``diagnostics.not_computed``; ``cumulative_negative_again`` says whether
    the cumulative value falls below zero again after the recovery.

    Examples:
        >>> payback([-1000, 300, 400, 500, 200], interpolation="linear").payback_period
        Decimal('2.6')
    """
    payload: dict[str, Any] = {"cash_flows": list(cash_flows), "interpolation": interpolation}
    if rate is not None:
        payload["rate"] = rate
    return run("tvm.payback", payload, number_format=number_format)


def profitability_index(
    rate: Number, cash_flows: Sequence[Number], *, number_format: str | None = None
) -> Result:
    """Profitability index: present value of the flows after t = 0 divided by the initial
    investment, the negative first flow at t = 0; the NPV is that of :func:`npv`.

    Examples:
        >>> profitability_index("0.10", [-1000, 300, 400, 500, 200]).profitability_index
        Decimal('1.11556587664776996106823304...')
    """
    return run(
        "tvm.profitability_index",
        {"rate": rate, "cash_flows": list(cash_flows)},
        number_format=number_format,
    )


def equivalent_annual_annuity(
    rate: Number, cash_flows: Sequence[Number], *, number_format: str | None = None
) -> Result:
    """Equivalent annual annuity: the level payment at the end of each period, over the life
    of the series, whose present value is its NPV (NPV divided by the ordinary annuity
    factor). "Annual" names the period of the flows.

    Examples:
        >>> equivalent_annual_annuity("0", [-1000, 300, 400, 500, 200]).equivalent_annual_annuity
        Decimal('100')
    """
    return run(
        "tvm.equivalent_annual_annuity",
        {"rate": rate, "cash_flows": list(cash_flows)},
        number_format=number_format,
    )


def xmirr(
    cash_flows: DatedFlows,
    finance_rate: Number,
    reinvest_rate: Number,
    *,
    day_count: DayCount | None = None,
    compounding: Compounding | None = None,
    number_format: str | None = None,
) -> Result:
    """Modified internal rate of return of dated flows ``[(date, amount), ...]``.

    The flows of one instant under the day count are netted, as :func:`xirr` nets them;
    negative ones are discounted to the earliest date at ``finance_rate``, positive ones
    compounded to the latest date at ``reinvest_rate``, with the day count and compounding of
    :func:`xnpv`. Omitted options take the ECMA-376 defaults, listed in
    ``result.meta["defaults_applied"]``. Each entry of ``flows`` has
    ``present_value_at_origin`` (a negative net amount) or ``value_at_horizon`` (a positive
    one); the other is ``None``.

    Examples:
        >>> from datetime import date
        >>> flows = [(date(2024, 1, 1), -1000), (date(2025, 1, 1), 1200)]
        >>> xmirr(flows, "0.10", "0.12", day_count="thirty_360").xmirr
        Decimal('0.2')
    """
    payload: dict[str, Any] = {
        "cash_flows": _dated(cash_flows),
        "finance_rate": finance_rate,
        "reinvest_rate": reinvest_rate,
    }
    if day_count is not None:
        payload["day_count"] = day_count
    if compounding is not None:
        payload["compounding"] = compounding
    return run("tvm.xmirr", payload, number_format=number_format)
