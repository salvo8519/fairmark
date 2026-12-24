"""Independent reference of `statements.reorganise` version 4 (SPEC-0005).

Written from SPEC-0005 alone (Appendices A to D, R1 to R50, and the methodology page) by the
numerical audit of issue #543 on 2026-12-23, without reading `crates/fairmark-core` or
`scripts/reference_statements.py`, so that it is an independent source of the expected values
of the golden cases, among them those of the ESMA view (decision L4 of SPEC-0005, Open
question 9). Exact arithmetic with `decimal.Decimal` at 50 digits, never a float. A value is a
`Decimal`, or `None` when it is not computed (best effort, R6).

It follows the spec as the audit read it on 2026-12-23: the rules that amendment L changed after
the audit (R51 to R55: items taken as zero, statements not given, C17-bis derived from its parts,
every inconsistency in one call, parts beyond one year without their total) are not in it, so
its values differ from the engine there by design; elsewhere a difference is a finding.

Usage:
    python scripts/audit/statements_reference.py <input.json>   # values by result pointer

or, from Python, `run(request)`, which returns `(values, conventions)`, `values` keyed by the
pointer of each output below `/value`, and raises `Refused` with `(code, pointer, reason)`
entries for a request the method refuses. Line M of the ESMA view is keyed
`.../esma_view/total_financial_indebtedness_hl` (H + L), the field `total_financial_indebtedness`
of the result.
"""

from __future__ import annotations

import datetime
import itertools
from decimal import Decimal, localcontext

PRECISION = 50  # digits of the local decimal context of `run`
D = Decimal
Z = D(0)


class Refused(Exception):
    def __init__(self, errors):
        self.errors = errors  # list of (code, pointer, reason)


def dec(x):
    if x is None:
        return None
    return D(str(x))


def add(*xs):
    s = Z
    for x in xs:
        if x is None:
            return None
        s += x
    return s


def neg(x):
    return None if x is None else -x


def sub(a, b):
    return None if a is None or b is None else a - b


def node(v):
    """A node with total and parts may be one decimal (its total) or an object."""
    if v is None:
        return None
    if isinstance(v, dict):
        return v
    return {"total": v}


def g(d, k):
    if d is None:
        return None
    return dec(d.get(k))


SIGNED_IS = {
    "change_in_product_inventories",
    "change_in_raw_material_inventories",
    "exchange_gains_and_losses",
    "income_taxes",
    "profit_or_loss_for_the_year",
    "value_of_production",
    "costs_of_production",
    "difference_between_value_and_costs_of_production",
    "financial_income_and_charges",
    "value_adjustments_of_financial_assets",
    "profit_before_tax",
}
SIGNED_EQ = {
    "revaluation_reserves",
    "legal_reserve",
    "statutory_reserves",
    "other_reserves",
    "cash_flow_hedge_reserve",
    "retained_earnings",
    "profit_or_loss_for_the_year",
    "negative_reserve_for_own_shares",
    "total",
}
# Note: A.VI to A.IX signed; A.X zero or negative. A.III (revaluation), A.IV, A.V unsigned per R3
# strictly ("equity items A.VI to A.IX"); reference keeps A.III to A.V unsigned.
EQ_UNSIGNED = {
    "share_capital",
    "share_premium",
    "revaluation_reserves",
    "legal_reserve",
    "statutory_reserves",
}


def year_key(y, i):
    return y.get("date")


def parse_date(s):
    return datetime.date.fromisoformat(s)


def is_eom(d):
    return (d + datetime.timedelta(days=1)).day == 1


def consecutive(a, b):
    # same month and day one year later; 28 Feb after 29 Feb; or both month ends
    try:
        if b == a.replace(year=a.year + 1):
            return True
    except ValueError:
        if a.month == 2 and a.day == 29 and b == datetime.date(a.year + 1, 2, 28):
            return True
    return bool(is_eom(a) and is_eom(b) and b.month == a.month and b.year == a.year + 1)


def run(inp):
    """The values and conventions of a request (see the module docstring), computed in a local
    decimal context of `PRECISION` digits, so that the caller's context is left unchanged."""
    with localcontext() as ctx:
        ctx.prec = PRECISION
        return _run(inp)


def _run(inp):
    errors = []
    years = inp["years"]
    T = dict(inp.get("treatments") or {})
    adjs = inp.get("adjustments") or []
    views = inp.get("net_financial_position_views") or []
    placements = inp.get("esma_placements") or {}
    esma = "esma" in views
    if placements and not esma:
        errors.append(("FM-E001", "/esma_placements", "requires"))
    for q, v in enumerate(views):
        if v != "esma":
            errors.append(("FM-E001", f"/net_financial_position_views/{q}", "enum"))
    if len(views) != len(set(views)):
        errors.append(("FM-E001", "/net_financial_position_views", "duplicate"))
    if placements.get("accrued_interest") == "non_current_trade_and_other_payables":
        errors.append(("FM-E001", "/esma_placements/accrued_interest", "enum"))
    for it in ("shareholder_loans", "intercompany_financing"):
        if placements.get(it) == "excluded":
            errors.append(("FM-E001", f"/esma_placements/{it}", "enum"))
    if placements.get("tax_instalments") == "non_current_trade_and_other_payables" and any(
        a.get("kind") == "tax_instalments"
        and a.get("maturity") == "within_one_year"
        and D(str(a.get("amount"))) != 0
        for a in (inp.get("adjustments") or [])
    ):
        errors.append(("FM-E001", "/esma_placements/tax_instalments", "conflict"))
    for i, y in enumerate(years):
        if y.get("date") is not None:
            try:
                d_ = parse_date(y["date"])
                if not (1900 <= d_.year <= 2199):
                    raise ValueError
            except ValueError:
                errors.append(("FM-E009", f"/years/{i}/date", "date"))
        for k in y.get("treatment_overrides") or {}:
            if k not in ("financial_fixed_assets", "shareholder_loans"):
                errors.append(("FM-E001", f"/years/{i}/treatment_overrides/{k}", "unknown"))
    for k, a in enumerate(inp.get("adjustments") or []):
        if a.get("kind") == "investing" and a.get("aggregate") not in (
            "other_revenue_and_income",
            "other_operating_expenses",
        ):
            errors.append(("FM-E001", f"/adjustments/{k}/aggregate", "enum"))
        if a.get("kind") == "lease":
            for f in [
                "asset",
                "liability",
                "liability_current",
                "prepayment",
                "payments",
                "depreciation",
                "interest",
            ]:
                if a.get(f) is not None and D(str(a[f])) < 0:
                    errors.append(("FM-E001", f"/adjustments/{k}/{f}", "sign"))
            if a.get("liability_current") is not None and D(str(a["liability_current"])) > D(
                str(a["liability"])
            ):
                errors.append(("FM-E026", f"/adjustments/{k}/liability_current", "lease current"))
    # order
    n = len(years)
    for i, y in enumerate(years):
        if y.get("statutory") is not None and y.get("reclassified") is not None:
            errors.append(("FM-E001", f"/years/{i}", "both"))
    if n > 1:
        for i, y in enumerate(years):
            if y.get("date") is None:
                errors.append(("FM-E001", f"/years/{i}/date", "missing"))
    if errors:
        raise Refused(errors)
    order = list(range(n))
    if n > 1:
        order.sort(key=lambda i: years[i]["date"])
        for a, b in itertools.pairwise(order):
            da, db = parse_date(years[a]["date"]), parse_date(years[b]["date"])
            if da == db:
                errors.append(("FM-E001", f"/years/{b}/date", "conflict"))
            elif not consecutive(da, db):
                errors.append(("FM-E001", f"/years/{b}/date", "gap"))
    # adjustments per year index
    per_year = {i: [] for i in range(n)}
    REQ = {
        "intercompany_financing": ["counterparty", "maturity"],
        "financial_receivable": ["maturity"],
        "tax_instalments": ["maturity"],
        "non_operating_asset": ["aggregate"],
        "debt_like_provision": ["aggregate"],
        "investing": ["aggregate"],
        "non_recurring": ["aggregate"],
    }
    seen = set()
    for k, a in enumerate(adjs):
        for f in REQ.get(a.get("kind"), []):
            if a.get(f) is None:
                errors.append(("FM-E001", f"/adjustments/{k}/{f}", "missing"))
        for f in ["label", "reason"]:
            if not str(a.get(f) or "").strip():
                errors.append(("FM-E001", f"/adjustments/{k}/{f}", "blank"))
        key = (a.get("kind"), a.get("label"), a.get("date"))
        if key in seen:
            errors.append(("FM-E001", f"/adjustments/{k}", "duplicate"))
        seen.add(key)
        if a.get("kind") == "non_recurring" and a.get("aggregate") in (
            "revaluations_of_financial_assets",
            "write_downs_of_financial_assets",
        ):
            errors.append(("FM-E001", f"/adjustments/{k}/aggregate", "enum"))
    if errors:
        raise Refused(errors)
    for k, a in enumerate(adjs):
        if a.get("date") is None:
            if n == 1:
                per_year[0].append((k, a))
                continue
            errors.append(("FM-E001", f"/adjustments/{k}/date", "missing"))
            continue
        hit = [i for i, y in enumerate(years) if y.get("date") == a["date"]]
        if not hit:
            errors.append(("FM-E001", f"/adjustments/{k}/date", "enum"))
            continue
        per_year[hit[0]].append((k, a))
    out = {}
    convs = []
    yres = []
    for j, i in enumerate(order):
        y = years[i]
        r = Year(i, j, y, T, per_year[i], esma, placements, errors, n)
        yres.append(r)
    if errors:
        raise Refused(errors)
    for r in yres:
        for k, v in r.out.items():
            out[f"/years/{r.j}{k}"] = v
        if getattr(r, "AmB", None) is not None:
            out[f"/years/{r.j}#AmB"] = r.AmB
        convs += r.convs
    # changes (R37)
    FIELDS = [
        ("change_in_operating_fixed_assets", "/balance_sheet/operating/operating_fixed_assets"),
        (
            "change_in_operating_working_capital",
            "/balance_sheet/operating/operating_working_capital",
        ),
        ("change_in_operating_provisions", "/balance_sheet/operating/operating_provisions"),
        ("change_in_invested_capital", "/balance_sheet/operating/invested_capital"),
        ("change_in_non_operating_assets", "/balance_sheet/non_operating_assets_total"),
        ("change_in_total_funds_invested", "/balance_sheet/total_funds_invested"),
        ("change_in_equity", "/balance_sheet/sources/equity"),
        ("change_in_quasi_equity_items", "/balance_sheet/sources/quasi_equity_items_total"),
        ("change_in_net_financial_position", "/balance_sheet/sources/net_financial_position/total"),
        ("change_in_debt_like_items", "/balance_sheet/sources/debt_like_items_total"),
        ("change_in_total_sources", "/balance_sheet/sources/total_sources"),
    ]
    MAX = D("79228162514264337593543950335")
    for p in range(n - 1):
        a, b = yres[p], yres[p + 1]
        out[f"/changes/{p}/from_date"] = a.y.get("date")
        out[f"/changes/{p}/to_date"] = b.y.get("date")
        out[f"/changes/{p}/from_label"] = a.y.get("label")
        out[f"/changes/{p}/to_label"] = b.y.get("label")
        for f, ptr in FIELDS:
            x = sub(b.out.get(ptr), a.out.get(ptr))
            if x is not None and abs(x) > MAX:
                x = None
            out[f"/changes/{p}/{f}"] = x
    out["#changes"] = n - 1
    return out, convs


