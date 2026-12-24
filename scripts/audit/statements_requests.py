"""Seeded requests of `statements.reorganise`, the generator of the numerical audits of #543 and
#545 (2026-12-23 and 2026-12-24), written from SPEC-0005 alone like
`scripts/audit/statements_reference.py`, with which it compares the engine
(`python/tests/test_statements_audit_reference.py`). `request(seed)` returns one request: one to
three years, statutory or reclassified, with treatments, adjustments, the ESMA view and the zeros
of amendments J and K. Every amount is an integer or a `Decimal` written as a string; `random`
draws only the choices and their probabilities, never an amount as a float.
"""

import random
from decimal import Decimal as D


def amt(r, lo=0, hi=900000):
    v = r.randrange(lo, hi)
    if r.random() < 0.15:
        return f"{v}.{r.randrange(0, 100):02d}"
    return str(v)


def zs(r):  # a zero in one of its spellings
    return r.choice(["0", "0.00", "0.0"])


def statutory_bs(r, zero_mode):
    bs = {}

    def a(hi=900000):
        return D(amt(r, 0, hi))

    BI, BII, BIII = a(300000), a(2000000), a(400000)
    if r.random() < 0.15:
        BIII = D(0)
    CI = a(600000)
    CII = D(0) if "CII" in zero_mode else a(1500000)
    CIII = a(100000)
    CIV = a(500000)
    Dd = D(0) if "D" in zero_mode else a(50000)
    A_ = a(30000) if r.random() < 0.2 else None
    PB = D(0) if "PB" in zero_mode else a(150000)
    DV = a(int(PB) + 1) if PB > 0 and r.random() < 0.4 else D(0)
    TC = D(0) if "TC" in zero_mode else a(300000)
    PD = D(0) if "PD" in zero_mode else a(2500000)
    E = D(0) if "E" in zero_mode else a(80000)

    def s(x):
        return zs(r) if x == 0 else str(x)

    bs["intangible_assets"] = {"total": s(BI)} if r.random() < 0.7 else s(BI)
    bs["tangible_assets"] = {"total": s(BII)}
    bs["financial_fixed_assets"] = s(BIII)
    bs["inventories"] = s(CI)
    rec = {"total": s(CII)}
    if CII > 0:
        if r.random() < 0.8:
            rec["beyond_one_year"] = str(D(amt(r, 0, int(CII) + 1)))
        if r.random() < 0.8:
            rec["trade"] = str(D(amt(r, 0, int(CII) + 1)) * D("0.5"))
    else:
        if r.random() < 0.3:
            rec["beyond_one_year"] = zs(r)
        if r.random() < 0.3:
            rec["trade"] = zs(r)
    bs["receivables"] = rec if r.random() < 0.85 else s(CII)
    bs["current_financial_assets"] = s(CIII)
    if CIII > 0 and r.random() < 0.2:
        bs["hedging_derivative_assets_within_current_financial_assets"] = str(
            (CIII * D("0.1")).quantize(D(1))
        )
    bs["cash"] = s(CIV)
    pre = {"total": s(Dd)}
    if r.random() < 0.3:
        pre["beyond_one_year"] = zs(r) if Dd == 0 else str((Dd / 2).quantize(D(1)))
    bs["prepayments_and_accrued_income"] = pre
    if A_ is not None:
        bs["subscribed_capital_unpaid"] = str(A_)
    prov = {"total": s(PB)}
    if DV > 0 or r.random() < 0.3:
        prov["of_which_derivative_liabilities"] = s(DV)
    if r.random() < 0.3:
        prov["beyond_one_year"] = zs(r) if PB == 0 else str((PB / 2).quantize(D(1)))
    bs["provisions"] = prov
    tfr = {"total": s(TC)}
    if r.random() < 0.3:
        tfr["beyond_one_year"] = zs(r) if TC == 0 else str((TC / 3).quantize(D(1)))
    bs["employee_severance_indemnity"] = tfr
    pay = {"total": s(PD)}
    if PD > 0:
        FD = D(amt(r, 0, int(PD * D("0.6")) + 1))
        SL = D(amt(r, 0, int((PD - FD) * D("0.3")) + 1))
        if r.random() < 0.15:
            FD = D(0)
        if r.random() < 0.3:
            SL = D(0)
        pay["beyond_one_year"] = str((PD * D("0.3")).quantize(D(1))) if r.random() < 0.85 else None
        if pay["beyond_one_year"] is None:
            del pay["beyond_one_year"]
        fdn = {"total": s(FD)}
        if FD > 0 and r.random() < 0.85:
            fdn["beyond_one_year"] = str((FD * D("0.5")).quantize(D(1)))
        if FD == 0 and r.random() < 0.3:
            fdn["beyond_one_year"] = zs(r)
        pay["financial_debt"] = fdn if r.random() < 0.8 else s(FD)
        sln = {"total": s(SL)}
        if SL > 0 and r.random() < 0.8:
            sln["beyond_one_year"] = str((SL * D("0.5")).quantize(D(1)))
        if SL == 0 and r.random() < 0.3:
            sln["beyond_one_year"] = zs(r)
        pay["shareholder_loans"] = sln if r.random() < 0.7 else s(SL)
        rest = PD - FD - SL
        if r.random() < 0.8:
            pay["trade"] = str((rest * D("0.6")).quantize(D(1)))
        if r.random() < 0.25:
            pay["to_parents"] = str((rest * D("0.1")).quantize(D(1)))
    else:
        for part in ("financial_debt", "shareholder_loans", "trade"):
            if r.random() < 0.3:
                pay[part] = zs(r) if (r.random() < 0.5 or part == "trade") else {"total": zs(r)}
        if r.random() < 0.3:
            pay["beyond_one_year"] = zs(r)
    bs["payables"] = pay if r.random() < 0.9 else s(PD)
    acc = {"total": s(E)}
    if r.random() < 0.3:
        acc["beyond_one_year"] = zs(r) if E == 0 else str((E / 2).quantize(D(1)))
    bs["accruals_and_deferred_income"] = acc
    assets = (A_ or 0) + BI + BII + BIII + CI + CII + CIII + CIV + Dd
    EQ = assets - PB - TC - PD - E
    bs["equity"] = {"total": str(EQ)} if r.random() < 0.7 else str(EQ)
    if r.random() < 0.5:
        bs["total_assets"] = str(assets)
        bs["total_liabilities_and_equity"] = str(assets)
    if r.random() < 0.4:
        bs["fixed_assets"] = str(BI + BII + BIII)
        bs["current_assets"] = str(CI + CII + CIII + CIV)
    return bs


