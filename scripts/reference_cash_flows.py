"""Independent reference for SPEC-0011 (statements.cash_flows): the OIC 10 indirect cash flow
statement of each pair of consecutive years, its reconciliation with the net financial position
and the free cash flow lines.

Written from the requirements of `specs/0011-cash-flow-statement/spec.md` and its Amendment A of
2026-12-30 (sections A.3 to A.8, which define every line), with Python's `decimal` module at 50
significant digits in a local context. It shares no code with the Rust engine:

- every balance sheet and income statement amount of a statutory year is read here from the
  input itself (section A.3), not from the engine's `assignments`;
- the reorganised amounts the statement reads (net income, income taxes, depreciation and
  amortisation, operating profit, profit before tax, interest and other financial charges, the
  operating fixed assets, working capital and provisions, the net financial position) are those
  of `scripts/reference_statements.py`, the independent reference of SPEC-0005, run on the
  equivalent input with the adjustments written per year (its input form of version 2);
- the free cash flows are built here from the formulas of SPEC-0001 R2 to R4, not through
  `scripts/reference_free_cash_flows.py`.

Usage:

    uv run python scripts/reference_cash_flows.py            # self-test and the fixture
    uv run python scripts/reference_cash_flows.py case.json  # the value of one input

The fixture is one synthetic two-year company on the structure of OIC 10 Schema 1 (December
2016): every number is its own, both balance sheets balance, and every golden input of
`tests/golden/statements.cash_flows/` is derived from it by `golden_inputs()`.
"""

from __future__ import annotations

import copy
import itertools
import json
import sys
from collections.abc import Callable
from decimal import Context, localcontext
from decimal import Decimal as D
from functools import wraps
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reference_statements as statements

CONTEXT = Context(prec=50)
ZERO = D(0)
Num = D | None


def at_50_digits[T: Callable[..., Any]](func: T) -> T:
    @wraps(func)
    def wrapper(*args: Any, **kwargs: Any) -> Any:
        with localcontext(CONTEXT):
            return func(*args, **kwargs)

    return wrapper  # type: ignore[return-value]


def dec(x: Any) -> Num:
    return None if x is None else D(str(x))


def add(*terms: Num) -> Num:
    """The exact sum, or None when a term is None."""
    if any(t is None for t in terms):
        return None
    return sum((t for t in terms if t is not None), ZERO)


def neg(x: Num) -> Num:
    return None if x is None else -x


def change(a: Num, b: Num) -> Num:
    """Later - earlier."""
    return None if a is None or b is None else b - a


# ---------------------------------------------------------------- the input in version 2 form
def v2(inp: dict[str, Any]) -> dict[str, Any]:
    """The reorganisation input with its adjustments written per year (`amounts`, one entry per
    year, null where an adjustment does not apply), the form `reference_statements` reads."""
    out = copy.deepcopy({k: v for k, v in inp.items() if k in REORGANISE_FIELDS})
    dates = [y.get("date") for y in inp["years"]]
    groups: dict[str, dict[str, Any]] = {}
    for a in inp.get("adjustments") or []:
        fields = {k: v for k, v in a.items() if k not in ("date", "amount", *LEASE_FIELDS)}
        key = json.dumps(fields, sort_keys=True)
        entry = groups.setdefault(key, {**fields, "amounts": [None] * len(dates)})
        i = dates.index(a.get("date"))
        if a["kind"] == "lease":
            entry["amounts"][i] = {k: a[k] for k in LEASE_FIELDS}
        else:
            entry["amounts"][i] = a["amount"]
    out["adjustments"] = list(groups.values())
    return out


REORGANISE_FIELDS = (
    "years",
    "amounts_unit",
    "treatments",
    "adjustments",
    "net_financial_position_views",
    "esma_placements",
)
LEASE_FIELDS = (
    "asset",
    "liability",
    "liability_current",
    "prepayment",
    "payments",
    "depreciation",
    "interest",
)


# ---------------------------------------------------------------- statutory amounts (A.3)
def node_total(node: Any) -> Num:
    """An aggregate given as one decimal or as an object with its total."""
    if node is None:
        return None
    if isinstance(node, dict):
        return dec(node.get("total"))
    return dec(node)


def adjustments_of(inp: dict[str, Any], date: str) -> list[dict[str, Any]]:
    return [a for a in inp.get("adjustments") or [] if a.get("date") == date]


def statutory_amounts(inp: dict[str, Any], i: int) -> dict[str, Num]:
    """The amounts of A.3 for statutory year `i`, read from the input."""
    y = inp["years"][i]
    bs = y["statutory"].get("balance_sheet") or {}
    rec = bs.get("receivables")
    pay = bs.get("payables")
    eq = bs.get("equity")
    prov = bs.get("provisions")
    adj = adjustments_of(inp, y.get("date"))

    def amount_of(kind: str, **match: str) -> D:
        return sum(
            (
                D(a["amount"])
                for a in adj
                if a["kind"] == kind and all(a.get(k) == v for k, v in match.items())
            ),
            ZERO,
        )

    def lease(field: str) -> D:
        return sum((D(a[field]) for a in adj if a["kind"] == "lease"), ZERO)

    unpaid_c2 = dec(rec.get("subscribed_capital_unpaid")) if isinstance(rec, dict) else None
    c2_total = node_total(rec)
    c2 = None if c2_total is None else c2_total - (unpaid_c2 or ZERO)
    fd = node_total(pay.get("financial_debt")) if isinstance(pay, dict) else None
    sl = node_total(pay.get("shareholder_loans")) if isinstance(pay, dict) else None
    pay_total = node_total(pay)
    d_rest = None if pay_total is None else pay_total - (fd or ZERO) - (sl or ZERO)
    der = dec(prov.get("of_which_derivative_liabilities")) if isinstance(prov, dict) else None
    prov_total = node_total(prov)
    lp = lease("prepayment")
    assets_d = node_total(bs.get("prepayments_and_accrued_income"))
    hd = dec(bs.get("hedging_derivative_assets_within_current_financial_assets")) or ZERO
    return {
        "B.I": node_total(bs.get("intangible_assets")),
        "B.II": node_total(bs.get("tangible_assets")),
        "B.III": dec(bs.get("financial_fixed_assets")),
        "C.I": dec(bs.get("inventories")),
        "C.II": c2,
        "TR": dec(rec.get("trade")) if isinstance(rec, dict) else None,
        "C.III": dec(bs.get("current_financial_assets")),
        "C.IV": dec(bs.get("cash")),
        "assets D": None if assets_d is None else assets_d - lp,
        "EQ": node_total(eq),
        "A.VII": dec(eq.get("cash_flow_hedge_reserve")) if isinstance(eq, dict) else None,
        "A.III": dec(eq.get("revaluation_reserves")) if isinstance(eq, dict) else None,
        "UNPAID": (dec(bs.get("subscribed_capital_unpaid")) or ZERO) + (unpaid_c2 or ZERO),
        "PROV": None if prov_total is None else prov_total - (der or ZERO),
        "DL_der": der or ZERO,
        "HD_C3": hd,
        "TFR": node_total(bs.get("employee_severance_indemnity")),
        "FD": fd,
        "SL": sl,
        "TP": dec(pay.get("trade")) if isinstance(pay, dict) else None,
        "D_rest": d_rest,
        "E": node_total(bs.get("accruals_and_deferred_income")),
        "FR": amount_of("financial_receivable"),
        "NOA_C2": amount_of("non_operating_asset", aggregate="receivables"),
        "NOA_C3": amount_of("non_operating_asset", aggregate="current_financial_assets"),
        "IC": amount_of("intercompany_financing"),
        "OPCASH": amount_of("operating_cash"),
        "LA": lease("asset"),
        "LL": lease("liability"),
        "LE": lease("asset") - lease("liability") - lp,
        "LD": lease("depreciation"),
        "LI": lease("interest"),
    }