class Year:
    def __init__(s, i, j, y, T, adjs, esma, placements, errors, n):
        s.i, s.j, s.y, s.T, s.adjs, s.esma, s.pl, s.errors, s.n = (
            i,
            j,
            y,
            T,
            adjs,
            esma,
            placements,
            errors,
            n,
        )
        s.out = {}
        s.convs = []
        s.name = y.get("label") or y.get("date") or "1"
        st = y.get("statutory")
        rc = y.get("reclassified")
        s.base = f"/years/{i}/statutory" if st is not None else f"/years/{i}/reclassified"
        if st is not None:
            s.form = "statutory"
            s.statutory_bs(st.get("balance_sheet"))
            s.statutory_is(st.get("income_statement"))
        elif rc is not None:
            s.form = "reclassified"
            if adjs:
                for k, _a in adjs:
                    errors.append(("FM-E001", f"/adjustments/{k}", "reclassified"))
            s.reclassified(rc)
        else:
            s.form = None
            s.empty()
        s.out["/form"] = s.form

    def err(s, code, ptr, reason):
        s.errors.append((code, ptr, reason))

    def unsigned(s, v, ptr):
        if v is not None and v < 0:
            s.err("FM-E001", ptr, "sign")
        return v

    # ------------------------------------------------------------------ statutory balance sheet
    def adj(s, kind, **flt):
        res = []
        for k, a in s.adjs:
            if a["kind"] != kind:
                continue
            if any(a.get(f) != v for f, v in flt.items()):
                continue
            res.append((k, a))
        return res

    def amt(s, k, a, field="amount", signed=False):
        v = dec(a.get(field))
        if v is not None and v < 0 and not signed:
            s.err("FM-E001", f"/adjustments/{k}/{field}", "sign")
        return v

    def statutory_bs(s, bs):
        P = s.base + "/balance_sheet"
        o = s.out
        if bs is None:
            for f in [
                "operating/operating_fixed_assets",
                "operating/operating_working_capital",
                "operating/trade_working_capital",
                "operating/operating_provisions",
                "operating/invested_capital",
                "total_funds_invested",
                "sources/equity",
                "sources/net_financial_position/total",
                "sources/net_financial_position/current",
                "sources/net_financial_position/non_current",
                "sources/total_sources",
                "excess_cash",
            ]:
                o["/balance_sheet/" + f] = None
            ov = s.y.get("treatment_overrides") or {}
            sld = (
                (ov.get("shareholder_loans") or {}).get("destination")
                if ov.get("shareholder_loans")
                else s.T.get("shareholder_loans")
            )
            o["/balance_sheet/sources/quasi_equity_items_total"] = (
                Z
                if sld == "financial_debt" and not (ov.get("shareholder_loans") or {}).get("split")
                else None
            )
            o["/balance_sheet/sources/debt_like_items_total"] = Z
            b3d = (
                (ov.get("financial_fixed_assets") or {}).get("destination")
                if ov.get("financial_fixed_assets")
                else s.T.get("financial_fixed_assets")
            )
            o["/balance_sheet/non_operating_assets_total"] = (
                Z if b3d in ("operating", "financial_asset") else None
            )
            s.has_bs = False
            for f in [
                "fixed_assets",
                "current_assets",
                "inventories",
                "cash",
                "total_assets",
                "current_liabilities",
                "non_current_liabilities",
            ]:
                o["/current_non_current/" + f] = None
            if s.esma and s.form == "statutory":
                for f in ESMA_LINES:
                    o["/balance_sheet/sources/net_financial_position/esma_view/" + f] = None
                o["/balance_sheet/sources/net_financial_position/esma_view/cash_equivalents"] = Z
            # adjustments on a year without balance sheet still validated for sign
            return

        def U(k):
            return s.unsigned(dec(bs.get(k)), f"{P}/{k}")

        rec = node(bs.get("receivables"))
        pay = node(bs.get("payables"))
        A_sep = U("subscribed_capital_unpaid")
        A_in = s.unsigned(
            g(rec, "subscribed_capital_unpaid"), f"{P}/receivables/subscribed_capital_unpaid"
        )
        A = (A_sep if A_sep is not None else Z) + (A_in if A_in is not None else Z)
        A_within = A_in if A_in is not None else Z

        # B.I, B.II
        def net_fixed(key):
            net_node = node(bs.get(key))
            if net_node is None:
                return None
            t = s.unsigned(
                g(net_node, "total"),
                f"{P}/{key}/total" if isinstance(bs.get(key), dict) else f"{P}/{key}",
            )
            gr = s.unsigned(g(net_node, "gross"), f"{P}/{key}/gross")
            ac = s.unsigned(g(net_node, "accumulated"), f"{P}/{key}/accumulated")
            if gr is not None and ac is not None:
                if t is not None and t != gr - ac:
                    s.err("FM-E026", f"{P}/{key}", "net")
                if t is None:
                    t = gr - ac
            return t

        BI = net_fixed("intangible_assets")
        BII = net_fixed("tangible_assets")
        BIII = U("financial_fixed_assets")
        CI = U("inventories")
        CII = s.unsigned(
            g(rec, "total"),
            f"{P}/receivables" + ("/total" if isinstance(bs.get("receivables"), dict) else ""),
        )
        CII_b = s.unsigned(g(rec, "beyond_one_year"), f"{P}/receivables/beyond_one_year")
        CII_tr = s.unsigned(g(rec, "trade"), f"{P}/receivables/trade")
        D_in = s.unsigned(
            g(rec, "prepayments_and_accrued_income"),
            f"{P}/receivables/prepayments_and_accrued_income",
        )
        CIII = U("current_financial_assets")
        CIV = U("cash")
        HDG = U("hedging_derivative_assets_within_current_financial_assets")
        dnode = node(bs.get("prepayments_and_accrued_income"))
        D_sep = s.unsigned(g(dnode, "total"), f"{P}/prepayments_and_accrued_income")
        D_b = s.unsigned(
            g(dnode, "beyond_one_year"), f"{P}/prepayments_and_accrued_income/beyond_one_year"
        )
        if D_in is not None and D_sep is None:
            D_sep = Z  # M2
        eq = node(bs.get("equity"))
        EQ = None
        if eq is not None:
            EQ = g(eq, "total")
            comps = [k for k in eq if k != "total" and eq[k] is not None]
            for k in comps:
                v = dec(eq[k])
                if k in EQ_UNSIGNED and v < 0:
                    s.err("FM-E001", f"{P}/equity/{k}", "sign")
                if k == "negative_reserve_for_own_shares" and v > 0:
                    s.err("FM-E001", f"{P}/equity/{k}", "sign")
            all_comps = [
                "share_capital",
                "share_premium",
                "revaluation_reserves",
                "legal_reserve",
                "statutory_reserves",
                "other_reserves",
                "cash_flow_hedge_reserve",
                "retained_earnings",
                "profit_or_loss_for_the_year",
                "negative_reserve_for_own_shares",
            ]
            if all(eq.get(k) is not None for k in all_comps):
                sm = sum(dec(eq[k]) for k in all_comps)
                if EQ is not None and sm != EQ:
                    s.err("FM-E026", f"{P}/equity", "total")
                if EQ is None:
                    EQ = sm
        prov = node(bs.get("provisions"))
        PB = s.unsigned(g(prov, "total"), f"{P}/provisions")
        PB_b = s.unsigned(g(prov, "beyond_one_year"), f"{P}/provisions/beyond_one_year")
        DV = s.unsigned(
            g(prov, "of_which_derivative_liabilities"),
            f"{P}/provisions/of_which_derivative_liabilities",
        )
        DV = DV if DV is not None else Z
        tfr = node(bs.get("employee_severance_indemnity"))
        TC = s.unsigned(g(tfr, "total"), f"{P}/employee_severance_indemnity")
        TC_b = s.unsigned(
            g(tfr, "beyond_one_year"), f"{P}/employee_severance_indemnity/beyond_one_year"
        )
        PD = s.unsigned(g(pay, "total"), f"{P}/payables")
        PD_b = s.unsigned(g(pay, "beyond_one_year"), f"{P}/payables/beyond_one_year")
        fd = node(pay.get("financial_debt")) if pay else None
        sl = node(pay.get("shareholder_loans")) if pay else None
        FD = s.unsigned(g(fd, "total"), f"{P}/payables/financial_debt")
        FD_b = s.unsigned(g(fd, "beyond_one_year"), f"{P}/payables/financial_debt/beyond_one_year")
        SL = s.unsigned(g(sl, "total"), f"{P}/payables/shareholder_loans")
        SL_b = s.unsigned(
            g(sl, "beyond_one_year"), f"{P}/payables/shareholder_loans/beyond_one_year"
        )
        PD_tr = s.unsigned(g(pay, "trade"), f"{P}/payables/trade")
        E_in = s.unsigned(
            g(pay, "accruals_and_deferred_income"), f"{P}/payables/accruals_and_deferred_income"
        )
        group = {
            c: s.unsigned(g(pay, f"to_{c}"), f"{P}/payables/to_{c}")
            for c in ["subsidiaries", "associates", "parents", "sister_companies"]
        }
        enode = node(bs.get("accruals_and_deferred_income"))
        E_sep = s.unsigned(g(enode, "total"), f"{P}/accruals_and_deferred_income")
        E_b = s.unsigned(
            g(enode, "beyond_one_year"), f"{P}/accruals_and_deferred_income/beyond_one_year"
        )
        if E_in is not None and E_sep is None:
            E_sep = Z  # M2
        E_within = E_in if E_in is not None else Z

        # ---- R43/R48: zero amounts and zero aggregates
        def zero(v):
            return v is not None and v == 0

        yr = s.name
        K_fd = K_sl = False
        if zero(PD) and fd is None:
            FD, FD_b, K_fd = Z, Z, True
        if zero(PD) and sl is None:
            SL, SL_b, K_sl = Z, Z, True
        K_rtr = zero(CII) and CII_tr is None
        K_ptr = zero(PD) and PD_tr is None
        if K_rtr:
            CII_tr = Z
        if K_ptr:
            PD_tr = Z
        j_fd = zero(FD) and FD_b is None and not K_fd
        j_sl = zero(SL) and SL_b is None and not K_sl
        # destination of shareholder loans
        ov = s.y.get("treatment_overrides") or {}
        sl_dest = None
        sl_split = None
        if ov.get("shareholder_loans"):
            o2 = ov["shareholder_loans"]
            if "destination" in o2:
                sl_dest = o2["destination"]
            else:
                sl_split = o2["split"]
        else:
            sl_dest = s.T.get("shareholder_loans")

        # beyond relations (R7, R44)
        def within(part, whole, rel, pp, pw):
            if part is not None and whole is not None and part > whole:
                s.err("FM-E026", pp, rel)

        within(
            FD_b,
            FD,
            "financial_debt_beyond_one_year",
            f"{P}/payables/financial_debt/beyond_one_year",
            "",
        )
        within(
            SL_b,
            SL,
            "shareholder_loans_beyond_one_year",
            f"{P}/payables/shareholder_loans/beyond_one_year",
            "",
        )
        within(CII_b, CII, "receivables_beyond_one_year", f"{P}/receivables/beyond_one_year", "")
        within(PD_b, PD, "payables_beyond_one_year", f"{P}/payables/beyond_one_year", "")
        within(PB_b, PB, "provisions_beyond_one_year", f"{P}/provisions/beyond_one_year", "")
        within(TC_b, TC, "employee_severance_indemnity_beyond_one_year", "", "")
        within(D_b, D_sep, "prepayments_and_accrued_income_beyond_one_year", "", "")
        within(E_b, E_sep, "accruals_and_deferred_income_beyond_one_year", "", "")
        within(
            DV if prov and prov.get("of_which_derivative_liabilities") is not None else None,
            PB,
            "provisions_of_which",
            "",
            "",
        )
        # payables of which: given parts only
        if PD is not None:
            parts = [
                x
                for x, given in [
                    (FD, fd is not None),
                    (SL, sl is not None),
                    (PD_tr, pay and pay.get("trade") is not None),
                    (E_in, E_in is not None),
                ]
                if given and x is not None
            ]
            if parts and sum(parts) > PD:
                s.err("FM-E026", f"{P}/payables/total", "payables_of_which")
            gl = [v for v in group.values() if v is not None]
            if gl and (max(gl) > PD or sum(gl) > PD):
                s.err("FM-E026", f"{P}/payables", "payables_to_group_companies_within_payables")
        if CII is not None:
            parts = [
                x
                for x, given in [
                    (CII_tr, rec and rec.get("trade") is not None),
                    (A_in, A_in is not None),
                    (D_in, D_in is not None),
                ]
                if given
            ]
            if parts and sum(parts) > CII:
                s.err("FM-E026", f"{P}/receivables/total", "receivables_of_which")
        if HDG is not None and CIII is not None and HDG > CIII:
            s.err("FM-E026", P, "hedging")
        # split override of shareholder loans
        sl_parts = []
        if sl_split is not None:
            tot = Z
            for q, part in enumerate(sl_split):
                am = dec(part["amount"])
                b = dec(part.get("beyond_one_year"))
                if am < 0:
                    s.err(
                        "FM-E001",
                        f"/years/{s.i}/treatment_overrides/shareholder_loans/split/{q}/amount",
                        "sign",
                    )
                if b is not None and b < 0:
                    s.err(
                        "FM-E001",
                        f"/years/{s.i}/treatment_overrides/shareholder_loans/split/{q}/beyond_one_year",
                        "sign",
                    )
                if b is not None and part["destination"] == "quasi_equity":
                    s.err("FM-E001", "", "qe beyond")
                if b is not None and b > am:
                    s.err("FM-E026", "", "shareholder_loans_split_parts_beyond_one_year")
                tot += am
                sl_parts.append((part, am, b))
            if SL is not None and tot != SL:
                s.err("FM-E026", "", "shareholder_loans_split")
        # ---- adjustments
        nonop_moves = {
            "intangible_assets": Z,
            "tangible_assets": Z,
            "receivables": Z,
            "current_financial_assets": Z,
        }
        nonop_items = []
        for k, a in s.adj("non_operating_asset"):
            v = s.amt(k, a)
            nonop_moves[a["aggregate"]] += v
            nonop_items.append(v)
        finrec = [(s.amt(k, a), a["maturity"]) for k, a in s.adj("financial_receivable")]
        opcash = sum((s.amt(k, a) for k, a in s.adj("operating_cash")), Z)
        accr = sum((s.amt(k, a) for k, a in s.adj("accrued_interest")), Z)
        taxi = [(s.amt(k, a), a["maturity"]) for k, a in s.adj("tax_instalments")]
        ntp = sum((s.amt(k, a) for k, a in s.adj("non_current_trade_payables")), Z)
        dlp = {"provisions": Z, "employee_severance_indemnity": Z}
        for k, a in s.adj("debt_like_provision"):
            dlp[a["aggregate"]] += s.amt(k, a)
        divs = sum((s.amt(k, a) for k, a in s.adj("dividends_declared")), Z)
        icf = [
            (s.amt(k, a), a["maturity"], a["counterparty"])
            for k, a in s.adj("intercompany_financing")
        ]
        leases = []
        for k, a in s.adj("lease"):
            L = {
                f: s.amt(k, a, f)
                for f in [
                    "asset",
                    "liability",
                    "liability_current",
                    "prepayment",
                    "payments",
                    "depreciation",
                    "interest",
                ]
            }
            if L["liability_current"] > L["liability"]:
                s.err("FM-E026", f"/adjustments/{k}/liability_current", "lease current")
            leases.append(L)
        l_asset = sum((L["asset"] for L in leases), Z)
        l_liab = sum((L["liability"] for L in leases), Z)
        l_pre = sum((L["prepayment"] for L in leases), Z)
        s.lease_is = leases

        # remaining checks for sources
        def check_left(v, src, ptr):
            if v is not None and src is not None and v > src:
                s.err("FM-E026", ptr, "exceeds")

        check_left(nonop_moves["intangible_assets"], BI, "nonop BI")
        check_left(nonop_moves["tangible_assets"], BII, "nonop BII")
        cii_moves = nonop_moves["receivables"] + sum((v for v, m in finrec), Z)
        check_left(cii_moves, sub(CII, A_within), "C.II")
        check_left(nonop_moves["current_financial_assets"], sub(CIII, HDG or Z), "C.III")
        check_left(opcash, CIV, "cash")
        check_left(accr, E_sep if E_in is None else E_in, "E")
        check_left(dlp["provisions"], sub(PB, DV), "B")
        check_left(dlp["employee_severance_indemnity"], TC, "C")
        if s.adj("dividends_declared"):
            check_left(divs, EQ, "equity")
        # ---- B.III destination
        b3_dest = None
        b3_split = None
        if ov.get("financial_fixed_assets"):
            o3 = ov["financial_fixed_assets"]
            if "destination" in o3:
                b3_dest = o3["destination"]
            else:
                b3_split = [(p["destination"], dec(p["amount"])) for p in o3["split"]]
        else:
            b3_dest = s.T.get("financial_fixed_assets")
        if b3_split is not None and BIII is not None and sum(a for _, a in b3_split) != BIII:
            s.err("FM-E026", "", "financial_fixed_assets_split")
        b3_op = b3_nonop = b3_fin = None
        if BIII is None:
            if b3_split is not None:
                ds = {d_ for d_, a in b3_split}
                if "operating" not in ds:
                    b3_op = Z
                if "non_operating" not in ds:
                    b3_nonop = []
                if "financial_asset" not in ds:
                    b3_fin = Z
            elif b3_dest is not None:
                if b3_dest != "operating":
                    b3_op = Z
                if b3_dest != "non_operating":
                    b3_nonop = []
                if b3_dest != "financial_asset":
                    b3_fin = Z
        if BIII is not None:
            if b3_split is not None:
                b3_op = sum((a for d_, a in b3_split if d_ == "operating"), Z)
                b3_nonop = [a for d_, a in b3_split if d_ == "non_operating"]
                b3_fin = sum((a for d_, a in b3_split if d_ == "financial_asset"), Z)
            elif BIII == 0:
                b3_op, b3_nonop, b3_fin = Z, [], Z
            elif b3_dest is None:
                pass  # choice required
            else:
                b3_op = BIII if b3_dest == "operating" else Z
                b3_nonop = [BIII] if b3_dest == "non_operating" else []
                b3_fin = BIII if b3_dest == "financial_asset" else Z
        s.b3_wholly_op = (
            BIII is not None and BIII != 0 and b3_split is None and b3_dest == "operating"
        )
        s.b3_given_nonzero = BIII is not None and BIII != 0
        s.b3_missing_choice = (
            BIII is not None and BIII != 0 and b3_split is None and b3_dest is None
        )
        s.b3_split = b3_split is not None
        s.has_bs = True
        # ---- shareholder loans destination
        sl_fd = sl_qe = None
        sl_fd_cur = sl_fd_nc = None
        if SL is None and sl_split is not None:
            ds = {p["destination"] for p, am, b in sl_parts}
            if "financial_debt" not in ds:
                sl_fd = sl_fd_cur = sl_fd_nc = Z
        if SL is not None:
            if sl_split is not None:
                sl_fd = sum(
                    (am for p, am, b in sl_parts if p["destination"] == "financial_debt"), Z
                )
                sl_qe = [am for p, am, b in sl_parts if p["destination"] == "quasi_equity"]
                cur = Z
                nc = Z
                ok = True
                for p, am, b in sl_parts:
                    if p["destination"] != "financial_debt":
                        continue
                    if b is None:
                        if am == 0:
                            s.convs.append(
                                f"year {yr}: shareholder loans part '{p['label']}' is given as "
                                "zero without its part beyond one year: its parts within and "
                                "beyond one year are zero (R43)"
                            )
                            continue
                        ok = False
                        continue
                    cur += am - b
                    nc += b
                sl_fd_cur, sl_fd_nc = (cur, nc) if ok else (None, None)
            elif SL == 0:
                sl_fd = Z
                sl_qe = []
                sl_fd_cur = sl_fd_nc = Z
                if sl_dest == "financial_debt" and j_sl:
                    pass
            elif sl_dest is None:
                pass
            elif sl_dest == "financial_debt":
                sl_fd = SL
                sl_qe = []
                if SL_b is not None:
                    sl_fd_cur, sl_fd_nc = SL - SL_b, SL_b
                elif SL == 0:
                    sl_fd_cur, sl_fd_nc = Z, Z
            else:
                sl_fd = Z
                sl_qe = [SL]
                sl_fd_cur = sl_fd_nc = Z
        # ---- derivative liabilities
        dv_dest = s.T.get("derivative_liabilities")
        dv_fin = dv_op = None
        if DV == 0:
            dv_fin, dv_op = Z, Z
        elif dv_dest == "financial_liability":
            dv_fin, dv_op = DV, Z
        elif dv_dest == "operating_provision":
            dv_fin, dv_op = Z, DV
        # ---- remainder of payables D
        icf_tot = sum((v for v, m, c in icf), Z)
        tax_tot = sum((v for v, m in taxi), Z)
        rem_before = None
        if PD is not None and FD is not None and SL is not None:
            rem_before = PD - FD - SL - E_within
        check_left(tax_tot + ntp + icf_tot, rem_before, "remainder")
        for c in group:
            used = sum((v for v, m, cc in icf if cc == c), Z)
            if group[c] is not None and used > group[c]:
                s.err("FM-E026", "", "icf line")
        rem = sub(rem_before, tax_tot + ntp + icf_tot) if rem_before is not None else None
        # ---- operating block
        o = s.out
        B = "/balance_sheet"
        ofa = add(BI, BII, b3_op)
        ofa = (
            None
            if ofa is None
            else ofa - nonop_moves["intangible_assets"] - nonop_moves["tangible_assets"] + l_asset
        )
        cii_op = (
            None
            if CII is None
            else CII - A_within - nonop_moves["receivables"] - sum((v for v, m in finrec), Z)
        )
        d_op = (
            None
            if D_sep is None
            else D_sep - (l_pre if not (D_in is not None and dnode is None) else Z)
        )
        e_op = None if E_sep is None else E_sep + E_within - accr
        # remainder excludes E within D; E operating includes E within
        owc = add(CI, cii_op, d_op, opcash)
        owc = None if owc is None or rem is None or e_op is None else owc - rem - e_op
        twc = add(CII_tr, CI)
        twc = None if twc is None or PD_tr is None else twc - PD_tr
        opp = add(PB, TC)
        opp = (
            None
            if opp is None or dv_op is None
            else opp - DV + dv_op - dlp["provisions"] - dlp["employee_severance_indemnity"]
        )
        ic = add(ofa, owc)
        ic = None if ic is None or opp is None else ic - opp
        nonop_list = None if b3_nonop is None else b3_nonop + nonop_items
        nonop_tot = None if nonop_list is None else sum(nonop_list, Z)
        srcmap = {
            "intangible_assets": BI,
            "tangible_assets": BII,
            "receivables": CII,
            "current_financial_assets": CIII,
        }
        if any(srcmap[a["aggregate"]] is None for k, a in s.adj("non_operating_asset")):
            nonop_tot = None
        tfi = add(ic, nonop_tot)
        equity = None if EQ is None else EQ - A - divs + (l_asset - l_liab - l_pre)
        qe_tot = Z if sl_qe is None and SL is None else (None if sl_qe is None else sum(sl_qe, Z))
        # quasi-equity: zero when there is none; unknown when SL destination unknown
        if SL is None:
            qe_tot = (
                Z
                if (sl_split is None and sl_dest == "financial_debt")
                else (
                    Z
                    if sl_split is not None
                    and all(p_["destination"] != "quasi_equity" for p_, am, b in sl_parts)
                    else None
                )
            )
        dl_tot = tax_tot + dlp["provisions"] + dlp["employee_severance_indemnity"] + divs
        # an adjustment waits for its source (engine rule, see report): its target is not computed
        if (
            (taxi and rem_before is None)
            or (
                any(a["aggregate"] == "provisions" for k, a in s.adj("debt_like_provision"))
                and (PB is None or dv_op is None)
            )
            or (
                any(
                    a["aggregate"] == "employee_severance_indemnity"
                    for k, a in s.adj("debt_like_provision")
                )
                and TC is None
            )
            or (s.adj("dividends_declared") and EQ is None)
        ):
            dl_tot = None
        # NFP components: (amount, current, non_current)
        comps = []
        if FD is None:
            comps.append((None, None, None))
        else:
            if FD_b is not None:
                comps.append((FD, FD - FD_b, FD_b))
            elif FD == 0:
                comps.append((Z, Z, Z))
            else:
                comps.append((FD, None, None))
        if SL is None and sl_split is None and sl_dest == "quasi_equity":
            comps.append((Z, Z, Z))
        elif SL is None:
            comps.append((sl_fd, sl_fd_cur, sl_fd_nc))
        else:
            comps.append((sl_fd, sl_fd_cur, sl_fd_nc))
        for v, m, _c in icf:
            comps.append(
                (v, v if m == "within_one_year" else Z, v if m == "beyond_one_year" else Z)
            )
        for L in leases:
            comps.append(
                (L["liability"], L["liability_current"], L["liability"] - L["liability_current"])
            )
        cash_nfp = None if CIV is None else CIV - opcash
        comps.append((neg(cash_nfp), neg(cash_nfp), Z))
        if CIII is None:
            comps.append((None, None, Z))
        else:
            c3 = CIII - nonop_moves["current_financial_assets"] - (HDG or Z)
            comps.append((-c3, -c3, Z))
            if HDG is not None:
                comps.append((-HDG, -HDG, Z))
        for v, m in finrec:
            comps.append(
                (-v, -v if m == "within_one_year" else Z, -v if m == "beyond_one_year" else Z)
            )
        if BIII is None:
            comps.append((neg(b3_fin), Z, neg(b3_fin)))
        else:
            comps.append((neg(b3_fin), Z, neg(b3_fin)))
        comps.append((dv_fin, Z, dv_fin))
        if accr:
            comps.append((accr, accr, Z))
        if ntp:
            comps.append((ntp, Z, ntp))
        if (ntp or icf) and rem_before is None:
            comps.append(
                (None, None if any(m == "within_one_year" for v, m, c in icf) else Z, None)
            )
        nfp_tot = add(*[c[0] for c in comps])
        nfp_cur = add(*[c[1] for c in comps])
        nfp_nc = add(*[c[2] for c in comps])
        gross = add(
            FD,
            Z if (SL is None and sl_split is None and sl_dest == "quasi_equity") else sl_fd,
            icf_tot,
            l_liab,
        )
        tsrc = add(equity, qe_tot, nfp_tot, dl_tot)
        o[B + "/operating/operating_fixed_assets"] = ofa
        o[B + "/operating/operating_working_capital"] = owc
        o[B + "/operating/trade_working_capital"] = twc
        o[B + "/operating/operating_provisions"] = opp
        o[B + "/operating/invested_capital"] = ic
        o[B + "/non_operating_assets_total"] = nonop_tot
        o[B + "/total_funds_invested"] = tfi
        o[B + "/sources/equity"] = equity
        o[B + "/sources/quasi_equity_items_total"] = qe_tot
        o[B + "/sources/net_financial_position/total"] = nfp_tot
        o[B + "/sources/net_financial_position/current"] = nfp_cur
        o[B + "/sources/net_financial_position/non_current"] = nfp_nc
        o[B + "/sources/net_financial_position/position/gross_debt"] = gross
        o[B + "/sources/net_financial_position/position/cash"] = cash_nfp
        o[B + "/sources/debt_like_items_total"] = dl_tot
        o[B + "/sources/total_sources"] = tsrc
        o[B + "/excess_cash"] = cash_nfp
        if tfi is not None and tsrc is not None and tfi != tsrc:
            s.err("FM-E026", "", "funds_invested_equals_sources")
        # ---- current and non-current block (R15)
        B_tot = dec(bs.get("fixed_assets"))
        C_tot = dec(bs.get("current_assets"))
        TA = dec(bs.get("total_assets"))
        TLE = dec(bs.get("total_liabilities_and_equity"))
        for v, nm in [
            (B_tot, "fixed_assets"),
            (C_tot, "current_assets"),
            (TA, "total_assets"),
            (TLE, "total_liabilities_and_equity"),
        ]:
            s.unsigned(v, f"{P}/{nm}")
        Bsum = add(BI, BII, BIII)
        Csum = add(CI, CII, CIII, CIV)
        if B_tot is not None and Bsum is not None and B_tot != Bsum:
            s.err("FM-E026", "", "fixed_assets_total")
        if C_tot is not None and Csum is not None and C_tot != Csum:
            s.err("FM-E026", "", "current_assets_total")
        Bv = B_tot if B_tot is not None else Bsum
        Cv = C_tot if C_tot is not None else Csum
        ta_sum = (
            None if Bv is None or Cv is None or D_sep is None else (A_sep or Z) + Bv + Cv + D_sep
        )
        # item A taken as zero never enters a check; reference flags only when A given
        if (
            TA is not None
            and ta_sum is not None
            and ta_sum != TA
            and (A_sep is not None or A_in is not None)
        ):
            s.err("FM-E026", "", "total_assets_total")
        TAv = TA if TA is not None else ta_sum
        liab = (
            None
            if EQ is None or PB is None or TC is None or PD is None or E_sep is None
            else EQ + PB + TC + PD + E_sep
        )
        if TLE is not None and liab is not None and liab != TLE:
            s.err("FM-E026", "", "tle_total")
        TLEv = TLE if TLE is not None else liab
        if (
            TAv is not None
            and TLEv is not None
            and TAv != TLEv
            and (TA is not None or A_sep is not None or A_in is not None)
        ):
            s.err("FM-E026", "", "ta=tle")

        # parts beyond one year
        def part(total, beyond, current_default):
            if total is None:
                return None, beyond
            if beyond is not None:
                return total - beyond, beyond
            if total == 0:
                return Z, Z
            return (total, Z) if current_default else (Z, total)

        def split_needed(total, beyond):
            if total is None:
                return None, beyond
            if beyond is not None:
                return total - beyond, beyond
            if total == 0:
                return Z, Z
            return None, None

        _cii_c, cii_n = split_needed(CII, CII_b)
        d_c, d_n = part(D_sep, D_b, True)
        pd_c, pd_n = split_needed(PD, PD_b)
        pb_c, pb_n = part(PB, PB_b, False)
        tc_c, tc_n = part(TC, TC_b, False)
        e_c, e_n = part(E_sep, E_b, True)
        fa = None if Bv is None or cii_n is None or d_n is None else Bv + cii_n + d_n
        ca = None if Cv is None or cii_n is None or d_c is None else Cv - cii_n + d_c - A_within
        ta_out = None if TAv is None else TAv - A
        cl = add(pd_c, e_c, pb_c, tc_c)
        ncl = add(pd_n, e_n, pb_n, tc_n)
        C = "/current_non_current/"
        o[C + "fixed_assets"] = fa
        o[C + "current_assets"] = ca
        o[C + "inventories"] = CI
        o[C + "cash"] = CIV
        o[C + "total_assets"] = ta_out
        o[C + "current_liabilities"] = cl
        o[C + "non_current_liabilities"] = ncl

        # ---- conventions of R46 / R50, in the order of the table of R43, with R50 in place of
        # items 1, 2
        def c46(what):
            s.convs.append(
                f"year {yr}: {what} is given as zero without its part beyond one year: its parts "
                "within and beyond one year are zero (R43)"
            )

        def c50(what):
            s.convs.append(
                f"year {yr}: {what} is not given and payables (D) are given as zero: its amount "
                "and its parts within and beyond one year are zero (R48)"
            )

        def c50t(agg):
            s.convs.append(
                f"year {yr}: the trade part of {agg} is not given and {agg} are given as zero: "
                "its amount is zero (R48)"
            )

        r46 = []
        if K_fd:
            r46.append(lambda: c50("financial debt (D.1, D.2, D.4, D.5)"))
        elif j_fd:
            r46.append(lambda: c46("financial debt (D.1, D.2, D.4, D.5)"))
        if K_sl:
            r46.append(lambda: c50("shareholder loans (D.3)"))
        elif j_sl and sl_split is None and sl_dest == "financial_debt":
            r46.append(lambda: c46("shareholder loans (D.3)"))
        if zero(CII) and CII_b is None:
            r46.append(lambda: c46("receivables (C.II)"))
        if K_rtr:
            r46.append(lambda: c50t("receivables (C.II)"))
        if zero(PD) and PD_b is None:
            r46.append(lambda: c46("payables (D)"))
        if K_ptr:
            r46.append(lambda: c50t("payables (D)"))
        if zero(PB) and PB_b is None:
            r46.append(lambda: c46("provisions (B)"))
        if zero(TC) and TC_b is None:
            r46.append(lambda: c46("employee severance indemnity (C)"))
        if zero(D_sep) and D_b is None and dnode is not None:
            r46.append(lambda: c46("prepayments and accrued income (assets D)"))
        if zero(E_sep) and E_b is None and enode is not None:
            r46.append(lambda: c46("accruals and deferred income (liabilities E)"))
        sp = [c for c in s.convs]
        s.convs = []
        for f in r46:
            f()
        s.convs = s.convs[:2] + sp + s.convs[2:] if False else sp + s.convs
        # ---- ESMA view
        if s.esma:
            s.esma_view(
                CIV,
                CIII,
                nonop_moves["current_financial_assets"],
                HDG,
                finrec,
                FD,
                FD_b,
                SL,
                SL_b,
                sl_split,
                sl_parts,
                leases,
                icf,
                dv_fin,
                DV,
                dv_dest,
                accr,
                taxi,
                ntp,
                nfp_tot,
                True,
                (ntp or icf) and rem_before is None,
            )

    def esma_view(
        s,
        CIV,
        CIII,
        c3moves,
        HDG,
        finrec,
        FD,
        FD_b,
        SL,
        SL_b,
        sl_split,
        sl_parts,
        leases,
        icf,
        dv_fin,
        DV,
        dv_dest,
        accr,
        taxi,
        ntp,
        nfp_tot,
        has_bs,
        src_missing=False,
    ):
        o = s.out
        E = "/balance_sheet/sources/net_financial_position/esma_view/"
        pl = s.pl
        A_ = CIV
        Cl = (
            None
            if CIII is None
            else CIII
            - c3moves
            - (HDG or Z)
            + sum((v for v, m in finrec if m == "within_one_year"), Z)
        )
        Dl = add(A_, Z, Cl)
        G = []
        IJ = []
        K = [ntp]
        W = []  # W: whole amounts of the items of G and IS + J (R30, M fallback)
        if FD is None:
            G.append(None)
            IJ.append(None)
            W.append(None)
        elif FD_b is not None:
            G.append(FD - FD_b)
            IJ.append(FD_b)
            W.append(FD)
        elif FD == 0:
            G.append(Z)
            IJ.append(Z)
            W.append(Z)
        else:
            G.append(None)
            IJ.append(None)
            W.append(FD)
        for L in leases:
            G.append(L["liability_current"])
            IJ.append(L["liability"] - L["liability_current"])
            W.append(L["liability"])

        def place(item, c, n_, whole, can_G=True, can_IJ=True, can_K=True):
            p = pl.get(item)
            if p is None:
                if can_G:
                    G.append(None)
                if can_IJ:
                    IJ.append(None)
                if can_K:
                    K.append(None)
                W.append(None)
                return
            if p == "financial_debt":
                G.append(c)
                IJ.append(n_)
                W.append(whole)
            elif p == "non_current_trade_and_other_payables":
                K.append(n_)

        if SL is None:
            if sl_split is None:
                place("shareholder_loans", None, None, None)
        elif SL != 0:
            if sl_split is not None:
                c = Z
                nn = Z
                ok = True
                for _p, am, b in sl_parts:
                    if b is None:
                        if am == 0:
                            continue
                        ok = False
                        continue
                    c += am - b
                    nn += b
                cc, nc_ = (c, nn) if ok else (None, None)
            else:
                cc, nc_ = (SL - SL_b, SL_b) if SL_b is not None else (None, None)
            place("shareholder_loans", cc, nc_, SL)
        icf_c = sum((v for v, m, c in icf if m == "within_one_year"), Z)
        icf_n = sum((v for v, m, c in icf if m == "beyond_one_year"), Z)
        if icf_c + icf_n != 0:
            place("intercompany_financing", icf_c, icf_n, icf_c + icf_n)
        if DV != 0:
            p = pl.get("derivative_liabilities")
            if dv_dest == "financial_liability":
                place("derivative_liabilities", Z, DV, DV, can_G=False)
            elif dv_dest is None:
                if p is None:
                    IJ.append(None)
                    K.append(None)
                    W.append(None)
                elif p == "financial_debt":
                    IJ.append(None)
                    W.append(None)
                elif p == "non_current_trade_and_other_payables":
                    K.append(None)
        if accr:
            place("accrued_interest", accr, Z, accr, can_IJ=False, can_K=False)
        tc = sum((v for v, m in taxi if m == "within_one_year"), Z)
        tn = sum((v for v, m in taxi if m == "beyond_one_year"), Z)
        if tc + tn != 0:
            place("tax_instalments", tc, tn, tc + tn)
        Gv = add(*G)
        IJv = add(*IJ)
        Kv = add(*K)
        if not has_bs:
            Kv = None
        if src_missing and ntp:
            Kv = None
        H = sub(Gv, Dl)
        Lv = add(IJv, Kv)
        M = add(H, Lv)
        if M is None:
            w = add(*W)
            M = None if w is None or Kv is None or Dl is None else w + Kv - Dl
        o[E + "cash"] = A_
        o[E + "cash_equivalents"] = Z
        o[E + "other_current_financial_assets"] = Cl
        o[E + "liquidity"] = Dl
        o[E + "current_financial_indebtedness"] = Gv
        o[E + "net_current_financial_indebtedness"] = H
        o[E + "non_current_financial_debt_and_debt_instruments"] = IJv
        o[E + "non_current_trade_and_other_payables"] = Kv
        o[E + "non_current_financial_indebtedness"] = Lv
        o[E + "total_financial_indebtedness_hl"] = M
        s.esma_M = M

    # ------------------------------------------------------------------ statutory income statement
    def statutory_is(s, inc):
        o = s.out
        IS = "/income_statement/"
        P = s.base + "/income_statement"
        if inc is None:
            for f in IS_FIELDS:
                o[IS + f] = None
            has_bs = getattr(s, "has_bs", False)
            if not (has_bs and (s.b3_wholly_op or s.b3_missing_choice)):
                o[IS + "income_from_operating_investments"] = Z
            return

        def U(k):
            v = dec(inc.get(k))
            if v is not None and v < 0 and k not in SIGNED_IS:
                s.err("FM-E001", f"{P}/{k}", "sign")
            return v

        A1 = U("revenue")
        A23 = U("change_in_product_inventories")
        A4 = U("own_work_capitalised")
        A5 = U("other_revenue_and_income")
        Atot = U("value_of_production")
        Btot = U("costs_of_production")
        B6 = U("purchases")
        B7 = U("services")
        B8 = U("use_of_third_party_assets")
        B9 = U("personnel_costs")
        dw = node(inc.get("depreciation_and_write_downs"))
        B10t = None
        B10ab = B10c = B10d = B10grp = None
        if dw is not None:
            for k in [
                "total",
                "depreciation_and_amortisation",
                "value_adjustments_of_fixed_assets",
                "write_downs_of_fixed_assets",
                "write_downs_of_receivables",
            ]:
                v = dec(dw.get(k))
                if v is not None and v < 0:
                    s.err("FM-E001", f"{P}/depreciation_and_write_downs/{k}", "sign")
            B10t = dec(dw.get("total"))
            B10ab = dec(dw.get("depreciation_and_amortisation"))
            B10grp = dec(dw.get("value_adjustments_of_fixed_assets"))
            B10c = dec(dw.get("write_downs_of_fixed_assets"))
            B10d = dec(dw.get("write_downs_of_receivables"))
        B11 = U("change_in_raw_material_inventories")
        B12 = U("provisions_for_risks")
        B13 = U("other_provisions")
        B14 = U("other_operating_expenses")
        AmB = U("difference_between_value_and_costs_of_production")
        C15 = U("income_from_equity_investments")
        C16 = U("other_financial_income")
        C17 = U("interest_and_other_financial_charges")
        C17b = U("exchange_gains_and_losses")
        EG = U("exchange_gains")
        EL = U("exchange_losses")
        Ctot = U("financial_income_and_charges")
        D18 = U("revaluations_of_financial_assets")
        D19 = U("write_downs_of_financial_assets")
        Dtot = U("value_adjustments_of_financial_assets")
        PBTg = U("profit_before_tax")
        TAX = U("income_taxes")
        NI21 = U("profit_or_loss_for_the_year")
        wfa = s.T.get("write_downs_of_fixed_assets") or "operating"
        wrec = s.T.get("write_downs_of_receivables") or "operating"
        # B10 a-c group (D1-IS)
        b10c_none = False
        if B10grp is not None:
            if B10ab is not None and B10c is None:
                B10c = B10grp - B10ab
                if B10c < 0:
                    s.err("FM-E026", "", "group")
            elif B10ab is None and B10c is not None:
                B10ab = B10grp - B10c
                if B10ab < 0:
                    s.err("FM-E026", "", "group")
            elif B10ab is None and B10c is None:
                if wfa == "operating":
                    B10ab, B10c = B10grp, Z
                else:
                    B10ab, B10c = B10grp, Z
                    b10c_none = True
            else:
                if B10ab + B10c != B10grp:
                    s.err("FM-E026", "", "group")
        if (
            B10t is not None
            and B10ab is not None
            and B10c is not None
            and B10d is not None
            and B10t != B10ab + B10c + B10d
        ):
            s.err("FM-E026", "", "b10 total")
        # C17-bis parts (R35)
        if EG is not None and EL is not None:
            if C17b is not None and C17b != EG - EL:
                s.err("FM-E026", "", "exchange_gains_and_losses_of_which")
            # C17-bis derived for explain only: not used in layers
        elif C17b is not None and EG is not None:
            EL = EG - C17b
            if EL < 0:
                s.err("FM-E026", "", "derived")
        elif C17b is not None and EL is not None:
            EG = C17b + EL
            if EG < 0:
                s.err("FM-E026", "", "derived")
        else:
            pass
        # adjustments of the income statement
        nr = {}
        inv = {"other_revenue_and_income": Z, "other_operating_expenses": Z}
        nr_res = Z
        INCOME = {
            "revenue",
            "other_revenue_and_income",
            "income_from_equity_investments",
            "other_financial_income",
            "exchange_gains_and_losses",
        }
        for k, a in s.adj("non_recurring"):
            agg = a["aggregate"]
            v = s.amt(k, a, signed=(agg == "exchange_gains_and_losses"))
            nr[agg] = nr.get(agg, Z) + v
            nr_res += v if agg in INCOME else -v
        for k, a in s.adj("investing"):
            inv[a["aggregate"]] += s.amt(k, a)
        icost = Z
        for k, a in s.adj("debt_like_provision"):
            if a.get("interest_cost") is not None:
                v = dec(a["interest_cost"])
                if v < 0:
                    s.err("FM-E001", f"/adjustments/{k}/interest_cost", "sign")
                if a["aggregate"] != "employee_severance_indemnity":
                    s.err("FM-E001", f"/adjustments/{k}/interest_cost", "aggregate")
                icost += v
        # sources of the income statement adjustments (R10): at most what remains
        SRC = {
            "revenue": A1,
            "other_revenue_and_income": A5,
            "purchases": B6,
            "services": B7,
            "use_of_third_party_assets": B8,
            "personnel_costs": B9,
            "depreciation_and_amortisation": B10ab,
            "write_downs_of_fixed_assets": B10c,
            "write_downs_of_receivables": B10d,
            "provisions_for_risks": B12,
            "other_provisions": B13,
            "other_operating_expenses": B14,
            "income_from_equity_investments": C15,
            "other_financial_income": C16,
            "interest_and_other_financial_charges": C17,
        }
        used = {}
        for _kk, a in s.adj("lease"):
            used["use_of_third_party_assets"] = used.get("use_of_third_party_assets", Z) + dec(
                a["payments"]
            )
        for kk, a in s.adjs:
            if a["kind"] == "investing" or (
                a["kind"] == "non_recurring" and a["aggregate"] != "exchange_gains_and_losses"
            ):
                agg = a["aggregate"]
                v = dec(a["amount"])
                used[agg] = used.get(agg, Z) + v
                if SRC.get(agg) is not None and used[agg] > SRC[agg]:
                    s.err("FM-E026", f"/adjustments/{kk}/amount", "exceeds")
            if a["kind"] == "debt_like_provision" and a.get("interest_cost") is not None:
                used["personnel_costs"] = used.get("personnel_costs", Z) + dec(a["interest_cost"])
                if B9 is not None and used["personnel_costs"] > B9:
                    s.err("FM-E026", f"/adjustments/{kk}/interest_cost", "exceeds")
        # C17-bis parts (R28, R35)
        rem_g, rem_l, rem_c = EG, EL, C17b
        for kk, a in s.adj("non_recurring", aggregate="exchange_gains_and_losses"):
            v = dec(a["amount"])
            if EG is not None and EL is not None:
                if v > 0:
                    if v > rem_g:
                        s.err("FM-E026", f"/adjustments/{kk}/amount", "above gains")
                    rem_g -= v
                elif v < 0:
                    if -v > rem_l:
                        s.err("FM-E026", f"/adjustments/{kk}/amount", "above losses")
                    rem_l += v
            elif rem_c is not None:
                if v != 0 and (rem_c == 0 or (v > 0) != (rem_c > 0) or abs(v) > abs(rem_c)):
                    s.err("FM-E026", f"/adjustments/{kk}/amount", "sign or size")
                rem_c -= v
        lp = (
            sum((L["payments"] for L in getattr(s, "lease_is", [])), Z)
            if hasattr(s, "lease_is")
            else Z
        )
        ld = (
            sum((L["depreciation"] for L in getattr(s, "lease_is", [])), Z)
            if hasattr(s, "lease_is")
            else Z
        )
        li = (
            sum((L["interest"] for L in getattr(s, "lease_is", [])), Z)
            if hasattr(s, "lease_is")
            else Z
        )
        if not hasattr(s, "lease_is"):
            for _k, a in s.adj("lease"):
                lp += dec(a["payments"])
                ld += dec(a["depreciation"])
                li += dec(a["interest"])

        def core(v, agg, extra=Z):
            if v is None:
                return None
            r = v - nr.get(agg, Z) - extra
            return r

        # value of production
        items = [A1, A23, A4, A5]
        if all(x is not None for x in items):
            asum = A1 + A23 + A4 + A5
            if Atot is not None and Atot != asum:
                s.err("FM-E026", "", "value_of_production_total")
        else:
            asum = None
        A_val = Atot if Atot is not None else asum
        vop = (
            None
            if A_val is None
            else A_val
            - nr.get("revenue", Z)
            - nr.get("other_revenue_and_income", Z)
            - inv["other_revenue_and_income"]
        )
        rev = core(A1, "revenue")
        b6 = core(B6, "purchases")
        b7 = core(B7, "services")
        b8 = core(B8, "use_of_third_party_assets", lp)
        b14 = core(B14, "other_operating_expenses", inv["other_operating_expenses"])
        ext = add(b6, b7, b8, B11, b14)
        mat = add(b6, B11)
        va = sub(vop, ext)
        b9 = core(B9, "personnel_costs", icost)
        ebitda = sub(va, b9)
        ab = core(B10ab, "depreciation_and_amortisation")
        c_ = core(B10c, "write_downs_of_fixed_assets")
        d_ = core(B10d, "write_downs_of_receivables")
        da = add(ab, c_ if wfa == "operating" else Z, ld)
        if wfa != "operating":
            da = add(ab, ld)
        och = add(
            core(B12, "provisions_for_risks"),
            core(B13, "other_provisions"),
            d_ if wrec == "operating" else Z,
        )
        if wrec != "operating":
            och = add(core(B12, "provisions_for_risks"), core(B13, "other_provisions"))
        c15 = core(C15, "income_from_equity_investments")
        has_bs = getattr(s, "has_bs", False)
        wholly = has_bs and s.b3_wholly_op
        wait = has_bs and s.b3_missing_choice and C15 is not None and C15 != 0
        miss_choice = has_bs and s.b3_missing_choice
        if wait:
            ioi = None
        elif wholly:
            ioi = c15
        elif miss_choice and C15 is None:
            ioi = None
        else:
            ioi = Z
        op = (
            None
            if ebitda is None or da is None or och is None or ioi is None
            else ebitda - da - och + ioi
        )
        if Dtot is not None and D18 is not None and D19 is not None and Dtot != D18 - D19:
            s.err("FM-E026", "", "D total")
        dres = Dtot if (D18 is None or D19 is None) and Dtot is not None else sub(D18, D19)
        c15_inv = Z if (wholly) else (None if (wait or (miss_choice and C15 is None)) else c15)
        invres = add(
            inv["other_revenue_and_income"],
            -inv["other_operating_expenses"],
            c15_inv,
            core(C16, "other_financial_income"),
            dres,
            neg(c_) if wfa == "investing" else Z,
            neg(d_) if wrec == "investing" else Z,
        )
        if wfa == "investing" and b10c_none:
            invres = add(invres)  # c none
        pbft = add(op, invres)
        c17 = None if C17 is None else core(C17, "interest_and_other_financial_charges") + li
        fin = None
        c17bc = core(C17b, "exchange_gains_and_losses")
        if c17bc is not None and c17 is not None:
            fin = c17bc - c17 - icost
        nonrec = nr_res
        pbt = add(pbft, nonrec, fin)
        ni = sub(pbt, TAX)
        o[IS + "revenue"] = rev
        o[IS + "value_of_production"] = vop
        o[IS + "purchases"] = b6
        o[IS + "materials_consumed"] = mat
        o[IS + "external_costs"] = ext
        o[IS + "value_added"] = va
        o[IS + "personnel_costs"] = b9
        o[IS + "ebitda"] = ebitda
        o[IS + "depreciation_and_amortisation"] = da
        o[IS + "other_charges_below_ebitda"] = och
        o[IS + "income_from_operating_investments"] = ioi
        o[IS + "operating_profit"] = op
        o[IS + "investing_result"] = invres
        o[IS + "profit_before_financing_and_taxes"] = pbft
        o[IS + "non_recurring_result"] = nonrec
        o[IS + "financing_result"] = fin
        o[IS + "interest_and_other_financial_charges"] = c17
        o[IS + "profit_before_tax"] = pbt
        o[IS + "income_taxes"] = TAX
        o[IS + "net_income"] = ni
        bitems = [
            B6,
            B7,
            B8,
            B9,
            B10t if B10t is not None else add(B10ab, B10c, B10d),
            B11,
            B12,
            B13,
            B14,
        ]
        bsum = add(*bitems)
        if Btot is not None and bsum is not None and Btot != bsum:
            s.err("FM-E026", "", "costs_of_production_total")
        Bv = Btot if Btot is not None else bsum
        amb = sub(A_val, Bv)
        if AmB is not None and amb is not None and AmB != amb:
            s.err("FM-E026", "", "difference_total")
        csum = (
            None
            if C15 is None or C16 is None or C17 is None or C17b is None
            else C15 + C16 - C17 + C17b
        )
        if Ctot is not None and csum is not None and Ctot != csum:
            s.err("FM-E026", "", "financial_income_and_charges_total")
        s.AmB = AmB if AmB is not None else amb
        stbs = (s.y.get("statutory") or {}).get("balance_sheet") or {}
        eqd = node(stbs.get("equity"))
        a9 = g(eqd, "profit_or_loss_for_the_year")
        if a9 is not None and NI21 is not None and a9 != NI21:
            s.err("FM-E026", "", "profit_for_the_year")
        # statutory identities
        lease_diff = lp - ld - li
        if pbt is not None and PBTg is not None and pbt - lease_diff != PBTg:
            s.err("FM-E026/12", "", "pbt")
        if ni is not None and NI21 is not None and ni - lease_diff != NI21:
            s.err("FM-E026/12", "", "ni")
        if PBTg is not None and TAX is not None and NI21 is not None and PBTg - TAX != NI21:
            s.err("FM-E026", "", "profit_or_loss_for_the_year_total")

    # ------------------------------------------------------------------ reclassified
    def reclassified(s, rc):
        o = s.out
        B = "/balance_sheet"
        IS = "/income_statement/"
        bs = rc.get("balance_sheet")
        inc = rc.get("income_statement")
        if bs is not None:
            ofa = dec(bs.get("operating_fixed_assets"))
            ow = node(bs.get("operating_working_capital"))
            owc = g(ow, "total")
            parts = (
                [
                    g(ow, k)
                    for k in [
                        "trade_receivables",
                        "inventories",
                        "other_operating_assets",
                        "trade_payables",
                        "other_operating_liabilities",
                    ]
                ]
                if ow
                else [None] * 5
            )
            owc_d = (
                None
                if any(p is None for p in parts)
                else parts[0] + parts[1] + parts[2] - parts[3] - parts[4]
            )
            if owc is not None and owc_d is not None and owc != owc_d:
                s.err("FM-E026", "", "owc")
            owc = owc if owc is not None else owc_d
            twc = (
                None
                if ow is None or parts[0] is None or parts[1] is None or parts[3] is None
                else parts[0] + parts[1] - parts[3]
            )
            opp = dec(bs.get("operating_provisions"))
            ic = dec(bs.get("invested_capital"))
            ic_d = None if ofa is None or owc is None or opp is None else ofa + owc - opp
            if ic is not None and ic_d is not None and ic != ic_d:
                s.err("FM-E026", "", "ic")
            ic = ic if ic is not None else ic_d
            noa = bs.get("non_operating_assets")
            noa_t = None if noa is None else sum((dec(x["value"]) for x in noa), Z)
            tfi = dec(bs.get("total_funds_invested"))
            tfi_d = add(ic, noa_t)
            if tfi is not None and tfi_d is not None and tfi != tfi_d:
                s.err("FM-E026", "", "tfi")
            tfi = tfi if tfi is not None else tfi_d
            eq = dec(bs.get("equity"))
            qe = bs.get("quasi_equity_items")
            qe_t = None if qe is None else sum((dec(x["value"]) for x in qe), Z)
            dl = bs.get("debt_like_items")
            dl_t = (
                None
                if dl is None
                else sum((dec(x["value"] if "value" in x else x.get("amount")) for x in dl), Z)
            )
            nf = node(bs.get("net_financial_position"))
            nt = g(nf, "total")
            pos = nf.get("position") if nf else None
            pt = None
            if pos is not None:
                pt = (
                    dec(pos["gross_debt"])
                    - dec(pos["cash"])
                    + sum((dec(x["amount"]) for x in pos.get("other_items", [])), Z)
                )
            cu = g(nf, "current")
            ncu = g(nf, "non_current")
            if nt is not None and pt is not None and nt != pt:
                s.err("FM-E026", "", "nfp pos")
            ntv = nt if nt is not None else (pt if pt is not None else add(cu, ncu))
            if (
                (nt is not None or pt is not None)
                and cu is not None
                and ncu is not None
                and ntv != cu + ncu
            ):
                s.err("FM-E026", "", "nfp maturity")
            ts = dec(bs.get("total_sources"))
            ts_d = add(eq, qe_t, ntv, dl_t)
            if ts is not None and ts_d is not None and ts != ts_d:
                s.err("FM-E026", "", "ts")
            ts = ts if ts is not None else ts_d
            if ts is not None and tfi is not None and ts != tfi:
                s.err("FM-E026", "", "tfi=ts")
            o[B + "/operating/operating_fixed_assets"] = ofa
            o[B + "/operating/operating_working_capital"] = owc
            o[B + "/operating/trade_working_capital"] = twc
            o[B + "/operating/operating_provisions"] = opp
            o[B + "/operating/invested_capital"] = ic
            o[B + "/non_operating_assets_total"] = noa_t
            o[B + "/total_funds_invested"] = tfi
            o[B + "/sources/equity"] = eq
            o[B + "/sources/quasi_equity_items_total"] = qe_t
            o[B + "/sources/net_financial_position/total"] = ntv
            o[B + "/sources/net_financial_position/current"] = cu
            o[B + "/sources/net_financial_position/non_current"] = ncu
            o[B + "/sources/debt_like_items_total"] = dl_t
            o[B + "/sources/total_sources"] = ts
            cnc = bs.get("current_non_current") or {}
            fa = dec(cnc.get("fixed_assets"))
            ca = dec(cnc.get("current_assets"))
            ta = dec(cnc.get("total_assets"))
            if ta is not None and fa is not None and ca is not None and ta != fa + ca:
                s.err("FM-E026", "", "cnc ta")
            inv_ = dec(cnc.get("inventories"))
            if inv_ is not None and ow and parts[1] is not None and inv_ != parts[1]:
                s.err("FM-E026", "", "cnc inv")
            C = "/current_non_current/"
            o[C + "fixed_assets"] = fa
            o[C + "current_assets"] = ca
            o[C + "inventories"] = inv_ if inv_ is not None else (parts[1] if ow else None)
            o[C + "cash"] = dec(cnc.get("cash"))
            o[C + "total_assets"] = ta if ta is not None else add(fa, ca)
            o[C + "current_liabilities"] = dec(cnc.get("current_liabilities"))
            o[C + "non_current_liabilities"] = dec(cnc.get("non_current_liabilities"))
            if s.esma:
                for f in ESMA_LINES:
                    o["/balance_sheet/sources/net_financial_position/esma_view/" + f] = None
        else:
            for k in [
                "/balance_sheet/operating/operating_fixed_assets",
                "/balance_sheet/operating/operating_working_capital",
                "/balance_sheet/operating/trade_working_capital",
                "/balance_sheet/operating/operating_provisions",
                "/balance_sheet/operating/invested_capital",
                "/balance_sheet/non_operating_assets_total",
                "/balance_sheet/total_funds_invested",
                "/balance_sheet/sources/equity",
                "/balance_sheet/sources/quasi_equity_items_total",
                "/balance_sheet/sources/net_financial_position/total",
                "/balance_sheet/sources/debt_like_items_total",
                "/balance_sheet/sources/total_sources",
            ]:
                o[k] = None
        if inc is not None:

            def G(k):
                return dec(inc.get(k))

            def rel(given, derived, name):
                if given is not None and derived is not None and given != derived:
                    s.err("FM-E026", "", name)
                return given if given is not None else derived

            vop = G("value_of_production")
            ext = G("external_costs")
            va = rel(G("value_added"), sub(vop, ext), "value_added_total")
            eb = rel(G("ebitda"), sub(va, G("personnel_costs")), "ebitda_total")
            da = G("depreciation_and_amortisation")
            oc = G("other_charges_below_ebitda")
            ioi = G("income_from_operating_investments")
            op = rel(
                G("operating_profit"),
                None
                if eb is None or da is None or oc is None or ioi is None
                else eb - da - oc + ioi,
                "operating_profit_total",
            )
            inv = G("investing_result")
            pb = rel(G("profit_before_financing_and_taxes"), add(op, inv), "pbft")
            pbt = rel(
                G("profit_before_tax"),
                add(pb, G("non_recurring_result"), G("financing_result")),
                "pbt",
            )
            ni = rel(G("net_income"), sub(pbt, G("income_taxes")), "ni")
            for k in IS_FIELDS:
                o[IS + k] = G(k)
            o[IS + "value_added"] = va
            o[IS + "ebitda"] = eb
            o[IS + "operating_profit"] = op
            o[IS + "profit_before_financing_and_taxes"] = pb
            o[IS + "profit_before_tax"] = pbt
            o[IS + "net_income"] = ni
        else:
            for k in IS_FIELDS:
                o[IS + k] = None

    def empty(s):
        s.statutory_bs(None)
        for k in IS_FIELDS:
            s.out["/income_statement/" + k] = None
        s.out["/income_statement/income_from_operating_investments"] = (
            Z  # engine and spec table (D2-IS) literal; see report
        )