IS_KEYS = [
    "revenue",
    "change_in_product_inventories",
    "own_work_capitalised",
    "other_revenue_and_income",
    "purchases",
    "services",
    "use_of_third_party_assets",
    "personnel_costs",
    "change_in_raw_material_inventories",
    "provisions_for_risks",
    "other_provisions",
    "other_operating_expenses",
    "income_from_equity_investments",
    "other_financial_income",
    "interest_and_other_financial_charges",
    "exchange_gains_and_losses",
    "revaluations_of_financial_assets",
    "write_downs_of_financial_assets",
    "income_taxes",
]


def statutory_is(r):
    i = {}
    for k in IS_KEYS:
        lo = (
            -50000
            if k
            in (
                "change_in_product_inventories",
                "change_in_raw_material_inventories",
                "exchange_gains_and_losses",
                "income_taxes",
            )
            else 0
        )
        hi = 5000000 if k == "revenue" else 400000
        i[k] = amt(r, lo, hi)
    dw = {
        "depreciation_and_amortisation": amt(r, 0, 300000),
        "write_downs_of_fixed_assets": amt(r, 0, 30000),
        "write_downs_of_receivables": amt(r, 0, 30000),
    }
    if r.random() < 0.2:
        dw = {
            "value_adjustments_of_fixed_assets": str(
                D(dw["depreciation_and_amortisation"]) + D(dw["write_downs_of_fixed_assets"])
            ),
            "write_downs_of_receivables": dw["write_downs_of_receivables"],
        }
    if r.random() < 0.2:
        dw["value_adjustments_of_fixed_assets"] = dw.get(
            "value_adjustments_of_fixed_assets"
        ) or str(D(dw["depreciation_and_amortisation"]) + D(dw["write_downs_of_fixed_assets"]))
        dw.pop("write_downs_of_fixed_assets", None)
    i["depreciation_and_write_downs"] = dw
    if r.random() < 0.15:
        i["exchange_gains"] = str(max(D(i["exchange_gains_and_losses"]), D(0)) + 1000)
        i["exchange_losses"] = str(D(i["exchange_gains"]) - D(i["exchange_gains_and_losses"]))
    # item 21 consistent
    A = sum(
        D(i[k])
        for k in [
            "revenue",
            "change_in_product_inventories",
            "own_work_capitalised",
            "other_revenue_and_income",
        ]
    )
    b10 = (
        sum(D(v) for k, v in dw.items() if k != "value_adjustments_of_fixed_assets")
        if "value_adjustments_of_fixed_assets" not in dw
        else D(dw["value_adjustments_of_fixed_assets"])
        + D(dw.get("write_downs_of_receivables", "0"))
    )
    B = (
        sum(
            D(i[k])
            for k in [
                "purchases",
                "services",
                "use_of_third_party_assets",
                "personnel_costs",
                "change_in_raw_material_inventories",
                "provisions_for_risks",
                "other_provisions",
                "other_operating_expenses",
            ]
        )
        + b10
    )
    C = (
        D(i["income_from_equity_investments"])
        + D(i["other_financial_income"])
        - D(i["interest_and_other_financial_charges"])
        + D(i["exchange_gains_and_losses"])
    )
    Dv = D(i["revaluations_of_financial_assets"]) - D(i["write_downs_of_financial_assets"])
    pbt = A - B + C + Dv
    if r.random() < 0.6:
        i["profit_before_tax"] = str(pbt)
    if r.random() < 0.7:
        i["profit_or_loss_for_the_year"] = str(pbt - D(i["income_taxes"]))
    if r.random() < 0.3:
        i["difference_between_value_and_costs_of_production"] = str(A - B)
    return i


