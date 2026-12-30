"""The Python helper of statements.cash_flows (SPEC-0011): its docstring example runs, the same
payload serves statements.reorganise, and the free cash flow lines reach dcf.free_cash_flows
unchanged (AC11, ADR 0014 G9)."""

from __future__ import annotations

from decimal import Decimal
from pathlib import Path
from typing import Any

import yaml

import fairmark as fm
from fairmark import statements

ROOT = Path(__file__).resolve().parents[2]


def company() -> dict[str, Any]:
    """The synthetic company of AC1, the input of its golden case."""
    path = ROOT / "tests/golden/statements.cash_flows/synthetic-ordinary.yaml"
    case: dict[str, Any] = yaml.safe_load(path.read_text(encoding="utf-8"))
    return case["input"]


def test_the_helper_runs_the_method() -> None:
    inp = company()
    r = statements.cash_flows(
        inp["years"],
        inp["treatments"],
        classification=inp["classification"],
        movements=inp["movements"],
        free_cash_flow_taxes=inp["free_cash_flow_taxes"],
        amounts_unit=inp["amounts_unit"],
    )
    pair = r.pairs[0]
    assert pair["change_in_cash"] == Decimal("120000")
    totals = [
        pair[s]["total"]
        for s in ("operating_activities", "investing_activities", "financing_activities")
    ]
    assert totals == [Decimal("382000"), Decimal("-282000"), Decimal("20000")]


def test_the_same_years_serve_reorganise() -> None:
    inp = company()
    r = statements.reorganise(inp["years"], inp["treatments"], amounts_unit=inp["amounts_unit"])
    assert r.changes[0]["change_in_net_financial_position"] == Decimal("-80000")


def test_the_free_cash_flow_lines_reach_dcf_free_cash_flows() -> None:
    inp = company()
    r = fm.run("statements.cash_flows", inp)
    pair = r.pairs[0]
    taxes = inp["free_cash_flow_taxes"]
    f = fm.run(
        "dcf.free_cash_flows",
        {
            "periods": [pair["free_cash_flow_lines"]],
            "notional_tax_rate": taxes["notional_tax_rate"],
            "negative_ebit": taxes["negative_ebit"],
        },
    )
    assert f.free_cash_flows_to_firm == [pair["free_cash_flow_to_firm"]]
    assert f.free_cash_flows_to_equity == [pair["free_cash_flow_to_equity"]]