def working_capital(a: dict[str, Num]) -> Num:
    """WC of A.3: C.I + (C.II - FR - NOA_C2) + assets D - (D_rest - IC) - E."""
    if any(a[k] is None for k in ("C.I", "C.II", "assets D", "D_rest", "E")):
        return None
    return (
        a["C.I"]  # type: ignore[operator]
        + (a["C.II"] - a["FR"] - a["NOA_C2"])  # type: ignore[operator]
        + a["assets D"]
        - (a["D_rest"] - a["IC"])  # type: ignore[operator]
        - a["E"]
    )


def income_items(inp: dict[str, Any], i: int) -> dict[str, Num]:
    """The income statement items of A.3 read from the input of statutory year `i`."""
    inc = inp["years"][i]["statutory"].get("income_statement") or {}
    b10 = inc.get("depreciation_and_write_downs")
    b10_abc: Num = None
    if isinstance(b10, dict):
        if b10.get("value_adjustments_of_fixed_assets") is not None:
            b10_abc = dec(b10["value_adjustments_of_fixed_assets"])
        elif (
            b10.get("depreciation_and_amortisation") is not None
            and b10.get("write_downs_of_fixed_assets") is not None
        ):
            b10_abc = D(b10["depreciation_and_amortisation"]) + D(
                b10["write_downs_of_fixed_assets"]
            )
    d_total = dec(inc.get("value_adjustments_of_financial_assets"))
    if d_total is None and inc.get("revaluations_of_financial_assets") is not None:
        d18, d19 = (
            inc.get("revaluations_of_financial_assets"),
            inc.get("write_downs_of_financial_assets"),
        )
        if d19 is not None:
            d_total = D(d18) - D(d19)
    c17bis = dec(inc.get("exchange_gains_and_losses"))
    gains, losses = inc.get("exchange_gains"), inc.get("exchange_losses")
    if c17bis is None and gains is not None and losses is not None:
        c17bis = D(gains) - D(losses)
    return {
        "C15": dec(inc.get("income_from_equity_investments")),
        "C16": dec(inc.get("other_financial_income")),
        "C17": dec(inc.get("interest_and_other_financial_charges")),
        "C17-bis": c17bis,
        "B10abc": b10_abc,
        "D": d_total,
    }


# ---------------------------------------------------------------- the statement (A.4 to A.8)
def sorted_years(inp: dict[str, Any]) -> list[int]:
    return sorted(range(len(inp["years"])), key=lambda i: inp["years"][i]["date"])


def movement(inp: dict[str, Any], date: str) -> dict[str, Any]:
    for m in inp.get("movements") or []:
        if m["date"] == date:
            return m
    return {}


def section(lines: list[tuple[str, Num]], optional: set[str]) -> dict[str, Any]:
    """Lines (id, value) and the total: None when a line not in `optional` is None."""
    blocking = [v for k, v in lines if k not in optional]
    total = None if any(v is None for v in blocking) else add(*[v or ZERO for _, v in lines])
    return {"lines": [{"id": k, "value": v} for k, v in lines], "total": total}