def drop(r, d, p):
    if not isinstance(d, dict):
        return d
    for k in list(d):
        if r.random() < p:
            del d[k]
        elif isinstance(d[k], dict):
            drop(r, d[k], p)
    return d


def reclassified(r):
    ofa = D(amt(r, 0, 2000000))
    owc = D(amt(r, -200000, 900000))
    op = D(amt(r, 0, 300000))
    ic = ofa + owc - op
    noa = D(amt(r, 0, 200000))
    eq = D(amt(r, -100000, 1500000))
    nfp = ic + noa - eq
    cur = D(amt(r, -300000, 300000))
    bs = {
        "operating_fixed_assets": str(ofa),
        "operating_working_capital": str(owc),
        "operating_provisions": str(op),
        "non_operating_assets": [{"label": "Idle land", "value": str(noa)}],
        "equity": str(eq),
        "quasi_equity_items": [],
        "net_financial_position": {
            "total": str(nfp),
            "current": str(cur),
            "non_current": str(nfp - cur),
        },
        "debt_like_items": [],
    }
    if r.random() < 0.5:
        bs["invested_capital"] = str(ic)
    if r.random() < 0.3:
        bs["total_sources"] = str(ic + noa)
    vop = D(amt(r, 0, 5000000))
    ec = D(amt(r, 0, 3000000))
    pc = D(amt(r, 0, 900000))
    da = D(amt(r, 0, 200000))
    oc = D(amt(r, 0, 50000))
    inc = {
        "value_of_production": str(vop),
        "external_costs": str(ec),
        "personnel_costs": str(pc),
        "depreciation_and_amortisation": str(da),
        "other_charges_below_ebitda": str(oc),
        "income_from_operating_investments": "0",
        "investing_result": amt(r, 0, 20000),
        "non_recurring_result": "0",
        "financing_result": str(-D(amt(r, 0, 90000))),
        "income_taxes": amt(r, 0, 90000),
    }
    rc = {"balance_sheet": drop(r, bs, 0.08), "income_statement": drop(r, inc, 0.08)}
    return rc


def adjustments_for(r, years, dates):
    adjs = []
    for y, dt in zip(years, dates, strict=False):
        st = y.get("statutory")
        if not st or not st.get("balance_sheet"):
            continue
        bs = st["balance_sheet"]

        def base(kind, label, dt=dt, **kw):
            e = {"kind": kind, "label": label, "reason": "Analyst view"}
            e.update(kw)
            if dt is not None:
                e["date"] = dt
            adjs.append(e)

        cash = bs.get("cash")
        if cash is not None and r.random() < 0.3:
            base("operating_cash", "Till cash", amount=str((D(cash) * D("0.1")).quantize(D(1))))
        if (
            r.random() < 0.15
            and isinstance(bs.get("receivables"), dict)
            and bs["receivables"].get("total")
            and D(bs["receivables"].get("total") or 0) > 1000
        ):
            base(
                "financial_receivable",
                "Loan to supplier",
                maturity=r.choice(["within_one_year", "beyond_one_year"]),
                amount="500",
            )
        if r.random() < 0.15:
            base(
                "tax_instalments",
                "IRES",
                maturity=r.choice(["within_one_year", "beyond_one_year"]),
                amount="300",
            )
        if r.random() < 0.1:
            base("non_current_trade_payables", "Extended terms", amount="200")
        if (
            r.random() < 0.1
            and isinstance(bs.get("payables"), dict)
            and bs["payables"].get("to_parents")
        ):
            base(
                "intercompany_financing",
                "Parent loan",
                counterparty="parents",
                maturity=r.choice(["within_one_year", "beyond_one_year"]),
                amount="100",
            )
        if (
            r.random() < 0.1
            and isinstance(bs.get("accruals_and_deferred_income"), dict)
            and D(bs["accruals_and_deferred_income"].get("total") or 0) > 100
        ):
            base("accrued_interest", "Accrued interest", amount="50")
        if r.random() < 0.1:
            base("dividends_declared", "Dividend", amount="1000")
        if (
            r.random() < 0.1
            and isinstance(bs.get("provisions"), dict)
            and D(bs["provisions"].get("total") or 0)
            - D(bs["provisions"].get("of_which_derivative_liabilities") or 0)
            > 100
        ):
            base("debt_like_provision", "Litigation", aggregate="provisions", amount="100")
        if (
            r.random() < 0.1
            and isinstance(bs.get("tangible_assets"), dict)
            and D(bs["tangible_assets"].get("total") or 0) > 1000
        ):
            base(
                "non_operating_asset", "Idle warehouse", aggregate="tangible_assets", amount="1000"
            )
        if r.random() < 0.08:
            base(
                "lease",
                "Car fleet",
                asset="5000",
                liability="4000",
                liability_current="1000",
                prepayment="0",
                payments="1200",
                depreciation="1000",
                interest="100",
            )
        inc = st.get("income_statement")
        if inc and r.random() < 0.2 and inc.get("services") and D(inc["services"]) > 100:
            base("non_recurring", "One-off", aggregate="services", amount="100")
        if (
            inc
            and r.random() < 0.1
            and inc.get("other_revenue_and_income")
            and D(inc["other_revenue_and_income"]) > 100
        ):
            base("investing", "Rent", aggregate="other_revenue_and_income", amount="50")
    return adjs


