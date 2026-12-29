"""Cost of capital: CAPM with explicit premia, beta relevering, peer betas, cost of debt, WACC.

All rates are annual decimal fractions (``"0.05"`` = 5%). Optional premia default to zero and
every default is listed in ``result.conventions``.

Every ratio of debt to equity carries its required declarations (SPEC-0003 R11): the basis on
which debt and equity are measured (``weight_basis`` or ``debt_to_equity_basis``), the
``capital_structure_reference`` the ratio describes and the ``debt_definition``. They change no
number and are echoed in ``result.conventions``; ``book_value`` needs its justification and
``prescribed`` its ``prescribed_reference``.
"""

from __future__ import annotations

from collections.abc import Iterable, Mapping
from typing import Any, Literal

from ._core import Result, run
from ._types import Number

Formula = Literal["hamada", "harris_pringle"]
RatioBasis = Literal["market_value", "book_value"]
CapitalStructureReference = Literal[
    "current", "target", "industry", "planned_by_buyer", "implied_by_valuation", "prescribed"
]
DebtDefinition = Literal["gross", "net"]


def _put(payload: dict[str, Any], **optional: Any) -> dict[str, Any]:
    payload.update({k: v for k, v in optional.items() if v is not None})
    return payload


def cost_of_equity(
    risk_free_rate: Number,
    equity_risk_premium: Number,
    *,
    levered_beta: Number | None = None,
    relever: Mapping[str, Any] | None = None,
    country_risk_premium: Number | None = None,
    country_exposure: Number | None = None,
    size_premium: Number | None = None,
    specific_risk_premium: Number | None = None,
    specific_risk_justification: str | None = None,
    number_format: str | None = None,
) -> Result:
    """Cost of equity by CAPM: rf + beta * ERP + CRP * lambda + size + specific premium.

    Give either ``levered_beta`` or ``relever`` (a mapping with ``unlevered_beta``,
    ``debt_to_equity``, ``tax_rate``, ``formula``, the declarations ``debt_to_equity_basis``,
    ``capital_structure_reference`` and ``debt_definition``, and optionally ``debt_beta``,
    ``debt_to_equity_basis_justification`` and ``prescribed_reference``). A non-zero specific
    premium requires a written justification; a justification without a non-zero premium, and a
    ``country_exposure`` without a non-zero ``country_risk_premium``, are refused.

    Examples:
        >>> cost_of_equity("0.03", "0.05", levered_beta="1.2").cost_of_equity
        Decimal('0.09')
    """
    payload = _put(
        {"risk_free_rate": risk_free_rate, "equity_risk_premium": equity_risk_premium},
        levered_beta=levered_beta,
        relever=dict(relever) if relever is not None else None,
        country_risk_premium=country_risk_premium,
        country_exposure=country_exposure,
        size_premium=size_premium,
        specific_risk_premium=specific_risk_premium,
        specific_risk_justification=specific_risk_justification,
    )
    return run("coc.cost_of_equity", payload, number_format=number_format)


def beta_relever(
    beta: Number,
    *,
    direction: Literal["relever", "unlever"],
    debt_to_equity: Number,
    tax_rate: Number,
    formula: Formula,
    debt_to_equity_basis: RatioBasis,
    capital_structure_reference: CapitalStructureReference,
    debt_definition: DebtDefinition,
    debt_beta: Number | None = None,
    debt_to_equity_basis_justification: str | None = None,
    prescribed_reference: str | None = None,
    number_format: str | None = None,
) -> Result:
    """Relever an unlevered beta at a D/E, or unlever a levered beta.

    Examples:
        >>> beta_relever(
        ...     "0.8", direction="relever", debt_to_equity="0.5", tax_rate="0.24",
        ...     formula="hamada", debt_to_equity_basis="market_value",
        ...     capital_structure_reference="target", debt_definition="gross",
        ... ).beta
        Decimal('1.104')
    """
    payload = _put(
        {
            "beta": beta,
            "direction": direction,
            "debt_to_equity": debt_to_equity,
            "tax_rate": tax_rate,
            "formula": formula,
            "debt_to_equity_basis": debt_to_equity_basis,
            "capital_structure_reference": capital_structure_reference,
            "debt_definition": debt_definition,
        },
        debt_beta=debt_beta,
        debt_to_equity_basis_justification=debt_to_equity_basis_justification,
        prescribed_reference=prescribed_reference,
    )
    return run("coc.beta_relever", payload, number_format=number_format)


