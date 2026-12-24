"""SPEC-0001 Decision 24 (issue #197): the DCF from a vector of cash flows and one rate, through
the Python helpers. The engine fills in the documented defaults; the helpers only omit the
fields that were not given."""

from __future__ import annotations

from decimal import Decimal as D

import pytest

import fairmark as fm

FLOWS = ["120", "135", "150", "160", "170"]


def test_minimal_call_works_and_reports_its_defaults() -> None:
    r = fm.dcf.fcff(flows=FLOWS, wacc="0.09")
    # tests/golden/dcf.fcff/flows-only-single-wacc.yaml (50-digit reference).
    assert r.value_of_operations == D("563.38243366056148746628356553")
    fields = [d["pointer"] for d in r.meta["defaults_applied"]]
    assert fields == [  # input order (SPEC-0013 R9): `periods` before `projection`
        "/stages/0/periods",
        "/stages/0/projection",
        "/cash_flow_terms",
        "/discount_rate_terms",
        "/timing",
        "/terminal",
        "/net_financial_position",
        # SPEC-0001 R47: the bridge lists not given, `[]` each.
        "/non_operating_assets",
        "/debt_like_items",
        "/non_controlling_interests",
    ]
    assert any(c.startswith("warning FM-W005: no terminal value") for c in r.conventions)
    # Decision 25 (#261): no net financial position, a reported default of zero and a warning.
    assert any(c.startswith("warning FM-W012: no net financial position") for c in r.conventions)
    assert r.equity_value == r.enterprise_value


def test_minimal_call_equals_tvm_npv_of_the_same_flows() -> None:
    dcf = fm.dcf.fcff(flows=FLOWS, wacc="0.09")
    npv = fm.run("tvm.npv", {"rate": "0.09", "cash_flows": ["0", *FLOWS]})
    assert dcf.value_of_operations == npv.npv


def test_explicit_choices_prevail_and_hash_like_the_minimal_call() -> None:
    minimal = fm.dcf.fcff(flows=FLOWS, wacc="0.09")
    explicit = fm.dcf.fcff(
        [fm.dcf.given(FLOWS)],
        cash_flow_terms="nominal",
        discount_rate_terms="nominal",
        timing="end_of_period",
        terminal=fm.dcf.no_terminal(),
        wacc="0.09",
    )
    # Only the net financial position and the bridge lists, not given in either call, keep their
    # defaults (Decision 25, R47).
    assert [d["pointer"] for d in explicit.meta["defaults_applied"]] == [
        "/net_financial_position",
        "/non_operating_assets",
        "/debt_like_items",
        "/non_controlling_interests",
    ]
    assert explicit.meta["input_hash"] == minimal.meta["input_hash"]
    assert explicit.value == minimal.value


def test_net_financial_position_given_as_zero_is_a_true_zero() -> None:
    zero = {"gross_debt": "0", "cash": "0"}
    r = fm.dcf.fcff(flows=FLOWS, wacc="0.09", net_financial_position=zero)
    assert "/net_financial_position" not in [
        d["pointer"] for d in r.meta.get("defaults_applied", [])
    ]
    # No default of zero and no FM-W012; only the default `[]` of its other items (R54).
    assert not any("net financial position not given" in c for c in r.conventions)
    assert "FM-W012" not in [w["code"] for w in r.warnings]
    assert "/net_financial_position/other_items" in [
        d["pointer"] for d in r.meta.get("defaults_applied", [])
    ]
    assert r.equity_value == r.enterprise_value


def test_fcfe_minimal_call_and_given_terminal_value() -> None:
    r = fm.dcf.fcfe(
        flows=["80", "85", "92", "96", "101"],
        cost_of_equity="0.11",
        terminal=fm.dcf.given_terminal("1500"),
    )
    # tests/golden/dcf.fcfe/terminal-given-equity-basis.yaml (50-digit reference).
    assert r.terminal["technique"] == "given"
    assert r.terminal["terminal_value"] == D("1500")
    assert "/terminal" not in [d["pointer"] for d in r.meta["defaults_applied"]]


def test_stages_and_flows_together_are_refused() -> None:
    with pytest.raises(TypeError, match="not both"):
        fm.dcf.fcff([fm.dcf.given(FLOWS)], flows=FLOWS, wacc="0.09")