ESMA_LINES = [
    "cash",
    "cash_equivalents",
    "other_current_financial_assets",
    "liquidity",
    "current_financial_indebtedness",
    "net_current_financial_indebtedness",
    "non_current_financial_debt_and_debt_instruments",
    "non_current_trade_and_other_payables",
    "non_current_financial_indebtedness",
    "total_financial_indebtedness_hl",
]
IS_FIELDS = [
    "revenue",
    "value_of_production",
    "purchases",
    "materials_consumed",
    "external_costs",
    "value_added",
    "personnel_costs",
    "ebitda",
    "depreciation_and_amortisation",
    "other_charges_below_ebitda",
    "income_from_operating_investments",
    "operating_profit",
    "investing_result",
    "profit_before_financing_and_taxes",
    "non_recurring_result",
    "financing_result",
    "interest_and_other_financial_charges",
    "profit_before_tax",
    "income_taxes",
    "net_income",
]


def main() -> None:
    import json
    import sys

    with open(sys.argv[1], encoding="utf-8") as f:
        request = json.load(f, parse_float=Decimal)
    try:
        values, _ = run(request)
    except Refused as e:
        print(json.dumps({"refused": [list(x) for x in e.errors]}, indent=1))
        return
    print(json.dumps({k: None if v is None else str(v) for k, v in values.items()}, indent=1))


if __name__ == "__main__":
    main()
