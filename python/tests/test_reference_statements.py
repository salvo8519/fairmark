"""SPEC-0005 against the independent 50-digit reference (scripts/reference_statements.py).

Seeded random statements, deterministic and dependency-free, in the statutory form (with random
treatments, overrides and adjustments of every kind, the lease double entry included, and random
gaps in the inputs) and in the reclassified form: every balance sheet and income statement
output, every reconciliation, every current and non-current amount, every check status, every
output not computed (from `diagnostics`, SPEC-0012) and every default must equal the reference.
The golden cases pin selected companies; this test covers the space between them.
"""

from __future__ import annotations

import copy
import importlib.util
import json
import random
import sys
from decimal import Decimal as D
from pathlib import Path
from typing import Any

import pytest
from golden_yaml import load_case

import fairmark as fm

_gs_spec = importlib.util.spec_from_file_location(
    "golden_schema", Path(__file__).resolve().parents[2] / "scripts" / "golden_schema.py"
)
assert _gs_spec and _gs_spec.loader
gs = importlib.util.module_from_spec(_gs_spec)
_gs_spec.loader.exec_module(gs)
INPUT_SCHEMA = fm.input_schema("statements.reorganise")

ROOT = Path(__file__).resolve().parents[2]
_spec = importlib.util.spec_from_file_location(
    "ref_statements", ROOT / "scripts/reference_statements.py"
)
assert _spec and _spec.loader
ref = importlib.util.module_from_spec(_spec)
sys.modules["ref_statements"] = ref  # dataclasses resolve annotations through sys.modules
_spec.loader.exec_module(ref)

RNG = random.Random(20261108)
OPTIONAL = [
    "subscribed_capital_unpaid",
    "intangible_assets",
    "tangible_assets",
    "financial_fixed_assets",
    "inventories",
    "receivables",
    "current_financial_assets",
    "cash",
    "prepayments_and_accrued_income",
    "provisions",
    "employee_severance_indemnity",
    "payables",
    "accruals_and_deferred_income",
]


def amount(hi: int = 2_000_000) -> int:
    return RNG.randrange(0, hi)