@at_50_digits
def cash_flows(inp: dict[str, Any]) -> dict[str, Any]:
    """The value of `statements.cash_flows` for an input whose years are all statutory or whose
    later year of a pair is reclassified (A5), with the checks as (pointer, id, status)."""
    reorganised = numeric(statements.reorganise(v2(inp))["years"])
    classification = (inp.get("classification") or {}).get("interest_and_dividends", "operating")
    hedging = (inp.get("classification") or {}).get("hedging_derivatives")
    taxes = inp.get("free_cash_flow_taxes")
    order = sorted_years(inp)
    pairs = []
    checks = []
    for p, (i, j) in enumerate(itertools.pairwise(order)):
        ya, yb = inp["years"][i], inp["years"][j]
        ra, rb = reorganised[i], reorganised[j]
        statutory = "statutory" in ya and "statutory" in yb
        isb = rb["income_statement"]
        m = movement(inp, yb["date"])

        def cash(y: dict[str, Any], r: dict[str, Any]) -> Num:
            if "statutory" in y:
                return dec((y["statutory"].get("balance_sheet") or {}).get("cash"))
            return r["balance_sheet"]["sources"]["net_financial_position"]["position"]["cash"]

        c0, c1 = cash(ya, ra), cash(yb, rb)
        pair: dict[str, Any] = {
            "from_date": ya["date"],
            "to_date": yb["date"],
            "cash_at_start": c0,
            "cash_at_end": c1,
            "change_in_cash": change(c0, c1),
        }
        profit = isb["net_income"]
        t = isb["income_taxes"]
        da = isb["depreciation_and_amortisation"]
        if statutory:
            a, b = statutory_amounts(inp, i), statutory_amounts(inp, j)
            inc = income_items(inp, j)
        else:
            a = b = {k: None for k in statutory_amounts_keys()}
            inc = {k: None for k in ("C15", "C16", "C17", "C17-bis", "B10abc", "D")}
        d = {k: change(a[k], b[k]) for k in a}
        mv = {k: dec(m.get(k)) for k in MOVEMENT_FIELDS}
        disposals = m.get("disposals")
        proceeds, carrying = (
            (D(disposals["proceeds"]), D(disposals["carrying_amount"]))
            if disposals
            else (ZERO, ZERO)
        )
        reval = mv["revaluations"] or ZERO
        conv = mv["shareholder_loans_converted_to_equity"]

        # A.4, line 1
        net_interest = add(inc["C17"], b["LI"] if statutory else None, neg(inc["C16"]))
        dividends = neg(inc["C15"])
        gains = -(proceeds - carrying)
        line1 = [
            ("profit_or_loss", profit),
            ("income_taxes", t),
            ("net_interest", net_interest),
            ("dividends_received", dividends),
            ("gains_losses_on_disposals", gains),
        ]
        # A.4, line 2
        use = mv["use_of_provisions"]
        prov = add(d["PROV"], d["TFR"], use or ZERO) if statutory else None
        wd = add(inc["B10abc"], b["LD"], neg(da), neg(inc["D"])) if statutory else None
        line2 = [
            ("change_in_provisions", prov),
            ("depreciation_and_amortisation", da),
            ("write_downs_and_revaluations", wd),
        ]
        # A.4, other adjustments: the cash amounts and where they sit
        ip, ir, dr, tp = (
            mv["interest_paid"],
            mv["interest_received"],
            mv["dividends_received"],
            mv["income_taxes_paid"],
        )
        cash_lines = [neg(ip), ir, dr, neg(tp)]
        derivatives_given = statutory and any(
            x for x in (a["DL_der"], b["DL_der"], a["HD_C3"], b["HD_C3"]) if x
        )
        a7_moved = derivatives_given and a["A.VII"] is not None and b["A.VII"] is not None
        deriv = (
            add(neg(d["HD_C3"]), d["DL_der"], d["A.VII"] if a7_moved else ZERO)
            if derivatives_given
            else None
        )
        # A.4, working capital
        if classification == "by_source" and any(x is None for x in (ip, ir, dr)):
            given_cash: Num = None
        else:
            given_cash = add(*[x or ZERO for x in cash_lines])
        wc_lines = [
            ("change_in_inventories", neg(d["C.I"])),
            ("change_in_trade_receivables", neg(d["TR"])),
            ("change_in_trade_payables", d["TP"]),
            ("change_in_prepayments_and_accrued_income", neg(d["assets D"])),
            ("change_in_accruals_and_deferred_income", d["E"]),
        ]
        dwc = change(working_capital(a), working_capital(b)) if statutory else None
        residual = add(
            neg(dwc),
            neg(add(t, net_interest, dividends)),
            neg(given_cash),
            neg(add(*[v for _, v in wc_lines if v is not None])),
        )
        wc_lines.append(("other_changes_in_working_capital", residual))
        other = []
        if classification == "operating":
            other += [
                ("interest_paid", neg(ip)),
                ("interest_received", ir),
                ("dividends_received_in_cash", dr),
            ]
        other += [("income_taxes_paid", neg(tp)), ("use_of_provisions", neg(use))]
        if derivatives_given and hedging == "operating":
            other.append(("hedging_derivatives", deriv))
        optional_a = {
            "interest_paid",
            "interest_received",
            "dividends_received_in_cash",
            "income_taxes_paid",
            "use_of_provisions",
            "change_in_trade_receivables",
            "change_in_trade_payables",
        }
        s1 = section(line1, set())
        s2 = section(line2, set())
        s3 = section(wc_lines, optional_a)
        s4 = section(other, optional_a)
        l1 = s1["total"]
        l2 = add(l1, s2["total"])
        l3 = add(l2, s3["total"])
        total_a = add(l3, s4["total"])
        if derivatives_given and hedging is None:
            total_a = None
        pair["operating_activities"] = {
            "lines": s1["lines"] + s2["lines"] + s3["lines"] + s4["lines"],
            "profit_before_tax": isb["profit_before_tax"],
            "line_1": l1,
            "line_2": l2,
            "line_3": l3,
            "working_capital_total": s3["total"],
            "other_adjustments_total": s4["total"],
            "total": total_a,
        }

        # A.5, investing
        b10 = inc["B10abc"]
        net_inv = (
            add(neg(add(d["B.I"], d["B.II"], b10, -reval)), proceeds - carrying)
            if statutory
            else None
        )
        inv_lines = [
            ("net_investment_in_fixed_assets", net_inv),
            ("change_in_financial_fixed_assets", add(neg(d["B.III"]), inc["D"])),
            (
                "change_in_current_financial_assets",
                neg(change(sub3(a), sub3(b))) if statutory else None,
            ),
            ("change_in_financial_receivables", neg(d["FR"])),
            ("change_in_other_non_operating_assets", neg(add(d["NOA_C2"], d["NOA_C3"]))),
        ]
        if classification == "by_source":
            inv_lines.append(("interest_and_dividends_received", add(ir, dr)))
        if derivatives_given and hedging == "investing":
            inv_lines.append(("hedging_derivatives", deriv))
        sb = section(inv_lines, set())
        details_b = []
        if disposals and net_inv is not None:
            details_b = [
                {
                    "id": "investments_in_fixed_assets",
                    "value": neg(add(d["B.I"], d["B.II"], b10, -reval, carrying)),
                },
                {"id": "disinvestments_of_fixed_assets", "value": proceeds},
            ]
        if derivatives_given and hedging is None:
            sb["total"] = None
        pair["investing_activities"] = {**sb, "details": details_b}

        # A.6, financing
        rou = add(d["LA"], b["LD"]) if statutory else None
        lease_principal = add(d["LL"], neg(rou)) if statutory else None
        fin_debt = add(d["FD"], d["IC"])
        equity_lines = [
            ("capital_contributions", mv["capital_contributions"]),
            ("capital_repaid", neg(mv["capital_repaid"])),
            ("dividends_paid", neg(mv["dividends_paid"])),
        ]
        given_equity = add(*[v or ZERO for _, v in equity_lines])
        eq_block = add(d["EQ"], d["LE"], neg(d["UNPAID"])) if statutory else None
        other_eq = add(
            eq_block,
            neg(profit),
            -reval,
            neg(conv or ZERO),
            neg(d["A.VII"]) if a7_moved else ZERO,
            neg(given_equity),
        )
        fin_lines = [
            ("change_in_financial_debt", fin_debt),
            ("lease_principal_repaid", lease_principal),
            ("change_in_shareholder_loans", add(d["SL"], conv or ZERO)),
            *equity_lines,
            ("other_equity_movements", other_eq),
        ]
        if classification == "by_source":
            fin_lines.append(("interest_paid", neg(ip)))
        if derivatives_given and hedging == "financing":
            fin_lines.append(("hedging_derivatives", deriv))
        sc = section(fin_lines, {"capital_contributions", "capital_repaid", "dividends_paid"})
        details_c = []
        raised, repaid = mv["loans_raised"], mv["loans_repaid"]
        if (raised is not None or repaid is not None) and fin_debt is not None:
            if raised is None:
                raised = fin_debt + repaid  # type: ignore[operator]
            if repaid is None:
                repaid = raised - fin_debt
            details_c = [
                {"id": "loans_raised", "value": raised},
                {"id": "loans_repaid", "value": -repaid},
            ]
        if derivatives_given and hedging is None:
            sc["total"] = None
        pair["financing_activities"] = {**sc, "details": details_c}

        flows = add(total_a, sb["total"], sc["total"])
        checks.append(
            (
                f"/value/pairs/{p}",
                "change_in_cash_equals_flows",
                "reconciled"
                if flows is not None and pair["change_in_cash"] is not None
                else "not_checked",
            )
        )
        if flows is not None and pair["change_in_cash"] is not None:
            assert flows == pair["change_in_cash"], (p, flows, pair["change_in_cash"])

        # A.8, non-cash transactions
        nct = []
        if statutory and (
            adjustments_kind(inp, ya["date"], "lease") or adjustments_kind(inp, yb["date"], "lease")
        ):
            nct.append(("right_of_use_assets_acquired", rou))
        if mv["revaluations"] is not None:
            nct.append(("revaluations_of_fixed_assets", mv["revaluations"]))
        if statutory and b10 is not None:
            nct.append(("write_downs_of_fixed_assets", add(b10, b["LD"], neg(da))))
        if statutory and inc["D"] is not None:
            nct.append(("value_adjustments_of_financial_assets", neg(inc["D"])))
        if conv is not None:
            nct.append(("shareholder_loans_converted_to_equity", conv))
        if a7_moved:
            nct.append(("change_in_cash_flow_hedge_reserve", d["A.VII"]))
        pair["non_cash_transactions"] = section(nct, set())

        # A.8, reconciliation with the net financial position
        pos_a = ra["balance_sheet"]["sources"]["net_financial_position"]["position"]
        pos_b = rb["balance_sheet"]["sources"]["net_financial_position"]["position"]
        opcash = change(a["OPCASH"], b["OPCASH"]) if statutory else ZERO
        other_items = change(
            sum((x["amount"] for x in pos_a["other_items"]), ZERO),
            sum((x["amount"] for x in pos_b["other_items"]), ZERO),
        )
        rec = section(
            [
                ("operating_activities", total_a),
                ("investing_activities", sb["total"]),
                ("financing_activities", sc["total"]),
                ("change_in_operating_cash", neg(opcash)),
                ("change_in_gross_debt", neg(change(pos_a["gross_debt"], pos_b["gross_debt"]))),
                ("change_in_other_items", neg(other_items)),
            ],
            set(),
        )
        nfp_a = ra["balance_sheet"]["sources"]["net_financial_position"]["total"]
        nfp_b = rb["balance_sheet"]["sources"]["net_financial_position"]["total"]
        if rec["total"] is not None:
            assert rec["total"] == -(nfp_b - nfp_a), (p, rec["total"], nfp_a, nfp_b)
        checks.append(
            (
                f"/value/pairs/{p}",
                "net_financial_position_reconciles",
                "reconciled" if rec["total"] is not None else "not_checked",
            )
        )
        pair["net_financial_position_reconciliation"] = rec

        # R18, R19: free cash flows
        ofa = change(
            ra["balance_sheet"]["operating"]["operating_fixed_assets"],
            rb["balance_sheet"]["operating"]["operating_fixed_assets"],
        )
        owc = change(
            ra["balance_sheet"]["operating"]["operating_working_capital"],
            rb["balance_sheet"]["operating"]["operating_working_capital"],
        )
        op_prov = change(
            ra["balance_sheet"]["operating"]["operating_provisions"],
            rb["balance_sheet"]["operating"]["operating_provisions"],
        )
        capex = add(ofa, b10, b["LD"] if statutory else None, -reval)
        fcl = None
        if None not in (isb["operating_profit"], da, capex, owc, op_prov) and da >= 0:
            adjustments = [{"label": "change in operating provisions", "value": op_prov}]
            if capex < 0:  # type: ignore[operator]
                adjustments.append({"label": "net disinvestment", "value": -capex})  # type: ignore[operator]
            fcl = {
                "ebit": isb["operating_profit"],
                "depreciation_and_amortisation": da,
                "capital_expenditure": max(capex, ZERO),  # type: ignore[type-var]
                "change_in_net_working_capital": owc,
                "other_adjustments": adjustments,
                "interest_expense": isb["interest_and_other_financial_charges"],
                "net_borrowing": change(pos_a["gross_debt"], pos_b["gross_debt"]),
            }
        pair["free_cash_flow_lines"] = fcl
        pair["free_cash_flow_to_firm"], pair["free_cash_flow_to_equity"] = free_cash_flows(
            fcl, taxes, yb["date"]
        )
        # SPEC-0011 Appendix B: FCFF = NOPAT - (change in  IC - NC), exactly.
        if fcl is not None:
            nc = reval - (b10 + (b["LD"] if statutory else ZERO) - da)  # type: ignore[operator]
            dic = ofa + owc - op_prov  # type: ignore[operator]
            gross = (
                fcl["ebit"]
                + da
                - fcl["capital_expenditure"]
                - owc
                + sum((x["value"] for x in fcl["other_adjustments"]), ZERO)
            )
            assert gross == fcl["ebit"] - (dic - nc), (p, gross)
        pairs.append(pair)
    return {"pairs": pairs, "checks": checks}


