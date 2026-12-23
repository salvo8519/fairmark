"""Financial statements reorganised into an operating and financing view (SPEC-0005).

``reorganise`` takes one or more financial years, in any order, each in the ``statutory`` form
(the aggregates of art. 2424 and 2425 of the Italian Civil Code, ordinary or abridged layout)
or in the ``reclassified`` form (totals already reorganised), and returns per year the
reorganised balance sheet (invested capital, non-operating assets, equity, quasi-equity, the
net financial position with its composition and maturities, debt-like items, current and
non-current amounts for the ratios) and the reorganised income statement (value of production,
value added, EBITDA, operating profit, investing result, profit before financing and taxes,
non-recurring and financing results, profit before tax, income taxes and net income, with the
reconciliations of the two IFRS 18 aligned subtotals with A - B).

Every input is optional. An output is computed when its inputs are given; otherwise it is
``None`` and listed in ``result.not_computed`` with the JSON pointers of the missing inputs, so
an agent can ask only for those. Totals given are checked exactly against their components
(``FM-E026`` when they differ); every relation is listed in ``result.checks``. Amounts are in
the unit of the statements, stated by ``amounts_unit`` and never scaled, as strings or
``Decimal``.

The outputs feed other methods unchanged: ``sources.net_financial_position.position``,
``non_operating_assets`` and ``sources.debt_like_items`` go to ``fm.dcf.fcff``;
``current_non_current`` to ``fm.ratios.liquidity`` and ``fm.ratios.capital_structure``;
``income_statement.operating_profit`` and ``depreciation_and_amortisation`` to
``fm.dcf.free_cash_flows``; ``revenue``, ``ebitda`` (with ``ebitda_definition``) and
``net_income`` to ``fm.ratios.profitability``; ``profit_before_financing_and_taxes`` and
``interest_and_other_financial_charges`` to ``fm.ratios.debt_service``.

On request (``net_financial_position_views=["esma"]``), each statutory year also gives
``sources.net_financial_position.esma_view``: the ESMA table of net financial indebtedness
(lines A to M) with its reconciliation with the functional net financial position. It is a
disclosure view only: the functional net financial position stays the one other methods take.
"""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from typing import Any

from ._core import Result, run