def statutory_year() -> dict[str, Any]:
    """A balanced statutory balance sheet; some aggregates and parts dropped at random."""
    b1, b2, b3, c1, c3, c4 = (amount() for _ in range(6))
    c2, d, a = amount(), amount(100_000), RNG.choice([0, 0, amount(50_000)])
    a_within = RNG.choice([0, amount(10_000)])
    c2 += a_within
    prov, tfr, fd, sl, other, e = (amount(800_000) for _ in range(6))
    deriv = RNG.choice([0, prov // 3])
    e_within = RNG.choice([0, amount(20_000)])
    payables = fd + sl + other + e_within
    assets = a + b1 + b2 + b3 + c1 + c2 + c3 + c4 + d
    equity = assets - prov - tfr - payables - e
    bs: dict[str, Any] = {
        "subscribed_capital_unpaid": str(a),
        "intangible_assets": {"gross": str(b1 + 1000), "accumulated": "1000"},
        "tangible_assets": {"total": str(b2)},
        "financial_fixed_assets": str(b3),
        "inventories": str(c1),
        "receivables": {
            "total": str(c2),
            "beyond_one_year": str(c2 // 4),
            "trade": str(c2 // 2),
            "subscribed_capital_unpaid": str(a_within),
        },
        "current_financial_assets": str(c3),
        "cash": str(c4),
        "prepayments_and_accrued_income": {"total": str(d), "beyond_one_year": str(d // 5)},
        "fixed_assets": str(b1 + b2 + b3),
        "current_assets": str(c1 + c2 + c3 + c4),
        "total_assets": str(assets),
        "equity": {"total": str(equity)},
        "provisions": {"total": str(prov), "of_which_derivative_liabilities": str(deriv)},
        "employee_severance_indemnity": {"total": str(tfr), "beyond_one_year": str(tfr // 2)},
        "payables": {
            "total": str(payables),
            "beyond_one_year": str(fd // 2),
            "financial_debt": {"total": str(fd), "beyond_one_year": str(fd // 2)},
            "shareholder_loans": {"total": str(sl), "beyond_one_year": str(sl // 3)},
            "trade": str(other // 2),
            "accruals_and_deferred_income": str(e_within),
        },
        "accruals_and_deferred_income": {"total": str(e)},
        "total_liabilities_and_equity": str(assets),
    }
    for key in OPTIONAL:
        if RNG.random() < 0.08:
            del bs[key]
            # The totals stay given half of the time: the R15 amounts read them, and an item
            # taken as zero (D1, D2) then meets a given total (FM-E026 or not checked).
            if RNG.random() < 0.5:
                for total in ("fixed_assets", "current_assets", "total_assets"):
                    bs.pop(total, None)
                bs.pop("total_liabilities_and_equity", None)
    for key, sub in (("payables", "shareholder_loans"), ("receivables", "beyond_one_year")):
        if key in bs and RNG.random() < 0.08:
            del bs[key][sub]
    return {"statutory": {"balance_sheet": bs, "income_statement": statutory_income_statement()}}


IS_TOTALS = [
    "value_of_production",
    "costs_of_production",
    "difference_between_value_and_costs_of_production",
    "financial_income_and_charges",
    "value_adjustments_of_financial_assets",
    "profit_before_tax",
]


def statutory_income_statement() -> dict[str, Any]:
    """An income statement by nature whose totals add up; B10 in the ordinary or the abridged
    reading, signed items of both signs; some items and totals dropped at random."""
    a1, a4, a5 = amount(), amount(50_000), amount(80_000)
    a23 = amount(100_000) - 50_000
    b6, b7, b8, b9 = (amount() for _ in range(4))
    ab, c10, d10 = amount(200_000), RNG.choice([0, amount(30_000)]), amount(20_000)
    b11 = amount(60_000) - 30_000
    b12, b13, b14 = amount(20_000), amount(20_000), amount(50_000)
    # A3: C15 is sometimes zero, so that it need not wait for the treatment of B.III.
    c15, c16, c17 = RNG.choice([0, amount(20_000)]), amount(10_000), amount(90_000)
    c17b = amount(6_000) - 3_000
    d18, d19 = amount(5_000), amount(15_000)
    taxes = amount(200_000) - 40_000
    total_a = a1 + a23 + a4 + a5
    total_b = b6 + b7 + b8 + b9 + ab + c10 + d10 + b11 + b12 + b13 + b14
    total_c = c15 + c16 - c17 + c17b
    total_d = d18 - d19
    pbt = total_a - total_b + total_c + total_d
    b10: dict[str, Any] = {"write_downs_of_receivables": str(d10)}
    reading = RNG.random()
    if reading < 0.4:
        b10 |= {"depreciation_and_amortisation": str(ab), "write_downs_of_fixed_assets": str(c10)}
        if RNG.random() < 0.5:
            b10["total"] = str(ab + c10 + d10)
    elif reading < 0.5:
        # D1-IS: the group and its B10 a, b part, B10 c derived.
        b10 |= {
            "value_adjustments_of_fixed_assets": str(ab + c10),
            "depreciation_and_amortisation": str(ab),
        }
    elif reading < 0.8 or c10 != 0:
        # Abridged layout: B10 a to c as one amount with its B10 c part (Decision 8).
        b10 |= {
            "value_adjustments_of_fixed_assets": str(ab + c10),
            "write_downs_of_fixed_assets": str(c10),
        }
    else:
        b10["value_adjustments_of_fixed_assets"] = str(ab)
    inc: dict[str, Any] = {
        "revenue": str(a1),
        "change_in_product_inventories": str(a23),
        "own_work_capitalised": str(a4),
        "other_revenue_and_income": str(a5),
        "purchases": str(b6),
        "services": str(b7),
        "use_of_third_party_assets": str(b8),
        "personnel_costs": str(b9),
        "depreciation_and_write_downs": b10,
        "change_in_raw_material_inventories": str(b11),
        "provisions_for_risks": str(b12),
        "other_provisions": str(b13),
        "other_operating_expenses": str(b14),
        "income_from_equity_investments": str(c15),
        "other_financial_income": str(c16),
        "interest_and_other_financial_charges": str(c17),
        "exchange_gains_and_losses": str(c17b),
        "revaluations_of_financial_assets": str(d18),
        "write_downs_of_financial_assets": str(d19),
        "value_of_production": str(total_a),
        "costs_of_production": str(total_b),
        "difference_between_value_and_costs_of_production": str(total_a - total_b),
        "financial_income_and_charges": str(total_c),
        "value_adjustments_of_financial_assets": str(total_d),
        "profit_before_tax": str(pbt),
        "income_taxes": str(taxes),
        "profit_or_loss_for_the_year": str(pbt - taxes),
    }
    for key in IS_TOTALS:
        if RNG.random() < 0.4:
            del inc[key]
    for key in list(inc):
        if key not in IS_TOTALS and RNG.random() < 0.04:
            del inc[key]
    return inc


def adjustments(n: int, years: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Adjustments of every kind, each within a small share of its source."""
    kinds = [
        ("non_operating_asset", {"aggregate": "tangible_assets"}),
        ("financial_receivable", {"maturity": RNG.choice(["within_one_year", "beyond_one_year"])}),
        ("operating_cash", {}),
        ("accrued_interest", {}),
        ("tax_instalments", {"maturity": "beyond_one_year"}),
        ("non_current_trade_payables", {}),
        ("debt_like_provision", {"aggregate": "employee_severance_indemnity"}),
        ("dividends_declared", {}),
        (
            "investing",
            {"aggregate": RNG.choice(["other_revenue_and_income", "other_operating_expenses"])},
        ),
        (
            "investing",
            {"aggregate": "other_operating_expenses", "related_non_operating_asset": "Land"},
        ),
        ("non_recurring", {"aggregate": RNG.choice(NON_RECURRING)}),
        ("non_recurring", {"aggregate": RNG.choice(NON_RECURRING)}),
        ("lease", {}),
    ]
    out = []
    for kind, extra in RNG.sample(kinds, RNG.randrange(0, len(kinds) + 1)):
        amounts: list[Any] = [
            None if RNG.random() < 0.3 or "reclassified" in y else str(RNG.randrange(0, 5))
            for y in years
        ]
        if kind == "lease":
            amounts = [None if a is None else lease_amounts() for a in amounts]
        # One label per adjustment: in version 3 kind, label and date identify an entry (R22).
        adj = {
            "kind": kind,
            "label": f"{kind} item {len(out)}",
            "reason": "test",
            **extra,
            "amounts": amounts,
        }
        if kind == "debt_like_provision" and RNG.random() < 0.6:
            # P2: the interest cost of the severance indemnity, where the adjustment applies.
            adj["interest_cost"] = [
                None if a is None or RNG.random() < 0.3 else str(RNG.randrange(0, 3))
                for a in amounts
            ]
        out.append(adj)
    return out


NON_RECURRING = [
    "revenue",
    "other_revenue_and_income",
    "purchases",
    "services",
    "use_of_third_party_assets",
    "personnel_costs",
    "depreciation_and_amortisation",
    "write_downs_of_fixed_assets",
    "write_downs_of_receivables",
    "provisions_for_risks",
    "other_provisions",
    "other_operating_expenses",
    "income_from_equity_investments",
    "other_financial_income",
    "interest_and_other_financial_charges",
    "exchange_gains_and_losses",
]


def lease_amounts() -> dict[str, str]:
    liability = amount(300_000)
    return {
        "asset": str(amount(300_000)),
        "liability": str(liability),
        "liability_current": str(liability // RNG.choice([2, 3, 4])),
        "prepayment": str(RNG.choice([0, 0, amount(3_000)])),
        "payments": str(amount(5_000)),
        "depreciation": str(amount(40_000)),
        "interest": str(amount(10_000)),
    }


def reclassified_year() -> dict[str, Any]:
    ofa, prov = amount(), amount(500_000)
    parts = {
        k: amount(800_000) for k in ("trade_receivables", "inventories", "other_operating_assets")
    }
    parts |= {k: amount(400_000) for k in ("trade_payables", "other_operating_liabilities")}
    owc = sum(int(v) for k, v in parts.items() if "payables" not in k and "liabilities" not in k)
    owc -= parts["trade_payables"] + parts["other_operating_liabilities"]
    noa = amount(300_000)
    ic = ofa + owc - prov
    gross, cash, item = amount(), amount(), amount(100_000)
    nfp = gross - cash + item
    dl = amount(100_000)
    equity = ic + noa - nfp - dl
    bs: dict[str, Any] = {
        "operating_fixed_assets": str(ofa),
        "operating_working_capital": {"total": str(owc), **{k: str(v) for k, v in parts.items()}},
        "operating_provisions": str(prov),
        "invested_capital": str(ic),
        "non_operating_assets": [{"label": "Land", "value": str(noa)}],
        "total_funds_invested": str(ic + noa),
        "equity": str(equity),
        "quasi_equity_items": [],
        "net_financial_position": {
            "total": str(nfp),
            "position": {
                "gross_debt": str(gross),
                "cash": str(cash),
                "other_items": [{"name": "Leases", "amount": str(item)}],
            },
            "current": str(nfp - gross // 2),
            "non_current": str(gross // 2),
        },
        "debt_like_items": [
            {"label": "Pensions", "value": str(dl), "measurement_basis": "book_value"}
        ],
        "total_sources": str(ic + noa),
    }
    if RNG.random() < 0.2:
        # Only the parts of the net financial position: its total is their sum (R5).
        nfp_node = bs["net_financial_position"]
        bs["net_financial_position"] = {
            "current": nfp_node["current"],
            "non_current": nfp_node["non_current"],
        }
    for key in list(bs):
        if RNG.random() < 0.1:
            del bs[key]
    return {"reclassified": {"balance_sheet": bs, "income_statement": reclassified_is()}}


def reclassified_is() -> dict[str, Any]:
    """Reclassified income statement totals that add up by Appendix B.2; some dropped, and one
    total off by one now and then."""
    va, personnel, op, inv = amount(), amount(800_000), amount(500_000), amount(80_000) - 40_000
    nr, fin, taxes = amount(40_000) - 20_000, -amount(90_000), amount(150_000)
    ebitda = va - personnel
    vop, dna = amount(), amount(200_000)
    operating_investments = RNG.choice([0, amount(20_000)])
    pbft = op + inv
    pbt = pbft + nr + fin
    inc = {
        "revenue": str(amount()),
        "value_of_production": str(vop),
        "external_costs": str(vop - va),
        "other_charges_below_ebitda": str(abs(ebitda - dna - op + operating_investments)),
        "income_from_operating_investments": str(operating_investments),
        "purchases": str(amount()),
        "materials_consumed": str(amount() - 100_000),
        "value_added": str(va),
        "personnel_costs": str(personnel),
        "ebitda": str(ebitda + RNG.choice([0] * 30 + [1])),
        "depreciation_and_amortisation": str(dna),
        "operating_profit": str(op),
        "investing_result": str(inv),
        "profit_before_financing_and_taxes": str(pbft),
        "non_recurring_result": str(nr),
        "financing_result": str(fin),
        "interest_and_other_financial_charges": str(amount(90_000)),
        "profit_before_tax": str(pbt),
        "income_taxes": str(taxes),
        "net_income": str(pbt - taxes),
    }
    for key in list(inc):
        if RNG.random() < 0.15:
            del inc[key]
    return inc


def loan_split(loans: dict[str, Any]) -> list[dict[str, Any]]:
    """Two parts of the shareholder loans, with maturities that mostly reconcile with the loans'
    (review of PR 1, item 4): sometimes a quasi-equity part, sometimes a maturity left out or
    off by one."""
    total, beyond = int(loans["total"]), int(loans.get("beyond_one_year", "0"))
    first = total // 2
    first_beyond = min(first, beyond)
    parts: list[dict[str, Any]] = [
        {
            "destination": "financial_debt",
            "amount": str(first),
            "label": "Loan A",
            "beyond_one_year": str(first_beyond + RNG.choice([0, 0, 0, 1])),
        },
        {
            "destination": RNG.choice(["financial_debt", "quasi_equity"]),
            "amount": str(total - first),
            "label": "Loan B",
        },
    ]
    if parts[1]["destination"] == "financial_debt" and RNG.random() < 0.8:
        parts[1]["beyond_one_year"] = str(beyond - first_beyond)
    return parts


def call() -> dict[str, Any]:
    n = RNG.randrange(1, 4)
    years = [statutory_year() if RNG.random() < 0.75 else reclassified_year() for _ in range(n)]
    for i, y in enumerate(years):
        y["label"] = str(2020 + i)
        loans = (
            y["statutory"]["balance_sheet"].get("payables", {}).get("shareholder_loans")
            if "statutory" in y
            else None
        )
        if loans is not None and RNG.random() < 0.3:
            y["treatment_overrides"] = {"shareholder_loans": {"split": loan_split(loans)}}
        if "statutory" in y and RNG.random() < 0.2:
            b3 = y["statutory"]["balance_sheet"].get("financial_fixed_assets")
            if b3 is not None:
                half = int(b3) // 2
                y.setdefault("treatment_overrides", {})
                y["treatment_overrides"] |= {
                    "financial_fixed_assets": {
                        "split": [
                            {"destination": "non_operating", "amount": str(half), "label": "Stake"},
                            {
                                "destination": "financial_asset",
                                "amount": str(int(b3) - half),
                                "label": "Bonds",
                            },
                        ]
                    }
                }
    treatments: dict[str, Any] = {}
    for key, options in (
        ("financial_fixed_assets", ["operating", "non_operating", "financial_asset"]),
        ("shareholder_loans", ["financial_debt", "quasi_equity"]),
        ("derivative_liabilities", ["financial_liability", "operating_provision"]),
        ("write_downs_of_receivables", ["investing", "operating"]),
        ("write_downs_of_fixed_assets", ["investing", "operating"]),
    ):
        if RNG.random() < 0.85:
            treatments[key] = RNG.choice(options)
    return {"years": years, "treatments": treatments, "adjustments": adjustments(n, years)}


# SPEC-0012 renamed the pointer fields of the output (R12); the reference writes the names of
# version 1, the same values.
V1_NAMES = {"source_pointer": "source", "source_pointers": "sources"}


def v1_names(node: Any) -> Any:
    if isinstance(node, dict):
        return {V1_NAMES.get(k, k): v1_names(v) for k, v in node.items()}
    if isinstance(node, list):
        return [v1_names(v) for v in node]
    return node


def year_diagnostics(raw: dict[str, Any], i: int) -> tuple[dict[str, str], dict[str, Any]]:
    """The checks and the outputs not computed of year `i`, from `diagnostics` (SPEC-0012 R5,
    R7), in the shape the reference writes: checks by id, outputs not computed by block, each
    `{output, missing}` with `permitted` `[{treatment, destinations}]` for a missing treatment,
    sorted by output."""
    at = f"/value/years/{i}"
    checks = {c["id"]: c["status"] for c in raw["diagnostics"]["checks"] if c["pointer"] == at}
    blocks: dict[str, list[dict[str, Any]]] = {
        "balance_sheet": [],
        "income_statement": [],
        "current_non_current": [],
    }
    for e in raw["diagnostics"]["not_computed"]:
        output = e["pointer"].removeprefix("/value")
        if not output.startswith(f"/years/{i}/"):
            continue
        entry: dict[str, Any] = {
            "output": output,
            "missing": e["missing_any_of"],
        }
        if e["permitted"]:
            entry["permitted"] = [
                {"treatment": p["pointer"], "destinations": p["values"]} for p in e["permitted"]
            ]
        blocks[output.split("/")[3]].append(entry)
    for block in blocks.values():
        block.sort(key=lambda e: e["output"])
    return checks, blocks


def engine_view(raw: dict[str, Any]) -> dict[str, Any]:
    """The engine result reduced to what the reference computes."""
    years = []
    for i, y in enumerate(raw["value"]["years"]):
        checks, not_computed = year_diagnostics(raw, i)
        years.append(
            {
                "form": y["form"],
                "balance_sheet": v1_names(y["balance_sheet"]),
                "income_statement": v1_names(y["income_statement"]),
                "current_non_current": y["current_non_current"],
                "checks": checks,
                "not_computed": not_computed,
            }
        )
    defaults = [(d["pointer"], d["value"]) for d in raw["meta"]["defaults_applied"]]
    return {"years": years, "defaults_applied": defaults}


def version_3(inp: dict[str, Any]) -> tuple[dict[str, Any], list[dict[str, str]]]:
    """The call in the contract of version 3 (SPEC-0014 R19, R22), with, per year, the pointer of
    each adjustment of the call as the reference reads it (version 2) and its pointer in version
    3. The reference keeps reading version 2, so that it stays independent of the engine: years
    dated one financial year apart, oldest first as generated; each adjustment amount of a year
    an entry, adjustments in input order, then years in input order (the convention of
    `scripts/contract_window.py`)."""
    out = copy.deepcopy(inp)
    for i, y in enumerate(out["years"]):
        y["date"] = f"{2020 + i}-12-31"
    entries: list[dict[str, Any]] = []
    pointers: list[dict[str, str]] = [{} for _ in out["years"]]
    for k, adj in enumerate(inp.get("adjustments") or []):
        costs = adj.get("interest_cost") or []
        for i, amount in enumerate(adj["amounts"]):
            if amount is None:
                continue
            e = len(entries)
            entry = {f: v for f, v in adj.items() if f not in ("amounts", "interest_cost")}
            entry["date"] = out["years"][i]["date"]
            if isinstance(amount, dict):
                entry |= amount
            else:
                entry["amount"] = amount
            if i < len(costs) and costs[i] is not None:
                entry["interest_cost"] = costs[i]
            old = f"/adjustments/{k}/amounts/{i}"
            pointers[i][old] = f"/adjustments/{e}" + ("" if isinstance(amount, dict) else "/amount")
            pointers[i][f"/adjustments/{k}/interest_cost/{i}"] = f"/adjustments/{e}/interest_cost"
            pointers[i][f"/adjustments/{k}"] = f"/adjustments/{e}"
            entries.append(entry)
    out["adjustments"] = entries
    return out, pointers


def renamed(node: Any, pointers: dict[str, str]) -> Any:
    """`node` with every adjustment pointer of version 2 written as in version 3."""
    if isinstance(node, dict):
        return {k: renamed(v, pointers) for k, v in node.items()}
    if isinstance(node, list):
        return [renamed(v, pointers) for v in node]
    if isinstance(node, str):
        for old in sorted(pointers, key=len, reverse=True):
            if node == old or node.startswith(old + "/"):
                return pointers[old] + node[len(old) :]
    return node


def the_way_of_the_reference(got: dict[str, Any], expected: dict[str, Any]) -> None:
    """Each output not computed of `got` with, in place of its list of ways to compute it, the
    way the reference writes when the engine offers it (the reference derives every total not
    given from its parts; the engine lists the total given first, then the ways to derive it,
    SPEC-0014 audit N1, which the Rust tests check). An output whose ways do not include the
    reference's keeps the whole list, and the comparison fails."""
    for y_got, y_exp in zip(got["years"], expected["years"], strict=False):
        for block, entries in y_got["not_computed"].items():
            wanted = {e["output"]: e["missing"] for e in y_exp["not_computed"].get(block, [])}
            for e in entries:
                ways = e["missing"]
                reference = wanted.get(e["output"])
                if not ways:
                    e["missing"] = []
                elif reference is not None and sorted(reference) in [sorted(w) for w in ways]:
                    e["missing"] = reference
                else:
                    e["missing"] = ways


def normalise(node: Any) -> Any:
    if isinstance(node, dict):
        return {k: normalise(v) for k, v in node.items()}
    if isinstance(node, list):
        return [normalise(v) for v in node]
    if isinstance(node, tuple):
        return tuple(normalise(v) for v in node)
    if isinstance(node, (D, int)) and not isinstance(node, bool):
        return D(node).normalize()
    if isinstance(node, str):
        try:
            return D(node).normalize() if node.lstrip("-").replace(".", "", 1).isdigit() else node
        except ArithmeticError:
            return node
    return node


def assert_matches_the_reference(inp: dict[str, Any]) -> dict[str, Any] | None:
    """Runs a call of version 2 through the reference and its version 3 through the engine, and
    asserts the same refusal code or the same result; returns the raw result when computed."""
    sent, pointers = version_3(inp)
    try:
        expected = ref.reorganise(copy.deepcopy(inp))
    except ref.RefError as e:
        with pytest.raises(fm.FairmarkError) as err:
            fm.run("statements.reorganise", sent)
        assert err.value.code == e.code, (e.detail, err.value)
        return None
    expected["years"] = [renamed(y, pointers[i]) for i, y in enumerate(expected["years"])]
    raw = fm.run_json("statements.reorganise", sent)
    got = engine_view(raw)
    # The reference lists its defaults in the order it fills them in; the result lists them in
    # input order (SPEC-0013 R9), which only reorders the same entries.
    expected["defaults_applied"].sort(key=lambda d: gs.input_order_key(INPUT_SCHEMA, d[0]))
    the_way_of_the_reference(got, expected)
    assert normalise(got) == normalise(expected)
    return raw


@pytest.mark.parametrize("seed", range(400))
def test_statements_match_the_reference(seed: int) -> None:
    RNG.seed(20261108 + seed)
    inp = call()
    assert_matches_the_reference(inp)


def test_the_random_calls_reach_every_outcome() -> None:
    """The generator is not degenerate: computed, partly computed and refused calls occur."""
    outcomes = set()
    for seed in range(400):
        RNG.seed(20261108 + seed)
        inp = call()
        try:
            r = ref.reorganise(copy.deepcopy(inp))
        except ref.RefError as e:
            outcomes.add(e.code)
            continue
        missing = any(y["not_computed"]["balance_sheet"] for y in r["years"])
        outcomes.add("partial" if missing else "complete")
        for y in r["years"]:
            is_ = y["income_statement"]
            outcomes.add("net income" if is_["net_income"] is not None else "no net income")
            if is_["reconciliations"]["operating_profit"] is not None:
                outcomes.add("reconciled")
            if is_["income_from_operating_investments"] not in (None, 0):
                outcomes.add("operating investments")
            if any("permitted" in e for e in y["not_computed"]["income_statement"]):
                outcomes.add("waits for the treatment")
        for y in r["years"]:
            status = y["checks"].get("interest_cost_within_personnel_costs")
            if status:
                outcomes.add(f"interest cost {status}")
        for adj in inp.get("adjustments") or []:
            if any(c is not None for c in adj.get("interest_cost") or []):
                outcomes.add("interest cost")
    expected = {
        "partial",
        "complete",
        "net income",
        "no net income",
        "reconciled",
        "operating investments",
        "waits for the treatment",
        "interest cost",
        "interest cost reconciled",
        "interest cost not_checked",
    }
    assert expected <= outcomes, outcomes


# ---------------------------------------------------------------- amendment H (R25 to R36)
H_RNG = random.Random(20261219)


def with_amendment_h(inp: dict[str, Any]) -> dict[str, Any]:
    """`inp` with the inputs of amendment H added from their own generator, so that `call()`
    and the base of the regression test of R34 stay as they are: lines of payables to group
    companies and intercompany financing, hedging derivative assets within C.III, the exchange
    gains and losses of C17-bis and signed parts of it, and the ESMA view."""
    out = copy.deepcopy(inp)
    n = len(out["years"])
    for y in out["years"]:
        st = y.get("statutory")
        if st is None:
            continue
        bs, inc = st["balance_sheet"], st["income_statement"]
        pay = bs.get("payables")
        if isinstance(pay, dict) and "total" in pay and H_RNG.random() < 0.7:
            rest = int(pay["total"]) - int(pay.get("financial_debt", {}).get("total", 0))
            line = H_RNG.choice(["to_subsidiaries", "to_associates", "to_parents"])
            pay[line] = str(H_RNG.randrange(0, max(rest, 1)))
        if "current_financial_assets" in bs and H_RNG.random() < 0.5:
            bs["hedging_derivative_assets_within_current_financial_assets"] = str(
                int(bs["current_financial_assets"]) * H_RNG.randrange(0, 40) // 100
            )
        net = inc.get("exchange_gains_and_losses")
        if net is not None and H_RNG.random() < 0.6:
            losses = H_RNG.randrange(0, 5_000)
            inc["exchange_gains"] = str(int(net) + losses + H_RNG.choice([0, 0, 0, 1]))
            if H_RNG.random() < 0.7:
                inc["exchange_losses"] = str(losses)
    if H_RNG.random() < 0.4:
        # A company with none of the items whose ESMA placement is not verified (R30), so that
        # the ESMA view and its reconciliation are computed.
        for y in out["years"]:
            bs = (y.get("statutory") or {}).get("balance_sheet") or {}
            loans = (bs.get("payables") or {}).get("shareholder_loans")
            if isinstance(loans, dict) and "total" in loans:
                amount = int(loans["total"])
                bs["payables"]["total"] = str(int(bs["payables"]["total"]) - amount)
                if "total" in bs.get("equity", {}):
                    bs["equity"]["total"] = str(int(bs["equity"]["total"]) + amount)
                bs["payables"]["shareholder_loans"] = {"total": "0", "beyond_one_year": "0"}
                (y.get("treatment_overrides") or {}).pop("shareholder_loans", None)
            if "of_which_derivative_liabilities" in bs.get("provisions", {}):
                bs["provisions"]["of_which_derivative_liabilities"] = "0"
        out["adjustments"] = [
            a
            for a in out["adjustments"]
            if a["kind"] not in ("accrued_interest", "tax_instalments")
        ]
    for k, counterparty in enumerate(["parents", "subsidiaries"]):
        if H_RNG.random() < 0.6:
            out["adjustments"].append(
                {
                    "kind": "intercompany_financing",
                    "label": f"group loan {k}",
                    "reason": "test",
                    "counterparty": counterparty,
                    "maturity": H_RNG.choice(["within_one_year", "beyond_one_year"]),
                    "amounts": [
                        None
                        if H_RNG.random() < 0.3 or "reclassified" in y
                        else str(H_RNG.randrange(0, 50_000))
                        for y in out["years"]
                    ],
                }
            )
    if H_RNG.random() < 0.7:
        out["adjustments"].append(
            {
                "kind": "non_recurring",
                "label": "exchange part",
                "reason": "test",
                "aggregate": "exchange_gains_and_losses",
                "amounts": [
                    None if "reclassified" in y else str(H_RNG.randrange(-3_000, 3_000))
                    for y in out["years"]
                ][:n],
            }
        )
    if H_RNG.random() < 0.8:
        out["net_financial_position_views"] = ["esma"]
        # R30 as amended on 2026-12-19: placements declared by the analyst, some left out.
        placements = {}
        for item, values in ref.PLACEMENTS.items():
            if H_RNG.random() < 0.7:
                placements[item] = H_RNG.choice(values)
        if placements:
            out["esma_placements"] = placements
    return out


@pytest.mark.parametrize("seed", range(400))
def test_amendment_h_matches_the_reference(seed: int) -> None:
    RNG.seed(20261108 + seed)
    H_RNG.seed(20261219 + seed)
    inp = with_amendment_h(call())
    assert_matches_the_reference(inp)


def test_the_amendment_h_calls_reach_every_outcome() -> None:
    """The generator of amendment H is not degenerate."""
    outcomes = set()
    for seed in range(400):
        RNG.seed(20261108 + seed)
        H_RNG.seed(20261219 + seed)
        inp = with_amendment_h(call())
        try:
            r = ref.reorganise(copy.deepcopy(inp))
        except ref.RefError as e:
            outcomes.add(e.code)
            continue
        for y in r["years"]:
            for rel in (
                "intercompany_financing_within_group_payables",
                "exchange_gains_and_losses_of_which",
            ):
                if rel in y["checks"]:
                    outcomes.add(f"{rel} {y['checks'][rel]}")
            esma = y["balance_sheet"]["sources"]["net_financial_position"].get("esma_view")
            if esma is not None and esma["reconciliation"] is not None:
                outcomes.add("esma reconciled")
            for e in y["not_computed"]["balance_sheet"]:
                if "esma_view" in e["output"] and any(
                    p.startswith("/esma_placements/") for p in e["missing"]
                ):
                    outcomes.add("esma placement required")
    expected = {
        "FM-E026",
        "intercompany_financing_within_group_payables reconciled",
        "exchange_gains_and_losses_of_which reconciled",
        "exchange_gains_and_losses_of_which not_checked",
        "esma reconciled",
        "esma placement required",
    }
    assert expected <= outcomes, outcomes


# ---------------------------------------------------------------- amendment I (R23, R37 to R41)
CHANGES = "/value/changes/"
# The conventions of a pair (R41), by the words that end each.
PAIR_CONVENTIONS = {
    "K5": "each change compares the amounts as returned (R40)",
    "K6": "no number depends on the layout (R4, R40)",
    "K7": ("includes its effect (R40)", "includes their effect (R40)"),
}
CALL_CONVENTIONS = {
    "K1": "changes between consecutive years (`changes`)",
    "K2": "one year: `changes` is empty (R23)",
    "K3": "capital expenditure is not estimated from the changes",
    "K4": "the change in total funds invested equals the change in total sources",
}


def engine_changes(raw: dict[str, Any]) -> dict[str, Any]:
    """The changes of an engine result in the shape `ref.changes` writes."""
    entries = [
        {k: (None if v is None else v) for k, v in e.items()} for e in raw["value"]["changes"]
    ]
    not_computed = [
        {
            "output": e["pointer"].removeprefix("/value"),
            "reason_code": e["reason_code"],
            "missing_any_of": e["missing_any_of"],
            "permitted": [(p["pointer"], p["values"]) for p in e["permitted"]],
        }
        for e in raw["diagnostics"]["not_computed"]
        if e["pointer"].startswith(CHANGES)
    ]
    checks = [
        (c["pointer"], c["id"], c["status"])
        for c in raw["diagnostics"]["checks"]
        if c["pointer"].startswith("/value/changes/")
    ]
    conventions = raw["explain"]["conventions"]
    named = [
        k for k, text in CALL_CONVENTIONS.items() if any(c.startswith(text) for c in conventions)
    ]
    for c in conventions:
        named += [k for k, end in PAIR_CONVENTIONS.items() if c.endswith(end)]
    return {"changes": entries, "not_computed": not_computed, "checks": checks, "names": named}


def reference_changes(found: dict[str, Any], pointers: list[dict[str, str]]) -> dict[str, Any]:
    """The changes of the reference, adjustment pointers written as in version 3."""
    entries = [
        {
            k: (None if v is None else (str(v) if k.endswith(("_date", "_label")) else v))
            for k, v in e.items()
        }
        for e in found["changes"]
    ]
    not_computed = []
    for e in found["not_computed"]:
        p = int(e["output"].split("/")[2])
        names = pointers[p] | pointers[p + 1]
        not_computed.append(
            {
                "output": e["output"],
                "reason_code": e["reason_code"],
                "missing_any_of": [sorted(renamed(w, names)) for w in e["missing_any_of"]],
                "permitted": [(renamed(t, names), v) for t, v in e["permitted"]],
            }
        )
    return {
        "changes": entries,
        "not_computed": not_computed,
        "checks": found["checks"],
        "names": [k for k, _ in found["conventions"]],
    }


def the_ways_of_the_reference(got: dict[str, Any], expected: dict[str, Any]) -> None:
    """As `the_way_of_the_reference`: each set the reference writes must be one of the engine's
    (the engine lists every way to compute an amount, the reference one), and only those are
    compared."""
    wanted = {e["output"]: e["missing_any_of"] for e in expected["not_computed"]}
    for e in got["not_computed"]:
        ways = [sorted(w) for w in e["missing_any_of"]]
        reference = wanted.get(e["output"], [])
        if all(w in ways for w in reference):
            e["missing_any_of"] = reference


@pytest.mark.parametrize("seed", range(400))
def test_changes_match_the_reference(seed: int) -> None:
    """R23, R37 to R41 on the seeded calls of one to three years, in both forms, with gaps,
    overrides and adjustments: every change, every entry not computed of a change, the relation
    of each pair and the conventions K1 to K7 that apply equal the reference."""
    RNG.seed(20261108 + seed)
    inp = call()
    sent, pointers = version_3(inp)
    try:
        expected = ref.with_changes(copy.deepcopy(inp))
    except ref.RefError:
        return
    got = engine_changes(fm.run_json("statements.reorganise", sent))
    want = reference_changes(expected["changes"], pointers)
    for e in want["changes"]:
        p = want["changes"].index(e)
        e["from_date"], e["to_date"] = sent["years"][p]["date"], sent["years"][p + 1]["date"]
    the_ways_of_the_reference(got, want)
    # The engine orders its conventions and outputs not computed; the names and entries compare
    # as multisets.
    for side in (got, want):
        side["names"].sort()
        side["not_computed"].sort(key=lambda e: e["output"])
    assert normalise(got) == normalise(want)


def test_the_changes_calls_reach_every_outcome() -> None:
    """The seeded calls give computed and not computed changes (missing inputs and missing
    treatments), both relation statuses, every convention of the call and K5 and both cases of
    K7."""
    outcomes = set()
    for seed in range(400):
        RNG.seed(20261108 + seed)
        inp = call()
        try:
            r = ref.with_changes(copy.deepcopy(inp))["changes"]
        except ref.RefError:
            continue
        outcomes |= {k for k, *_ in r["conventions"]}
        for k, *detail in r["conventions"]:
            if k == "K7":
                _, differ, one_year = detail[0]
                outcomes |= {"K7 differ"} if differ else set()
                outcomes |= {"K7 one year"} if one_year else set()
        outcomes |= {status for _, _, status in r["checks"]}
        outcomes |= {e["reason_code"] for e in r["not_computed"]}
        if any(v is not None for e in r["changes"] for k, v in e.items() if k.startswith("change")):
            outcomes.add("computed")
    # K6 needs two layouts and not_applicable a reclassified composition, which the seeded
    # generator does not give: the golden cases and the Rust tests cover them.
    expected = {"K1", "K2", "K3", "K4", "K5", "K7", "K7 differ", "K7 one year"}
    expected |= {"reconciled", "not_checked", "computed", "missing_input", "choice_required"}
    assert expected <= outcomes, outcomes


# SPEC-0014 R26: the current and non-current block of a reclassified year, from the two years of
# `reclassified-current-non-current.yaml` (the first without the block, the second with it).
BLOCK_CASE = ROOT / "tests/golden/statements.reorganise/reclassified-current-non-current.yaml"
BLOCK_VARIANTS = [
    ("as given", {}),
    ("total assets not given", {"total_assets": None}),
    ("current assets not given", {"current_assets": None, "total_assets": None}),
    ("inventories not given", {"inventories": None}),
    ("cash and liabilities not given", {"cash": None, "current_liabilities": None}),
    ("total assets differ", {"total_assets": "2850001"}),
    ("inventories differ", {"inventories": "1"}),
    ("negative cash", {"cash": "-1"}),
    ("block not given", None),
]


@pytest.mark.parametrize(("name", "change"), BLOCK_VARIANTS, ids=[n for n, _ in BLOCK_VARIANTS])
def test_reclassified_block_matches_the_reference(name: str, change: dict[str, Any] | None) -> None:
    inp = load_case(BLOCK_CASE)["input"]
    inp = json.loads(json.dumps(inp, default=str))
    bs = inp["years"][1]["reclassified"]["balance_sheet"]
    if change is None:
        del bs["current_non_current"]
    else:
        for key, value in change.items():
            if value is None:
                del bs["current_non_current"][key]
            else:
                bs["current_non_current"][key] = value
    assert_matches_the_reference(inp)


# Amendment J (SPEC-0005 R43 to R46): nodes of the table of R43 given as zero without their split,
# on random statutory years with their own generator (the seeded calls above stay unchanged).
J_RNG = random.Random(20261222)
J_NODES = [
    ("receivables", 500_000, 100_000),
    ("provisions", 70_000, 20_000),
    ("employee_severance_indemnity", 180_000, 150_000),
    ("prepayments_and_accrued_income", 30_000, 5_000),
    ("accruals_and_deferred_income", 50_000, 10_000),
]


def zero_node(total: int, beyond: int) -> dict[str, str] | None:
    """A node given as zero without its split, or not zero with it, or absent (None)."""
    pick = J_RNG.random()
    if pick < 0.5:
        return {"total": J_RNG.choice(["0", "0.00"])}
    if pick < 0.8:
        return {"total": str(total), "beyond_one_year": str(beyond)}
    return None


def zero_call() -> dict[str, Any]:
    """One or two statutory years (version 2 of the input) with nodes of R43 given as zero."""
    years = []
    for i in range(J_RNG.randrange(1, 3)):
        payables: dict[str, Any] = {}
        inner = inner_beyond = 0
        for key, total, beyond in (
            ("financial_debt", 900_000, 550_000),
            ("shareholder_loans", 100_000, 50_000),
        ):
            node = zero_node(total, beyond)
            if node is not None:
                payables[key] = node
                if node["total"] not in ("0", "0.00"):
                    inner, inner_beyond = inner + total, inner_beyond + beyond
        if inner == 0 and J_RNG.random() < 0.5:
            payables["total"] = "0"
        elif J_RNG.random() < 0.8:
            payables["total"] = str(inner + 200_000)
            payables["beyond_one_year"] = str(inner_beyond + 50_000)
        # Inventories, drawn by no seed, let trade working capital be computed (R48, trade parts).
        bs: dict[str, Any] = {
            "financial_fixed_assets": "0",
            "inventories": "400000",
            "current_financial_assets": "60000",
            "cash": "240000",
            "payables": payables,
        }
        for key, total, beyond in J_NODES:
            node = zero_node(total, beyond)
            if node is not None:
                bs[key] = node
        year: dict[str, Any] = {"label": str(2024 + i), "statutory": {"balance_sheet": bs}}
        loans = payables.get("shareholder_loans")
        if loans is not None and "beyond_one_year" in loans and J_RNG.random() < 0.4:
            year["treatment_overrides"] = {
                "shareholder_loans": {
                    "split": [
                        {"destination": "financial_debt", "amount": "0", "label": "Bridge loan"},
                        {
                            "destination": "financial_debt",
                            "amount": "100000",
                            "label": "Term loan",
                            "beyond_one_year": "50000",
                        },
                    ]
                }
            }
        years.append(year)
    call = {"years": years, "adjustments": []}
    treatment = J_RNG.choice([None, "financial_debt", "quasi_equity"])
    if treatment is not None:
        call["treatments"] = {"shareholder_loans": treatment}
    if J_RNG.random() < 0.3:
        call["net_financial_position_views"] = ["esma"]
        if treatment is not None:
            call["esma_placements"] = {"shareholder_loans": "financial_debt"}
    return call


R46_END = "beyond one year are zero (R43)"
R50_END = " zero (R48)"


@pytest.mark.parametrize("seed", range(200))
def test_amendment_j_matches_the_reference(seed: int) -> None:
    """R43 to R46 and R48 to R50 (amendment K): every value, check, output not computed and
    default, and the conventions of R46 and R50 in their order, equal the reference on calls
    with amounts given as zero."""
    J_RNG.seed(20261222 + seed)
    inp = zero_call()
    raw = assert_matches_the_reference(inp)
    if raw is None:
        return
    sent, _ = version_3(inp)
    expected = [c for i in range(len(sent["years"])) for c in ref.zero_conventions(sent, i)]
    got = [c for c in raw["explain"]["conventions"] if c.endswith((R46_END, R50_END))]
    assert got == expected


def test_the_amendment_j_calls_reach_every_item() -> None:
    """The generator of amendment J is not degenerate: it reaches every item of the table of
    R43 and every part of R48 (amendment K, trade parts included), and most of its calls are
    computed rather than refused."""
    items: set[int] = set()
    parts: set[int] = set()
    computed = 0
    for seed in range(200):
        J_RNG.seed(20261222 + seed)
        inp = zero_call()
        sent, _ = version_3(inp)
        for i in range(len(sent["years"])):
            items |= {k for k, _ in ref.zero_without_split_items(sent, i)}
            parts |= {k for k, _ in ref.zero_of_which_parts(sent, i)}
        try:
            ref.reorganise(copy.deepcopy(inp))
            computed += 1
        except ref.RefError:
            pass
    assert items == set(range(1, 10))
    assert parts == {(1, 0), (2, 0), (4, 1), (5, 1)}
    assert computed > 150, computed