def numeric(node: Any) -> Any:
    """The reference result with every amount a `Decimal`: a reclassified year echoes the
    decimal strings given."""
    if isinstance(node, dict):
        return {k: numeric(v) if k not in TEXT_KEYS else v for k, v in node.items()}
    if isinstance(node, list):
        return [numeric(v) for v in node]
    if isinstance(node, str):
        try:
            return D(node)
        except ArithmeticError:
            return node
    return node


TEXT_KEYS = {"name", "label", "output", "ebitda_definition", "source", "form", "reason"}


def sub3(a: dict[str, Num]) -> Num:
    """C.III less its non-operating parts and its hedging derivative assets."""
    return add(a["C.III"], -a["NOA_C3"], -a["HD_C3"])  # type: ignore[operator]


def statutory_amounts_keys() -> list[str]:
    return list(statutory_amounts(FIXTURE_FOR_KEYS, 0))


def adjustments_kind(inp: dict[str, Any], date: str, kind: str) -> bool:
    return any(a["kind"] == kind for a in adjustments_of(inp, date))


MOVEMENT_FIELDS = (
    "interest_paid",
    "interest_received",
    "dividends_received",
    "income_taxes_paid",
    "use_of_provisions",
    "revaluations",
    "loans_raised",
    "loans_repaid",
    "capital_contributions",
    "capital_repaid",
    "dividends_paid",
    "shareholder_loans_converted_to_equity",
)