def beta_peers(
    peers: Iterable[Mapping[str, Any]],
    *,
    formula: Formula,
    statistic: Literal["mean", "median"],
    procedure: Literal["unlever_each_then_aggregate", "aggregate_then_unlever"],
    target_debt_to_equity: Number,
    target_tax_rate: Number,
    debt_to_equity_basis: RatioBasis,
    capital_structure_reference: CapitalStructureReference,
    debt_definition: DebtDefinition,
    sector_tax_rate: Number | None = None,
    sector_debt_to_equity_measure: Literal["aggregate", "median"] | None = None,
    debt_beta: Number | None = None,
    debt_to_equity_basis_justification: str | None = None,
    prescribed_reference: str | None = None,
    number_format: str | None = None,
) -> Result:
    """Beta of the company from the betas of comparable companies, by one of two procedures.

    ``unlever_each_then_aggregate`` unlevers each comparable at its own D/E and tax rate and
    takes the mean or median of the unlevered betas; ``aggregate_then_unlever`` takes the mean
    or median of the levered betas and unlevers it at the sector D/E
    (``sector_debt_to_equity_measure``, ``aggregate`` or ``median``) and ``sector_tax_rate``.
    Either way the result is relevered at the target structure. Each peer is a mapping with
    ``name``, ``levered_beta``, either ``debt_to_equity`` or ``debt`` and ``equity`` (amounts in
    one currency and unit), and ``tax_rate`` with the first procedure only.

    Examples:
        >>> beta_peers(
        ...     [{"name": "A", "levered_beta": "1.2", "debt": "40", "equity": "100"},
        ...      {"name": "B", "levered_beta": "0.9", "debt": "5", "equity": "50"},
        ...      {"name": "C", "levered_beta": "1.8", "debt": "150", "equity": "250"}],
        ...     formula="hamada", statistic="median", procedure="aggregate_then_unlever",
        ...     sector_debt_to_equity_measure="median", sector_tax_rate="0.25",
        ...     target_debt_to_equity="0.5", target_tax_rate="0.25",
        ...     debt_to_equity_basis="market_value", capital_structure_reference="target",
        ...     debt_definition="gross",
        ... ).selected_unlevered_beta
        Decimal('0.9230769230769230769230769231')
    """
    payload = _put(
        {
            "peers": [dict(p) for p in peers],
            "formula": formula,
            "statistic": statistic,
            "procedure": procedure,
            "target_debt_to_equity": target_debt_to_equity,
            "target_tax_rate": target_tax_rate,
            "debt_to_equity_basis": debt_to_equity_basis,
            "capital_structure_reference": capital_structure_reference,
            "debt_definition": debt_definition,
        },
        sector_tax_rate=sector_tax_rate,
        sector_debt_to_equity_measure=sector_debt_to_equity_measure,
        debt_beta=debt_beta,
        debt_to_equity_basis_justification=debt_to_equity_basis_justification,
        prescribed_reference=prescribed_reference,
    )
    return run("coc.beta_peers", payload, number_format=number_format)


def cost_of_debt(
    tax_rate: Number,
    *,
    pre_tax_cost_of_debt: Number | None = None,
    risk_free_rate: Number | None = None,
    credit_spread: Number | None = None,
    number_format: str | None = None,
) -> Result:
    """Pre-tax and after-tax cost of debt; give ``pre_tax_cost_of_debt`` or rate plus spread."""
    payload = _put(
        {"tax_rate": tax_rate},
        pre_tax_cost_of_debt=pre_tax_cost_of_debt,
        risk_free_rate=risk_free_rate,
        credit_spread=credit_spread,
    )
    return run("coc.cost_of_debt", payload, number_format=number_format)


def wacc(
    cost_of_equity: Number,
    pre_tax_cost_of_debt: Number,
    tax_rate: Number,
    *,
    weight_basis: RatioBasis,
    capital_structure_reference: CapitalStructureReference,
    debt_definition: DebtDefinition,
    debt_to_equity: Number | None = None,
    debt_weight: Number | None = None,
    weight_basis_justification: str | None = None,
    prescribed_reference: str | None = None,
    number_format: str | None = None,
) -> Result:
    """WACC = E/V * ke + D/V * kd * (1 - t); give ``debt_to_equity`` or ``debt_weight``.

    Examples:
        >>> wacc(
        ...     "0.10", "0.06", "0.25", debt_weight="0.3", weight_basis="market_value",
        ...     capital_structure_reference="target", debt_definition="gross",
        ... ).wacc
        Decimal('0.0835')
    """
    payload = _put(
        {
            "cost_of_equity": cost_of_equity,
            "pre_tax_cost_of_debt": pre_tax_cost_of_debt,
            "tax_rate": tax_rate,
            "weight_basis": weight_basis,
            "capital_structure_reference": capital_structure_reference,
            "debt_definition": debt_definition,
        },
        debt_to_equity=debt_to_equity,
        debt_weight=debt_weight,
        weight_basis_justification=weight_basis_justification,
        prescribed_reference=prescribed_reference,
    )
    return run("coc.wacc", payload, number_format=number_format)