def reorganise(
    years: Sequence[Mapping[str, Any]],
    treatments: Mapping[str, Any] | None = None,
    adjustments: Sequence[Mapping[str, Any]] | None = None,
    *,
    amounts_unit: str | None = None,
    net_financial_position_views: Sequence[str] | None = None,
    esma_placements: Mapping[str, str] | None = None,
    number_format: str | None = None,
) -> Result:
    """Reorganise one or more financial years (``statements.reorganise``).

    ``years``: in any order, each ``{"label": ..., "date": ..., "statutory": {...}}`` or
    ``{"reclassified": {...}}``; the engine sorts them by ``date``, which every year gives when
    there is more than one (a single year may omit it), and returns them oldest first, each
    with its ``input_pointer``. A node with a total and parts (``receivables``, ``equity``,
    ``payables`` and the others) may be given as one decimal, its total. ``treatments``
    (stated once):
    ``financial_fixed_assets`` (``operating``, ``non_operating`` or ``financial_asset``),
    ``shareholder_loans`` (``financial_debt`` or ``quasi_equity``) and
    ``derivative_liabilities``, each needed only when its aggregate is given and not zero, and
    ``write_downs_of_receivables`` and ``write_downs_of_fixed_assets`` (``operating`` by
    default, or ``investing``).
    ``adjustments``: labelled moves of Appendix C, one entry per adjustment and year, each with
    ``kind``, ``date`` (the year's), ``label``, ``reason``, the fields of the kind and
    ``amount`` (a ``lease`` gives its seven amounts instead); a year with no entry has no such
    adjustment. ``amounts_unit``: ``units``, ``thousands`` or ``millions``, echoed in the
    result and never applied to a number. ``net_financial_position_views``: ``["esma"]`` adds
    the ESMA view of each year beside the functional net financial position (not given: the
    functional view only). ``esma_placements``: the ESMA line the analyst gives to
    ``shareholder_loans`` and ``intercompany_financing`` (``financial_debt`` when
    interest-bearing, or ``non_current_trade_and_other_payables``: the part beyond one year in
    K), and to ``derivative_liabilities``, ``accrued_interest`` and ``tax_instalments``
    (``financial_debt``, ``non_current_trade_and_other_payables`` or ``excluded``), whose line
    the statements do not give; an item not zero without its placement leaves the lines it
    could enter not computed. No value is defaulted here beyond the
    engine's own defaults, listed in ``result.defaults_applied``; the items of a statutory
    balance sheet taken as zero because they are not given are stated in the conventions,
    not listed there.

    Besides ``years``, the result gives ``changes``: one entry per pair of consecutive years,
    oldest first, with ``from_date``, ``to_date``, ``from_label``, ``to_label`` and eleven
    changes of the balance sheet amounts, each the amount of the later year less that of the
    earlier year, in currency units (``None`` when an amount of either year is not computed,
    listed in ``result.not_computed``); the list is empty for one year.

    Examples:
        >>> r = reorganise(
        ...     [{"label": "2024", "statutory": {"balance_sheet": {
        ...         "subscribed_capital_unpaid": "0",
        ...         "intangible_assets": {"total": "100"}, "tangible_assets": {"total": "900"},
        ...         "financial_fixed_assets": "0", "inventories": "300",
        ...         "receivables": {"total": "500", "beyond_one_year": "0"},
        ...         "current_financial_assets": "0", "cash": "200",
        ...         "prepayments_and_accrued_income": {"total": "0"},
        ...         "equity": {"total": "800"}, "provisions": {"total": "0"},
        ...         "employee_severance_indemnity": {"total": "100"},
        ...         "payables": {"total": "1100", "beyond_one_year": "400",
        ...             "financial_debt": {"total": "600", "beyond_one_year": "400"},
        ...             "shareholder_loans": {"total": "0", "beyond_one_year": "0"}},
        ...         "accruals_and_deferred_income": {"total": "0"}}}}])
        >>> bs = r.years[0]["balance_sheet"]
        >>> bs["operating"]["invested_capital"], bs["sources"]["net_financial_position"]["total"]
        (Decimal('1200'), Decimal('400'))
        >>> bs["total_funds_invested"] == bs["sources"]["total_sources"]
        True
        >>> r = reorganise([{"statutory": {"income_statement": {
        ...     "revenue": "1000", "change_in_product_inventories": "0",
        ...     "own_work_capitalised": "0",
        ...     "other_revenue_and_income": "0", "purchases": "400",
        ...     "change_in_raw_material_inventories": "0", "services": "200",
        ...     "use_of_third_party_assets": "0", "other_operating_expenses": "0",
        ...     "personnel_costs": "250"}}}])
        >>> r.years[0]["income_statement"]["ebitda"]
        Decimal('150')
        >>> r = reorganise(
        ...     [{"label": "2024", "statutory": {"balance_sheet": {
        ...         "financial_fixed_assets": "0", "current_financial_assets": "60000",
        ...         "cash": "240000", "payables": {
        ...             "financial_debt": {"total": "900000", "beyond_one_year": "550000"},
        ...             "shareholder_loans": "0"}}}}],
        ...     net_financial_position_views=["esma"])
        >>> esma = r.years[0]["balance_sheet"]["sources"]["net_financial_position"]["esma_view"]
        >>> esma["liquidity"], esma["total_financial_indebtedness"]
        (Decimal('300000'), Decimal('600000'))
        >>> def year(date, cash, equity):
        ...     return {"date": date, "statutory": {"balance_sheet": {
        ...         "financial_fixed_assets": "0", "current_financial_assets": "0",
        ...         "cash": cash, "equity": {"total": equity}, "payables": {
        ...             "financial_debt": {"total": "600", "beyond_one_year": "400"},
        ...             "shareholder_loans": "0"}}}}
        >>> r = reorganise([year("2023-12-31", "200", "800"), year("2024-12-31", "300", "900")])
        >>> c = r.changes[0]
        >>> c["change_in_net_financial_position"], c["change_in_equity"]
        (Decimal('-100'), Decimal('100'))
    """
    payload: dict[str, Any] = {"years": [dict(y) for y in years]}
    if treatments is not None:
        payload["treatments"] = dict(treatments)
    if adjustments is not None:
        payload["adjustments"] = [dict(a) for a in adjustments]
    if amounts_unit is not None:
        payload["amounts_unit"] = amounts_unit
    if net_financial_position_views is not None:
        payload["net_financial_position_views"] = list(net_financial_position_views)
    if esma_placements is not None:
        payload["esma_placements"] = dict(esma_placements)
    return run("statements.reorganise", payload, number_format=number_format)