def free_cash_flows(
    lines: dict[str, Any] | None, taxes: dict[str, Any] | None, date: str
) -> tuple[Num, Num]:
    """FCFF and FCFE of SPEC-0001 R2 to R4 for one period: FCFF = EBIT - taxes on EBIT + D&A -
    capex - change in NWC + sum of adjustments; FCFE = FCFF - interest + t × interest (limited
    under `zero` to t × min(interest, max(EBIT, 0))) + net borrowing."""
    if lines is None or taxes is None:
        return None, None
    ebit = lines["ebit"]
    if taxes["kind"] == "notional_rate":
        rate = D(taxes["notional_tax_rate"])
        zero = taxes["negative_ebit"] == "zero"
        tax = ZERO if zero and ebit < 0 else rate * ebit
        shield_rate: Num = rate
    else:
        found = [e for e in taxes["operating_taxes"] if e["date"] == date]
        if not found:
            return None, None
        tax = D(found[0]["value"])
        zero = False
        shield_rate = dec(taxes.get("interest_tax_rate"))
    fcff = (
        ebit
        - tax
        + lines["depreciation_and_amortisation"]
        - lines["capital_expenditure"]
        - lines["change_in_net_working_capital"]
        + sum((x["value"] for x in lines["other_adjustments"]), ZERO)
    )
    interest = lines["interest_expense"]
    if shield_rate is None or interest is None or lines["net_borrowing"] is None:
        return fcff, None
    shield = shield_rate * (min(interest, max(ebit, ZERO)) if zero else interest)
    return fcff, fcff - interest + shield + lines["net_borrowing"]


# ---------------------------------------------------------------- the synthetic company
def year(date: str, balance_sheet: dict[str, Any], income: dict[str, Any] | None) -> dict[str, Any]:
    st: dict[str, Any] = {"layout": "ordinary", "balance_sheet": balance_sheet}
    if income is not None:
        st["income_statement"] = income
    return {"label": date[:4], "date": date, "statutory": st}


def company() -> dict[str, Any]:
    """The synthetic company, two years, ordinary layout, every movement of R9 for 2024. Numbers
    are synthetic and balanced: 2023 total assets 2240000, 2024 total assets 2585000."""
    bs23 = {
        "subscribed_capital_unpaid": "0",
        "intangible_assets": {"total": "100000"},
        "tangible_assets": {"total": "800000"},
        "financial_fixed_assets": "150000",
        "inventories": "300000",
        "receivables": {"total": "700000", "trade": "600000"},
        "current_financial_assets": "50000",
        "cash": "120000",
        "prepayments_and_accrued_income": {"total": "20000"},
        "total_assets": "2240000",
        "equity": {
            "total": "900000",
            "share_capital": "200000",
            "revaluation_reserves": "0",
            "legal_reserve": "40000",
            "other_reserves": "460000",
            "profit_or_loss_for_the_year": "200000",
        },
        "provisions": {"total": "60000"},
        "employee_severance_indemnity": {"total": "140000"},
        "payables": {
            "total": "1100000",
            "financial_debt": {"total": "600000"},
            "shareholder_loans": {"total": "100000"},
            "trade": "350000",
        },
        "accruals_and_deferred_income": {"total": "40000"},
        "total_liabilities_and_equity": "2240000",
    }
    bs24 = {
        "subscribed_capital_unpaid": "0",
        "intangible_assets": {"total": "120000"},
        "tangible_assets": {"total": "900000"},
        "financial_fixed_assets": "170000",
        "inventories": "330000",
        "receivables": {"total": "760000", "trade": "650000"},
        "current_financial_assets": "40000",
        "cash": "240000",
        "prepayments_and_accrued_income": {"total": "25000"},
        "total_assets": "2585000",
        "equity": {
            "total": "1130000",
            "share_capital": "250000",
            "revaluation_reserves": "0",
            "legal_reserve": "50000",
            "other_reserves": "570000",
            "profit_or_loss_for_the_year": "260000",
        },
        "provisions": {"total": "70000"},
        "employee_severance_indemnity": {"total": "150000"},
        "payables": {
            "total": "1190000",
            "financial_debt": {"total": "650000"},
            "shareholder_loans": {"total": "100000"},
            "trade": "380000",
        },
        "accruals_and_deferred_income": {"total": "45000"},
        "total_liabilities_and_equity": "2585000",
    }
    is24 = {
        "revenue": "3000000",
        "change_in_product_inventories": "0",
        "own_work_capitalised": "0",
        "other_revenue_and_income": "20000",
        "purchases": "1500000",
        "services": "500000",
        "use_of_third_party_assets": "60000",
        "personnel_costs": "420000",
        "depreciation_and_write_downs": {
            "total": "164000",
            "depreciation_and_amortisation": "150000",
            "write_downs_of_fixed_assets": "10000",
            "write_downs_of_receivables": "4000",
        },
        "change_in_raw_material_inventories": "0",
        "provisions_for_risks": "0",
        "other_provisions": "0",
        "other_operating_expenses": "14000",
        "income_from_equity_investments": "5000",
        "other_financial_income": "3000",
        "interest_and_other_financial_charges": "40000",
        "exchange_gains_and_losses": "0",
        "revaluations_of_financial_assets": "0",
        "write_downs_of_financial_assets": "2000",
        "profit_before_tax": "328000",
        "income_taxes": "68000",
        "profit_or_loss_for_the_year": "260000",
    }
    return {
        "years": [year("2023-12-31", bs23, None), year("2024-12-31", bs24, is24)],
        "amounts_unit": "units",
        "treatments": {
            "financial_fixed_assets": "financial_asset",
            "shareholder_loans": "financial_debt",
        },
        "classification": {"interest_and_dividends": "operating"},
        "movements": [
            {
                "date": "2024-12-31",
                "interest_paid": "38000",
                "interest_received": "3000",
                "dividends_received": "5000",
                "income_taxes_paid": "60000",
                "use_of_provisions": "23000",
                "disposals": {"proceeds": "30000", "carrying_amount": "20000"},
                "revaluations": "0",
                "loans_raised": "200000",
                "loans_repaid": "150000",
                "capital_contributions": "50000",
                "capital_repaid": "0",
                "dividends_paid": "80000",
                "shareholder_loans_converted_to_equity": "0",
            }
        ],
        "free_cash_flow_taxes": {
            "kind": "notional_rate",
            "notional_tax_rate": "0.24",
            "negative_ebit": "credit",
        },
    }


