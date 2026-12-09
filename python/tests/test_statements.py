"""The Python helper of statements.reorganise (SPEC-0005): its docstring example runs, and the
outputs reach the methods that take them through the Python API (AC9)."""

from __future__ import annotations

import doctest
from decimal import Decimal

import fairmark as fm
from fairmark import statements


def test_the_docstring_example_runs() -> None:
    failures, tried = doctest.testmod(statements, raise_on_error=False)
    assert tried > 0
    assert failures == 0


def test_the_net_financial_position_reaches_dcf_fcff_unchanged() -> None:
    r = statements.reorganise(
        [
            {
                "statutory": {
                    "balance_sheet": {
                        "cash": "200",
                        "current_financial_assets": "0",
                        "financial_fixed_assets": "0",
                        "payables": {
                            "total": "600",
                            "financial_debt": {"total": "600"},
                            "shareholder_loans": {"total": "0"},
                        },
                    }
                }
            }
        ]
    )
    position = r.years[0]["balance_sheet"]["sources"]["net_financial_position"]["position"]
    v = fm.dcf.fcff([fm.dcf.given(["100", "100"])], wacc="0.10", net_financial_position=position)
    assert v.bridge["net_financial_position"] == Decimal("400")
    nc = r.raw["diagnostics"]["not_computed"]
    assert any(e["pointer"].endswith("/balance_sheet/operating/invested_capital") for e in nc)


def test_a_label_that_looks_like_a_number_stays_text() -> None:
    """Review of PR 1 (item 6): labels name things; "2024" is not the amount 2024."""
    r = statements.reorganise(
        [{"label": "2024", "statutory": {"balance_sheet": {"cash": "100"}}}],
        adjustments=[
            {
                "kind": "operating_cash",
                "label": "1000",
                "reason": "minimum cash",
                "amount": "10",
            }
        ],
    )
    assert r.years[0]["label"] == "2024"
    assert r.years[0]["adjustments_applied"][0]["label"] == "1000"
    assert r.years[0]["adjustments_applied"][0]["amount"] == Decimal("10")


def test_dated_years_in_any_order_with_a_unit_and_a_total_as_one_decimal() -> None:
    """SPEC-0014 R20, R22, R24, R25: years sorted by date, flat adjustments keyed by date, a
    node total written as one decimal and the unit echoed."""
    year = {"balance_sheet": {"cash": "100", "receivables": "50"}}
    r = statements.reorganise(
        [
            {"date": "2024-12-31", "statutory": year},
            {"date": "2023-12-31", "statutory": year},
        ],
        adjustments=[
            {
                "kind": "operating_cash",
                "label": "Minimum cash",
                "reason": "Operations",
                "date": "2024-12-31",
                "amount": "10",
            }
        ],
        amounts_unit="thousands",
    )
    assert [y["input_pointer"] for y in r.years] == ["/years/1", "/years/0"]
    assert r.years[0]["adjustments_applied"] == []
    assert r.years[1]["adjustments_applied"][0]["input_pointer"] == "/adjustments/0"
    assert r.raw["value"]["amounts_unit"] == "thousands"