def request(seed):
    try:
        return _request(seed)
    except (KeyError, TypeError):
        return _request(seed + 10**9)


def _request(seed):
    r = random.Random(seed)
    n = r.choice([1, 1, 2, 2, 3])
    zero_mode = set()
    for z in ["CII", "PD", "PB", "TC", "D", "E"]:
        if r.random() < 0.12:
            zero_mode.add(z)
    years = []
    dates = []
    y0 = r.randrange(2015, 2024)
    for k in range(n):
        y = {"label": str(y0 + k)}
        dt = f"{y0 + k}-12-31" if (n > 1 or r.random() < 0.5) else None
        if dt:
            y["date"] = dt
        dates.append(dt)
        form = r.random()
        if form < 0.8:
            st = {}
            if r.random() < 0.9:
                st["balance_sheet"] = statutory_bs(r, zero_mode if r.random() < 0.7 else set())
            if r.random() < 0.6:
                st["income_statement"] = statutory_is(r)
            if r.random() < 0.3 and "balance_sheet" in st:
                drop(r, st["balance_sheet"], 0.07)
            if r.random() < 0.2 and "income_statement" in st:
                drop(r, st["income_statement"], 0.07)
            if r.random() < 0.3:
                st["layout"] = r.choice(["ordinary", "abridged", "micro_entity"])
            y["statutory"] = st
        elif form < 0.95:
            y["reclassified"] = reclassified(r)
        years.append(y)
    inp = {"years": years}
    T = {}
    if r.random() < 0.8:
        T["financial_fixed_assets"] = r.choice(["operating", "non_operating", "financial_asset"])
    if r.random() < 0.8:
        T["shareholder_loans"] = r.choice(["financial_debt", "quasi_equity"])
    if r.random() < 0.7:
        T["derivative_liabilities"] = r.choice(["financial_liability", "operating_provision"])
    if r.random() < 0.3:
        T["write_downs_of_fixed_assets"] = r.choice(["operating", "investing"])
    if r.random() < 0.3:
        T["write_downs_of_receivables"] = r.choice(["operating", "investing"])
    if T:
        inp["treatments"] = T
    adjs = adjustments_for(r, years, dates)
    if adjs:
        inp["adjustments"] = adjs
    if r.random() < 0.3:
        inp["net_financial_position_views"] = ["esma"]
        if r.random() < 0.6:
            inp["esma_placements"] = {
                "shareholder_loans": r.choice(
                    ["financial_debt", "non_current_trade_and_other_payables"]
                ),
                "derivative_liabilities": r.choice(["financial_debt", "excluded"]),
            }
    if r.random() < 0.15:
        inp["amounts_unit"] = r.choice(["units", "thousands"])
    # injected errors
    e = r.random()
    if e < 0.05:
        for y in years:
            bs = (y.get("statutory") or {}).get("balance_sheet")
            if bs and "cash" in bs:
                bs["cash"] = "-1"
                break
    elif e < 0.08:
        for y in years:
            bs = (y.get("statutory") or {}).get("balance_sheet")
            if bs and isinstance(bs.get("payables"), dict):
                bs["payables"]["financial_debt"] = {"total": "0", "beyond_one_year": "10"}
                break
    elif e < 0.11:
        for y in years:
            bs = (y.get("statutory") or {}).get("balance_sheet")
            if (
                bs
                and isinstance(bs.get("payables"), dict)
                and bs["payables"].get("total") is not None
                and D(bs["payables"]["total"]) == 0
            ):
                bs["payables"]["trade"] = "1"
                break
    return inp