FIXTURE_FOR_KEYS = company()


def golden_inputs() -> dict[str, dict[str, Any]]:
    """Every golden input of `tests/golden/statements.cash_flows/`, derived from the company."""
    out: dict[str, dict[str, Any]] = {}
    base = company()
    out["synthetic-ordinary"] = base

    by_source = copy.deepcopy(base)
    by_source["classification"]["interest_and_dividends"] = "by_source"
    out["synthetic-by-source"] = by_source

    abridged = copy.deepcopy(base)
    for y in abridged["years"]:
        y["statutory"]["layout"] = "abridged"
        bs = y["statutory"]["balance_sheet"]
        bs["receivables"] = {"total": bs["receivables"]["total"]}
        bs["payables"] = {k: v for k, v in bs["payables"].items() if k != "trade"}
    del abridged["movements"]
    del abridged["classification"]
    del abridged["free_cash_flow_taxes"]
    out["totals-only-abridged"] = abridged

    reclassified = copy.deepcopy(base)
    later = statements.reorganise(v2(base))["years"][1]["balance_sheet"]
    position = later["sources"]["net_financial_position"]["position"]
    reclassified["years"][1] = {
        "label": "2024",
        "date": "2024-12-31",
        "reclassified": {
            "balance_sheet": {
                "operating_fixed_assets": str(later["operating"]["operating_fixed_assets"]),
                "operating_working_capital": str(later["operating"]["operating_working_capital"]),
                "operating_provisions": str(later["operating"]["operating_provisions"]),
                "net_financial_position": {
                    "position": {
                        "gross_debt": str(position["gross_debt"]),
                        "cash": str(position["cash"]),
                        "other_items": [
                            {"name": x["name"], "amount": str(x["amount"])}
                            for x in position["other_items"]
                        ],
                    }
                },
                "equity": str(later["sources"]["equity"]),
            },
            "income_statement": {
                "depreciation_and_amortisation": "160000",
                "operating_profit": "362000",
                "interest_and_other_financial_charges": "40000",
                "profit_before_tax": "328000",
                "income_taxes": "68000",
                "net_income": "260000",
            },
        },
    }
    del reclassified["movements"]
    out["reclassified-totals"] = reclassified

    three = copy.deepcopy(base)
    bs25 = copy.deepcopy(three["years"][1]["statutory"]["balance_sheet"])
    is25 = copy.deepcopy(three["years"][1]["statutory"]["income_statement"])
    # 2025: the business repeats 2024 with more cash and less debt; balanced at 2645000.
    bs25.update(
        {
            "tangible_assets": {"total": "880000"},
            "cash": "320000",
            "total_assets": "2645000",
            "total_liabilities_and_equity": "2645000",
        }
    )
    bs25["equity"] = {
        "total": "1240000",
        "share_capital": "250000",
        "revaluation_reserves": "0",
        "legal_reserve": "63000",
        "other_reserves": "667000",
        "profit_or_loss_for_the_year": "260000",
    }
    bs25["payables"] = {
        "total": "1140000",
        "financial_debt": {"total": "600000"},
        "shareholder_loans": {"total": "100000"},
        "trade": "380000",
    }
    three["years"].append(year("2025-12-31", bs25, is25))
    three["movements"].append({"date": "2025-12-31", "dividends_paid": "150000"})
    out["three-years"] = three

    lease = copy.deepcopy(base)
    lease["adjustments"] = [
        {
            "kind": "lease",
            "date": "2023-12-31",
            "label": "Delivery vans",
            "reason": "Restated by the financial method (OIC 12 information)",
            "asset": "60000",
            "liability": "55000",
            "liability_current": "18000",
            "prepayment": "5000",
            "payments": "0",
            "depreciation": "0",
            "interest": "0",
        },
        {
            "kind": "lease",
            "date": "2024-12-31",
            "label": "Delivery vans",
            "reason": "Restated by the financial method (OIC 12 information)",
            "asset": "75000",
            "liability": "72000",
            "liability_current": "21000",
            "prepayment": "4000",
            "payments": "22000",
            "depreciation": "20000",
            "interest": "3000",
        },
    ]
    out["lease-restatement"] = lease

    reval = copy.deepcopy(base)
    bs = reval["years"][1]["statutory"]["balance_sheet"]
    bs["tangible_assets"] = {"total": "940000"}
    bs["total_assets"] = "2625000"
    bs["total_liabilities_and_equity"] = "2625000"
    bs["equity"] = {**bs["equity"], "total": "1170000", "revaluation_reserves": "40000"}
    reval["movements"][0]["revaluations"] = "40000"
    out["revaluation"] = reval
    reval_default = copy.deepcopy(reval)
    del reval_default["movements"][0]["revaluations"]
    out["revaluation-default"] = reval_default
    return out


def plain(x: Any) -> Any:
    if isinstance(x, D):
        return format(x.normalize(), "f")
    raise TypeError(type(x))


def _self_test() -> None:
    """The fixture of AC1 by hand (spec, Amendment A): A 382000, B -282000, C 20000, change in
    cash 120000; by source A 412000, B -274000, C -18000."""
    inputs = golden_inputs()
    first = cash_flows(inputs["synthetic-ordinary"])["pairs"][0]
    assert first["operating_activities"]["total"] == D(382000), first["operating_activities"]
    assert first["investing_activities"]["total"] == D(-282000)
    assert first["financing_activities"]["total"] == D(20000)
    assert first["change_in_cash"] == D(120000)
    second = cash_flows(inputs["synthetic-by-source"])["pairs"][0]
    assert second["operating_activities"]["total"] == D(412000)
    assert second["investing_activities"]["total"] == D(-274000)
    assert second["financing_activities"]["total"] == D(-18000)
    for name, inp in inputs.items():
        for pair in cash_flows(inp)["pairs"]:
            totals = [
                pair[s]["total"]
                for s in ("operating_activities", "investing_activities", "financing_activities")
            ]
            if None not in totals:
                assert sum(totals, ZERO) == pair["change_in_cash"], name


# ---------------------------------------------------------------- golden cases (T2, T3)
SOURCE = (
    "scripts/reference_cash_flows.py (Python decimal, 50 digits, local context), written from "
    "SPEC-0011 R1 to R26 and Amendment A (sections A.3 to A.8) without reading the Rust code; "
    "reorganised amounts from scripts/reference_statements.py, the independent reference of "
    "SPEC-0005, on the equivalent version 2 input. The company is synthetic: it follows the "
    "structure of OIC 10 Schema 1 (December 2016) and of IAS 7 Illustrative Example A (operating, "
    "investing and financing sections, the indirect method), every number its own and both "
    "balance sheets balanced (maintainer decision of 2026-11-08 for #36); no number of the "
    "examples of OIC 10 or IAS 7 is copied."
)

DESCRIPTIONS = {
    "synthetic-ordinary": (
        "AC1 (R1, R12 to R17): the synthetic company, ordinary layout, every movement of R9 for "
        "2024, classification operating; every line of Appendix A and Amendment A.8; A + B + C "
        "equals the change in C.IV; the reconciliation with the net financial position equals "
        "minus its change"
    ),
    "synthetic-by-source": (
        "AC2 (R7): the AC1 company under by_source; A, B and C differ from AC1 by interest paid "
        "(C), interest received and dividends received (B); the change in cash is the same"
    ),
    "totals-only-abridged": (
        "AC4 (R11, R21): the AC1 company in the abridged layout, trade parts not given, no "
        "movements, no classification and no tax basis: the change in cash and C equal AC1; A and"
        " B differ from AC1 by the gain on disposals (10000), which the default no disposals "
        "leaves in A; the defaults of classification, disposals and revaluations are listed with "
        "their warnings; the cash amounts and the gross lines are not computed"
    ),
    "reclassified-totals": (
        "AC5 as rewritten by Amendment A (A5, A.10): the AC1 company with 2024 in the "
        "reclassified form with the totals the statutory 2024 returns: the same cash at the start"
        " and the end, change in cash and profit as AC1; the sections are not computed "
        "(not_applicable), the free cash flow lines are null"
    ),
    "three-years": (
        "AC6 (R3): the AC1 company with a third year, 2025: two statements; the sum of the "
        "changes in cash equals the cash of 2025 minus the cash of 2023"
    ),
    "lease-restatement": (
        "AC7 (R8, R15, R18): the AC1 company with a lease restated in both years: right-of-use "
        "assets acquired (35000) in non_cash_transactions, lease principal repaid in C, the "
        "additions in capital_expenditure and the change in the lease liability in net_borrowing"
    ),
    "revaluation": (
        "AC8 (R8, R9, R14): the AC1 company with a revaluation of 40000 of B.II credited to A.III"
        " and given as a movement: excluded from B and from the equity movements, listed in "
        "non_cash_transactions"
    ),
    "revaluation-default": (
        "AC8 (R11 item 3): the revaluation input without the movement: the default none is "
        "listed, with the warning revaluation_reserve_increase (A.III given in both years and "
        "increased); the revaluation is then read as an investment in B and an equity movement in"
        " C"
    ),
}

WARNING_CODES = {
    "classification_default": "FM-W024",
    "disposal_results_in_operating": "FM-W025",
    "revaluation_reserve_increase": "FM-W026",
    "exchange_effect_not_separated": "FM-W027",
}


def filled_movements(inp: dict[str, Any]) -> list[dict[str, Any]]:
    """The movements with an entry of only `date` appended for every later date of a pair
    without one (Amendment A.2)."""
    out = list(inp.get("movements") or [])
    order = sorted_years(inp)
    for j in order[1:]:
        date = inp["years"][j]["date"]
        if not any(m["date"] == date for m in out):
            out.append({"date": date})
    return out


def diagnostics(inp: dict[str, Any]) -> dict[str, Any]:
    """The defaults of A.2 and R7, and the four warnings, of an input."""
    defaults: dict[str, str] = {}
    warnings: list[tuple[str, str]] = []
    if (inp.get("classification") or {}).get("interest_and_dividends") is None:
        defaults["/classification/interest_and_dividends"] = "operating"
        warnings.append(
            (WARNING_CODES["classification_default"], "/classification/interest_and_dividends")
        )
    moves = filled_movements(inp)
    order = sorted_years(inp)
    for p, (i, j) in enumerate(itertools.pairwise(order)):
        date = inp["years"][j]["date"]
        k = next(n for n, m in enumerate(moves) if m["date"] == date)
        if "disposals" not in moves[k]:
            defaults[f"/movements/{k}/disposals"] = "none"
            warnings.append((WARNING_CODES["disposal_results_in_operating"], f"/value/pairs/{p}"))
        if "revaluations" not in moves[k]:
            defaults[f"/movements/{k}/revaluations"] = "none"
            ra, rb = (
                ((inp["years"][x].get("statutory") or {}).get("balance_sheet") or {}).get(
                    "equity", {}
                )
                for x in (i, j)
            )
            a3 = [
                dec(e.get("revaluation_reserves")) if isinstance(e, dict) else None
                for e in (ra, rb)
            ]
            if None not in a3 and a3[1] > a3[0]:  # type: ignore[operator]
                warnings.append(
                    (
                        WARNING_CODES["revaluation_reserve_increase"],
                        f"/years/{j}/statutory/balance_sheet/equity/revaluation_reserves",
                    )
                )
        if "statutory" in inp["years"][j]:
            c17bis = income_items(inp, j)["C17-bis"]
            if c17bis is not None and c17bis != 0:
                warnings.append(
                    (WARNING_CODES["exchange_effect_not_separated"], f"/value/pairs/{p}")
                )
    return {"defaults": defaults, "warnings": warnings}


def expectations(value: dict[str, Any]) -> dict[str, str]:
    """Every line value, total and amount of the value, by pointer below `/value`."""
    out: dict[str, str] = {}

    def text(v: Any) -> str:
        return "null" if v is None else plain(v)

    for p, pair in enumerate(value["pairs"]):
        at = f"/pairs/{p}"
        for key in ("from_date", "to_date"):
            out[f"{at}/{key}"] = pair[key]
        for key in ("cash_at_start", "cash_at_end", "change_in_cash"):
            out[f"{at}/{key}"] = text(pair[key])
        for block in (
            "operating_activities",
            "investing_activities",
            "financing_activities",
            "non_cash_transactions",
            "net_financial_position_reconciliation",
        ):
            node = pair[block]
            for n, line in enumerate(node["lines"]):
                out[f"{at}/{block}/lines/{n}/id"] = line["id"]
                out[f"{at}/{block}/lines/{n}/value"] = text(line["value"])
            for n, line in enumerate(node.get("details") or []):
                out[f"{at}/{block}/details/{n}/id"] = line["id"]
                out[f"{at}/{block}/details/{n}/value"] = text(line["value"])
            for key in (
                "total",
                "profit_before_tax",
                "line_1",
                "line_2",
                "line_3",
                "working_capital_total",
                "other_adjustments_total",
            ):
                if key in node:
                    out[f"{at}/{block}/{key}"] = text(node[key])
        fcl = pair["free_cash_flow_lines"]
        if fcl is None:
            out[f"{at}/free_cash_flow_lines"] = "null"
        else:
            for key, v in fcl.items():
                if key == "other_adjustments":
                    for n, x in enumerate(v):
                        out[f"{at}/free_cash_flow_lines/other_adjustments/{n}/value"] = text(
                            x["value"]
                        )
                else:
                    out[f"{at}/free_cash_flow_lines/{key}"] = text(v)
        for key in ("free_cash_flow_to_firm", "free_cash_flow_to_equity"):
            out[f"{at}/{key}"] = text(pair[key])
    return out


def golden(name: str, inp: dict[str, Any]) -> dict[str, Any]:
    result = cash_flows(inp)
    diag = diagnostics(inp)
    case: dict[str, Any] = {
        "method": "statements.cash_flows",
        "description": DESCRIPTIONS[name],
        "source": SOURCE,
        "input": inp,
        "expect": expectations(result),
        "tolerance": "0",
        "expect_checks": {
            f"{pointer} {check}": {"/status": status} for pointer, check, status in result["checks"]
        },
    }
    if diag["defaults"]:
        case["expect_defaults"] = {k: {"/value": v} for k, v in diag["defaults"].items()}
    if diag["warnings"]:
        case["expect_warnings"] = {f"{c} {p}": {"/code": c} for c, p in diag["warnings"]}
        case["expect_counts"] = {"warnings": str(len(diag["warnings"]))}
    return case


def nulls(value: dict[str, Any]) -> int:
    """The outputs of the value that are null: each is one entry of `diagnostics.not_computed`
    (SPEC-0011 R21)."""
    count = 0
    for pair in value["pairs"]:
        count += sum(
            1 for key in ("cash_at_start", "cash_at_end", "change_in_cash") if pair[key] is None
        )
        for block in (
            "operating_activities",
            "investing_activities",
            "financing_activities",
            "non_cash_transactions",
            "net_financial_position_reconciliation",
        ):
            node = pair[block]
            lines = node["lines"] + (node.get("details") or [])
            count += sum(1 for line in lines if line["value"] is None)
            count += sum(1 for k, v in node.items() if k not in ("lines", "details") and v is None)
        count += sum(
            1
            for key in (
                "free_cash_flow_lines",
                "free_cash_flow_to_firm",
                "free_cash_flow_to_equity",
            )
            if pair[key] is None
        )
    return count


def write_goldens(folder: Path) -> None:
    """Writes the golden cases of T2 and T3 (the chain is written by `chain_golden`)."""
    import yaml  # type: ignore[import-untyped]

    folder.mkdir(parents=True, exist_ok=True)
    for name, inp in golden_inputs().items():
        text = yaml.safe_dump(golden(name, inp), sort_keys=False, allow_unicode=True, width=100)
        (folder / f"{name}.yaml").write_text(text, encoding="utf-8")


def chain_goldens(root: Path) -> None:
    """T3 (AC11; ADR 0014 G9): the free cash flow lines of AC1 passed unchanged to
    `dcf.free_cash_flows` with the tax basis of AC1 give the free cash flows of AC1; and the AC1
    input without `free_cash_flow_taxes` gives both free cash flows null."""
    import yaml  # type: ignore[import-untyped]

    base = company()
    pair = cash_flows(base)["pairs"][0]
    lines = json.loads(json.dumps(pair["free_cash_flow_lines"], default=plain))
    taxes = base["free_cash_flow_taxes"]
    downstream = {
        "method": "dcf.free_cash_flows",
        "description": (
            "SPEC-0011 AC11 (R19; ADR 0014 G9): the free_cash_flow_lines of "
            "tests/golden/statements.cash_flows/synthetic-ordinary.yaml passed unchanged as the "
            "one period, with its tax basis (notional rate 0.24, credit), give the "
            "free_cash_flow_to_firm and free_cash_flow_to_equity of that case"
        ),
        "source": (
            "scripts/reference_cash_flows.py (chain_goldens; Python decimal, 50 digits): the "
            "lines and the free cash flows of the AC1 company, FCFF = 362000 x 0.76 + 160000 - "
            "280000 - 50000 + 20000 = 125120 and FCFE = 125120 - 40000 + 0.24 x 40000 + 50000 = "
            "144720, by hand (SPEC-0001 R2 to R4)"
        ),
        "input": {
            "periods": [lines],
            "notional_tax_rate": taxes["notional_tax_rate"],
            "negative_ebit": taxes["negative_ebit"],
        },
        "expect": {
            "/free_cash_flows_to_firm/0": plain(pair["free_cash_flow_to_firm"]),
            "/free_cash_flows_to_equity/0": plain(pair["free_cash_flow_to_equity"]),
        },
        "tolerance": "0",
    }
    without = copy.deepcopy(base)
    del without["free_cash_flow_taxes"]
    own = golden("synthetic-ordinary", without)
    own["description"] = (
        "AC11 (R19): the AC1 input without free_cash_flow_taxes: the free cash flow lines are "
        "returned and both free cash flows are null, listed with /free_cash_flow_taxes in "
        "missing_any_of; no tax rate is assumed. The same lines passed to dcf.free_cash_flows "
        "are tests/golden/dcf.free_cash_flows/chain-statements-cash-flows.yaml"
    )
    own["expect_counts"] = {
        **own.get("expect_counts", {}),
        "not_computed": str(nulls(cash_flows(without))),
    }
    own["expect_not_computed"] = {
        f"/value/pairs/0/{key}": {
            "/reason_code": "missing_input",
            "/missing_any_of/0/0": "/free_cash_flow_taxes",
        }
        for key in ("free_cash_flow_to_firm", "free_cash_flow_to_equity")
    }
    for path, case in (
        (root / "dcf.free_cash_flows" / "chain-statements-cash-flows.yaml", downstream),
        (root / "statements.cash_flows" / "chain-dcf-free-cash-flows.yaml", own),
    ):
        path.write_text(
            yaml.safe_dump(case, sort_keys=False, allow_unicode=True, width=100), encoding="utf-8"
        )


if __name__ == "__main__":
    _self_test()
    if len(sys.argv) > 2 and sys.argv[1] == "--write-goldens":
        write_goldens(Path(sys.argv[2]))
    elif len(sys.argv) > 2 and sys.argv[1] == "--write-chain-goldens":
        chain_goldens(Path(sys.argv[2]))
    elif len(sys.argv) > 1:
        with open(sys.argv[1], encoding="utf-8") as f:
            print(json.dumps(cash_flows(json.load(f)), default=plain, indent=2))
    else:
        for name, inp in golden_inputs().items():
            print(name, json.dumps(cash_flows(inp), default=plain))
